//! Componentes das janelas com o teclado de um app de desktop. Cada
//! componente é uma parada só do Tab; dentro dele, as setas (e Home, End,
//! PageUp, PageDown) mudam a escolha, e o clique também o deixa com o foco.
//! O contorno amarelo do foco é desenhado por `draw_focus_ring`. Cada uso
//! pode pedir teclas a mais (ex.: ← → mudam o tamanho na lista de fontes).

use super::*;

/// Com o foco no componente, as setas são dele: o egui não passa o foco
/// para o vizinho.
fn keep_arrows(ui: &egui::Ui, id: egui::Id) {
    let filter = egui::EventFilter {
        horizontal_arrows: true,
        vertical_arrows: true,
        ..Default::default()
    };
    ui.memory_mut(|m| m.set_focus_lock_filter(id, filter));
}

/// A tecla (sem Ctrl, Alt ou Shift) foi apertada neste quadro? Tira ela da
/// fila, para mais ninguém usar.
fn take(ui: &egui::Ui, key: Key) -> bool {
    ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key))
}

/// Índice novo depois de uma tecla de navegação, numa lista de `len` itens
/// em que cabem `page` por vez. `None` se a tecla não é de navegação. Com
/// `horizontal`, ← → também andam (nas opções; numa lista, só ↑ ↓).
fn step(
    ui: &egui::Ui,
    current: Option<usize>,
    len: usize,
    page: usize,
    horizontal: bool,
) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let last = len - 1;
    let cur = current.map(|c| c.min(last));
    let back = |n: usize| cur.map_or(0, |c| c.saturating_sub(n));
    let ahead = |n: usize| cur.map_or(0, |c| (c + n).min(last));
    let sideways = |ui: &egui::Ui, key| horizontal && take(ui, key);
    if take(ui, Key::ArrowDown) || sideways(ui, Key::ArrowRight) {
        Some(ahead(1))
    } else if take(ui, Key::ArrowUp) || sideways(ui, Key::ArrowLeft) {
        Some(back(1))
    } else if take(ui, Key::PageDown) {
        Some(ahead(page))
    } else if take(ui, Key::PageUp) {
        Some(back(page))
    } else if take(ui, Key::Home) {
        Some(0)
    } else if take(ui, Key::End) {
        Some(last)
    } else {
        None
    }
}

/// Uma lista com um item escolhido, como a de fontes: ↑ ↓, PageUp,
/// PageDown, Home e End mudam a escolha (e a lista rola até ela); digitar
/// uma letra pula para o próximo item que começa com ela. As linhas não são
/// paradas do Tab: a lista inteira é uma só.
pub struct ListBox<'a> {
    id: egui::Id,
    name: &'a str,
    len: usize,
    selected: Option<usize>,
    max_height: Option<f32>,
    label: Option<&'a dyn Fn(usize) -> String>,
    extra_keys: &'a [Key],
    default_focus: bool,
    keys_from: Option<egui::Id>,
    scroll_to_selected: bool,
}

/// O que aconteceu na lista neste quadro.
pub struct ListBoxOutput {
    /// Item escolhido agora (clique ou tecla).
    pub picked: Option<usize>,
    /// Teclas a mais (`extra_keys`) apertadas com a lista em foco.
    pub keys: Vec<Key>,
}

impl<'a> ListBox<'a> {
    /// `name`: o nome da lista, para o leitor de tela (e o id dela).
    pub fn new(name: &'a str, len: usize, selected: Option<usize>) -> Self {
        ListBox {
            id: egui::Id::unique(("lista", name)),
            name,
            len,
            selected,
            max_height: None,
            label: None,
            extra_keys: &[],
            default_focus: false,
            keys_from: None,
            scroll_to_selected: false,
        }
    }

    /// Rola quando passa desta altura.
    pub fn max_height(mut self, h: f32) -> Self {
        self.max_height = Some(h);
        self
    }

