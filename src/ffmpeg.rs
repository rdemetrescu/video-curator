//! O ffmpeg e o ffprobe, usados pela análise de cores e pelas prévias da
//! galeria: onde encontrá-los e o que dizer quando faltam.

use std::path::PathBuf;
use std::process::Command;

/// `ffmpeg`/`ffprobe`: o que estiver ao lado do executável do app ou na
/// subpasta `ffmpeg` dele (é assim que o pacote do Windows os leva); senão, o
/// do PATH. No Windows, sem abrir uma janela de console a cada chamada.
pub fn tool(name: &str) -> Command {
    let beside = std::env::current_exe().ok().and_then(|exe| {
        let dir = exe.parent()?;
        [dir.to_path_buf(), dir.join("ffmpeg")]
            .into_iter()
            .map(|d| d.join(name).with_extension(std::env::consts::EXE_EXTENSION))
            .find(|p| p.is_file())
    });
    #[allow(unused_mut)]
    let mut cmd = Command::new(beside.unwrap_or_else(|| PathBuf::from(name)));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Duração do vídeo em segundos, pelo ffprobe.
pub fn duration(path: &std::path::Path) -> Option<f64> {
    let out = tool("ffprobe")
        .args(["-v", "error", "-show_entries", "format=duration"])
        .args(["-of", "default=nw=1:nk=1"])
        .arg(path)
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .ok()
        .filter(|d: &f64| *d > 0.0)
}

/// Resolução, fps e duração de um vídeo, pelo ffprobe.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Probe {
    /// Largura × altura do vídeo como gravado (sem a rotação).
    pub size: Option<(i32, i32)>,
    pub fps: Option<f64>,
    pub duration: Option<f64>,
}

pub fn probe(path: &std::path::Path) -> Probe {
    let Ok(out) = tool("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0"])
        .args([
            "-show_entries",
            "stream=width,height,avg_frame_rate:format=duration",
        ])
        .args(["-of", "default=nw=1"])
        .arg(path)
        .stdin(std::process::Stdio::null())
        .output()
    else {
        return Probe::default();
    };
    parse_probe(&String::from_utf8_lossy(&out.stdout))
}

/// Lê as linhas "width=1920", "avg_frame_rate=30000/1001", "duration=18.7".
fn parse_probe(text: &str) -> Probe {
    let mut p = Probe::default();
    let (mut w, mut h) = (None, None);
    for line in text.lines() {
        let Some((key, value)) = line.trim().split_once('=') else {
            continue;
        };
        match key {
            "width" => w = value.parse::<i32>().ok(),
            "height" => h = value.parse::<i32>().ok(),
            "avg_frame_rate" => {
                p.fps = value.split_once('/').and_then(|(n, d)| {
                    let (n, d) = (n.parse::<f64>().ok()?, d.parse::<f64>().ok()?);
                    (n > 0.0 && d > 0.0).then(|| n / d)
                })
            }
            "duration" => p.duration = value.parse::<f64>().ok().filter(|d| *d > 0.0),
            _ => {}
        }
    }
    p.size = w.zip(h).filter(|(w, h)| *w > 0 && *h > 0);
    p
}

/// O ffmpeg e o ffprobe podem ser executados.
pub fn available() -> bool {
    ["ffmpeg", "ffprobe"]
        .iter()
        .all(|t| tool(t).arg("-version").output().is_ok())
}

/// Como resolver a falta do ffmpeg, para completar uma mensagem de erro.
pub fn missing_hint() -> &'static str {
    if cfg!(windows) {
        "Coloque o ffmpeg.exe e o ffprobe.exe na pasta do video-loop-curator.exe \
         (ou na subpasta ffmpeg dela), ou instale o ffmpeg."
    } else {
        "Instale o ffmpeg (no Ubuntu: sudo apt install ffmpeg)."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_o_ffprobe() {
        let p =
            parse_probe("width=1920\nheight=1080\navg_frame_rate=30000/1001\nduration=18.700000\n");
        assert_eq!(p.size, Some((1920, 1080)));
        assert!((p.fps.unwrap() - 29.97).abs() < 0.01);
        assert_eq!(p.duration, Some(18.7));
        let empty = parse_probe("avg_frame_rate=0/0\nduration=N/A\n");
        assert_eq!(empty, Probe::default());
    }
}
