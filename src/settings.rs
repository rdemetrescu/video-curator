//! Configurações do app (janela Ctrl+, e a barra de progresso do p), gravadas em `configuracoes.json` na
//! pasta de configuração do usuário (a mesma do estilo da letra).

use serde::{Deserialize, Serialize};

const SETTINGS_FILE: &str = "configuracoes.json";

/// Quando a taxa de bits do vídeo fica em vermelho (ver
/// [`crate::view::heavy_limit_mbps`]).
#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum BitrateAlert {
    /// Acima da tabela do YouTube.
    #[default]
    Normal,
    /// Acima do dobro da tabela: para quem projeta em telões grandes com um
    /// computador forte e só quer saber do que é exagero.
    Folgado,
    /// Nunca: a taxa aparece, mas sem destaque.
    Desligado,
}

impl BitrateAlert {
    pub const ALL: [BitrateAlert; 3] = [
        BitrateAlert::Normal,
        BitrateAlert::Folgado,
        BitrateAlert::Desligado,
    ];

    /// Quantas vezes a tabela do YouTube o vídeo pode ter sem ficar vermelho;
    /// `None` quando o alerta está desligado.
    pub fn factor(self) -> Option<f64> {
        match self {
            BitrateAlert::Normal => Some(1.0),
            BitrateAlert::Folgado => Some(2.0),
            BitrateAlert::Desligado => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BitrateAlert::Normal => "Normal: acima da tabela",
            BitrateAlert::Folgado => "Folgado: acima do dobro da tabela",
            BitrateAlert::Desligado => "Desligado",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    pub alerta_bitrate: BitrateAlert,
    /// Barra de progresso fina embaixo do vídeo (tecla p).
    pub progresso: bool,
}

/// Carrega as configurações gravadas; sem arquivo (ou inválido), o padrão.
pub fn load() -> Settings {
    let Some(path) = crate::style::config_dir().map(|d| d.join(SETTINGS_FILE)) else {
        return Settings::default();
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
            eprintln!("⚠️  {} inválido, usando o padrão: {}", path.display(), e);
            Settings::default()
        }),
        Err(_) => Settings::default(),
    }
}

pub fn save(settings: &Settings) -> Result<(), String> {
    let dir = crate::style::config_dir().ok_or("pasta de configuração desconhecida")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    let path = dir.join(SETTINGS_FILE);
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_e_grava_o_json() {
        let s = Settings {
            alerta_bitrate: BitrateAlert::Folgado,
            progresso: true,
        };
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(json, r#"{"alerta_bitrate":"folgado","progresso":true}"#);
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), s);
        // Arquivo vazio ou de versão antiga: o padrão
        assert_eq!(
            serde_json::from_str::<Settings>("{}").unwrap(),
            Settings::default()
        );
    }
}
