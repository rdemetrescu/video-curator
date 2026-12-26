//! O que aparece por cima da cena: a barra (HUD) com as informações e os
//! botões, os indicadores das marcações (desenhados com formas, sem depender
//! de emojis), a paleta de cores e os avisos rápidos.

use super::*;

pub(super) fn kbd_job(job: &mut LayoutJob, key: &str) {
    // As teclas que mexem nos arquivos se destacam: verde as que gravam
    // arquivos novos, vermelho a que apaga
    let background = if FILES_CREATE.contains(&key) {
        KBD_CREATES
    } else if FILES_DELETE.contains(&key) {
        KBD_DELETES
    } else {
        KBD_BG
    };
    job.append(
        &format!(" {} ", key),
        0.0,
        TextFormat {
            font_id: FontId::monospace(12.0),
            color: Color32::WHITE,
            background,
            ..Default::default()
        },
    );
}

pub(super) fn text_job(job: &mut LayoutJob, text: &str, color: Color32, leading: f32) {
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

pub(super) fn key_button(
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
    // Sem o foco do Tab: cada botão da barra já tem a tecla dele, e o Tab
    // fica para os controles das janelas
    let mut b = egui::Button::new(job)
        .corner_radius(6.0)
        .sense(egui::Sense::CLICK);
    b = match active {
        Some(c) => b.fill(c).stroke(Stroke::new(1.0, c)),
        None => b
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0, BORDER_GRAY)),
    };
    b
}

/// Teclas que gravam arquivos novos (as cópias), em verde.
const FILES_CREATE: &[&str] = &["Shift+C", "Shift+S"];
/// Teclas que apagam arquivos, em vermelho.
const FILES_DELETE: &[&str] = &["Shift+X"];

/// Título da seção dos atalhos que criam ou apagam arquivos (a janela de
/// atalhos põe a legenda das cores ao lado).
pub const FILES_SECTION: &str = "Arquivos";

/// Uma linha da lista de atalhos: as teclas (ou cliques) e o que fazem.
pub type Shortcut = (&'static [&'static str], &'static str);

/// Todos os atalhos, por assunto: a janela de atalhos (? ou F1) mostra
/// esta lista, e o rodapé só os principais ([`FOOTER_SHORTCUTS`]).
pub const SHORTCUTS: &[(&str, &[Shortcut])] = &[
    (
        "Vídeos e marcações",
        &[
            (&["←", "→"], "Trocar de vídeo"),
            (&["Espaço"], "Selecionar (favorito)"),
            (&["x"], "Marcar para excluir"),
            (&["e"], "Tag escurecer"),
            (&["d"], "Tag devagar"),
            (&["c"], "Tag contador"),
            (&["b"], "Tag letra-preta (letra preta neste vídeo)"),
            (&["f"], "Filtros"),
            (&["/"], "Buscar pelo nome"),
            (&["Shift+F"], "Desligar todos os filtros (e a busca)"),
            (&["Ctrl+O"], "Trocar a pasta dos vídeos"),
            (&["Ctrl+,"], "Configurações"),
        ],
    ),
    (
        FILES_SECTION,
        &[
            (&["Shift+C"], "Gravar uma cópia mais leve do vídeo"),
            (&["Shift+S"], "Gravar uma cópia sem som do vídeo"),
            (&["Shift+X"], "Apagar os excluídos (vão para a lixeira)"),
        ],
    ),
    (
        "Letra e slides",
        &[
            (&["↑", "↓"], "Estilo da letra: normal, sombra, borda"),
            (&["l"], "Esconder / mostrar a letra"),
            (&["t"], "Menu de texto: editar, fonte, slides, temporizador"),
            (&["PgDn", "PgUp"], "Próximo / anterior slide"),
        ],
    ),
    (
        "Tela e projeção",
        &[
            (&["h"], "Modo de exibição: tudo, só indicadores, só vídeo"),
            (
                &["Shift"],
                "Segurado: espia os indicadores nos modos discretos",
            ),
            (&["s"], "Preencher a tela / tamanho original"),
            (&["p"], "Barra de progresso"),
            (&["j"], "Tocar a emenda do loop"),
            (&["m"], "Monitores da projeção"),
            (&["F11"], "Projetar / parar"),
            (&["v"], "Ver como na tela simulada / na tela real"),
            (&["r"], "Tela simulada: o maior possível / tamanho real"),
            (&["Ctrl+M"], "Diagnóstico das telas"),
            (
                &["Esc"],
                "Voltar um passo (fecha a janela aberta, sai da galeria...)",
            ),
            (
                &["Tab", "Shift+Tab"],
                "Nas janelas: de um controle a outro (setas trocam a escolha)",
            ),
            (&["?", "F1"], "Esta lista de atalhos"),
        ],
    ),
    (
        "Galeria",
        &[
            (&["g"], "Abrir / fechar a galeria"),
            (&["Setas"], "Escolher o vídeo"),
            (&["Enter"], "Abrir o vídeo escolhido"),
            (&["PgUp", "PgDn"], "Página anterior / seguinte"),
            (&["Home", "End"], "Primeiro / último vídeo"),
            (
                &["+", "−"],
                "Miniaturas maiores / menores (também com Ctrl)",
            ),
        ],
    ),
    (
        "Mouse",
        &[
            (&["Clique"], "Na galeria, escolhe o vídeo"),
            (&["Dois cliques"], "Na galeria, abre o vídeo"),
            (
                &["Ctrl+Clique"],
                "Mostra o vídeo no gerenciador de arquivos",
            ),
            (
                &["Shift+Clique"],
                "Mostra os vídeos filtrados no gerenciador de arquivos",
            ),
        ],
    ),
];

/// Os atalhos do rodapé: só os principais, para caber numa linha mesmo em
/// telas de notebook (o resto fica na janela de atalhos).
const FOOTER_SHORTCUTS: &[Shortcut] = &[
    (&["←", "→"], "Trocar"),
    (&["m"], "Monitores"),
    (&["Ctrl+,"], "Configurações"),
    (&["?"], "Atalhos"),
];

/// O rodapé sem vídeos (nenhuma pasta aberta, ou uma pasta vazia): no lugar
/// de trocar de vídeo, abrir uma pasta.
const FOOTER_SHORTCUTS_EMPTY: &[Shortcut] = &[
    (&["Ctrl+O"], "Abrir uma pasta"),
    (&["m"], "Monitores"),
    (&["Ctrl+,"], "Configurações"),
    (&["?"], "Atalhos"),
];

/// As teclas de um atalho como no rodapé: cada uma num "botão" escuro.
pub(super) fn keys_job(job: &mut LayoutJob, keys: &[&str], color: Color32) {
    for (k, key) in keys.iter().enumerate() {
        if k > 0 {
            text_job(job, " ", color, 0.0);
        }
        kbd_job(job, key);
    }
}

/// Dicas de atalho, um item por label para que a quebra de linha (em janelas
/// estreitas) nunca separe a tecla do nome.
pub(super) fn shortcuts(ui: &mut egui::Ui, has_videos: bool) {
    let gray = Color32::from_gray(230);
    let items = if has_videos {
        FOOTER_SHORTCUTS
    } else {
        FOOTER_SHORTCUTS_EMPTY
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);
        for (i, (keys, label)) in items.iter().enumerate() {
            let mut job = LayoutJob::default();
            keys_job(&mut job, keys, gray);
            text_job(&mut job, label, gray, 6.0);
            if i + 1 < items.len() {
                text_job(&mut job, "  |  ", gray, 0.0);
            }
            ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend));
        }
    });
}