    /// Nome de cada item, para pular digitando a primeira letra.
    pub fn type_ahead(mut self, label: &'a dyn Fn(usize) -> String) -> Self {
        self.label = Some(label);
        self
    }

    /// Teclas a mais que esta lista quer para si (devolvidas em `keys`).
    pub fn extra_keys(mut self, keys: &'a [Key]) -> Self {
        self.extra_keys = keys;
        self
    }

    /// A lista principal da janela: sem nada com foco, as teclas vão para
    /// ela (e ela fica com o foco).
    pub fn default_focus(mut self) -> Self {
        self.default_focus = true;
        self
    }

    /// Com o foco neste campo (a busca), ↑ ↓ PageUp PageDown também andam
    /// pela lista.
    pub fn keys_from(mut self, id: egui::Id) -> Self {
        self.keys_from = Some(id);
        self
    }

    /// Rola até o item escolhido, no meio da lista (ao abrir a janela).
    pub fn scroll_to_selected(mut self, yes: bool) -> Self {
        self.scroll_to_selected = yes;
        self
    }

    /// Desenha as linhas com `row(ui, índice, escolhido)`, que devolve true
    /// se a linha foi clicada.
    pub fn show(
        self,
        ui: &mut egui::Ui,
        mut row: impl FnMut(&mut egui::Ui, usize, bool) -> bool,
    ) -> ListBoxOutput {
        let id = self.id;
        let (focused, nothing, from_field) = ui.memory(|m| {
            (
                m.has_focus(id),
                m.focused().is_none(),
                self.keys_from.is_some_and(|f| m.has_focus(f)),
            )
        });
        let enabled = ui.is_enabled();
        let ours = enabled && (focused || (self.default_focus && nothing));
        let pitch = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
        let page = self
            .max_height
            .map_or(self.len, |h| ((h / pitch).floor() as usize).max(1));

        let mut keys = Vec::new();
        let mut moved = None;
        if ours {
            moved = step(ui, self.selected, self.len, page, false)
                .or_else(|| self.label.and_then(|label| self.jump(ui, label)));
            for &k in self.extra_keys {
                if take(ui, k) {
                    keys.push(k);
                }
            }
            if !focused && (moved.is_some() || !keys.is_empty()) {
                // A seta foi da lista: o egui não pode levar o foco adiante
                // a partir dela no fim do quadro
                ui.memory_mut(|m| {
                    m.request_focus(id);
                    m.move_focus(egui::FocusDirection::None);
                });
            }
        } else if enabled && from_field {
            // Só as teclas de subir e descer: as outras são do campo
            let cur = self.selected;
            let last = self.len.saturating_sub(1);
            moved = if take(ui, Key::ArrowDown) {
                Some(cur.map_or(0, |c| (c + 1).min(last)))
            } else if take(ui, Key::ArrowUp) {
                Some(cur.map_or(0, |c| c.saturating_sub(1)))
            } else if take(ui, Key::PageDown) {
                Some(cur.map_or(0, |c| (c + page).min(last)))
            } else if take(ui, Key::PageUp) {
                Some(cur.map_or(0, |c| c.saturating_sub(page)))
            } else {
                None
            };
            moved = moved.filter(|_| self.len > 0);
        }
        let moved = moved.filter(|&m| Some(m) != self.selected);
        let shown = moved.or(self.selected);

        let mut picked = moved;
        let mut draw_rows = |ui: &mut egui::Ui| {
            for i in 0..self.len {
                let selected = shown == Some(i);
                let r = ui.scope(|ui| row(ui, i, selected));
                if r.inner {
                    picked = Some(i);
                }
                if selected && moved.is_some() {
                    ui.scroll_to_rect(r.response.rect, None);
                } else if selected && self.scroll_to_selected {
                    ui.scroll_to_rect(r.response.rect, Some(egui::Align::Center));
                }
            }
        };
        let rect = match self.max_height {
            Some(h) => {
                let out = egui::ScrollArea::vertical()
                    .id_salt(id)
                    .max_height(h)
                    .auto_shrink([false, true])
                    .show(ui, draw_rows);
                // O inner_rect vem do tamanho máximo; com poucas linhas a
                // lista encolhe e o anel tem que encolher junto
                let mut rect = out.inner_rect;
                rect.set_height(rect.height().min(out.content_size.y));
                rect
            }
            None => ui.scope(|ui| draw_rows(ui)).response.rect,
        };
        // A lista inteira é uma parada do Tab
        let name = self.name;
        ui.interact(rect, id, egui::Sense::FOCUSABLE)
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ListBox, enabled, name));
        if focused {
            keep_arrows(ui, id);
        }
        if picked.is_some() && moved.is_none() {
            // Clicada: fica com o foco, como numa lista de desktop
            ui.memory_mut(|m| m.request_focus(id));
        }
        ListBoxOutput {
            picked: picked.filter(|&p| Some(p) != self.selected),
            keys,
        }
    }

    /// Digitou uma letra: o próximo item (depois do escolhido, dando a
    /// volta) que começa com ela.
    fn jump(&self, ui: &egui::Ui, label: &dyn Fn(usize) -> String) -> Option<usize> {
        let typed = ui.input_mut(|i| {
            let mut typed = None;
            i.events.retain(|e| match e {
                egui::Event::Text(t) if t.chars().all(char::is_alphanumeric) => {
                    typed = typed.or_else(|| t.chars().next());
                    false
                }
                _ => true,
            });
            typed
        })?;
        let typed = typed.to_lowercase().to_string();
        let start = self.selected.map_or(0, |s| s + 1);
        (0..self.len)
            .map(|k| (start + k) % self.len)
            .find(|&i| label(i).to_lowercase().starts_with(&typed))
    }
}

