//! Desenho com egui: cena (vídeo + escurecimento + letra), HUD, indicadores,
//! borda de exclusão, painel de monitores e mapeamento de teclas.
//! Só lê o estado; mudanças voltam como [`Action`].

use crate::curation::Status;
use crate::fonts::FontCatalog;
use crate::monitors::Monitor;
use crate::state::{
    Action, AppState, DisplayMode, KindFilter, RatingFilter, TAG_CONTADOR, TAG_DEVAGAR,
    TAG_ESCURECER, TAG_LETRA_PRETA,
};
use crate::style::{FontChoice, LyricsStyle};
use eframe::egui::{
    self, text::LayoutJob, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Key, Margin,
    Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextFormat, Vec2,
};

const LYRICS_FAMILY: &str = "letra";

const BLUE: Color32 = Color32::from_rgb(0x25, 0x63, 0xeb);
const YELLOW: Color32 = Color32::from_rgb(0xea, 0xb3, 0x08);
const RED: Color32 = Color32::from_rgb(0xdc, 0x26, 0x26);
const TEAL: Color32 = Color32::from_rgb(0x0d, 0x94, 0x88);
const ERROR_RED: Color32 = Color32::from_rgb(0xf8, 0x71, 0x71);
const KBD_BG: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
const BORDER_GRAY: Color32 = Color32::from_rgb(0x55, 0x55, 0x55);

/// O que as janelas de projeção precisam para desenhar o mesmo quadro.
#[derive(Clone, Default)]
pub struct Scene {
    /// Textura do vídeo e tamanho do vídeo em pixels.
    pub video: Option<(egui::TextureId, Vec2)>,
    pub dimmed: bool,
    pub show_lyrics: bool,
    pub lyrics_white: bool,
    pub outline: bool,
    pub shadow: bool,
    /// Texto da letra, como foi digitado.
    pub text: String,
    /// Multiplicador do tamanho padrão da letra (1.0 = 100%).
    pub size_scale: f32,
}

impl Scene {
    pub fn from_state(state: &AppState, video: Option<(egui::TextureId, Vec2)>) -> Self {
        Scene {
            video,
            dimmed: state.is_dimmed(),
            show_lyrics: state.shows_lyrics(),
            lyrics_white: state.lyrics_white(),
            outline: state.style().outline,
            shadow: state.style().shadow,
            text: state.style().text.clone(),
            size_scale: state.style().size_percent() as f32 / 100.0,
        }
    }
}

// ---------------------------------------------------------------- fontes

/// Fonte da letra: a escolhida pelo usuário (`font`) ou, sem escolha, uma fonte
/// em negrito do sistema (como o `font-weight: 800` da versão web). Também usa
/// uma fonte do sistema como reserva para símbolos que a fonte padrão do egui
/// não tem (★ ☆ ✕). Sem elas, cai na fonte padrão do egui.
///
/// Se a fonte escolhida não puder ser lida, usa a padrão e devolve o erro.
pub fn setup_fonts(ctx: &egui::Context, font: Option<&FontChoice>) -> Result<(), String> {
    const SYMBOL_CANDIDATES: &[&str] = &[
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
        r"C:\Windows\Fonts\seguisym.ttf",
    ];
    const CANDIDATES: &[&str] = &[
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-B.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        r"C:\Windows\Fonts\segoeuib.ttf",
        r"C:\Windows\Fonts\arialbd.ttf",
    ];
    let mut fonts = egui::FontDefinitions::default();
    let mut family: Vec<String> = Vec::new();
    let mut result = Ok(());
    if let Some(f) = font {
        match std::fs::read(&f.path) {
            Ok(bytes) => {
                fonts.font_data.insert(
                    "letra-escolhida".into(),
                    std::sync::Arc::new(egui::FontData {
                        index: f.index,
                        ..egui::FontData::from_owned(bytes)
                    }),
                );
                family.push("letra-escolhida".into());
            }
            Err(e) => {
                result = Err(format!(
                    "Fonte \"{}\" ({}): {}",
                    f.family,
                    f.path.display(),
                    e
                ))
            }
        }
    }
    // A padrão entra também como reserva para letras que a escolhida não tem
    if let Some(bytes) = CANDIDATES.iter().find_map(|p| std::fs::read(p).ok()) {
        fonts.font_data.insert(
            "letra-negrito".into(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        family.push("letra-negrito".into());
    }
    let symbols = SYMBOL_CANDIDATES.iter().find_map(|p| std::fs::read(p).ok());
    if let Some(bytes) = symbols {
        fonts.font_data.insert(
            "simbolos".into(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
            prop.push("simbolos".into());
        }
    }
    // Fallback (inclui emojis e símbolos) da família proporcional
    family.extend(
        fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default(),
    );
    fonts
        .families
        .insert(FontFamily::Name(LYRICS_FAMILY.into()), family);
    ctx.set_fonts(fonts);
    result
}

// ---------------------------------------------------------------- cena

/// Desenha vídeo (preenchendo a área, como `object-fit: cover`), escurecimento
/// e letra. Usado pela janela principal e pelas de projeção.
pub fn draw_scene(painter: &egui::Painter, rect: Rect, scene: &Scene) {
    painter.rect_filled(rect, 0.0, Color32::BLACK);

    if let Some((texture, size)) = scene.video {
        painter.image(texture, rect, cover_uv(rect.size(), size), Color32::WHITE);
    }
    if scene.dimmed {
        // equivalente a brightness(0.6)
        painter.rect_filled(rect, 0.0, Color32::from_black_alpha(102));
    }
    if scene.show_lyrics {
        draw_lyrics(painter, rect, scene, 1.0);
    }
}

/// Recorte de UV para cobrir `area` mantendo o aspecto do vídeo.
pub fn cover_uv(area: Vec2, video: Vec2) -> Rect {
    let full = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    if area.x <= 0.0 || area.y <= 0.0 || video.x <= 0.0 || video.y <= 0.0 {
        return full;
    }
    let area_aspect = area.x / area.y;
    let video_aspect = video.x / video.y;
    if video_aspect > area_aspect {
        let f = area_aspect / video_aspect;
        Rect::from_min_max(
            Pos2::new((1.0 - f) / 2.0, 0.0),
            Pos2::new((1.0 + f) / 2.0, 1.0),
        )
    } else {
        let f = video_aspect / area_aspect;
        Rect::from_min_max(
            Pos2::new(0.0, (1.0 - f) / 2.0),
            Pos2::new(1.0, (1.0 + f) / 2.0),
        )
    }
}

/// `k`: escala da miniatura (1 = tela cheia). Na galeria, cada quadrinho é a
/// tela inteira reduzida: a letra (e borda e sombra) encolhe na mesma
/// proporção, para mostrar a legibilidade que ela terá no telão.
fn draw_lyrics(painter: &egui::Painter, rect: Rect, scene: &Scene, k: f32) {
    let white = scene.lyrics_white;
    // font-size: clamp(2rem, 4.5vw, 5rem); padding: 5vw; line-height: 1.3
    // (vezes o tamanho escolhido com ← → na janela de fonte)
    let size = (rect.width() / k * 0.045).clamp(32.0, 80.0) * scene.size_scale * k;
    let padding = rect.width() * 0.05;
    let (color, shadow) = if white {
        (Color32::WHITE, Color32::BLACK)
    } else {
        (Color32::from_rgb(0x11, 0x11, 0x11), Color32::WHITE)
    };

    let mut job = LayoutJob {
        halign: Align::Center,
        wrap: egui::text::TextWrapping {
            max_width: (rect.width() - 2.0 * padding).max(100.0 * k),
            ..Default::default()
        },
        ..Default::default()
    };
    job.append(
        &scene.text,
        0.0,
        TextFormat {
            font_id: FontId::new(size, FontFamily::Name(LYRICS_FAMILY.into())),
            color,
            line_height: Some(size * 1.3),
            ..Default::default()
        },
    );
    let galley = painter.layout_job(job);
    let pos = Pos2::new(rect.center().x, rect.center().y - galley.size().y / 2.0);

    // Cópias do texto em volta da posição: é como o egui consegue contorno e
    // sombra (não tem text-shadow nem stroke de texto).
    // Miniaturas: menos cópias (são muitos quadrinhos e a diferença não se vê)
    let ring = |radius: f32, dy: f32, copies: usize, c: Color32| {
        let copies = if k < 0.5 { (copies / 2).max(6) } else { copies };
        let (radius, dy) = (radius * k, dy * k);
        for i in 0..copies {
            let a = i as f32 / copies as f32 * std::f32::consts::TAU;
            let d = Vec2::new(a.cos() * radius, a.sin() * radius + dy);
            painter.add(
                egui::epaint::TextShape::new(pos + d, galley.clone(), c)
                    .with_override_text_color(c),
            );
        }
    };

    if scene.shadow {
        // Sombra difusa aproximada: anéis translúcidos + deslocamento vertical.
        let offset_y = if white { 4.0 } else { 2.0 };
        for (radius, alpha, dy) in [
            (6.0, 22u8, offset_y),
            (3.0, 40, offset_y / 2.0),
            (1.5, 90, 0.0),
        ] {
            ring(radius, dy, 12, shadow.gamma_multiply_u8(alpha));
        }
    }
    if scene.outline {
        // Contorno sólido proporcional ao tamanho da letra.
        let width = (size / k * 0.05).max(2.0);
        ring(width, 0.0, 24, shadow);
        ring(width * 0.5, 0.0, 12, shadow);
    }
    painter.galley(pos, galley, color);
}

/// Borda vermelha de 20px para vídeos marcados para excluir.
pub fn draw_exclusion_border(painter: &egui::Painter, rect: Rect) {
    painter.rect_stroke(rect, 0.0, Stroke::new(20.0, RED), StrokeKind::Inside);
}

// ---------------------------------------------------------------- HUD

fn kbd_job(job: &mut LayoutJob, key: &str) {
    job.append(
        &format!(" {} ", key),
        0.0,
        TextFormat {
            font_id: FontId::monospace(12.0),
            color: Color32::WHITE,
            background: KBD_BG,
            ..Default::default()
        },
    );
}

fn text_job(job: &mut LayoutJob, text: &str, color: Color32, leading: f32) {
    job.append(
        text,
        leading,
        TextFormat {
            font_id: FontId::proportional(14.0),
            color,
            ..Default::default()
        },
    );
}

fn key_button(
    key: &str,
    label: &str,
    active: Option<Color32>,
    active_text: Color32,
) -> egui::Button<'static> {
    let mut job = LayoutJob::default();
    kbd_job(&mut job, key);
    let text_color = if active.is_some() {
        active_text
    } else {
        Color32::WHITE
    };
    text_job(&mut job, label, text_color, 6.0);
    let mut b = egui::Button::new(job).corner_radius(6.0);
    b = match active {
        Some(c) => b.fill(c).stroke(Stroke::new(1.0, c)),
        None => b
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0, BORDER_GRAY)),
    };
    b
}

