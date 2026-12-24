//! Abre o gerenciador de arquivos do sistema na pasta dos vídeos, com os
//! vídeos escolhidos já selecionados (Ctrl+Clique: o vídeo; Shift+Clique: os que
//! passam pelos filtros), por exemplo para arrastá-los para o Holyrics.
//!
//! - Windows: `SHOpenFolderAndSelectItems`, a função do Explorer que seleciona
//!   vários itens numa janela só (o `explorer /select` aceita um só).
//! - Linux: `org.freedesktop.FileManager1.ShowItems` pelo `gdbus` (Nautilus,
//!   Dolphin, Nemo...). Sem ele, abre só a pasta com o `xdg-open`. O Nautilus
//!   (GNOME) abre uma janela para cada arquivo, pelo ShowItems e também pelo
//!   `nautilus --select`: com ele, vários vídeos abrem só a pasta.
//!
//! Roda numa thread: o Explorer pode levar um tempo para marcar muitos itens.

use std::path::{Path, PathBuf};

/// Mostra `paths` (todos da mesma pasta) selecionados no gerenciador de
/// arquivos. Não bloqueia; problemas vão para o terminal.
pub fn reveal(paths: Vec<PathBuf>) {
    if paths.is_empty() {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("mostrar-arquivos".into())
        .spawn(move || {
            if let Err(e) = show(&paths) {
                eprintln!("⚠️  Não deu para mostrar os arquivos: {e}");
            }
        });
    if let Err(e) = spawned {
        eprintln!("⚠️  {e}");
    }
}

/// O gerenciador de arquivos mostra vários arquivos selecionados numa
/// janela só? (Se não, [`reveal`] com mais de um abre só a pasta.)
pub fn selects_many() -> bool {
    #[cfg(windows)]
    return true;
    #[cfg(not(windows))]
    return !default_is_nautilus();
}

/// O gerenciador padrão é o Nautilus? Lido uma vez (`xdg-mime`).
#[cfg(not(windows))]
fn default_is_nautilus() -> bool {
    static NAUTILUS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *NAUTILUS.get_or_init(|| {
        std::process::Command::new("xdg-mime")
            .args(["query", "default", "inode/directory"])
            .output()
            .is_ok_and(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .to_lowercase()
                    .contains("nautilus")
            })
    })
}

#[cfg(not(windows))]
fn show(paths: &[PathBuf]) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let dir = paths[0].parent().unwrap_or(Path::new("."));
    let open_dir = || {
        Command::new("xdg-open")
            .arg(dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| format!("xdg-open: {e}"))
            .and_then(|s| {
                s.success()
                    .then_some(())
                    .ok_or_else(|| format!("xdg-open terminou com {s}"))
            })
    };
    if paths.len() > 1 && !selects_many() {
        return open_dir();
    }
    let uris: Vec<String> = paths.iter().map(|p| format!("'{}'", file_uri(p))).collect();
    let shown = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.freedesktop.FileManager1",
            "--object-path",
            "/org/freedesktop/FileManager1",
            "--method",
            "org.freedesktop.FileManager1.ShowItems",
        ])
        .arg(format!("[{}]", uris.join(",")))
        .arg("")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if shown {
        return Ok(());
    }
    // Sem o gdbus ou sem um gerenciador que entenda o ShowItems: só a pasta
    open_dir()
}

/// `file:///...` com os bytes fora do básico em %XX (espaços, acentos e
/// também a aspa simples, que delimita o texto no `gdbus`).
#[cfg(not(windows))]
fn file_uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut uri = String::from("file://");
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            uri.push(b as char);
        } else {
            uri.push_str(&format!("%{b:02X}"));
        }
    }
    uri
}

#[cfg(windows)]
fn show(paths: &[PathBuf]) -> Result<(), String> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "shell32")]
    extern "system" {
        fn SHParseDisplayName(
            name: *const u16,
            bind_ctx: *mut c_void,
            pidl: *mut *mut c_void,
            sfgao_in: u32,
            sfgao_out: *mut u32,
        ) -> i32;
        fn SHOpenFolderAndSelectItems(
            folder: *const c_void,
            count: u32,
            items: *const *const c_void,
            flags: u32,
        ) -> i32;
        fn ILFindLastID(pidl: *const c_void) -> *const c_void;
        fn ILFree(pidl: *mut c_void);
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, coinit: u32) -> i32;
        fn CoUninitialize();
    }
    const COINIT_APARTMENTTHREADED: u32 = 2;

    /// PIDL (o "endereço" do Shell) de um caminho; liberado com ILFree.
    fn pidl_of(path: &Path) -> Option<*mut c_void> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let mut pidl = std::ptr::null_mut();
        // SAFETY: texto terminado em zero; o PIDL devolvido é nosso.
        let hr = unsafe {
            SHParseDisplayName(
                wide.as_ptr(),
                std::ptr::null_mut(),
                &mut pidl,
                0,
                std::ptr::null_mut(),
            )
        };
        (hr >= 0 && !pidl.is_null()).then_some(pidl)
    }

    let dir = paths[0].parent().unwrap_or(Path::new("."));
    // SAFETY: inicializa o COM nesta thread (a nossa), desfeito no fim.
    let com = unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED) };
    let result = (|| {
        let folder =
            pidl_of(dir).ok_or_else(|| "pasta não encontrada pelo Explorer".to_string())?;
        let items: Vec<*mut c_void> = paths.iter().filter_map(|p| pidl_of(p)).collect();
        // Os itens são passados pelo último pedaço do PIDL (relativo à pasta)
        let children: Vec<*const c_void> = items
            .iter()
            // SAFETY: cada PIDL é válido até o ILFree abaixo.
            .map(|&p| unsafe { ILFindLastID(p) })
            .collect();
        // SAFETY: PIDLs válidos durante a chamada.
        let hr = unsafe {
            SHOpenFolderAndSelectItems(folder, children.len() as u32, children.as_ptr(), 0)
        };
        // SAFETY: PIDLs criados por SHParseDisplayName, liberados uma vez.
        unsafe {
            for p in items {
                ILFree(p);
            }
            ILFree(folder);
        }
        if hr >= 0 {
            Ok(())
        } else {
            Err(format!(
                "SHOpenFolderAndSelectItems: erro 0x{:08X}",
                hr as u32
            ))
        }
    })();
    if com >= 0 {
        // SAFETY: pareado com o CoInitializeEx que deu certo.
        unsafe { CoUninitialize() };
    }
    result.or_else(|e| {
        // Plano B: abre só a pasta
        std::process::Command::new("explorer")
            .arg(dir)
            .spawn()
            .map(|_| ())
            .map_err(|e2| format!("{e}; explorer: {e2}"))
    })
}

#[cfg(test)]
mod tests {
    #[cfg(not(windows))]
    #[test]
    fn uri_com_espaco_acento_e_aspa() {
        let uri = super::file_uri(std::path::Path::new("/v/Fundo azul d'água.mp4"));
        assert_eq!(uri, "file:///v/Fundo%20azul%20d%27%C3%A1gua.mp4");
    }
}
