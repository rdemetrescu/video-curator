// No Windows o app abre sem a janela preta do console (é usado com dois
// cliques); quem roda pelo terminal com opções reaproveita o console de lá.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod aspect;
mod colors;
mod curation;
mod ffmpeg;
mod filters;
mod folder;
mod fonts;
mod gallery;
mod jobs;
mod monitors;
mod player;
mod state;
mod style;
mod view;

use std::{env, path::PathBuf, process};

fn print_help() {
    println!(
        "Uso: video-curator [PASTA] [opções]

Sem opções, abre o curador numa janela nativa. Sem PASTA, usa a última pasta
aberta ou pergunta qual é (P troca a pasta com o app aberto).

Teclas:
  ← →     Trocar vídeo           Espaço  Selecionar      X  Marcar para excluir
  E D C B Tags escurecer/devagar/contador/letra-preta (letra preta neste vídeo)
  ↑ ↓     Estilo da letra        F       Fonte da letra
  Shift+T Editar o texto (slides)  T  Próximo slide  Ctrl+T  Liga/desliga o temporizador
  H       Modo de exibição       M       Monitores       F11  Projetar/parar
          (com a janela de monitores aberta, 1 2 3… ligam/desligam cada monitor)
  P       Trocar a pasta dos vídeos
  S       Vídeo preenchendo a tela (corta o que sobra) ↔ no tamanho original
          (na proporção dele, sem ampliar; reduzido se não couber; bordas pretas)
  Shift   (segurado) espia indicadores e informações nos modos mais limpos do H
  Ctrl+M  Diagnóstico das telas: cada uma mostra o monitor, a resolução e a
          proporção dela, e as do vídeo para comparar (Ctrl+M ou Esc sai)
  V       Filtros: avaliação, tipo e cor (↑ ↓ escolhem a cor; o botão
          \"Analisar as cores\" prepara o filtro de cor)
  Shift+V Desliga todos os filtros
  A       Filtro de avaliação: todos → favoritos → excluídos → não avaliados
  Shift+C Filtro de tipo: todos → fundos → contadores
  Shift+X Apagar os excluídos (vão para a lixeira)
  G       Galeria: grade com vários vídeos (setas escolhem, Enter abre,
          PageUp/PageDown página, Home/End primeiro/último, + − tamanho
          da grade, Esc ou G volta)
  L       Esconde/mostra a letra
  Esc  Sai do diagnóstico das telas; fecha a janela aberta
       (fonte/texto/filtros/monitores/apagar); senão sai
       da galeria (ou volta a ela); senão para a projeção
  Alt+F4  Fecha o app (de qualquer tela, inclusive do projetor)
  Na janela de fonte (F): ↑ ↓ percorrem as fontes, ← → tamanho da letra

Opções:
  --purge     Apaga DE VEZ os vídeos marcados com \"excluir\" e remove do
              {f} as entradas de vídeos que não existem mais
  -y, --yes   Não pede confirmação (usar com --purge)
  --analisar  Analisa as cores dos vídeos (precisa do ffmpeg) e grava em
              {a}; só analisa de novo os vídeos novos ou alterados
  -h, --help  Mostra esta ajuda",
        f = curation::CURATION_FILE,
        a = colors::ANALYSIS_FILE
    );
}

/// No Windows, liga a saída de texto ao console de quem chamou (cmd ou
/// PowerShell), para --help, --purge e --analisar mostrarem o progresso.
#[cfg(windows)]
fn attach_console() {
    use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn main() {
    #[cfg(windows)]
    if env::args().len() > 1 {
        attach_console();
    }
    let mut dir_arg: Option<String> = None;
    let mut purge = false;
    let mut analyze = false;
    let mut yes = false;
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--purge" => purge = true,
            "--analisar" => analyze = true,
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

    // Pasta: a do argumento; senão a última usada; senão pergunta
    let chosen = match &dir_arg {
        Some(d) => PathBuf::from(d),
        None => match folder::remembered().or_else(|| folder::pick(None)) {
            Some(d) => d,
            None => {
                eprintln!("Nenhuma pasta de vídeos escolhida.");
                return;
            }
        },
    };
    // absolute (e não canonicalize): no Windows, canonicalize devolve
    // caminhos \\?\C:\... que atrapalham a exibição e o mpv
    let video_dir = match std::path::absolute(&chosen) {
        Ok(d) if d.is_dir() => d,
        _ => {
            eprintln!("Pasta de vídeos inválida: {}", chosen.display());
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
    if analyze {
        let videos = curation::list_video_names(&video_dir);
        process::exit(colors::run_analysis(&video_dir, &videos));
    }

    folder::remember(&video_dir);
    println!("📂 Lendo vídeos de: {:?}", video_dir);
    println!(
        "📝 Marcações em: {:?}",
        video_dir.join(curation::CURATION_FILE)
    );

    let analysis = colors::Analysis::load(&video_dir);
    let state = state::AppState::new(video_dir, curation)
        .with_style(style::load())
        .with_analysis(analysis);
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
