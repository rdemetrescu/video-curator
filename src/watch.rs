//! Vigia a pasta dos vídeos com o app aberto: a cada poucos segundos lê a
//! lista de vídeos e avisa quando ela muda (vídeos copiados ou apagados por
//! fora). Um vídeo novo só entra quando o tamanho dele para de mudar entre
//! duas leituras, para não pegar um arquivo ainda sendo copiado.

use crate::jobs::Job;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Intervalo entre as leituras da pasta.
const INTERVAL: Duration = Duration::from_secs(5);

/// Vídeos da pasta e o tamanho de cada um.
type Listing = BTreeMap<String, u64>;

#[derive(Default)]
struct State {
    /// Lista nova (já estável), ainda não recolhida pela interface.
    changed: Option<Vec<String>>,
}

pub struct FolderWatch {
    pub dir: PathBuf,
    job: Job<State>,
}

impl FolderWatch {
    /// Começa a vigiar `dir`, que hoje tem os vídeos `known`. `wake` é
    /// chamado quando a lista muda (para a tela redesenhar).
    pub fn start(dir: &Path, known: &[String], wake: impl Fn() + Send + Sync + 'static) -> Self {
        let thread_dir = dir.to_path_buf();
        let mut published: Vec<String> = known.to_vec();
        let job = Job::spawn(State::default(), move |worker| {
            let mut previous = list(&thread_dir);
            loop {
                // Dorme em passos curtos para sair logo quando cancelado
                for _ in 0..10 {
                    std::thread::sleep(INTERVAL / 10);
                    if worker.cancelled() {
                        return;
                    }
                }
                let current = list(&thread_dir);
                let names = stable_names(&previous, &current, &published);
                previous = current;
                if names != published {
                    published = names.clone();
                    worker.with(|st| st.changed = Some(names));
                    wake();
                }
            }
        });
        FolderWatch {
            dir: dir.to_path_buf(),
            job,
        }
    }

    /// A lista nova de vídeos, se mudou desde a última vez.
    pub fn take_changed(&self) -> Option<Vec<String>> {
        self.job.with(|st| st.changed.take())
    }
}

fn list(dir: &Path) -> Listing {
    crate::curation::list_video_names(dir)
        .into_iter()
        .map(|name| {
            let size = std::fs::metadata(dir.join(&name))
                .map(|m| m.len())
                .unwrap_or(0);
            (name, size)
        })
        .collect()
}

/// Os vídeos a mostrar: os que já estavam na lista e continuam na pasta, mais
/// os novos cujo tamanho não mudou desde a leitura anterior (e não é zero).
fn stable_names(previous: &Listing, current: &Listing, published: &[String]) -> Vec<String> {
    current
        .iter()
        .filter(|(name, size)| {
            published.contains(name) || (**size > 0 && previous.get(*name) == Some(size))
        })
        .map(|(name, _)| name.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(items: &[(&str, u64)]) -> Listing {
        items.iter().map(|(n, s)| (n.to_string(), *s)).collect()
    }

    #[test]
    fn video_novo_so_entra_quando_para_de_crescer() {
        let known = vec!["a.mp4".to_string()];
        let before = listing(&[("a.mp4", 10)]);
        // Começou a cópia: ainda não entra
        let copying = listing(&[("a.mp4", 10), ("b.mp4", 300)]);
        assert_eq!(stable_names(&before, &copying, &known), ["a.mp4"]);
        let grown = listing(&[("a.mp4", 10), ("b.mp4", 900)]);
        assert_eq!(stable_names(&copying, &grown, &known), ["a.mp4"]);
        // Parou de crescer: entra
        assert_eq!(stable_names(&grown, &grown, &known), ["a.mp4", "b.mp4"]);
        // Arquivo vazio não entra
        let empty = listing(&[("a.mp4", 10), ("c.mp4", 0)]);
        assert_eq!(stable_names(&empty, &empty, &known), ["a.mp4"]);
    }

    #[test]
    fn video_apagado_sai() {
        let known = vec!["a.mp4".to_string(), "b.mp4".to_string()];
        let before = listing(&[("a.mp4", 10), ("b.mp4", 20)]);
        let after = listing(&[("b.mp4", 20)]);
        assert_eq!(stable_names(&before, &after, &known), ["b.mp4"]);
    }
}