/// Dicas de atalho, um item por label para que a quebra de linha (em janelas
/// estreitas) nunca separe a tecla do nome.
fn shortcuts(ui: &mut egui::Ui) {
    let gray = Color32::from_gray(230);
    let items: &[(&[&str], &str)] = &[
        (&["←", "→"], "Trocar"),
        (&["↑", "↓"], "Estilo da letra"),
        (&["Shift+T"], "Texto"),
        (&["T"], "Próximo slide"),
        (&["Ctrl+T"], "Temporizador"),
        (&["F"], "Fonte"),
        (&["B"], "Letra preta neste vídeo"),
        (&["H"], "Modo de Exibição"),
        (&["V"], "Filtros"),
        (&["G"], "Galeria"),
        (&["L"], "Esconder letra"),
        (&["F11"], "Projetar"),
        (&["Esc"], "Sair"),
        (&["M"], "Monitores"),
        (&["Shift+X"], "Apagar excluídos"),
        (&["P"], "Pasta"),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);
        for (i, (keys, label)) in items.iter().enumerate() {
            let mut job = LayoutJob::default();
            for (k, key) in keys.iter().enumerate() {
                if k > 0 {
                    text_job(&mut job, " ", gray, 0.0);
                }
                kbd_job(&mut job, key);
            }
            text_job(&mut job, label, gray, 6.0);
            if i + 1 < items.len() {
                text_job(&mut job, "  |  ", gray, 0.0);
            }
            ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend));
        }
    });
}

/// Barra inferior completa (modo 1). Devolve as ações dos botões clicados.
/// Paleta do vídeo: uma faixa com as cores principais, cada uma com largura
/// proporcional à presença dela no vídeo. Passando o mouse, mostra a família.
fn draw_palette(ui: &mut egui::Ui, colors: &crate::colors::VideoColors) {
    let size = Vec2::new(90.0, 16.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let mut x = rect.left();
    for sw in &colors.paleta {
        let Ok(color) = Color32::from_hex(&sw.cor) else {
            continue;
        };
        let w = sw.peso * size.x;
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(w + 0.5, size.y)),
            0.0,
            color,
        );
        x += w;
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(1.0, Color32::from_white_alpha(80)),
        egui::StrokeKind::Inside,
    );
    response.on_hover_ui(|ui| {
        ui.strong(format!(
            "{} · brilho {:.0}%",
            colors.familia,
            colors.brilho * 100.0
        ));
        for sw in &colors.paleta {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), egui::Sense::hover());
                if let Ok(c) = Color32::from_hex(&sw.cor) {
                    ui.painter().rect_filled(r, 2.0, c);
                }
                let of = if sw.nome.starts_with("Fundo") {
                    "da imagem"
                } else {
                    "das cores"
                };
                ui.label(format!("{} · {:.0}% {}", sw.nome, sw.parte * 100.0, of));
            });
        }
    });
}

/// Contador, filtro de cor, paleta, nome do vídeo e fps (a primeira linha da
/// barra; também aparece sozinha segurando Shift nos modos mais limpos).
fn info_row(ui: &mut egui::Ui, state: &AppState, fps: Option<f64>) {
    egui::Frame::new()
        .fill(BLUE)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            // Com filtro de cor, a posição dentro do grupo
            let (pos, total) = state.position();
            let counter = if total == 0 {
                "0 / 0".to_string()
            } else if !state.current_visible() {
                // O vídeo atual saiu do filtro (ex.: acabou de ser marcado)
                format!("– / {}", total)
            } else {
                format!("{} / {}", pos + 1, total)
            };
            ui.label(RichText::new(counter).strong().color(Color32::WHITE));
        });
    let mut chips = Vec::new();
    if state.rating_filter() != RatingFilter::All {
        chips.push(state.rating_filter().label().to_string());
    }
    if state.kind_filter() != KindFilter::All {
        chips.push(state.kind_filter().label().to_string());
    }
    if let Some(group) = state.color_filter() {
        chips.push(format!("Cor: {}", group));
    }
    for chip in chips {
        egui::Frame::new()
            .fill(Color32::from_gray(60))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.label(RichText::new(chip).strong().color(Color32::WHITE));
            });
    }
    if let Some(colors) = state.current_colors() {
        draw_palette(ui, colors);
    }
    let name = state
        .current_name()
        .unwrap_or("Nenhum vídeo encontrado nesta pasta.");
    ui.label(
        RichText::new(name)
            .strong()
            .size(14.0)
            .color(Color32::WHITE),
    );
    if let Some(fps) = fps {
        ui.label(
            RichText::new(fps_label(fps, state.playback_speed()))
                .size(14.0)
                .color(Color32::from_gray(0xbb)),
        );
    }
}

