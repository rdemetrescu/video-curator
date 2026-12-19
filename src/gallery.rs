//! Galeria (G): uma grade com vários vídeos tocando ao mesmo tempo.
//!
//! Tocar os originais em grade não dá: cada um é decodificado inteiro (1080p,
//! 1440p...) mesmo que apareça pequeno, e 16 juntos já não acompanham. Por isso
//! cada vídeo ganha uma prévia: uma cópia pequena (480x270, 10 s) feita uma vez
//! com o ffmpeg e guardada em `.previas/` na pasta dos vídeos. Cada quadrinho
//! visível toca a sua prévia em loop por um processo ffmpeg que entrega os
//! quadros prontos (RGBA) para uma textura.

use crate::ffmpeg::tool;
use crate::jobs::{for_each_parallel, Job};
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Pasta (dentro da pasta dos vídeos) onde ficam as prévias.
pub const PREVIEW_DIR: &str = ".previas";
const PREVIEW_W: usize = 480;
const PREVIEW_H: usize = 270;
const PREVIEW_SECS: u32 = 10;
const PREVIEW_FPS: f64 = 24.0;
/// Menor largura em que um quadrinho é decodificado.
const MIN_DECODE_W: usize = 128;

/// Final do nome de toda prévia.
const PREVIEW_SUFFIX: &str = " - previa";

/// Prévia de `name`: `fogo.avi` → `.previas/fogo (avi) - previa.mp4`. A
/// extensão do original entra no nome (evita conflito entre `a.mp4` e
/// `a.mov`), mas não no lugar de extensão: com as extensões escondidas (o
/// padrão do Windows Explorer), "fogo.mp4.mp4" apareceria como o próprio
/// "fogo.mp4".
pub fn preview_path(dir: &Path, name: &str) -> PathBuf {
    let stem = match name.rsplit_once('.') {
        Some((base, ext)) if !base.is_empty() => format!("{base} ({ext})"),
        _ => name.to_string(),
    };
    dir.join(PREVIEW_DIR)
        .join(format!("{stem}{PREVIEW_SUFFIX}.mp4"))
}

/// O vídeo de uma prévia (o contrário de [`preview_path`]), pelo nome do
/// arquivo da prévia ou de uma geração interrompida (`.tmp`).
fn video_of_preview(file: &str) -> Option<String> {
    let stem = file
        .strip_suffix(".mp4")
        .or_else(|| file.strip_suffix(".tmp"))?
        .strip_suffix(PREVIEW_SUFFIX)?;
    Some(
        match stem.strip_suffix(')').and_then(|s| s.rsplit_once(" (")) {
            Some((base, ext)) => format!("{base}.{ext}"),
            None => stem.to_string(),
        },
    )
}

/// Apaga as prévias de vídeos que não existem mais na pasta (apagados pelo
/// app ou à mão), restos de uma geração interrompida (`.tmp`) e prévias com
/// nome de outro formato (as antigas, "fogo.mp4.mp4"). Devolve quantos
/// arquivos apagou.
pub fn remove_orphan_previews(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir.join(PREVIEW_DIR)) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let file = entry.file_name();
        let file = file.to_string_lossy();
        if !(file.ends_with(".mp4") || file.ends_with(".tmp")) {
            continue;
        }
        let keep = video_of_preview(&file).is_some_and(|v| dir.join(v).is_file());
        if !keep && std::fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// A prévia existe e é mais nova que o vídeo.
fn has_preview(dir: &Path, name: &str) -> bool {
    let (Ok(src), Ok(prev)) = (
        std::fs::metadata(dir.join(name)),
        std::fs::metadata(preview_path(dir, name)),
    ) else {
        return false;
    };
    match (src.modified(), prev.modified()) {
        (Ok(src), Ok(prev)) => prev >= src,
        _ => true,
    }
}

