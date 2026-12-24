//! Reprodução de vídeo com libmpv renderizando (via `mpv_render_context`) para uma
//! textura OpenGL própria. A textura é registrada no egui uma única vez e
//! reaproveitada por todas as janelas (a janela principal e as de projeção
//! compartilham o mesmo contexto GL no eframe/glow).
//!
//! A API do mpv é chamada direto pelo `libmpv2-sys`: o `libmpv2` não permite
//! passar `MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME = 0` (sem ele o render bloqueia
//! até o horário de exibição do quadro) nem fazer comandos assíncronos.

use crate::settings::Decoding;
use eframe::egui;
use eframe::glow::{self, HasContext};
use libmpv2::Mpv;
use libmpv2_sys as sys;
use std::{
    ffi::{c_char, c_int, c_void, CStr, CString},
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering},
        Arc, Mutex,
    },
};

/// `get_proc_address` do contexto GL do eframe, guardado para o mpv.
type GetProcAddress = Arc<dyn Fn(&CStr) -> *const c_void + Send + Sync>;

type UpdateCallback = Box<dyn Fn() + Send + Sync>;

unsafe extern "C" fn get_proc_address(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: `ctx` aponta para o GetProcAddress mantido vivo pelo RenderCtx.
    let loader = unsafe { &*(ctx as *const GetProcAddress) };
    let name = unsafe { CStr::from_ptr(name) };
    loader(name) as *mut c_void
}

unsafe extern "C" fn on_update(ctx: *mut c_void) {
    // SAFETY: `ctx` aponta para o UpdateCallback mantido vivo pelo RenderCtx.
    let cb = unsafe { &*(ctx as *const UpdateCallback) };
    cb();
}

/// Arquivo de registro do mpv, na pasta de configuração do app.
pub fn log_path() -> Option<std::path::PathBuf> {
    crate::style::config_dir().map(|d| d.join("mpv.log"))
}

/// Tamanho máximo do registro: o resto da sessão não é gravado.
const LOG_LIMIT: usize = 5 << 20;

/// Valor do `hwdec` do mpv para a decodificação escolhida.
///
/// - Linux sem NVIDIA (Intel/AMD): VA-API. No automático, com cópia de cada
///   quadro para a memória antes de desenhar (`vaapi-copy`): passando o
///   quadro direto da GPU para o OpenGL (`vaapi`), Intel Lunar Lake às vezes
///   mostrava blocos pretos com o desenho do vídeo anterior.
/// - Windows: no automático, também com cópia (`auto-copy-safe`). Direto, a
///   ponte do DirectX para o OpenGL falha em placas Intel antigas: o quadro
///   chega rosa ou roxo.
fn hwdec_for(decoding: Decoding, no_nvidia: bool) -> &'static str {
    match decoding {
        Decoding::Automatico if no_nvidia => "vaapi-copy",
        Decoding::Automatico if cfg!(windows) => "auto-copy-safe",
        Decoding::Automatico => "auto-safe",
        Decoding::Direto if no_nvidia => "vaapi",
        Decoding::Direto => "auto-safe",
        Decoding::Copia if no_nvidia => "vaapi-copy",
        Decoding::Copia => "auto-copy-safe",
        Decoding::Processador => "no",
    }
}

/// Filtro de imagem do mpv para o `hwdec`: com cópia, converte cada quadro
/// do formato da placa de vídeo (nv12, a cor num plano só) para o do
/// decodificador do processador (yuv420p, três planos).
///
/// Na Intel Lunar Lake, depois de um vídeo de largura ímpar (1922×1080, com a
/// cor em 961 pixels), o primeiro quadro do vídeo seguinte saía com blocos
/// pretos; projetando em dois monitores, eles ficavam na tela. A decodificação
/// e a cópia estão certas (conferido com o ffmpeg): o defeito vem de desenhar
/// o nv12 copiado. A conversão é barata (só separa os dois planos da cor).
fn vf_for(hwdec: &str) -> &'static str {
    if hwdec.contains("copy") {
        "format=yuv420p"
    } else {
        ""
    }
}

/// Sincronia e mistura de quadros do mpv, com ou sem a suavização.
///
/// A suavização ajusta o ritmo do vídeo à frequência da tela e mistura
/// quadros vizinhos (reduz o "judder" de 24/25 fps numa tela de 60 Hz e deixa
/// a tag "devagar" menos picada), mas desenha cada quadro mais de uma vez na
/// placa de vídeo. Precisa saber a frequência da tela (`set_display_fps`).
fn smooth_options(smooth: bool) -> (&'static CStr, bool) {
    if smooth {
        (c"display-resample", true)
    } else {
        (c"audio", false)
    }
}

/// Wrapper mínimo de `mpv_render_context` (OpenGL).
struct RenderCtx {
    ctx: *mut sys::mpv_render_context,
    /// Precisam viver enquanto o contexto existir (o mpv guarda os ponteiros).
    _loader: Box<GetProcAddress>,
    callback: Option<Box<UpdateCallback>>,
}