/// Paleta do vídeo: uma faixa com as cores principais, cada uma com largura
/// proporcional à presença dela no vídeo. Passando o mouse, mostra a família.
pub(super) fn draw_palette(ui: &mut egui::Ui, colors: &crate::colors::VideoColors) {
    let size = Vec2::new(90.0, 16.0);
    wrap_before(ui, size.x);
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

/// Contador, filtro de cor, paleta, nome do vídeo e os dados dele (a primeira linha da
/// barra; também aparece sozinha segurando Shift nos modos mais limpos).
/// `video`: se há um vídeo na tela. Na galeria sem nenhum quadrinho (nenhum
/// vídeo passa pelos filtros), o vídeo atual não aparece, e os dados dele
/// também não.
pub(super) fn info_row(ui: &mut egui::Ui, state: &AppState, info: &VideoInfo, video: bool) {
    egui::Frame::new()
        .fill(BLUE)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.label(
                RichText::new(counter_label(state))
                    .strong()
                    .color(Color32::WHITE),
            );
        });
    // Os filtros ligados: só a borda laranja, para chamar a atenção sem
    // parecer um alerta (os alertas laranja são cheios). (rótulo, valor)
    let mut chips: Vec<(Option<&str>, String)> = Vec::new();
    if state.rating_filter() != RatingFilter::All {
        chips.push((None, state.rating_filter().label().to_string()));
    }
    if state.kind_filter() != KindFilter::All {
        chips.push((None, state.kind_filter().label().to_string()));
    }
    if state.loop_filter() != LoopFilter::All {
        chips.push((None, state.loop_filter().label().to_string()));
    }
    if let Some(group) = state.color_filter() {
        chips.push((Some("Cor:"), group.to_string()));
    }
    if let Some(name) = state.name_filter() {
        chips.push((Some("Nome:"), name.to_string()));
    }
    for (label, value) in chips {
        let label = label.map(|l| (l, NOTE_COLOR, false));
        outline_chip(ui, ORANGE, &[label, Some((&value, Color32::WHITE, true))]);
    }
    // A tela simulada ligada (v): em amarelo, como no Ctrl+M, para não
    // esquecer que os selos e a projeção não são os da tela de verdade. Na
    // projeção, também como ela aparece (r troca)
    if let Some((w, h)) = info.simulated {
        let size = format!("{w}×{h}");
        let mode = info.simulated_exact.map(|exact| {
            let text = if exact {
                "· tamanho real"
            } else {
                "· ampliada"
            };
            (text, NOTE_COLOR, false)
        });
        outline_chip(
            ui,
            YELLOW,
            &[
                Some(("Tela simulada:", NOTE_COLOR, false)),
                Some((&size, YELLOW, true)),
                mode,
            ],
        )
        .on_hover_text("v volta à tela real; na projeção, r troca o tamanho");
    }
    let current = state.current_name().filter(|_| video);
    if current.is_none() {
        let text = if !state.has_folder() {
            "Nenhuma pasta aberta."
        } else if state.video_names().is_empty() {
            "Nenhum vídeo encontrado nesta pasta."
        } else {
            "Nenhum vídeo passa pelos filtros (Shift+F desliga todos)."
        };
        ui.label(
            RichText::new(text)
                .strong()
                .size(14.0)
                .color(Color32::WHITE),
        );
        return;
    }
    if let Some(colors) = state.current_colors() {
        draw_palette(ui, colors);
    }
    let name = current.unwrap_or_default();
    ui.label(
        RichText::new(name)
            .strong()
            .size(14.0)
            .color(Color32::WHITE),
    );
    // O que não casa com a tela (resolução menor, outra proporção) ou pesa
    // demais vira um selo colorido; o resto é texto, com o número claro e a
    // unidade apagada (a unidade é o rótulo). Separador "·" dentro de cada
    // assunto e um espaço maior entre os assuntos.
    let mut previous: Option<(u8, bool)> = None; // (grupo, era selo)
    for field in info.fields(state.playback_speed()) {
        let is_chip = field.alert != Alert::None;
        let group = field.kind.group();
        match previous {
            Some((g, _)) if g != group => ui.add_space(14.0),
            Some((_, was_chip)) if !was_chip && !is_chip => {
                ui.label(RichText::new("·").size(14.0).color(UNIT_COLOR));
            }
            Some(_) => ui.add_space(2.0),
            None => ui.add_space(6.0),
        }
        let response = match field.alert {
            Alert::None => ui.label(number_job(&field.text)),
            alert => {
                let (fill, color) = match alert {
                    Alert::Heavy => (RED, Color32::WHITE),
                    Alert::Cut => (PURPLE, Color32::WHITE),
                    Alert::Audio => (RED, Color32::WHITE),
                    _ => (ORANGE, Color32::BLACK),
                };
                chip(ui, &field.text, fill, color)
            }
        };
        response.on_hover_text(field.kind.hint());
        previous = Some((group, is_chip));
    }
}

/// Unidades e separadores da linha de dados do vídeo: bem mais apagados que
/// os números (brancos), mas ainda legíveis sobre a barra escura.
const UNIT_COLOR: Color32 = Color32::from_gray(150);

/// Texto de um dado do vídeo com os números brancos e o resto (unidades,
/// setas) apagado: "29,97 fps", "30 fps · 0,5× → 15 fps".
fn number_job(text: &str) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (i, word) in text.split(' ').enumerate() {
        if i > 0 {
            text_job(&mut job, " ", UNIT_COLOR, 0.0);
        }
        let number = word.starts_with(|c: char| c.is_ascii_digit());
        let color = if number { Color32::WHITE } else { UNIT_COLOR };
        text_job(&mut job, word, color, 0.0);
    }
    job
}

/// Selo de alerta nos dados do vídeo (laranja: não casa com a tela;
/// vermelho: arquivo pesado).
/// Largura de um texto (uma linha), para medir um selo antes de desenhá-lo.
fn text_width(ui: &egui::Ui, text: &str, size: f32) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_string(), FontId::proportional(size), Color32::WHITE)
        .size()
        .x
}

/// Numa linha que quebra (`horizontal_wrapped`), passa para a linha de
/// baixo se um selo de `width` não cabe no resto desta: o egui só quebra
/// textos soltos, e um selo (uma moldura) passaria da borda, cortado.
fn wrap_before(ui: &mut egui::Ui, width: f32) {
    let at_start = ui.cursor().min.x <= ui.max_rect().min.x + 1.0;
    if !at_start && ui.available_size_before_wrap().x < width {
        ui.end_row();
    }
}

/// Selo só com a borda (os filtros ligados, a tela simulada): os pedaços
/// (texto, cor, em negrito) lado a lado; os `None` ficam de fora.
fn outline_chip(
    ui: &mut egui::Ui,
    border: Color32,
    parts: &[Option<(&str, Color32, bool)>],
) -> egui::Response {
    const GAP: f32 = 5.0;
    let parts: Vec<_> = parts.iter().flatten().collect();
    let body = ui.style().text_styles[&egui::TextStyle::Body].size;
    let text: f32 = parts.iter().map(|(t, _, _)| text_width(ui, t, body)).sum();
    let gaps = GAP * parts.len().saturating_sub(1) as f32;
    // A margem da moldura (8 de cada lado) e a espessura da borda
    wrap_before(ui, text + gaps + 19.0);
    egui::Frame::new()
        .stroke(Stroke::new(1.5, border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                for (text, color, strong) in parts {
                    let mut rich = RichText::new(*text).color(*color);
                    if *strong {
                        rich = rich.strong();
                    }
                    ui.label(rich);
                }
            });
        })
        .response
}

