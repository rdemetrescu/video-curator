//! Pasta dos vídeos: a última usada fica gravada na configuração, e uma janela
//! nativa (Windows, GNOME, KDE...) permite escolher outra.

use std::path::{Path, PathBuf};

const LAST_FOLDER_FILE: &str = "pasta.txt";

/// Última pasta usada, se ainda existir.
pub fn remembered() -> Option<PathBuf> {
    let path = crate::style::config_dir()?.join(LAST_FOLDER_FILE);
    let text = std::fs::read_to_string(path).ok()?;
    let dir = PathBuf::from(text.trim());
    dir.is_dir().then_some(dir)
}

/// Grava a pasta para a próxima vez (erros só são avisados no terminal).
pub fn remember(dir: &Path) {
    let Some(config) = crate::style::config_dir() else {
        return;
    };
    let result = std::fs::create_dir_all(&config).and_then(|_| {
        std::fs::write(
            config.join(LAST_FOLDER_FILE),
            dir.to_string_lossy().as_bytes(),
        )
    });
    if let Err(e) = result {
        eprintln!("Não foi possível gravar a pasta dos vídeos: {}", e);
    }
}

/// Abre a janela do sistema para escolher a pasta. None se cancelada.
pub fn pick(start: Option<&Path>) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new().set_title("Escolha a pasta dos vídeos");
    if let Some(dir) = start {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_folder()
}