impl RenderCtx {
    fn new(mpv: &Mpv, loader: GetProcAddress) -> Result<Self, String> {
        let loader = Box::new(loader);
        let mut init = sys::mpv_opengl_init_params {
            get_proc_address: Some(get_proc_address),
            get_proc_address_ctx: &*loader as *const GetProcAddress as *mut c_void,
        };
        let mut params = [
            sys::mpv_render_param {
                type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE,
                data: sys::MPV_RENDER_API_TYPE_OPENGL.as_ptr() as *mut c_void,
            },
            sys::mpv_render_param {
                type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
                data: &mut init as *mut _ as *mut c_void,
            },
            sys::mpv_render_param {
                type_: 0,
                data: std::ptr::null_mut(),
            },
        ];
        let mut ctx = std::ptr::null_mut();
        // SAFETY: parâmetros válidos durante a chamada; o handle do mpv é válido.
        let err = unsafe {
            sys::mpv_render_context_create(&mut ctx, mpv.ctx.as_ptr(), params.as_mut_ptr())
        };
        if err < 0 {
            return Err(mpv_error(err));
        }
        Ok(RenderCtx {
            ctx,
            _loader: loader,
            callback: None,
        })
    }

    fn set_update_callback(&mut self, cb: impl Fn() + Send + Sync + 'static) {
        let boxed: Box<UpdateCallback> = Box::new(Box::new(cb));
        // SAFETY: o callback fica guardado em `self.callback` até o Drop.
        unsafe {
            sys::mpv_render_context_set_update_callback(
                self.ctx,
                Some(on_update),
                &*boxed as *const UpdateCallback as *mut c_void,
            );
        }
        self.callback = Some(boxed);
    }

    /// Há um quadro novo para desenhar?
    fn has_new_frame(&self) -> bool {
        // SAFETY: contexto válido; chamada na thread de render.
        let flags = unsafe { sys::mpv_render_context_update(self.ctx) };
        flags & sys::mpv_render_update_flag_MPV_RENDER_UPDATE_FRAME as u64 != 0
    }

    fn render(&self, fbo: i32, w: i32, h: i32) -> Result<(), String> {
        let mut target = sys::mpv_opengl_fbo {
            fbo,
            w,
            h,
            internal_format: 0,
        };
        // 0: o mpv já entrega a primeira linha como o topo da imagem, que é o
        // que o egui espera ao amostrar a textura.
        let mut flip: c_int = 0;
        // 0: não bloquear esperando o horário de exibição do quadro.
        let mut block: c_int = 0;
        let mut params = [
            sys::mpv_render_param {
                type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_FBO,
                data: &mut target as *mut _ as *mut c_void,
            },
            sys::mpv_render_param {
                type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_FLIP_Y,
                data: &mut flip as *mut _ as *mut c_void,
            },
            sys::mpv_render_param {
                type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME,
                data: &mut block as *mut _ as *mut c_void,
            },
            sys::mpv_render_param {
                type_: 0,
                data: std::ptr::null_mut(),
            },
        ];
        // SAFETY: parâmetros válidos durante a chamada; contexto GL ativo.
        let err = unsafe { sys::mpv_render_context_render(self.ctx, params.as_mut_ptr()) };
        if err < 0 {
            Err(mpv_error(err))
        } else {
            Ok(())
        }
    }
}

impl Drop for RenderCtx {
    /// Precisa rodar com o contexto GL ativo.
    fn drop(&mut self) {
        // SAFETY: remove o callback antes de liberar o contexto e o closure.
        unsafe {
            sys::mpv_render_context_set_update_callback(self.ctx, None, std::ptr::null_mut());
            sys::mpv_render_context_free(self.ctx);
        }
        self.callback = None;
    }
}

fn mpv_error(code: c_int) -> String {
    // SAFETY: mpv_error_string devolve uma string estática.
    unsafe { CStr::from_ptr(sys::mpv_error_string(code)) }
        .to_string_lossy()
        .into_owned()
}

/// Textura de destino + framebuffer onde o mpv desenha.
struct Target {
    fbo: glow::Framebuffer,
    texture_id: egui::TextureId,
    width: i32,
    height: i32,
}

/// Estado preenchido pela thread de eventos do mpv.
#[derive(Default)]
struct Shared {
    width: AtomicI64,
    height: AtomicI64,
    /// fps do vídeo (bits de f64; 0 = desconhecido).
    fps_bits: AtomicU64,
    /// Duração do vídeo em segundos (bits de f64; 0 = desconhecida).
    duration_bits: AtomicU64,
    /// Posição no vídeo em segundos (bits de f64; NaN = desconhecida).
    time_pos_bits: AtomicU64,
    /// As medidas (tamanho, fps, duração) já são as do vídeo atual. Falso da
    /// troca (`load`) até o vídeo novo abrir: nesse meio-tempo, o mpv ainda
    /// manda as do anterior misturadas com as do novo.
    fresh: AtomicBool,
    error: Mutex<Option<String>>,
    stop: AtomicBool,
}

