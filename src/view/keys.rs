//! Mapa de teclas: converte as teclas apertadas em [`Action`]s.

use super::*;
use crate::state::CursorMove;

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

/// Menu de teclas aberto (estilo which-key.nvim): a próxima tecla escolhe a
/// opção, em vez de valer como atalho direto.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Menu {
    #[default]
    None,
    /// t: texto/letra (e editar, f fonte, n/p slides, t temporizador, i
    /// intervalo).
    Text,
    /// t i: digitando o intervalo dos slides.
    Interval(TextField),
    /// /: digitando a busca pelo nome.
    Search(TextField),
}

/// Um campo de texto do menu de baixo, como uma caixa de texto: abre com o
/// valor atual selecionado (a primeira letra o substitui, Backspace apaga
/// tudo); as setas, Home e End tiram a seleção e põem o cursor onde caem.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct TextField {
    pub text: String,
    pub selected: bool,
    /// Posição do cursor, em letras (não bytes).
    pub cursor: usize,
}

impl TextField {
    /// Com o valor atual selecionado (se houver) e o cursor no fim.
    pub fn with(text: String) -> Self {
        let n = text.chars().count();
        TextField {
            selected: n > 0,
            text,
            cursor: n,
        }
    }

    fn len(&self) -> usize {
        self.text.chars().count()
    }

    fn byte(&self, i: usize) -> usize {
        self.text
            .char_indices()
            .nth(i)
            .map_or(self.text.len(), |(b, _)| b)
    }

    /// Com o valor selecionado, digitar ou apagar começa do zero.
    fn take_selection(&mut self) -> bool {
        let was = self.selected;
        if was {
            self.text.clear();
            self.cursor = 0;
            self.selected = false;
        }
        was
    }

    /// Põe a letra no cursor, se o campo ainda tem menos de `max` letras.
    pub fn insert(&mut self, c: char, max: usize) {
        self.take_selection();
        if self.len() < max {
            let b = self.byte(self.cursor);
            self.text.insert(b, c);
            self.cursor += 1;
        }
    }

    pub fn backspace(&mut self) {
        if !self.take_selection() && self.cursor > 0 {
            self.cursor -= 1;
            let b = self.byte(self.cursor);
            self.text.remove(b);
        }
    }

    pub fn delete(&mut self) {
        if !self.take_selection() && self.cursor < self.len() {
            let b = self.byte(self.cursor);
            self.text.remove(b);
        }
    }

    /// Como numa caixa de texto: com o valor selecionado, ← vai para o
    /// começo dele e → para o fim.
    pub fn move_cursor(&mut self, m: CursorMove) {
        let was = std::mem::take(&mut self.selected);
        let n = self.len();
        self.cursor = match m {
            CursorMove::Left if was => 0,
            CursorMove::Left => self.cursor.saturating_sub(1),
            CursorMove::Right if was => n,
            CursorMove::Right => (self.cursor + 1).min(n),
            CursorMove::Home => 0,
            CursorMove::End => n,
        };
    }
}

