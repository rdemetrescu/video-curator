//! Desenho com egui. Só lê o estado; mudanças voltam como [`Action`].
//!
//! - [`scene`]: vídeo, escurecimento, letra e borda de excluído;
//! - [`hud`]: barra, indicadores, paleta e avisos;
//! - [`panels`]: janelas de monitores, fonte, texto, filtros, apagar e
//!   configurações;
//! - [`gallery`]: a grade da galeria;
//! - [`keys`]: o mapa de teclas;
//! - [`widgets`]: lista, opções e combo com o teclado de um app de desktop.

mod gallery;
mod hud;
mod keys;
mod panels;
mod scene;
mod widgets;

pub use gallery::*;
pub use hud::*;
pub use keys::*;
pub use panels::*;
pub use scene::*;
pub use widgets::*;

use crate::curation::Status;
use crate::fonts::FontCatalog;
use crate::monitors::Monitor;
use crate::state::{
    Action, AppState, DisplayMode, KindFilter, LoopFilter, RatingFilter, TAG_CONTADOR, TAG_DEVAGAR,
    TAG_ESCURECER, TAG_LETRA_PRETA,
};
use crate::style::{FontChoice, LyricsStyle};
use eframe::egui::{
    self, text::LayoutJob, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Key, Margin,
    Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextFormat, Vec2,
};

const LYRICS_FAMILY: &str = "letra";

const BLUE: Color32 = Color32::from_rgb(0x25, 0x63, 0xeb);
/// Alerta nos dados do vídeo: proporção ou resolução que não casam com a tela.
const ORANGE: Color32 = Color32::from_rgb(0xf9, 0x73, 0x16);
const YELLOW: Color32 = Color32::from_rgb(0xea, 0xb3, 0x08);
const RED: Color32 = Color32::from_rgb(0xdc, 0x26, 0x26);
/// Selo de corte na volta do loop (longe do ciano e do amarelo da barra da
/// emenda, e do vermelho da taxa de bits).
const PURPLE: Color32 = Color32::from_rgb(0x93, 0x33, 0xea);
const TEAL: Color32 = Color32::from_rgb(0x0d, 0x94, 0x88);
const ERROR_RED: Color32 = Color32::from_rgb(0xf8, 0x71, 0x71);
const KBD_BG: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
/// Fundo das teclas que gravam arquivos novos (Shift+C, Shift+S) e da que
/// apaga (Shift+X): tons escuros, para o texto branco se ler bem e não
/// gritarem mais que as outras teclas.
const KBD_CREATES: Color32 = Color32::from_rgb(0x16, 0x65, 0x34);
const KBD_DELETES: Color32 = Color32::from_rgb(0x99, 0x1b, 0x1b);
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
    /// Preencher a tela (cortando) ou mostrar no tamanho original (tecla S).
    pub fill: bool,
    /// Barra de progresso (p) ou da emenda do loop (j), se ligada.
    pub progress: Option<Progress>,
}

/// Onde o vídeo está, para a barra fina embaixo dele.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Progress {
    /// De 0 a 1: no vídeo todo, ou na janela da emenda (`seam`).
    pub fraction: f32,
    /// Modo emenda (j): a barra mostra só o fim e o começo, com a emenda no
    /// meio.
    pub seam: bool,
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
            fill: state.fill,
            progress: None,
        }
    }
}

/// Desenha a janela principal conforme o modo de exibição (ou a galeria).
///
/// `peek`: Shift segurado (em qualquer janela) espia as informações nos modos
/// mais limpos do H.
/// Ctrl+Clique: o vídeo no gerenciador de arquivos; Shift+Clique: os vídeos
/// que passam pelos filtros. Chamado num clique; sem modificador, nada.
pub(super) fn reveal_click(ui: &egui::Ui) -> Option<Action> {
    let m = ui.input(|i| i.modifiers);
    if m.alt {
        None
    } else if m.command {
        Some(Action::RevealCurrent)
    } else if m.shift {
        Some(Action::RevealFiltered)
    } else {
        None
    }
}

pub fn draw_main(
    ui: &mut egui::Ui,
    state: &AppState,
    scene: &Scene,
    gallery: Option<&GalleryView>,
    peek: bool,
    info: &VideoInfo,
    extra_error: Option<&str>,
) -> Vec<Action> {
    reset_bottom_bar(ui.ctx());
    if let Some(gallery) = gallery {
        return draw_gallery(ui, state, scene, gallery, peek, info, extra_error);
    }
    let rect = ui.max_rect();
    let painter = ui.painter();
    if state.current_name().is_some() {
        draw_scene(painter, rect, scene, info.screen);
    } else {
        // Sem vídeo (nenhuma pasta aberta, pasta vazia ou nenhum vídeo nos
        // filtros), só o fundo preto: nem o último quadro do vídeo de antes,
        // nem a letra passando à toa
        painter.rect_filled(rect, 0.0, egui::Color32::BLACK);
    }
    if state.current_mark().status == Some(Status::Excluir) {
        draw_exclusion_border(painter, rect);
    }
    let mut actions = Vec::new();
    // Clique no vídeo (fora da barra e das janelas, que ficam por cima). Sem
    // o foco do Tab, que fica para os controles das janelas.
    let resp = ui.interact(rect, egui::Id::unique("cena-clique"), egui::Sense::CLICK);
    if resp.clicked() {
        actions.extend(reveal_click(ui));
    }
    match state.display_mode {
        DisplayMode::Full => actions.extend(draw_hud(ui.ctx(), rect, state, info, extra_error)),
        DisplayMode::Indicators => draw_indicators(ui.ctx(), rect, state),
        DisplayMode::VideoOnly if peek => draw_indicators(ui.ctx(), rect, state),
        DisplayMode::VideoOnly => {}
    }
    if peek && state.display_mode != DisplayMode::Full {
        draw_info_overlay(ui.ctx(), rect, state, info);
    }
    if let Some(progress) = scene.progress {
        draw_progress(ui.ctx(), rect, progress);
    }
    if !state.has_folder() {
        actions.extend(draw_welcome(ui.ctx()));
    }
    actions
}

#[cfg(test)]
mod reveal_click_tests {
    use super::*;

    /// Roda dois quadros: aperta e solta o botão com `modifiers`, e devolve a
    /// ação do clique no fundo.
    fn click_with(modifiers: egui::Modifiers) -> Option<Action> {
        let ctx = egui::Context::default();
        let pos = egui::pos2(100.0, 100.0);
        let mut result = None;
        let events = [
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::ModifiersChanged(modifiers),
            ],
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers,
            }],
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers,
            }],
            vec![],
        ];
        for ev in events {
            let input = egui::RawInput {
                events: ev,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 300.0),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let rect = ui.max_rect();
                let resp = ui.interact(rect, egui::Id::unique("cena-clique"), egui::Sense::click());
                if resp.clicked() {
                    result = reveal_click(ui);
                }
            });
            out.textures_delta.clear();
        }
        result
    }

    #[test]
    fn clique_com_ctrl_e_shift() {
        assert_eq!(
            click_with(egui::Modifiers::COMMAND),
            Some(Action::RevealCurrent)
        );
        assert_eq!(
            click_with(egui::Modifiers::SHIFT),
            Some(Action::RevealFiltered)
        );
        assert_eq!(click_with(egui::Modifiers::NONE), None);
    }
}