/// Só a linha de informações, no canto da barra (Shift segurado nos modos
/// "só indicadores" e "só vídeo").
fn draw_info_overlay(ctx: &egui::Context, state: &AppState, fps: Option<f64>) {
    egui::Area::new(egui::Id::unique("info-shift"))
        .anchor(Align2::LEFT_BOTTOM, Vec2::new(20.0, -20.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(15, 15, 15, 191))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(14, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| info_row(ui, state, fps));
                });
        });
}

pub fn draw_hud(
    ctx: &egui::Context,
    screen: Rect,
    state: &AppState,
    fps: Option<f64>,
    extra_error: Option<&str>,
) -> Vec<Action> {
    let mut actions = Vec::new();
    let width = (screen.width() - 40.0).max(200.0);

    egui::Area::new(egui::Id::unique("hud"))
        .anchor(Align2::LEFT_BOTTOM, Vec2::new(20.0, -20.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(15, 15, 15, 191))
                .stroke(Stroke::new(1.0, Color32::from_white_alpha(38)))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(20, 12))
                .show(ui, |ui| {
                    ui.set_width(width - 40.0);
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);

                    // Linha 1: contador, nome do arquivo, erro | resumo
                    egui::Sides::new().show(
                        ui,
                        |ui| {
                            info_row(ui, state, fps);
                            for err in [state.error.as_deref(), extra_error].into_iter().flatten() {
                                ui.label(RichText::new(err).color(ERROR_RED));
                            }
                        },
                        |ui| {
                            let (sel, del) = state.counts();
                            ui.label(
                                RichText::new(format!(
                                    "★ {} selecionados · ✕ {} p/ excluir",
                                    sel, del
                                ))
                                .size(14.0)
                                .color(Color32::from_gray(0xbb)),
                            );
                        },
                    );

                    // Linha 2: atalhos | Selecionar, Excluir e tags
                    // (em janelas estreitas os atalhos quebram em mais linhas)
                    egui::Sides::new().shrink_left().wrap().show(
                        ui,
                        |ui| {
                            shortcuts(ui);
                        },
                        |ui| {
                            // Sides desenha o lado direito da direita para a esquerda
                            let mark = state.current_mark();
                            for (i, tag) in state.tags().iter().enumerate().rev() {
                                let key = crate::state::tag_key(tag).unwrap_or("");
                                let active = mark.has_tag(tag).then_some(TEAL);
                                if ui
                                    .add(key_button(key, tag, active, Color32::WHITE))
                                    .clicked()
                                {
                                    actions.push(Action::ToggleTag(i));
                                }
                            }
                            let excluir = mark.status == Some(Status::Excluir);
                            let label = if excluir { "✕ Excluir" } else { "Excluir" };
                            if ui
                                .add(key_button(
                                    "X",
                                    label,
                                    excluir.then_some(RED),
                                    Color32::WHITE,
                                ))
                                .clicked()
                            {
                                actions.push(Action::ToggleStatus(Status::Excluir));
                            }
                            let sel = mark.status == Some(Status::Selecionado);
                            let label = if sel {
                                "★ Selecionado"
                            } else {
                                "☆ Selecionar"
                            };
                            if ui
                                .add(key_button(
                                    "Espaço",
                                    label,
                                    sel.then_some(YELLOW),
                                    Color32::BLACK,
                                ))
                                .clicked()
                            {
                                actions.push(Action::ToggleStatus(Status::Selecionado));
                            }
                        },
                    );
                });
        });
    actions
}

#[derive(Clone, Copy)]
enum Indicator {
    Selected,
    Dimmed,
    Slow,
    Counter,
}

/// Modo 2: indicadores compactos no canto inferior direito. Os ícones são
/// desenhados com formas (não dependem de fontes de emoji do sistema).
pub fn draw_indicators(ctx: &egui::Context, state: &AppState) {
    let icons = indicator_icons(&state.current_mark());
    if icons.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::unique("indicadores"))
        .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-20.0, -20.0))
        .order(egui::Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(15, 15, 15, 153))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(14, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        for icon in icons {
                            let (rect, _) = ui.allocate_exact_size(
                                Vec2::new(indicator_width(icon), 30.0),
                                egui::Sense::hover(),
                            );
                            paint_indicator(ui.painter(), rect, icon);
                        }
                    });
                });
        });
}

fn indicator_width(icon: Indicator) -> f32 {
    if matches!(icon, Indicator::Slow) {
        46.0
    } else {
        30.0
    }
}

/// Ícones das marcações de um vídeo, na ordem em que aparecem.
fn indicator_icons(mark: &crate::curation::Mark) -> Vec<Indicator> {
    let mut icons = Vec::new();
    if mark.status == Some(Status::Selecionado) {
        icons.push(Indicator::Selected);
    }
    if mark.has_tag(TAG_ESCURECER) {
        icons.push(Indicator::Dimmed);
    }
    if mark.has_tag(TAG_DEVAGAR) {
        icons.push(Indicator::Slow);
    }
    if mark.has_tag(TAG_CONTADOR) {
        icons.push(Indicator::Counter);
    }
    icons
}

fn paint_indicator(painter: &egui::Painter, rect: Rect, icon: Indicator) {
    let c = rect.center();
    let white = Color32::WHITE;
    match icon {
        Indicator::Selected => {
            painter.text(
                c,
                Align2::CENTER_CENTER,
                "★",
                FontId::proportional(28.0),
                YELLOW,
            );
        }
        Indicator::Dimmed => paint_crescent(painter, c, 12.0, white),
        Indicator::Slow => paint_turtle(painter, c, white),
        Indicator::Counter => {
            // cronômetro: mostrador, botão em cima e ponteiro
            let center = c + Vec2::new(0.0, 2.5);
            let r = 11.0;
            painter.circle_stroke(center, r, Stroke::new(2.5, white));
            painter.rect_filled(
                Rect::from_center_size(
                    Pos2::new(center.x, center.y - r - 2.5),
                    Vec2::new(7.0, 3.5),
                ),
                1.0,
                white,
            );
            painter.line_segment(
                [center, center + Vec2::new(4.5, -6.0)],
                Stroke::new(2.5, white),
            );
            painter.circle_filled(center, 2.0, white);
        }
    }
}