/// Teclas com um menu aberto. Toda tecla fecha o menu (`CloseMenu`); as do
/// menu também fazem a ação dela. Ao digitar o intervalo, os números e a
/// vírgula chegam como texto.
fn menu_actions(i: &egui::InputState, menu: &Menu) -> Vec<Action> {
    let mut out = Vec::new();
    for ev in &i.events {
        match (menu, ev) {
            (Menu::Interval(..), egui::Event::Text(text)) => {
                for c in text
                    .chars()
                    .filter(|c| c.is_ascii_digit() || *c == ',' || *c == '.')
                {
                    out.push(Action::FieldChar(c));
                }
            }
            (Menu::Search(..), egui::Event::Text(text)) => {
                for c in text.chars().filter(|c| !c.is_control()) {
                    out.push(Action::FieldChar(c));
                }
            }
            (
                _,
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                },
            ) => {
                // Modificador sozinho não conta como tecla
                if matches!(
                    key,
                    Key::ShiftLeft
                        | Key::ShiftRight
                        | Key::ControlLeft
                        | Key::ControlRight
                        | Key::AltLeft
                        | Key::AltRight
                ) {
                    continue;
                }
                match menu {
                    Menu::None => {}
                    Menu::Text => {
                        out.push(Action::CloseMenu);
                        let plain = !modifiers.ctrl && !modifiers.alt;
                        let action = match key {
                            Key::E if plain => Some(Action::ToggleTextPanel),
                            Key::F if plain => Some(Action::ToggleFontPanel),
                            Key::N if plain => Some(Action::NextSlide),
                            Key::P if plain => Some(Action::PrevSlide),
                            Key::T if plain => Some(Action::ToggleSlideTimer),
                            Key::I if plain => Some(Action::StartIntervalInput),
                            _ => None,
                        };
                        out.extend(action);
                    }
                    Menu::Interval(_) | Menu::Search(_) => {
                        let search = matches!(menu, Menu::Search(_));
                        let action = match key {
                            Key::Backspace => Some(Action::FieldBackspace),
                            Key::Delete => Some(Action::FieldDelete),
                            Key::ArrowLeft => Some(Action::FieldCursor(CursorMove::Left)),
                            Key::ArrowRight => Some(Action::FieldCursor(CursorMove::Right)),
                            Key::Home => Some(Action::FieldCursor(CursorMove::Home)),
                            Key::End => Some(Action::FieldCursor(CursorMove::End)),
                            Key::Enter if search => Some(Action::SearchConfirm),
                            Key::Enter => Some(Action::IntervalConfirm),
                            Key::Escape if search => Some(Action::SearchCancel),
                            Key::Escape => Some(Action::CloseMenu),
                            _ => None,
                        };
                        out.extend(action);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Converte as teclas pressionadas neste quadro em ações. Funciona igual na
/// janela principal e nas de projeção.
pub fn input_actions(ctx: &egui::Context, arrows: Arrows, menu: &Menu) -> Vec<Action> {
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
    if *menu != Menu::None {
        return ctx.input(|i| menu_actions(i, menu));
    }
    let filters = arrows == Arrows::Colors;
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
                // Atalhos com Ctrl: Ctrl+M o diagnóstico das telas, Ctrl+O
                // trocar a pasta e Ctrl+, as configurações
                // Ctrl++ / Ctrl+−: a grade da galeria, como o zoom dos
                // navegadores (o + pede Shift em muitos teclados)
                if ctrl && !modifiers.alt && grid && !typing {
                    match key {
                        Key::Plus | Key::Equals => out.push(Action::GridZoom(1)),
                        Key::Minus => out.push(Action::GridZoom(-1)),
                        _ => {}
                    }
                }
                if ctrl && !modifiers.alt && !modifiers.shift && !*repeat && !typing {
                    match key {
                        Key::M => out.push(Action::ToggleIdentify),
                        Key::O => out.push(Action::ChangeFolder),
                        Key::Comma => out.push(Action::ToggleSettingsPanel),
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
                // Passador de slides sem fio (manda PageDown / PageUp)
                Key::PageDown => Some(Action::NextSlide),
                Key::PageUp => Some(Action::PrevSlide),
                Key::ArrowRight => Some(Action::Next),
                Key::ArrowLeft => Some(Action::Prev),
                _ if *repeat => None, // só as setas (e PageUp/Down) repetem
                Key::Home if grid => Some(Action::GridHome),
                Key::End if grid => Some(Action::GridEnd),
                Key::Enter if grid => Some(Action::OpenSelected),
                Key::Plus | Key::Equals if grid => Some(Action::GridZoom(1)),
                Key::Minus if grid => Some(Action::GridZoom(-1)),
                Key::G => Some(Action::ToggleGallery),
                Key::L if filters && !modifiers.shift => Some(Action::CycleLoopFilter),
                Key::L => Some(Action::ToggleLyrics),
                Key::ArrowUp => Some(Action::NextLyricsEffect),
                Key::ArrowDown => Some(Action::PrevLyricsEffect),
                Key::Space => Some(Action::ToggleStatus(Status::Selecionado)),
                Key::X if modifiers.shift => Some(Action::TogglePurgePanel),
                Key::X => Some(Action::ToggleStatus(Status::Excluir)),
                Key::E => Some(Action::ToggleTagNamed(TAG_ESCURECER)),
                Key::D => Some(Action::ToggleTagNamed(TAG_DEVAGAR)),
                Key::C if modifiers.shift => Some(Action::Compress),
                Key::C => Some(Action::ToggleTagNamed(TAG_CONTADOR)),
                // Filtros: f abre a janela; dentro dela, a e t circulam a
                // avaliação e o tipo. Shift+F limpa (de qualquer lugar).
                Key::F if modifiers.shift => Some(Action::ClearFilters),
                Key::F => Some(Action::ToggleFilterPanel),
                Key::A if filters && !modifiers.shift => Some(Action::CycleRatingFilter),
                Key::T if filters && !modifiers.shift => Some(Action::CycleKindFilter),
                // t (fora dos filtros): menu de texto/letra
                Key::T if !modifiers.shift => Some(Action::OpenTextMenu),
                Key::B => Some(Action::ToggleTagNamed(TAG_LETRA_PRETA)),
                Key::H => Some(Action::CycleDisplayMode),
                Key::S if modifiers.shift => Some(Action::Mute),
                Key::S => Some(Action::ToggleFill),
                Key::M => Some(Action::ToggleMonitorPanel),
                Key::P => Some(Action::ToggleProgress),
                Key::J => Some(Action::PlaySeam),
                Key::F11 => Some(Action::ToggleProjection),
                Key::R => Some(Action::ToggleSimulatedSize),
                Key::V => Some(Action::ToggleSimulation),
                // ? (no teclado brasileiro, Shift+/) ou F1: lista de atalhos
                Key::Questionmark | Key::F1 => Some(Action::ToggleHelpPanel),
                Key::Slash if modifiers.shift => Some(Action::ToggleHelpPanel),
                // /: busca pelo nome
                Key::Slash => Some(Action::StartSearch),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    /// As ações de um quadro em que chegaram `events`.
    fn actions(events: Vec<egui::Event>, arrows: Arrows, menu: &Menu) -> Vec<Action> {
        let ctx = egui::Context::default();
        let mut out = Vec::new();
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| out = input_actions(ui.ctx(), arrows, menu));
        // Sem janela de verdade: descarta as texturas que o egui pediria
        output.textures_delta.clear();
        out
    }

    const NONE: egui::Modifiers = egui::Modifiers::NONE;
    const SHIFT: egui::Modifiers = egui::Modifiers::SHIFT;

    #[test]
    fn shift_c_comprime() {
        let main = |k, m| actions(vec![key(k, m)], Arrows::Style, &Menu::None);
        assert_eq!(main(Key::C, SHIFT), [Action::Compress]);
        assert_eq!(main(Key::S, SHIFT), [Action::Mute]);
        assert_eq!(main(Key::S, egui::Modifiers::NONE), [Action::ToggleFill]);
        // Lista de atalhos: ? (Shift+/ no teclado brasileiro) ou F1
        assert_eq!(main(Key::Questionmark, SHIFT), [Action::ToggleHelpPanel]);
        assert_eq!(main(Key::Slash, SHIFT), [Action::ToggleHelpPanel]);
        assert_eq!(main(Key::F1, NONE), [Action::ToggleHelpPanel]);
        assert_eq!(main(Key::Slash, NONE), [Action::StartSearch]);
        assert_eq!(main(Key::C, NONE), [Action::ToggleTagNamed(TAG_CONTADOR)]);
    }

    #[test]
    fn menu_de_texto() {
        let main = |k, m| actions(vec![key(k, m)], Arrows::Style, &Menu::None);
        assert_eq!(main(Key::T, NONE), [Action::OpenTextMenu]);
        let text = |k, m| actions(vec![key(k, m)], Arrows::Style, &Menu::Text);
        assert_eq!(
            text(Key::E, NONE),
            [Action::CloseMenu, Action::ToggleTextPanel]
        );
        assert_eq!(
            text(Key::F, NONE),
            [Action::CloseMenu, Action::ToggleFontPanel]
        );
        assert_eq!(text(Key::N, NONE), [Action::CloseMenu, Action::NextSlide]);
        assert_eq!(text(Key::P, NONE), [Action::CloseMenu, Action::PrevSlide]);
        assert_eq!(
            text(Key::T, NONE),
            [Action::CloseMenu, Action::ToggleSlideTimer]
        );
        assert_eq!(
            text(Key::I, NONE),
            [Action::CloseMenu, Action::StartIntervalInput]
        );
        // Tecla de fora (e Esc) só fecha o menu
        assert_eq!(text(Key::X, NONE), [Action::CloseMenu]);
        assert_eq!(text(Key::Escape, NONE), [Action::CloseMenu]);
        // Apertar só o Shift ainda não fecha
        assert_eq!(text(Key::ShiftLeft, SHIFT), []);
    }

    #[test]
    fn grade_com_e_sem_ctrl() {
        let gallery = |k, m| actions(vec![key(k, m)], Arrows::Gallery, &Menu::None);
        let ctrl = egui::Modifiers::CTRL;
        assert_eq!(gallery(Key::Plus, NONE), [Action::GridZoom(1)]);
        assert_eq!(gallery(Key::Minus, NONE), [Action::GridZoom(-1)]);
        assert_eq!(gallery(Key::Plus, ctrl), [Action::GridZoom(1)]);
        // O + pede Shift em muitos teclados
        assert_eq!(gallery(Key::Plus, ctrl | SHIFT), [Action::GridZoom(1)]);
        assert_eq!(gallery(Key::Minus, ctrl), [Action::GridZoom(-1)]);
        // Fora da galeria, Ctrl+− não faz nada
        let main = |k, m| actions(vec![key(k, m)], Arrows::Style, &Menu::None);
        assert!(main(Key::Minus, ctrl).is_empty());
    }

    #[test]
    fn campo_com_cursor() {
        // "2" selecionado, ← e "1": dá "12"
        let mut f = TextField::with("2".into());
        f.move_cursor(CursorMove::Left);
        f.insert('1', 5);
        assert_eq!(f.text, "12");
        // "raio" selecionado, End e " fogo": acrescenta
        let mut f = TextField::with("raio".into());
        f.move_cursor(CursorMove::End);
        for c in " fogo".chars() {
            f.insert(c, 60);
        }
        assert_eq!(f.text, "raio fogo");
        // Selecionado, digitar substitui e Backspace apaga tudo
        let mut f = TextField::with("raio".into());
        f.insert('x', 60);
        assert_eq!(f.text, "x");
        let mut f = TextField::with("raio".into());
        f.backspace();
        assert_eq!(f.text, "");
        // No meio, com acento: Backspace e Delete em volta do cursor
        let mut f = TextField::with("céu".into());
        f.move_cursor(CursorMove::Home);
        f.move_cursor(CursorMove::Right);
        f.move_cursor(CursorMove::Right);
        assert_eq!(f.cursor, 2); // entre o "é" e o "u"
        f.backspace();
        assert_eq!(f.text, "cu");
        f.delete();
        assert_eq!(f.text, "c");
        f.move_cursor(CursorMove::Right); // já no fim
        assert_eq!(f.cursor, 1);
        // Limite de letras
        let mut f = TextField::with("12345".into());
        f.move_cursor(CursorMove::End);
        f.insert('6', 5);
        assert_eq!(f.text, "12345");
    }

    #[test]
    fn digitando_a_busca() {
        let none = Menu::None;
        let got = actions(vec![key(Key::Slash, NONE)], Arrows::Style, &none);
        assert_eq!(got, [Action::StartSearch]);
        let got = actions(vec![key(Key::Slash, SHIFT)], Arrows::Style, &none);
        assert_eq!(got, [Action::ToggleHelpPanel]);
        let menu = Menu::Search(TextField::default());
        // Letras viram texto: nada de atalho enquanto digita
        let got = actions(
            vec![egui::Event::Text("Cé x".into()), key(Key::X, NONE)],
            Arrows::Style,
            &menu,
        );
        assert_eq!(
            got,
            [
                Action::FieldChar('C'),
                Action::FieldChar('é'),
                Action::FieldChar(' '),
                Action::FieldChar('x')
            ]
        );
        let got = actions(vec![key(Key::Backspace, NONE)], Arrows::Style, &menu);
        assert_eq!(got, [Action::FieldBackspace]);
        let got = actions(vec![key(Key::Enter, NONE)], Arrows::Style, &menu);
        assert_eq!(got, [Action::SearchConfirm]);
        let got = actions(vec![key(Key::Escape, NONE)], Arrows::Style, &menu);
        assert_eq!(got, [Action::SearchCancel]);
        let got = actions(
            vec![
                key(Key::ArrowLeft, NONE),
                key(Key::End, NONE),
                key(Key::Delete, NONE),
            ],
            Arrows::Style,
            &menu,
        );
        assert_eq!(
            got,
            [
                Action::FieldCursor(CursorMove::Left),
                Action::FieldCursor(CursorMove::End),
                Action::FieldDelete
            ]
        );
    }

    #[test]
    fn digitando_o_intervalo() {
        let menu = Menu::Interval(TextField::default());
        let got = actions(vec![egui::Event::Text("2,5x".into())], Arrows::Style, &menu);
        assert_eq!(
            got,
            [
                Action::FieldChar('2'),
                Action::FieldChar(','),
                Action::FieldChar('5')
            ]
        );
        let got = actions(vec![key(Key::Backspace, NONE)], Arrows::Style, &menu);
        assert_eq!(got, [Action::FieldBackspace]);
        let got = actions(vec![key(Key::Enter, NONE)], Arrows::Style, &menu);
        assert_eq!(got, [Action::IntervalConfirm]);
        let got = actions(vec![key(Key::Escape, NONE)], Arrows::Style, &menu);
        assert_eq!(got, [Action::CloseMenu]);
    }

    #[test]
    fn filtros_slides_e_pasta() {
        let main = |k, m| actions(vec![key(k, m)], Arrows::Style, &Menu::None);
        assert_eq!(main(Key::F, NONE), [Action::ToggleFilterPanel]);
        assert_eq!(main(Key::F, SHIFT), [Action::ClearFilters]);
        // a e t de filtro só com a janela de filtros aberta
        assert_eq!(main(Key::A, NONE), []);
        let filters = |k| actions(vec![key(k, NONE)], Arrows::Colors, &Menu::None);
        assert_eq!(filters(Key::A), [Action::CycleRatingFilter]);
        assert_eq!(filters(Key::T), [Action::CycleKindFilter]);
        assert_eq!(filters(Key::L), [Action::CycleLoopFilter]);
        assert_eq!(main(Key::L, NONE), [Action::ToggleLyrics]);
        assert_eq!(main(Key::PageDown, NONE), [Action::NextSlide]);
        assert_eq!(main(Key::PageUp, NONE), [Action::PrevSlide]);
        assert_eq!(
            main(Key::O, egui::Modifiers::COMMAND),
            [Action::ChangeFolder]
        );
        assert_eq!(
            main(Key::Comma, egui::Modifiers::COMMAND),
            [Action::ToggleSettingsPanel]
        );
        // p: barra de progresso; j: emenda do loop
        assert_eq!(main(Key::P, NONE), [Action::ToggleProgress]);
        assert_eq!(main(Key::J, NONE), [Action::PlaySeam]);
        // v e r: a tela simulada
        assert_eq!(main(Key::V, NONE), [Action::ToggleSimulation]);
        assert_eq!(main(Key::R, NONE), [Action::ToggleSimulatedSize]);
        // Atalhos antigos não fazem mais nada
        assert_eq!(main(Key::T, egui::Modifiers::COMMAND), []);
    }
}
