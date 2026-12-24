//! Shift+C: grava uma cópia mais leve do vídeo atual, ao lado dele:
//! `fogo.mp4` → `fogo_compressed.mp4`. Mesma resolução e fps, sem som,
//! recomprimido em H.264 (CRF 20, margem folgada: sem diferença visível na
//! projeção). Alguns sites entregam vídeos com 15 Mbps ou mais, pesados para
//! guardar e para tocar; a cópia costuma ficar com um terço do tamanho.
//!
//! Shift+S: grava uma cópia sem som (`fogo.mp4` → `fogo_muted.mp4`). A imagem
//! é copiada como está, sem recomprimir: leva um instante e não perde nada.
//! Para vídeos com música, que no culto tocariam junto com a banda.
//!
//! O original não é tocado: dá para comparar os dois na projeção e apagar o
//! que não servir.

use crate::ffmpeg::{duration, tool};
use crate::jobs::Job;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex};

/// O que a cópia muda no vídeo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Shift+C: recomprime, mais leve (e sem som).
    Compress,
    /// Shift+S: só tira o som, copiando a imagem como está.
    Mute,
}

impl Kind {
    /// Final do nome da cópia, antes da extensão.
    pub fn suffix(self) -> &'static str {
        match self {
            Kind::Compress => "_compressed",
            Kind::Mute => "_muted",
        }
    }

    /// "Comprimindo fogo.mp4", "Tirando o som de fogo.mp4".
    pub fn doing(self, name: &str) -> String {
        match self {
            Kind::Compress => format!("Comprimindo {name}"),
            Kind::Mute => format!("Tirando o som de {name}"),
        }
    }
}

/// Nome da cópia: `fogo.mov` → `fogo_compressed.mp4` (comprimida, sempre
/// mp4) ou `fogo_muted.mov` (sem som, no formato do original).
pub fn output_name(kind: Kind, name: &str) -> String {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((base, ext)) if !base.is_empty() => (base, ext),
        _ => (name, "mp4"),
    };
    let ext = if kind == Kind::Compress { "mp4" } else { ext };
    format!("{stem}{}.{ext}", kind.suffix())
}

/// O vídeo já é uma cópia desse tipo.
pub fn is_output(kind: Kind, name: &str) -> bool {
    Path::new(name)
        .file_stem()
        .is_some_and(|s| s.to_string_lossy().ends_with(kind.suffix()))
}

/// O formato do ffmpeg para a extensão (o arquivo temporário termina em
/// `.tmp`, então o ffmpeg não adivinha).
fn format_for(name: &str) -> &'static str {
    match name
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("mov") => "mov",
        Some("mkv") => "matroska",
        Some("webm") => "webm",
        Some("avi") => "avi",
        _ => "mp4",
    }
}

/// Uma compressão rodando em segundo plano. Descartá-la para o ffmpeg e apaga
/// o arquivo pela metade.
pub struct CompressJob {
    pub kind: Kind,
    pub dir: PathBuf,
    /// O vídeo original e o nome da cópia.
    pub source: String,
    pub output: String,
    job: Job<State>,
    /// O ffmpeg rodando (para ser parado de fora).
    child: Arc<Mutex<Option<Child>>>,
    tmp: PathBuf,
}

#[derive(Default)]
struct State {
    /// De 0 a 1 (0 enquanto não se sabe a duração).
    progress: f32,
    result: Option<Result<(), String>>,
}

impl CompressJob {
    /// Começa a gravar a cópia de `name` (na pasta `dir`). `repaint` é
    /// chamada a cada avanço e no fim.
    pub fn start(kind: Kind, dir: &Path, name: &str, repaint: impl Fn() + Send + 'static) -> Self {
        let output = output_name(kind, name);
        let format = format_for(&output);
        let source_path = dir.join(name);
        let final_path = dir.join(&output);
        // Extensão que a lista de vídeos ignora, enquanto não termina
        let tmp = dir.join(format!("{output}.tmp"));
        let child: Arc<Mutex<Option<Child>>> = Arc::default();
        let thread_child = child.clone();
        let thread_tmp = tmp.clone();
        let job = Job::spawn(State::default(), move |worker| {
            let result = run(
                kind,
                format,
                &source_path,
                &thread_tmp,
                &thread_child,
                |p| {
                    worker.with(|st| st.progress = p);
                    repaint();
                },
            )
            .and_then(|()| {
                if final_path.exists() {
                    return Err(format!(
                        "já existe um {}",
                        final_path.file_name().unwrap_or_default().to_string_lossy()
                    ));
                }
                std::fs::rename(&thread_tmp, &final_path).map_err(|e| e.to_string())
            });
            if result.is_err() {
                let _ = std::fs::remove_file(&thread_tmp);
            }
            worker.with(|st| st.result = Some(result));
            repaint();
        });
        CompressJob {
            kind,
            dir: dir.to_path_buf(),
            source: name.to_string(),
            output,
            job,
            child,
            tmp,
        }
    }

