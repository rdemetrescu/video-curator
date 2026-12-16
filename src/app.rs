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
use crate::style::FontChoice;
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
    /// Janela de filtros (V): avaliação, tipo e cor.
    show_color_panel: bool,
    font_search: String,
    /// Passos pendentes na lista de fontes (↑ ↓), aplicados pela janela.
    font_nav: isize,
    /// Rolar a lista até a fonte atual (ao abrir, assim que houver catálogo).
    font_scroll: bool,
    show_text_panel: bool,
    /// Pôr o cursor no editor de texto no próximo quadro (ao abrir com T).
    focus_text: bool,
    /// Texto cujos slides estão passando (ao mudar, volta ao primeiro slide).
    slides_text: String,
    /// Slide exibido e desde quando (para o temporizador).
    slide_index: usize,
    slide_since: Instant,
    /// Troca automática dos slides (Ctrl+T). Começa ligada.
    slide_timer: bool,
    /// Fontes do sistema, procuradas na primeira vez que a janela abre.
    catalog: Option<LazyCatalog>,
    /// Fonte já carregada no egui (para recarregar só quando muda).
    applied_font: Option<FontChoice>,
    font_error: Option<String>,
    /// Aviso rápido na janela principal e quando apareceu.
    toast: Option<(String, Instant)>,
    /// Análise de cores rodando (pela janela de filtros) e o último erro dela.
    analysis_job: Option<crate::colors::AnalysisJob>,
    analysis_error: Option<String>,
    /// Janela de apagar os excluídos (Shift+X) e o que ela vai apagar
    /// (calculado ao abrir e de novo depois de cada marcação, não a cada
    /// quadro: consulta o disco para cada vídeo).
    show_purge_panel: bool,
    purge_plan: Option<crate::curation::PurgePlan>,
    /// Janela de escolher pasta aberta (P): a resposta chega por aqui.
    folder_pick: Option<mpsc::Receiver<Option<PathBuf>>>,
    /// Quadrinhos tocando, enquanto a galeria está aberta.
    gallery: Option<crate::gallery::Gallery>,
    /// Geração das prévias que faltam e o último erro dela.
    preview_job: Option<crate::gallery::PreviewJob>,
    preview_error: Option<String>,
    /// Largura (em pixels) dos quadrinhos na janela condutora.
    gallery_cell_px: f32,
    /// Shift segurado na janela com o foco (e qual é ela): todas as janelas
    /// espiam as informações juntas, não só a que recebe o teclado.
    peek: Option<egui::ViewportId>,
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
            self.purge_plan = None; // as marcações podem ter mudado
            if matches!(action, Action::NextLyricsEffect | Action::PrevLyricsEffect) {
                let label = self.state.style().effect_label();
                self.toast(ctx, format!("Letra: {}", label));
            }
            if let Action::GridZoom(_) = action {
                let (cols, rows) = self.state.grid();
                self.toast(ctx, format!("Grade {}x{}", cols, rows));
            }
            if action == Action::ToggleLyrics {
                let msg = if self.state.lyrics_hidden {
                    "Letra escondida (L mostra)"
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
                    "Cores não analisadas: use o botão da janela de filtros (V)".to_string(),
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
            ) {
                let msg = self.filter_summary();
                self.toast(ctx, msg);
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
            // Esc fecha primeiro a janela aberta; depois sai da galeria (ou
            // volta a ela, se o vídeo foi aberto por lá); depois para a
            // projeção e, por último, encerra o app
            Action::Escape if self.show_font_panel => self.show_font_panel = false,
            Action::Escape if self.show_color_panel => self.show_color_panel = false,
            Action::Escape if self.show_purge_panel => self.show_purge_panel = false,
            Action::Escape if self.show_text_panel => self.show_text_panel = false,
            Action::Escape if self.show_monitor_panel => self.show_monitor_panel = false,
            // Da galeria volta ao vídeo; do vídeo aberto pela galeria, volta a ela
            Action::Escape if self.state.gallery => self.state.gallery = false,
            Action::Escape if self.state.from_gallery => {
                self.state.gallery = true;
                self.state.from_gallery = false;
            }
            Action::Escape if self.projecting => self.projecting = false,
            Action::Escape => {
                ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close)
            }
            Action::ToggleMonitorPanel => self.show_monitor_panel = !self.show_monitor_panel,
            Action::PrevFont => self.font_nav -= 1,
            Action::NextFont => self.font_nav += 1,
            Action::NextSlide => {
                let total = crate::style::split_slides(&self.state.style().text).len();
                if total > 1 {
                    self.slide_index = (self.slide_index + 1) % total;
                    self.slide_since = Instant::now();
                    self.toast(ctx, format!("Slide {} de {}", self.slide_index + 1, total));
                }
            }
            Action::ToggleSlideTimer => {
                self.slide_timer = !self.slide_timer;
                self.slide_since = Instant::now();
                let msg = if self.slide_timer {
                    "Temporizador dos slides ligado"
                } else {
                    "Temporizador dos slides parado (t avança)"
                };
                self.toast(ctx, msg.to_string());
            }
            Action::ToggleTextPanel => {
                self.show_text_panel = !self.show_text_panel;
                self.focus_text = self.show_text_panel;
            }
            Action::TogglePurgePanel => {
                self.show_purge_panel = !self.show_purge_panel;
                self.purge_plan = None;
            }
            Action::ChangeFolder if self.folder_pick.is_none() => {
                // A janela do sistema bloqueia até ser fechada: roda em outra
                // thread para o vídeo continuar
                let (tx, rx) = mpsc::channel();
                let start = self.state.video_dir().to_path_buf();
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(crate::folder::pick(Some(&start)));
                    ctx.request_repaint_of(egui::ViewportId::ROOT);
                });
                self.folder_pick = Some(rx);
            }
            // As janelas de fonte e de cores usam ↑ ↓: só uma fica aberta
            Action::ToggleColorPanel => {
                self.show_color_panel = !self.show_color_panel;
                if self.show_color_panel {
                    self.show_font_panel = false;
                }
            }
            Action::ToggleFontPanel => {
                self.show_font_panel = !self.show_font_panel;
                if self.show_font_panel {
                    self.show_color_panel = false;
                }
                self.font_nav = 0;
                self.font_scroll = self.show_font_panel;
                if self.show_font_panel && self.catalog.is_none() {
                    self.catalog = Some(LazyCatalog::start(ctx));
                }
            }
            _ => {}
        }
    }

    /// "Favoritos · Fundos · Cor: Azul (12 vídeos)" ou "Todos os vídeos (78)".
    fn filter_summary(&self) -> String {
        use crate::state::{KindFilter, RatingFilter};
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
        if let Some(g) = self.state.color_filter() {
            parts.push(format!("Cor: {}", g));
        }
        match total {
            0 => format!("{}: nenhum vídeo", parts.join(" · ")),
            1 => format!("{} (1 vídeo)", parts.join(" · ")),
            n => format!("{} ({} vídeos)", parts.join(" · "), n),
        }
    }

    /// Para que servem as setas agora (depende da janela aberta).
    fn arrows(&self) -> view::Arrows {
        if self.show_font_panel {
            view::Arrows::Fonts
        } else if self.show_color_panel {
            view::Arrows::Colors
        } else if self.state.gallery {
            view::Arrows::Gallery
        } else {
            view::Arrows::Style
        }
    }

    /// Janela onde aparecem as janelas (fonte, texto, filtros, monitores,
    /// apagar):
    /// a principal ou, se ela está minimizada sob a projeção em tela cheia, a
    /// projeção condutora. Uma só, para não aparecerem em dobro (e os passos
    /// das setas não se dividirem entre elas).
    fn panels_host(&self) -> egui::ViewportId {
        if self.root_minimized {
            self.driver_id()
        } else {
            egui::ViewportId::ROOT
        }
    }

    /// As janelas aparecem nesta janela? `Some(true)` na hospedeira, que
    /// recebe os passos das setas e o foco do texto; `Some(false)` nas outras
    /// projeções em tela cheia, que mostram uma cópia (com mais de um
    /// projetor, as janelas aparecem em todos).
    fn panels_role(&self, id: egui::ViewportId) -> Option<bool> {
        if id == self.panels_host() {
            Some(true)
        } else if self.root_minimized && self.projection_ids().contains(&id) {
            Some(false)
        } else {
            None
        }
    }

    fn any_panel_open(&self) -> bool {
        self.show_font_panel
            || self.show_color_panel
            || self.show_text_panel
            || self.show_monitor_panel
            || self.show_purge_panel
    }

    fn start_analysis(&mut self, ctx: &egui::Context) {
        if self.analysis_job.is_some() {
            return;
        }
        self.analysis_error = None;
        let ctx = ctx.clone();
        self.analysis_job = Some(crate::colors::AnalysisJob::start(
            self.state.video_dir().to_path_buf(),
            move || ctx.request_repaint_of(egui::ViewportId::ROOT),
        ));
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
                let msg = if failed > 0 {
                    format!(
                        "Cores analisadas: {} grupos ({} vídeo(s) com erro)",
                        groups, failed
                    )
                } else {
                    format!("Cores analisadas: {} grupos", groups)
                };
                self.toast(ctx, msg);
            }
            Err(e) => self.analysis_error = Some(e),
        }
        self.repaint_all(ctx);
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
        self.gallery = None;
        let mut curation = self.state.curation().clone();
        let result = crate::curation::execute_purge(&dir, &mut curation, plan, |path| {
            // O mpv fecha o arquivo logo depois do stop: tenta mais algumas vezes
            let mut last = String::new();
            for _ in 0..10 {
                match trash::delete(path) {
                    Ok(()) => {
                        if let Some(name) = path.file_name() {
                            let preview =
                                crate::gallery::preview_path(&dir, &name.to_string_lossy());
                            let _ = std::fs::remove_file(preview);
                        }
                        return Ok(());
                    }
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
        if self.show_monitor_panel {
            clicked.extend(view::draw_monitor_panel(
                ctx,
                &mut self.show_monitor_panel,
                &self.monitors,
                self.monitor_error.as_deref(),
                &mut self.selected,
                self.projecting,
            ));
        }
        if self.show_text_panel {
            let (_, index, total) = self.current_slide(ctx);
            let timer_before = self.slide_timer;
            let changed = view::draw_text_panel(
                ctx,
                &mut self.show_text_panel,
                self.state.style(),
                primary && std::mem::take(&mut self.focus_text),
                (index, total),
                &mut self.slide_timer,
            );
            if self.slide_timer != timer_before {
                self.slide_since = Instant::now();
            }
            if let Some(style) = changed {
                self.state.set_style(style);
                self.repaint_all(ctx);
            }
        }
        if self.show_font_panel {
            let catalog = self.catalog.as_ref().and_then(|c| c.get());
            let scroll = if primary {
                let scroll = self.font_scroll && catalog.is_some();
                if scroll {
                    self.font_scroll = false;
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
                std::mem::take(&mut self.font_nav)
            } else {
                0
            };
            let changed = view::draw_font_panel(
                ctx,
                &mut self.show_font_panel,
                catalog,
                &mut self.font_search,
                self.state.style(),
                nav,
                scroll,
            );
            if let Some(style) = changed {
                self.state.set_style(style);
                self.repaint_all(ctx);
            }
        }
        if self.show_color_panel {
            let analyzing = self.analysis_job.as_ref().map(|j| j.progress());
            let event = view::draw_color_panel(
                ctx,
                &mut self.show_color_panel,
                &self.state,
                analyzing,
                self.analysis_error.as_deref(),
            );
            match event {
                Some(view::ColorPanelEvent::Pick(filter)) => {
                    self.state.set_color_filter(filter);
                    self.repaint_all(ctx);
                }
                Some(view::ColorPanelEvent::Analyze) => self.start_analysis(ctx),
                Some(view::ColorPanelEvent::Action(a)) => clicked.push(a),
                None => {}
            }
        }
        if self.show_purge_panel {
            let (dir, curation) = (self.state.video_dir(), self.state.curation());
            let plan = self
                .purge_plan
                .get_or_insert_with(|| crate::curation::plan_purge(dir, curation));
            if view::draw_purge_panel(ctx, &mut self.show_purge_panel, plan) {
                let plan = self.purge_plan.take().unwrap_or_default();
                self.show_purge_panel = false;
                self.purge(ctx, &plan);
            }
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
        self.gallery = None;
        self.preview_job = None;
        self.purge_plan = None;
        self.state = state;
        self.loaded = None;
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

    /// Mostra um aviso rápido na janela principal.
    fn toast(&mut self, ctx: &egui::Context, text: String) {
        self.toast = Some((text, Instant::now()));
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }

    /// Slide da letra a exibir agora: (texto, índice, total). Com o
    /// temporizador ligado, avança a cada `slide_interval_secs`; quando o texto
    /// muda, volta ao primeiro. O estado é único, então todas as janelas
    /// mostram o mesmo slide.
    fn current_slide(&mut self, ctx: &egui::Context) -> (String, usize, usize) {
        let style = self.state.style();
        if style.text != self.slides_text {
            self.slides_text = style.text.clone();
            self.slide_index = 0;
            self.slide_since = Instant::now();
        }
        let slides = crate::style::split_slides(&style.text);
        let total = slides.len();
        if total <= 1 {
            self.slide_index = 0;
            return (slides.into_iter().next().unwrap_or_default(), 0, total);
        }
        if self.slide_timer {
            let interval = Duration::from_secs(style.slide_interval_secs.max(1) as u64);
            let elapsed = self.slide_since.elapsed();
            if elapsed >= interval {
                self.slide_index += 1;
                self.slide_since = Instant::now();
            }
            // Garante o redesenho na hora da troca, mesmo sem quadro novo do vídeo
            let left = interval.saturating_sub(self.slide_since.elapsed());
            ctx.request_repaint_after(left);
        }
        self.slide_index %= total;
        (slides[self.slide_index].clone(), self.slide_index, total)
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
            for p in self.projection_ids() {
                ctx.request_repaint_of(p);
            }
        }
    }

    /// Abre/fecha os quadrinhos da galeria, gera as prévias que faltam e
    /// mantém tocando os da página atual.
    fn sync_gallery(&mut self, ctx: &egui::Context) {
        let dir = self.state.video_dir().to_path_buf();
        if let Some(job) = &self.preview_job {
            let ready = job.take_ready();
            if let Some(g) = self.gallery.as_mut().filter(|g| g.dir == job.dir) {
                for name in ready {
                    g.mark_ready(name);
                }
            }
            if let Some(failed) = job.finished() {
                self.preview_error = failed.first().map(|(name, e)| {
                    if name.is_empty() {
                        e.clone()
                    } else {
                        format!("{} prévia(s) falharam (ex.: {}: {})", failed.len(), name, e)
                    }
                });
                self.preview_job = None;
            }
        }
        if !self.state.gallery {
            self.gallery = None;
            return;
        }
        if self.gallery.as_ref().is_none_or(|g| g.dir != dir) {
            let names = self.state.video_names();
            self.gallery = Some(crate::gallery::Gallery::new(&dir, names));
            if self.preview_job.is_none() {
                self.preview_error = None;
                self.preview_job = crate::gallery::PreviewJob::start_missing(&dir, names);
            }
        }
        // O tamanho dos quadrinhos vem da janela condutora (a do projetor,
        // ao projetar)
        if ctx.viewport_id() == self.driver_id() {
            let screen = ctx.content_rect();
            let (cols, rows) = self.state.grid();
            let area = view::gallery_area(screen, self.state.display_mode);
            if let Some(cell) = view::grid_cells(area, cols, rows).first() {
                self.gallery_cell_px = cell.width() * ctx.pixels_per_point();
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
        let size = crate::gallery::Gallery::decode_size(self.gallery_cell_px);
        if let Some(g) = self.gallery.as_mut() {
            g.sync(ctx, &wanted, size);
        }
    }

    /// A página atual da galeria, para desenhar (se ela estiver aberta).
    fn gallery_view(&self) -> Option<view::GalleryView> {
        let g = self.gallery.as_ref()?;
        let page = self.state.gallery_page();
        let generating = self.preview_job.as_ref().map(|j| j.progress());
        let cells = page
            .items
            .into_iter()
            .map(|(pos, name)| view::GalleryCell {
                pos,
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
            error: self.preview_error.clone(),
        })
    }

    /// Mantém o mpv tocando o vídeo atual na velocidade certa.
    fn sync_player(&mut self) {
        let Some(player) = self.player.as_mut() else {
            return;
        };
        // Com a galeria aberta o vídeo grande fica parado (e não troca de
        // arquivo a cada passo pela grade)
        player.set_pause(self.state.gallery);
        if self.state.gallery {
            return;
        }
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
        self.sync_peek(ctx);
        self.poll_folder_pick(ctx);
        self.poll_analysis(ctx);
        self.sync_fonts(ctx);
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
            for id in self.projection_ids().into_iter().filter(|id| *id != driver) {
                ctx.request_repaint_of(id);
            }
        }
        let mut scene = Scene::from_state(&self.state, video);
        scene.text = self.current_slide(ctx).0;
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
            show_color_panel: false,
            font_search: String::new(),
            font_nav: 0,
            font_scroll: false,
            show_text_panel: false,
            focus_text: false,
            slides_text: String::new(),
            slide_index: 0,
            slide_since: Instant::now(),
            slide_timer: true,
            catalog: None,
            applied_font,
            font_error,
            toast: None,
            folder_pick: None,
            gallery: None,
            preview_job: None,
            preview_error: None,
            gallery_cell_px: 480.0,
            peek: None,
            analysis_job: None,
            analysis_error: None,
            show_purge_panel: false,
            purge_plan: None,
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

/// Conteúdo de cada janela de projeção: a mesma tela da janela principal
/// (vídeo, letra e, conforme o modo do H, barra ou indicadores).
fn projection_ui(ui: &mut egui::Ui, cell: &CoreCell) {
    let ctx = ui.ctx().clone();
    let arrows = cell.lock().arrows();
    let mut actions = view::input_actions(&ctx, arrows);
    if ctx.input(|i| i.viewport().close_requested()) {
        actions.push(Action::StopProjection);
    }
    if !actions.is_empty() {
        // A janela principal atualiza a barra (e fecha esta janela, se for o caso)
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }
    let mut core = cell.lock();
    let core = &mut *core;
    let scene = core.tick(&ctx, actions, None);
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
        && !core.any_panel_open()
        && !core.state.gallery
    {
        ctx.set_cursor_icon(egui::CursorIcon::None);
    }
    let gallery = core.gallery_view();
    let fps = gallery
        .is_none()
        .then(|| core.player.as_ref().and_then(|p| p.fps()))
        .flatten();
    let peek = core.peek.is_some();
    let mut clicked = view::draw_main(ui, &core.state, &scene, gallery.as_ref(), peek, fps, None);
    // Em tela cheia a principal fica minimizada: as janelas (fonte, texto,
    // filtros, monitores, apagar) aparecem aqui
    if let Some(primary) = core.panels_role(ctx.viewport_id()) {
        clicked.extend(core.draw_panels(&ctx, primary));
    }
    // Avisos rápidos (o temporizador deles corre na janela principal)
    if let Some((text, since)) = &core.toast {
        if since.elapsed() < TOAST_DURATION {
            view::draw_toast(&ctx, text);
        }
    }
    if !clicked.is_empty() {
        for a in clicked {
            core.handle(&ctx, a);
        }
        ctx.request_repaint_of(egui::ViewportId::ROOT);
        ctx.request_repaint();
    }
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

        let actions = view::input_actions(&ctx, core.arrows());
        let scene = core.tick(&ctx, actions, Some(frame));

        let core = &mut *core;
        let playback_error = core.player.as_ref().and_then(|p| p.last_error());
        let extra_error = core
            .player_error
            .as_deref()
            .or(playback_error.as_deref())
            .or(core.projection_error.as_deref())
            .or(core.font_error.as_deref());
        let gallery = core.gallery_view();
        let fps = gallery
            .is_none()
            .then(|| core.player.as_ref().and_then(|p| p.fps()))
            .flatten();
        let mut clicked = view::draw_main(
            ui,
            &core.state,
            &scene,
            gallery.as_ref(),
            core.peek.is_some(),
            fps,
            extra_error,
        );
        if core.panels_role(ctx.viewport_id()) == Some(true) {
            clicked.extend(core.draw_panels(&ctx, true));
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
