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

/// Quando analisar os vídeos ainda sem análise (ao abrir a pasta ou quando
/// aparecem vídeos novos nela).
#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum AutoAnalysis {
    /// Pergunta antes de analisar (o padrão: numa pasta grande, a primeira
    /// análise leva alguns minutos).
    #[default]
    Perguntar,
    /// Analisa sozinho, em segundo plano.
    Sempre,
    /// Só pelo botão "Analisar agora" das configurações.
    Manual,
}

impl AutoAnalysis {
    pub const ALL: [AutoAnalysis; 3] = [
        AutoAnalysis::Perguntar,
        AutoAnalysis::Sempre,
        AutoAnalysis::Manual,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AutoAnalysis::Perguntar => "Perguntar antes",
            AutoAnalysis::Sempre => "Sempre, sem perguntar",
            AutoAnalysis::Manual => "Nunca: só pelo botão abaixo",
        }
    }
}

/// Quem decodifica o vídeo grande (configurações, aba Vídeo). Ver
/// `player::hwdec_for` para o que cada um vira no mpv.
#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Decoding {
    /// O app escolhe pelo sistema.
    #[default]
    Automatico,
    /// Placa de vídeo, passando o quadro direto para o OpenGL.
    Direto,
    /// Placa de vídeo, copiando cada quadro para a memória antes.
    Copia,
    /// Só o processador (ffmpeg).
    Processador,
}

impl Decoding {
    pub const ALL: [Decoding; 4] = [
        Decoding::Automatico,
        Decoding::Direto,
        Decoding::Copia,
        Decoding::Processador,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Decoding::Automatico => "Automático (recomendado)",
            Decoding::Direto => "Placa de vídeo, direto (o mais rápido)",
            Decoding::Copia => "Placa de vídeo, com cópia",
            Decoding::Processador => "Processador (ffmpeg): o mais compatível e o mais pesado",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    pub alerta_bitrate: BitrateAlert,
    /// Quando analisar os vídeos novos.
    pub analise_automatica: AutoAnalysis,
    /// Barra de progresso fina embaixo do vídeo (tecla p).
    pub progresso: bool,
    /// Quem decodifica o vídeo grande.
    pub decodificacao: Decoding,
    /// Suavização do movimento (ver `player::smooth_options`).
    pub suavizacao: bool,
    /// Grade da galeria (colunas, linhas): a última escolhida com + e −.
    pub galeria: (usize, usize),
    /// Simular outra tela: os selos de resolução e proporção comparam o
    /// vídeo com `resolucao_simulada`, e não com a tela onde ele aparece, e a
    /// projeção a mostra num retângulo. Para fazer a curadoria pensando na
    /// tela do culto. Desligar não esquece a resolução.
    pub simular_tela: bool,
    /// A resolução da tela simulada (largura, altura), em pixels.
    pub resolucao_simulada: (i32, i32),
}

impl Settings {
    /// A tela simulada, se a simulação está ligada.
    pub fn simulated(&self) -> Option<(i32, i32)> {
        self.simular_tela.then_some(self.resolucao_simulada)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            alerta_bitrate: BitrateAlert::default(),
            analise_automatica: AutoAnalysis::default(),
            progresso: false,
            decodificacao: Decoding::default(),
            suavizacao: true,
            galeria: (4, 3),
            simular_tela: false,
            resolucao_simulada: (1280, 800),
        }
    }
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
            analise_automatica: AutoAnalysis::Perguntar,
            progresso: true,
            decodificacao: Decoding::Copia,
            suavizacao: false,
            galeria: (8, 6),
            simular_tela: true,
            resolucao_simulada: (1366, 768),
        };
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(
            json,
            r#"{"alerta_bitrate":"folgado","analise_automatica":"perguntar","progresso":true,"decodificacao":"copia","suavizacao":false,"galeria":[8,6],"simular_tela":true,"resolucao_simulada":[1366,768]}"#
        );
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), s);
        // Arquivo vazio ou de versão antiga: o padrão (perguntar antes)
        let old: Settings = serde_json::from_str(r#"{"alerta_bitrate":"normal"}"#).unwrap();
        assert_eq!(old, Settings::default());
        assert_eq!(old.analise_automatica, AutoAnalysis::Perguntar);
        assert_eq!(old.decodificacao, Decoding::Automatico);
        assert!(old.suavizacao);
        assert_eq!(old.galeria, (4, 3));
        assert_eq!(old.simulated(), None);
        assert_eq!(old.resolucao_simulada, (1280, 800));
    }
}
