//! A cena: vídeo (cobrindo a tela), escurecimento, letra (com borda ou
//! sombra) e a borda vermelha dos excluídos. Também carrega as fontes no egui.

use super::*;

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
pub(super) fn draw_lyrics(painter: &egui::Painter, rect: Rect, scene: &Scene, k: f32) {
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

#[cfg(test)]
mod tests {
    use super::*;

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