fn chip(ui: &mut egui::Ui, text: &str, fill: Color32, color: Color32) -> egui::Response {
    wrap_before(ui, text_width(ui, text, 14.0) + 16.0);
    egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).strong().size(14.0).color(color))
        })
        .inner
}

/// Fundo da barra inferior e da linha de informações: quase opaco, para o
/// texto continuar legível sobre vídeos claros (faíscas, raios de luz).
const BAR_FILL: Color32 = Color32::from_rgba_unmultiplied_const(15, 15, 15, 230);

/// Só a linha de informações, no canto da barra (Shift segurado nos modos
/// "só indicadores" e "só vídeo").
/// `screen`: a área da cena (a tela toda, ou a tela simulada na projeção).
pub(super) fn draw_info_overlay(
    ctx: &egui::Context,
    screen: Rect,
    state: &AppState,
    info: &VideoInfo,
) {
    // Até os indicadores do canto direito (desenhados antes, neste quadro):
    // numa tela estreita, os dados quebram em mais linhas em vez de passar
    // por cima deles
    let width_id = indicators_width_id(ctx);
    let indicators = ctx.data(|d| d.get_temp::<f32>(width_id)).unwrap_or(0.0);
    let gap = if indicators > 0.0 {
        indicators + 16.0
    } else {
        0.0
    };
    // A moldura tem 14 de margem de cada lado
    let max_width = (screen.width() - 40.0 - gap - 28.0).max(200.0);
    let shown = egui::Area::new(egui::Id::unique("info-shift"))
        .pivot(Align2::LEFT_BOTTOM)
        .fixed_pos(screen.left_bottom() + Vec2::new(20.0, -20.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(BAR_FILL)
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(14, 8))
                .show(ui, |ui| {
                    ui.set_max_width(max_width);
                    // Como na barra completa: cada linha da altura dos selos,
                    // e cada texto inteiro (a linha quebra entre os itens)
                    ui.horizontal_wrapped(|ui| {
                        let body = ui.text_style_height(&egui::TextStyle::Body);
                        ui.set_row_height(body.max(14.0) + 8.0);
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        info_row(ui, state, info, true);
                    });
                });
        });
    note_bottom_bar(ctx, shown.response.rect);
}

