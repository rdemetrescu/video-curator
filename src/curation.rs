//! Arquivo `curadoria.json`: marcações (selecionado/excluir) e tags de cada vídeo,
//! além do `--purge`. Não depende de nada de interface gráfica.

use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::Path,
};

pub const CURATION_FILE: &str = "curadoria.json";
const LEGACY_FAV_DIR: &str = "selecionados";
pub const DEFAULT_TAGS: &[&str] = &["escurecer", "devagar", "contador"];
const VIDEO_EXTS: &[&str] = &["mp4", "webm", "mov", "mkv"];

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Selecionado,
    Excluir,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq, Eq)]
pub struct Mark {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<Status>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

impl Mark {
    pub fn is_empty(&self) -> bool {
        self.status.is_none() && self.tags.is_empty()
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Curation {
    #[serde(default = "default_tags")]
    pub tags: Vec<String>,
    #[serde(default)]
    pub videos: BTreeMap<String, Mark>,
}

fn default_tags() -> Vec<String> {
    DEFAULT_TAGS.iter().map(|s| s.to_string()).collect()
}

impl Default for Curation {
    fn default() -> Self {
        Curation {
            tags: default_tags(),
            videos: BTreeMap::new(),
        }
    }
}

impl Curation {
    pub fn mark(&self, name: &str) -> Mark {
        self.videos.get(name).cloned().unwrap_or_default()
    }

    /// Grava a marcação de um vídeo, normalizando as tags (sem repetidas, na ordem
    /// da lista de tags). Marcações vazias são removidas do arquivo.
    pub fn set_mark(&mut self, name: &str, mut mark: Mark) -> Result<(), String> {
        let mut tags: Vec<String> = Vec::new();
        for t in mark.tags.drain(..) {
            if !self.tags.contains(&t) {
                return Err(format!("tag desconhecida: {}", t));
            }
            if !tags.contains(&t) {
                tags.push(t);
            }
        }
        tags.sort_by_key(|t| self.tags.iter().position(|x| x == t));
        mark.tags = tags;

        if mark.is_empty() {
            self.videos.remove(name);
        } else {
            self.videos.insert(name.to_string(), mark);
        }
        Ok(())
    }
}

pub fn is_video(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| VIDEO_EXTS.contains(&e.to_lowercase().as_str()))
            .unwrap_or(false)
}

pub fn list_video_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| is_video(&e.path()))
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

pub fn load_curation(video_dir: &Path) -> Result<Curation, String> {
    let path = video_dir.join(CURATION_FILE);
    if path.exists() {
        let text =
            fs::read_to_string(&path).map_err(|e| format!("Não consegui ler {:?}: {}", path, e))?;
        let mut c: Curation =
            serde_json::from_str(&text).map_err(|e| format!("{:?} inválido: {}", path, e))?;
        // Garante que as tags padrão sempre existam (tags extras do arquivo são mantidas)
        for t in DEFAULT_TAGS {
            if !c.tags.iter().any(|x| x == t) {
                c.tags.push(t.to_string());
            }
        }
        return Ok(c);
    }

    // Primeira execução: importa favoritos antigos da pasta "selecionados"
    let mut c = Curation::default();
    let legacy = video_dir.join(LEGACY_FAV_DIR);
    if legacy.is_dir() {
        for name in list_video_names(&legacy) {
            // Ignora cópias cujo original não existe mais na pasta principal
            if !video_dir.join(&name).is_file() {
                continue;
            }
            c.videos.insert(
                name,
                Mark {
                    status: Some(Status::Selecionado),
                    tags: vec![],
                },
            );
        }
        if !c.videos.is_empty() {
            println!(
                "↪️  Importados {} favoritos da pasta '{}' (a pasta não foi alterada)",
                c.videos.len(),
                LEGACY_FAV_DIR
            );
            if let Err(e) = save_curation(video_dir, &c) {
                eprintln!("⚠️  Falha ao salvar curadoria: {}", e);
            }
        }
    }
    Ok(c)
}

/// Grava de forma atômica (arquivo temporário + rename).
pub fn save_curation(video_dir: &Path, c: &Curation) -> io::Result<()> {
    let path = video_dir.join(CURATION_FILE);
    let tmp = video_dir.join(format!(".{}.tmp", CURATION_FILE));
    let json = serde_json::to_string_pretty(c).expect("serialização");
    fs::write(&tmp, json + "\n")?;
    fs::rename(&tmp, &path)
}

fn human_size(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else {
        format!("{:.1} MB", mb)
    }
}

/// `--purge`: apaga do disco os vídeos marcados com "excluir" e remove do JSON as
/// entradas cujo arquivo não existe mais. Retorna o código de saída do processo.
pub fn run_purge(video_dir: &Path, mut c: Curation, yes: bool) -> i32 {
    // Entradas cujo arquivo já não existe (apagado à mão, renomeado, etc.)
    let orphans: Vec<String> = c
        .videos
        .keys()
        .filter(|n| !video_dir.join(n).is_file())
        .cloned()
        .collect();

    let to_delete: Vec<(String, u64)> = c
        .videos
        .iter()
        .filter(|(n, m)| m.status == Some(Status::Excluir) && video_dir.join(n).is_file())
        .map(|(n, _)| {
            let size = fs::metadata(video_dir.join(n))
                .map(|m| m.len())
                .unwrap_or(0);
            (n.clone(), size)
        })
        .collect();

    if orphans.is_empty() && to_delete.is_empty() {
        println!("✅ Nada a fazer: nenhum vídeo marcado para excluir e nenhuma entrada órfã.");
        return 0;
    }

    if !orphans.is_empty() {
        println!(
            "🧹 {} entrada(s) no {} sem arquivo correspondente (serão removidas do JSON):",
            orphans.len(),
            CURATION_FILE
        );
        for n in &orphans {
            println!("   - {}", n);
        }
    }
    if !to_delete.is_empty() {
        let total: u64 = to_delete.iter().map(|(_, s)| s).sum();
        println!(
            "🗑️  {} vídeo(s) marcados para excluir ({}) serão APAGADOS do disco:",
            to_delete.len(),
            human_size(total)
        );
        for (n, s) in &to_delete {
            println!("   - {}  ({})", n, human_size(*s));
        }
    }

    if !yes {
        print!("\nConfirmar? [s/N] ");
        io::stdout().flush().ok();
        let mut answer = String::new();
        io::stdin().read_line(&mut answer).ok();
        if !matches!(
            answer.trim().to_lowercase().as_str(),
            "s" | "sim" | "y" | "yes"
        ) {
            println!("Cancelado. Nada foi alterado.");
            return 0;
        }
    }

    for n in &orphans {
        c.videos.remove(n);
    }
    let mut failed = 0;
    for (n, _) in &to_delete {
        match fs::remove_file(video_dir.join(n)) {
            Ok(()) => {
                c.videos.remove(n);
            }
            Err(e) => {
                failed += 1;
                eprintln!("⚠️  Falha ao apagar {}: {}", n, e);
            }
        }
    }

    if let Err(e) = save_curation(video_dir, &c) {
        eprintln!("⚠️  Falha ao salvar {}: {}", CURATION_FILE, e);
        return 1;
    }
    println!(
        "✅ Pronto: {} vídeo(s) apagado(s), {} entrada(s) órfã(s) removida(s){}.",
        to_delete.len() - failed,
        orphans.len(),
        if failed > 0 {
            format!(", {} falha(s)", failed)
        } else {
            String::new()
        }
    );
    if failed > 0 {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_mark_normaliza_tags_e_remove_vazias() {
        let mut c = Curation::default();
        c.set_mark(
            "a.mp4",
            Mark {
                status: None,
                tags: vec!["contador".into(), "escurecer".into(), "contador".into()],
            },
        )
        .unwrap();
        assert_eq!(c.mark("a.mp4").tags, vec!["escurecer", "contador"]);

        c.set_mark("a.mp4", Mark::default()).unwrap();
        assert!(!c.videos.contains_key("a.mp4"));
    }

    #[test]
    fn set_mark_rejeita_tag_desconhecida() {
        let mut c = Curation::default();
        let r = c.set_mark(
            "a.mp4",
            Mark {
                status: None,
                tags: vec!["foo".into()],
            },
        );
        assert!(r.is_err());
        assert!(c.videos.is_empty());
    }

    #[test]
    fn json_compativel_com_formato_atual() {
        let json = r#"{"tags":["escurecer","devagar","contador","extra"],
            "videos":{"b.mov":{"status":"selecionado","tags":["devagar"]},"a.mp4":{"status":"excluir"}}}"#;
        let c: Curation = serde_json::from_str(json).unwrap();
        assert_eq!(c.mark("a.mp4").status, Some(Status::Excluir));
        assert!(c.mark("b.mov").has_tag("devagar"));
        assert_eq!(c.tags.len(), 4);
        let out = serde_json::to_string(&c).unwrap();
        assert!(out.contains(r#""a.mp4":{"status":"excluir"}"#));
    }
}