/// Tartaruga de perfil (olhando para a direita), em 46×30.
fn paint_turtle(painter: &egui::Painter, c: Pos2, color: Color32) {
    let base = c.y + 5.0; // linha de baixo do casco
    let sx = c.x - 3.0; // centro do casco
    let (rx, ry) = (13.0, 11.0);
    let p = |x: f32, y: f32| Pos2::new(x, y);
    // patas, rabo, pescoço e cabeça (por baixo do casco)
    for lx in [sx - 8.0, sx + 6.0] {
        painter.rect_filled(
            Rect::from_min_max(p(lx - 2.5, base - 1.0), p(lx + 2.5, base + 5.0)),
            2.0,
            color,
        );
    }
    painter.add(egui::Shape::convex_polygon(
        vec![
            p(sx - rx + 1.0, base - 3.0),
            p(sx - rx + 1.0, base),
            p(sx - rx - 4.0, base),
        ],
        color,
        Stroke::NONE,
    ));
    painter.rect_filled(
        Rect::from_min_max(p(sx + rx - 3.0, base - 6.0), p(sx + rx + 4.0, base - 1.0)),
        2.0,
        color,
    );
    painter.circle_filled(p(sx + rx + 6.0, base - 6.0), 4.0, color);
    // casco: meia elipse
    let dome: Vec<Pos2> = (0..=32)
        .map(|i| {
            let t = std::f32::consts::PI * i as f32 / 32.0;
            p(sx + rx * t.cos(), base - ry * t.sin())
        })
        .collect();
    painter.add(egui::Shape::convex_polygon(dome, color, Stroke::NONE));
    // desenho do casco
    let line = Stroke::new(1.6, Color32::from_rgb(30, 30, 36));
    painter.line_segment([p(sx - rx, base), p(sx + rx, base)], line);
    painter.add(egui::Shape::line(
        vec![
            p(sx - 5.0, base - 1.5),
            p(sx - 3.0, base - 7.0),
            p(sx + 3.0, base - 7.0),
            p(sx + 5.0, base - 1.5),
        ],
        line,
    ));
    painter.line_segment([p(sx - 3.0, base - 7.0), p(sx - 6.0, base - 9.5)], line);
    painter.line_segment([p(sx + 3.0, base - 7.0), p(sx + 6.0, base - 9.5)], line);
}

/// Lua crescente: região do círculo externo fora de um círculo deslocado.
fn paint_crescent(painter: &egui::Painter, c: Pos2, r1: f32, color: Color32) {
    let d = Vec2::new(r1 * 0.55, -r1 * 0.35); // deslocamento do círculo que "morde"
    let r2 = r1 * 0.9;
    let dist = d.length();
    let u = d / dist;
    let perp = Vec2::new(-u.y, u.x);
    // interseções dos dois círculos
    let a = (r1 * r1 - r2 * r2 + dist * dist) / (2.0 * dist);
    let h = (r1 * r1 - a * a).max(0.0).sqrt();
    let p_plus = c + u * a + perp * h;
    let p_minus = c + u * a - perp * h;

    // arco de cada círculo de p+ a p-, passando pela direção oposta a `d`
    let base = (-u).angle();
    let wrap = |x: f32| {
        let tau = std::f32::consts::TAU;
        (x + std::f32::consts::PI).rem_euclid(tau) - std::f32::consts::PI
    };
    let arc = |center: Pos2, radius: f32, n: usize| -> Vec<Pos2> {
        let d0 = wrap((p_plus - center).angle() - base);
        let d1 = wrap((p_minus - center).angle() - base);
        (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                let ang = base + d0 + (d1 - d0) * t;
                center + Vec2::angled(ang) * radius
            })
            .collect()
    };
    let n = 32;
    let outer = arc(c, r1, n);
    let inner = arc(c + d, r2, n);

    let mut mesh = egui::Mesh::default();
    for (o, i) in outer.iter().zip(&inner) {
        mesh.colored_vertex(*o, color);
        mesh.colored_vertex(*i, color);
    }
    for k in 0..n as u32 {
        let (o0, i0, o1, i1) = (2 * k, 2 * k + 1, 2 * k + 2, 2 * k + 3);
        mesh.add_triangle(o0, i0, o1);
        mesh.add_triangle(i0, i1, o1);
    }
    painter.add(egui::Shape::mesh(mesh));
    // contorno fino para suavizar as bordas (antialiasing)
    let mut outline = outer;
    outline.extend(inner.into_iter().rev());
    painter.add(egui::Shape::closed_line(outline, Stroke::new(1.0, color)));
}

/// Janela (tecla M) para escolher os monitores de projeção.
pub fn draw_monitor_panel(
    ctx: &egui::Context,
    open: &mut bool,
    monitors: &[Monitor],
    monitor_error: Option<&str>,
    selected: &mut [bool],
    projecting: bool,
) -> Vec<Action> {
    let mut actions = Vec::new();
    egui::Window::new("Monitores de projeção")
        .open(open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::RIGHT_TOP, Vec2::new(-20.0, 20.0))
        .show(ctx, |ui| {
            if let Some(e) = monitor_error {
                ui.colored_label(ERROR_RED, e);
            }
            if monitors.is_empty() {
                ui.label("Nenhum monitor encontrado.");
            }
            for (m, sel) in monitors.iter().zip(selected.iter_mut()) {
                ui.checkbox(sel, m.describe());
            }
            ui.separator();
            ui.horizontal(|ui| {
                if projecting {
                    if ui.button("⏹ Parar projeção (Esc)").clicked() {
                        actions.push(Action::StopProjection);
                    }
                } else if ui.button("▶ Projetar (F11)").clicked() {
                    actions.push(Action::ToggleProjection);
                }
            });
        });
    actions
}

