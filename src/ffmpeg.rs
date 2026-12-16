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

/// O ffmpeg e o ffprobe podem ser executados.
pub fn available() -> bool {
    ["ffmpeg", "ffprobe"]
        .iter()
        .all(|t| tool(t).arg("-version").output().is_ok())
}

/// Como resolver a falta do ffmpeg, para completar uma mensagem de erro.
pub fn missing_hint() -> &'static str {
    if cfg!(windows) {
        "Coloque o ffmpeg.exe e o ffprobe.exe na pasta do video-curator.exe \
         (ou na subpasta ffmpeg dela), ou instale o ffmpeg."
    } else {
        "Instale o ffmpeg (no Ubuntu: sudo apt install ffmpeg)."
    }
}