const OBSERVE_DWIDTH: u64 = 1;
const OBSERVE_DHEIGHT: u64 = 2;
const OBSERVE_FPS: u64 = 3;
const OBSERVE_DURATION: u64 = 4;
const OBSERVE_TIME_POS: u64 = 5;
const REPLY_LOADFILE: u64 = 10;

/// IMPORTANTE: a thread de render (a da interface) nunca faz chamadas
/// síncronas ao mpv (get/set_property, command). Na troca de arquivo o núcleo
/// do mpv espera a thread de render desenhar o quadro; uma chamada síncrona
/// nesse momento trava as duas até o timeout interno de 200ms do mpv (era o
/// que deixava a troca de vídeo com ~1s). Por isso os comandos são assíncronos
/// e o tamanho do vídeo chega por `mpv_observe_property` numa thread de eventos.
pub struct Player {
    /// Liberado antes do `mpv` (ver `Drop`).
    render: Option<RenderCtx>,
    mpv: Arc<Mpv>,
    shared: Arc<Shared>,
    events: Option<std::thread::JoinHandle<()>>,
    gl: Arc<glow::Context>,
    target: Option<Target>,
    texture: Option<glow::Texture>,
    speed: f64,
    display_fps: f64,
    paused: bool,
    /// Linux sem driver NVIDIA (ver [`hwdec_for`]).
    no_nvidia: bool,
    decoding: Decoding,
    smooth: bool,
}

impl Player {
    /// `driver`: a janela que conduz o vídeo (a que chama `render`). Recebe os
    /// avisos de quadro novo; muda para a janela de projeção ao projetar.
    pub fn new(
        gl: Arc<glow::Context>,
        get_proc: GetProcAddress,
        egui_ctx: egui::Context,
        driver: Arc<Mutex<egui::ViewportId>>,
        decoding: Decoding,
        smooth: bool,
    ) -> Result<Self, String> {
        let no_nvidia =
            cfg!(target_os = "linux") && !std::path::Path::new("/proc/driver/nvidia").exists();
        let hwdec = hwdec_for(decoding, no_nvidia);
        let (sync, interpolation) = smooth_options(smooth);
        let mpv = Mpv::with_initializer(|init| {
            init.set_option("vo", "libmpv")?;
            init.set_option("hwdec", hwdec)?;
            // Sem driver NVIDIA, o mpv ainda tentaria a interop CUDA e imprimiria
            // "Cannot load libcuda.so.1"
            if no_nvidia {
                init.set_option("gpu-hwdec-interop", "vaapi")?;
            }
            init.set_option("loop-file", "inf")?;
            init.set_option("mute", "yes")?;
            init.set_option("audio", "no")?;
            init.set_option("osc", "no")?;
            init.set_option("input-default-bindings", "no")?;
            init.set_option("terminal", "no")?;
            init.set_option("video-sync", sync.to_str().unwrap_or("audio"))?;
            init.set_option("interpolation", interpolation)?;
            init.set_option("tscale", "oversample")?;
            init.set_option("vf", vf_for(hwdec))?;
            Ok(())
        })
        .map_err(|e| format!("Falha ao iniciar o libmpv: {}", e))?;
        let mpv = Arc::new(mpv);

        // Registro do mpv (placa de vídeo, versão do OpenGL, erros) num
        // arquivo, para diagnosticar máquinas onde o vídeo não aparece. Pedido
        // antes do contexto de render, que é quando o mpv conta qual é a placa.
        // O `log-file` do mpv grava também o nível de depuração, com linhas a
        // cada quadro; aqui só até o "v" (verboso).
        let log = log_path().and_then(|path| {
            let _ = std::fs::create_dir_all(path.parent()?);
            std::fs::File::create(&path).ok()
        });
        if log.is_some() {
            // SAFETY: handle válido; nível é C string estática.
            unsafe { sys::mpv_request_log_messages(mpv.ctx.as_ptr(), c"v".as_ptr()) };
        }

        let mut render = RenderCtx::new(&mpv, get_proc)
            .map_err(|e| format!("Falha ao criar o contexto de render do mpv: {}", e))?;

        // Chamado em thread do mpv a cada novo quadro: pede repaint da janela
        // condutora, que é quem renderiza o quadro na textura.
        let ctx = egui_ctx.clone();
        let cb_driver = driver.clone();
        render.set_update_callback(move || {
            ctx.request_repaint_of(*cb_driver.lock().unwrap());
        });

        let h = mpv.ctx.as_ptr();
        // SAFETY: handle válido; nomes são C strings estáticas.
        unsafe {
            sys::mpv_observe_property(
                h,
                OBSERVE_DWIDTH,
                c"dwidth".as_ptr(),
                sys::mpv_format_MPV_FORMAT_INT64,
            );
            sys::mpv_observe_property(
                h,
                OBSERVE_DHEIGHT,
                c"dheight".as_ptr(),
                sys::mpv_format_MPV_FORMAT_INT64,
            );
            sys::mpv_observe_property(
                h,
                OBSERVE_FPS,
                c"container-fps".as_ptr(),
                sys::mpv_format_MPV_FORMAT_DOUBLE,
            );
            sys::mpv_observe_property(
                h,
                OBSERVE_DURATION,
                c"duration".as_ptr(),
                sys::mpv_format_MPV_FORMAT_DOUBLE,
            );
            sys::mpv_observe_property(
                h,
                OBSERVE_TIME_POS,
                c"time-pos".as_ptr(),
                sys::mpv_format_MPV_FORMAT_DOUBLE,
            );
        }

        let shared = Arc::new(Shared::default());
        let events = {
            let mpv = mpv.clone();
            let shared = shared.clone();
            std::thread::Builder::new()
                .name("mpv-eventos".into())
                .spawn(move || event_loop(&mpv, &shared, &egui_ctx, &driver, log))
                .map_err(|e| format!("Falha ao criar a thread de eventos: {}", e))?
        };

        Ok(Player {
            render: Some(render),
            mpv,
            shared,
            events: Some(events),
            gl,
            target: None,
            texture: None,
            speed: 1.0,
            display_fps: 0.0,
            paused: false,
            no_nvidia,
            decoding,
            smooth,
        })
    }

