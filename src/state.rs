//! Estado e regras de negócio do curador, sem nenhuma dependência de interface.
//! A camada de UI (egui) só lê este estado e envia [`Action`]s.

use crate::colors::{Analysis, VideoColors};
use crate::curation::{self, Curation, Mark, Status};
use crate::filters::cycle;
use crate::style::{self, LyricsStyle};
use std::path::PathBuf;

pub use crate::curation::{TAG_CONTADOR, TAG_DEVAGAR, TAG_ESCURECER, TAG_LETRA_PRETA};
pub use crate::filters::{KindFilter, LoopFilter, RatingFilter};

/// Modos de exibição alternados pela tecla H.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DisplayMode {
    /// Barra completa com todas as informações.
    Full,
    /// Barra escondida; só os indicadores (favorito, escurecer, devagar,
    /// contador) no canto direito.
    Indicators,
    /// Só o vídeo (e a borda vermelha, se marcado para excluir).
    VideoOnly,
}

impl DisplayMode {
    pub fn next(self) -> Self {
        match self {
            DisplayMode::Full => DisplayMode::Indicators,
            DisplayMode::Indicators => DisplayMode::VideoOnly,
            DisplayMode::VideoOnly => DisplayMode::Full,
        }
    }
}

/// Ações disparadas por teclado ou botões (em qualquer janela).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Next,
    Prev,
    ToggleStatus(Status),
    /// Índice na lista de tags (botões do rodapé).
    ToggleTag(usize),
    /// Tag pelo nome (teclas E, D, C, B).
    ToggleTagNamed(&'static str),
    CycleDisplayMode,
    /// S: vídeo preenchendo a tela ↔ no tamanho original.
    ToggleFill,
    /// Liga/desliga a projeção nos monitores selecionados (F11).
    ToggleProjection,
    /// Fecha a projeção em todos os monitores.
    StopProjection,
    /// v: liga e desliga a tela simulada (a da janela de monitores).
    ToggleSimulation,
    /// r: na projeção com a tela simulada, troca entre o tamanho real dela
    /// (em pixels) e a mesma proporção, o maior possível.
    ToggleSimulatedSize,
    /// Esc: fecha a janela aberta, sai da galeria ou para a projeção (nunca
    /// fecha o app).
    Escape,
    /// Mostra/esconde a janela de escolha de monitores (M).
    ToggleMonitorPanel,
    /// Ctrl+M: liga/desliga o diagnóstico das telas (cada janela mostra o
    /// monitor dela, a resolução e a proporção no lugar do vídeo).
    ToggleIdentify,
    /// Teclas 1 a 9 com a janela de monitores aberta: liga/desliga o monitor
    /// de número n (contando de 1, como na janela).
    ToggleMonitor(usize),
    /// ↑ / ↓: próxima / anterior combinação de borda e sombra da letra.
    NextLyricsEffect,
    PrevLyricsEffect,
    /// Letra maior / menor (← → com a janela de fonte aberta).
    BiggerLyrics,
    SmallerLyrics,
    /// Mostra/esconde a janela de escolha da fonte da letra (t f).
    ToggleFontPanel,
    /// Mostra/esconde a janela de edição do texto da letra (t e).
    ToggleTextPanel,
    /// Próximo / anterior bloco (slide) do texto (t n / t p, PageDown /
    /// PageUp). Passar à mão desliga o temporizador.
    NextSlide,
    PrevSlide,
    /// Liga/desliga a troca automática dos slides (t t).
    ToggleSlideTimer,
    /// t: abre o menu de texto (estilo which-key: a próxima tecla escolhe).
    OpenTextMenu,
    /// Fecha o menu de teclas (escolhida a opção, Esc ou tecla de fora).
    CloseMenu,
    /// t i: digitar o intervalo dos slides no menu (números e vírgula,
    /// Backspace apaga, Enter confirma e liga o temporizador).
    StartIntervalInput,
    IntervalConfirm,
    /// Digitando num campo (intervalo ou busca): uma letra, apagar antes e
    /// depois do cursor, mover o cursor.
    FieldChar(char),
    FieldBackspace,
    FieldDelete,
    FieldCursor(CursorMove),
    /// ↑ / ↓ com a janela de fontes aberta: fonte anterior / próxima da lista.
    PrevFont,
    NextFont,
    /// f: abre/fecha a janela de filtros (avaliação, tipo e cor).
    ToggleFilterPanel,
    /// ↑ / ↓ com a janela de filtros aberta: grupo anterior / próximo da lista
    /// (que começa por "todas").
    PrevColorGroup,
    NextColorGroup,
    /// Shift+F: desliga todos os filtros (avaliação, tipo, emenda, cor e a
    /// busca pelo nome).
    ClearFilters,
    /// /: abre o campo da busca pelo nome.
    StartSearch,
    /// Digitando a busca: Enter (mantém) e Esc (volta à busca de antes).
    SearchConfirm,
    SearchCancel,
    /// a (com a janela de filtros aberta): próximo filtro de avaliação (todos → favoritos → excluídos → não
    /// avaliados).
    CycleRatingFilter,
    /// t (com a janela de filtros aberta): próximo filtro de tipo (todos →
    /// fundos → contadores).
    CycleKindFilter,
    /// l (com a janela de filtros aberta): próximo filtro de emenda (todos →
    /// com corte → sem corte).
    CycleLoopFilter,
    /// Cliques na janela de filtros.
    SetRatingFilter(RatingFilter),
    SetKindFilter(KindFilter),
    SetLoopFilter(LoopFilter),
    /// Ctrl+O: escolher outra pasta de vídeos.
    ChangeFolder,
    /// Shift+X: janela para apagar os vídeos marcados para excluir.
    TogglePurgePanel,
    /// Ctrl+,: abre/fecha a janela de configurações.
    ToggleSettingsPanel,
    /// ? ou F1: abre/fecha a janela de atalhos.
    ToggleHelpPanel,
    /// p: liga/desliga a barra de progresso embaixo do vídeo.
    ToggleProgress,
    /// j: toca a emenda do loop (o fim e o começo do vídeo) e para.
    PlaySeam,
    /// Ctrl+Clique: abre o gerenciador de arquivos com o vídeo atual
    /// selecionado.
    RevealCurrent,
    /// Shift+Clique: abre o gerenciador de arquivos com os vídeos que passam
    /// pelos filtros selecionados.
    RevealFiltered,
    /// Shift+C: grava uma cópia mais leve do vídeo atual
    /// (`fogo_compressed.mp4`).
    Compress,
    /// Shift+S: grava uma cópia sem som do vídeo atual (`fogo_muted.mp4`).
    Mute,
    /// G: abre/fecha a galeria (grade com vários vídeos).
    ToggleGallery,
    /// Setas na galeria: anda (colunas, linhas) na grade.
    GridMove(isize, isize),
    /// PageUp / PageDown na galeria.
    GridPage(isize),
    /// Home / End na galeria: primeiro / último vídeo.
    GridHome,
    GridEnd,
    /// + / − na galeria: quadrinhos maiores (menos vídeos) / menores.
    GridZoom(isize),
    /// Clique num quadrinho: seleciona o vídeo (posição entre os filtrados).
    SelectPosition(usize),
    /// Enter na galeria: abre o vídeo selecionado em tamanho real.
    OpenSelected,
    /// L: esconde/mostra a letra (em todo o app).
    ToggleLyrics,
}