    /// Quanto já foi feito, de 0 a 1.
    pub fn progress(&self) -> f32 {
        self.job.with(|st| st.progress)
    }

    /// O resultado, quando terminar.
    pub fn take_result(&self) -> Option<Result<(), String>> {
        self.job.with(|st| st.result.take())
    }
}

impl Drop for CompressJob {
    fn drop(&mut self) {
        let running = self.job.with(|st| st.result.is_none());
        if let Some(mut child) = self.child.lock().unwrap().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if running {
            let _ = std::fs::remove_file(&self.tmp);
        }
    }
}

/// Roda o ffmpeg de `source` para `tmp`, avisando o progresso (0 a 1).
fn run(
    kind: Kind,
    format: &str,
    source: &Path,
    tmp: &Path,
    child_slot: &Mutex<Option<Child>>,
    progress: impl Fn(f32),
) -> Result<(), String> {
    if !crate::ffmpeg::available() {
        return Err(format!("Sem ffmpeg. {}", crate::ffmpeg::missing_hint()));
    }
    let total = duration(source);
    // Metade dos núcleos: o vídeo continua tocando liso enquanto comprime
    let threads = std::thread::available_parallelism()
        .map(|n| (n.get() / 2).max(1))
        .unwrap_or(2);
    let mut cmd = tool("ffmpeg");
    cmd.args(["-nostdin", "-v", "error", "-y", "-i"])
        .arg(source);
    match kind {
        Kind::Compress => {
            cmd
                // Largura e altura pares (exigência do yuv420p); o resto como veio
                .args(["-an", "-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2"])
                .args(["-c:v", "libx264", "-preset", "medium", "-crf", "20"])
                .args(["-pix_fmt", "yuv420p", "-movflags", "+faststart"])
                .args(["-threads", &threads.to_string()]);
        }
        Kind::Mute => {
            // Só a imagem (a primeira trilha de vídeo), copiada como está
            cmd.args(["-map", "0:v:0", "-c", "copy", "-an"]);
            if matches!(format, "mp4" | "mov") {
                cmd.args(["-movflags", "+faststart"]);
            }
        }
    }
    let mut child = cmd
        .args(["-progress", "pipe:1", "-nostats", "-f", format])
        .arg(tmp)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("não consegui rodar o ffmpeg: {e}"))?;
    let stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    *child_slot.lock().unwrap() = Some(child);

    // As mensagens de erro são lidas à parte, para o ffmpeg não travar
    // esperando alguém ler
    let errors = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(e) = stderr.as_mut() {
            let _ = e.read_to_string(&mut text);
        }
        text
    });
    // Linhas "out_time_us=12345678" (microssegundos já gravados)
    for line in stdout.into_iter().flat_map(|o| BufReader::new(o).lines()) {
        let Ok(line) = line else { break };
        let micros = line
            .strip_prefix("out_time_us=")
            .or_else(|| line.strip_prefix("out_time_ms="))
            .and_then(|v| v.trim().parse::<f64>().ok());
        if let (Some(us), Some(total)) = (micros, total) {
            progress((us / 1e6 / total).clamp(0.0, 1.0) as f32);
        }
    }
    let errors = errors.join().unwrap_or_default();
    // Parado de fora (o slot já está vazio): não é erro de compressão
    let Some(mut child) = child_slot.lock().unwrap().take() else {
        return Err("cancelado".into());
    };
    let status = child.wait().map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(errors
            .lines()
            .last()
            .unwrap_or("o ffmpeg falhou")
            .to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nome_da_copia() {
        let c = Kind::Compress;
        assert_eq!(
            output_name(c, "Radiant_Forest_HD.mp4"),
            "Radiant_Forest_HD_compressed.mp4"
        );
        assert_eq!(output_name(c, "fogo.mov"), "fogo_compressed.mp4");
        assert_eq!(output_name(c, "a.b.webm"), "a.b_compressed.mp4");
        assert_eq!(output_name(c, "semextensao"), "semextensao_compressed.mp4");
        assert!(is_output(c, "fogo_compressed.mp4"));
        assert!(!is_output(c, "fogo.mp4"));
        assert!(!is_output(c, "compressed.mp4"));
        // Sem som: mesma extensão do original
        let m = Kind::Mute;
        assert_eq!(output_name(m, "Raio2.mp4"), "Raio2_muted.mp4");
        assert_eq!(output_name(m, "fogo.mov"), "fogo_muted.mov");
        assert!(is_output(m, "Raio2_muted.mp4"));
        assert!(!is_output(m, "Raio2_compressed.mp4"));
        assert_eq!(format_for("a_muted.mkv"), "matroska");
        assert_eq!(format_for("a_muted.MOV"), "mov");
    }

    /// Comprime um vídeo de teste de 2 s gerado pelo ffmpeg (pulado sem ffmpeg).
    #[test]
    fn comprime_de_verdade() {
        if !crate::ffmpeg::available() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("vc-comprime-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let made = tool("ffmpeg")
            .args(["-nostdin", "-v", "error", "-f", "lavfi"])
            .args(["-i", "testsrc=duration=2:size=321x241:rate=30"])
            .args(["-c:v", "libx264", "-crf", "0"])
            .arg(dir.join("teste.mp4"))
            .status()
            .unwrap();
        assert!(made.success());
        let job = CompressJob::start(Kind::Compress, &dir, "teste.mp4", || {});
        let result = loop {
            if let Some(r) = job.take_result() {
                break r;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        assert_eq!(result, Ok(()));
        assert!(job.progress() > 0.9);
        let out = dir.join("teste_compressed.mp4");
        assert!(out.is_file());
        assert!(!dir.join("teste_compressed.mp4.tmp").exists());
        assert!(duration(&out).is_some_and(|d| (d - 2.0).abs() < 0.2));
        drop(job);
        // Descartar depois de pronto não apaga nada
        assert!(out.is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Tira o som de um vídeo de teste com som: a imagem fica igual.
    #[test]
    fn tira_o_som_de_verdade() {
        if !crate::ffmpeg::available() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("vc-mudo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let made = tool("ffmpeg")
            .args(["-nostdin", "-v", "error", "-f", "lavfi"])
            .args(["-i", "testsrc=duration=2:size=320x240:rate=30"])
            .args(["-f", "lavfi", "-i", "sine=frequency=440:duration=2"])
            .args(["-c:v", "libx264", "-c:a", "aac", "-shortest"])
            .arg(dir.join("com som.mp4"))
            .status()
            .unwrap();
        assert!(made.success());
        assert!(crate::ffmpeg::probe(&dir.join("com som.mp4")).audio);
        let job = CompressJob::start(Kind::Mute, &dir, "com som.mp4", || {});
        let result = loop {
            if let Some(r) = job.take_result() {
                break r;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        assert_eq!(result, Ok(()));
        let out = crate::ffmpeg::probe(&dir.join("com som_muted.mp4"));
        assert!(!out.audio);
        assert_eq!(out.size, Some((320, 240)));
        assert!(out.duration.is_some_and(|d| (d - 2.0).abs() < 0.2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Descartar no meio para o ffmpeg e apaga o arquivo pela metade.
    #[test]
    fn cancelar_apaga_o_temporario() {
        if !crate::ffmpeg::available() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("vc-cancela-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let made = tool("ffmpeg")
            .args(["-nostdin", "-v", "error", "-f", "lavfi"])
            .args(["-i", "testsrc=duration=60:size=1920x1080:rate=30"])
            .args(["-c:v", "libx264", "-preset", "ultrafast"])
            .arg(dir.join("longo.mp4"))
            .status()
            .unwrap();
        assert!(made.success());
        let job = CompressJob::start(Kind::Compress, &dir, "longo.mp4", || {});
        let tmp = dir.join("longo_compressed.mp4.tmp");
        for _ in 0..100 {
            if tmp.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        drop(job);
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(!tmp.exists());
        assert!(!dir.join("longo_compressed.mp4").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