    fn handle(&self) -> *mut sys::mpv_handle {
        self.mpv.ctx.as_ptr()
    }

    /// Último erro de reprodução (ex.: arquivo que não abre), se houver.
    pub fn last_error(&self) -> Option<String> {
        self.shared.error.lock().unwrap().clone()
    }

    /// Troca o vídeo (assíncrono: não bloqueia a interface).
    pub fn load(&mut self, path: &Path) {
        *self.shared.error.lock().unwrap() = None;
        // As medidas do vídeo anterior não valem para o novo: até ele abrir,
        // `fresh` falso (a barra continua com os dados do anterior e troca
        // tudo de uma vez). A duração zera, para o modo emenda e a barra de
        // progresso esperarem a do novo.
        self.shared.fresh.store(false, Ordering::Relaxed);
        self.shared.duration_bits.store(0, Ordering::Relaxed);
        self.shared
            .time_pos_bits
            .store(f64::NAN.to_bits(), Ordering::Relaxed);
        let Ok(path) = CString::new(path.to_string_lossy().as_bytes()) else {
            *self.shared.error.lock().unwrap() = Some("Caminho de vídeo inválido".into());
            return;
        };
        let mut args = [
            c"loadfile".as_ptr(),
            path.as_ptr(),
            c"replace".as_ptr(),
            std::ptr::null(),
        ];
        // SAFETY: argumentos válidos durante a chamada (o mpv os copia).
        let err =
            unsafe { sys::mpv_command_async(self.handle(), REPLY_LOADFILE, args.as_mut_ptr()) };
        if err < 0 {
            *self.shared.error.lock().unwrap() =
                Some(format!("Falha ao abrir o vídeo: {}", mpv_error(err)));
        }
    }

    /// Para o vídeo e fecha o arquivo (no Windows, um arquivo aberto não pode
    /// ir para a lixeira).
    pub fn stop(&mut self) {
        let mut args = [c"stop".as_ptr(), std::ptr::null()];
        // SAFETY: argumentos válidos durante a chamada (o mpv os copia).
        unsafe { sys::mpv_command(self.handle(), args.as_mut_ptr()) };
    }

    pub fn set_speed(&mut self, speed: f64) {
        if (self.speed - speed).abs() > f64::EPSILON && self.set_double(c"speed", speed) {
            self.speed = speed;
        }
    }

    /// Pausa ou continua (a galeria pausa o vídeo grande enquanto aberta).
    pub fn set_pause(&mut self, pause: bool) {
        if self.paused == pause {
            return;
        }
        let mut value: c_int = pause.into();
        // SAFETY: o mpv copia o valor antes de retornar.
        let err = unsafe {
            sys::mpv_set_property_async(
                self.handle(),
                0,
                c"pause".as_ptr(),
                sys::mpv_format_MPV_FORMAT_FLAG,
                &mut value as *mut c_int as *mut c_void,
            )
        };
        if err >= 0 {
            self.paused = pause;
        }
    }