/// Tamanhos da grade da galeria (colunas, linhas), do maior quadrinho para o
/// menor.
pub const GRIDS: &[(usize, usize)] = &[(2, 2), (3, 2), (4, 3), (5, 4), (6, 4), (8, 6), (10, 8)];
const DEFAULT_GRID: usize = 2;

/// Uma página da galeria.
pub struct GalleryPage {
    /// (posição entre os filtrados, nome do vídeo) de cada quadrinho.
    pub items: Vec<(usize, String)>,
    pub page: usize,
    pub pages: usize,
}

/// Tecla de atalho de cada tag padrão. Tags extras (criadas no
/// curadoria.json) não têm tecla: só o botão no rodapé.
pub fn tag_key(tag: &str) -> Option<&'static str> {
    match tag {
        TAG_ESCURECER => Some("e"),
        TAG_DEVAGAR => Some("d"),
        TAG_CONTADOR => Some("c"),
        TAG_LETRA_PRETA => Some("b"),
        _ => None,
    }
}

/// Para onde vai o cursor de um campo (setas, Home, End).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CursorMove {
    Left,
    Right,
    Home,
    End,
}

/// Texto para comparar nomes sem ligar para maiúsculas e acentos: "Música"
/// e "musica" ficam iguais.
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

/// Os filtros ligados (ou como ficariam, para contar os vídeos de cada opção).
#[derive(Clone, Copy)]
struct Filters<'a> {
    rating: RatingFilter,
    kind: KindFilter,
    loop_: LoopFilter,
    color: Option<&'a str>,
}

#[derive(Clone)]
pub struct AppState {
    video_dir: PathBuf,
    curation: Curation,
    videos: Vec<String>,
    idx: usize,
    pub display_mode: DisplayMode,
    /// Vídeo preenchendo a tela (cortando o que sobra, padrão) ou no tamanho
    /// original (tecla S): ver `view::video_rect`.
    pub fill: bool,
    pub error: Option<String>,
    /// Fonte, borda e sombra da letra (gravados em `style::save`).
    style: LyricsStyle,
    /// Cores dos vídeos (`--analisar`), se já analisadas.
    analysis: Option<Analysis>,
    /// Grupo de cor filtrado (janela V): ← → só passam pelos vídeos dele.
    color_filter: Option<String>,
    rating_filter: RatingFilter,
    kind_filter: KindFilter,
    loop_filter: LoopFilter,
    /// Galeria aberta (G).
    pub gallery: bool,
    /// O vídeo foi aberto pela galeria (Enter): Esc volta para ela.
    pub from_gallery: bool,
    /// Índice em [`GRIDS`].
    grid: usize,
    /// Letra escondida (L).
    pub lyrics_hidden: bool,
    /// Nenhum vídeo atual: um filtro trocado não deixou passar nenhum (a tela
    /// fica preta, sem os dados do vídeo de antes). Escolher um vídeo desfaz.
    no_current: bool,
    /// Busca pelo nome (/): o texto digitado. Vale junto com os outros
    /// filtros, sem ligar para maiúsculas e acentos.
    name_filter: Option<String>,
}

impl AppState {
    /// Sem pasta aberta (a primeira vez, antes de escolher uma): nada é
    /// lido nem gravado em disco até abrir uma pasta (Ctrl+O).
    pub fn without_folder() -> Self {
        Self::with_videos(PathBuf::new(), Curation::default(), Vec::new())
    }

    /// Cópia para desenhar com outro vídeo como o atual: na troca de vídeo,
    /// a tela continua mostrando o anterior até o novo abrir (veja
    /// `CuratorApp::held_index`).
    pub fn showing(&self, idx: usize) -> AppState {
        let mut copy = self.clone();
        copy.idx = idx;
        copy.no_current = false;
        copy
    }

    /// Se há uma pasta aberta (veja `without_folder`).
    pub fn has_folder(&self) -> bool {
        !self.video_dir.as_os_str().is_empty()
    }

    pub fn new(video_dir: PathBuf, curation: Curation) -> Self {
        let videos = curation::list_video_names(&video_dir);
        Self::with_videos(video_dir, curation, videos)
    }

