//! Galeria (g): a grade de miniaturas, cada uma com a prévia tocando, a
//! letra e as marcações, e a barra com a página e as teclas.

use super::*;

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
    /// Taxa de bits do vídeo, se medida e acima do limite.
    pub heavy: Option<f64>,
    /// Corte na volta do loop.
    pub loop_cut: bool,
    /// O vídeo tem som (pela análise dos vídeos).
    pub audio: bool,
}

/// Altura reservada para a barra da galeria no modo completo do H.
pub(super) const GALLERY_BAR_H: f32 = 64.0;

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

pub(super) fn draw_gallery(
    ui: &mut egui::Ui,
    state: &AppState,
    scene: &Scene,
    gallery: &GalleryView,
    peek: bool,
    info: &VideoInfo,
    extra_error: Option<&str>,
) -> Vec<Action> {
    let mut actions = Vec::new();
    let screen = ui.max_rect();
    let painter = ui.painter().clone();
    painter.rect_filled(screen, 0.0, Color32::BLACK);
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
            draw_cell_badges(&p, *cell, &mark, item);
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
            // Sem o foco do Tab: as setas já andam pela grade
            Sense::CLICK,
        );
        if resp.clicked() || resp.double_clicked() {
            actions.push(Action::SelectPosition(item.pos));
        }
        if resp.double_clicked() {
            actions.push(Action::OpenSelected);
        } else if resp.clicked() {
            // Ctrl+Clique: este vídeo no gerenciador de arquivos (já é o
            // selecionado); Shift+Clique: os que passam pelos filtros
            actions.extend(reveal_click(ui));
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
        draw_gallery_bar(ui.ctx(), state, gallery, info, extra_error);
    }
    actions
}

/// Miniatura em que os selos e as marcações aparecem no tamanho normal; nas
/// menores, eles diminuem junto.
const BADGES_FULL_WIDTH: f32 = 450.0;
/// Menor escala dos selos (abaixo disso, o texto não se lê).
const BADGES_MIN_SCALE: f32 = 0.4;
/// Margem dos selos até a borda da miniatura, e entre um e outro.
const BADGE_MARGIN: f32 = 10.0;
const BADGE_GAP: f32 = 6.0;
/// Folga do texto dentro do selo (dos lados, em cima e embaixo).
const BADGE_PAD: Vec2 = Vec2::new(8.0, 4.0);
/// Entre os ícones das marcações.
const ICON_GAP: f32 = 6.0;

/// Selos e marcações embaixo da miniatura: à esquerda, os vermelhos (taxa de
/// bits, "com som"); à direita, as marcações no canto e o "corte no loop" ao
/// lado delas. Em miniaturas pequenas, ou quando não cabem lado a lado, tudo
/// diminui na mesma proporção.
fn draw_cell_badges(
    painter: &egui::Painter,
    cell: Rect,
    mark: &crate::curation::Mark,
    item: &GalleryCell,
) {
    let reds: Vec<String> = item
        .heavy
        .map(mbps_label)
        .into_iter()
        .chain(item.audio.then(|| "com som".to_string()))
        .collect();
    let loop_cut = item.loop_cut.then_some("corte no loop");
    let icons = indicator_icons(mark);
    // A largura de tudo no tamanho normal (as marcações já contam a margem
    // da direita)
    let badges = reds.iter().map(String::as_str).chain(loop_cut);
    let need = BADGE_MARGIN
        + badges
            .map(|t| badge_galley(painter, t).size().x + 2.0 * BADGE_PAD.x + BADGE_GAP)
            .sum::<f32>()
        + marks_width(&icons);
    let scale = (cell.width() / BADGES_FULL_WIDTH)
        .min(cell.width() / need)
        .clamp(BADGES_MIN_SCALE, 1.0);

    // Desenha no tamanho normal numa miniatura "aumentada" (do mesmo canto
    // de baixo à esquerda) e depois reduz tudo para a de verdade
    let anchor = cell.left_bottom();
    let big = Rect::from_min_size(
        anchor - Vec2::new(0.0, cell.height() / scale),
        cell.size() / scale,
    );
    let mut p = painter.clone();
    p.set_clip_rect(big);
    let start = p.add(egui::Shape::Noop);

    let mut left = big.left() + BADGE_MARGIN;
    for text in &reds {
        left = draw_badge(&p, big, left, text, RED) + BADGE_GAP;
    }
    let right = draw_cell_marks(&p, big, &icons);
    if let Some(text) = loop_cut {
        let width = badge_galley(&p, text).size().x + 2.0 * BADGE_PAD.x;
        draw_badge(&p, big, right - width, text, PURPLE);
    }

    let end = p.add(egui::Shape::Noop);
    if scale < 1.0 {
        let transform = egui::emath::TSTransform::new(anchor.to_vec2() * (1.0 - scale), scale);
        p.ctx()
            .graphics_mut(|g| g.entry(p.layer_id()).transform_range(start, end, transform));
    }
}