/// Janela (tecla F) para escolher a fonte da letra, o estilo e o tamanho.
/// `nav`: quantas fontes andar na lista (↑ ↓) neste quadro.
/// Devolve o estilo novo quando algo muda.
pub fn draw_font_panel(
    ctx: &egui::Context,
    open: &mut bool,
    catalog: Option<&FontCatalog>,
    search: &mut String,
    style: &LyricsStyle,
    nav: isize,
    scroll_to_current: bool,
) -> Option<LyricsStyle> {
    let mut new = style.clone();
    egui::Window::new("Fonte da letra")
        .open(open)
        .collapsible(false)
        .resizable(false)
        .default_width(340.0)
        .default_pos(Pos2::new(20.0, 20.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.strong("Fonte:");
                match &style.font {
                    Some(f) => ui.strong(&f.family),
                    None => ui.strong("Padrão (negrito)"),
                };
            });
            let Some(catalog) = catalog else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Procurando as fontes instaladas…");
                });
                return;
            };

            ui.add(
                egui::TextEdit::singleline(search)
                    .id(font_search_id())
                    .hint_text("Buscar fonte…")
                    .desired_width(f32::INFINITY),
            );
            let query = search.to_lowercase();
            let shown: Vec<_> = catalog
                .families
                .iter()
                .filter(|f| f.name.to_lowercase().contains(&query))
                .collect();
            // Mantém o peso/itálico anteriores, se a família nova tiver
            let (w, it) = style
                .font
                .as_ref()
                .map(|f| (f.weight, f.italic))
                .unwrap_or((700, false));
            let pick = |fam: &crate::fonts::Family| Some(fam.closest(w, it).choice(&fam.name));
            // Posição na lista (uma variante agrupada conta como a família
            // que a representa)
            let position = |font: &Option<FontChoice>| {
                let name = catalog.find(&font.as_ref()?.family)?.name.as_str();
                shown.iter().position(|f| f.name == name)
            };

            // ↑ ↓: anda na lista (filtrada pela busca) a partir da fonte atual
            let mut scroll_to = None;
            if nav != 0 && !shown.is_empty() {
                let last = shown.len() as isize - 1;
                let idx = match position(&style.font) {
                    Some(i) => (i as isize + nav).clamp(0, last),
                    None if nav > 0 => 0,
                    None => last,
                } as usize;
                new.font = pick(shown[idx]);
                scroll_to = Some(idx);
            } else if scroll_to_current {
                // Ao abrir a janela, a lista já mostra a fonte atual
                scroll_to = position(&style.font);
            }

            let row_h = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
            let list_h = 220.0;
            let mut area = egui::ScrollArea::vertical()
                .max_height(list_h)
                .auto_shrink([false, true]);
            if let Some(idx) = scroll_to {
                // Mantém a fonte escolhida no meio da lista visível
                let pitch = row_h + ui.spacing().item_spacing.y;
                let offset = idx as f32 * pitch - (list_h - pitch) / 2.0;
                area = area.vertical_scroll_offset(offset.max(0.0));
            }
            let selected_idx = position(&new.font);
            area.show_rows(ui, row_h, shown.len(), |ui, range| {
                for i in range {
                    let fam = shown[i];
                    if ui
                        .selectable_label(selected_idx == Some(i), &fam.name)
                        .clicked()
                    {
                        new.font = pick(fam);
                    }
                }
            });
            if shown.is_empty() {
                ui.label("Nenhuma fonte encontrada.");
            }

            if let Some(font) = &style.font {
                if let Some(fam) = catalog.find(&font.family) {
                    let current = fam.closest(font.weight, font.italic);
                    egui::ComboBox::from_label("Peso")
                        .selected_text(current.label())
                        .show_ui(ui, |ui| {
                            for face in &fam.faces {
                                let sel =
                                    face.weight == current.weight && face.italic == current.italic;
                                if ui.selectable_label(sel, face.label()).clicked() {
                                    new.font = Some(face.choice(&fam.name));
                                }
                            }
                        });
                }
            }
            if ui.button("Usar fonte padrão").clicked() {
                new.font = None;
            }

            ui.separator();
            ui.horizontal(|ui| {
                let mut effect = new.effect();
                for (i, label) in ["Normal", "Sombra", "Borda"].iter().enumerate() {
                    ui.radio_value(&mut effect, i, *label);
                }
                new.set_effect(effect);
            });
            ui.horizontal(|ui| {
                // Tamanho da fonte que está escolhida (cada uma guarda o seu)
                ui.label("Tamanho:");
                let mut size = new.size_percent();
                ui.add(
                    egui::DragValue::new(&mut size)
                        .range(crate::style::SIZE_MIN..=crate::style::SIZE_MAX)
                        .speed(1.0)
                        .suffix("%"),
                );
                if size != 100 && ui.button("100%").clicked() {
                    size = 100;
                }
                new.set_size_percent(size);
            });
            ui.weak(
                "↑ ↓ percorrem as fontes, ← → mudam o tamanho. Feche (F) para as setas \
                 voltarem a trocar vídeo e estilo.",
            );
        });
    (new != *style).then_some(new)
}

/// Janela (Shift+T) para editar o texto da letra. Blocos separados por linha
/// em branco viram slides. `focus`: põe o cursor no texto (ao abrir).
/// `slide`: (slide exibido, total). `timer`: troca automática dos slides.
/// Devolve o estilo novo quando o texto ou o intervalo mudam.
pub fn draw_text_panel(
    ctx: &egui::Context,
    open: &mut bool,
    style: &LyricsStyle,
    focus: bool,
    slide: (usize, usize),
    timer: &mut bool,
) -> Option<LyricsStyle> {
    let mut new = style.clone();
    egui::Window::new("Texto da letra")
        .open(open)
        .collapsible(false)
        .resizable(true)
        .default_width(420.0)
        .default_pos(Pos2::new(380.0, 20.0))
        .show(ctx, |ui| {
            ui.weak("Uma linha em branco separa os slides.");
            let editor = egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut new.text)
                            .desired_rows(10)
                            .desired_width(f32::INFINITY),
                    )
                })
                .inner;
            if focus {
                editor.request_focus();
            }
            ui.horizontal(|ui| {
                let (shown, total) = slide;
                match total {
                    0 => ui.label("Sem texto"),
                    1 => ui.label("1 slide"),
                    _ => ui.label(format!("Slide {} de {}", shown + 1, total)),
                };
                if new.text != crate::style::SAMPLE_LYRICS
                    && ui.button("Texto de exemplo").clicked()
                {
                    new.text = crate::style::SAMPLE_LYRICS.to_string();
                }
            });
            ui.horizontal(|ui| {
                ui.checkbox(timer, "Trocar sozinho a cada");
                ui.add(
                    egui::DragValue::new(&mut new.slide_interval_secs)
                        .range(1..=600)
                        .suffix(" s"),
                );
                ui.weak("(Ctrl+T)");
            });
            ui.weak("t: próximo slide · Esc sai do campo de texto; de novo, fecha a janela");
        });
    (new != *style).then_some(new)
}

/// Cor de amostra de cada grupo na janela de cores.
fn family_color(name: &str) -> Color32 {
    let hex = match name {
        "Rosa" => "#ec4899",
        "Vermelho" => "#dc2626",
        "Laranja" => "#ea7a0c",
        "Amarelo" => "#eab308",
        "Verde" => "#16a34a",
        "Ciano" => "#06b6d4",
        "Azul" => "#2563eb",
        "Roxo" => "#7c3aed",
        _ => "#6b7280",
    };
    Color32::from_hex(hex).unwrap_or(Color32::GRAY)
}

/// O que foi clicado na janela de cores.
pub enum ColorPanelEvent {
    /// Filtrar pelo grupo (None = todas).
    Pick(Option<String>),
    /// Analisar as cores (os vídeos ainda não analisados).
    Analyze,
    /// Filtros de avaliação e tipo (clicados).
    Action(Action),
}

/// Janela (tecla V) de filtros: avaliação, tipo e grupo de cor. ↑ ↓ trocam o
/// grupo (tratados em `input_actions`); um clique também. Sem análise, ou com
/// vídeos novos, oferece analisar; `analyzing` é o andamento (feitos, total).
pub fn draw_color_panel(
    ctx: &egui::Context,
    open: &mut bool,
    state: &AppState,
    analyzing: Option<(usize, usize)>,
    analysis_error: Option<&str>,
) -> Option<ColorPanelEvent> {
    let mut event = None;
    egui::Window::new("Filtros")
        .open(open)
        .collapsible(false)
        .resizable(false)
        .default_width(260.0)
        .default_pos(Pos2::new(20.0, 20.0))
        .show(ctx, |ui| {
            ui.set_max_width(300.0);
            ui.strong("Avaliação (A)");
            ui.horizontal_wrapped(|ui| {
                for f in RatingFilter::ALL {
                    let label = format!("{} ({})", f.label(), state.count_with_rating(f));
                    let selected = state.rating_filter() == f;
                    if ui.selectable_label(selected, label).clicked() && !selected {
                        event = Some(ColorPanelEvent::Action(Action::SetRatingFilter(f)));
                    }
                }
            });
            ui.add_space(4.0);
            ui.strong("Tipo (Shift+C)");
            ui.horizontal_wrapped(|ui| {
                for f in KindFilter::ALL {
                    let label = format!("{} ({})", f.label(), state.count_with_kind(f));
                    let selected = state.kind_filter() == f;
                    if ui.selectable_label(selected, label).clicked() && !selected {
                        event = Some(ColorPanelEvent::Action(Action::SetKindFilter(f)));
                    }
                }
            });
            ui.add_space(4.0);
            ui.strong("Cor (↑ ↓)");
            if state.has_analysis() {
                let current = state.color_filter();
                for (option, count) in state.color_options() {
                    let selected = option.as_deref() == current;
                    let resp = ui
                        .horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                            match &option {
                                Some(g) => {
                                    ui.painter().rect_filled(rect, 3.0, family_color(g));
                                }
                                None => {
                                    // "Todas": um arco-íris pequeno
                                    let colors = ["Vermelho", "Amarelo", "Verde", "Azul"];
                                    let w = rect.width() / colors.len() as f32;
                                    for (k, c) in colors.iter().enumerate() {
                                        let r = Rect::from_min_size(
                                            rect.min + Vec2::new(w * k as f32, 0.0),
                                            Vec2::new(w, rect.height()),
                                        );
                                        ui.painter().rect_filled(r, 0.0, family_color(c));
                                    }
                                }
                            }
                            let label =
                                format!("{} ({})", option.as_deref().unwrap_or("Todas"), count);
                            ui.selectable_label(selected, label)
                        })
                        .inner;
                    if resp.clicked() && !selected {
                        event = Some(ColorPanelEvent::Pick(option.clone()));
                    }
                }
                ui.add_space(4.0);
                ui.weak("Shift+V limpa todos os filtros · V ou Esc fecha");
                ui.separator();
            } else {
                ui.label("As cores dos vídeos desta pasta ainda não foram analisadas.");
                ui.add_space(4.0);
            }

            let pending = state.unanalyzed_count();
            match analyzing {
                Some((done, total)) => {
                    let frac = if total == 0 {
                        0.0
                    } else {
                        done as f32 / total as f32
                    };
                    ui.label("Analisando as cores…");
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .text(format!("{} de {}", done, total))
                            .desired_width(220.0),
                    );
                    ui.weak("Dá para continuar usando o app enquanto isso.");
                }
                None if pending > 0 => {
                    let label = if state.has_analysis() {
                        format!("Analisar {} vídeo(s) novo(s)", pending)
                    } else {
                        "Analisar as cores".to_string()
                    };
                    if ui.button(label).clicked() {
                        event = Some(ColorPanelEvent::Analyze);
                    }
                    if !state.has_analysis() {
                        ui.weak("Leva alguns segundos por vídeo.");
                    }
                }
                None => {}
            }
            if let Some(e) = analysis_error {
                ui.colored_label(ERROR_RED, e);
            }
        });
    event
}

