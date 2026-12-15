//! Estilo da letra (fonte, borda e sombra), gravado na pasta de configuração
//! do usuário para valer entre execuções.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const CONFIG_FILE: &str = "estilo.json";

/// Fonte do sistema escolhida para a letra.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FontChoice {
    pub family: String,
    pub weight: u16,
    pub italic: bool,
    /// Arquivo e índice da face no arquivo (coleções .ttc), para carregar
    /// direto sem varrer as fontes do sistema.
    pub path: PathBuf,
    pub index: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LyricsStyle {
    /// `None`: a fonte em negrito padrão do app.
    pub font: Option<FontChoice>,
    pub outline: bool,
    pub shadow: bool,
}

impl Default for LyricsStyle {
    fn default() -> Self {
        LyricsStyle {
            font: None,
            outline: false,
            shadow: true,
        }
    }
}

/// Ordem das combinações de efeito percorrida pelas setas ↑ ↓.
const EFFECTS: [(bool, bool); 4] = [(false, false), (true, false), (false, true), (true, true)];

impl LyricsStyle {
    fn effect_index(&self) -> usize {
        EFFECTS
            .iter()
            .position(|e| *e == (self.outline, self.shadow))
            .unwrap_or(0)
    }

    /// Avança (`step` = 1) ou volta (`step` = -1) entre: nenhum efeito, borda,
    /// sombra, borda + sombra. A fonte não muda.
    pub fn cycle_effect(&mut self, step: isize) {
        let n = EFFECTS.len() as isize;
        let i = (self.effect_index() as isize + step).rem_euclid(n) as usize;
        (self.outline, self.shadow) = EFFECTS[i];
    }

    /// "Borda + sombra", "Só borda", ...
    pub fn effect_label(&self) -> &'static str {
        match (self.outline, self.shadow) {
            (false, false) => "Sem borda e sem sombra",
            (true, false) => "Borda",
            (false, true) => "Sombra",
            (true, true) => "Borda + sombra",
        }
    }
}

/// `~/.config/video-curator` (ou `$XDG_CONFIG_HOME`); no Windows,
/// `%APPDATA%\video-curator`.
fn config_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    base.map(|b| b.join("video-curator"))
}

/// Carrega o estilo gravado; sem arquivo (ou inválido), o padrão.
pub fn load() -> LyricsStyle {
    let Some(path) = config_dir().map(|d| d.join(CONFIG_FILE)) else {
        return LyricsStyle::default();
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
            eprintln!("⚠️  {} inválido, usando o padrão: {}", path.display(), e);
            LyricsStyle::default()
        }),
        Err(_) => LyricsStyle::default(),
    }
}

pub fn save(style: &LyricsStyle) -> Result<(), String> {
    let dir = config_dir().ok_or("pasta de configuração desconhecida")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(style).map_err(|e| e.to_string())?;
    let path = dir.join(CONFIG_FILE);
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setas_percorrem_efeitos_mantendo_a_fonte() {
        let font = FontChoice {
            family: "Teste".into(),
            weight: 700,
            italic: false,
            path: "/x.ttf".into(),
            index: 0,
        };
        let mut s = LyricsStyle {
            font: Some(font.clone()),
            ..Default::default()
        };
        assert_eq!((s.outline, s.shadow), (false, true));
        s.cycle_effect(1);
        assert_eq!((s.outline, s.shadow), (true, true));
        s.cycle_effect(1);
        assert_eq!((s.outline, s.shadow), (false, false));
        s.cycle_effect(-1);
        assert_eq!((s.outline, s.shadow), (true, true));
        assert_eq!(s.font, Some(font));
    }

    #[test]
    fn json_parcial_usa_padroes() {
        let s: LyricsStyle = serde_json::from_str(r#"{"outline": true}"#).unwrap();
        assert!(s.outline && s.shadow && s.font.is_none());
    }
}
