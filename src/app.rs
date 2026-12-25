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
use crate::state::{Action, AppState, DisplayMode};
use crate::style::{FontChoice, LyricsStyle};
use crate::view::{self, Scene};
use eframe::egui;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Intervalo de redesenho da janela principal enquanto projeta.
const PREVIEW_INTERVAL: Duration = Duration::from_millis(100);

/// Tempo que os avisos rápidos (estilo, tamanho, slide…) ficam na tela.
const TOAST_DURATION: Duration = Duration::from_millis(1500);

/// Estado do app compartilhado entre a janela principal e as de projeção.
struct Core {
    state: AppState,
    player: Option<Player>,
    player_error: Option<String>,
    /// Índice do vídeo carregado no mpv.
    loaded: Option<usize>,
    /// Quando o vídeo atual começou a abrir (veja `held_index`).
    load_started: Instant,
    /// O vídeo que a tela mostra (contador, nome, dados, marcações): na
    /// troca, o anterior, até o novo abrir (veja `held_index`).
    shown_idx: Option<usize>,
    /// Janela condutora (também lida pela thread do mpv).
    driver: Arc<Mutex<egui::ViewportId>>,
    projection: Projection,
    panels: Panels,
    slides: Slides,
    gallery: GalleryRuntime,
    /// Fontes do sistema, procuradas na primeira vez que a janela abre.
    catalog: Option<LazyCatalog>,
    /// Fonte já carregada no egui (para recarregar só quando muda).
    applied_font: Option<FontChoice>,
    font_error: Option<String>,
    /// Aviso rápido na janela principal e quando apareceu.
    toast: Option<(String, Instant)>,
    /// O aviso atual fica até a próxima tecla, clique ou rolagem (ver
    /// [`Core::toast_until_interaction`]), em vez de sumir sozinho.
    toast_sticky: bool,
    /// Análise dos vídeos rodando e o último erro dela.
    analysis_job: Option<crate::colors::AnalysisJob>,
    analysis_error: Option<String>,
    /// Ver se há vídeos sem análise (ao abrir a pasta ou quando a lista
    /// muda) e, conforme as configurações, analisar ou perguntar.
    analysis_check: bool,
    /// Perguntando se analisa os vídeos novos (modo "perguntar antes").
    analysis_prompt: bool,
    /// Vigia a pasta para ver vídeos copiados ou apagados com o app aberto.
    watch: Option<crate::watch::FolderWatch>,
    /// Janela de escolher pasta aberta (Ctrl+O): a resposta chega por aqui.
    folder_pick: Option<mpsc::Receiver<Option<PathBuf>>>,
    /// Shift segurado na janela com o foco (e qual é ela): todas as janelas
    /// espiam as informações juntas, não só a que recebe o teclado.
    peek: Option<egui::ViewportId>,
    /// Diagnóstico das telas (Ctrl+M liga, Ctrl+M ou Esc desliga): todas as
    /// janelas mostram a identificação da própria tela no lugar do vídeo.
    identify: bool,
    /// Menu de teclas aberto (t), mostrado em todas as janelas.
    menu: view::Menu,
    /// Na projeção com a tela simulada: ela no tamanho real, em pixels (r),
    /// em vez de na mesma proporção, o maior possível.
    simulated_exact: bool,
    /// A busca pelo nome de antes do /, para o Esc voltar a ela.
    search_before: Option<String>,
    /// Espiar sempre, como se o Shift estivesse segurado
    /// (`VIDEO_CURATOR_PEEK=1`): para tirar capturas de tela.
    always_peek: bool,
    /// Tamanho do arquivo do vídeo atual (lido uma vez por vídeo).
    file_size: Option<(PathBuf, Option<u64>)>,
    /// Os últimos dados mostrados do vídeo tocando: na troca, continuam até
    /// o mpv ter os do novo, e aí mudam todos juntos (sem piscar nem misturar
    /// os dois vídeos).
    shown_info: Option<view::VideoInfo>,
    /// Configurações do app (Ctrl+,), gravadas na pasta de configuração.
    settings: crate::settings::Settings,
    /// Cópia mais leve sendo gravada (Shift+C).
    compress: Option<crate::compress::CompressJob>,
    /// Modo emenda (j) e quando o j foi apertado.
    seam: Option<(crate::seam::Seam, Instant)>,
}

/// Monitores e projeção em tela cheia (F11, M).
struct Projection {
    monitors: Vec<Monitor>,
    monitor_error: Option<String>,
    /// Monitores escolhidos para a projeção (mesma ordem de `monitors`).
    selected: Vec<bool>,
    /// Projetando agora.
    active: bool,
    error: Option<String>,
    /// A janela principal foi minimizada por estar sob a projeção.
    root_minimized: bool,
    /// Janelas de projeção com tamanho diferente do monitor: quando foi a
    /// última tentativa de corrigir e quantas já foram (ver `keep_on_monitor`).
    refits: std::collections::HashMap<egui::ViewportId, (Instant, u8)>,
}

impl Projection {
    /// Os monitores escolhidos.
    fn chosen(&self) -> impl Iterator<Item = &Monitor> {
        self.monitors
            .iter()
            .zip(&self.selected)
            .filter(|(_, s)| **s)
            .map(|(m, _)| m)
    }

    /// As janelas de projeção abertas (nenhuma, se não está projetando).
    fn ids(&self) -> Vec<egui::ViewportId> {
        if !self.active {
            return Vec::new();
        }
        self.chosen().map(projection_id).collect()
    }

    /// O monitor onde está o centro da janela de `ctx`, se dá para saber.
    fn monitor_of(&self, ctx: &egui::Context) -> Option<usize> {
        let (rect, ppp) = ctx.input(|i| {
            let v = i.viewport();
            (v.outer_rect, v.native_pixels_per_point.unwrap_or(1.0))
        });
        rect.and_then(|r| {
            let c = r.center() * ppp; // em pixels físicos, como os monitores
            self.monitors.iter().position(|m| {
                c.x >= m.x as f32
                    && c.x < (m.x + m.width as i32) as f32
                    && c.y >= m.y as f32
                    && c.y < (m.y + m.height as i32) as f32
            })
        })
    }

    /// A tela com que comparar o vídeo (proporção e resolução), em pixels
    /// físicos: numa janela de projeção, o monitor dela; na principal, o
    /// primeiro projetor, se está projetando, senão o monitor onde ela está.
    fn screen_for(&self, ctx: &egui::Context) -> Option<(i32, i32)> {
        let id = ctx.viewport_id();
        let size = |m: &Monitor| (m.width as i32, m.height as i32);
        if let Some(m) = self.chosen().find(|m| projection_id(m) == id) {
            return Some(size(m));
        }
        if let Some(m) = self.chosen().next().filter(|_| self.active) {
            return Some(size(m));
        }
        if let Some(i) = self.monitor_of(ctx) {
            return Some(size(&self.monitors[i]));
        }
        // Sem a lista de monitores: o que o egui sabe do monitor desta janela
        self.viewport_monitor_size(ctx)
    }

    /// Nome e tamanho (pixels físicos) do monitor onde está a janela de
    /// `ctx`, para o diagnóstico das telas (Ctrl+M).
    fn identify(&self, ctx: &egui::Context) -> (String, Option<(i32, i32)>) {
        let id = ctx.viewport_id();
        let monitor = self
            .chosen()
            .find(|m| projection_id(m) == id)
            .or_else(|| self.monitor_of(ctx).map(|i| &self.monitors[i]));
        match monitor {
            Some(m) => (
                format!("Monitor {} · {}", m.index + 1, m.name),
                Some((m.width as i32, m.height as i32)),
            ),
            None => ("Esta tela".to_string(), self.viewport_monitor_size(ctx)),
        }
    }

    /// O que o egui sabe do monitor da janela de `ctx`, em pixels físicos.
    fn viewport_monitor_size(&self, ctx: &egui::Context) -> Option<(i32, i32)> {
        ctx.input(|i| {
            let v = i.viewport();
            let ppp = v.native_pixels_per_point.unwrap_or(1.0);
            v.monitor_size
                .map(|s| ((s.x * ppp).round() as i32, (s.y * ppp).round() as i32))
        })
    }

    /// A janela de projeção de `ctx` cobre o monitor dela? No Windows, com
    /// monitores de orientação (ou escala) diferentes, a tela cheia às vezes
    /// sai com o tamanho de outro monitor (um monitor em pé recebe a janela
    /// deitada). Se o tamanho não bate, pede de novo a tela cheia naquele
    /// monitor: uma vez por segundo, no máximo 5 vezes.
    fn keep_on_monitor(&mut self, ctx: &egui::Context) {
        let id = ctx.viewport_id();
        let Some(m) = self.chosen().find(|m| projection_id(m) == id).cloned() else {
            return;
        };
        let (inner, ppp) = ctx.input(|i| {
            let v = i.viewport();
            (v.inner_rect, v.native_pixels_per_point.unwrap_or(1.0))
        });
        let Some(inner) = inner else {
            return;
        };
        let (w, h) = (inner.width() * ppp, inner.height() * ppp);
        let (mw, mh) = (m.width as f32, m.height as f32);
        let same_orientation = (w >= h) == (mw >= mh);
        let close = (w - mw).abs() <= mw * 0.1 && (h - mh).abs() <= mh * 0.1;
        if same_orientation && close {
            return;
        }
        // A primeira tentativa espera 1 s: a janela pode estar se ajustando
        let (last, tries) = self.refits.entry(id).or_insert((Instant::now(), 0));
        if last.elapsed() < Duration::from_secs(1) || *tries >= 5 {
            ctx.request_repaint_after(Duration::from_secs(1));
            return;
        }
        *last = Instant::now();
        *tries += 1;
        eprintln!(
            "🖥️  Projeção em {} com {}×{} em vez de {}×{}: refazendo a tela cheia ({}ª vez)",
            m.name, w as i32, h as i32, m.width, m.height, tries
        );
        ctx.send_viewport_cmd(egui::ViewportCommand::SetMonitor(m.index));
    }