    /// Troca a decodificação (configurações, aba Vídeo). Vale na hora: o mpv
    /// reabre o decodificador sem reabrir o vídeo.
    pub fn set_decoding(&mut self, decoding: Decoding) {
        if self.decoding == decoding {
            return;
        }
        let hwdec = hwdec_for(decoding, self.no_nvidia);
        let (Ok(vf), Ok(hwdec)) = (CString::new(vf_for(hwdec)), CString::new(hwdec)) else {
            return;
        };
        // O filtro antes: trocar o hwdec já reabre o decodificador com ele
        if self.set_string(c"vf", &vf) && self.set_string(c"hwdec", &hwdec) {
            self.decoding = decoding;
        }
    }

    /// Liga ou desliga a suavização do movimento (ver [`smooth_options`]).
    pub fn set_smooth(&mut self, smooth: bool) {
        if self.smooth == smooth {
            return;
        }
        let (sync, interpolation) = smooth_options(smooth);
        if self.set_string(c"video-sync", sync) && self.set_flag(c"interpolation", interpolation) {
            self.smooth = smooth;
        }
    }

    /// Frequência da tela onde o vídeo é exibido (necessária para a suavização).
    pub fn set_display_fps(&mut self, hz: f64) {
        if hz > 0.0
            && (self.display_fps - hz).abs() > 0.01
            && self.set_double(c"display-fps-override", hz)
        {
            self.display_fps = hz;
        }
    }

    /// Duração do vídeo atual em segundos, se conhecida.
    pub fn duration(&self) -> Option<f64> {
        let d = f64::from_bits(self.shared.duration_bits.load(Ordering::Relaxed));
        (d > 0.0).then_some(d)
    }

    /// Posição no vídeo atual em segundos, se conhecida.
    pub fn position(&self) -> Option<f64> {
        let pos = f64::from_bits(self.shared.time_pos_bits.load(Ordering::Relaxed));
        (pos >= 0.0).then_some(pos)
    }

    /// Pula para `secs` (do começo do vídeo), no quadro exato. Assíncrono.
    pub fn seek_exact(&mut self, secs: f64) {
        let Ok(target) = CString::new(format!("{secs:.3}")) else {
            return;
        };
        let mut args = [
            c"seek".as_ptr(),
            target.as_ptr(),
            c"absolute+exact".as_ptr(),
            std::ptr::null(),
        ];
        // SAFETY: argumentos válidos durante a chamada (o mpv os copia).
        unsafe { sys::mpv_command_async(self.handle(), 0, args.as_mut_ptr()) };
    }

    /// fps do vídeo atual, se conhecido.
    pub fn fps(&self) -> Option<f64> {
        let fps = f64::from_bits(self.shared.fps_bits.load(Ordering::Relaxed));
        (fps > 0.0).then_some(fps)
    }

    /// `set_property` assíncrono de texto.
    fn set_string(&self, name: &CStr, value: &CStr) -> bool {
        let mut ptr = value.as_ptr();
        // SAFETY: o mpv copia o texto antes de retornar.
        let err = unsafe {
            sys::mpv_set_property_async(
                self.handle(),
                0,
                name.as_ptr(),
                sys::mpv_format_MPV_FORMAT_STRING,
                &mut ptr as *mut *const c_char as *mut c_void,
            )
        };
        err >= 0
    }

    /// `set_property` assíncrono de sim/não.
    fn set_flag(&self, name: &CStr, value: bool) -> bool {
        let mut value: c_int = value.into();
        // SAFETY: o mpv copia o valor antes de retornar.
        let err = unsafe {
            sys::mpv_set_property_async(
                self.handle(),
                0,
                name.as_ptr(),
                sys::mpv_format_MPV_FORMAT_FLAG,
                &mut value as *mut c_int as *mut c_void,
            )
        };
        err >= 0
    }

    /// `set_property` assíncrono (nunca bloqueia a thread de render).
    fn set_double(&self, name: &CStr, value: f64) -> bool {
        let mut value = value;
        // SAFETY: o mpv copia o valor antes de retornar.
        let err = unsafe {
            sys::mpv_set_property_async(
                self.handle(),
                0,
                name.as_ptr(),
                sys::mpv_format_MPV_FORMAT_DOUBLE,
                &mut value as *mut f64 as *mut c_void,
            )
        };
        err >= 0
    }

    /// Tamanho do vídeo atual (após rotação/aspecto), se já conhecido.
    /// Se as medidas (tamanho, fps, duração) já são as do vídeo atual (veja
    /// `Shared::fresh`).
    pub fn measures_fresh(&self) -> bool {
        self.shared.fresh.load(Ordering::Relaxed)
    }

    pub fn video_size(&self) -> Option<(i32, i32)> {
        let w = self.shared.width.load(Ordering::Relaxed);
        let h = self.shared.height.load(Ordering::Relaxed);
        (w > 0 && h > 0).then_some((w as i32, h as i32))
    }

    /// Cria a textura do vídeo (precisa do `Frame`, que só a janela principal
    /// tem), para que qualquer janela possa conduzir o vídeo depois.
    pub fn prepare(&mut self, frame: &mut eframe::Frame) {
        if self.target.is_none() {
            self.ensure_target(Some(frame), 16, 16);
        }
    }