/// Como as opções de um [`Options`] aparecem.
#[derive(Clone, Copy, PartialEq)]
pub enum OptionsLook {
    /// Bolinhas, uma embaixo da outra.
    Radio,
    /// Bolinhas lado a lado.
    RadioRow,
    /// Botões lado a lado, quebrando a linha se faltar espaço.
    Chips,
    /// Nomes um embaixo do outro, o escolhido em azul (abas na lateral).
    Tabs,
}

/// Um grupo de opções em que uma está escolhida (bolinhas, botões ou abas).
/// O grupo é uma parada só do Tab, e as setas trocam a opção, como num app
/// de desktop.
pub struct Options<'a> {
    id: egui::Id,
    name: &'a str,
    labels: &'a [String],
    selected: Option<usize>,
    look: OptionsLook,
}

impl<'a> Options<'a> {
    /// `name`: o nome do grupo, para o leitor de tela (e o id dele).
    pub fn new(
        name: &'a str,
        labels: &'a [String],
        selected: Option<usize>,
        look: OptionsLook,
    ) -> Self {
        Options {
            id: egui::Id::unique(("opcoes", name)),
            name,
            labels,
            selected,
            look,
        }
    }

    /// Desenha o grupo e devolve a opção escolhida agora (clique ou seta).
    pub fn show(self, ui: &mut egui::Ui) -> Option<usize> {
        let id = self.id;
        let enabled = ui.is_enabled();
        let focused = ui.memory(|m| m.has_focus(id));
        let len = self.labels.len();
        let mut picked = None;
        if enabled && focused {
            picked = step(ui, self.selected, len, len, true);
        }
        let shown = picked.or(self.selected);

        let mut rects = Vec::with_capacity(len);
        let mut clicked = false;
        let mut draw = |ui: &mut egui::Ui| {
            for (i, label) in self.labels.iter().enumerate() {
                let selected = shown == Some(i);
                let resp = match self.look {
                    OptionsLook::Radio | OptionsLook::RadioRow => radio(ui, selected, label),
                    OptionsLook::Chips | OptionsLook::Tabs => ui.add(
                        egui::Button::selectable(selected, label.as_str()).sense(Sense::CLICK),
                    ),
                };
                if resp.clicked() {
                    picked = Some(i);
                    clicked = true;
                }
                rects.push(resp.rect);
            }
        };
        let group = match self.look {
            OptionsLook::Radio | OptionsLook::Tabs => ui.vertical(|ui| draw(ui)).response.rect,
            OptionsLook::RadioRow => ui.horizontal(|ui| draw(ui)).response.rect,
            OptionsLook::Chips => ui.horizontal_wrapped(|ui| draw(ui)).response.rect,
        };
        // O contorno do foco fica na opção escolhida (ou no grupo, sem
        // nenhuma escolhida), como nos apps de desktop
        // (a clicada agora: o egui tira o foco de quem não está sob o clique)
        let target = picked
            .or(shown)
            .and_then(|s| rects.get(s).copied())
            .unwrap_or(group);
        let name = self.name;
        ui.interact(target, id, egui::Sense::FOCUSABLE)
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, enabled, name));
        if clicked {
            // Clicada: o grupo fica com o foco. Depois do `interact`, que
            // tira o foco de quem não está sob o clique (e o grupo não
            // "sente" o mouse)
            ui.memory_mut(|m| m.request_focus(id));
        }
        if focused {
            keep_arrows(ui, id);
        }
        picked.filter(|&p| Some(p) != self.selected)
    }
}