    /// A janela principal (`ctx`) está num monitor que recebe a projeção?
    fn covers_root(&self, ctx: &egui::Context) -> bool {
        if !self.active {
            return false;
        }
        match self.monitor_of(ctx) {
            Some(i) => self.selected.get(i).copied().unwrap_or(false),
            // Sem como saber: com um monitor só, a projeção certamente o cobre
            None => self.monitors.len() <= 1,
        }
    }
}

/// As janelas sobre o vídeo: quais estão abertas e o estado de cada uma.
#[derive(Default)]
struct Panels {
    monitor: bool,
    font: bool,
    /// Filtros (f): avaliação, tipo e cor.
    filter: bool,
    text: bool,
    /// Apagar os excluídos (Shift+X).
    purge: bool,
    /// Configurações (Ctrl+,) e a aba escolhida nela.
    settings: bool,
    settings_tab: view::SettingsTab,
    /// Janela de atalhos (? ou F1). Fica fora da regra de uma janela por
    /// vez: abre por cima da que estiver aberta, e o Esc a fecha primeiro.
    /// Abrir outra janela a fecha (`close_all`).
    help: bool,
    /// Busca e frase de teste da janela de fonte.
    font_ui: view::FontPanelUi,
    /// Passos pendentes na lista de fontes (↑ ↓), aplicados pela janela.
    font_nav: isize,
    /// Rolar a lista até a fonte atual (ao abrir, assim que houver catálogo).
    font_scroll: bool,
    /// Pôr o cursor no editor de texto no próximo quadro (ao abrir com t e).
    focus_text: bool,
    /// Texto em edição na janela de texto: só vai para a tela com Ctrl+S;
    /// fechar de outro jeito descarta.
    text_draft: Option<String>,
    /// O que a janela de apagar vai apagar: calculado ao abrir e de novo
    /// depois de cada marcação, não a cada quadro (consulta o disco para cada
    /// vídeo).
    purge_plan: Option<crate::curation::PurgePlan>,
}

impl Panels {
    fn any_open(&self) -> bool {
        self.font
            || self.filter
            || self.text
            || self.monitor
            || self.purge
            || self.settings
            || self.help
    }

    /// Abre ou fecha a janela de `field`. Abrir fecha as outras: só uma fica
    /// aberta por vez, para as teclas (↑ ↓, números, texto) terem um dono só.
    /// Devolve se ela ficou aberta.
    fn toggle(&mut self, field: fn(&mut Panels) -> &mut bool) -> bool {
        let open = !*field(self);
        self.close_all();
        *field(self) = open;
        open
    }

    fn close_all(&mut self) {
        self.monitor = false;
        self.font = false;
        self.filter = false;
        self.text = false;
        self.purge = false;
        self.settings = false;
        self.help = false;
    }
}

/// Os slides da letra (blocos separados por linha em branco) e o temporizador.
/// O estado é único, então todas as janelas mostram o mesmo slide.
struct Slides {
    /// Texto cujos slides estão passando (ao mudar, volta ao primeiro).
    text: String,
    /// Slide exibido e desde quando (para o temporizador).
    index: usize,
    since: Instant,
    /// Troca automática (t t). Começa ligada.
    timer: bool,
    /// Temporizador suspenso (no modo emenda, para a letra não trocar
    /// enquanto se olha a volta do loop), sem mudar o `timer`.
    suspended: bool,
}

impl Slides {
    fn new() -> Self {
        Slides {
            text: String::new(),
            index: 0,
            since: Instant::now(),
            timer: true,
            suspended: false,
        }
    }

    /// Suspende ou retoma o temporizador. Ao retomar, a contagem recomeça
    /// (o slide atual fica o intervalo inteiro antes de trocar).
    fn suspend(&mut self, suspended: bool) {
        if self.suspended && !suspended {
            self.since = Instant::now();
        }
        self.suspended = suspended;
    }

    /// Slide a exibir agora: (texto, índice, total). Com o temporizador
    /// ligado, avança a cada `slide_interval_secs`; quando o texto muda, volta
    /// ao primeiro.
    fn current(&mut self, ctx: &egui::Context, style: &LyricsStyle) -> (String, usize, usize) {
        if style.text != self.text {
            self.text = style.text.clone();
            self.index = 0;
            self.since = Instant::now();
        }
        let slides = crate::style::split_slides(&style.text);
        let total = slides.len();
        if total <= 1 {
            self.index = 0;
            return (slides.into_iter().next().unwrap_or_default(), 0, total);
        }
        if self.timer && !self.suspended {
            let interval = Duration::from_secs_f64(style.slide_interval_secs.max(0.5));
            if self.since.elapsed() >= interval {
                self.index += 1;
                self.since = Instant::now();
            }
            // Garante o redesenho na hora da troca, mesmo sem quadro novo do vídeo
            let left = interval.saturating_sub(self.since.elapsed());
            ctx.request_repaint_after(left);
        }
        self.index %= total;
        (slides[self.index].clone(), self.index, total)
    }

    /// Próximo (`delta` 1) ou anterior (-1) slide, à mão: desliga o
    /// temporizador. Devolve (slide, total) para o aviso, se há mais de um.
    fn step(&mut self, style: &LyricsStyle, delta: isize) -> Option<(usize, usize)> {
        let total = crate::style::split_slides(&style.text).len();
        if total <= 1 {
            return None;
        }
        self.index = (self.index as isize + delta).rem_euclid(total as isize) as usize;
        self.since = Instant::now();
        self.timer = false;
        Some((self.index + 1, total))
    }

    /// t t: liga/desliga o temporizador (e recomeça a contagem).
    fn toggle_timer(&mut self) {
        self.timer = !self.timer;
        self.since = Instant::now();
    }
}

/// A galeria em funcionamento: os quadrinhos tocando e a geração de prévias.
#[derive(Default)]
struct GalleryRuntime {
    /// Quadrinhos tocando, enquanto a galeria está aberta.
    cells: Option<crate::gallery::Gallery>,
    /// Geração das prévias que faltam e o último erro dela.
    job: Option<crate::gallery::PreviewJob>,
    error: Option<String>,
    /// Largura (em pixels) dos quadrinhos na janela condutora.
    cell_px: f32,
    /// Medidas dos vídeos da pasta (para a taxa de bits na galeria).
    probes: Option<crate::gallery::Probes>,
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
    /// Projetando: a primeira janela de projeção; senão a principal.
    fn driver_id(&self) -> egui::ViewportId {
        self.projection
            .ids()
            .first()
            .copied()
            .unwrap_or(egui::ViewportId::ROOT)
    }