/// Barra inferior completa (modo "tudo" do H). Devolve as ações dos botões
/// clicados.
pub fn draw_hud(
    ctx: &egui::Context,
    screen: Rect,
    state: &AppState,
    info: &VideoInfo,
    extra_error: Option<&str>,
) -> Vec<Action> {
    let mut actions = Vec::new();
    let width = (screen.width() - 40.0).max(200.0);

    // Na área da cena (na projeção da tela simulada, dentro dela)
    let shown = egui::Area::new(egui::Id::unique("hud"))
        .pivot(Align2::LEFT_BOTTOM)
        .fixed_pos(screen.left_bottom() + Vec2::new(20.0, -20.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(BAR_FILL)
                .stroke(Stroke::new(1.0, Color32::from_white_alpha(38)))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(20, 12))
                .show(ui, |ui| {
                    ui.set_width(width - 40.0);
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);

                    // Linha 1: contador, nome do arquivo, erro | resumo. Em
                    // janelas estreitas, os dados quebram em mais linhas (sem
                    // isso o fim da linha, e o resumo, eram cortados)
                    egui::Sides::new().shrink_left().wrap().show(
                        ui,
                        |ui| {
                            ui.horizontal_wrapped(|ui| {
                                // Cada linha com a altura dos selos (texto +
                                // margem de 4 em cima e embaixo): sem isso, o
                                // texto solto ficava mais alto que o dos selos
                                let body = ui.text_style_height(&egui::TextStyle::Body);
                                ui.set_row_height(body.max(14.0) + 8.0);
                                // Cada texto inteiro, sem quebrar por dentro: a
                                // linha quebra entre os itens, e cada um fica
                                // centralizado na altura (quebrando por dentro,
                                // o egui encosta o texto no topo da linha)
                                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                info_row(ui, state, info, true);
                                for err in
                                    [state.error.as_deref(), extra_error].into_iter().flatten()
                                {
                                    ui.label(RichText::new(err).color(ERROR_RED));
                                }
                            });
                        },
                        |ui| {
                            if !state.has_folder() {
                                return;
                            }
                            let (sel, del) = state.counts();
                            ui.label(
                                RichText::new(format!(
                                    "★ {} selecionados · ✕ {} p/ excluir",
                                    sel, del
                                ))
                                .size(14.0)
                                .color(NOTE_COLOR),
                            );
                        },
                    );

                    // Linha 2: atalhos | Selecionar, Excluir e tags
                    // (em janelas estreitas os atalhos quebram em mais linhas)
                    egui::Sides::new().shrink_left().wrap().show(
                        ui,
                        |ui| {
                            shortcuts(ui, !state.video_names().is_empty());
                        },
                        |ui| {
                            // Sem vídeo na tela, não há o que marcar
                            if state.current_name().is_none() {
                                return;
                            }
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
                                    "x",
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
    note_bottom_bar(ctx, shown.response.rect);
    actions
}

#[derive(Clone, Copy)]
pub(super) enum Indicator {
    Selected,
    Dimmed,
    Slow,
    Counter,
}

/// Modo "só indicadores" do H (e o Shift no "só vídeo"): indicadores
/// compactos no canto inferior direito. Os ícones são
/// desenhados com formas (não dependem de fontes de emoji do sistema).
/// Onde a largura dos indicadores (canto de baixo à direita) fica guardada
/// no quadro, para a linha de informações do Shift não passar por cima deles.
/// (Uma por janela: a principal e cada projeção têm os seus.)
fn indicators_width_id(ctx: &egui::Context) -> egui::Id {
    egui::Id::unique(("indicadores-largura", ctx.viewport_id()))
}

pub fn draw_indicators(ctx: &egui::Context, screen: Rect, state: &AppState) {
    let icons = indicator_icons(&state.current_mark());
    // O id fora do data_mut: calcular dentro (ctx.viewport_id()) trava o
    // contexto, que o data_mut já está segurando
    let width_id = indicators_width_id(ctx);
    ctx.data_mut(|d| d.insert_temp(width_id, 0.0f32));
    if icons.is_empty() {
        return;
    }
    let shown = egui::Area::new(egui::Id::unique("indicadores"))
        .pivot(Align2::RIGHT_BOTTOM)
        .fixed_pos(screen.right_bottom() + Vec2::new(-20.0, -20.0))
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
    let width = shown.response.rect.width();
    ctx.data_mut(|d| d.insert_temp(width_id, width));
    note_bottom_bar(ctx, shown.response.rect);
}

pub(super) fn indicator_width(icon: Indicator) -> f32 {
    if matches!(icon, Indicator::Slow) {
        46.0
    } else {
        30.0
    }
}

/// Ícones das marcações de um vídeo, na ordem em que aparecem.
pub(super) fn indicator_icons(mark: &crate::curation::Mark) -> Vec<Indicator> {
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

pub(super) fn paint_indicator(painter: &egui::Painter, rect: Rect, icon: Indicator) {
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
pub(super) fn paint_turtle(painter: &egui::Painter, c: Pos2, color: Color32) {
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
pub(super) fn paint_crescent(painter: &egui::Painter, c: Pos2, r1: f32, color: Color32) {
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

/// Aviso rápido no topo da janela (ex.: efeito da letra trocado pelas setas).
/// Diagnóstico das telas (Ctrl+M): no lugar do vídeo e da letra, a identificação desta
/// tela (monitor, resolução e proporção) e, para comparar, os dados do vídeo
/// atual em relação a ela (com os mesmos selos laranja da barra). Desenhado
/// direto no painter, centralizado, sem quebrar linhas.
/// O contador da barra: "5 / 102" (com filtro, a posição dentro dele).
fn counter_label(state: &AppState) -> String {
    let (pos, total) = state.position();
    if total == 0 {
        "0 / 0".to_string()
    } else if !state.current_visible() {
        // O vídeo atual saiu do filtro (ex.: acabou de ser marcado)
        format!("– / {}", total)
    } else {
        format!("{} / {}", pos + 1, total)
    }
}

/// O vídeo atual no diagnóstico das telas: o contador ("5 / 102") e o nome.
pub fn identify_file(state: &AppState) -> Option<(String, String)> {
    let name = state.current_name()?;
    Some((counter_label(state), name.to_string()))
}

/// `simulated`: `info.screen` é a tela simulada (janela de monitores), e
/// não o monitor: a resolução dela sai em amarelo.
pub fn draw_identify(
    ui: &mut egui::Ui,
    title: &str,
    info: &VideoInfo,
    simulated: bool,
    file: Option<(&str, &str)>,
) {
    let rect = ui.max_rect();
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, Color32::BLACK);
    // Proporcional à tela, para ser legível de longe também no projetor; e
    // reduzido se não couber na largura (monitor em pé)
    let big = (rect.height() / 8.0).clamp(36.0, 160.0);
    let (natural, _) = identify_lines(painter, title, info, simulated, big);
    let big = (big * (rect.width() * 0.9 / natural).min(1.0)).max(12.0);
    let (_, (title, screen_line, video_line)) =
        identify_lines(painter, title, info, simulated, big);
    let small = big * 0.35;
    let gray = NOTE_COLOR;
    let has_video = video_line.len() > 1;

    // O mesmo espaço entre as três linhas
    let spacing = big * 0.22;
    let title_h = title.size().y;
    let total_h = title_h
        + spacing
        + line_height(&screen_line, big)
        + if has_video {
            spacing + line_height(&video_line, small)
        } else {
            0.0
        };
    let mut y = rect.center().y - total_h / 2.0;
    let cx = rect.center().x;
    painter.galley(Pos2::new(cx - title.size().x / 2.0, y), title, gray);
    y += title_h + spacing;
    y += draw_line(painter, cx, y, &screen_line, big);
    if has_video {
        draw_line(painter, cx, y + spacing, &video_line, small);
    }
    // No canto de baixo à esquerda, como na barra: qual vídeo é (o contador
    // no selo azul e o nome do arquivo), fora do bloco do centro
    if let Some((counter, name)) = file {
        let size = (rect.height() / 50.0).clamp(14.0, 28.0);
        let pad = Vec2::new(size * 0.6, size * 0.25);
        let counter = painter.layout_no_wrap(
            counter.to_string(),
            FontId::proportional(size),
            Color32::WHITE,
        );
        let name = painter.layout_no_wrap(name.to_string(), FontId::proportional(size), gray);
        let margin = size * 1.2;
        let chip = Rect::from_min_size(
            Pos2::new(
                rect.left() + margin,
                rect.bottom() - margin - counter.size().y - pad.y * 2.0,
            ),
            counter.size() + pad * 2.0,
        );
        painter.rect_filled(chip, size * 0.35, BLUE);
        painter.galley(chip.min + pad, counter, Color32::WHITE);
        let name_pos = Pos2::new(
            chip.right() + size * 0.6,
            chip.center().y - name.size().y / 2.0,
        );
        painter.galley(name_pos, name, gray);
    }
}

type IdentifyLines = (std::sync::Arc<egui::Galley>, Vec<Piece>, Vec<Piece>);

/// As três linhas do diagnóstico com a letra grande em `big`, e a largura da
/// mais larga delas.
fn identify_lines(
    painter: &egui::Painter,
    title: &str,
    info: &VideoInfo,
    simulated: bool,
    big: f32,
) -> (f32, IdentifyLines) {
    // A tela simulada em amarelo, para não passar pelo monitor de verdade
    let screen_color = if simulated { YELLOW } else { Color32::WHITE };
    let small = big * 0.35;
    let gray = NOTE_COLOR;
    let galley = |text: String, size: f32, color: Color32| {
        painter.layout_no_wrap(text, FontId::proportional(size), color)
    };

    let title = galley(title.to_string(), small, gray);
    // Tela: "1920×1200 [16:10]", a proporção numa caixa contornada
    let screen_line = match info.screen {
        Some((w, h)) => vec![
            Piece::plain(galley(format!("{w}×{h}"), big, screen_color)),
            Piece::boxed(
                galley(crate::aspect::label(w, h), big, screen_color),
                Chip::Outline(screen_color),
            ),
        ],
        None => vec![Piece::plain(galley(
            "Resolução desconhecida".into(),
            big,
            Color32::WHITE,
        ))],
    };
    // Vídeo: "Vídeo: [1920×1080] [16:9]", em selo laranja o que não casa
    let mut video_line = vec![Piece::plain(galley("Vídeo:".into(), small, gray))];
    for (text, alert) in info.parts(1.0).into_iter().take(2) {
        video_line.push(if alert != Alert::None {
            Piece::boxed(galley(text, small, Color32::BLACK), Chip::Warning)
        } else {
            Piece::plain(galley(text, small, gray))
        });
    }
    let width = title
        .size()
        .x
        .max(line_width(&screen_line, big))
        .max(line_width(&video_line, small));
    (width, (title, screen_line, video_line))
}

/// Moldura de um pedaço da linha do diagnóstico.
#[derive(Clone, Copy, PartialEq)]
enum Chip {
    None,
    /// Selo laranja preenchido: não casa com a tela.
    Warning,
    /// Caixa contornada: a proporção da tela (em branco; na tela simulada,
    /// em amarelo).
    Outline(Color32),
}

struct Piece {
    galley: std::sync::Arc<egui::Galley>,
    chip: Chip,
}

impl Piece {
    fn plain(galley: std::sync::Arc<egui::Galley>) -> Self {
        Piece {
            galley,
            chip: Chip::None,
        }
    }
    fn boxed(galley: std::sync::Arc<egui::Galley>, chip: Chip) -> Self {
        Piece { galley, chip }
    }
}

/// Folga interna das caixas, proporcional ao tamanho da letra.
fn chip_pad(size: f32) -> Vec2 {
    Vec2::new(size * 0.35, size * 0.08)
}

fn piece_width(p: &Piece, size: f32) -> f32 {
    p.galley.size().x
        + if p.chip == Chip::None {
            0.0
        } else {
            chip_pad(size).x * 2.0
        }
}

fn line_height(line: &[Piece], size: f32) -> f32 {
    let text = line.iter().map(|p| p.galley.size().y).fold(0.0, f32::max);
    if line.iter().any(|p| p.chip != Chip::None) {
        text + chip_pad(size).y * 2.0
    } else {
        text
    }
}

/// Largura da linha, com os espaços entre os pedaços.
fn line_width(line: &[Piece], size: f32) -> f32 {
    line.iter().map(|p| piece_width(p, size)).sum::<f32>()
        + size * 0.4 * line.len().saturating_sub(1) as f32
}

/// Desenha a linha centralizada em `cx`, a partir de `y`; devolve a altura.
fn draw_line(painter: &egui::Painter, cx: f32, y: f32, line: &[Piece], size: f32) -> f32 {
    let gap = size * 0.4;
    let width = line_width(line, size);
    let height = line_height(line, size);
    let pad = chip_pad(size);
    let radius = CornerRadius::same((size * 0.2).clamp(4.0, 24.0) as u8);
    let mut x = cx - width / 2.0;
    for p in line {
        let w = piece_width(p, size);
        let text_y = y + (height - p.galley.size().y) / 2.0;
        let chip = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, height));
        let text_x = match p.chip {
            Chip::None => x,
            Chip::Warning => {
                painter.rect_filled(chip, radius, ORANGE);
                x + pad.x
            }
            Chip::Outline(color) => {
                let stroke = Stroke::new((size * 0.04).max(1.5), color);
                painter.rect_stroke(chip, radius, stroke, egui::StrokeKind::Inside);
                x + pad.x
            }
        };
        painter.galley(Pos2::new(text_x, text_y), p.galley.clone(), Color32::WHITE);
        x += w + gap;
    }
    height
}

/// Onde fica, nesta janela, o topo do que está desenhado embaixo neste
/// quadro (a barra, a linha do Shift, os indicadores, a barra da galeria).
fn bottom_bar_id(ctx: &egui::Context) -> egui::Id {
    egui::Id::unique(("topo-da-barra", ctx.viewport_id()))
}

/// Começo de um quadro: nada desenhado embaixo ainda.
pub(super) fn reset_bottom_bar(ctx: &egui::Context) {
    // O id antes do data_mut: ler o contexto lá dentro trava (o egui já está
    // com ele travado)
    let id = bottom_bar_id(ctx);
    ctx.data_mut(|d| d.remove::<f32>(id));
}

/// Anota uma área desenhada embaixo (para o menu de teclas ficar acima dela).
pub(super) fn note_bottom_bar(ctx: &egui::Context, rect: Rect) {
    let id = bottom_bar_id(ctx);
    ctx.data_mut(|d| {
        let top = d
            .get_temp::<f32>(id)
            .map_or(rect.top(), |t| t.min(rect.top()));
        d.insert_temp(id, top);
    });
}

/// Borda preta em volta das barras, para separá-las de um vídeo com as mesmas
/// cores (ciano, amarelo ou branco fortes).
const BAR_BORDER: f32 = 2.0;

/// Fim do vídeo na barra do modo emenda (o começo fica em amarelo).
const SEAM_CYAN: Color32 = Color32::from_rgb(0x22, 0xd3, 0xee);

/// Barra de progresso fina (p) na borda de baixo do vídeo, sempre no mesmo
/// lugar (por cima da barra de informações, se houver). No modo emenda (j),
/// uma barra também no alto (para quem está olhando a metade de cima), ciano
/// no fim do vídeo e amarela no começo, com um traço no meio marcando a volta
/// do loop, e um aviso.
pub(super) fn draw_progress(ctx: &egui::Context, rect: Rect, progress: Progress) {
    // Grossa o bastante para ser vista de canto de olho
    let height = 7.0;
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("barra-de-progresso"),
    ));
    // A borda preta fica do lado do vídeo (do outro, sai da tela)
    let bottom = Rect::from_min_max(
        Pos2::new(rect.left(), rect.bottom() - height),
        rect.right_bottom(),
    );
    if !progress.seam {
        let mut done = bottom;
        done.set_right(bottom.left() + bottom.width() * progress.fraction);
        painter.rect_filled(bottom.expand(BAR_BORDER), 0.0, Color32::BLACK);
        painter.rect_filled(bottom, 0.0, Color32::from_black_alpha(140));
        painter.rect_filled(done, 0.0, Color32::from_white_alpha(200));
        return;
    }
    let top = Rect::from_min_max(
        rect.left_top(),
        Pos2::new(rect.right(), rect.top() + height),
    );
    for track in [top, bottom] {
        draw_seam_track(&painter, track, progress.fraction);
    }
    let font = FontId::proportional(14.0);
    let label = "Emenda do loop · j toca de novo · Esc sai";
    let galley = painter.layout_no_wrap(label.into(), font, Color32::WHITE);
    let top_left = Pos2::new(rect.center().x - galley.size().x / 2.0, top.bottom() + 14.0);
    let text = Rect::from_min_size(top_left, galley.size());
    painter.rect_filled(text.expand(4.0), 4.0, Color32::from_black_alpha(170));
    painter.galley(text.min, galley, Color32::WHITE);
}

/// Uma barra do modo emenda: fim do vídeo em ciano, começo em amarelo. A
/// troca de cor na emenda chama a atenção mesmo sem olhar para a barra.
fn draw_seam_track(painter: &egui::Painter, track: Rect, fraction: f32) {
    let x_at = |f: f32| track.left() + track.width() * f;
    let span = |from: f32, to: f32| {
        Rect::from_min_max(
            Pos2::new(x_at(from), track.top()),
            Pos2::new(x_at(to), track.bottom()),
        )
    };
    painter.rect_filled(track.expand(BAR_BORDER), 0.0, Color32::BLACK);
    painter.rect_filled(track, 0.0, Color32::from_black_alpha(140));
    painter.rect_filled(span(0.0, 0.5), 0.0, SEAM_CYAN.gamma_multiply(0.25));
    painter.rect_filled(span(0.5, 1.0), 0.0, YELLOW.gamma_multiply(0.25));
    painter.rect_filled(span(0.0, fraction.min(0.5)), 0.0, SEAM_CYAN);
    if fraction > 0.5 {
        painter.rect_filled(span(0.5, fraction), 0.0, YELLOW);
    }
    let x = track.center().x;
    painter.line_segment(
        [Pos2::new(x, track.top()), Pos2::new(x, track.bottom())],
        Stroke::new(2.0, Color32::WHITE),
    );
}

/// A área da janela acima do que está desenhado embaixo (a barra, os
/// indicadores...): é nela que as janelas ficam centralizadas, para não
/// ficarem por cima da barra.
pub(super) fn free_rect(ctx: &egui::Context) -> Rect {
    let mut screen = ctx.content_rect();
    let id = bottom_bar_id(ctx);
    if let Some(top) = ctx.data(|d| d.get_temp::<f32>(id)) {
        screen.max.y = top.clamp(screen.top() + 200.0, screen.bottom());
    }
    screen
}

/// Deslocamento, a partir do centro da janela, que leva ao centro da área
/// livre (para `Window::anchor(CENTER_CENTER, ..)`).
pub(super) fn free_center_offset(ctx: &egui::Context) -> Vec2 {
    free_rect(ctx).center() - ctx.content_rect().center()
}

/// Quadro do menu de teclas (estilo which-key.nvim): centralizado, logo
/// acima do que estiver desenhado embaixo (a barra, por exemplo). Mostra as
/// opções do menu aberto, ou o intervalo sendo digitado.
pub fn draw_menu(ctx: &egui::Context, menu: &Menu, timer: bool, interval: f64) {
    let interval = format!("{} s", fmt_number(interval));
    let screen = ctx.content_rect();
    let id = bottom_bar_id(ctx);
    let above = ctx
        .data(|d| d.get_temp::<f32>(id))
        .map_or(20.0, |top| screen.bottom() - top + 12.0);
    egui::Area::new(egui::Id::unique("menu-teclas"))
        .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -above))
        .order(egui::Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(15, 15, 15, 235))
                .stroke(Stroke::new(1.0, BORDER_GRAY))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(18, 12))
                .show(ui, |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    let gray = NOTE_COLOR;
                    match menu {
                        Menu::None => {}
                        Menu::Text => {
                            ui.label(
                                RichText::new("t  Texto da letra")
                                    .size(16.0)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                            ui.add_space(6.0);
                            let timer_label = if timer {
                                "Desligar o temporizador"
                            } else {
                                "Ligar o temporizador"
                            };
                            let set_interval = format!("Intervalo dos slides (agora {interval})");
                            let items: [(&str, &str); 6] = [
                                ("e", "Editar o texto"),
                                ("f", "Fonte"),
                                ("n", "Próximo slide"),
                                ("p", "Slide anterior"),
                                ("t", timer_label),
                                ("i", &set_interval),
                            ];
                            egui::Grid::new("menu-itens")
                                .num_columns(2)
                                .spacing(Vec2::new(12.0, 6.0))
                                .show(ui, |ui| {
                                    for (key, label) in items {
                                        let mut job = LayoutJob::default();
                                        kbd_job(&mut job, key);
                                        ui.label(job);
                                        ui.label(RichText::new(label).size(15.0).color(Color32::WHITE));
                                        ui.end_row();
                                    }
                                });
                            ui.add_space(6.0);
                            ui.label(RichText::new("Esc cancela").size(12.0).color(gray));
                        }
                        Menu::Search(field) => {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Buscar pelo nome:")
                                        .size(16.0)
                                        .color(Color32::WHITE),
                                );
                                field_widget(ui, field, "");
                            });
                            ui.label(
                                RichText::new(
                                    "Parte do nome, sem ligar para maiúsculas e acentos · \
                                     Enter mantém a busca · Esc volta ao que estava",
                                )
                                .size(12.0)
                                .color(gray),
                            );
                        }
                        Menu::Interval(field) => {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Intervalo dos slides:")
                                        .size(16.0)
                                        .color(Color32::WHITE),
                                );
                                field_widget(ui, field, " s");
                            });
                            ui.label(
                                RichText::new(format!(
                                    "Agora: {interval} · Enter confirma e liga o temporizador · Esc cancela"
                                ))
                                .size(12.0)
                                .color(gray),
                            );
                        }
                    }
                });
        });
}

