//! Integração com o eframe: janela principal, player e janelas de projeção.
//!
//! O vídeo é conduzido por uma única janela (a "condutora"): ela recebe os
//! avisos de quadro novo do mpv e renderiza o quadro na textura compartilhada.
//! Sem projeção é a janela principal; projetando é a (primeira) janela de
//! projeção, que fica sempre visível em tela cheia. Assim a projeção não depende
//! da janela principal, que o eframe deixa de redesenhar quando ela fica coberta
//! (e que, redesenhada junto, dividiria o vsync com a projeção). Durante a
//! projeção a janela principal vira uma prévia redesenhada ~10x por segundo.

use crate::fonts::LazyCatalog;
use crate::monitors::{self, Monitor};
use crate::player::Player;
use crate::state::{Action, AppState};
use crate::style::FontChoice;
use crate::view::{self, Scene};
use eframe::egui;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Intervalo de redesenho da janela principal enquanto projeta.
const PREVIEW_INTERVAL: Duration = Duration::from_millis(100);

/// Tempo que o aviso de troca de borda/sombra fica na tela.
const TOAST_DURATION: Duration = Duration::from_millis(1500);

/// Estado do app compartilhado entre a janela principal e as de projeção.
struct Core {
    state: AppState,
    player: Option<Player>,
    player_error: Option<String>,
    loaded: Option<usize>,
    monitors: Vec<Monitor>,
    monitor_error: Option<String>,
    selected: Vec<bool>,
    projecting: bool,
    show_monitor_panel: bool,
    projection_error: Option<String>,
    /// Janela condutora (também lida pela thread do mpv).
    driver: Arc<Mutex<egui::ViewportId>>,
    /// A janela principal foi minimizada por estar sob a projeção.
    root_minimized: bool,
    show_font_panel: bool,
    font_search: String,
    /// Passos pendentes na lista de fontes (↑ ↓), aplicados pela janela.
    font_nav: isize,
    /// Fontes do sistema, procuradas na primeira vez que a janela abre.
    catalog: Option<LazyCatalog>,
    /// Fonte já carregada no egui (para recarregar só quando muda).
    applied_font: Option<FontChoice>,
    font_error: Option<String>,
    /// Aviso rápido na janela principal e quando apareceu.
    toast: Option<(String, Instant)>,
}

/// O `Core` guarda recursos OpenGL e do mpv que não são `Send`. As closures das
/// janelas deferred precisam ser `Send + Sync`, mas o eframe (nativo) executa a
/// janela principal e todas as deferred na thread principal do event loop, que
/// é a única que acessa o `Core`.
struct CoreCell(Mutex<Core>);

// SAFETY: ver o comentário de `CoreCell`: só é acessado da thread principal.
unsafe impl Send for CoreCell {}
// SAFETY: idem.
unsafe impl Sync for CoreCell {}

impl CoreCell {
    fn lock(&self) -> MutexGuard<'_, Core> {
        self.0.lock().unwrap()
    }
}

fn projection_id(monitor: &Monitor) -> egui::ViewportId {
    egui::ViewportId::from_hash_of(("projecao", monitor.index))
}

impl Core {
    fn projection_monitors(&self) -> impl Iterator<Item = &Monitor> {
        self.monitors
            .iter()
            .zip(&self.selected)
            .filter(|(_, s)| **s)
            .map(|(m, _)| m)
    }

    fn projection_ids(&self) -> Vec<egui::ViewportId> {
        if !self.projecting {
            return Vec::new();
        }
        self.projection_monitors().map(projection_id).collect()
    }

    /// A janela principal está num monitor que está recebendo a projeção?
    fn root_under_projection(&self, ctx: &egui::Context) -> bool {
        if !self.projecting {
            return false;
        }
        let (rect, ppp) = ctx.input(|i| {
            let v = i.viewport();
            (v.outer_rect, v.native_pixels_per_point.unwrap_or(1.0))
        });
        let root_monitor = rect.and_then(|r| {
            let c = r.center() * ppp; // em pixels físicos, como os monitores
            self.monitors.iter().position(|m| {
                c.x >= m.x as f32
                    && c.x < (m.x + m.width as i32) as f32
                    && c.y >= m.y as f32
                    && c.y < (m.y + m.height as i32) as f32
            })
        });
        match root_monitor {
            Some(i) => self.selected.get(i).copied().unwrap_or(false),
            // Sem como saber: com um monitor só, a projeção certamente o cobre
            None => self.monitors.len() <= 1,
        }
    }

    /// Projetando: a primeira janela de projeção; senão a principal.
    fn driver_id(&self) -> egui::ViewportId {
        self.projection_ids()
            .first()
            .copied()
            .unwrap_or(egui::ViewportId::ROOT)
    }

