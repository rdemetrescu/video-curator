//! Estado e regras de negócio do curador, sem nenhuma dependência de interface.
//! A camada de UI (egui) só lê este estado e envia [`Action`]s.

use crate::curation::{self, Curation, Mark, Status};
use crate::style::{self, LyricsStyle};
use std::path::PathBuf;

/// Modos de exibição alternados pela tecla H.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DisplayMode {
    /// Barra completa com todas as informações.
    Full,
    /// Barra escondida; só os indicadores (★ 🌙 🐢 ⏱) no canto direito.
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
    ToggleLyricsTheme,
    ToggleStatus(Status),
    /// Índice na lista de tags (botões do rodapé).
    ToggleTag(usize),
    /// Tag pelo nome (teclas E, D, C).
    ToggleTagNamed(&'static str),
    CycleDisplayMode,
    /// Liga/desliga a projeção nos monitores selecionados (F11).
    ToggleProjection,
    /// Fecha a projeção em todos os monitores.
    StopProjection,
    /// Esc: se estiver projetando, fecha a projeção; senão, encerra o app.
    Escape,
    /// Mostra/esconde a janela de escolha de monitores (M).
    ToggleMonitorPanel,
    /// ↑ / ↓: próxima / anterior combinação de borda e sombra da letra.
    NextLyricsEffect,
    PrevLyricsEffect,
    /// Letra maior / menor (← → com a janela de fonte aberta).
    BiggerLyrics,
    SmallerLyrics,
    /// Mostra/esconde a janela de escolha da fonte da letra (L).
    ToggleFontPanel,
    /// Mostra/esconde a janela de edição do texto da letra (Shift+T).
    ToggleTextPanel,
    /// Próximo bloco (slide) do texto (t).
    NextSlide,
    /// Liga/desliga a troca automática dos slides (Ctrl+T).
    ToggleSlideTimer,
    /// ↑ / ↓ com a janela de fontes aberta: fonte anterior / próxima da lista.
    PrevFont,
    NextFont,
}

pub const TAG_ESCURECER: &str = "escurecer";
pub const TAG_DEVAGAR: &str = "devagar";
pub const TAG_CONTADOR: &str = "contador";

/// Tecla de atalho de cada tag padrão. Tags extras (criadas no
/// curadoria.json) não têm tecla: só o botão no rodapé.
pub fn tag_key(tag: &str) -> Option<&'static str> {
    match tag {
        TAG_ESCURECER => Some("E"),
        TAG_DEVAGAR => Some("D"),
        TAG_CONTADOR => Some("C"),
        _ => None,
    }
}

pub struct AppState {
    video_dir: PathBuf,
    curation: Curation,
    videos: Vec<String>,
    idx: usize,
    pub lyrics_white: bool,
    pub display_mode: DisplayMode,
    pub error: Option<String>,
    /// Fonte, borda e sombra da letra (gravados em `style::save`).
    style: LyricsStyle,
}

impl AppState {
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
            lyrics_white: true,
            display_mode: DisplayMode::Full,
            error: None,
            style: LyricsStyle::default(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.videos.is_empty()
    }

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
        self.videos.get(self.idx).map(|s| s.as_str())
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

    /// Vídeos de contador não levam letra por cima, em nenhum modo.
    pub fn shows_lyrics(&self) -> bool {
        !self.current_has_tag(TAG_CONTADOR)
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

    pub fn go_to(&mut self, i: isize) {
        if self.videos.is_empty() {
            return;
        }
        let n = self.videos.len() as isize;
        self.idx = i.rem_euclid(n) as usize;
    }

    pub fn next(&mut self) {
        self.go_to(self.idx as isize + 1);
    }

    pub fn prev(&mut self) {
        self.go_to(self.idx as isize - 1);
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
            Action::ToggleLyricsTheme => self.lyrics_white = !self.lyrics_white,
            Action::ToggleStatus(s) => self.toggle_status(s),
            Action::ToggleTag(i) => self.toggle_tag(i),
            Action::ToggleTagNamed(name) => {
                if let Some(i) = self.curation.tags.iter().position(|t| t == name) {
                    self.toggle_tag(i);
                }
            }
            Action::CycleDisplayMode => self.display_mode = self.display_mode.next(),
            Action::NextLyricsEffect => self.cycle_effect(1),
            Action::PrevLyricsEffect => self.cycle_effect(-1),
            Action::BiggerLyrics => self.resize_lyrics(1),
            Action::SmallerLyrics => self.resize_lyrics(-1),
            Action::ToggleProjection
            | Action::StopProjection
            | Action::Escape
            | Action::ToggleMonitorPanel
            | Action::ToggleFontPanel
            | Action::ToggleTextPanel
            | Action::NextSlide
            | Action::ToggleSlideTimer
            | Action::PrevFont
            | Action::NextFont => return false,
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
            "video-curator-test-{}-{}",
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
    fn modo_de_exibicao_cicla() {
        let mut m = DisplayMode::Full;
        m = m.next();
        assert_eq!(m, DisplayMode::Indicators);
        m = m.next();
        assert_eq!(m, DisplayMode::VideoOnly);
        assert_eq!(m.next(), DisplayMode::Full);
    }
}
