// No Windows o app abre sem a janela preta do console (é usado com dois
// cliques); quem roda pelo terminal com opções reaproveita o console de lá.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod aspect;
mod colors;
mod compress;
mod curation;
mod ffmpeg;
mod filters;
mod folder;
mod fonts;
mod gallery;
mod jobs;
mod loopcut;
mod monitors;
mod player;
mod reveal;
mod seam;
mod settings;
mod state;
mod style;
mod view;
mod watch;

use std::{env, path::PathBuf, process};

fn print_help() {
    println!(
        "Uso: video-loop-curator [PASTA] [opções]

Sem opções, abre o curador numa janela nativa. Sem PASTA, usa a última pasta
aberta ou pergunta qual é (Ctrl+O troca a pasta com o app aberto).

Teclas:
  ← →     Trocar vídeo           Espaço  Selecionar      x  Marcar para excluir
  e d c b Tags escurecer/devagar/contador/letra-preta (letra preta neste vídeo)
  ↑ ↓     Estilo da letra        l       Esconde/mostra a letra
  t       Menu de texto (aparece na tela; a próxima tecla escolhe):
            e  Editar o texto (Ctrl+S salva, Esc descarta)
            f  Fonte da letra (↑ ↓ percorrem as fontes, ← → tamanho da letra)
            n  Próximo slide     p  Slide anterior (desligam o temporizador)
            t  Liga/desliga o temporizador dos slides
            i  Intervalo dos slides: digite os segundos e Enter (liga o temporizador)
  PgDn PgUp  Próximo / anterior slide (o passador de slides sem fio)
  h       Modo de exibição       m       Monitores       F11  Projetar/parar
          (com a janela de monitores aberta, 1 2 3… ligam/desligam cada monitor)
  Ctrl+O  Trocar a pasta dos vídeos
  Ctrl+Clique  Mostra o vídeo (na galeria, o clicado) no gerenciador de arquivos
  Shift+Clique Mostra os vídeos que passam pelos filtros, todos selecionados
  s       Vídeo preenchendo a tela (corta o que sobra) ↔ no tamanho original
          (na proporção dele, sem ampliar; reduzido se não couber; bordas pretas)
  Shift   (segurado) espia indicadores e informações nos modos mais limpos do h
  Ctrl+M  Diagnóstico das telas: cada uma mostra o monitor, a resolução e a
          proporção dela, e as do vídeo para comparar (Ctrl+M ou Esc sai)
  f       Filtros (avaliação, tipo, emenda do loop e cor). Com a janela
          aberta: a avaliação (todos → favoritos → excluídos → não
          avaliados), t tipo (todos → fundos → contadores), l emenda (todos
          → com corte → sem corte), ↑ ↓ cor
  /       Busca pelo nome (parte do nome, sem ligar para maiúsculas e acentos)
  Shift+F Desliga todos os filtros e a busca
  Shift+C Grava uma cópia mais leve do vídeo atual (mesma resolução e fps)
  Shift+S Grava uma cópia sem som do vídeo atual (a imagem como está)
  p       Barra de progresso embaixo do vídeo (liga/desliga)
  j       Toca a emenda do loop (2 s do fim e 2 s do começo); Esc sai
  Ctrl+,  Configurações: alerta de taxa de bits, análise dos vídeos e decodificação
  Shift+X Apagar os excluídos (vão para a lixeira)
  g       Galeria: grade com vários vídeos (setas escolhem, Enter abre,
          PageUp/PageDown página, Home/End primeiro/último, + − tamanho
          da grade, Esc ou g volta)
  ? F1    Lista de todos os atalhos (teclas e cliques)
  Esc  Sai do diagnóstico das telas; fecha a janela aberta
       (fonte/texto/filtros/monitores/apagar/configurações); sai do
       modo emenda (j); senão sai da galeria (ou volta a ela); senão
       para a projeção

Opções:
  --purge     Apaga DE VEZ os vídeos marcados com \"excluir\" e remove do
              {f} as entradas de vídeos que não existem mais
  -y, --yes   Não pede confirmação (usar com --purge)
  --analisar  Analisa as cores, a emenda do loop e o som dos vídeos (precisa do
              ffmpeg) e grava em {a}; só analisa de novo os vídeos
              novos ou alterados
  --esquecer-pasta
              Abre como na primeira vez, sem pasta: ignora a última
              pasta aberta e não grava a escolhida (a de sempre continua
              gravada)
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
    // Antes de ler qualquer configuração (até a 0.3.1 a pasta era video-curator)
    if let Err(e) = style::migrate_config_dir() {
        eprintln!("⚠️  {}", e);
    }
    let mut dir_arg: Option<String> = None;
    let mut purge = false;
    let mut analyze = false;
    let mut yes = false;
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--purge" => purge = true,
            "--analisar" => analyze = true,
            "--esquecer-pasta" => folder::forget(),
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

    // Pasta: a do argumento; senão a última usada. Na primeira vez, o app
    // abre sem pasta e mostra as boas-vindas (a janela de escolher só abre
    // pelo botão ou pelo Ctrl+O); --purge e --analisar perguntam na hora.
    let chosen = match dir_arg.map(PathBuf::from).or_else(folder::remembered) {
        Some(d) => d,
        None if !(purge || analyze) => {
            run_app(state::AppState::without_folder().with_style(style::load()));
            return;
        }
        None => match folder::pick(None) {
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
    run_app(state);
}

fn run_app(state: state::AppState) {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Curador de Vídeos em Loop")
            .with_app_id("video-loop-curator")
            .with_icon(app::icon())
            .with_inner_size([1280.0, 720.0]),
        ..Default::default()
    };
    let result = eframe::run_native(
        "Curador de Vídeos em Loop",
        options,
        Box::new(|cc| Ok(Box::new(app::CuratorApp::new(cc, state)))),
    );
    if let Err(e) = result {
        eprintln!("Erro na interface: {}", e);
        process::exit(1);
    }
}
