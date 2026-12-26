//! Mapa de teclas: converte as teclas apertadas em [`Action`]s.

use super::*;
use crate::state::CursorMove;

/// Onde valem as teclas agora.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Keys {
    /// O vídeo: os atalhos do app (← → trocam o vídeo, ↑ ↓ o estilo...).
    Main,
    /// Galeria: as setas andam pela grade (e Enter, PageUp/Down, Home/End e
    /// + − valem).
    Gallery,
    /// Uma janela aberta: as teclas são dela (ver [`window_actions`]).
    Window(Win),
}

/// As janelas, para o mapa de teclas.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Win {
    Fonts,
    Filters,
    Monitors,
    Settings,
    Text,
    Purge,
    /// A pergunta "Analisar os vídeos?".
    Prompt,
    /// A lista de atalhos (? ou F1).
    Help,
}

impl Win {
    /// As teclas que a janela não usa passam para os atalhos do vídeo atrás
    /// dela? As de navegação (setas, Tab, Espaço, Enter, Home, End,
    /// PageUp, PageDown e Esc) nunca passam: são da janela.
    pub fn bubbles(self) -> bool {
        match self {
            Win::Fonts
            | Win::Filters
            | Win::Monitors
            | Win::Settings
            | Win::Text
            | Win::Purge
            | Win::Prompt
            | Win::Help => false,
        }
    }

    /// A janela tem uma lista principal, que recebe as setas quando nada
    /// tem o foco (ver `ListBox::default_focus`). Nas outras, a primeira
    /// seta entra nos controles.
    fn has_main_list(self) -> bool {
        matches!(self, Win::Fonts | Win::Filters)
    }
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
pub fn input_actions(ctx: &egui::Context, keys: Keys, menu: &Menu) -> Vec<Action> {
    // Digitando num campo de texto (ou num número), as teclas são do campo
    if ctx.text_edit_focused() {
        return Vec::new();
    }
    if *menu != Menu::None {
        return ctx.input(|i| menu_actions(i, menu));
    }
    match keys {
        Keys::Window(win) => window_actions(ctx, win),
        Keys::Main | Keys::Gallery => {
            let grid = keys == Keys::Gallery;
            let actions = ctx.input(|i| {
                pressed(i)
                    .flat_map(|(key, m, repeat)| main_key(key, m, repeat, grid))
                    .collect()
            });
            // Espaço é o atalho de selecionar: tira a tecla da fila, para
            // que nenhum botão seja acionado junto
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
            actions
        }
    }
}

/// As teclas apertadas neste quadro: (tecla, modificadores, repetição).
/// Modificador sozinho não conta.
fn pressed(i: &egui::InputState) -> impl Iterator<Item = (Key, egui::Modifiers, bool)> + '_ {
    i.events.iter().filter_map(|ev| match ev {
        egui::Event::Key {
            key,
            pressed: true,
            repeat,
            modifiers,
            ..
        } => Some((*key, *modifiers, *repeat)),
        _ => None,
    })
}

/// Teclas de navegação: numa janela, são sempre dela (dos controles, da
/// lista principal ou do Esc), nunca passam para o vídeo atrás.
fn is_navigation(key: Key) -> bool {
    matches!(
        key,
        Key::ArrowUp
            | Key::ArrowDown
            | Key::ArrowLeft
            | Key::ArrowRight
            | Key::Tab
            | Key::Space
            | Key::Enter
            | Key::Home
            | Key::End
            | Key::PageUp
            | Key::PageDown
            | Key::Escape
    )
}

/// Teclas com uma janela aberta, como num diálogo de desktop: as setas,
/// Tab, Espaço e Enter ficam com os controles dela (os componentes de
/// `widgets` as tratam ao desenhar). Aqui só viram ações o Esc, as teclas
/// que a janela anuncia (a, t, l nos filtros; 1 a 9, v, r nos monitores...),
/// a tecla que abriu a janela (que a fecha), ?/F1 e os atalhos com Ctrl.
/// As outras passam para o vídeo só se a janela deixa ([`Win::bubbles`]).
pub fn window_actions(ctx: &egui::Context, win: Win) -> Vec<Action> {
    window_actions_with(ctx, win, win.bubbles())
}

