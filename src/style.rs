//! Estilo da letra (fonte, tamanho, efeito e texto dos slides), gravado na
//! pasta de configuração do usuário para valer entre execuções.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const CONFIG_FILE: &str = "estilo.json";

/// Texto de exemplo exibido sobre o vídeo.
pub const SAMPLE_LYRICS: &str = "Santo, Santo, Santo
Santo, Santo, Santo
Santo é o Senhor
Poderoso

Digno de toda glória
Digno de toda honra
E de receber, hoje, o louvor

Louve
Louve e exalte ao Senhor
Louve
Seu nome para sempre";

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
    /// Texto exibido sobre o vídeo, exatamente como foi digitado.
    pub text: String,
    /// Segundos entre um slide e o próximo, com o temporizador ligado (aceita
    /// fração, ex.: 2,5; os arquivos antigos guardavam número inteiro).
    pub slide_interval_secs: f64,
    /// Tamanho da letra de cada fonte (pelo nome da família; "" = a padrão),
    /// em % do tamanho padrão, que acompanha a largura da tela. Fonte que não
    /// está aqui usa 100%.
    pub font_sizes: BTreeMap<String, u32>,
    /// Fontes marcadas como preferidas (★) na janela de fonte, pelo nome da
    /// família.
    pub favorite_fonts: BTreeSet<String>,
}

pub const SIZE_MIN: u32 = 40;
pub const SIZE_MAX: u32 = 300;
const SIZE_STEP: u32 = 10;

impl Default for LyricsStyle {
    fn default() -> Self {
        LyricsStyle {
            font: None,
            outline: false,
            shadow: true,
            text: SAMPLE_LYRICS.to_string(),
            slide_interval_secs: 5.0,
            font_sizes: BTreeMap::new(),
            favorite_fonts: BTreeSet::new(),
        }
    }
}

/// Estilos da letra, na ordem das setas ↑ ↓: (borda, sombra). Borda e sombra
/// juntas não existem.
const EFFECTS: [(bool, bool); 3] = [(false, false), (false, true), (true, false)];

impl LyricsStyle {
    fn effect_index(&self) -> usize {
        EFFECTS
            .iter()
            .position(|e| *e == (self.outline, self.shadow))
            .unwrap_or(0)
    }

    /// Avança (`step` = 1) ou volta (`step` = -1) entre: normal, sombra,
    /// borda. A fonte não muda.
    pub fn cycle_effect(&mut self, step: isize) {
        let n = EFFECTS.len() as isize;
        let i = (self.effect_index() as isize + step).rem_euclid(n) as usize;
        (self.outline, self.shadow) = EFFECTS[i];
    }

    fn size_key(&self) -> String {
        self.font
            .as_ref()
            .map(|f| f.family.clone())
            .unwrap_or_default()
    }

    /// Tamanho (%) da fonte atual.
    pub fn size_percent(&self) -> u32 {
        self.font_sizes
            .get(&self.size_key())
            .copied()
            .unwrap_or(100)
    }

    /// Muda o tamanho (%) da fonte atual; 100% não precisa ficar gravado.
    pub fn set_size_percent(&mut self, size: u32) {
        let size = size.clamp(SIZE_MIN, SIZE_MAX);
        let key = self.size_key();
        if size == 100 {
            self.font_sizes.remove(&key);
        } else {
            self.font_sizes.insert(key, size);
        }
    }

    /// Marca ou desmarca a família como preferida.
    pub fn toggle_favorite(&mut self, family: &str) {
        if !self.favorite_fonts.remove(family) {
            self.favorite_fonts.insert(family.to_string());
        }
    }

    /// Põe todas as preferidas no tamanho da fonte atual (para comparar com
    /// justiça). Devolve `false` se já estavam assim ou se a fonte atual não é
    /// uma das preferidas.
    pub fn size_favorites_like_current(&mut self) -> bool {
        let key = self.size_key();
        if !self.favorite_fonts.contains(&key) {
            return false;
        }
        let size = self.size_percent();
        let mut changed = false;
        for family in &self.favorite_fonts {
            let current = self.font_sizes.get(family).copied().unwrap_or(100);
            if current != size {
                changed = true;
                if size == 100 {
                    self.font_sizes.remove(family);
                } else {
                    self.font_sizes.insert(family.clone(), size);
                }
            }
        }
        changed
    }