/// Um [`Options`] para escolher um valor entre `all` (os valores de um
/// enum, por exemplo). Devolve o valor escolhido agora.
pub fn choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    name: &str,
    all: &[T],
    current: T,
    label: impl Fn(T) -> String,
    look: OptionsLook,
) -> Option<T> {
    let labels: Vec<String> = all.iter().map(|&v| label(v)).collect();
    let selected = all.iter().position(|&v| v == current);
    Options::new(name, &labels, selected, look)
        .show(ui)
        .map(|i| all[i])
}

/// Uma bolinha de opção que não é parada do Tab (o [`Options`] é).
fn radio(ui: &mut egui::Ui, checked: bool, label: &str) -> egui::Response {
    let spacing = ui.spacing();
    let icon = spacing.icon_width;
    let gap = spacing.icon_spacing;
    let text = egui::WidgetText::from(label).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Button,
    );
    let height = spacing.interact_size.y.max(icon).max(text.size().y);
    let size = Vec2::new(icon + gap + text.size().x, height);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::CLICK);
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, enabled, checked, label));
    if ui.is_rect_visible(rect) {
        let visuals = *ui.style().interact(&resp);
        let icon_rect = Rect::from_min_size(
            Pos2::new(rect.left(), rect.center().y - icon / 2.0),
            Vec2::splat(icon),
        );
        let (small, big) = ui.spacing().icon_rectangles(icon_rect);
        let painter = ui.painter();
        painter.circle(
            big.center(),
            big.width() / 2.0 + visuals.expansion,
            visuals.bg_fill,
            visuals.bg_stroke,
        );
        if checked {
            painter.circle_filled(small.center(), small.width() / 3.0, visuals.fg_stroke.color);
        }
        let text_pos = Pos2::new(icon_rect.right() + gap, rect.center().y - text.size().y / 2.0);
        painter.galley(text_pos, text, visuals.text_color());
    }
    resp
}