/// Gera a prévia de `name`: os primeiros segundos, cortados para 16:9 como a
/// tela cheia mostra (cobrindo, sem faixas pretas), sem som.
fn make_preview(dir: &Path, name: &str) -> Result<(), String> {
    let out = preview_path(dir, name);
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = out.with_extension("tmp");
    let filter = format!(
        "fps={fps},scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},setsar=1",
        fps = PREVIEW_FPS,
        w = PREVIEW_W,
        h = PREVIEW_H
    );
    let result = tool("ffmpeg")
        .args(["-nostdin", "-v", "error", "-y", "-t"])
        .arg(PREVIEW_SECS.to_string())
        .arg("-i")
        .arg(dir.join(name))
        .args(["-an", "-vf", &filter])
        .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "26"])
        .args(["-pix_fmt", "yuv420p", "-threads", "2", "-f", "mp4"])
        .arg(&tmp)
        .stdin(Stdio::null())
        .output();
    let ok = match result {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(String::from_utf8_lossy(&o.stderr)
            .lines()
            .last()
            .unwrap_or("o ffmpeg falhou")
            .to_string()),
        Err(e) => Err(format!("não consegui rodar o ffmpeg: {}", e)),
    };
    match ok {
        Ok(()) => std::fs::rename(&tmp, &out).map_err(|e| e.to_string()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

// ------------------------------------------------------------ medidas

/// Tamanho do arquivo, resolução, fps e duração de cada vídeo da pasta,
/// medidos em segundo plano (ffprobe), para a galeria mostrar a taxa de bits
/// e marcar os pesados.
pub struct Probes {
    pub dir: PathBuf,
    map: Arc<Mutex<HashMap<String, (u64, crate::ffmpeg::Probe)>>>,
}

impl Probes {
    /// Começa a medir `names`; `repaint` é chamada no fim.
    pub fn start(dir: &Path, names: &[String], repaint: impl Fn() + Send + 'static) -> Self {
        let map: Arc<Mutex<HashMap<String, (u64, crate::ffmpeg::Probe)>>> = Arc::default();
        let (thread_map, thread_dir, names) = (map.clone(), dir.to_path_buf(), names.to_vec());
        std::thread::spawn(move || {
            for_each_parallel(
                &names,
                4,
                || false,
                |name| {
                    let path = thread_dir.join(name);
                    if let Ok(meta) = std::fs::metadata(&path) {
                        let probe = crate::ffmpeg::probe(&path);
                        thread_map
                            .lock()
                            .unwrap()
                            .insert(name.clone(), (meta.len(), probe));
                    }
                },
            );
            repaint();
        });
        Probes {
            dir: dir.to_path_buf(),
            map,
        }
    }

    /// (bytes, medidas) de `name`, se já medido.
    pub fn get(&self, name: &str) -> Option<(u64, crate::ffmpeg::Probe)> {
        self.map.lock().unwrap().get(name).copied()
    }
}

// ------------------------------------------------------------ geração

/// Geração das prévias que faltam, em segundo plano.
pub struct PreviewJob {
    pub dir: PathBuf,
    job: Job<JobState>,
}

#[derive(Default)]
struct JobState {
    done: usize,
    todo: usize,
    /// Prévias prontas ainda não recolhidas por `take_ready`.
    ready: Vec<String>,
    failed: Vec<(String, String)>,
    finished: bool,
}

impl PreviewJob {
    /// Gera as prévias que faltam (ou estão velhas) entre `names`. Devolve
    /// `None` se não falta nenhuma. Descartar o trabalho para a geração
    /// (as prévias em andamento terminam).
    pub fn start_missing(dir: &Path, names: &[String]) -> Option<Self> {
        let todo: Vec<String> = names
            .iter()
            .filter(|n| !has_preview(dir, n))
            .cloned()
            .collect();
        if todo.is_empty() {
            return None;
        }
        let state = JobState {
            todo: todo.len(),
            ..Default::default()
        };
        let thread_dir = dir.to_path_buf();
        let job = Job::spawn(state, move |worker| {
            if !crate::ffmpeg::available() {
                let error = format!("Sem ffmpeg. {}", crate::ffmpeg::missing_hint());
                worker.with(|st| {
                    st.failed.push((String::new(), error));
                    st.finished = true;
                });
                return;
            }
            // Cada ffmpeg usa 2 threads
            let workers = std::thread::available_parallelism()
                .map(|n| n.get() / 2)
                .unwrap_or(2);
            for_each_parallel(
                &todo,
                workers,
                || worker.cancelled(),
                |name| {
                    let result = make_preview(&thread_dir, name);
                    worker.with(|st| {
                        st.done += 1;
                        match result {
                            Ok(()) => st.ready.push(name.clone()),
                            Err(e) => st.failed.push((name.clone(), e)),
                        }
                    });
                },
            );
            worker.with(|st| st.finished = true);
        });
        Some(PreviewJob {
            dir: dir.to_path_buf(),
            job,
        })
    }

    /// (feitas, total).
    pub fn progress(&self) -> (usize, usize) {
        self.job.with(|st| (st.done, st.todo))
    }

    /// Prévias que ficaram prontas desde a última chamada.
    pub fn take_ready(&self) -> Vec<String> {
        self.job.with(|st| std::mem::take(&mut st.ready))
    }

    /// Terminou: devolve as falhas (nome, erro).
    pub fn finished(&self) -> Option<Vec<(String, String)>> {
        self.job.with(|st| st.finished.then(|| st.failed.clone()))
    }
}

/// Um quadrinho tocando: um ffmpeg decodifica a prévia em loop, já no tamanho
/// do quadrinho, e uma thread entrega os quadros no ritmo do vídeo.
struct Decoder {
    /// Quadro mais novo ainda não enviado para a textura.
    slot: Arc<Mutex<Option<Vec<u8>>>>,
    slow: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    child: Option<Child>,
    texture: Option<egui::TextureHandle>,
}

impl Decoder {
    fn start(path: &Path, size: [usize; 2], slow: bool) -> Self {
        let slot = Arc::new(Mutex::new(None));
        let slow = Arc::new(AtomicBool::new(slow));
        let stop = Arc::new(AtomicBool::new(false));
        let child = tool("ffmpeg")
            .args(["-nostdin", "-v", "error", "-stream_loop", "-1", "-i"])
            .arg(path)
            .args(["-an", "-vf", &format!("scale={}:{}", size[0], size[1])])
            .args(["-threads", "1", "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok();
        let mut decoder = Decoder {
            slot: slot.clone(),
            slow: slow.clone(),
            stop: stop.clone(),
            child,
            texture: None,
        };
        let Some(mut out) = decoder.child.as_mut().and_then(|c| c.stdout.take()) else {
            return decoder;
        };
        let frame_len = size[0] * size[1] * 4;
        std::thread::spawn(move || {
            let mut due = Instant::now();
            loop {
                let mut buf = vec![0u8; frame_len];
                if stop.load(Ordering::Relaxed) || out.read_exact(&mut buf).is_err() {
                    break;
                }
                let factor = if slow.load(Ordering::Relaxed) {
                    2.0
                } else {
                    1.0
                };
                let now = Instant::now();
                if due > now {
                    std::thread::sleep(due - now);
                } else if now - due > Duration::from_millis(250) {
                    // Atrasou muito (ex.: máquina ocupada): retoma daqui
                    due = now;
                }
                due += Duration::from_secs_f64(factor / PREVIEW_FPS);
                *slot.lock().unwrap() = Some(buf);
            }
        });
        decoder
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Os quadrinhos tocando na página atual da galeria.
pub struct Gallery {
    pub dir: PathBuf,
    /// Vídeos com prévia pronta.
    ready: HashSet<String>,
    decoders: HashMap<String, Decoder>,
    /// Tamanho em que os quadrinhos são decodificados.
    size: [usize; 2],
}

impl Gallery {
    pub fn new(dir: &Path, names: &[String]) -> Self {
        Gallery {
            dir: dir.to_path_buf(),
            ready: names
                .iter()
                .filter(|n| has_preview(dir, n))
                .cloned()
                .collect(),
            decoders: HashMap::new(),
            size: [PREVIEW_W, PREVIEW_H],
        }
    }

    pub fn mark_ready(&mut self, name: String) {
        self.ready.insert(name);
    }

    pub fn is_ready(&self, name: &str) -> bool {
        self.ready.contains(name)
    }

    /// Tamanho de decodificação para quadrinhos de `cell_px` pixels de
    /// largura: não maior que a prévia, em passos de 32 (para não recomeçar a
    /// cada pixel ao redimensionar a janela).
    pub fn decode_size(cell_px: f32) -> [usize; 2] {
        let w = ((cell_px / 32.0).ceil() as usize * 32).clamp(MIN_DECODE_W, PREVIEW_W);
        [w, w * 9 / 16]
    }

    /// Toca os vídeos `wanted` (nome, devagar) e para os outros. Envia para as
    /// texturas os quadros novos.
    pub fn sync(&mut self, ctx: &egui::Context, wanted: &[(String, bool)], size: [usize; 2]) {
        if size != self.size {
            self.decoders.clear();
            self.size = size;
        }
        self.decoders
            .retain(|name, _| wanted.iter().any(|(n, _)| n == name));
        for (name, slow) in wanted {
            if !self.ready.contains(name) {
                continue;
            }
            let decoder = self.decoders.entry(name.clone()).or_insert_with(|| {
                Decoder::start(&preview_path(&self.dir, name), self.size, *slow)
            });
            decoder.slow.store(*slow, Ordering::Relaxed);
            let Some(buf) = decoder.slot.lock().unwrap().take() else {
                continue;
            };
            let image = egui::ColorImage::from_rgba_unmultiplied(self.size, &buf);
            match &mut decoder.texture {
                Some(t) => t.set(image, egui::TextureOptions::LINEAR),
                None => {
                    decoder.texture = Some(ctx.load_texture(
                        format!("galeria-{}", name),
                        image,
                        egui::TextureOptions::LINEAR,
                    ))
                }
            }
        }
    }

    /// Textura do quadrinho de `name`, quando já tem quadro.
    pub fn texture(&self, name: &str) -> Option<(egui::TextureId, egui::Vec2)> {
        let t = self.decoders.get(name)?.texture.as_ref()?;
        Some((t.id(), t.resolution_vec2()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tamanho_de_decodificacao() {
        assert_eq!(Gallery::decode_size(900.0), [480, 270]);
        assert_eq!(Gallery::decode_size(230.0), [256, 144]);
        assert_eq!(Gallery::decode_size(10.0), [128, 72]);
    }

    #[test]
    fn apaga_so_as_previas_sem_video() {
        let dir = std::env::temp_dir().join(format!("vc-orfas-{}", std::process::id()));
        let previews = dir.join(PREVIEW_DIR);
        std::fs::create_dir_all(&previews).unwrap();
        std::fs::write(dir.join("fica.mp4"), b"1").unwrap();
        for f in [
            "fica (mp4) - previa.mp4",
            "sumiu (mp4) - previa.mp4",
            "sumiu (mov) - previa.tmp",
            "fica.mp4.mp4",
            "outro.txt",
        ] {
            std::fs::write(previews.join(f), b"1").unwrap();
        }
        assert_eq!(remove_orphan_previews(&dir), 3);
        let mut left: Vec<_> = std::fs::read_dir(&previews)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["fica (mp4) - previa.mp4", "outro.txt"]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn previa_usa_o_nome_completo() {
        let p = preview_path(Path::new("/v"), "a.mov");
        assert!(p.ends_with(".previas/a (mov) - previa.mp4"));
        // Ida e volta, também com parênteses e pontos no nome
        for name in ["fogo.mp4", "fogo.avi", "luz (2).azul.mkv", "sem extensao"] {
            let p = preview_path(Path::new("/v"), name);
            let file = p.file_name().unwrap().to_string_lossy().into_owned();
            assert_eq!(video_of_preview(&file).as_deref(), Some(name), "{file}");
        }
    }
}
