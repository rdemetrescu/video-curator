//! Mapa de teclas: converte as teclas apertadas em [`Action`]s.

use super::*;

/// Para que servem as setas neste momento (depende da janela aberta).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Arrows {
    /// ↑ ↓ alternam o estilo da letra.
    Style,
    /// Janela de fontes aberta: ↑ ↓ percorrem as fontes (e repetem ao segurar)
    /// e ← → mudam o tamanho da letra.
    Fonts,
    /// Janela de filtros aberta: ↑ ↓ percorrem os grupos de cor.
    Colors,
    /// Galeria: as setas andam pela grade (e Enter, PageUp/Down, Home/End e
    /// + − valem).
    Gallery,
}

/// Converte as teclas pressionadas neste quadro em ações. Funciona igual na
/// janela principal e nas de projeção.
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
                // Atalhos com Ctrl: Ctrl+T liga/desliga o temporizador e
                // Ctrl+M o diagnóstico das telas
                if ctrl && !modifiers.alt && !modifiers.shift && !*repeat && !typing {
                    match key {
                        Key::T => out.push(Action::ToggleSlideTimer),
                        Key::M => out.push(Action::ToggleIdentify),
                        _ => {}
                    }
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
                Key::S => Some(Action::ToggleFill),
                Key::V if modifiers.shift => Some(Action::ClearFilters),
                Key::A => Some(Action::CycleRatingFilter),
                Key::V => Some(Action::ToggleFilterPanel),
                Key::M => Some(Action::ToggleMonitorPanel),
                Key::P => Some(Action::ChangeFolder),
                Key::F11 => Some(Action::ToggleProjection),
                Key::Num1 => Some(Action::ToggleMonitor(1)),
                Key::Num2 => Some(Action::ToggleMonitor(2)),
                Key::Num3 => Some(Action::ToggleMonitor(3)),
                Key::Num4 => Some(Action::ToggleMonitor(4)),
                Key::Num5 => Some(Action::ToggleMonitor(5)),
                Key::Num6 => Some(Action::ToggleMonitor(6)),
                Key::Num7 => Some(Action::ToggleMonitor(7)),
                Key::Num8 => Some(Action::ToggleMonitor(8)),
                Key::Num9 => Some(Action::ToggleMonitor(9)),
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
