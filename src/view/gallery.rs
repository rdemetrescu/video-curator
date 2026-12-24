//! Galeria (G): a grade de quadrinhos, cada um com a prévia tocando, a letra
//! em miniatura e as marcações, e a barra com a página e as teclas.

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
    /// O vídeo tem som (pelo ffprobe).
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
            // Embaixo à direita: as marcações no canto e, à esquerda delas,
            // o "corte no loop"
            let right = draw_cell_marks(&p, *cell, &mark);
            if item.loop_cut {
                draw_loop_cut_badge(&p, *cell, right);
            }
            // Embaixo à esquerda, lado a lado: a taxa de bits e o "com som"
            let mut left = cell.left() + 10.0;
            if let Some(mbps) = item.heavy {
                left = draw_red_badge(&p, *cell, left, mbps_label(mbps)) + 6.0;
            }
            if item.audio {
                draw_red_badge(&p, *cell, left, "com som".into());
            }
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

/// Marcações de uma miniatura, num canto embaixo à direita. Devolve até onde
/// o selo seguinte pode ir, à esquerda delas (sem marcações, a margem do
/// canto).
pub(super) fn draw_cell_marks(
    painter: &egui::Painter,
    cell: Rect,
    mark: &crate::curation::Mark,
) -> f32 {
    let icons = indicator_icons(mark);
    if icons.is_empty() {
        return cell.right() - 10.0;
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
    pill.left() - 6.0
}

/// Selo roxo "corte no loop", embaixo, terminando em `right` (ao lado das
/// marcações).
fn draw_loop_cut_badge(painter: &egui::Painter, cell: Rect, right: f32) {
    let galley = painter.layout_no_wrap(
        "corte no loop".into(),
        FontId::proportional(14.0),
        Color32::WHITE,
    );
    let size = galley.size() + Vec2::new(16.0, 8.0);
    let pill = Rect::from_min_size(
        Pos2::new(right - size.x, cell.bottom() - 10.0 - size.y),
        size,
    );
    painter.rect_filled(pill, 6.0, PURPLE);
    painter.galley(pill.min + Vec2::new(8.0, 4.0), galley, Color32::WHITE);
}

/// Selo vermelho embaixo do quadrinho, começando em `left`: a taxa de bits
/// dos vídeos pesados (ver [`heavy_limit_mbps`]) ou o "com som". Devolve onde
/// ele termina, para o próximo ficar ao lado.
fn draw_red_badge(painter: &egui::Painter, cell: Rect, left: f32, text: String) -> f32 {
    let galley = painter.layout_no_wrap(text, FontId::proportional(14.0), Color32::WHITE);
    let pill = Rect::from_min_size(
        Pos2::new(left, cell.bottom() - 10.0 - galley.size().y - 8.0),
        galley.size() + Vec2::new(16.0, 8.0),
    );
    painter.rect_filled(pill, 6.0, RED);
    painter.galley(pill.min + Vec2::new(8.0, 4.0), galley, Color32::WHITE);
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