/// Um campo do menu de baixo como uma caixa de texto: o valor atual
/// selecionado (um bloco amarelo piscando) até digitar ou mover o cursor;
/// depois, um cursor fino piscando onde ele estiver. `suffix`: a unidade
/// depois do campo (" s" no intervalo).
fn field_widget(ui: &mut egui::Ui, field: &TextField, suffix: &str) {
    const BLINK: f64 = 0.53; // segundos aceso / apagado, como nos sistemas
    let time = ui.input(|i| i.time);
    let lit = ((time / BLINK) as u64).is_multiple_of(2);
    // Acorda na próxima troca do cursor
    let left = BLINK - time % BLINK;
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs_f64(left));
    let font = FontId::proportional(16.0);
    let mut job = LayoutJob::default();
    let mut add = |text: &str, color: Color32, background: Color32| {
        job.append(
            text,
            0.0,
            TextFormat {
                font_id: font.clone(),
                color,
                background,
                ..Default::default()
            },
        );
    };
    let none = Color32::TRANSPARENT;
    // Selecionado, o próprio bloco pisca (como um cursor de bloco)
    let (fg, bg) = if field.selected && lit {
        (Color32::BLACK, YELLOW)
    } else {
        (YELLOW, none)
    };
    add(&field.text, fg, bg);
    add(suffix, YELLOW, none);
    let galley = ui.painter().layout_job(job);
    // Um pouco de folga à direita, para o cursor no fim do texto
    let size = galley.size() + Vec2::new(3.0, 0.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    // O cursor é uma linha por cima, sem largura própria: uma letra "▏"
    // ocupava espaço e parecia um espaço a mais no meio do texto
    if !field.selected && lit {
        let at = galley.pos_from_cursor(egui::text::CCursor::new(field.cursor));
        let x = rect.left() + at.left() + 0.5;
        ui.painter().line_segment(
            [
                egui::pos2(x, rect.top() + at.top() + 1.0),
                egui::pos2(x, rect.top() + at.bottom() - 1.0),
            ],
            Stroke::new(2.0, YELLOW),
        );
    }
    ui.painter().galley(rect.left_top(), galley, YELLOW);
}