    /// Aplica uma ação: as de negócio vão para o `AppState` (seguidas do
    /// aviso rápido, se houver); as de interface (janelas, projeção, slides)
    /// são tratadas aqui.
    fn handle(&mut self, ctx: &egui::Context, action: Action) {
        if self.state.apply(action) {
            self.panels.purge_plan = None; // as marcações podem ter mudado
            self.toast_after(ctx, action);
            return;
        }
        match action {
            Action::ToggleProjection => {
                if self.projection.active {
                    self.projection.active = false;
                } else if self.projection.selected.iter().any(|s| *s) {
                    self.projection.active = true;
                    self.projection.error = None;
                } else {
                    self.projection.error =
                        Some("Nenhum monitor selecionado para projeção (tecla m)".into());
                }
            }
            Action::StopProjection => self.projection.active = false,
            Action::ToggleSimulation => {
                self.settings.simular_tela = !self.settings.simular_tela;
                self.save_settings();
                let (w, h) = self.settings.resolucao_simulada;
                let msg = if self.settings.simular_tela {
                    format!("Vendo como na tela simulada, {w}×{h} (v volta à tela real)")
                } else {
                    "Vendo na tela real (v simula a outra tela)".to_string()
                };
                self.toast(ctx, msg);
                self.repaint_everywhere(ctx);
            }
            Action::ToggleSimulatedSize => {
                // Como na janela de monitores: dá para escolher antes de
                // projetar; só vale na projeção
                let msg = match self.settings.simulated() {
                    None => "r: só com a tela simulada ligada (v)".to_string(),
                    Some((w, h)) => {
                        self.simulated_exact = !self.simulated_exact;
                        let size = if self.simulated_exact {
                            format!("no tamanho real ({w}×{h} pixels)")
                        } else {
                            format!("{w}×{h}, o maior possível")
                        };
                        let later = if self.projection.active {
                            ""
                        } else {
                            " (vale na projeção, F11)"
                        };
                        format!("Tela simulada {size}{later}")
                    }
                };
                self.toast(ctx, msg);
            }
            // Esc sai primeiro do diagnóstico das telas (Ctrl+M), que cobre tudo
            Action::Escape if self.identify => self.identify = false,
            // Esc fecha primeiro a lista de atalhos, voltando à janela de baixo
            Action::Escape if self.panels.help => self.panels.help = false,
            // Esc fecha primeiro a janela aberta; depois sai da galeria (ou
            // volta a ela, se o vídeo foi aberto por lá); depois para a
            // projeção. Nunca fecha o app (isso é com Alt+F4, de qualquer tela)
            Action::Escape if self.panels.font => self.panels.font = false,
            Action::Escape if self.panels.filter => self.panels.filter = false,
            Action::Escape if self.panels.purge => self.panels.purge = false,
            Action::Escape if self.panels.text => self.panels.text = false,
            Action::Escape if self.panels.monitor => self.panels.monitor = false,
            Action::Escape if self.panels.settings => self.panels.settings = false,
            Action::Escape if self.analysis_prompt => self.analysis_prompt = false,
            // Sai do modo emenda e volta ao loop normal
            Action::Escape if self.seam.is_some() => self.seam = None,
            // Da galeria volta ao vídeo; do vídeo aberto pela galeria, volta a ela
            Action::Escape if self.state.gallery => self.state.gallery = false,
            Action::Escape if self.state.from_gallery => {
                self.state.gallery = true;
                self.state.from_gallery = false;
            }
            Action::Escape if self.projection.active => self.projection.active = false,
            Action::Escape => {}
            Action::ToggleIdentify => {
                self.identify = !self.identify;
                self.repaint_everywhere(ctx);
            }
            Action::ToggleMonitorPanel => {
                self.panels.toggle(|p| &mut p.monitor);
            }
            // Só com a janela de monitores aberta; número sem monitor não faz nada
            Action::ToggleMonitor(n) if self.panels.monitor => {
                if let Some(sel) = n
                    .checked_sub(1)
                    .and_then(|i| self.projection.selected.get_mut(i))
                {
                    *sel = !*sel;
                }
            }
            Action::ToggleMonitor(_) => {}
            Action::PrevFont => self.panels.font_nav -= 1,
            Action::NextFont => self.panels.font_nav += 1,
            Action::NextSlide | Action::PrevSlide => {
                let delta = if action == Action::NextSlide { 1 } else { -1 };
                let timer_was_on = self.slides.timer;
                if let Some((slide, total)) = self.slides.step(self.state.style(), delta) {
                    let note = if timer_was_on {
                        " · temporizador desligado"
                    } else {
                        ""
                    };
                    self.toast(ctx, format!("Slide {} de {}{}", slide, total, note));
                }
            }
            Action::ToggleSlideTimer => {
                self.slides.toggle_timer();
                let msg = if self.slides.timer {
                    format!(
                        "Temporizador dos slides ligado ({})",
                        secs_label(self.state.style().slide_interval_secs)
                    )
                } else {
                    "Temporizador dos slides desligado".to_string()
                };
                self.toast(ctx, msg);
            }
            // O menu é mais uma janela: abrir fecha a que estiver aberta
            Action::OpenTextMenu => {
                self.panels.close_all();
                self.set_menu(ctx, view::Menu::Text);
            }
            Action::CloseMenu => self.set_menu(ctx, view::Menu::None),
            Action::StartIntervalInput => {
                // Começa com o valor atual, selecionado: Enter o confirma, e o
                // primeiro número digitado o substitui
                let now = view::fmt_number(self.state.style().slide_interval_secs);
                self.set_menu(ctx, view::Menu::Interval(view::TextField::with(now)));
            }
            Action::StartSearch => {
                // A busca de antes fica guardada para o Esc voltar a ela
                self.panels.close_all();
                self.search_before = self.state.name_filter().map(str::to_string);
                // Uma busca já ligada vem selecionada, como no intervalo
                let now = self.search_before.clone().unwrap_or_default();
                self.set_menu(ctx, view::Menu::Search(view::TextField::with(now)));
            }
            Action::FieldChar(_)
            | Action::FieldBackspace
            | Action::FieldDelete
            | Action::FieldCursor(_) => {
                let (field, search) = match &mut self.menu {
                    view::Menu::Search(f) => (f, true),
                    view::Menu::Interval(f) => (f, false),
                    _ => return,
                };
                match action {
                    // A busca: até 60 letras
                    Action::FieldChar(c) if search => field.insert(c, 60),
                    // O intervalo: até 5, com uma vírgula só
                    Action::FieldChar(c) => {
                        let c = if c == '.' { ',' } else { c };
                        if !(c == ',' && !field.selected && field.text.contains(',')) {
                            field.insert(c, 5);
                        }
                    }
                    Action::FieldBackspace => field.backspace(),
                    Action::FieldDelete => field.delete(),
                    Action::FieldCursor(m) => field.move_cursor(m),
                    _ => {}
                }
                if search && !matches!(action, Action::FieldCursor(_)) {
                    let text = field.text.clone();
                    self.state.set_name_filter(Some(text));
                }
                self.repaint_everywhere(ctx);
            }
            Action::SearchConfirm => self.set_menu(ctx, view::Menu::None),
            Action::SearchCancel => {
                let before = self.search_before.take();
                self.state.set_name_filter(before);
                self.set_menu(ctx, view::Menu::None);
            }
            Action::IntervalConfirm => {
                let typed = match &self.menu {
                    view::Menu::Interval(f) => f.text.replace(',', "."),
                    _ => String::new(),
                };
                self.set_menu(ctx, view::Menu::None);
                match typed.parse::<f64>() {
                    Ok(secs) if (0.5..=600.0).contains(&secs) => {
                        let mut style = self.state.style().clone();
                        style.slide_interval_secs = secs;
                        self.state.set_style(style);
                        self.slides.timer = true;
                        self.slides.since = Instant::now();
                        self.toast(
                            ctx,
                            format!("Slides a cada {} · temporizador ligado", secs_label(secs)),
                        );
                    }
                    _ if typed.is_empty() => {}
                    _ => self.toast(ctx, "Intervalo inválido (de 0,5 a 600 s)".to_string()),
                }
            }
            Action::ToggleTextPanel => {
                let open = self.panels.toggle(|p| &mut p.text);
                self.panels.focus_text = open;
                if open {
                    self.panels.text_draft = Some(self.state.style().text.clone());
                }
            }
            Action::Compress => self.start_compress(ctx, crate::compress::Kind::Compress),
            Action::Mute => self.start_compress(ctx, crate::compress::Kind::Mute),
            Action::RevealCurrent => {
                if let Some(path) = self.state.current_path() {
                    crate::reveal::reveal(vec![path]);
                }
            }
            Action::RevealFiltered => {
                let paths = self.state.visible_paths();
                let msg = match paths.len() {
                    0 => "Nenhum vídeo passa pelos filtros".to_string(),
                    1 => "Abrindo a pasta com 1 vídeo selecionado".to_string(),
                    n if crate::reveal::selects_many() => {
                        format!("Abrindo a pasta com {n} vídeos selecionados")
                    }
                    n => format!(
                        "Abrindo a pasta ({n} vídeos passam pelos filtros; o \
                         gerenciador de arquivos não seleciona vários de uma vez)"
                    ),
                };
                // O gerenciador de arquivos abre por cima: o aviso espera a volta
                self.toast_until_interaction(ctx, msg);
                crate::reveal::reveal(paths);
            }
            // A lista de atalhos abre por cima da janela aberta, sem fechá-la:
            // é uma consulta no meio de outra coisa (ver `Panels::help`)
            Action::ToggleHelpPanel => self.panels.help = !self.panels.help,
            Action::ToggleSettingsPanel => {
                self.panels.toggle(|p| &mut p.settings);
            }
            Action::ToggleProgress => {
                self.settings.progresso = !self.settings.progresso;
                self.save_settings();
                let on = if self.settings.progresso {
                    "ligada"
                } else {
                    "desligada"
                };
                self.toast(ctx, format!("Barra de progresso {on}"));
            }
            Action::PlaySeam => self.play_seam(ctx),
            Action::TogglePurgePanel if !self.state.has_folder() => {
                self.toast(
                    ctx,
                    "Abra uma pasta de vídeos primeiro (Ctrl+O)".to_string(),
                );
            }
            Action::TogglePurgePanel => {
                self.panels.toggle(|p| &mut p.purge);
                self.panels.purge_plan = None;
            }
            Action::ChangeFolder if self.folder_pick.is_none() => {
                // A janela do sistema bloqueia até ser fechada: roda em outra
                // thread para o vídeo continuar
                let (tx, rx) = mpsc::channel();
                let start = self
                    .state
                    .has_folder()
                    .then(|| self.state.video_dir().to_path_buf());
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(crate::folder::pick(start.as_deref()));
                    ctx.request_repaint_of(egui::ViewportId::ROOT);
                });
                self.folder_pick = Some(rx);
            }
            Action::ToggleFilterPanel => {
                self.panels.toggle(|p| &mut p.filter);
            }
            Action::ToggleFontPanel => {
                self.panels.toggle(|p| &mut p.font);
                self.panels.font_nav = 0;
                self.panels.font_scroll = self.panels.font;
                if self.panels.font && self.catalog.is_none() {
                    self.catalog = Some(LazyCatalog::start(ctx));
                }
            }
            _ => {}
        }
    }

    /// Aviso rápido depois de uma ação do estado (estilo, tamanho, grade,
    /// filtros...).
    fn toast_after(&mut self, ctx: &egui::Context, action: Action) {
        if matches!(action, Action::NextLyricsEffect | Action::PrevLyricsEffect) {
            let label = self.state.style().effect_label();
            self.toast(ctx, format!("Letra: {}", label));
        }
        if let Action::GridZoom(_) = action {
            let (cols, rows) = self.state.grid();
            self.toast(ctx, format!("Grade {}x{}", cols, rows));
            // A próxima vez a galeria abre nesta grade
            if self.settings.galeria != (cols, rows) {
                self.settings.galeria = (cols, rows);
                self.save_settings();
            }
        }
        if action == Action::ToggleFill {
            let msg = if self.state.fill {
                "Vídeo preenchendo a tela (cortando o que sobra)"
            } else {
                "Vídeo no tamanho original (s preenche a tela)"
            };
            self.toast(ctx, msg.to_string());
        }
        if action == Action::ToggleLyrics {
            let msg = if self.state.lyrics_hidden {
                "Letra escondida (l mostra)"
            } else {
                "Letra visível"
            };
            self.toast(ctx, msg.to_string());
        }
        if matches!(action, Action::BiggerLyrics | Action::SmallerLyrics) {
            let size = self.state.style().size_percent();
            self.toast(ctx, format!("Tamanho da letra: {}%", size));
        }
        if matches!(action, Action::NextColorGroup | Action::PrevColorGroup)
            && !self.state.has_analysis()
        {
            self.toast(
                ctx,
                "Cores ainda não analisadas (configurações, Ctrl+,: aba Análise de vídeos)"
                    .to_string(),
            );
        } else if matches!(
            action,
            Action::NextColorGroup
                | Action::PrevColorGroup
                | Action::ClearFilters
                | Action::CycleRatingFilter
                | Action::CycleKindFilter
                | Action::SetRatingFilter(_)
                | Action::SetKindFilter(_)
                | Action::CycleLoopFilter
                | Action::SetLoopFilter(_)
        ) {
            let msg = self.filter_summary();
            self.toast(ctx, msg);
        }
    }

    /// "Favoritos · Fundos · Cor: Azul (12 vídeos)" ou "Todos os vídeos (78)".
    fn filter_summary(&self) -> String {
        use crate::state::{KindFilter, LoopFilter, RatingFilter};
        let (_, total) = self.state.position();
        if !self.state.filtering() {
            return format!("Todos os vídeos ({})", total);
        }
        let mut parts = Vec::new();
        if self.state.rating_filter() != RatingFilter::All {
            parts.push(self.state.rating_filter().label().to_string());
        }
        if self.state.kind_filter() != KindFilter::All {
            parts.push(self.state.kind_filter().label().to_string());
        }
        if self.state.loop_filter() != LoopFilter::All {
            parts.push(self.state.loop_filter().label().to_string());
        }
        if let Some(g) = self.state.color_filter() {
            parts.push(format!("Cor: {}", g));
        }
        if let Some(n) = self.state.name_filter() {
            parts.push(format!("Nome: {}", n));
        }
        match total {
            0 => format!("{}: nenhum vídeo", parts.join(" · ")),
            1 => format!("{} (1 vídeo)", parts.join(" · ")),
            n => format!("{} ({} vídeos)", parts.join(" · "), n),
        }
    }

    /// Para que servem as setas agora (depende da janela aberta).
    fn arrows(&self) -> view::Arrows {
        if self.panels.font {
            view::Arrows::Fonts
        } else if self.panels.filter {
            view::Arrows::Colors
        } else if self.state.gallery {
            view::Arrows::Gallery
        } else {
            view::Arrows::Style
        }
    }

    /// Janela hospedeira das janelas (fonte, texto, filtros, monitores,
    /// apagar): a principal ou, se ela está minimizada sob a projeção em tela
    /// cheia, a projeção condutora. As outras projeções mostram cópias (ver
    /// `panels_role`); só a hospedeira consome os passos das setas.
    fn panels_host(&self) -> egui::ViewportId {
        if self.projection.root_minimized {
            self.driver_id()
        } else {
            egui::ViewportId::ROOT
        }
    }

    /// As janelas aparecem nesta janela? `Some(true)` na hospedeira, que
    /// recebe os passos das setas e o foco do texto; `Some(false)` nas outras
    /// projeções em tela cheia, que mostram uma cópia. A projeção serve para
    /// ver o vídeo na tela de verdade (não para o culto), então as janelas
    /// aparecem em todos os projetores, para quem estiver olhando para eles.
    fn panels_role(&self, id: egui::ViewportId) -> Option<bool> {
        if id == self.panels_host() {
            Some(true)
        } else if self.projection.ids().contains(&id) {
            Some(false)
        } else {
            None
        }
    }

    /// O que todas as janelas (principal e projeções) desenham igual: o vídeo
    /// ou a galeria, a barra, as janelas sobre o vídeo (na hospedeira e
    /// cópias nas projeções) e o aviso rápido. Aplica
    /// os cliques. `show_errors`: mostrar na barra os erros do player, da
    /// projeção e da fonte (só na principal).
    fn draw_screen(&mut self, ui: &mut egui::Ui, scene: &view::Scene, show_errors: bool) {
        let ctx = ui.ctx().clone();
        // Na troca de vídeo, a tela toda continua no anterior até o novo abrir
        let held = self.held_index(&ctx).map(|i| self.state.showing(i));
        if self.identify {
            // Cada janela identifica a própria tela (também a principal
            // durante a projeção) e compara o vídeo com ela
            let mut info = self.video_info(false);
            let (title, screen) = self.projection.identify(&ctx);
            let sim = self.settings.simulated();
            info.simulated = sim;
            // Com a tela simulada, mostra ela (em amarelo), e o título diz qual
            // é o monitor de verdade
            info.screen = sim.or(screen);
            let title = match (sim, screen) {
                (Some(_), Some((w, h))) => format!("Tela simulada · {title} é {w}×{h}"),
                (Some(_), None) => format!("Tela simulada · {title}"),
                (None, _) => title,
            };
            let file = view::identify_file(held.as_ref().unwrap_or(&self.state));
            let file = file.as_ref().map(|(c, n)| (c.as_str(), n.as_str()));
            // Na projeção, dentro do retângulo da tela simulada, como o resto,
            // com o tamanho dele na tela, em pixels: o da tela simulada só no
            // tamanho real (r); ampliada, o de verdade (os selos do vídeo
            // continuam comparando com a simulada)
            let frame = self.simulated_frame(&ctx, ui.max_rect());
            let title = match frame {
                Some((rect, s)) => {
                    let px = rect.size() * ctx.pixels_per_point();
                    let shown = (px.x.round() as i32, px.y.round() as i32);
                    info.screen = Some(shown);
                    if shown == s {
                        title
                    } else {
                        format!("{title} · ampliada de {}×{}", s.0, s.1)
                    }
                }
                None => title,
            };
            in_frame(ui, frame.map(|(rect, _)| rect), |ui| {
                view::draw_identify(ui, &title, &info, sim.is_some(), file)
            });
            return;
        }
        let gallery = self.gallery_view();
        let mut info = self.video_info(gallery.is_some());
        info.screen = self.projection.screen_for(&ctx);
        info.simulated = self.settings.simulated();
        info.simulated_exact = self.projection.active.then_some(self.simulated_exact);
        let playback_error = self.player.as_ref().and_then(|p| p.last_error());
        let extra_error = if show_errors {
            self.player_error
                .as_deref()
                .or(playback_error.as_deref())
                .or(self.projection.error.as_deref())
                .or(self.font_error.as_deref())
        } else {
            None
        };
        let peek = self.always_peek || self.peek.is_some();
        // Na projeção com a tela simulada, tudo (vídeo, letra, barra) cabe
        // num retângulo da tela simulada, com preto em volta: como ficaria
        // na tela do culto
        let frame = self.simulated_frame(&ctx, ui.max_rect());
        if let Some((_, sim)) = frame {
            info.screen = Some(sim);
        }
        let mut clicked = in_frame(ui, frame.map(|(rect, _)| rect), |ui| {
            view::draw_main(
                ui,
                held.as_ref().unwrap_or(&self.state),
                scene,
                gallery.as_ref(),
                peek,
                &info,
                extra_error,
            )
        });
        if let Some(primary) = self.panels_role(ctx.viewport_id()) {
            clicked.extend(self.draw_panels(&ctx, primary));
        }
        if self.menu != view::Menu::None {
            view::draw_menu(
                &ctx,
                &self.menu,
                self.slides.timer,
                self.state.style().slide_interval_secs,
            );
        }
        if let Some((text, since)) = &self.toast {
            if self.toast_sticky || since.elapsed() < TOAST_DURATION {
                view::draw_toast(&ctx, text);
            }
        }
        if show_errors {
            let mut status = Vec::new();
            if let Some(job) = &self.compress {
                status.push(format!(
                    "{} … {:.0}%",
                    job.kind.doing(&job.source),
                    job.progress() * 100.0
                ));
            }
            if let Some((done, total)) = self.analysis_job.as_ref().map(|j| j.progress()) {
                status.push(format!("Analisando os vídeos… {done} de {total}"));
            }
            if !status.is_empty() {
                view::draw_status(&ctx, &status.join("\n"));
            }
        }
        if !clicked.is_empty() {
            for a in clicked {
                self.handle(&ctx, a);
            }
            ctx.request_repaint_of(egui::ViewportId::ROOT);
            ctx.request_repaint();
        }
    }

    fn start_analysis(&mut self, ctx: &egui::Context) {
        self.start_analysis_of(ctx, false);
    }

    /// `from_scratch`: todos os vídeos de novo (botão "Analisar tudo de novo").
    fn start_analysis_of(&mut self, ctx: &egui::Context, from_scratch: bool) {
        // Sem pasta, o caminho vazio seria a pasta de onde o app foi aberto
        if self.analysis_job.is_some() || !self.state.has_folder() {
            return;
        }
        self.analysis_prompt = false;
        self.analysis_error = None;
        let ctx = ctx.clone();
        self.analysis_job = Some(crate::colors::AnalysisJob::start(
            self.state.video_dir().to_path_buf(),
            from_scratch,
            move || ctx.request_repaint_of(egui::ViewportId::ROOT),
        ));
    }

    /// Ao abrir a pasta ou quando a lista de vídeos muda: se há vídeos sem
    /// análise, analisa ou pergunta, conforme as configurações.
    fn check_analysis(&mut self, ctx: &egui::Context) {
        if !self.analysis_check || self.analysis_job.is_some() {
            return;
        }
        self.analysis_check = false;
        if self.state.unanalyzed_count() == 0 {
            return;
        }
        match self.settings.analise_automatica {
            crate::settings::AutoAnalysis::Sempre => self.start_analysis(ctx),
            crate::settings::AutoAnalysis::Perguntar => self.analysis_prompt = true,
            crate::settings::AutoAnalysis::Manual => {}
        }
    }

    /// Vídeos copiados ou apagados na pasta com o app aberto: atualiza a
    /// lista (e a galeria) e vê se há o que analisar.
    fn poll_watch(&mut self, ctx: &egui::Context) {
        if !self.state.has_folder() {
            return;
        }
        let dir = self.state.video_dir().to_path_buf();
        if self.watch.as_ref().is_none_or(|w| w.dir != dir) {
            let ctx = ctx.clone();
            self.watch = Some(crate::watch::FolderWatch::start(
                &dir,
                self.state.video_names(),
                move || ctx.request_repaint_of(egui::ViewportId::ROOT),
            ));
            return;
        }
        let Some(names) = self.watch.as_ref().and_then(|w| w.take_changed()) else {
            return;
        };
        let before = self.state.video_names().len();
        let added = names
            .iter()
            .filter(|n| !self.state.video_names().contains(n))
            .count();
        let removed = before + added - names.len();
        self.state.set_videos(names);
        self.gallery.cells = None;
        self.gallery.job = None;
        self.gallery.probes = None;
        self.panels.purge_plan = None;
        self.analysis_check = true;
        let mut parts = Vec::new();
        if added > 0 {
            parts.push(format!("{added} vídeo(s) novo(s)"));
        }
        if removed > 0 {
            parts.push(format!("{removed} vídeo(s) a menos"));
        }
        if !parts.is_empty() {
            self.toast(ctx, format!("Pasta atualizada: {}", parts.join(", ")));
        }
        self.repaint_all(ctx);
    }

    /// Recebe o resultado da análise de cores, quando terminar.
    fn poll_analysis(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.analysis_job else {
            return;
        };
        let Some(result) = job.take_result() else {
            return;
        };
        let same_folder = job.dir == self.state.video_dir();
        self.analysis_job = None;
        match result {
            // Se a pasta foi trocada no meio, a análise já está gravada na
            // pasta antiga e é carregada quando ela for aberta de novo
            Ok(_) if !same_folder => {}
            Ok((analysis, failed)) => {
                let groups = crate::colors::group_counts(&analysis).len();
                self.state.set_analysis(analysis);
                let cuts = self
                    .state
                    .video_names()
                    .iter()
                    .filter(|n| self.state.loop_cut(n).is_some())
                    .count();
                let mut msg = format!("Vídeos analisados: {} grupos de cor", groups);
                if cuts > 0 {
                    msg += &format!(", {} com corte no loop", cuts);
                }
                if !failed.is_empty() {
                    msg += &format!(" ({} com erro)", failed.len());
                }
                self.toast(ctx, msg);
                // Quais falharam fica nas configurações, aba Análise de vídeos
                if !failed.is_empty() {
                    let mut lines: Vec<String> = failed
                        .iter()
                        .take(5)
                        .map(|(name, e)| format!("• {}: {}", name, e))
                        .collect();
                    if failed.len() > 5 {
                        lines.push(format!("… e mais {}", failed.len() - 5));
                    }
                    self.analysis_error =
                        Some(format!("Não deu para analisar:\n{}", lines.join("\n")));
                }
            }
            Err(e) => self.analysis_error = Some(e),
        }
        self.repaint_all(ctx);
    }

    /// Shift+C: começa a gravar a cópia mais leve do vídeo atual; Shift+S, a
    /// cópia sem som.
    fn start_compress(&mut self, ctx: &egui::Context, kind: crate::compress::Kind) {
        use crate::compress::Kind;
        let Some(name) = self.state.current_name().map(str::to_string) else {
            return;
        };
        let dir = self.state.video_dir().to_path_buf();
        let output = crate::compress::output_name(kind, &name);
        let audio = self.state.sound(&name);
        let msg = if let Some(job) = &self.compress {
            format!("Espere terminar: {}", job.kind.doing(&job.source))
        } else if crate::compress::is_output(kind, &name) {
            match kind {
                Kind::Compress => "Este vídeo já é uma cópia comprimida",
                Kind::Mute => "Este vídeo já é uma cópia sem som",
            }
            .to_string()
        } else if kind == Kind::Mute && audio == Some(false) {
            "Este vídeo não tem som (ou só uma trilha muda)".to_string()
        } else if dir.join(&output).exists() {
            format!("Já existe {}", output)
        } else {
            let ctx = ctx.clone();
            self.compress = Some(crate::compress::CompressJob::start(
                kind,
                &dir,
                &name,
                move || ctx.request_repaint_of(egui::ViewportId::ROOT),
            ));
            format!("{} → {}", kind.doing(&name), output)
        };
        self.toast(ctx, msg);
    }

    /// Terminada a compressão: a cópia herda as marcações do original, a
    /// pasta é recarregada e a cópia passa a ser o vídeo atual, para ser
    /// comparada na projeção.
    fn poll_compress(&mut self, ctx: &egui::Context) {
        let Some(result) = self.compress.as_ref().and_then(|j| j.take_result()) else {
            return;
        };
        let job = self.compress.take().unwrap();
        if let Err(e) = result {
            let what = match job.kind {
                crate::compress::Kind::Compress => "comprimir",
                crate::compress::Kind::Mute => "tirar o som de",
            };
            self.toast(ctx, format!("Não deu para {what} {}: {}", job.source, e));
            return;
        }
        let size = |name: &str| {
            std::fs::metadata(job.dir.join(name))
                .map(|m| view::size_label(m.len()))
                .unwrap_or_default()
        };
        let msg = format!(
            "Pronto: {} ({} → {})",
            job.output,
            size(&job.source),
            size(&job.output)
        );
        // Pasta trocada no meio: a cópia fica lá, sem as marcações
        if job.dir != self.state.video_dir() {
            self.toast(ctx, msg);
            return;
        }
        let mut curation = self.state.curation().clone();
        let mark = curation.mark(&job.source);
        let saved = curation.set_mark(&job.output, mark).and_then(|()| {
            crate::curation::save_curation(&job.dir, &curation).map_err(|e| e.to_string())
        });
        let filter = self.state.color_filter().map(str::to_string);
        self.open_folder(ctx, job.dir.clone());
        if filter
            .as_ref()
            .is_some_and(|f| self.state.color_groups().iter().any(|(g, _)| g == f))
        {
            self.state.set_color_filter(filter);
        }
        self.state.select_name(&job.output);
        if self.state.current_name() != Some(job.output.as_str()) {
            // Escondida pelo filtro de cor (ainda sem análise): fica no original
            self.state.select_name(&job.source);
        }
        match saved {
            Ok(()) => self.toast(ctx, msg),
            Err(e) => self.toast(ctx, format!("{msg}; marcações não copiadas: {e}")),
        }
    }

    /// Manda para a lixeira os vídeos marcados para excluir e recarrega a
    /// pasta, ficando no vídeo atual se ele continuar existindo.
    fn purge(&mut self, ctx: &egui::Context, plan: &crate::curation::PurgePlan) {
        let dir = self.state.video_dir().to_path_buf();
        let current = self.state.current_name().map(str::to_string);
        let filter = self.state.color_filter().map(str::to_string);
        // O mpv segura o arquivo aberto (no Windows, aberto não vai para a
        // lixeira)
        if let Some(player) = self.player.as_mut() {
            player.stop();
        }
        // Os quadrinhos seguram as prévias abertas
        self.gallery.cells = None;
        let mut curation = self.state.curation().clone();
        let result = crate::curation::execute_purge(&dir, &mut curation, plan, |path| {
            // O mpv fecha o arquivo logo depois do stop: tenta mais algumas vezes
            let mut last = String::new();
            for _ in 0..10 {
                match trash::delete(path) {
                    Ok(()) => return Ok(()),
                    Err(e) => last = e.to_string(),
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(last)
        });
        self.open_folder(ctx, dir);
        if filter
            .as_ref()
            .is_some_and(|f| self.state.color_groups().iter().any(|(g, _)| g == f))
        {
            self.state.set_color_filter(filter);
        }
        if let Some(name) = current {
            self.state.select_name(&name);
        }
        let msg = match result {
            Ok(failures) if failures.is_empty() => {
                format!("{} vídeo(s) foram para a lixeira", plan.to_delete.len())
            }
            Ok(failures) => format!(
                "{} vídeo(s) foram para a lixeira; {} falharam (ex.: {}: {})",
                plan.to_delete.len() - failures.len(),
                failures.len(),
                failures[0].0,
                failures[0].1
            ),
            Err(e) => e,
        };
        self.toast(ctx, msg);
    }

    fn repaint_all(&self, ctx: &egui::Context) {
        ctx.request_repaint();
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }

    /// Desenha as janelas abertas e devolve as ações clicadas nelas.
    /// `primary`: a janela hospedeira, que consome os passos das setas, o foco
    /// do texto e a rolagem da lista de fontes. As cópias só acompanham.
    fn draw_panels(&mut self, ctx: &egui::Context, primary: bool) -> Vec<Action> {
        let mut clicked = Vec::new();
        if self.panels.monitor {
            let before = view::SimulatedScreen {
                on: self.settings.simular_tela,
                size: self.settings.resolucao_simulada,
                exact: self.simulated_exact,
            };
            let mut simulated = before;
            clicked.extend(view::draw_monitor_panel(
                ctx,
                &mut self.panels.monitor,
                &self.projection.monitors,
                self.projection.monitor_error.as_deref(),
                &mut self.projection.selected,
                self.projection.active,
                &mut simulated,
            ));
            if simulated != before {
                self.simulated_exact = simulated.exact;
                if (simulated.on, simulated.size) != (before.on, before.size) {
                    self.settings.simular_tela = simulated.on;
                    self.settings.resolucao_simulada = simulated.size;
                    self.save_settings();
                }
                self.repaint_everywhere(ctx);
            }
        }
        if self.panels.text {
            let (_, index, total) = self.slides.current(ctx, self.state.style());
            let draft = self
                .panels
                .text_draft
                .get_or_insert_with(|| self.state.style().text.clone());
            let event = view::draw_text_panel(
                ctx,
                &mut self.panels.text,
                draft,
                primary && std::mem::take(&mut self.panels.focus_text),
                (index, total),
                primary,
            );
            match event {
                Some(view::TextPanelEvent::Save) => {
                    let mut style = self.state.style().clone();
                    style.text = draft.clone();
                    self.state.set_style(style);
                    self.panels.text = false;
                    self.panels.text_draft = None;
                    self.toast(ctx, "Letra salva".to_string());
                    self.repaint_everywhere(ctx);
                }
                Some(view::TextPanelEvent::Discard) => self.panels.text = false,
                None => {}
            }
            self.sync_text_draft(ctx);
        }
        if self.panels.font {
            let catalog = self.catalog.as_ref().and_then(|c| c.get());
            let scroll = if primary {
                let scroll = self.panels.font_scroll && catalog.is_some();
                if scroll {
                    self.panels.font_scroll = false;
                }
                scroll
            } else {
                // A cópia rola a lista quando a fonte muda (ou ao aparecer)
                let seen = egui::Id::unique(("fonte_vista", ctx.viewport_id()));
                let font = self.state.style().font.as_ref().map(|f| f.family.clone());
                let changed = ctx.data_mut(|d| {
                    let last = d.get_temp::<Option<String>>(seen);
                    d.insert_temp(seen, font.clone());
                    last != Some(font)
                });
                changed && catalog.is_some()
            };
            let nav = if primary {
                std::mem::take(&mut self.panels.font_nav)
            } else {
                0
            };
            let changed = view::draw_font_panel(
                ctx,
                &mut self.panels.font,
                catalog,
                &mut self.panels.font_ui,
                self.state.style(),
                nav,
                scroll,
            );
            if let Some(style) = changed {
                self.state.set_style(style);
                self.repaint_all(ctx);
            }
        }
        if self.panels.filter {
            let analyzing = self.analysis_job.as_ref().map(|j| j.progress());
            let event =
                view::draw_filter_panel(ctx, &mut self.panels.filter, &self.state, analyzing);
            match event {
                Some(view::FilterPanelEvent::Pick(filter)) => {
                    self.state.set_color_filter(filter);
                    self.repaint_all(ctx);
                }
                Some(view::FilterPanelEvent::Action(a)) => clicked.push(a),
                None => {}
            }
        }
        if self.panels.purge {
            let (dir, curation) = (self.state.video_dir(), self.state.curation());
            let plan = self
                .panels
                .purge_plan
                .get_or_insert_with(|| crate::curation::plan_purge(dir, curation));
            if view::draw_purge_panel(ctx, &mut self.panels.purge, plan) {
                let plan = self.panels.purge_plan.take().unwrap_or_default();
                self.panels.purge = false;
                self.purge(ctx, &plan);
            }
        }
        if self.panels.settings {
            let status = view::AnalysisStatus {
                running: self.analysis_job.as_ref().map(|j| j.progress()),
                pending: self.state.unanalyzed_count(),
                total: self.state.video_names().len(),
                error: self.analysis_error.as_deref(),
            };
            let event = view::draw_settings_panel(
                ctx,
                &mut self.panels.settings,
                &mut self.panels.settings_tab,
                &self.settings,
                &status,
            );
            match event {
                Some(view::SettingsEvent::Changed(settings)) => {
                    if let Err(e) = crate::settings::save(&settings) {
                        self.toast(ctx, format!("Não deu para gravar as configurações: {e}"));
                    }
                    if let Some(player) = self.player.as_mut() {
                        player.set_decoding(settings.decodificacao);
                        player.set_smooth(settings.suavizacao);
                    }
                    self.settings = settings;
                    self.repaint_all(ctx);
                }
                Some(view::SettingsEvent::AnalyzeNow) => self.start_analysis(ctx),
                Some(view::SettingsEvent::AnalyzeAll) => self.start_analysis_of(ctx, true),
                None => {}
            }
        }
        if self.analysis_prompt {
            match view::draw_analysis_prompt(ctx, self.state.unanalyzed_count()) {
                Some(true) => {
                    self.analysis_prompt = false;
                    self.start_analysis(ctx);
                }
                Some(false) => self.analysis_prompt = false,
                None => {}
            }
        }
        // Por último, para ficar por cima da janela que estiver aberta
        if self.panels.help {
            view::draw_help_panel(ctx, &mut self.panels.help);
        }
        clicked
    }

    /// Recebe a pasta escolhida na janela do sistema, se já houver resposta.
    fn poll_folder_pick(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.folder_pick else {
            return;
        };
        match rx.try_recv() {
            Ok(Some(dir)) => {
                self.folder_pick = None;
                self.open_folder(ctx, dir);
            }
            Ok(None) | Err(mpsc::TryRecvError::Disconnected) => self.folder_pick = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    /// Troca a pasta dos vídeos, mantendo a letra e o modo de exibição.
    fn open_folder(&mut self, ctx: &egui::Context, dir: PathBuf) {
        let curation = match crate::curation::load_curation(&dir) {
            Ok(c) => c,
            Err(e) => {
                self.toast(ctx, e);
                return;
            }
        };
        let analysis = crate::colors::Analysis::load(&dir);
        let state = AppState::new(dir.clone(), curation)
            .with_style(self.state.style().clone())
            .with_analysis(analysis);
        let mut state = state.with_grid_of(&self.state);
        state.display_mode = self.state.display_mode;
        state.lyrics_hidden = self.state.lyrics_hidden;
        state.gallery = self.state.gallery;
        self.gallery.cells = None;
        self.gallery.job = None;
        self.gallery.probes = None;
        self.panels.purge_plan = None;
        self.state = state;
        self.loaded = None;
        self.watch = None;
        self.analysis_check = true;
        self.analysis_prompt = false;
        crate::folder::remember(&dir);
        let name = dir.file_name().unwrap_or(dir.as_os_str()).to_string_lossy();
        let (_, total) = self.state.position();
        self.toast(ctx, format!("Pasta: {} ({} vídeos)", name, total));
    }

    /// Carrega no egui a fonte da letra quando ela muda.
    fn sync_fonts(&mut self, ctx: &egui::Context) {
        let font = &self.state.style().font;
        if *font != self.applied_font {
            self.font_error = view::setup_fonts(ctx, font.as_ref()).err();
            self.applied_font = font.clone();
        }
    }

    /// Redesenha todas as janelas (a principal e as de projeção).
    fn repaint_everywhere(&self, ctx: &egui::Context) {
        self.repaint_all(ctx);
        for p in self.projection.ids() {
            ctx.request_repaint_of(p);
        }
    }

    /// Abre, troca ou fecha o menu de teclas (aparece em todas as janelas).
    /// Grava as configurações (uma mudança feita por tecla ou na janela de
    /// monitores); se não der, avisa no terminal e segue com elas na memória.
    fn save_settings(&self) {
        if let Err(e) = crate::settings::save(&self.settings) {
            eprintln!("⚠️  configurações: {e}");
        }
    }

    /// Na projeção com a tela simulada ligada: o retângulo dela dentro da
    /// janela (`area`) e a resolução simulada. Na janela principal, nenhum: lá
    /// só os selos comparam com ela.
    fn simulated_frame(
        &self,
        ctx: &egui::Context,
        area: egui::Rect,
    ) -> Option<(egui::Rect, (i32, i32))> {
        let sim = self.settings.simulated()?;
        if ctx.viewport_id() == egui::ViewportId::ROOT {
            return None;
        }
        let frame = view::simulated_frame(area, sim, ctx.pixels_per_point(), self.simulated_exact);
        Some((frame, sim))
    }

    fn set_menu(&mut self, ctx: &egui::Context, menu: view::Menu) {
        self.menu = menu;
        self.repaint_everywhere(ctx);
    }

    /// A janela de texto foi fechada sem Ctrl+S (Esc, X, outra janela
    /// aberta): descarta o rascunho, avisando se havia alteração.
    fn sync_text_draft(&mut self, ctx: &egui::Context) {
        if self.panels.text {
            return;
        }
        if let Some(draft) = self.panels.text_draft.take() {
            if draft != self.state.style().text {
                self.toast(ctx, "Alteração da letra descartada".to_string());
            }
        }
    }

    /// Mostra um aviso rápido na janela principal.
    fn toast(&mut self, ctx: &egui::Context, text: String) {
        self.toast = Some((text, Instant::now()));
        self.toast_sticky = false;
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }

    /// Aviso que fica até a próxima interação com o app (tecla, clique ou
    /// rolagem), para quando outra janela abre por cima (o gerenciador de
    /// arquivos) e o aviso sumiria antes de a pessoa voltar.
    fn toast_until_interaction(&mut self, ctx: &egui::Context, text: String) {
        self.toast(ctx, text);
        self.toast_sticky = true;
    }

    /// Tira o aviso que espera a próxima interação, se ela chegou neste
    /// quadro. Chamado antes de tratar as teclas e os cliques, para que um
    /// aviso novo, criado por essa mesma interação, continue na tela.
    fn dismiss_sticky_toast(&mut self, ctx: &egui::Context) {
        if !self.toast_sticky {
            return;
        }
        let interacted = ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Key { pressed: true, .. }
                        | egui::Event::PointerButton { pressed: true, .. }
                        | egui::Event::MouseWheel { .. }
                        | egui::Event::Text(_)
                )
            })
        });
        if interacted {
            self.toast = None;
            self.toast_sticky = false;
        }
    }

    /// Lê o Shift da janela que tem o foco. Só ela recebe o teclado; as outras
    /// usam o que ela leu. Se ela perde o foco, o Shift deixa de valer (não
    /// dá para saber quando ele foi solto).
    fn sync_peek(&mut self, ctx: &egui::Context) {
        let id = ctx.viewport_id();
        let (focused, shift) =
            ctx.input(|i| (i.viewport().focused.unwrap_or(false), i.modifiers.shift));
        let peek = focused && shift && !ctx.text_edit_focused();
        let before = self.peek;
        if peek {
            self.peek = Some(id);
        } else if self.peek == Some(id) || (focused && self.peek.is_some()) {
            self.peek = None;
        }
        if self.peek != before {
            self.repaint_all(ctx);
            for p in self.projection.ids() {
                ctx.request_repaint_of(p);
            }
        }
    }

    /// Abre/fecha os quadrinhos da galeria, gera as prévias que faltam e
    /// mantém tocando os da página atual.
    fn sync_gallery(&mut self, ctx: &egui::Context) {
        if !self.state.has_folder() {
            return;
        }
        let dir = self.state.video_dir().to_path_buf();
        if let Some(job) = &self.gallery.job {
            let ready = job.take_ready();
            if let Some(g) = self.gallery.cells.as_mut().filter(|g| g.dir == job.dir) {
                for name in ready {
                    g.mark_ready(name);
                }
            }
            if let Some(failed) = job.finished() {
                self.gallery.error = failed.first().map(|(name, e)| {
                    if name.is_empty() {
                        e.clone()
                    } else {
                        format!("{} prévia(s) falharam (ex.: {}: {})", failed.len(), name, e)
                    }
                });
                self.gallery.job = None;
            }
        }
        if !self.state.gallery {
            self.gallery.cells = None;
            return;
        }
        if self.gallery.cells.as_ref().is_none_or(|g| g.dir != dir) {
            let names = self.state.video_names();
            self.gallery.cells = Some(crate::gallery::Gallery::new(&dir, names));
            if self.gallery.job.is_none() {
                // Vídeos apagados à mão deixam a prévia para trás
                crate::gallery::remove_orphan_previews(&dir);
                self.gallery.error = None;
                self.gallery.job = crate::gallery::PreviewJob::start_missing(&dir, names);
            }
        }
        if self.gallery.probes.as_ref().is_none_or(|d| d.dir != dir) {
            let ctx = ctx.clone();
            self.gallery.probes = Some(crate::gallery::Probes::start(
                &dir,
                self.state.video_names(),
                move || ctx.request_repaint_of(egui::ViewportId::ROOT),
            ));
        }
        // O tamanho dos quadrinhos vem da janela condutora (a do projetor,
        // ao projetar)
        if ctx.viewport_id() == self.driver_id() {
            let screen = ctx.content_rect();
            let (cols, rows) = self.state.grid();
            let area = view::gallery_area(screen, self.state.display_mode);
            if let Some(cell) = view::grid_cells(area, cols, rows).first() {
                self.gallery.cell_px = cell.width() * ctx.pixels_per_point();
            }
        }
        let wanted: Vec<(String, bool)> = self
            .state
            .gallery_page()
            .items
            .into_iter()
            .map(|(_, name)| {
                let slow = self
                    .state
                    .mark_of(&name)
                    .has_tag(crate::curation::TAG_DEVAGAR);
                (name, slow)
            })
            .collect();
        let size = crate::gallery::Gallery::decode_size(self.gallery.cell_px);
        if let Some(g) = self.gallery.cells.as_mut() {
            g.sync(ctx, &wanted, size);
        }
    }

    /// Na troca de vídeo, o vídeo anterior, que a tela continua mostrando até
    /// o mpv abrir o novo: aí contador, nome, dados e imagem mudam juntos (e
    /// não cada um quando o seu dado chega). Até 1 s, para um vídeo lento ou
    /// com erro não deixar a barra parada. None: mostrar o atual.
    fn held_index(&mut self, ctx: &egui::Context) -> Option<usize> {
        const MAX_HOLD: Duration = Duration::from_secs(1);
        let opening = !self.state.gallery
            && self.state.current_name().is_some()
            && self.player.as_ref().is_some_and(|p| !p.measures_fresh())
            && self.load_started.elapsed() < MAX_HOLD;
        match self.shown_idx {
            Some(i) if opening && i != self.state.index() && i < self.state.video_names().len() => {
                ctx.request_repaint_after(MAX_HOLD.saturating_sub(self.load_started.elapsed()));
                Some(i)
            }
            _ => {
                self.shown_idx = Some(self.state.index());
                None
            }
        }
    }

    /// A página atual da galeria, para desenhar (se ela estiver aberta).
    /// Dados do vídeo atual para a barra. Na galeria o mpv não está tocando
    /// o selecionado: só o tamanho do arquivo.
    fn video_info(&mut self, in_gallery: bool) -> view::VideoInfo {
        if let Some(p) = self.player.as_ref().filter(|_| !in_gallery) {
            if !p.measures_fresh() {
                if let Some(info) = self.shown_info {
                    return info;
                }
            }
        }
        let path = self.state.current_path();
        if self.file_size.as_ref().map(|(p, _)| p) != path.as_ref() {
            self.file_size = path.map(|p| {
                let bytes = std::fs::metadata(&p).ok().map(|m| m.len());
                (p, bytes)
            });
        }
        let bytes = self.file_size.as_ref().and_then(|(_, b)| *b);
        let loop_cut = self
            .state
            .current_name()
            .and_then(|n| self.state.loop_cut(n));
        let audio = self.state.current_name().and_then(|n| self.state.sound(n));
        match self.player.as_ref().filter(|_| !in_gallery) {
            Some(p) => {
                let info = view::VideoInfo {
                    size: p.video_size(),
                    bytes,
                    fps: p.fps(),
                    duration: p.duration(),
                    bitrate_alert: self.settings.alerta_bitrate,
                    loop_cut,
                    audio,
                    // A tela entra depois, conforme a janela
                    ..Default::default()
                };
                self.shown_info = Some(info);
                info
            }
            // Na galeria, as medidas do ffprobe
            None => {
                let measured = self
                    .state
                    .current_name()
                    .and_then(|n| self.gallery.probes.as_ref()?.get(n))
                    .map(|(_, p)| p);
                let probe = measured.unwrap_or_default();
                view::VideoInfo {
                    size: probe.size,
                    bytes,
                    fps: probe.fps,
                    duration: probe.duration,
                    bitrate_alert: self.settings.alerta_bitrate,
                    loop_cut,
                    audio,
                    ..Default::default()
                }
            }
        }
    }

    fn gallery_view(&self) -> Option<view::GalleryView> {
        let g = self.gallery.cells.as_ref()?;
        let page = self.state.gallery_page();
        let generating = self.gallery.job.as_ref().map(|j| j.progress());
        let cells = page
            .items
            .into_iter()
            .map(|(pos, name)| view::GalleryCell {
                pos,
                heavy: self.gallery.probes.as_ref().and_then(|d| {
                    let (bytes, p) = d.get(&name)?;
                    view::VideoInfo {
                        size: p.size,
                        bytes: Some(bytes),
                        fps: p.fps,
                        duration: p.duration,
                        bitrate_alert: self.settings.alerta_bitrate,
                        ..Default::default()
                    }
                    .heavy()
                }),
                audio: self.state.sound(&name) == Some(true),
                loop_cut: self.state.loop_cut(&name).is_some(),
                texture: g.texture(&name),
                pending: !g.is_ready(&name) && generating.is_some(),
                name,
            })
            .collect();
        Some(view::GalleryView {
            cells,
            page: page.page,
            pages: page.pages,
            generating,
            error: self.gallery.error.clone(),
        })
    }

    /// Mantém o mpv tocando o vídeo atual na velocidade certa.
    fn sync_player(&mut self) {
        let Some(player) = self.player.as_mut() else {
            return;
        };
        // Com a galeria aberta o vídeo grande fica parado (e não troca de
        // arquivo a cada passo pela grade)
        if self.state.gallery {
            self.seam = None;
        }
        let held = self.seam.is_some_and(|(s, _)| s.held());
        player.set_pause(self.state.gallery || held);
        if self.state.gallery {
            return;
        }
        // None: nenhum vídeo atual (nenhum passa pelos filtros)
        let current = self.state.current_name().map(|_| self.state.index());
        if self.loaded != current {
            self.loaded = current;
            self.load_started = Instant::now();
            // O modo emenda continua no vídeo novo
            if self.seam.is_some() {
                self.seam = Some((crate::seam::Seam::waiting(), Instant::now()));
            }
            match self.state.current_path() {
                Some(path) => player.load(&path),
                None => player.stop(),
            }
        }
        player.set_speed(self.state.playback_speed());
    }

    /// j: toca a emenda do loop (o fim e o começo do vídeo) e para. Apertado
    /// de novo, toca outra vez.
    fn play_seam(&mut self, ctx: &egui::Context) {
        if self.state.gallery {
            return;
        }
        let Some(player) = self.player.as_mut() else {
            return;
        };
        match player.duration() {
            Some(d) if d >= crate::seam::MIN_DURATION => {
                let seam = crate::seam::Seam::new(d);
                player.seek_exact(seam.start_at());
                self.seam = Some((seam, Instant::now()));
            }
            Some(_) => self.toast(ctx, "Vídeo curto demais para ver a emenda".to_string()),
            None => {}
        }
    }

    /// Avança o modo emenda conforme a posição do vídeo (parando depois da
    /// volta ao começo).
    fn poll_seam(&mut self) {
        let (Some((seam, since)), Some(player)) = (self.seam.as_mut(), self.player.as_mut()) else {
            return;
        };
        if seam.phase == crate::seam::Phase::Waiting {
            // Vídeo novo: toca a emenda dele assim que a duração chegar (um
            // vídeo curto demais toca normal, e o modo segue para o próximo)
            if let Some(d) = player
                .duration()
                .filter(|d| *d >= crate::seam::MIN_DURATION)
            {
                *seam = crate::seam::Seam::new(d);
                *since = Instant::now();
                player.seek_exact(seam.start_at());
            }
            return;
        }
        seam.elapsed = since.elapsed().as_secs_f64();
        seam.phase = seam.step(player.position());
    }

    /// A barra fina embaixo do vídeo: a da emenda no modo emenda, senão a do
    /// vídeo todo se o p estiver ligado.
    fn progress(&self) -> Option<view::Progress> {
        if self.state.gallery {
            return None;
        }
        let player = self.player.as_ref()?;
        let pos = player.position();
        if let Some((seam, _)) = &self.seam {
            return Some(view::Progress {
                fraction: seam.fraction(pos),
                seam: true,
            });
        }
        if !self.settings.progresso {
            return None;
        }
        let duration = player.duration()?;
        Some(view::Progress {
            fraction: (pos? / duration).clamp(0.0, 1.0) as f32,
            seam: false,
        })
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
        self.sync_text_draft(ctx);
        self.sync_peek(ctx);
        self.poll_folder_pick(ctx);
        self.poll_analysis(ctx);
        self.poll_watch(ctx);
        if !self.panels.font {
            self.panels.font_ui.sample = false;
        } else if self.panels.font_ui.only_favorites {
            // Comparando as preferidas: todas no mesmo tamanho
            let mut style = self.state.style().clone();
            if style.size_favorites_like_current() {
                self.state.set_style(style);
                self.repaint_all(ctx);
            }
        }
        self.check_analysis(ctx);
        self.poll_compress(ctx);
        self.sync_fonts(ctx);
        self.poll_seam();
        self.slides.suspend(self.seam.is_some());
        self.sync_player();
        self.sync_gallery(ctx);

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
            for id in self.projection.ids().into_iter().filter(|id| *id != driver) {
                ctx.request_repaint_of(id);
            }
        }
        let mut scene = Scene::from_state(&self.state, video);
        scene.text = self.slides.current(ctx, self.state.style()).0;
        if self.panels.font && self.panels.font_ui.sample {
            scene.text = view::FONT_SAMPLE.to_string();
            scene.show_lyrics = true;
        }
        scene.progress = self.progress();
        scene
    }
}