    /// Aumenta (`step` > 0) ou diminui o tamanho da fonte atual em passos de 10%.
    pub fn resize(&mut self, step: i32) {
        let size = self.size_percent() as i32 + step * SIZE_STEP as i32;
        self.set_size_percent(size.clamp(SIZE_MIN as i32, SIZE_MAX as i32) as u32);
    }

    /// "Normal", "Sombra" ou "Borda".
    pub fn effect_label(&self) -> &'static str {
        match (self.outline, self.shadow) {
            (false, false) => "Normal",
            (false, true) => "Sombra",
            (true, _) => "Borda",
        }
    }

    /// Escolhe um dos estilos pelo índice (0 normal, 1 sombra, 2 borda).
    pub fn set_effect(&mut self, index: usize) {
        (self.outline, self.shadow) = EFFECTS[index.min(EFFECTS.len() - 1)];
    }

    pub fn effect(&self) -> usize {
        self.effect_index()
    }

    /// Arquivos antigos podiam ter borda e sombra juntas: fica só a sombra.
    fn normalized(mut self) -> Self {
        if self.outline && self.shadow {
            self.outline = false;
        }
        self
    }
}

/// Divide o texto em slides: blocos separados por uma ou mais linhas em
/// branco. Sem nenhum bloco (texto vazio), não há slides.
pub fn split_slides(text: &str) -> Vec<String> {
    let mut slides = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !current.is_empty() {
                slides.push(current.join("\n"));
                current.clear();
            }
        } else {
            current.push(line.trim_end());
        }
    }
    if !current.is_empty() {
        slides.push(current.join("\n"));
    }
    slides
}

/// Nome da pasta de configuração.
const CONFIG_NAME: &str = "video-loop-curator";
/// Nome da pasta até a 0.3.1, quando o app se chamava video-curator.
const OLD_CONFIG_NAME: &str = "video-curator";

/// Onde ficam as pastas de configuração: `~/.config` (ou
/// `$XDG_CONFIG_HOME`); no Windows, `%APPDATA%`.
fn config_base() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }
}

/// `~/.config/video-loop-curator` (ou `$XDG_CONFIG_HOME`); no Windows,
/// `%APPDATA%\video-loop-curator`.
pub fn config_dir() -> Option<PathBuf> {
    config_base().map(|b| b.join(CONFIG_NAME))
}

/// Renomeia a pasta de configuração do nome antigo (video-curator) para o
/// novo, se só a antiga existir: o estilo, as fontes preferidas e as
/// configurações continuam. Chamado ao abrir, antes de ler qualquer coisa.
pub fn migrate_config_dir() -> Result<(), String> {
    match config_base() {
        Some(base) => migrate_config_in(&base),
        None => Ok(()),
    }
}

fn migrate_config_in(base: &std::path::Path) -> Result<(), String> {
    let new = base.join(CONFIG_NAME);
    let old = base.join(OLD_CONFIG_NAME);
    if new.exists() || !old.is_dir() {
        return Ok(());
    }
    std::fs::rename(&old, &new).map_err(|e| {
        format!(
            "Não deu para renomear {} para {}: {}",
            old.display(),
            new.display(),
            e
        )
    })
}