/// Janela (Shift+X) que confirma e manda para a lixeira os vídeos marcados
/// para excluir. Devolve true quando o usuário confirma.
pub fn draw_purge_panel(
    ctx: &egui::Context,
    open: &mut bool,
    plan: &crate::curation::PurgePlan,
) -> bool {
    use crate::curation::human_size;
    let mut confirmed = false;
    let mut cancel = false;
    egui::Window::new("Apagar excluídos")
        .open(open)
        .collapsible(false)
        .resizable(false)
        .default_width(380.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            if plan.is_empty() {
                ui.label("Nenhum vídeo marcado para excluir (X).");
                return;
            }
            let n = plan.to_delete.len();
            if n > 0 {
                ui.label(format!(
                    "{} vídeo(s) marcado(s) com X ({}) vão para a lixeira:",
                    n,
                    human_size(plan.total_bytes())
                ));
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (name, size) in &plan.to_delete {
                            ui.horizontal(|ui| {
                                ui.label(name);
                                ui.weak(human_size(*size));
                            });
                        }
                    });
            }
            if !plan.orphans.is_empty() {
                ui.add_space(4.0);
                ui.weak(format!(
                    "Também tira do {} {} marcação(ões) de vídeos que não existem mais.",
                    crate::curation::CURATION_FILE,
                    plan.orphans.len()
                ));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let label = if n > 0 {
                    format!("Mover {} para a lixeira", n)
                } else {
                    "Limpar as marcações".to_string()
                };
                let button =
                    egui::Button::new(RichText::new(label).color(Color32::WHITE)).fill(RED);
                if ui.add(button).clicked() {
                    confirmed = true;
                }
                if ui.button("Cancelar").clicked() {
                    cancel = true;
                }
            });
            ui.weak("Dá para recuperar os vídeos pela lixeira do sistema.");
        });
    if cancel {
        *open = false;
    }
    confirmed
}

/// Id fixo do campo de busca de fonte (para as setas saberem onde está o foco).
fn font_search_id() -> egui::Id {
    egui::Id::unique("busca-fonte")
}

/// Aviso rápido no topo da janela (ex.: efeito da letra trocado pelas setas).
pub fn draw_toast(ctx: &egui::Context, text: &str) {
    egui::Area::new(egui::Id::unique("aviso"))
        .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 30.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_black_alpha(200))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(16, 8))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(text).size(20.0).color(Color32::WHITE))
                            .wrap_mode(egui::TextWrapMode::Extend),
                    );
                });
        });
}

// ---------------------------------------------------------------- teclado

/// Converte as teclas pressionadas neste quadro em ações. Funciona igual na
/// janela principal e nas de projeção.
///
/// Para que servem ↑ ↓ (e, com fontes, ← →) neste momento.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Arrows {
    /// ↑ ↓ alternam o estilo da letra.
    Style,
    /// Janela de fontes aberta: ↑ ↓ percorrem as fontes (e repetem ao segurar)
    /// e ← → mudam o tamanho da letra.
    Fonts,
    /// Janela de cores aberta: ↑ ↓ percorrem os grupos de cor.
    Colors,
    /// Galeria: as setas andam pela grade (e Enter, PageUp/Down, Home/End e
    /// + − valem).
    Gallery,
}