pub struct CuratorApp {
    core: Arc<CoreCell>,
}

impl CuratorApp {
    pub fn new(cc: &eframe::CreationContext<'_>, state: AppState) -> Self {
        let applied_font = state.style().font.clone();
        let font_error = view::setup_fonts(&cc.egui_ctx, applied_font.as_ref()).err();
        view::setup_visuals(&cc.egui_ctx);
        if let Some(e) = &font_error {
            eprintln!("⚠️  {}", e);
        }

        let settings = crate::settings::load();
        let mut state = state;
        state.set_grid(settings.galeria);
        // Ctrl++ e Ctrl+− são da grade da galeria, não o zoom da interface
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let driver = Arc::new(Mutex::new(egui::ViewportId::ROOT));
        let (player, player_error) = match (cc.gl.clone(), cc.get_proc_address.clone()) {
            (Some(gl), Some(get_proc)) => {
                match Player::new(
                    gl,
                    get_proc,
                    cc.egui_ctx.clone(),
                    driver.clone(),
                    settings.decodificacao,
                    settings.suavizacao,
                ) {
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
            load_started: Instant::now(),
            shown_idx: None,
            driver,
            projection: Projection {
                monitors,
                monitor_error,
                selected,
                active: false,
                error: None,
                root_minimized: false,
                refits: Default::default(),
            },
            panels: Panels::default(),
            slides: Slides::new(),
            gallery: GalleryRuntime {
                cell_px: 480.0,
                ..Default::default()
            },
            catalog: None,
            applied_font,
            font_error,
            toast: None,
            toast_sticky: false,
            analysis_job: None,
            analysis_error: None,
            analysis_check: true,
            analysis_prompt: false,
            watch: None,
            folder_pick: None,
            peek: None,
            identify: false,
            menu: view::Menu::None,
            search_before: None,
            simulated_exact: false,
            always_peek: std::env::var("VIDEO_CURATOR_PEEK").is_ok_and(|v| v == "1"),
            file_size: None,
            shown_info: None,
            compress: None,
            settings,
            seam: None,
        };
        CuratorApp {
            core: Arc::new(CoreCell(Mutex::new(core))),
        }
    }

    fn show_projections(&self, ctx: &egui::Context, core: &Core) {
        for m in core.projection.chosen().filter(|_| core.projection.active) {
            let id = projection_id(m);
            let builder = egui::ViewportBuilder::default()
                .with_title(format!("Projeção — {}", m.name))
                .with_icon(icon())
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

/// O ícone do app (assets/icone.svg, ver scripts/gerar-icones.sh), para a
/// barra de título, a barra de tarefas e o Alt+Tab: o da janela principal e
/// o das projeções. Lido uma vez só.
pub fn icon() -> Arc<egui::IconData> {
    static ICON: std::sync::OnceLock<Arc<egui::IconData>> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        let png = include_bytes!("../assets/icone-256.png");
        Arc::new(eframe::icon_data::from_png_bytes(png).unwrap_or_default())
    })
    .clone()
}

/// Conteúdo de cada janela de projeção: a mesma tela da janela principal
/// (vídeo, letra e, conforme o modo do H, barra ou indicadores).
fn projection_ui(ui: &mut egui::Ui, cell: &CoreCell) {
    let ctx = ui.ctx().clone();
    let (arrows, menu) = {
        let core = cell.lock();
        (core.arrows(), core.menu.clone())
    };
    let actions = view::input_actions(&ctx, arrows, &menu);
    if ctx.input(|i| i.viewport().close_requested()) {
        // Alt+F4 fecha o app de qualquer tela, inclusive do projetor (quem só
        // quer parar a projeção usa o Esc ou o F11)
        ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
    }
    if !actions.is_empty() {
        // A janela principal atualiza a barra (e fecha esta janela, se for o caso)
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }
    let mut core = cell.lock();
    let core = &mut *core;
    let scene = core.tick(&ctx, actions, None);
    core.projection.keep_on_monitor(&ctx);
    if ctx.viewport_id() == core.driver_id() {
        // A janela condutora da projeção redesenha a cada vsync do projetor: é o
        // ritmo que a suavização do mpv (display-resample) espera, e não depende
        // dos avisos entre threads, que o eframe não entrega de forma confiável
        // para janelas deferred.
        ctx.request_repaint();
    }
    // O app serve para escolher os vídeos (não é a projeção do culto): a
    // projeção segue o modo do H, com barra, marcações e borda de excluído.
    // (na galeria o mouse escolhe os quadrinhos)
    if core.state.display_mode == DisplayMode::VideoOnly
        && !core.panels.any_open()
        && !core.state.gallery
    {
        ctx.set_cursor_icon(egui::CursorIcon::None);
    }
    core.draw_screen(ui, &scene, false);
}

/// Desenha `draw` dentro de `frame` (a tela simulada na projeção), com preto
/// em volta; sem `frame`, na janela toda.
fn in_frame<R>(
    ui: &mut egui::Ui,
    frame: Option<egui::Rect>,
    draw: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let Some(frame) = frame else {
        return draw(ui);
    };
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, egui::Color32::BLACK);
    ui.scope_builder(egui::UiBuilder::new().max_rect(frame), |ui| {
        ui.set_clip_rect(frame);
        draw(ui)
    })
    .inner
}

impl eframe::App for CuratorApp {
    /// Roda antes de cada `ui` e também quando a janela principal está
    /// escondida (minimizada ou coberta), quando o eframe não chama o `ui`.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut core = self.core.lock();
        if !core.projection.active {
            // A próxima projeção recomeça as tentativas de acertar o tamanho
            core.projection.refits.clear();
        }
        // Coberta pela projeção, a janela principal não aparece, e o compositor
        // segura a troca de buffers dela (com vsync) por até ~1s, travando a
        // projeção junto (as janelas são desenhadas na mesma thread). Por isso
        // ela é minimizada enquanto a projeção a cobre, e restaurada depois.
        if !core.projection.root_minimized && core.projection.covers_root(ctx) {
            core.projection.root_minimized = true;
            ctx.send_viewport_cmd_to(
                egui::ViewportId::ROOT,
                egui::ViewportCommand::Minimized(true),
            );
        } else if core.projection.root_minimized && !core.projection.active {
            core.projection.root_minimized = false;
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

        core.dismiss_sticky_toast(&ctx);
        let actions = view::input_actions(&ctx, core.arrows(), &core.menu);
        let scene = core.tick(&ctx, actions, Some(frame));

        let core = &mut *core;
        core.draw_screen(ui, &scene, true);
        // O temporizador dos avisos rápidos corre aqui, na janela principal
        if let Some((_, since)) = core.toast.as_ref().filter(|_| !core.toast_sticky) {
            match TOAST_DURATION.checked_sub(since.elapsed()) {
                Some(left) => ctx.request_repaint_after(left),
                None => core.toast = None,
            }
        }

        if core.projection.active {
            // Prévia: a projeção é que conduz o vídeo
            ctx.request_repaint_after(PREVIEW_INTERVAL);
        } else if core.state.gallery {
            // Os quadrinhos chegam sem aviso: redesenha a cada vsync
            ctx.request_repaint();
        }
        self.show_projections(&ctx, core);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Libera o mpv e os recursos GL enquanto o contexto ainda está ativo.
        self.core.lock().player = None;
    }
}

/// Segundos para os avisos: "5 s", "2,5 s".
fn secs_label(secs: f64) -> String {
    format!("{} s", view::fmt_number(secs))
}

#[cfg(test)]
mod tests {
    #[test]
    fn icone_embutido_e_valido() {
        // O PNG embutido abre e tem o tamanho gerado pelo script
        let icon = super::icon();
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
    }
}