    pub fn with_videos(video_dir: PathBuf, curation: Curation, videos: Vec<String>) -> Self {
        AppState {
            video_dir,
            curation,
            videos,
            idx: 0,
            display_mode: DisplayMode::Full,
            fill: true,
            error: None,
            style: LyricsStyle::default(),
            analysis: None,
            color_filter: None,
            rating_filter: RatingFilter::All,
            kind_filter: KindFilter::All,
            loop_filter: LoopFilter::All,
            gallery: false,
            from_gallery: false,
            grid: DEFAULT_GRID,
            lyrics_hidden: false,
            no_current: false,
            name_filter: None,
        }
    }

    pub fn with_analysis(mut self, analysis: Option<Analysis>) -> Self {
        self.analysis = analysis;
        self
    }

    pub fn video_names(&self) -> &[String] {
        &self.videos
    }

    /// (colunas, linhas) da grade da galeria.
    pub fn grid(&self) -> (usize, usize) {
        GRIDS[self.grid]
    }

    /// A grade gravada nas configurações, se for uma das de [`GRIDS`].
    pub fn set_grid(&mut self, grid: (usize, usize)) {
        if let Some(i) = GRIDS.iter().position(|g| *g == grid) {
            self.grid = i;
        }
    }

    /// Mantém o tamanho da grade e os filtros de avaliação e tipo (ex.: ao
    /// trocar de pasta ou recarregar depois de apagar os excluídos).
    pub fn with_grid_of(mut self, other: &AppState) -> Self {
        self.grid = other.grid;
        self.rating_filter = other.rating_filter;
        self.kind_filter = other.kind_filter;
        self.loop_filter = other.loop_filter;
        self.after_filter_change();
        self
    }

    /// Índices dos vídeos que passam pelo filtro, em ordem.
    fn visible_list(&self) -> Vec<usize> {
        (0..self.videos.len())
            .filter(|i| self.visible(*i))
            .collect()
    }

    /// A página da galeria que tem o vídeo atual.
    pub fn gallery_page(&self) -> GalleryPage {
        let visible = self.visible_list();
        let (cols, rows) = self.grid();
        let per = cols * rows;
        let (pos, total) = self.position();
        let page = pos / per;
        let items = visible
            .iter()
            .enumerate()
            .skip(page * per)
            .take(per)
            .map(|(p, i)| (p, self.videos[*i].clone()))
            .collect();
        GalleryPage {
            items,
            page,
            pages: total.div_ceil(per).max(1),
        }
    }

    /// Vai para o vídeo na posição `pos` entre os filtrados (limitada à lista).
    fn select_position(&mut self, pos: isize) {
        let visible = self.visible_list();
        if visible.is_empty() {
            return;
        }
        let p = pos.clamp(0, visible.len() as isize - 1) as usize;
        self.idx = visible[p];
        self.no_current = false;
    }

    fn grid_move(&mut self, dx: isize, dy: isize) {
        let (pos, total) = self.position();
        let cols = self.grid().0 as isize;
        let target = pos as isize + dx + dy * cols;
        // ↑ ↓ fora da lista não andam (← → param na ponta)
        if dy != 0 && (target < 0 || target >= total as isize) {
            return;
        }
        self.select_position(target);
    }

    pub fn video_dir(&self) -> &std::path::Path {
        &self.video_dir
    }

    pub fn curation(&self) -> &Curation {
        &self.curation
    }

    /// Troca a análise de cores (ex.: terminou de analisar pela janela de
    /// cores). Um filtro que não existe mais é desligado.
    pub fn set_analysis(&mut self, analysis: Analysis) {
        self.analysis = Some(analysis);
        let filter = self.color_filter.take();
        let still = filter
            .as_ref()
            .is_some_and(|f| self.color_groups().iter().any(|(g, _)| g == f));
        if still {
            // O filtro continua o mesmo: fica no vídeo atual
            self.color_filter = filter;
        } else if filter.is_some() {
            self.set_color_filter(None);
        }
    }

    /// Troca a lista de vídeos (vídeos copiados ou apagados por fora, com o
    /// app aberto), ficando no vídeo atual. Se ele saiu, fica no que tomou o
    /// lugar dele.
    pub fn set_videos(&mut self, videos: Vec<String>) {
        let current = self.current_name().map(str::to_string);
        let old_idx = self.idx;
        self.videos = videos;
        self.idx = current
            .and_then(|name| self.videos.iter().position(|v| *v == name))
            .unwrap_or(old_idx.min(self.videos.len().saturating_sub(1)));
        self.snap_to_visible();
        // Sem vídeo atual, um vídeo novo que passa pelos filtros vira o atual
        if self.no_current {
            self.after_filter_change();
        }
    }

    /// Vai para o vídeo `name`, se existir (e o filtro deixar).
    pub fn select_name(&mut self, name: &str) {
        if let Some(i) = self.videos.iter().position(|v| v == name) {
            if self.visible(i) {
                self.idx = i;
                self.no_current = false;
            }
        }
    }

    /// Vídeos da pasta que ainda não foram analisados.
    pub fn unanalyzed_count(&self) -> usize {
        match &self.analysis {
            Some(a) => self
                .videos
                .iter()
                .filter(|v| !a.videos.get(*v).is_some_and(|c| c.complete()))
                .count(),
            None => self.videos.len(),
        }
    }

    pub fn has_analysis(&self) -> bool {
        self.analysis.is_some()
    }

    pub fn color_filter(&self) -> Option<&str> {
        self.color_filter.as_deref()
    }

    /// Cores do vídeo atual, se analisadas.
    pub fn current_colors(&self) -> Option<&VideoColors> {
        let name = self.current_name()?;
        self.analysis.as_ref()?.videos.get(name)
    }

    fn family_of(&self, i: usize) -> Option<&str> {
        self.analysis.as_ref()?.family(self.videos.get(i)?)
    }

    /// Razão da emenda do vídeo `name` (ver `loopcut.rs`), se passa do
    /// limite. Os contadores ficam de fora: o corte na volta é do jeito deles.
    pub fn loop_cut(&self, name: &str) -> Option<f32> {
        if self.curation.mark_ref(name).has_tag(TAG_CONTADOR) {
            return None;
        }
        let ratio = self.analysis.as_ref()?.videos.get(name)?.emenda?;
        crate::loopcut::is_cut(ratio).then_some(ratio)
    }