/// Trabalho em andamento (ex.: compressão), no canto de cima à direita.
pub fn draw_status(ctx: &egui::Context, text: &str) {
    egui::Area::new(egui::Id::unique("status"))
        .anchor(Align2::RIGHT_TOP, Vec2::new(-16.0, 16.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_black_alpha(200))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(text).size(16.0).color(Color32::WHITE))
                            .wrap_mode(egui::TextWrapMode::Extend),
                    );
                });
        });
}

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

pub fn fmt_number(x: f64) -> String {
    if (x - x.round()).abs() < 0.005 {
        format!("{}", x.round() as i64)
    } else {
        format!("{:.2}", x)
            .trim_end_matches('0')
            .trim_end_matches('.')
            .replace('.', ",")
    }
}

/// Taxas que o YouTube recomenda para receber vídeos (SDR), em Mbps, por
/// linhas (o lado menor do vídeo): (linhas, até 30 fps, de 48 a 60 fps).
/// Do 4K e do 8K, o maior valor da faixa. Fonte: "Configurações
/// recomendadas de codificação de envio do YouTube",
/// <https://support.google.com/youtube/answer/1722171?hl=pt-BR#zippy=%2Ctaxa-de-bits>.
pub const YOUTUBE_MBPS: &[(f64, f64, f64)] = &[
    (360.0, 1.0, 1.5),
    (480.0, 2.5, 4.0),
    (720.0, 5.0, 7.5),
    (1080.0, 8.0, 12.0),
    (1440.0, 16.0, 24.0),
    (2160.0, 45.0, 68.0),
    (4320.0, 160.0, 240.0),
];

/// Taxa de bits acima da qual o vídeo é pesado demais para a resolução e o
/// fps dele: a que o YouTube recomenda para recebê-lo (com qualidade de
/// sobra, já que ele ainda vai recomprimir). Entre duas linhas da tabela, e
/// entre 30 e 48 fps, um valor intermediário. Vídeo em pé conta pelo lado
/// menor, como o deitado.
pub fn heavy_limit_mbps(w: i32, h: i32, fps: f64) -> f64 {
    let lines = w.min(h) as f64;
    let at = |i: usize| {
        let (_, std, high) = YOUTUBE_MBPS[i];
        let t = ((fps - 30.0) / (48.0 - 30.0)).clamp(0.0, 1.0);
        std + t * (high - std)
    };
    let last = YOUTUBE_MBPS.len() - 1;
    match YOUTUBE_MBPS.iter().position(|(l, _, _)| lines <= *l) {
        Some(0) => at(0),
        None => at(last),
        Some(i) => {
            let (l0, l1) = (YOUTUBE_MBPS[i - 1].0, YOUTUBE_MBPS[i].0);
            let t = (lines - l0) / (l1 - l0);
            at(i - 1) + t * (at(i) - at(i - 1))
        }
    }
}

/// Destaque de uma parte dos dados do vídeo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Alert {
    None,
    /// Selo laranja: resolução ou proporção que não casam com a tela.
    Warn,
    /// Selo vermelho: taxa de bits acima de [`heavy_limit_mbps`].
    Heavy,
    /// Selo roxo: corte na volta do loop (ver `loopcut.rs`).
    Cut,
    /// Selo vermelho: o vídeo tem som (no culto, tocaria junto com a banda).
    Audio,
}