/// Carrega o estilo gravado; sem arquivo (ou inválido), o padrão.
pub fn load() -> LyricsStyle {
    let Some(path) = config_dir().map(|d| d.join(CONFIG_FILE)) else {
        return LyricsStyle::default();
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str::<LyricsStyle>(&text)
            .map(LyricsStyle::normalized)
            .unwrap_or_else(|e| {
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
    fn tamanho_anda_de_10_em_10_dentro_dos_limites() {
        let mut s = LyricsStyle::default();
        s.resize(2);
        assert_eq!(s.size_percent(), 120);
        s.resize(-100);
        assert_eq!(s.size_percent(), SIZE_MIN);
        s.resize(100);
        assert_eq!(s.size_percent(), SIZE_MAX);
    }

    #[test]
    fn cada_fonte_guarda_seu_tamanho() {
        let font = |family: &str| FontChoice {
            family: family.into(),
            weight: 400,
            italic: false,
            path: PathBuf::new(),
            index: 0,
        };
        let mut s = LyricsStyle::default();
        s.resize(1); // padrão: 110%
        s.font = Some(font("Ubuntu"));
        assert_eq!(s.size_percent(), 100);
        s.resize(-2); // Ubuntu: 80%
        s.font = None;
        assert_eq!(s.size_percent(), 110);
        s.font = Some(font("Ubuntu"));
        assert_eq!(s.size_percent(), 80);
        s.resize(2); // de volta a 100%: sai do arquivo
        assert!(!s.font_sizes.contains_key("Ubuntu"));
    }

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
        assert_eq!(s.effect_label(), "Sombra");
        s.cycle_effect(1);
        assert_eq!(s.effect_label(), "Borda");
        assert_eq!((s.outline, s.shadow), (true, false));
        s.cycle_effect(1);
        assert_eq!(s.effect_label(), "Normal");
        s.cycle_effect(-1);
        assert_eq!(s.effect_label(), "Borda");
        assert_eq!(s.font, Some(font));
        // Borda + sombra de um arquivo antigo vira só sombra
        let old = LyricsStyle {
            outline: true,
            shadow: true,
            ..Default::default()
        };
        assert_eq!(old.normalized().effect_label(), "Sombra");
    }

    #[test]
    fn linhas_em_branco_separam_slides() {
        let text = "Linha 1\nLinha 2\n\n  \nLinha 3\r\n\nLinha 4\n\n";
        assert_eq!(
            split_slides(text),
            vec!["Linha 1\nLinha 2", "Linha 3", "Linha 4"]
        );
        assert_eq!(split_slides(SAMPLE_LYRICS).len(), 3);
        assert!(split_slides("\n  \n").is_empty());
    }

    #[test]
    fn preferidas_ficam_no_tamanho_da_atual() {
        let mut s = LyricsStyle {
            font: Some(FontChoice {
                family: "A".into(),
                weight: 400,
                italic: false,
                path: PathBuf::new(),
                index: 0,
            }),
            ..Default::default()
        };
        s.toggle_favorite("A");
        s.toggle_favorite("B");
        s.font_sizes.insert("C".into(), 80);
        s.set_size_percent(130);
        assert!(s.size_favorites_like_current());
        assert_eq!(s.font_sizes.get("B"), Some(&130));
        assert_eq!(s.font_sizes.get("C"), Some(&80));
        assert!(!s.size_favorites_like_current());
        s.toggle_favorite("A");
        assert!(!s.favorite_fonts.contains("A"));
        assert!(!s.size_favorites_like_current());
    }

    #[test]
    fn json_parcial_usa_padroes() {
        let s: LyricsStyle = serde_json::from_str(r#"{"outline": true}"#).unwrap();
        assert!(s.outline && s.shadow && s.font.is_none());
        assert_eq!(s.text, SAMPLE_LYRICS);
        assert_eq!(s.slide_interval_secs, 5.0);
        assert_eq!(s.size_percent(), 100);
    }

    #[test]
    fn pasta_antiga_vira_a_nova() {
        let base = std::env::temp_dir().join(format!("vc-migra-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let old = base.join(OLD_CONFIG_NAME);
        let new = base.join(CONFIG_NAME);
        // Sem pasta nenhuma: nada a fazer
        std::fs::create_dir_all(&base).unwrap();
        migrate_config_in(&base).unwrap();
        assert!(!new.exists());
        // Só a antiga: vira a nova, com os arquivos dentro
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("estilo.json"), "{}").unwrap();
        migrate_config_in(&base).unwrap();
        assert!(!old.exists());
        assert!(new.join("estilo.json").exists());
        // As duas: a nova fica como está e a antiga não é tocada
        std::fs::create_dir_all(&old).unwrap();
        migrate_config_in(&base).unwrap();
        assert!(old.exists() && new.join("estilo.json").exists());
        std::fs::remove_dir_all(&base).unwrap();
    }
}