    fn handle(&mut self, ctx: &egui::Context, action: Action) {
        if self.state.apply(action) {
            if matches!(action, Action::NextLyricsEffect | Action::PrevLyricsEffect) {
                let label = self.state.style().effect_label();
                self.toast = Some((format!("Letra: {}", label), Instant::now()));
                ctx.request_repaint_of(egui::ViewportId::ROOT);
            }
            return;
        }
        match action {
            Action::ToggleProjection => {
                if self.projecting {
                    self.projecting = false;
                } else if self.selected.iter().any(|s| *s) {
                    self.projecting = true;
                    self.projection_error = None;
                } else {
                    self.projection_error =
                        Some("Nenhum monitor selecionado para projeção (tecla M)".into());
                }
            }
            Action::StopProjection => self.projecting = false,
            Action::Escape if self.projecting => self.projecting = false,
            Action::Escape => {
                ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close)
            }
            Action::ToggleMonitorPanel => self.show_monitor_panel = !self.show_monitor_panel,
            Action::PrevFont => self.font_nav -= 1,
            Action::NextFont => self.font_nav += 1,
            Action::ToggleFontPanel => {
                self.show_font_panel = !self.show_font_panel;
                self.font_nav = 0;
                if self.show_font_panel && self.catalog.is_none() {
                    self.catalog = Some(LazyCatalog::start(ctx));
                }
            }
            _ => {}
        }
    }

    /// Carrega no egui a fonte da letra quando ela muda.
    fn sync_fonts(&mut self, ctx: &egui::Context) {
        let font = &self.state.style().font;
        if *font != self.applied_font {
            self.font_error = view::setup_fonts(ctx, font.as_ref()).err();
            self.applied_font = font.clone();
        }
    }

    /// Mantém o mpv tocando o vídeo atual na velocidade certa.
    fn sync_player(&mut self) {
        let Some(player) = self.player.as_mut() else {
            return;
        };
        if self.loaded != Some(self.state.index()) {
            self.loaded = Some(self.state.index());
            if let Some(path) = self.state.current_path() {
                player.load(&path);
            }
        }
        player.set_speed(self.state.playback_speed());
    }

    /// Trabalho de cada quadro de uma janela: aplica as ações, mantém o player
    /// em dia e, se esta for a janela condutora, renderiza o quadro do vídeo.
    /// Devolve a cena a desenhar.
    fn tick(
        &mut self,
        ctx: &egui::Context,
        actions: Vec<Action>,
        mut frame: Option<&mut eframe::Frame>,
    ) -> Scene {
        for a in actions {
            self.handle(ctx, a);
        }
        self.sync_fonts(ctx);
        self.sync_player();

        let driver = self.driver_id();
        *self.driver.lock().unwrap() = driver;
        let is_driver = ctx.viewport_id() == driver;

        if let (Some(player), Some(frame)) = (self.player.as_mut(), frame.as_deref_mut()) {
            player.prepare(frame);
        }
        let video = match self.player.as_mut() {
            Some(player) if is_driver => {
                // A suavização do mpv precisa da frequência da tela que conduz o
                // vídeo (a do projetor, ao projetar). Sem ela, assume 60 Hz.
                let hz = ctx
                    .input(|i| i.viewport().monitor_refresh_rate)
                    .filter(|hz| *hz > 1.0)
                    .unwrap_or(60.0);
                player.set_display_fps(hz as f64);
                player.render(frame)
            }
            Some(player) => player.video(),
            None => None,
        };

        if is_driver {
            // As outras janelas de projeção mostram o quadro recém-desenhado
            for id in self.projection_ids().into_iter().filter(|id| *id != driver) {
                ctx.request_repaint_of(id);
            }
        }
        Scene::from_state(&self.state, video)
    }
}

pub struct CuratorApp {
    core: Arc<CoreCell>,
}

impl CuratorApp {
    pub fn new(cc: &eframe::CreationContext<'_>, state: AppState) -> Self {
        let applied_font = state.style().font.clone();
        let font_error = view::setup_fonts(&cc.egui_ctx, applied_font.as_ref()).err();
        if let Some(e) = &font_error {
            eprintln!("⚠️  {}", e);
        }

        let driver = Arc::new(Mutex::new(egui::ViewportId::ROOT));
        let (player, player_error) = match (cc.gl.clone(), cc.get_proc_address.clone()) {
            (Some(gl), Some(get_proc)) => {
                match Player::new(gl, get_proc, cc.egui_ctx.clone(), driver.clone()) {
                    Ok(p) => (Some(p), None),
                    Err(e) => (None, Some(e)),
                }
            }
            _ => (None, Some("Contexto OpenGL indisponível".to_string())),
        };
        if let Some(e) = &player_error {
            eprintln!("⚠️  {}", e);
        }

        let (monitors, monitor_error) = match monitors::list() {
            Ok(m) => (m, None),
            Err(e) => {
                eprintln!("⚠️  {}", e);
                (Vec::new(), Some(e))
            }
        };
        for m in &monitors {
            println!("🖥️  {}", m.describe());
        }
        let selected = monitors::default_selection(&monitors);

        let core = Core {
            state,
            player,
            player_error,
            loaded: None,
            monitors,
            monitor_error,
            selected,
            projecting: false,
            show_monitor_panel: false,
            projection_error: None,
            driver,
            root_minimized: false,
            show_font_panel: false,
            font_search: String::new(),
            font_nav: 0,
            catalog: None,
            applied_font,
            font_error,
            toast: None,
        };
        CuratorApp {
            core: Arc::new(CoreCell(Mutex::new(core))),
        }
    }