/// Largura das marcações no canto, com a margem até a borda (sem marcações,
/// só a margem).
fn marks_width(icons: &[Indicator]) -> f32 {
    if icons.is_empty() {
        return BADGE_MARGIN;
    }
    // A pílula tem 6 de folga de cada lado e fica a 4 da borda
    icons.iter().map(|i| indicator_width(*i)).sum::<f32>()
        + ICON_GAP * (icons.len() - 1) as f32
        + 16.0
}

/// Marcações de uma miniatura, num canto embaixo à direita. Devolve até onde
/// o selo seguinte pode ir, à esquerda delas.
fn draw_cell_marks(painter: &egui::Painter, cell: Rect, icons: &[Indicator]) -> f32 {
    let width = marks_width(icons);
    if icons.is_empty() {
        return cell.right() - width;
    }
    let pill = Rect::from_min_size(
        cell.max - Vec2::new(width, 30.0 + 12.0),
        Vec2::new(width - 4.0, 36.0),
    );
    painter.rect_filled(pill, 10.0, Color32::from_rgba_unmultiplied(15, 15, 15, 170));
    let mut x = pill.left() + 6.0;
    for &icon in icons {
        let w = indicator_width(icon);
        let r = Rect::from_min_size(Pos2::new(x, pill.top() + 3.0), Vec2::new(w, 30.0));
        paint_indicator(painter, r, icon);
        x += w + ICON_GAP;
    }
    pill.left() - BADGE_GAP
}

/// O texto de um selo, já medido.
fn badge_galley(painter: &egui::Painter, text: &str) -> std::sync::Arc<egui::Galley> {
    painter.layout_no_wrap(text.into(), FontId::proportional(14.0), Color32::WHITE)
}

/// Selo colorido embaixo da miniatura, começando em `left`: a taxa de bits
/// dos vídeos pesados (ver [`heavy_limit_mbps`]), o "com som" ou o "corte no
/// loop". Devolve onde ele termina, para o próximo ficar ao lado.
fn draw_badge(painter: &egui::Painter, cell: Rect, left: f32, text: &str, fill: Color32) -> f32 {
    let galley = badge_galley(painter, text);
    let size = galley.size() + 2.0 * BADGE_PAD;
    let pill = Rect::from_min_size(Pos2::new(left, cell.bottom() - BADGE_MARGIN - size.y), size);
    painter.rect_filled(pill, 6.0, fill);
    painter.galley(pill.min + BADGE_PAD, galley, Color32::WHITE);
    pill.right()
}

/// Barra embaixo da galeria: o vídeo selecionado, a página e as teclas.
pub(super) fn draw_gallery_bar(
    ctx: &egui::Context,
    state: &AppState,
    gallery: &GalleryView,
    info: &VideoInfo,
    extra_error: Option<&str>,
) {
    let shown = egui::Area::new(egui::Id::unique("barra-galeria"))
        .anchor(Align2::LEFT_BOTTOM, Vec2::new(16.0, -10.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(15, 15, 15, 220))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        info_row(ui, state, info, !gallery.cells.is_empty());
                        let gray = NOTE_COLOR;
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
                            ("g", "Voltar"),
                            ("?", "Atalhos"),
                        ] {
                            text_job(&mut job, "  ", gray, 0.0);
                            kbd_job(&mut job, keys);
                            text_job(&mut job, label, gray, 6.0);
                        }
                        ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend));
                    });
                });
        });
    note_bottom_bar(ctx, shown.response.rect);
}