pub fn input_actions(ctx: &egui::Context, arrows: Arrows) -> Vec<Action> {
    let browsing_fonts = arrows == Arrows::Fonts;
    let grid = arrows == Arrows::Gallery;
    // Digitando num campo de texto, as teclas são do campo. Só na busca de
    // fonte ↑ ↓ continuam percorrendo as fontes (no texto da letra, elas movem
    // o cursor entre as linhas).
    let typing = ctx.text_edit_focused();
    let in_search = ctx.memory(|m| m.focused()) == Some(font_search_id());
    if typing && !(browsing_fonts && in_search) {
        return Vec::new();
    }
    let actions = ctx.input(|i| {
        let mut out = Vec::new();
        for ev in &i.events {
            let egui::Event::Key {
                key,
                pressed: true,
                repeat,
                modifiers,
                ..
            } = ev
            else {
                continue;
            };
            let ctrl = modifiers.ctrl || modifiers.command || modifiers.mac_cmd;
            if ctrl || modifiers.alt {
                // Único atalho com Ctrl: Ctrl+T liga/desliga o temporizador
                if *key == Key::T
                    && ctrl
                    && !modifiers.alt
                    && !modifiers.shift
                    && !*repeat
                    && !typing
                {
                    out.push(Action::ToggleSlideTimer);
                }
                continue;
            }
            let action = match key {
                Key::ArrowUp if browsing_fonts => Some(Action::PrevFont),
                Key::ArrowDown if browsing_fonts => Some(Action::NextFont),
                _ if typing => None,
                Key::ArrowUp if arrows == Arrows::Colors => Some(Action::PrevColorGroup),
                Key::ArrowDown if arrows == Arrows::Colors => Some(Action::NextColorGroup),
                // Com a janela de fonte aberta, ← → mudam o tamanho da letra
                Key::ArrowRight if browsing_fonts => Some(Action::BiggerLyrics),
                Key::ArrowLeft if browsing_fonts => Some(Action::SmallerLyrics),
                Key::ArrowRight if grid => Some(Action::GridMove(1, 0)),
                Key::ArrowLeft if grid => Some(Action::GridMove(-1, 0)),
                Key::ArrowDown if grid => Some(Action::GridMove(0, 1)),
                Key::ArrowUp if grid => Some(Action::GridMove(0, -1)),
                Key::PageDown if grid => Some(Action::GridPage(1)),
                Key::PageUp if grid => Some(Action::GridPage(-1)),
                Key::ArrowRight => Some(Action::Next),
                Key::ArrowLeft => Some(Action::Prev),
                _ if *repeat => None, // só as setas (e PageUp/Down) repetem
                Key::Home if grid => Some(Action::GridHome),
                Key::End if grid => Some(Action::GridEnd),
                Key::Enter if grid => Some(Action::OpenSelected),
                Key::Plus | Key::Equals if grid => Some(Action::GridZoom(1)),
                Key::Minus if grid => Some(Action::GridZoom(-1)),
                Key::G => Some(Action::ToggleGallery),
                Key::L => Some(Action::ToggleLyrics),
                Key::ArrowUp => Some(Action::NextLyricsEffect),
                Key::ArrowDown => Some(Action::PrevLyricsEffect),
                Key::Space => Some(Action::ToggleStatus(Status::Selecionado)),
                Key::X if modifiers.shift => Some(Action::TogglePurgePanel),
                Key::X => Some(Action::ToggleStatus(Status::Excluir)),
                Key::E => Some(Action::ToggleTagNamed(TAG_ESCURECER)),
                Key::D => Some(Action::ToggleTagNamed(TAG_DEVAGAR)),
                Key::C if modifiers.shift => Some(Action::CycleKindFilter),
                Key::C => Some(Action::ToggleTagNamed(TAG_CONTADOR)),
                Key::F => Some(Action::ToggleFontPanel),
                Key::T if modifiers.shift => Some(Action::ToggleTextPanel),
                Key::T => Some(Action::NextSlide),
                Key::B => Some(Action::ToggleTagNamed(TAG_LETRA_PRETA)),
                Key::H => Some(Action::CycleDisplayMode),
                Key::V if modifiers.shift => Some(Action::ClearFilters),
                Key::A => Some(Action::CycleRatingFilter),
                Key::V => Some(Action::ToggleColorPanel),
                Key::M => Some(Action::ToggleMonitorPanel),
                Key::P => Some(Action::ChangeFolder),
                Key::F11 => Some(Action::ToggleProjection),
                Key::Escape => Some(Action::Escape),
                _ => None,
            };
            out.extend(action);
        }
        out
    });
    if !typing {
        // Espaço é o atalho de selecionar: tira a tecla da fila para que um
        // botão com foco (ex.: clicado antes) não seja acionado junto.
        ctx.input_mut(|i| {
            i.events.retain(|e| {
                !matches!(
                    e,
                    egui::Event::Key {
                        key: Key::Space,
                        pressed: true,
                        ..
                    }
                )
            })
        });
    }
    actions
}

fn fmt_number(x: f64) -> String {
    if (x - x.round()).abs() < 0.005 {
        format!("{}", x.round() as i64)
    } else {
        format!("{:.2}", x)
            .trim_end_matches('0')
            .trim_end_matches('.')
            .replace('.', ",")
    }
}

/// "29,97 fps", ou com a tag devagar "30 fps · 0,5× → 15 fps".
pub fn fps_label(fps: f64, speed: f64) -> String {
    if (speed - 1.0).abs() < f64::EPSILON {
        format!("{} fps", fmt_number(fps))
    } else {
        format!(
            "{} fps · {}× → {} fps",
            fmt_number(fps),
            fmt_number(speed),
            fmt_number(fps * speed)
        )
    }
}

// ---------------------------------------------------------------- galeria

/// O que a galeria precisa para desenhar a página atual.
pub struct GalleryView {
    pub cells: Vec<GalleryCell>,
    pub page: usize,
    pub pages: usize,
    /// Gerando prévias: (feitas, total).
    pub generating: Option<(usize, usize)>,
    pub error: Option<String>,
}

pub struct GalleryCell {
    /// Posição entre os vídeos filtrados.
    pub pos: usize,
    pub name: String,
    pub texture: Option<(egui::TextureId, Vec2)>,
    /// A prévia ainda não existe.
    pub pending: bool,
}

/// Altura reservada para a barra da galeria no modo completo do H.
const GALLERY_BAR_H: f32 = 64.0;

/// Retângulos dos quadrinhos (16:9) de uma grade `cols` x `rows` centrada em
/// `area`, linha por linha.
pub fn grid_cells(area: Rect, cols: usize, rows: usize) -> Vec<Rect> {
    let (gap, margin) = (8.0, 16.0);
    let avail = area.shrink(margin);
    let (c, r) = (cols as f32, rows as f32);
    let cw = ((avail.width() - gap * (c - 1.0)) / c).max(1.0);
    let ch = ((avail.height() - gap * (r - 1.0)) / r).max(1.0);
    let (w, h) = if cw / ch > 16.0 / 9.0 {
        (ch * 16.0 / 9.0, ch)
    } else {
        (cw, cw * 9.0 / 16.0)
    };
    let total = Vec2::new(w * c + gap * (c - 1.0), h * r + gap * (r - 1.0));
    let origin = avail.center() - total / 2.0;
    (0..rows)
        .flat_map(|row| {
            (0..cols).map(move |col| {
                Rect::from_min_size(
                    origin + Vec2::new(col as f32 * (w + gap), row as f32 * (h + gap)),
                    Vec2::new(w, h),
                )
            })
        })
        .collect()
}

/// Área da grade dentro da janela (no modo completo, deixa espaço para a
/// barra embaixo).
pub fn gallery_area(screen: Rect, mode: DisplayMode) -> Rect {
    if mode == DisplayMode::Full {
        Rect::from_min_max(
            screen.min,
            Pos2::new(screen.max.x, screen.max.y - GALLERY_BAR_H),
        )
    } else {
        screen
    }
}