/// [`window_actions`] com `bubbles` à parte (para os testes).
fn window_actions_with(ctx: &egui::Context, win: Win, bubbles: bool) -> Vec<Action> {
    // O Esc com um combo aberto fecha só o combo (o egui cuida dele)
    let popup = egui::Popup::is_any_open(ctx);
    let nothing_focused = ctx.memory(|m| m.focused()).is_none();
    let mut enter = None;
    let actions = ctx.input(|i| {
        let mut out = Vec::new();
        for (key, m, repeat) in pressed(i) {
            let ctrl = m.ctrl || m.command || m.mac_cmd;
            let plain = !ctrl && !m.alt && !m.shift;
            let action = match key {
                _ if ctrl || m.alt => {
                    if ctrl && !m.alt && !m.shift && !repeat {
                        match key {
                            Key::M => Some(Action::ToggleIdentify),
                            Key::O => Some(Action::ChangeFolder),
                            Key::Comma => Some(Action::ToggleSettingsPanel),
                            _ => None,
                        }
                    } else {
                        None
                    }
                }
                Key::Escape if popup => None,
                Key::Escape => Some(Action::Escape),
                // Sem nada com foco, a primeira seta entra nos controles
                // (nas janelas com lista principal, ela é da lista)
                Key::ArrowDown | Key::ArrowRight
                    if nothing_focused && !win.has_main_list() && win != Win::Help =>
                {
                    enter = Some(egui::FocusDirection::Next);
                    None
                }
                Key::ArrowUp | Key::ArrowLeft
                    if nothing_focused && !win.has_main_list() && win != Win::Help =>
                {
                    enter = Some(egui::FocusDirection::Previous);
                    None
                }
                _ if is_navigation(key) => None,
                _ if repeat => None,
                Key::Questionmark | Key::F1 => Some(Action::ToggleHelpPanel),
                Key::Slash if m.shift => Some(Action::ToggleHelpPanel),
                _ => {
                    let own = window_key(win, key, m, plain);
                    if own.is_none() && bubbles {
                        out.extend(main_key(key, m, repeat, false));
                    }
                    own
                }
            };
            out.extend(action);
        }
        out
    });
    if let Some(direction) = enter {
        ctx.memory_mut(|m| m.move_focus(direction));
    }
    actions
}

/// As teclas próprias de cada janela (sem Ctrl nem Alt).
fn window_key(win: Win, key: Key, m: egui::Modifiers, plain: bool) -> Option<Action> {
    match (win, key) {
        (Win::Filters, Key::F) if m.shift => Some(Action::ClearFilters),
        (Win::Filters, Key::F) if plain => Some(Action::ToggleFilterPanel),
        (Win::Filters, Key::A) if plain => Some(Action::CycleRatingFilter),
        (Win::Filters, Key::T) if plain => Some(Action::CycleKindFilter),
        (Win::Filters, Key::L) if plain => Some(Action::CycleLoopFilter),
        (Win::Monitors, Key::M) if plain => Some(Action::ToggleMonitorPanel),
        (Win::Monitors, Key::V) if plain => Some(Action::ToggleSimulation),
        (Win::Monitors, Key::R) if plain => Some(Action::ToggleSimulatedSize),
        (Win::Monitors, Key::F11) => Some(Action::ToggleProjection),
        (Win::Monitors, _) if plain => monitor_number(key).map(Action::ToggleMonitor),
        (Win::Purge, Key::X) if m.shift => Some(Action::TogglePurgePanel),
        _ => None,
    }
}

/// Tecla 1 a 9: o número do monitor.
fn monitor_number(key: Key) -> Option<usize> {
    const NUMBERS: [Key; 9] = [
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
        Key::Num9,
    ];
    NUMBERS.iter().position(|k| *k == key).map(|i| i + 1)
}