    fn show_projections(&self, ctx: &egui::Context, core: &Core) {
        for m in core.projection_monitors().filter(|_| core.projecting) {
            let id = projection_id(m);
            let builder = egui::ViewportBuilder::default()
                .with_title(format!("Projeção — {}", m.name))
                .with_decorations(false)
                .with_fullscreen(true)
                .with_monitor(m.index);
            let cell = self.core.clone();
            ctx.show_viewport_deferred(id, builder, move |ui, _class| {
                projection_ui(ui, &cell);
            });
        }
    }
}

/// Conteúdo de cada janela de projeção: só vídeo, escurecimento e letra.
fn projection_ui(ui: &mut egui::Ui, cell: &CoreCell) {
    let ctx = ui.ctx().clone();
    let browsing_fonts = cell.lock().show_font_panel;
    let mut actions = view::input_actions(&ctx, browsing_fonts);
    if ctx.input(|i| i.viewport().close_requested()) {
        actions.push(Action::StopProjection);
    }
    if !actions.is_empty() {
        // A janela principal atualiza a barra (e fecha esta janela, se for o caso)
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }
    let mut core = cell.lock();
    let scene = core.tick(&ctx, actions, None);
    if ctx.viewport_id() == core.driver_id() {
        // A janela condutora da projeção redesenha a cada vsync do projetor: é o
        // ritmo que a suavização do mpv (display-resample) espera, e não depende
        // dos avisos entre threads, que o eframe não entrega de forma confiável
        // para janelas deferred.
        ctx.request_repaint();
    }
    drop(core);
    ctx.set_cursor_icon(egui::CursorIcon::None);
    view::draw_scene(ui.painter(), ui.max_rect(), &scene);
}

impl eframe::App for CuratorApp {
    /// Roda antes de cada `ui` e também quando a janela principal está
    /// escondida (minimizada ou coberta), quando o eframe não chama o `ui`.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut core = self.core.lock();
        // Coberta pela projeção, a janela principal não aparece, e o compositor
        // segura a troca de buffers dela (com vsync) por até ~1s, travando a
        // projeção junto (as janelas são desenhadas na mesma thread). Por isso
        // ela é minimizada enquanto a projeção a cobre, e restaurada depois.
        if !core.root_minimized && core.root_under_projection(ctx) {
            core.root_minimized = true;
            ctx.send_viewport_cmd_to(
                egui::ViewportId::ROOT,
                egui::ViewportCommand::Minimized(true),
            );
        } else if core.root_minimized && !core.projecting {
            core.root_minimized = false;
            ctx.send_viewport_cmd_to(
                egui::ViewportId::ROOT,
                egui::ViewportCommand::Minimized(false),
            );
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let cell = self.core.clone();
        let mut core = cell.lock();

        let actions = view::input_actions(&ctx, core.show_font_panel);
        let scene = core.tick(&ctx, actions, Some(frame));

        let core = &mut *core;
        let playback_error = core.player.as_ref().and_then(|p| p.last_error());
        let extra_error = core
            .player_error
            .as_deref()
            .or(playback_error.as_deref())
            .or(core.projection_error.as_deref())
            .or(core.font_error.as_deref());
        let fps = core.player.as_ref().and_then(|p| p.fps());
        let mut clicked = view::draw_main(ui, &core.state, &scene, fps, extra_error);
        if core.show_monitor_panel {
            clicked.extend(view::draw_monitor_panel(
                &ctx,
                &mut core.show_monitor_panel,
                &core.monitors,
                core.monitor_error.as_deref(),
                &mut core.selected,
                core.projecting,
            ));
        }
        if core.show_font_panel {
            let changed = view::draw_font_panel(
                &ctx,
                &mut core.show_font_panel,
                core.catalog.as_ref().and_then(|c| c.get()),
                &mut core.font_search,
                core.state.style(),
                std::mem::take(&mut core.font_nav),
            );
            if let Some(style) = changed {
                core.state.set_style(style);
                ctx.request_repaint();
            }
        }
        if let Some((text, since)) = &core.toast {
            match TOAST_DURATION.checked_sub(since.elapsed()) {
                Some(left) => {
                    view::draw_toast(&ctx, text);
                    ctx.request_repaint_after(left);
                }
                None => core.toast = None,
            }
        }
        if !clicked.is_empty() {
            for a in clicked {
                core.handle(&ctx, a);
            }
            ctx.request_repaint();
        }

        if core.projecting {
            // Prévia: a projeção é que conduz o vídeo
            ctx.request_repaint_after(PREVIEW_INTERVAL);
        }
        self.show_projections(&ctx, core);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Libera o mpv e os recursos GL enquanto o contexto ainda está ativo.
        self.core.lock().player = None;
    }
}