    /// Textura e tamanho do vídeo atual, para o egui desenhar.
    pub fn video(&self) -> Option<(egui::TextureId, egui::Vec2)> {
        let t = self.target.as_ref()?;
        let (w, h) = self.video_size()?;
        Some((t.texture_id, egui::vec2(w as f32, h as f32)))
    }

    /// Deve ser chamado pela janela condutora, com o contexto GL do eframe ativo
    /// (dentro do `ui` de uma janela). Desenha o quadro novo (se houver) na
    /// textura e devolve a textura e o tamanho do vídeo para o egui desenhar.
    ///
    /// `frame` só é necessário na primeira chamada, para registrar a textura no
    /// egui; depois o render funciona também a partir das janelas de projeção.
    pub fn render(
        &mut self,
        frame: Option<&mut eframe::Frame>,
    ) -> Option<(egui::TextureId, egui::Vec2)> {
        let size = self.video_size();
        let new_frame = self.render.as_ref()?.has_new_frame();

        // Sempre que o mpv pedir, desenhar (ele espera o render mesmo durante a
        // troca de arquivo). Sem tamanho conhecido ainda, usa a textura atual
        // (ou uma pequena provisória na primeira vez).
        let (w, h) = size
            .or_else(|| self.target.as_ref().map(|t| (t.width, t.height)))
            .unwrap_or((16, 16));
        let resized = self.ensure_target(frame, w, h);
        if new_frame || resized {
            let t = self.target.as_ref()?;
            if let Err(e) = self
                .render
                .as_ref()?
                .render(t.fbo.0.get() as i32, t.width, t.height)
            {
                eprintln!("⚠️  mpv render: {}", e);
            }
            // O painter do egui não religa o framebuffer padrão sozinho.
            unsafe { self.gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
        }

        self.video()
    }

    /// Cria a textura/FBO na primeira vez e redimensiona o armazenamento quando o
    /// tamanho do vídeo muda (mantendo o mesmo TextureId no egui).
    fn ensure_target(&mut self, frame: Option<&mut eframe::Frame>, w: i32, h: i32) -> bool {
        match &self.target {
            Some(t) if t.width == w && t.height == h => return false,
            // Criar exige o Frame (para registrar a textura no egui)
            None if frame.is_none() => return false,
            _ => {}
        }
        let gl = &self.gl;
        unsafe {
            let texture = match self.texture {
                Some(t) => t,
                None => match gl.create_texture() {
                    Ok(t) => t,
                    Err(e) => {
                        eprintln!("⚠️  Falha ao criar textura: {}", e);
                        return false;
                    }
                },
            };
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_S,
                glow::CLAMP_TO_EDGE as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_T,
                glow::CLAMP_TO_EDGE as i32,
            );
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                w,
                h,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            gl.bind_texture(glow::TEXTURE_2D, None);

            match &mut self.target {
                Some(t) => {
                    t.width = w;
                    t.height = h;
                }
                None => {
                    let fbo = match gl.create_framebuffer() {
                        Ok(f) => f,
                        Err(e) => {
                            eprintln!("⚠️  Falha ao criar framebuffer: {}", e);
                            gl.delete_texture(texture);
                            return false;
                        }
                    };
                    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                    gl.framebuffer_texture_2d(
                        glow::FRAMEBUFFER,
                        glow::COLOR_ATTACHMENT0,
                        glow::TEXTURE_2D,
                        Some(texture),
                        0,
                    );
                    gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                    // O egui passa a ser dono da textura (e a apaga ao encerrar).
                    let Some(frame) = frame else {
                        return false; // já verificado acima
                    };
                    let texture_id = frame.register_native_glow_texture(texture);
                    self.texture = Some(texture);
                    self.target = Some(Target {
                        fbo,
                        texture_id,
                        width: w,
                        height: h,
                    });
                }
            }
            // Começa preta: o conteúdo de uma textura nova é indefinido, e se o
            // mpv não conseguir desenhar aparecia lixo (roxo em algumas placas).
            if let Some(t) = &self.target {
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(t.fbo));
                gl.viewport(0, 0, w, h);
                gl.disable(glow::SCISSOR_TEST);
                gl.clear_color(0.0, 0.0, 0.0, 1.0);
                gl.clear(glow::COLOR_BUFFER_BIT);
                gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            }
        }
        true
    }
}

/// O vídeo não abriu: sem medidas (as do anterior não valem para ele).
fn forget_measures(shared: &Shared) {
    shared.width.store(0, Ordering::Relaxed);
    shared.height.store(0, Ordering::Relaxed);
    shared.fps_bits.store(0, Ordering::Relaxed);
    shared.duration_bits.store(0, Ordering::Relaxed);
    shared.fresh.store(true, Ordering::Relaxed);
}