/// Um combo (lista que abre) em que ↑ ↓ trocam o valor com o foco nele,
/// aberto ou fechado. Espaço ou Enter abrem e fecham; Esc fecha só ele (a
/// janela fica: ver `window_actions`). Devolve o item escolhido agora.
pub fn combo(
    ui: &mut egui::Ui,
    name: &str,
    label: &str,
    labels: &[String],
    selected: usize,
) -> Option<usize> {
    let mut picked = None;
    let shown = labels.get(selected).map_or("", String::as_str);
    let inner = egui::ComboBox::new(("combo", name), label)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (i, l) in labels.iter().enumerate() {
                if ui.selectable_label(i == selected, l.as_str()).clicked() {
                    picked = Some(i);
                }
            }
        });
    let id = inner.response.id;
    if ui.memory(|m| m.has_focus(id)) {
        let last = labels.len().saturating_sub(1);
        if take(ui, Key::ArrowDown) {
            picked = Some((selected + 1).min(last));
        } else if take(ui, Key::ArrowUp) {
            picked = Some(selected.saturating_sub(1));
        }
        keep_arrows(ui, id);
    }
    picked.filter(|&p| p != selected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    fn names() -> Vec<String> {
        ["Arial", "Bitter", "Cantarell", "DejaVu", "Domine", "Ubuntu"]
            .map(String::from)
            .to_vec()
    }

    /// Estado de um teste de lista: o escolhido e as teclas a mais.
    struct List {
        selected: Option<usize>,
        keys: Vec<Key>,
    }

    fn list_harness(default_focus: bool) -> Harness<'static, List> {
        Harness::new_ui_state(
            move |ui, st: &mut List| {
                let names = names();
                let label = |i: usize| names[i].clone();
                let mut list = ListBox::new("teste", names.len(), st.selected)
                    .type_ahead(&label)
                    .extra_keys(&[Key::ArrowLeft, Key::ArrowRight])
                    .max_height(60.0);
                if default_focus {
                    list = list.default_focus();
                }
                let out = list.show(ui, |ui, i, sel| {
                    ui.add(egui::Button::selectable(sel, names[i].as_str()).sense(Sense::CLICK))
                        .clicked()
                });
                if let Some(p) = out.picked {
                    st.selected = Some(p);
                }
                st.keys.extend(out.keys);
                let _ = ui.button("depois");
            },
            List {
                selected: Some(0),
                keys: Vec::new(),
            },
        )
    }

    #[test]
    fn lista_anda_com_as_setas_e_para_nas_pontas() {
        let mut h = list_harness(true);
        h.key_press(Key::ArrowUp); // já é o primeiro
        h.run();
        assert_eq!(h.state().selected, Some(0));
        for _ in 0..3 {
            h.key_press(Key::ArrowDown);
            h.run();
        }
        assert_eq!(h.state().selected, Some(3));
        h.key_press(Key::End);
        h.run();
        assert_eq!(h.state().selected, Some(5));
        h.key_press(Key::ArrowDown); // já é o último
        h.run();
        assert_eq!(h.state().selected, Some(5));
        h.key_press(Key::Home);
        h.run();
        assert_eq!(h.state().selected, Some(0));
    }

    #[test]
    fn lista_curta_tem_o_anel_do_tamanho_dela() {
        // Duas linhas numa lista que podia ter 200: o anel do foco usa o
        // retângulo da lista, que não pode ir até o tamanho máximo
        let mut h = Harness::new_ui(|ui| {
            ListBox::new("curta", 2, Some(0))
                .max_height(200.0)
                .show(ui, |ui, i, sel| {
                    ui.add(egui::Button::selectable(sel, ["a", "b"][i]).sense(Sense::CLICK))
                        .clicked()
                });
        });
        h.run();
        let rect = h.get_by_label("curta").rect();
        assert!(rect.height() < 100.0, "altura {}", rect.height());
    }

    #[test]
    fn lista_pula_pela_primeira_letra() {
        let mut h = list_harness(true);
        h.event(egui::Event::Text("d".into()));
        h.run();
        assert_eq!(h.state().selected, Some(3)); // DejaVu
        h.event(egui::Event::Text("d".into()));
        h.run();
        assert_eq!(h.state().selected, Some(4)); // Domine
        h.event(egui::Event::Text("u".into()));
        h.run();
        assert_eq!(h.state().selected, Some(5)); // Ubuntu
    }

    #[test]
    fn lista_entrega_as_teclas_a_mais_e_o_tab_sai_dela() {
        let mut h = list_harness(true);
        h.key_press(Key::ArrowRight);
        h.key_press(Key::ArrowLeft);
        h.run();
        assert_eq!(h.state().keys, [Key::ArrowRight, Key::ArrowLeft]);
        assert_eq!(h.state().selected, Some(0)); // ← → não andam na lista
        // A lista ficou com o foco; o Tab vai para o botão de depois
        h.key_press(Key::Tab);
        h.run();
        assert!(h.get_by_label("depois").is_focused());
        // Com o foco no botão, as setas não são da lista
        h.key_press(Key::ArrowDown);
        h.run();
        assert_eq!(h.state().selected, Some(0));
    }

    #[test]
    fn lista_sem_foco_padrao_so_anda_com_foco() {
        let mut h = list_harness(false);
        h.key_press(Key::ArrowDown);
        h.run();
        assert_eq!(h.state().selected, Some(0));
        h.key_press(Key::Tab); // entra na lista
        h.run();
        h.key_press(Key::ArrowDown);
        h.run();
        assert_eq!(h.state().selected, Some(1));
    }

    fn options_harness(look: OptionsLook) -> Harness<'static, usize> {
        Harness::new_ui_state(
            move |ui, st: &mut usize| {
                let _ = ui.button("antes");
                let labels = ["Normal", "Sombra", "Borda"].map(String::from);
                if let Some(p) = Options::new("efeito", &labels, Some(*st), look).show(ui) {
                    *st = p;
                }
                let _ = ui.button("depois");
            },
            0,
        )
    }

    #[test]
    fn opcoes_sao_uma_parada_do_tab_e_trocam_com_as_setas() {
        for look in [OptionsLook::RadioRow, OptionsLook::Chips, OptionsLook::Tabs] {
            let mut h = options_harness(look);
            h.key_press(Key::Tab); // antes
            h.run();
            h.key_press(Key::Tab); // o grupo
            h.run();
            h.key_press(Key::ArrowRight);
            h.run();
            assert_eq!(*h.state(), 1);
            h.key_press(Key::ArrowDown);
            h.run();
            assert_eq!(*h.state(), 2);
            h.key_press(Key::ArrowDown); // já é a última
            h.run();
            assert_eq!(*h.state(), 2);
            h.key_press(Key::Home);
            h.run();
            assert_eq!(*h.state(), 0);
            // Um Tab só sai do grupo inteiro
            h.key_press(Key::Tab);
            h.run();
            assert!(h.get_by_label("depois").is_focused());
        }
    }

    #[test]
    fn opcao_clicada_fica_com_o_foco() {
        let mut h = options_harness(OptionsLook::RadioRow);
        h.get_by_label("Borda").click();
        h.run();
        assert_eq!(*h.state(), 2);
        h.key_press(Key::ArrowLeft);
        h.run();
        assert_eq!(*h.state(), 1);
    }

    #[test]
    fn combo_troca_com_as_setas() {
        let mut h = Harness::new_ui_state(
            |ui, st: &mut usize| {
                let labels = ["Fino (300)", "Normal (400)", "Negrito (700)"].map(String::from);
                if let Some(p) = combo(ui, "peso", "Peso", &labels, *st) {
                    *st = p;
                }
            },
            1,
        );
        h.key_press(Key::Tab);
        h.run();
        h.key_press(Key::ArrowDown);
        h.run();
        assert_eq!(*h.state(), 2);
        // Aberto (Espaço), as setas continuam trocando o valor
        h.key_press(Key::Space);
        h.run();
        h.key_press(Key::ArrowUp);
        h.run();
        assert_eq!(*h.state(), 1);
    }
}