    /// Se o vídeo `name` tem som que se ouve, pela análise (`None`: ainda não
    /// medido). Uma trilha de som muda não conta.
    pub fn sound(&self, name: &str) -> Option<bool> {
        self.analysis.as_ref()?.videos.get(name)?.som
    }

    /// O vídeo `i` tem corte no loop (`None`: emenda ainda não medida).
    fn has_loop_cut(&self, i: usize) -> Option<bool> {
        let name = self.videos.get(i)?;
        self.analysis.as_ref()?.videos.get(name)?.emenda?;
        Some(self.loop_cut(name).is_some())
    }

    /// O vídeo `i` passa por todos os filtros.
    fn visible(&self, i: usize) -> bool {
        self.passes(i, self.filters_probe())
    }

    /// A busca pelo nome ligada (o texto digitado).
    pub fn name_filter(&self) -> Option<&str> {
        self.name_filter.as_deref()
    }

    /// Liga (ou, vazia, desliga) a busca pelo nome e vai para o primeiro
    /// vídeo que passa.
    pub fn set_name_filter(&mut self, text: Option<String>) {
        self.name_filter = text.filter(|t| !t.trim().is_empty());
        self.after_filter_change();
    }

    pub fn rating_filter(&self) -> RatingFilter {
        self.rating_filter
    }

    pub fn kind_filter(&self) -> KindFilter {
        self.kind_filter
    }

    pub fn loop_filter(&self) -> LoopFilter {
        self.loop_filter
    }

    /// Algum filtro ligado.
    pub fn filtering(&self) -> bool {
        self.name_filter.is_some()
            || self.color_filter.is_some()
            || self.rating_filter != RatingFilter::All
            || self.kind_filter != KindFilter::All
            || self.loop_filter != LoopFilter::All
    }

    /// Quantos vídeos passariam com este filtro de avaliação (e os outros
    /// como estão).
    pub fn count_with_rating(&self, f: RatingFilter) -> usize {
        let mut probe = self.filters_probe();
        probe.rating = f;
        self.count_with(probe)
    }

    pub fn count_with_kind(&self, f: KindFilter) -> usize {
        let mut probe = self.filters_probe();
        probe.kind = f;
        self.count_with(probe)
    }

    pub fn count_with_loop(&self, f: LoopFilter) -> usize {
        let mut probe = self.filters_probe();
        probe.loop_ = f;
        self.count_with(probe)
    }