/// Thread que lê os eventos do mpv (a única que chama `mpv_wait_event`).
fn event_loop(
    mpv: &Mpv,
    shared: &Shared,
    egui_ctx: &egui::Context,
    driver: &Mutex<egui::ViewportId>,
    mut log: Option<std::fs::File>,
) {
    let h = mpv.ctx.as_ptr();
    let start = std::time::Instant::now();
    let mut logged = 0usize;
    // Mudanças de propriedade/erros: acorda a janela condutora e a principal (HUD)
    let wake = || {
        egui_ctx.request_repaint_of(*driver.lock().unwrap());
        egui_ctx.request_repaint_of(egui::ViewportId::ROOT);
    };
    while !shared.stop.load(Ordering::SeqCst) {
        // SAFETY: handle válido enquanto `mpv` (Arc) estiver vivo.
        let ev = unsafe { &*sys::mpv_wait_event(h, -1.0) };
        match ev.event_id {
            sys::mpv_event_id_MPV_EVENT_SHUTDOWN => break,
            sys::mpv_event_id_MPV_EVENT_PROPERTY_CHANGE => {
                // SAFETY: para PROPERTY_CHANGE, `data` é um mpv_event_property.
                let prop = unsafe { &*(ev.data as *const sys::mpv_event_property) };
                let int = || {
                    if prop.format == sys::mpv_format_MPV_FORMAT_INT64 {
                        unsafe { *(prop.data as *const i64) }
                    } else {
                        0
                    }
                };
                let double = || {
                    if prop.format == sys::mpv_format_MPV_FORMAT_DOUBLE {
                        unsafe { *(prop.data as *const f64) }
                    } else {
                        0.0
                    }
                };
                // Até o vídeo novo abrir, as mudanças podem ser do anterior (o
                // FILE_LOADED lê as do novo)
                let measure = matches!(
                    ev.reply_userdata,
                    OBSERVE_DWIDTH | OBSERVE_DHEIGHT | OBSERVE_FPS | OBSERVE_DURATION
                );
                if measure && !shared.fresh.load(Ordering::Relaxed) {
                    continue;
                }
                match ev.reply_userdata {
                    OBSERVE_DWIDTH => shared.width.store(int(), Ordering::Relaxed),
                    OBSERVE_DHEIGHT => shared.height.store(int(), Ordering::Relaxed),
                    OBSERVE_FPS => shared.fps_bits.store(double().to_bits(), Ordering::Relaxed),
                    OBSERVE_DURATION => shared
                        .duration_bits
                        .store(double().to_bits(), Ordering::Relaxed),
                    // Muda a cada quadro, que já pede o desenho da janela
                    // condutora: não precisa acordar ninguém
                    OBSERVE_TIME_POS => {
                        let pos = if prop.format == sys::mpv_format_MPV_FORMAT_DOUBLE {
                            double()
                        } else {
                            f64::NAN
                        };
                        shared.time_pos_bits.store(pos.to_bits(), Ordering::Relaxed);
                        continue;
                    }
                    _ => {}
                }
                wake();
            }
            sys::mpv_event_id_MPV_EVENT_LOG_MESSAGE => {
                if let Some(file) = log.as_mut() {
                    // SAFETY: para LOG_MESSAGE, `data` é um mpv_event_log_message
                    // com C strings válidas até o próximo mpv_wait_event.
                    let msg = unsafe { &*(ev.data as *const sys::mpv_event_log_message) };
                    let text = |p: *const c_char| unsafe { CStr::from_ptr(p) }.to_string_lossy();
                    let line = format!(
                        "[{:9.3}][{}][{}] {}",
                        start.elapsed().as_secs_f64(),
                        text(msg.level),
                        text(msg.prefix),
                        text(msg.text)
                    );
                    logged += line.len();
                    if logged > LOG_LIMIT
                        || std::io::Write::write_all(file, line.as_bytes()).is_err()
                    {
                        // Parou de gravar: o mpv não precisa mais mandar
                        log = None;
                        // SAFETY: handle válido; nível é C string estática.
                        unsafe { sys::mpv_request_log_messages(h, c"no".as_ptr()) };
                    }
                }
            }
            sys::mpv_event_id_MPV_EVENT_COMMAND_REPLY
                if ev.reply_userdata == REPLY_LOADFILE && ev.error < 0 =>
            {
                *shared.error.lock().unwrap() =
                    Some(format!("Falha ao abrir o vídeo: {}", mpv_error(ev.error)));
                forget_measures(shared);
                wake();
            }
            // O vídeo novo abriu (ou mudou de tamanho): lê as medidas na hora.
            // O mpv só avisa (PROPERTY_CHANGE) quando o valor muda: dois
            // vídeos seguidos com a mesma resolução não teriam aviso.
            sys::mpv_event_id_MPV_EVENT_FILE_LOADED
            | sys::mpv_event_id_MPV_EVENT_VIDEO_RECONFIG => {
                let get_int = |name: &CStr| {
                    let mut v: i64 = 0;
                    // SAFETY: handle válido; `v` vive durante a chamada.
                    let err = unsafe {
                        sys::mpv_get_property(
                            h,
                            name.as_ptr(),
                            sys::mpv_format_MPV_FORMAT_INT64,
                            &mut v as *mut i64 as *mut std::ffi::c_void,
                        )
                    };
                    if err >= 0 {
                        v
                    } else {
                        0
                    }
                };
                // Na troca, o mpv manda uma reconfiguração antes de abrir o novo
                // e o FILE_LOADED, os dois ainda com o dwidth do vídeo anterior;
                // o `width` (o do arquivo) só existe quando o novo abriu. Então:
                // sem `width`, nada (as medidas ainda são do anterior); no
                // FILE_LOADED, o `width`; nas reconfigurações seguintes, o
                // dwidth (o tamanho exibido).
                let file = (get_int(c"width"), get_int(c"height"));
                if file.0 <= 0 || file.1 <= 0 {
                    continue;
                }
                let (w, hh) = if ev.event_id == sys::mpv_event_id_MPV_EVENT_FILE_LOADED {
                    file
                } else {
                    (get_int(c"dwidth"), get_int(c"dheight"))
                };
                if w > 0 && hh > 0 {
                    shared.width.store(w, Ordering::Relaxed);
                    shared.height.store(hh, Ordering::Relaxed);
                }
                let mut fps: f64 = 0.0;
                // SAFETY: handle válido; `fps` vive durante a chamada.
                let err = unsafe {
                    sys::mpv_get_property(
                        h,
                        c"container-fps".as_ptr(),
                        sys::mpv_format_MPV_FORMAT_DOUBLE,
                        &mut fps as *mut f64 as *mut std::ffi::c_void,
                    )
                };
                if err >= 0 && fps > 0.0 {
                    shared.fps_bits.store(fps.to_bits(), Ordering::Relaxed);
                }
                let mut duration: f64 = 0.0;
                // SAFETY: idem.
                let err = unsafe {
                    sys::mpv_get_property(
                        h,
                        c"duration".as_ptr(),
                        sys::mpv_format_MPV_FORMAT_DOUBLE,
                        &mut duration as *mut f64 as *mut std::ffi::c_void,
                    )
                };
                if err >= 0 && duration > 0.0 {
                    shared
                        .duration_bits
                        .store(duration.to_bits(), Ordering::Relaxed);
                }
                shared.fresh.store(true, Ordering::Relaxed);
                wake();
            }
            sys::mpv_event_id_MPV_EVENT_END_FILE => {
                // SAFETY: para END_FILE, `data` é um mpv_event_end_file.
                let end = unsafe { &*(ev.data as *const sys::mpv_event_end_file) };
                if end.reason == sys::mpv_end_file_reason_MPV_END_FILE_REASON_ERROR {
                    *shared.error.lock().unwrap() = Some(format!(
                        "Falha ao reproduzir o vídeo: {}",
                        mpv_error(end.error)
                    ));
                    forget_measures(shared);
                    wake();
                }
            }
            _ => {}
        }
    }
}

