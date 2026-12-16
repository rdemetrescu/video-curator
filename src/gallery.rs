//! Galeria (V): uma grade com vários vídeos tocando ao mesmo tempo.
//!
//! Tocar os originais em grade não dá: cada um é decodificado inteiro (1080p,
//! 1440p...) mesmo que apareça pequeno, e 16 juntos já não acompanham. Por isso
//! cada vídeo ganha uma prévia: uma cópia pequena (480x270, 10 s) feita uma vez
//! com o ffmpeg e guardada em `.previas/` na pasta dos vídeos. Cada quadrinho
//! visível toca a sua prévia em loop por um processo ffmpeg que entrega os
//! quadros prontos (RGBA) para uma textura.

use crate::colors::tool;
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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

/// Prévia de `name`: `.previas/<nome completo>.mp4` (o nome completo evita
/// conflito entre `a.mp4` e `a.mov`).
pub fn preview_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(PREVIEW_DIR).join(format!("{}.mp4", name))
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

// ------------------------------------------------------------ geração

/// Geração das prévias que faltam, em segundo plano.
pub struct PreviewJob {
    pub dir: PathBuf,
    shared: Arc<Mutex<JobState>>,
    cancel: Arc<AtomicBool>,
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
    /// `None` se não falta nenhuma.
    pub fn start_missing(dir: &Path, names: &[String]) -> Option<Self> {
        let todo: Vec<String> = names
            .iter()
            .filter(|n| !has_preview(dir, n))
            .cloned()
            .collect();
        if todo.is_empty() {
            return None;
        }
        let shared = Arc::new(Mutex::new(JobState {
            todo: todo.len(),
            ..Default::default()
        }));
        let cancel = Arc::new(AtomicBool::new(false));
        let (thread_dir, thread_shared, thread_cancel) =
            (dir.to_path_buf(), shared.clone(), cancel.clone());
        std::thread::spawn(move || {
            if !crate::colors::ffmpeg_available() {
                let hint = if cfg!(windows) {
                    "coloque o ffmpeg.exe na pasta do video-curator.exe"
                } else {
                    "instale o ffmpeg (no Ubuntu: sudo apt install ffmpeg)"
                };
                let mut st = thread_shared.lock().unwrap();
                st.failed
                    .push((String::new(), format!("Sem ffmpeg: {}", hint)));
                st.finished = true;
                return;
            }
            // Cada ffmpeg usa 2 threads
            let workers = std::thread::available_parallelism()
                .map(|n| n.get() / 2)
                .unwrap_or(2)
                .clamp(1, todo.len());
            let next = AtomicUsize::new(0);
            std::thread::scope(|s| {
                for _ in 0..workers {
                    s.spawn(|| loop {
                        if thread_cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(name) = todo.get(i) else {
                            break;
                        };
                        let result = make_preview(&thread_dir, name);
                        let mut st = thread_shared.lock().unwrap();
                        st.done += 1;
                        match result {
                            Ok(()) => st.ready.push(name.clone()),
                            Err(e) => st.failed.push((name.clone(), e)),
                        }
                    });
                }
            });
            thread_shared.lock().unwrap().finished = true;
        });
        Some(PreviewJob {
            dir: dir.to_path_buf(),
            shared,
            cancel,
        })
    }

    /// (feitas, total).
    pub fn progress(&self) -> (usize, usize) {
        let st = self.shared.lock().unwrap();
        (st.done, st.todo)
    }

    /// Prévias que ficaram prontas desde a última chamada.
    pub fn take_ready(&self) -> Vec<String> {
        std::mem::take(&mut self.shared.lock().unwrap().ready)
    }

    /// Terminou: devolve as falhas (nome, erro).
    pub fn finished(&self) -> Option<Vec<(String, String)>> {
        let st = self.shared.lock().unwrap();
        st.finished.then(|| st.failed.clone())
    }
}

impl Drop for PreviewJob {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

// ------------------------------------------------------------ reprodução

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
    fn previa_usa_o_nome_completo() {
        let p = preview_path(Path::new("/v"), "a.mov");
        assert!(p.ends_with(".previas/a.mov.mp4"));
    }
}