fn draw_gallery(
    ui: &mut egui::Ui,
    state: &AppState,
    scene: &Scene,
    gallery: &GalleryView,
    fps: Option<f64>,
    extra_error: Option<&str>,
) -> Vec<Action> {
    let mut actions = Vec::new();
    let screen = ui.max_rect();
    let painter = ui.painter().clone();
    painter.rect_filled(screen, 0.0, Color32::BLACK);
    let peek = ui.input(|i| i.modifiers.shift) && !ui.ctx().text_edit_focused();
    let marks_visible = match state.display_mode {
        DisplayMode::Full | DisplayMode::Indicators => true,
        DisplayMode::VideoOnly => peek,
    };
    let full = state.display_mode == DisplayMode::Full;
    let (cols, rows) = state.grid();
    let cells = grid_cells(gallery_area(screen, state.display_mode), cols, rows);
    let selected = state.position().0;
    // A miniatura é a tela inteira reduzida (para a letra encolher junto)
    let k = cells
        .first()
        .map(|c| c.width() / screen.width())
        .unwrap_or(1.0);

    for (cell, item) in cells.iter().zip(&gallery.cells) {
        let mark = state.mark_of(&item.name);
        let p = painter.with_clip_rect(*cell);
        p.rect_filled(*cell, 0.0, Color32::from_gray(24));
        match item.texture {
            Some((texture, size)) => {
                p.image(texture, *cell, cover_uv(cell.size(), size), Color32::WHITE);
            }
            None => {
                let msg = if item.pending {
                    "Gerando prévia…"
                } else {
                    "Sem prévia"
                };
                p.text(
                    cell.center(),
                    Align2::CENTER_CENTER,
                    msg,
                    FontId::proportional(13.0),
                    Color32::from_gray(140),
                );
            }
        }
        if mark.has_tag(TAG_ESCURECER) {
            p.rect_filled(*cell, 0.0, Color32::from_black_alpha(102));
        }
        if !state.lyrics_hidden && !mark.has_tag(TAG_CONTADOR) {
            // Cada vídeo com a cor de letra dele
            let mut cell_scene = scene.clone();
            cell_scene.lyrics_white = !mark.has_tag(TAG_LETRA_PRETA);
            draw_lyrics(&p, *cell, &cell_scene, k);
        }
        if mark.status == Some(Status::Excluir) {
            p.rect_stroke(
                *cell,
                0.0,
                Stroke::new((20.0 * k).max(3.0), RED),
                StrokeKind::Inside,
            );
        }
        if marks_visible {
            draw_cell_marks(&p, *cell, &mark);
        }
        if full {
            // Nome do vídeo numa faixa no alto do quadrinho
            let strip = Rect::from_min_size(cell.min, Vec2::new(cell.width(), 20.0));
            p.rect_filled(strip, 0.0, Color32::from_black_alpha(150));
            p.text(
                strip.left_center() + Vec2::new(6.0, 0.0),
                Align2::LEFT_CENTER,
                &item.name,
                FontId::proportional(12.0),
                Color32::from_gray(220),
            );
        }
        if item.pos == selected {
            painter.rect_stroke(
                *cell,
                2.0,
                Stroke::new(3.0, Color32::WHITE),
                StrokeKind::Outside,
            );
        }
        let resp = ui.interact(
            *cell,
            egui::Id::unique(("quadrinho", item.pos)),
            Sense::click(),
        );
        if resp.clicked() || resp.double_clicked() {
            actions.push(Action::SelectPosition(item.pos));
        }
        if resp.double_clicked() {
            actions.push(Action::OpenSelected);
        }
    }

    if gallery.cells.is_empty() {
        painter.text(
            screen.center(),
            Align2::CENTER_CENTER,
            "Nenhum vídeo para mostrar.",
            FontId::proportional(18.0),
            Color32::from_gray(160),
        );
    }
    if full || peek {
        draw_gallery_bar(ui.ctx(), state, gallery, fps, extra_error);
    }
    actions
}

/// Marcações de um quadrinho, num canto embaixo à direita.
fn draw_cell_marks(painter: &egui::Painter, cell: Rect, mark: &crate::curation::Mark) {
    let icons = indicator_icons(mark);
    if icons.is_empty() {
        return;
    }
    let gap = 6.0;
    let width: f32 =
        icons.iter().map(|i| indicator_width(*i)).sum::<f32>() + gap * (icons.len() - 1) as f32;
    let pill = Rect::from_min_size(
        cell.max - Vec2::new(width + 16.0, 30.0 + 12.0),
        Vec2::new(width + 12.0, 36.0),
    );
    painter.rect_filled(pill, 10.0, Color32::from_rgba_unmultiplied(15, 15, 15, 170));
    let mut x = pill.left() + 6.0;
    for icon in icons {
        let w = indicator_width(icon);
        let r = Rect::from_min_size(Pos2::new(x, pill.top() + 3.0), Vec2::new(w, 30.0));
        paint_indicator(painter, r, icon);
        x += w + gap;
    }
}

/// Barra embaixo da galeria: o vídeo selecionado, a página e as teclas.
fn draw_gallery_bar(
    ctx: &egui::Context,
    state: &AppState,
    gallery: &GalleryView,
    fps: Option<f64>,
    extra_error: Option<&str>,
) {
    egui::Area::new(egui::Id::unique("barra-galeria"))
        .anchor(Align2::LEFT_BOTTOM, Vec2::new(16.0, -10.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(15, 15, 15, 220))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        info_row(ui, state, fps);
                        let gray = Color32::from_gray(0xbb);
                        let (cols, rows) = state.grid();
                        ui.label(
                            RichText::new(format!(
                                "Página {} de {} · grade {}x{}",
                                gallery.page + 1,
                                gallery.pages,
                                cols,
                                rows
                            ))
                            .size(14.0)
                            .color(gray),
                        );
                        if let Some((done, total)) = gallery.generating {
                            ui.add(
                                egui::ProgressBar::new(done as f32 / total.max(1) as f32)
                                    .text(format!("Prévias {} de {}", done, total))
                                    .desired_width(160.0),
                            );
                        }
                        let errors = [
                            gallery.error.as_deref(),
                            state.error.as_deref(),
                            extra_error,
                        ];
                        for err in errors.into_iter().flatten() {
                            ui.label(RichText::new(err).color(ERROR_RED));
                        }
                        let mut job = LayoutJob::default();
                        for (keys, label) in [
                            ("Setas", "Escolher"),
                            ("Enter", "Abrir"),
                            ("PgUp PgDn", "Página"),
                            ("+ −", "Grade"),
                            ("G", "Voltar"),
                        ] {
                            text_job(&mut job, "  ", gray, 0.0);
                            kbd_job(&mut job, keys);
                            text_job(&mut job, label, gray, 6.0);
                        }
                        ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend));
                    });
                });
        });
}

/// Desenha a janela principal conforme o modo de exibição (ou a galeria).
pub fn draw_main(
    ui: &mut egui::Ui,
    state: &AppState,
    scene: &Scene,
    gallery: Option<&GalleryView>,
    fps: Option<f64>,
    extra_error: Option<&str>,
) -> Vec<Action> {
    if let Some(gallery) = gallery {
        return draw_gallery(ui, state, scene, gallery, fps, extra_error);
    }
    let rect = ui.max_rect();
    let painter = ui.painter();
    draw_scene(painter, rect, scene);
    if state.current_mark().status == Some(Status::Excluir) {
        draw_exclusion_border(painter, rect);
    }
    // Shift segurado espia as informações nos modos mais limpos (menos
    // enquanto se digita num campo de texto)
    let peek = ui.input(|i| i.modifiers.shift) && !ui.ctx().text_edit_focused();
    match state.display_mode {
        DisplayMode::Full => return draw_hud(ui.ctx(), rect, state, fps, extra_error),
        DisplayMode::Indicators => draw_indicators(ui.ctx(), state),
        DisplayMode::VideoOnly if peek => draw_indicators(ui.ctx(), state),
        DisplayMode::VideoOnly => {}
    }
    if peek {
        draw_info_overlay(ui.ctx(), state, fps);
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotulo_de_fps() {
        assert_eq!(fps_label(30.0, 1.0), "30 fps");
        assert_eq!(fps_label(29.97002997, 1.0), "29,97 fps");
        assert_eq!(fps_label(30.0, 0.5), "30 fps · 0,5× → 15 fps");
        assert_eq!(fps_label(25.0, 0.5), "25 fps · 0,5× → 12,5 fps");
    }

    #[test]
    fn cover_corta_laterais_de_video_mais_largo() {
        let uv = cover_uv(Vec2::new(1000.0, 1000.0), Vec2::new(2000.0, 1000.0));
        assert!((uv.min.x - 0.25).abs() < 1e-6 && (uv.max.x - 0.75).abs() < 1e-6);
        assert_eq!((uv.min.y, uv.max.y), (0.0, 1.0));
    }

    #[test]
    fn cover_corta_topo_de_video_mais_alto() {
        let uv = cover_uv(Vec2::new(1920.0, 1080.0), Vec2::new(1080.0, 1920.0));
        assert_eq!((uv.min.x, uv.max.x), (0.0, 1.0));
        assert!(uv.min.y > 0.0 && uv.max.y < 1.0);
    }
}