    fn filters_probe(&self) -> Filters<'_> {
        Filters {
            rating: self.rating_filter,
            kind: self.kind_filter,
            loop_: self.loop_filter,
            color: self.color_filter.as_deref(),
        }
    }

    /// O vídeo `i` passa pelos filtros `f`.
    fn passes(&self, i: usize, f: Filters) -> bool {
        let mark = self.curation.mark_ref(&self.videos[i]);
        self.name_filter
            .as_ref()
            .is_none_or(|n| fold(&self.videos[i]).contains(&fold(n)))
            && f.rating.passes(mark)
            && f.kind.passes(mark)
            && (f.loop_ == LoopFilter::All || f.loop_.passes(self.has_loop_cut(i)))
            && f.color.is_none_or(|c| self.family_of(i) == Some(c))
    }

    fn count_with(&self, f: Filters) -> usize {
        (0..self.videos.len())
            .filter(|i| self.passes(*i, f))
            .count()
    }

    /// Depois de mudar um filtro: vai para o primeiro vídeo que passa (1/N).
    /// Sem nenhum, fica onde está.
    /// Filtro trocado: vai para o primeiro vídeo que passa. Se nenhum passa,
    /// fica sem vídeo atual (o de antes não continua tocando).
    fn after_filter_change(&mut self) {
        self.no_current = self.visible_list().is_empty();
        self.select_position(0);
    }

    /// O vídeo atual passa pelos filtros (se não, ele continua na tela até
    /// trocar, ex.: acabou de ser marcado e saiu do filtro "não avaliados").
    pub fn current_visible(&self) -> bool {
        !self.videos.is_empty() && self.visible(self.idx)
    }

    /// Grupos de cor dos vídeos da pasta, do maior para o menor.
    pub fn color_groups(&self) -> Vec<(String, usize)> {
        let mut count: std::collections::BTreeMap<&str, usize> = Default::default();
        for i in 0..self.videos.len() {
            if let Some(f) = self.family_of(i) {
                *count.entry(f).or_default() += 1;
            }
        }
        let mut groups: Vec<(String, usize)> =
            count.into_iter().map(|(f, n)| (f.to_string(), n)).collect();
        groups.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        groups
    }

    /// Opções de cor da janela de filtros: todas (None) e depois os grupos, do maior
    /// para o menor, com quantos vídeos cada uma mostraria (com os filtros de
    /// avaliação e tipo como estão).
    pub fn color_options(&self) -> Vec<(Option<String>, usize)> {
        let probe = self.filters_probe();
        let mut options = vec![(
            None,
            self.count_with(Filters {
                color: None,
                ..probe
            }),
        )];
        options.extend(self.color_groups().into_iter().map(|(g, _)| {
            let n = self.count_with(Filters {
                color: Some(&g),
                ..probe
            });
            (Some(g), n)
        }));
        options
    }

    /// Filtra pelo grupo de cor (None = todas). Se o vídeo atual não é do
    /// grupo, vai para o próximo que é.
    pub fn set_color_filter(&mut self, filter: Option<String>) {
        self.color_filter = filter;
        self.after_filter_change();
    }

    /// Anda `dir` posições na lista de opções, sem dar a volta.
    fn move_color_filter(&mut self, dir: isize) {
        let options = self.color_options();
        let cur = options
            .iter()
            .position(|(o, _)| *o == self.color_filter)
            .unwrap_or(0) as isize;
        let next = (cur + dir).clamp(0, options.len() as isize - 1) as usize;
        if next as isize != cur {
            self.set_color_filter(options[next].0.clone());
        }
    }

    /// (posição do vídeo atual, total) entre os vídeos que passam pelo filtro.
    /// Se o atual não passa, a posição é a de onde ele estaria (a do próximo).
    pub fn position(&self) -> (usize, usize) {
        let visible = self.visible_list();
        let pos = visible.iter().filter(|i| **i < self.idx).count();
        (pos.min(visible.len().saturating_sub(1)), visible.len())
    }

    /// Na galeria a seleção é sempre um quadrinho: se o vídeo atual saiu do
    /// filtro (ex.: marcado), seleciona o que ficou no lugar dele.
    fn snap_to_visible(&mut self) {
        if self.gallery && !self.current_visible() {
            let pos = self.position().0;
            self.select_position(pos as isize);
        }
    }

    /// Anda `dir` (+1/-1) até o próximo vídeo que passa pelo filtro.
    fn step(&mut self, dir: isize) {
        let n = self.videos.len() as isize;
        for k in 1..=n {
            let i = (self.idx as isize + dir * k).rem_euclid(n) as usize;
            if self.visible(i) {
                self.idx = i;
                self.no_current = false;
                return;
            }
        }
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.videos.len()
    }

    pub fn index(&self) -> usize {
        self.idx
    }

    pub fn tags(&self) -> &[String] {
        &self.curation.tags
    }

    pub fn current_name(&self) -> Option<&str> {
        if self.no_current {
            return None;
        }
        self.videos.get(self.idx).map(|s| s.as_str())
    }

    /// Caminho dos vídeos que passam pelos filtros, na ordem da lista.
    pub fn visible_paths(&self) -> Vec<PathBuf> {
        self.visible_list()
            .into_iter()
            .map(|i| self.video_dir.join(&self.videos[i]))
            .collect()
    }

    pub fn current_path(&self) -> Option<PathBuf> {
        self.current_name().map(|n| self.video_dir.join(n))
    }

    pub fn current_mark(&self) -> Mark {
        self.current_name()
            .map(|n| self.curation.mark(n))
            .unwrap_or_default()
    }

    pub fn current_has_tag(&self, tag: &str) -> bool {
        self.current_mark().has_tag(tag)
    }

    /// O vídeo atual deve aparecer escurecido (tag "escurecer").
    pub fn is_dimmed(&self) -> bool {
        self.current_has_tag(TAG_ESCURECER)
    }

    /// Velocidade de reprodução do vídeo atual (tag "devagar" = 0.5x).
    pub fn playback_speed(&self) -> f64 {
        if self.current_has_tag(TAG_DEVAGAR) {
            0.5
        } else {
            1.0
        }
    }

    /// Vídeos de contador não levam letra por cima, em nenhum modo; e a
    /// letra pode estar escondida (L).
    pub fn shows_lyrics(&self) -> bool {
        !self.lyrics_hidden && !self.current_has_tag(TAG_CONTADOR)
    }

    /// A letra do vídeo atual é branca (sem a tag letra-preta).
    pub fn lyrics_white(&self) -> bool {
        !self.current_has_tag(TAG_LETRA_PRETA)
    }

    /// Marcação de qualquer vídeo da pasta (para os quadrinhos da galeria).
    pub fn mark_of(&self, name: &str) -> Mark {
        self.curation.mark(name)
    }

    /// (selecionados, marcados para excluir) entre os vídeos da pasta.
    pub fn counts(&self) -> (usize, usize) {
        self.videos
            .iter()
            .fold((0, 0), |(s, d), n| match self.curation.mark(n).status {
                Some(Status::Selecionado) => (s + 1, d),
                Some(Status::Excluir) => (s, d + 1),
                None => (s, d),
            })
    }

    pub fn next(&mut self) {
        self.step(1);
    }

    pub fn prev(&mut self) {
        self.step(-1);
    }

    /// F / X: liga a marcação; se já estava nela, limpa. Selecionado e excluir
    /// são mutuamente exclusivos.
    pub fn toggle_status(&mut self, status: Status) {
        let mut mark = self.current_mark();
        mark.status = if mark.status == Some(status) {
            None
        } else {
            Some(status)
        };
        self.save_mark(mark);
    }

    pub fn toggle_tag(&mut self, tag_index: usize) {
        let Some(tag) = self.curation.tags.get(tag_index).cloned() else {
            return;
        };
        let mut mark = self.current_mark();
        if mark.has_tag(&tag) {
            mark.tags.retain(|t| t != &tag);
        } else {
            mark.tags.push(tag);
        }
        self.save_mark(mark);
    }

    pub fn style(&self) -> &LyricsStyle {
        &self.style
    }

    /// Define o estilo sem gravar (ex.: o carregado na inicialização).
    pub fn with_style(mut self, style: LyricsStyle) -> Self {
        self.style = style;
        self
    }

    /// Troca o estilo da letra e grava a preferência. O estilo vale mesmo se a
    /// gravação falhar (só não é lembrado na próxima execução).
    pub fn set_style(&mut self, style: LyricsStyle) {
        if style == self.style {
            return;
        }
        self.style = style;
        if let Err(e) = style::save(&self.style) {
            self.error = Some(format!("Erro ao salvar o estilo da letra: {}", e));
        }
    }

    fn resize_lyrics(&mut self, step: i32) {
        let mut s = self.style.clone();
        s.resize(step);
        if s != self.style {
            self.set_style(s);
        }
    }

    fn cycle_effect(&mut self, step: isize) {
        let mut s = self.style.clone();
        s.cycle_effect(step);
        self.set_style(s);
    }

    /// Só altera o estado em memória se conseguiu gravar no disco.
    fn save_mark(&mut self, mark: Mark) {
        let Some(name) = self.current_name().map(str::to_string) else {
            return;
        };
        if !self.has_folder() {
            return;
        }
        let mut updated = self.curation.clone();
        let result = updated.set_mark(&name, mark).and_then(|()| {
            curation::save_curation(&self.video_dir, &updated).map_err(|e| e.to_string())
        });
        match result {
            Ok(()) => {
                self.curation = updated;
                self.error = None;
            }
            Err(e) => self.error = Some(format!("Erro ao salvar: {}", e)),
        }
    }

    /// Aplica as ações de negócio. Retorna `false` para ações que não são
    /// tratadas aqui (projeção, painel de monitores), que ficam com a UI.
    pub fn apply(&mut self, action: Action) -> bool {
        match action {
            Action::Next => self.next(),
            Action::Prev => self.prev(),
            Action::ToggleStatus(s) => {
                self.toggle_status(s);
                self.snap_to_visible();
            }
            Action::ToggleTag(i) => {
                self.toggle_tag(i);
                self.snap_to_visible();
            }
            Action::ToggleTagNamed(name) => {
                if let Some(i) = self.curation.tags.iter().position(|t| t == name) {
                    self.toggle_tag(i);
                    self.snap_to_visible();
                }
            }
            Action::CycleDisplayMode => self.display_mode = self.display_mode.next(),
            Action::ToggleFill => self.fill = !self.fill,
            Action::NextLyricsEffect => self.cycle_effect(1),
            Action::PrevLyricsEffect => self.cycle_effect(-1),
            Action::BiggerLyrics => self.resize_lyrics(1),
            Action::SmallerLyrics => self.resize_lyrics(-1),
            Action::ToggleProjection
            | Action::ToggleSimulatedSize
            | Action::ToggleSimulation
            | Action::StopProjection
            | Action::Escape
            | Action::ToggleMonitorPanel
            | Action::ToggleIdentify
            | Action::ToggleMonitor(_)
            | Action::ToggleFontPanel
            | Action::ToggleTextPanel
            | Action::NextSlide
            | Action::PrevSlide
            | Action::ToggleSlideTimer
            | Action::OpenTextMenu
            | Action::CloseMenu
            | Action::StartIntervalInput
            | Action::IntervalConfirm
            | Action::FieldChar(_)
            | Action::FieldBackspace
            | Action::FieldDelete
            | Action::FieldCursor(_)
            | Action::StartSearch
            | Action::SearchConfirm
            | Action::SearchCancel
            | Action::PrevFont
            | Action::NextFont
            | Action::ToggleFilterPanel
            | Action::ChangeFolder
            | Action::TogglePurgePanel
            | Action::ToggleSettingsPanel
            | Action::ToggleHelpPanel
            | Action::ToggleProgress
            | Action::PlaySeam
            | Action::RevealCurrent
            | Action::RevealFiltered
            | Action::Compress
            | Action::Mute => return false,
            Action::ToggleGallery => {
                self.gallery = !self.gallery;
                self.from_gallery = false;
            }
            Action::GridMove(dx, dy) => self.grid_move(dx, dy),
            Action::GridPage(dir) => {
                let (cols, rows) = self.grid();
                let pos = self.position().0 as isize;
                self.select_position(pos + dir * (cols * rows) as isize);
            }
            Action::GridHome => self.select_position(0),
            Action::GridEnd => self.select_position(isize::MAX),
            Action::GridZoom(dir) => {
                self.grid = (self.grid as isize - dir).clamp(0, GRIDS.len() as isize - 1) as usize;
            }
            Action::SelectPosition(p) => self.select_position(p as isize),
            Action::OpenSelected => {
                if self.gallery {
                    self.gallery = false;
                    self.from_gallery = true;
                }
            }
            Action::ToggleLyrics => self.lyrics_hidden = !self.lyrics_hidden,
            Action::NextColorGroup => self.move_color_filter(1),
            Action::PrevColorGroup => self.move_color_filter(-1),
            Action::ClearFilters => {
                self.name_filter = None;
                self.rating_filter = RatingFilter::All;
                self.kind_filter = KindFilter::All;
                self.loop_filter = LoopFilter::All;
                self.set_color_filter(None);
            }
            Action::CycleRatingFilter => {
                self.rating_filter = cycle(&RatingFilter::ALL, self.rating_filter);
                self.after_filter_change();
            }
            Action::CycleKindFilter => {
                self.kind_filter = cycle(&KindFilter::ALL, self.kind_filter);
                self.after_filter_change();
            }
            Action::SetRatingFilter(f) => {
                self.rating_filter = f;
                self.after_filter_change();
            }
            Action::SetKindFilter(f) => {
                self.kind_filter = f;
                self.after_filter_change();
            }
            Action::CycleLoopFilter => {
                self.loop_filter = cycle(&LoopFilter::ALL, self.loop_filter);
                self.after_filter_change();
            }
            Action::SetLoopFilter(f) => {
                self.loop_filter = f;
                self.after_filter_change();
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "video-loop-curator-test-{}-{}",
            name,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        for f in ["a.mp4", "b.mov", "c.webm"] {
            fs::write(d.join(f), b"").unwrap();
        }
        d
    }

    #[test]
    fn busca_pelo_nome() {
        assert_eq!(fold("Música ÁGUA"), "musica agua");
        let d = temp_dir("busca");
        fs::write(d.join("Céu Estrelado.mp4"), b"").unwrap();
        let mut s = AppState::new(d.clone(), Curation::default());
        s.set_name_filter(Some("CEU".into()));
        assert_eq!(s.current_name(), Some("Céu Estrelado.mp4"));
        assert_eq!(s.position(), (0, 1));
        assert!(s.filtering());
        s.set_name_filter(Some("MP4".into())); // a.mp4 e o do céu
        assert_eq!(s.position().1, 2);
        s.set_name_filter(Some("  ".into())); // só espaços: desliga
        assert_eq!(s.name_filter(), None);
        s.set_name_filter(Some("ceu".into()));
        s.apply(Action::ClearFilters);
        assert_eq!(s.name_filter(), None);
        assert_eq!(s.position().1, 4);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn filtro_de_emenda_e_contadores() {
        use crate::colors::{Analysis, VideoColors};
        let d = temp_dir("emenda");
        let measured = |emenda: Option<f32>| VideoColors {
            familia: "Azul".into(),
            brilho: 0.1,
            saturacao: 0.05,
            paleta: Vec::new(),
            bytes: 0,
            emenda,
            som: Some(false),
        };
        let mut analysis = Analysis::default();
        analysis.videos.insert("a.mp4".into(), measured(Some(2.0)));
        analysis.videos.insert("b.mov".into(), measured(Some(15.0)));
        analysis.videos.insert("c.webm".into(), measured(None)); // arquivo antigo
        let mut s = AppState::new(d.clone(), Curation::default()).with_analysis(Some(analysis));
        assert_eq!(s.unanalyzed_count(), 1);
        assert_eq!(s.loop_cut("b.mov"), Some(15.0));
        assert_eq!(s.loop_cut("a.mp4"), None);
        assert_eq!(s.count_with_loop(LoopFilter::Cut), 1);
        assert_eq!(s.count_with_loop(LoopFilter::Smooth), 1);

        s.apply(Action::CycleLoopFilter); // com corte
        assert_eq!(s.current_name(), Some("b.mov"));
        assert_eq!(s.position(), (0, 1));

        // Contador: o corte na volta é esperado
        s.apply(Action::ToggleTagNamed(TAG_CONTADOR));
        assert_eq!(s.loop_cut("b.mov"), None);
        assert_eq!(s.count_with_loop(LoopFilter::Cut), 0);
        assert_eq!(s.count_with_loop(LoopFilter::Smooth), 2);

        s.apply(Action::ClearFilters);
        assert_eq!(s.loop_filter(), LoopFilter::All);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn filtro_de_cor_limita_a_navegacao() {
        use crate::colors::{Analysis, VideoColors};
        let d = temp_dir("cor");
        let color = |f: &str| VideoColors {
            familia: f.into(),
            brilho: 0.1,
            saturacao: 0.05,
            paleta: Vec::new(),
            bytes: 0,
            emenda: None,
            som: None,
        };
        let mut analysis = Analysis::default();
        analysis.videos.insert("a.mp4".into(), color("Azul"));
        analysis.videos.insert("b.mov".into(), color("Laranja"));
        analysis.videos.insert("c.webm".into(), color("Azul"));
        let mut s = AppState::new(d.clone(), Curation::default()).with_analysis(Some(analysis));
        assert_eq!(s.color_groups()[0], ("Azul".to_string(), 2));

        s.next();
        s.next(); // c (Azul)
        s.apply(Action::NextColorGroup); // Azul: sempre começa no primeiro
        assert_eq!(s.color_filter(), Some("Azul"));
        assert_eq!(s.current_name(), Some("a.mp4"));
        assert_eq!(s.position(), (0, 2));
        s.next(); // pula o b
        assert_eq!(s.current_name(), Some("c.webm"));

        s.apply(Action::NextColorGroup); // Laranja
        assert_eq!(s.current_name(), Some("b.mov"));
        s.apply(Action::NextColorGroup); // já é o último: fica
        assert_eq!(s.color_filter(), Some("Laranja"));

        s.apply(Action::PrevColorGroup); // volta: Azul
        assert_eq!(s.color_filter(), Some("Azul"));
        s.apply(Action::PrevColorGroup); // todas
        assert_eq!(s.color_filter(), None);
        assert_eq!(s.position(), (0, 3));
        s.apply(Action::PrevColorGroup); // já é o primeiro: fica
        assert_eq!(s.color_filter(), None);

        s.set_color_filter(Some("Laranja".into()));
        assert_eq!(s.current_name(), Some("b.mov"));

        // Análise refeita com o mesmo filtro: fica no vídeo atual
        s.set_color_filter(Some("Azul".into()));
        s.next(); // c
        let mut again = Analysis::default();
        again.videos.insert("a.mp4".into(), color("Azul"));
        again.videos.insert("b.mov".into(), color("Laranja"));
        again.videos.insert("c.webm".into(), color("Azul"));
        s.set_analysis(again);
        assert_eq!(s.current_name(), Some("c.webm"));
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn navegacao_da_a_volta() {
        let d = temp_dir("nav");
        let mut s = AppState::new(d.clone(), Curation::default());
        assert_eq!(s.len(), 3);
        s.prev();
        assert_eq!(s.current_name(), Some("c.webm"));
        s.next();
        assert_eq!(s.current_name(), Some("a.mp4"));
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn lista_nova_fica_no_video_atual() {
        let d = temp_dir("lista");
        let mut s = AppState::new(d.clone(), Curation::default());
        s.next();
        assert_eq!(s.current_name(), Some("b.mov"));
        // Copiaram um vídeo que vem antes na ordem: continua no b.mov
        let names = |v: &[&str]| v.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        s.set_videos(names(&["0.mp4", "a.mp4", "b.mov", "c.webm"]));
        assert_eq!(s.current_name(), Some("b.mov"));
        // Apagaram o atual: fica no que tomou o lugar dele
        s.set_videos(names(&["0.mp4", "a.mp4", "c.webm"]));
        assert_eq!(s.current_name(), Some("c.webm"));
        s.set_videos(Vec::new());
        assert_eq!(s.current_name(), None);
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn status_mutuamente_exclusivo_e_grava_json() {
        let d = temp_dir("status");
        let mut s = AppState::new(d.clone(), Curation::default());
        s.toggle_status(Status::Selecionado);
        assert_eq!(s.current_mark().status, Some(Status::Selecionado));
        s.toggle_status(Status::Excluir);
        assert_eq!(s.current_mark().status, Some(Status::Excluir));
        assert_eq!(s.counts(), (0, 1));
        s.toggle_status(Status::Excluir);
        assert_eq!(s.current_mark().status, None);

        s.toggle_tag(0); // escurecer
        s.toggle_tag(1); // devagar
        s.toggle_tag(2); // contador
        assert!(s.is_dimmed());
        assert_eq!(s.playback_speed(), 0.5);
        assert!(!s.shows_lyrics());

        let saved = curation::load_curation(&d).unwrap();
        assert_eq!(
            saved.mark("a.mp4").tags,
            vec!["escurecer", "devagar", "contador"]
        );

        s.next();
        assert!(!s.is_dimmed());
        assert!(s.shows_lyrics());
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn galeria_navega_pela_grade() {
        let d = temp_dir("grade");
        for i in 0..10 {
            fs::write(d.join(format!("v{:02}.mp4", i)), b"").unwrap();
        }
        let mut s = AppState::new(d.clone(), Curation::default());
        s.apply(Action::ToggleGallery);
        s.apply(Action::GridZoom(1)); // 3x2: 6 por página
        assert_eq!(s.grid(), (3, 2));
        assert_eq!(s.len(), 13);
        let page = s.gallery_page();
        assert_eq!((page.page, page.pages, page.items.len()), (0, 3, 6));

        s.apply(Action::GridMove(0, 1)); // desce uma linha
        assert_eq!(s.position().0, 3);
        s.apply(Action::GridMove(1, 0));
        s.apply(Action::GridMove(1, 0));
        s.apply(Action::GridMove(1, 0)); // passa da borda: próxima página
        assert_eq!(s.position().0, 6);
        assert_eq!(s.gallery_page().page, 1);
        s.apply(Action::GridMove(0, -1));
        s.apply(Action::GridMove(0, -1));
        s.apply(Action::GridMove(0, -1)); // acima da primeira linha: fica
        assert_eq!(s.position().0, 0);
        s.apply(Action::GridEnd);
        assert_eq!(s.position().0, 12);
        assert_eq!(s.gallery_page().items.len(), 1);
        s.apply(Action::GridPage(-1));
        assert_eq!(s.position().0, 6);
        s.apply(Action::SelectPosition(2));
        s.apply(Action::OpenSelected);
        assert!(!s.gallery && s.from_gallery);
        assert_eq!(s.position().0, 2);
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn filtros_de_avaliacao_e_tipo() {
        let d = temp_dir("aval");
        let mut s = AppState::new(d.clone(), Curation::default());
        // a: favorito; b: excluído e contador; c: sem avaliação
        s.toggle_status(Status::Selecionado);
        s.next();
        s.toggle_status(Status::Excluir);
        s.apply(Action::ToggleTagNamed(TAG_CONTADOR));
        s.next();
        assert_eq!(s.current_name(), Some("c.webm"));

        s.apply(Action::CycleRatingFilter); // favoritos: vai para o a
        assert_eq!(s.rating_filter(), RatingFilter::Selected);
        assert_eq!(s.current_name(), Some("a.mp4"));
        assert_eq!(s.position(), (0, 1));
        assert_eq!(s.count_with_rating(RatingFilter::Unrated), 1);

        s.apply(Action::SetRatingFilter(RatingFilter::Unrated));
        assert_eq!(s.current_name(), Some("c.webm"));
        // Marcado, sai do filtro mas continua na tela (fora da galeria)
        s.toggle_status(Status::Selecionado);
        assert_eq!(s.current_name(), Some("c.webm"));
        assert!(!s.current_visible());
        assert_eq!(s.position().1, 0);
        // Mas trocar para um filtro sem nenhum vídeo deixa a tela sem vídeo
        s.apply(Action::SetRatingFilter(RatingFilter::Selected));
        s.apply(Action::SetRatingFilter(RatingFilter::Unrated));
        assert_eq!(s.current_name(), None);
        s.next(); // sem vídeos no filtro, continua sem
        assert_eq!(s.current_name(), None);
        s.apply(Action::SetRatingFilter(RatingFilter::All));
        assert_eq!(s.current_name(), Some("a.mp4"));

        s.apply(Action::ClearFilters);
        s.apply(Action::CycleKindFilter); // fundos
        s.apply(Action::CycleKindFilter); // contadores
        assert_eq!(s.kind_filter(), KindFilter::Counters);
        assert_eq!(s.current_name(), Some("b.mov"));
        assert_eq!(s.count_with_kind(KindFilter::Backgrounds), 2);
        s.apply(Action::CycleKindFilter); // volta a todos
        assert_eq!(s.kind_filter(), KindFilter::All);
        assert!(!s.filtering());
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn galeria_pula_o_marcado_que_sai_do_filtro() {
        let d = temp_dir("galfiltro");
        let mut s = AppState::new(d.clone(), Curation::default());
        s.apply(Action::ToggleGallery);
        s.apply(Action::SetRatingFilter(RatingFilter::Unrated));
        s.apply(Action::ToggleStatus(Status::Excluir)); // a sai
        assert_eq!(s.current_name(), Some("b.mov"));
        assert_eq!(s.position(), (0, 2));
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn letra_preta_vale_so_para_o_video_e_grava() {
        let d = temp_dir("preta");
        let mut s = AppState::new(d.clone(), Curation::default());
        assert!(s.lyrics_white());
        s.apply(Action::ToggleTagNamed(TAG_LETRA_PRETA));
        assert!(!s.lyrics_white());
        s.next();
        assert!(s.lyrics_white()); // os outros continuam com letra branca
        let saved = curation::load_curation(&d).unwrap();
        assert_eq!(saved.mark("a.mp4").tags, vec![TAG_LETRA_PRETA]);
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn modo_de_exibicao_cicla() {
        let mut m = DisplayMode::Full;
        m = m.next();
        assert_eq!(m, DisplayMode::Indicators);
        m = m.next();
        assert_eq!(m, DisplayMode::VideoOnly);
        assert_eq!(m.next(), DisplayMode::Full);
    }
}