/// O que é cada parte da linha de dados do vídeo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Resolution,
    Aspect,
    Duration,
    Fps,
    Size,
    Bitrate,
    Cut,
    Audio,
}

impl Field {
    /// Dica ao passar o mouse (a linha não tem rótulos: a unidade de cada
    /// número já diz o que ele é).
    pub fn hint(self) -> &'static str {
        match self {
            Field::Resolution => "Resolução do vídeo",
            Field::Aspect => "Proporção do vídeo",
            Field::Duration => "Duração",
            Field::Fps => "Quadros por segundo",
            Field::Size => "Tamanho do arquivo",
            Field::Bitrate => "Taxa de bits: quanto do arquivo se gasta por segundo de vídeo",
            Field::Cut => "A volta do loop tem um corte visível (j toca a emenda)",
            Field::Audio => "O vídeo tem som: Shift+S grava uma cópia sem som",
        }
    }

    /// Grupo por assunto: entre grupos, um espaço maior.
    fn group(self) -> u8 {
        match self {
            Field::Resolution | Field::Aspect => 0,
            Field::Duration | Field::Fps => 1,
            Field::Size | Field::Bitrate => 2,
            Field::Cut => 3,
            Field::Audio => 4,
        }
    }
}

/// Uma parte da linha de dados do vídeo.
#[derive(Clone, PartialEq, Debug)]
pub struct InfoField {
    pub kind: Field,
    pub text: String,
    pub alert: Alert,
}

/// Dados do vídeo atual mostrados ao lado do nome. O que ainda não se sabe
/// (o mpv não abriu o vídeo, ou na galeria) fica de fora.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct VideoInfo {
    /// Largura × altura como o vídeo aparece (já com rotação e aspecto).
    pub size: Option<(i32, i32)>,
    /// Largura × altura da tela onde o vídeo é exibido (o projetor, quando
    /// projetando), em pixels físicos.
    pub screen: Option<(i32, i32)>,
    /// A tela simulada (janela de monitores), se ligada: os selos comparam
    /// com ela.
    pub simulated: Option<(i32, i32)>,
    /// Projetando com a tela simulada: se ela está no tamanho real (r) ou
    /// ampliada, o maior possível.
    pub simulated_exact: Option<bool>,
    /// Tamanho do arquivo, em bytes.
    pub bytes: Option<u64>,
    /// Duração, em segundos.
    pub duration: Option<f64>,
    pub fps: Option<f64>,
    /// Nível do alerta de taxa de bits (nas configurações).
    pub bitrate_alert: crate::settings::BitrateAlert,
    /// Corte na volta do loop (a razão medida), se passou do limite.
    pub loop_cut: Option<f32>,
    /// O arquivo tem som (None: ainda não se sabe).
    pub audio: Option<bool>,
}

impl VideoInfo {
    /// "1920×1080 · 16:9 · 15 s · 30 fps · 12,3 MB · 6,5 Mbps".
    #[cfg(test)]
    pub fn label(&self, speed: f64) -> String {
        let parts: Vec<_> = self.parts(speed).into_iter().map(|(t, _)| t).collect();
        parts.join(" · ")
    }

    /// As partes da linha (texto e destaque), na ordem em que aparecem.
    pub fn parts(&self, speed: f64) -> Vec<(String, Alert)> {
        self.fields(speed)
            .into_iter()
            .map(|f| (f.text, f.alert))
            .collect()
    }

    /// As partes da linha com o que cada uma é. A ordem agrupa por assunto:
    /// a imagem (resolução, proporção), o tempo (duração, fps) e o peso do
    /// arquivo (tamanho, taxa de bits), para a taxa de bits em vermelho ficar
    /// ao lado do tamanho que ela explica.
    pub fn fields(&self, speed: f64) -> Vec<InfoField> {
        let warn = |w: bool| if w { Alert::Warn } else { Alert::None };
        let mut fields = Vec::new();
        let mut push = |kind, text, alert| fields.push(InfoField { kind, text, alert });
        if let Some((w, h)) = self.size {
            push(
                Field::Resolution,
                format!("{w}×{h}"),
                warn(self.smaller_than_screen()),
            );
            push(
                Field::Aspect,
                crate::aspect::label(w, h),
                warn(self.aspect_differs()),
            );
        }
        if let Some(secs) = self.duration {
            push(Field::Duration, duration_label(secs), Alert::None);
        }
        if let Some(fps) = self.fps {
            push(Field::Fps, fps_label(fps, speed), Alert::None);
        }
        if let Some(bytes) = self.bytes {
            push(Field::Size, size_label(bytes), Alert::None);
        }
        if let Some(mbps) = self.mbps() {
            let alert = if self.heavy().is_some() {
                Alert::Heavy
            } else {
                Alert::None
            };
            push(Field::Bitrate, mbps_label(mbps), alert);
        }
        if self.loop_cut.is_some() {
            push(Field::Cut, "corte no loop".to_string(), Alert::Cut);
        }
        if self.audio == Some(true) {
            push(Field::Audio, "com som".to_string(), Alert::Audio);
        }
        fields
    }

    /// Taxa de bits média, em megabits por segundo: o tamanho do arquivo
    /// dividido pela duração (inclui o som, se houver).
    pub fn mbps(&self) -> Option<f64> {
        match (self.bytes, self.duration) {
            (Some(bytes), Some(secs)) if secs > 0.0 => Some(bytes as f64 * 8.0 / secs / 1e6),
            _ => None,
        }
    }

    /// A taxa de bits, se passa do limite para a resolução e o fps do vídeo
    /// ([`heavy_limit_mbps`], vezes o fator do nível do alerta). Sem saber a
    /// resolução, ou com o alerta desligado, nada; sem o fps, conta como 30.
    pub fn heavy(&self) -> Option<f64> {
        let factor = self.bitrate_alert.factor()?;
        let mbps = self.mbps()?;
        let (w, h) = self.size?;
        let limit = heavy_limit_mbps(w, h, self.fps.unwrap_or(30.0)) * factor;
        (mbps > limit).then_some(mbps)
    }

    /// A proporção do vídeo é outra que a da tela (ver [`crate::aspect::differs`]).
    pub fn aspect_differs(&self) -> bool {
        match (self.size, self.simulated.or(self.screen)) {
            (Some(video), Some(screen)) => crate::aspect::differs(video, screen),
            _ => false,
        }
    }

    /// O vídeo é menor que a tela em alguma das medidas (1920×1080 numa tela
    /// 1920×1200 também): para preenchê-la, precisa ser ampliado.
    pub fn smaller_than_screen(&self) -> bool {
        match (self.size, self.simulated.or(self.screen)) {
            (Some((w, h)), Some((sw, sh))) => w < sw || h < sh,
            _ => false,
        }
    }
}

/// Duração: "15 s" até um minuto, depois "1:05" e "1:02:03".
pub fn duration_label(secs: f64) -> String {
    let total = secs.round().max(1.0) as u64;
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    if total < 60 {
        format!("{s} s")
    } else if h == 0 {
        format!("{m}:{s:02}")
    } else {
        format!("{h}:{m:02}:{s:02}")
    }
}

/// Tamanho do arquivo como o Windows mostra (1 MB = 1024 × 1024 bytes):
/// "850 KB", "4,2 MB", "123 MB", "1,5 GB".
pub fn size_label(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    let (value, unit) = if b >= GB {
        (b / GB, "GB")
    } else if b >= MB {
        (b / MB, "MB")
    } else {
        (b / KB, "KB")
    };
    // Uma casa decimal só abaixo de 10 (como "4,2 MB"); acima, número inteiro
    let value = if value < 10.0 {
        (value * 10.0).round() / 10.0
    } else {
        value.round()
    };
    format!("{} {}", fmt_number(value), unit)
}