/// Os atalhos do vídeo e da galeria (nenhuma janela aberta, ou uma que
/// deixa as teclas passarem).
fn main_key(key: Key, m: egui::Modifiers, repeat: bool, grid: bool) -> Vec<Action> {
    let ctrl = m.ctrl || m.command || m.mac_cmd;
    if ctrl || m.alt {
        let mut out = Vec::new();
        // Ctrl++ / Ctrl+−: a grade da galeria, como o zoom dos navegadores
        // (o + pede Shift em muitos teclados)
        if ctrl && !m.alt && grid {
            match key {
                Key::Plus | Key::Equals => out.push(Action::GridZoom(1)),
                Key::Minus => out.push(Action::GridZoom(-1)),
                _ => {}
            }
        }
        // Ctrl+M o diagnóstico das telas, Ctrl+O trocar a pasta e Ctrl+, as
        // configurações
        if ctrl && !m.alt && !m.shift && !repeat {
            match key {
                Key::M => out.push(Action::ToggleIdentify),
                Key::O => out.push(Action::ChangeFolder),
                Key::Comma => out.push(Action::ToggleSettingsPanel),
                _ => {}
            }
        }
        return out;
    }
    let action = match key {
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
        _ if repeat => None, // só as setas (e PageUp/Down) repetem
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
        Key::X if m.shift => Some(Action::TogglePurgePanel),
        Key::X => Some(Action::ToggleStatus(Status::Excluir)),
        Key::E => Some(Action::ToggleTagNamed(TAG_ESCURECER)),
        Key::D => Some(Action::ToggleTagNamed(TAG_DEVAGAR)),
        Key::C if m.shift => Some(Action::Compress),
        Key::C => Some(Action::ToggleTagNamed(TAG_CONTADOR)),
        // Shift+F limpa os filtros (de qualquer lugar); f abre a janela
        Key::F if m.shift => Some(Action::ClearFilters),
        Key::F => Some(Action::ToggleFilterPanel),
        // t: menu de texto/letra
        Key::T if !m.shift => Some(Action::OpenTextMenu),
        Key::B => Some(Action::ToggleTagNamed(TAG_LETRA_PRETA)),
        Key::H => Some(Action::CycleDisplayMode),
        Key::S if m.shift => Some(Action::Mute),
        Key::S => Some(Action::ToggleFill),
        Key::M => Some(Action::ToggleMonitorPanel),
        Key::P => Some(Action::ToggleProgress),
        Key::J => Some(Action::PlaySeam),
        Key::F11 => Some(Action::ToggleProjection),
        Key::R => Some(Action::ToggleSimulatedSize),
        Key::V => Some(Action::ToggleSimulation),
        // ? (no teclado brasileiro, Shift+/) ou F1: lista de atalhos
        Key::Questionmark | Key::F1 => Some(Action::ToggleHelpPanel),
        Key::Slash if m.shift => Some(Action::ToggleHelpPanel),
        // /: busca pelo nome
        Key::Slash => Some(Action::StartSearch),
        Key::Num1 | Key::Num2 | Key::Num3 | Key::Num4 | Key::Num5 | Key::Num6 | Key::Num7
        | Key::Num8 | Key::Num9 => monitor_number(key).map(Action::ToggleMonitor),
        Key::Escape => Some(Action::Escape),
        _ => None,
    };
    action.into_iter().collect()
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
    fn actions(events: Vec<egui::Event>, keys: Keys, menu: &Menu) -> Vec<Action> {
        let ctx = egui::Context::default();
        let mut out = Vec::new();
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| out = input_actions(ui.ctx(), keys, menu));
        // Sem janela de verdade: descarta as texturas que o egui pediria
        output.textures_delta.clear();
        out
    }

    const NONE: egui::Modifiers = egui::Modifiers::NONE;
    const SHIFT: egui::Modifiers = egui::Modifiers::SHIFT;

    #[test]
    fn shift_c_comprime() {
        let main = |k, m| actions(vec![key(k, m)], Keys::Main, &Menu::None);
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
    /// Com uma janela aberta, as teclas são dela: as de navegação ficam com
    /// os controles, e só viram ações as que a janela anuncia, a que a
    /// fecha, ?/F1, Esc e os atalhos com Ctrl.
    fn janela_fica_com_as_teclas() {
        let monitors = |k, m| actions(vec![key(k, m)], Keys::Window(Win::Monitors), &Menu::None);
        for k in [Key::Space, Key::Enter, Key::ArrowLeft, Key::X, Key::G, Key::PageDown] {
            assert_eq!(monitors(k, NONE), [], "{k:?}");
        }
        assert_eq!(monitors(Key::Num2, NONE), [Action::ToggleMonitor(2)]);
        assert_eq!(monitors(Key::M, NONE), [Action::ToggleMonitorPanel]);
        assert_eq!(monitors(Key::V, NONE), [Action::ToggleSimulation]);
        assert_eq!(monitors(Key::F11, NONE), [Action::ToggleProjection]);
        assert_eq!(monitors(Key::Escape, NONE), [Action::Escape]);
        assert_eq!(monitors(Key::F1, NONE), [Action::ToggleHelpPanel]);
        assert_eq!(
            monitors(Key::Comma, egui::Modifiers::COMMAND),
            [Action::ToggleSettingsPanel]
        );
        // O Espaço só favorita sem janela
        let space = |keys| actions(vec![key(Key::Space, NONE)], keys, &Menu::None);
        let favorite = [Action::ToggleStatus(Status::Selecionado)];
        assert_eq!(space(Keys::Main), favorite);
        assert_eq!(space(Keys::Gallery), favorite);
        assert_eq!(space(Keys::Window(Win::Fonts)), []);
        // Cada janela só com as dela: o 1 não liga monitor nos filtros
        let filters = |k| actions(vec![key(k, NONE)], Keys::Window(Win::Filters), &Menu::None);
        assert_eq!(filters(Key::Num1), []);
        assert_eq!(filters(Key::F), [Action::ToggleFilterPanel]);
    }

    #[test]
    /// Numa janela que deixa passar, as teclas que ela não usa viram atalhos
    /// do vídeo; as de navegação nunca passam.
    fn janela_que_deixa_passar() {
        let ctx = egui::Context::default();
        let mut out = Vec::new();
        let input = egui::RawInput {
            events: vec![key(Key::X, NONE), key(Key::Space, NONE), key(Key::M, NONE)],
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            out = window_actions_with(ui.ctx(), Win::Monitors, true);
        });
        output.textures_delta.clear();
        assert_eq!(
            out,
            [
                Action::ToggleStatus(Status::Excluir),
                Action::ToggleMonitorPanel
            ]
        );
    }

    /// Roda quadros com dois botões, com as teclas de `events` no segundo.
    /// Devolve qual botão ficou com o foco (0, 1 ou nenhum).
    fn focus_after(win: Win, events: Vec<egui::Event>) -> Option<usize> {
        let ctx = egui::Context::default();
        let mut ids = Vec::new();
        for events in [vec![], events, vec![]] {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                input_actions(ui.ctx(), Keys::Window(win), &Menu::None);
                ids = vec![ui.button("primeiro").id, ui.button("segundo").id];
            });
            output.textures_delta.clear();
        }
        let focused = ctx.memory(|m| m.focused())?;
        ids.iter().position(|id| *id == focused)
    }

    #[test]
    /// Sem nada com foco, a primeira seta entra nos controles da janela (↓ no
    /// primeiro, ↑ no último). Na de fonte, a seta é da lista.
    fn seta_entra_nos_controles() {
        let down = vec![key(Key::ArrowDown, NONE)];
        let up = vec![key(Key::ArrowUp, NONE)];
        assert_eq!(focus_after(Win::Settings, down.clone()), Some(0));
        assert_eq!(focus_after(Win::Settings, up), Some(1));
        assert_eq!(focus_after(Win::Fonts, down.clone()), None);
        assert_eq!(focus_after(Win::Help, down), None);
    }

    #[test]
    /// Com um combo aberto, o Esc fecha só o combo, não a janela.
    fn esc_com_combo_aberto_nao_fecha_a_janela() {
        let ctx = egui::Context::default();
        egui::Popup::open_id(&ctx, egui::Id::unique("combo"));
        let mut out = Vec::new();
        let input = egui::RawInput {
            events: vec![key(Key::Escape, NONE)],
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            out = input_actions(ui.ctx(), Keys::Window(Win::Fonts), &Menu::None);
        });
        output.textures_delta.clear();
        assert_eq!(out, []);
    }

    #[test]
    fn menu_de_texto() {
        let main = |k, m| actions(vec![key(k, m)], Keys::Main, &Menu::None);
        assert_eq!(main(Key::T, NONE), [Action::OpenTextMenu]);
        let text = |k, m| actions(vec![key(k, m)], Keys::Main, &Menu::Text);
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
        let gallery = |k, m| actions(vec![key(k, m)], Keys::Gallery, &Menu::None);
        let ctrl = egui::Modifiers::CTRL;
        assert_eq!(gallery(Key::Plus, NONE), [Action::GridZoom(1)]);
        assert_eq!(gallery(Key::Minus, NONE), [Action::GridZoom(-1)]);
        assert_eq!(gallery(Key::Plus, ctrl), [Action::GridZoom(1)]);
        // O + pede Shift em muitos teclados
        assert_eq!(gallery(Key::Plus, ctrl | SHIFT), [Action::GridZoom(1)]);
        assert_eq!(gallery(Key::Minus, ctrl), [Action::GridZoom(-1)]);
        // Fora da galeria, Ctrl+− não faz nada
        let main = |k, m| actions(vec![key(k, m)], Keys::Main, &Menu::None);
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
        let got = actions(vec![key(Key::Slash, NONE)], Keys::Main, &none);
        assert_eq!(got, [Action::StartSearch]);
        let got = actions(vec![key(Key::Slash, SHIFT)], Keys::Main, &none);
        assert_eq!(got, [Action::ToggleHelpPanel]);
        let menu = Menu::Search(TextField::default());
        // Letras viram texto: nada de atalho enquanto digita
        let got = actions(
            vec![egui::Event::Text("Cé x".into()), key(Key::X, NONE)],
            Keys::Main,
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
        let got = actions(vec![key(Key::Backspace, NONE)], Keys::Main, &menu);
        assert_eq!(got, [Action::FieldBackspace]);
        let got = actions(vec![key(Key::Enter, NONE)], Keys::Main, &menu);
        assert_eq!(got, [Action::SearchConfirm]);
        let got = actions(vec![key(Key::Escape, NONE)], Keys::Main, &menu);
        assert_eq!(got, [Action::SearchCancel]);
        let got = actions(
            vec![
                key(Key::ArrowLeft, NONE),
                key(Key::End, NONE),
                key(Key::Delete, NONE),
            ],
            Keys::Main,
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
        let got = actions(vec![egui::Event::Text("2,5x".into())], Keys::Main, &menu);
        assert_eq!(
            got,
            [
                Action::FieldChar('2'),
                Action::FieldChar(','),
                Action::FieldChar('5')
            ]
        );
        let got = actions(vec![key(Key::Backspace, NONE)], Keys::Main, &menu);
        assert_eq!(got, [Action::FieldBackspace]);
        let got = actions(vec![key(Key::Enter, NONE)], Keys::Main, &menu);
        assert_eq!(got, [Action::IntervalConfirm]);
        let got = actions(vec![key(Key::Escape, NONE)], Keys::Main, &menu);
        assert_eq!(got, [Action::CloseMenu]);
    }

    #[test]
    fn filtros_slides_e_pasta() {
        let main = |k, m| actions(vec![key(k, m)], Keys::Main, &Menu::None);
        assert_eq!(main(Key::F, NONE), [Action::ToggleFilterPanel]);
        assert_eq!(main(Key::F, SHIFT), [Action::ClearFilters]);
        // a e t de filtro só com a janela de filtros aberta
        assert_eq!(main(Key::A, NONE), []);
        let filters = |k| actions(vec![key(k, NONE)], Keys::Window(Win::Filters), &Menu::None);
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