impl Drop for Player {
    /// Precisa rodar com o contexto GL ativo (o app chama no `on_exit`).
    fn drop(&mut self) {
        // 1) encerra a thread de eventos
        self.shared.stop.store(true, Ordering::SeqCst);
        // SAFETY: handle válido; acorda o mpv_wait_event da outra thread.
        unsafe { sys::mpv_wakeup(self.handle()) };
        if let Some(t) = self.events.take() {
            let _ = t.join();
        }
        // 2) contexto de render (libera recursos GL do mpv); o `mpv` é liberado
        //    depois, automaticamente, quando o último Arc cair
        drop(self.render.take());
        // 3) nosso framebuffer (a textura pertence ao egui)
        if let Some(t) = self.target.take() {
            unsafe { self.gl.delete_framebuffer(t.fbo) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodificacao_escolhida() {
        // Linux com Intel/AMD: sempre VA-API (com cópia, a não ser no direto)
        assert_eq!(hwdec_for(Decoding::Automatico, true), "vaapi-copy");
        assert_eq!(hwdec_for(Decoding::Direto, true), "vaapi");
        assert_eq!(hwdec_for(Decoding::Copia, true), "vaapi-copy");
        assert_eq!(hwdec_for(Decoding::Processador, true), "no");
        // NVIDIA ou Windows
        assert_eq!(hwdec_for(Decoding::Direto, false), "auto-safe");
        assert_eq!(hwdec_for(Decoding::Copia, false), "auto-copy-safe");
        let auto = if cfg!(windows) {
            "auto-copy-safe"
        } else {
            "auto-safe"
        };
        assert_eq!(hwdec_for(Decoding::Automatico, false), auto);
    }
}
