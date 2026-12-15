mod app;
mod curation;
mod fonts;
mod monitors;
mod player;
mod state;
mod style;
mod view;

use std::{env, path::PathBuf, process};

fn print_help() {
    println!(
        "Uso: video-curator [PASTA] [opções]

Sem opções, abre o curador numa janela nativa.

Teclas:
  ← →     Trocar vídeo           Espaço  Selecionar      X  Marcar para excluir
  E D C   Tags escurecer/devagar/contador
  ↑ ↓     Estilo da letra        F       Fonte da letra  B  Letra branca/preta
  Shift+T Editar o texto (slides)  t  Próximo slide  Ctrl+T  Liga/desliga o temporizador
  H       Modo de exibição       M       Monitores       F11  Projetar/parar
  Esc  Fecha a janela aberta (fonte/texto/monitores); senão para a projeção; senão sai do app
  Na janela de fonte (F): ↑ ↓ percorrem as fontes, ← → tamanho da letra

Opções:
  --purge     Apaga do disco os vídeos marcados com \"excluir\" e remove do
              {f} as entradas de vídeos que não existem mais
  -y, --yes   Não pede confirmação (usar com --purge)
  -h, --help  Mostra esta ajuda",
        f = curation::CURATION_FILE
    );
}

fn main() {
    let mut dir_arg: Option<String> = None;
    let mut purge = false;
    let mut yes = false;
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--purge" => purge = true,
            "-y" | "--yes" => yes = true,
            "-h" | "--help" => {
                print_help();
                return;
            }
            a if a.starts_with('-') => {
                eprintln!("Opção desconhecida: {}\n", a);
                print_help();
                process::exit(2);
            }
            a if dir_arg.is_none() => dir_arg = Some(a.to_string()),
            a => {
                eprintln!("Argumento a mais: {}\n", a);
                print_help();
                process::exit(2);
            }
        }
    }

    let dir_arg = dir_arg.unwrap_or_else(|| ".".to_string());
    let video_dir = match PathBuf::from(&dir_arg).canonicalize() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("Pasta de vídeos inválida ({}): {}", dir_arg, e);
            process::exit(2);
        }
    };

    let curation = match curation::load_curation(&video_dir) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", e);
            process::exit(1);
        }
    };

    if purge {
        process::exit(curation::run_purge(&video_dir, curation, yes));
    }

    println!("📂 Lendo vídeos de: {:?}", video_dir);
    println!(
        "📝 Marcações em: {:?}",
        video_dir.join(curation::CURATION_FILE)
    );

    let state = state::AppState::new(video_dir, curation).with_style(style::load());
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Curador de Vídeos - Louvor")
            .with_app_id("video-curator")
            .with_inner_size([1280.0, 720.0]),
        ..Default::default()
    };
    let result = eframe::run_native(
        "Curador de Vídeos - Louvor",
        options,
        Box::new(|cc| Ok(Box::new(app::CuratorApp::new(cc, state)))),
    );
    if let Err(e) = result {
        eprintln!("Erro na interface: {}", e);
        process::exit(1);
    }
}