/// Taxa de bits: "6,5 Mbps" abaixo de 10, depois "15 Mbps".
pub fn mbps_label(mbps: f64) -> String {
    let value = if mbps < 10.0 {
        (mbps * 10.0).round() / 10.0
    } else {
        mbps.round()
    };
    format!("{} Mbps", fmt_number(value))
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
    fn rotulo_de_duracao() {
        assert_eq!(duration_label(0.4), "1 s");
        assert_eq!(duration_label(10.0), "10 s");
        assert_eq!(duration_label(14.6), "15 s");
        assert_eq!(duration_label(59.4), "59 s");
        assert_eq!(duration_label(60.0), "1:00");
        assert_eq!(duration_label(65.0), "1:05");
        assert_eq!(duration_label(3723.0), "1:02:03");
    }

    #[test]
    fn rotulo_de_tamanho() {
        assert_eq!(size_label(500 * 1024), "500 KB");
        assert_eq!(size_label(4_404_019), "4,2 MB");
        assert_eq!(size_label(123 * 1024 * 1024), "123 MB");
        assert_eq!(size_label(1_610_612_736), "1,5 GB");
    }

    #[test]
    fn linha_de_dados_do_video() {
        let info = VideoInfo {
            size: Some((1920, 1080)),
            bytes: Some(12 * 1024 * 1024),
            fps: Some(30.0),
            duration: Some(15.0),
            ..Default::default()
        };
        assert_eq!(
            info.label(1.0),
            "1920×1080 · 16:9 · 15 s · 30 fps · 12 MB · 6,7 Mbps"
        );
        let gallery = VideoInfo {
            bytes: Some(12 * 1024 * 1024),
            ..Default::default()
        };
        assert_eq!(gallery.label(1.0), "12 MB");
        assert_eq!(VideoInfo::default().label(1.0), "");
    }

    #[test]
    fn alertas_de_proporcao_e_resolucao() {
        let on_fhd = |w, h| VideoInfo {
            size: Some((w, h)),
            screen: Some((1920, 1080)),
            ..Default::default()
        };
        let warns =
            |i: VideoInfo| -> (bool, bool) { (i.smaller_than_screen(), i.aspect_differs()) };
        assert_eq!(warns(on_fhd(1920, 1080)), (false, false));
        assert_eq!(warns(on_fhd(3840, 2160)), (false, false));
        assert_eq!(warns(on_fhd(854, 480)), (true, false));
        assert_eq!(warns(on_fhd(1280, 720)), (true, false));
        assert_eq!(warns(on_fhd(960, 720)), (true, true));
        // Basta uma medida menor
        assert_eq!(warns(on_fhd(1440, 1080)), (true, true));
        let on_wuxga = VideoInfo {
            size: Some((1920, 1080)),
            screen: Some((1920, 1200)),
            ..Default::default()
        };
        assert_eq!(warns(on_wuxga), (true, true));
        assert_eq!(warns(on_fhd(5760, 1080)), (false, true));
        // Os dois são "21:9", mesmo com números um pouco diferentes
        let on_ultrawide = VideoInfo {
            size: Some((2560, 1080)),
            screen: Some((3440, 1440)),
            ..Default::default()
        };
        assert_eq!(warns(on_ultrawide), (true, false));
        // Simulando a tela da igreja (1280×800) num monitor ultrawide
        let simulated = VideoInfo {
            size: Some((1920, 1080)),
            screen: Some((3440, 1440)),
            simulated: Some((1280, 800)),
            ..Default::default()
        };
        assert_eq!(warns(simulated), (false, true));
        let simulated = VideoInfo {
            size: Some((1280, 720)),
            screen: Some((3440, 1440)),
            simulated: Some((1280, 800)),
            ..Default::default()
        };
        assert_eq!(warns(simulated), (true, true));
        // Sem saber a tela, nada de alerta
        let unknown = VideoInfo {
            size: Some((640, 480)),
            ..Default::default()
        };
        assert_eq!(warns(unknown), (false, false));
        let parts = on_fhd(960, 720).parts(1.0);
        assert_eq!(
            parts,
            vec![("960×720".into(), Alert::Warn), ("4:3".into(), Alert::Warn)]
        );
    }

    #[test]
    fn taxa_de_bits() {
        // StoryLoop: 33,7 MB em 18,7 s, Full HD 30 fps (limite 8)
        let heavy = VideoInfo {
            size: Some((1920, 1080)),
            fps: Some(30.0),
            bytes: Some(35_306_985),
            duration: Some(18.7),
            ..Default::default()
        };
        assert_eq!(heavy.parts(1.0)[5], ("15 Mbps".into(), Alert::Heavy));
        let light = VideoInfo {
            bytes: Some(22_292_373),
            duration: Some(30.03),
            ..heavy
        };
        assert_eq!(light.parts(1.0)[5], ("5,9 Mbps".into(), Alert::None));
        // O mesmo peso em 4K é normal
        let uhd = VideoInfo {
            size: Some((3840, 2160)),
            ..heavy
        };
        assert_eq!(uhd.heavy(), None);
        // Sem a resolução, sem alerta
        let unknown = VideoInfo {
            size: None,
            ..heavy
        };
        assert_eq!(unknown.heavy(), None);
        // Folgado: só acima do dobro (16 Mbps); desligado, nunca
        use crate::settings::BitrateAlert;
        let relaxed = |bytes| VideoInfo {
            bytes: Some(bytes),
            bitrate_alert: BitrateAlert::Folgado,
            ..heavy
        };
        assert_eq!(relaxed(35_306_985).heavy(), None);
        assert!(relaxed(40_000_000).heavy().is_some());
        let off = VideoInfo {
            bytes: Some(400_000_000),
            bitrate_alert: BitrateAlert::Desligado,
            ..heavy
        };
        assert_eq!(off.heavy(), None);
        assert_eq!(mbps_label(0.84), "0,8 Mbps");
        // Sem a duração (galeria), sem taxa
        let gallery = VideoInfo {
            bytes: Some(1000),
            ..Default::default()
        };
        assert_eq!(gallery.mbps(), None);
    }

    #[test]
    fn limite_pela_tabela_do_youtube() {
        let near = |a: f64, b: f64| (a - b).abs() < 0.01;
        assert!(near(heavy_limit_mbps(1920, 1080, 30.0), 8.0));
        assert!(near(heavy_limit_mbps(1920, 1080, 29.97), 8.0));
        assert!(near(heavy_limit_mbps(1920, 1080, 60.0), 12.0));
        assert!(near(heavy_limit_mbps(1280, 720, 25.0), 5.0));
        assert!(near(heavy_limit_mbps(3840, 2160, 30.0), 45.0));
        // Em pé conta pelo lado menor
        assert!(near(heavy_limit_mbps(1080, 1920, 30.0), 8.0));
        // Entre 1080 e 1440 linhas, e entre 30 e 48 fps
        assert!(near(heavy_limit_mbps(2240, 1260, 30.0), 12.0));
        assert!(near(heavy_limit_mbps(1920, 1080, 39.0), 10.0));
        // Fora da tabela, as pontas
        assert!(near(heavy_limit_mbps(320, 240, 30.0), 1.0));
        assert!(near(heavy_limit_mbps(15360, 8640, 30.0), 160.0));
    }
}
