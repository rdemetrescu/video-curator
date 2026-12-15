use axum::{
    extract::State,
    http::StatusCode,
    response::{Html, Json},
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tower_http::services::ServeDir;

const CURATION_FILE: &str = "curadoria.json";
const LEGACY_FAV_DIR: &str = "selecionados";
const DEFAULT_TAGS: &[&str] = &["escurecer", "devagar", "contador"];
const VIDEO_EXTS: &[&str] = &["mp4", "webm", "mov", "mkv"];

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
enum Status {
    Selecionado,
    Excluir,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
struct Mark {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    status: Option<Status>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tags: Vec<String>,
}

impl Mark {
    fn is_empty(&self) -> bool {
        self.status.is_none() && self.tags.is_empty()
    }
}

#[derive(Serialize, Deserialize, Debug)]
struct Curation {
    #[serde(default = "default_tags")]
    tags: Vec<String>,
    #[serde(default)]
    videos: BTreeMap<String, Mark>,
}

fn default_tags() -> Vec<String> {
    DEFAULT_TAGS.iter().map(|s| s.to_string()).collect()
}

impl Default for Curation {
    fn default() -> Self {
        Curation { tags: default_tags(), videos: BTreeMap::new() }
    }
}

struct AppState {
    video_dir: PathBuf,
    curation: Mutex<Curation>,
}

#[derive(Serialize)]
struct VideoItem {
    name: String,
    #[serde(flatten)]
    mark: Mark,
}

#[derive(Serialize)]
struct ListResponse {
    tags: Vec<String>,
    videos: Vec<VideoItem>,
}

#[derive(Deserialize)]
struct MarkRequest {
    name: String,
    status: Option<Status>,
    #[serde(default)]
    tags: Vec<String>,
}

#[tokio::main]
async fn main() {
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
                std::process::exit(2);
            }
            a if dir_arg.is_none() => dir_arg = Some(a.to_string()),
            a => {
                eprintln!("Argumento a mais: {}\n", a);
                print_help();
                std::process::exit(2);
            }
        }
    }
    let dir_arg = dir_arg.unwrap_or_else(|| ".".to_string());
    let video_dir = PathBuf::from(&dir_arg)
        .canonicalize()
        .expect("Pasta de vídeos inválida");

    let curation = load_curation(&video_dir);

    if purge {
        run_purge(&video_dir, curation, yes);
        return;
    }

    println!("📂 Lendo vídeos de: {:?}", video_dir);
    println!("📝 Marcações em: {:?}", video_dir.join(CURATION_FILE));
    println!("🚀 Abra no navegador: http://localhost:3030");

    let state = Arc::new(AppState {
        video_dir: video_dir.clone(),
        curation: Mutex::new(curation),
    });

    let app = Router::new()
        .route("/", get(index_html))
        .route("/api/videos", get(list_videos))
        .route("/api/mark", post(set_mark))
        .nest_service("/media", ServeDir::new(video_dir))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3030")
        .await
        .unwrap();
    axum::serve(listener, app).await.unwrap();
}

fn is_video(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| VIDEO_EXTS.contains(&e.to_lowercase().as_str()))
            .unwrap_or(false)
}

fn list_video_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| is_video(&e.path()))
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

fn load_curation(video_dir: &Path) -> Curation {
    let path = video_dir.join(CURATION_FILE);
    if path.exists() {
        let text = fs::read_to_string(&path).expect("Não consegui ler o arquivo de curadoria");
        let mut c: Curation = serde_json::from_str(&text)
            .unwrap_or_else(|e| panic!("{:?} inválido: {}", path, e));
        // Garante que as tags padrão sempre existam (tags extras do arquivo são mantidas)
        for t in DEFAULT_TAGS {
            if !c.tags.iter().any(|x| x == t) {
                c.tags.push(t.to_string());
            }
        }
        return c;
    }

    // Primeira execução: importa favoritos antigos da pasta "selecionados"
    let mut c = Curation::default();
    let legacy = video_dir.join(LEGACY_FAV_DIR);
    if legacy.is_dir() {
        for name in list_video_names(&legacy) {
            // Ignora cópias cujo original não existe mais na pasta principal
            if !video_dir.join(&name).is_file() {
                continue;
            }
            c.videos.insert(
                name,
                Mark { status: Some(Status::Selecionado), tags: vec![] },
            );
        }
        if !c.videos.is_empty() {
            println!(
                "↪️  Importados {} favoritos da pasta '{}' (a pasta não foi alterada)",
                c.videos.len(),
                LEGACY_FAV_DIR
            );
            if let Err(e) = save_curation(video_dir, &c) {
                eprintln!("⚠️  Falha ao salvar curadoria: {}", e);
            }
        }
    }
    c
}

fn save_curation(video_dir: &Path, c: &Curation) -> std::io::Result<()> {
    let path = video_dir.join(CURATION_FILE);
    let tmp = video_dir.join(format!(".{}.tmp", CURATION_FILE));
    let json = serde_json::to_string_pretty(c).expect("serialização");
    fs::write(&tmp, json + "\n")?;
    fs::rename(&tmp, &path)
}

fn print_help() {
    println!(
        "Uso: video-curator [PASTA] [opções]

Sem opções, abre o curador no navegador (http://localhost:3030).

Opções:
  --purge     Apaga do disco os vídeos marcados com \"excluir\" e remove do
              {f} as entradas de vídeos que não existem mais
  -y, --yes   Não pede confirmação (usar com --purge)
  -h, --help  Mostra esta ajuda",
        f = CURATION_FILE
    );
}

fn human_size(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else {
        format!("{:.1} MB", mb)
    }
}

fn run_purge(video_dir: &Path, mut c: Curation, yes: bool) {
    use std::io::Write;

    // Entradas cujo arquivo já não existe (apagado à mão, renomeado, etc.)
    let orphans: Vec<String> = c
        .videos
        .keys()
        .filter(|n| !video_dir.join(n).is_file())
        .cloned()
        .collect();

    let to_delete: Vec<(String, u64)> = c
        .videos
        .iter()
        .filter(|(n, m)| m.status == Some(Status::Excluir) && video_dir.join(n).is_file())
        .map(|(n, _)| {
            let size = fs::metadata(video_dir.join(n)).map(|m| m.len()).unwrap_or(0);
            (n.clone(), size)
        })
        .collect();

    if orphans.is_empty() && to_delete.is_empty() {
        println!("✅ Nada a fazer: nenhum vídeo marcado para excluir e nenhuma entrada órfã.");
        return;
    }

    if !orphans.is_empty() {
        println!("🧹 {} entrada(s) no {} sem arquivo correspondente (serão removidas do JSON):", orphans.len(), CURATION_FILE);
        for n in &orphans {
            println!("   - {}", n);
        }
    }
    if !to_delete.is_empty() {
        let total: u64 = to_delete.iter().map(|(_, s)| s).sum();
        println!("🗑️  {} vídeo(s) marcados para excluir ({}) serão APAGADOS do disco:", to_delete.len(), human_size(total));
        for (n, s) in &to_delete {
            println!("   - {}  ({})", n, human_size(*s));
        }
    }

    if !yes {
        print!("\nConfirmar? [s/N] ");
        std::io::stdout().flush().ok();
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer).ok();
        if !matches!(answer.trim().to_lowercase().as_str(), "s" | "sim" | "y" | "yes") {
            println!("Cancelado. Nada foi alterado.");
            return;
        }
    }

    for n in &orphans {
        c.videos.remove(n);
    }
    let mut failed = 0;
    for (n, _) in &to_delete {
        match fs::remove_file(video_dir.join(n)) {
            Ok(()) => {
                c.videos.remove(n);
            }
            Err(e) => {
                failed += 1;
                eprintln!("⚠️  Falha ao apagar {}: {}", n, e);
            }
        }
    }

    if let Err(e) = save_curation(video_dir, &c) {
        eprintln!("⚠️  Falha ao salvar {}: {}", CURATION_FILE, e);
        std::process::exit(1);
    }
    println!(
        "✅ Pronto: {} vídeo(s) apagado(s), {} entrada(s) órfã(s) removida(s){}.",
        to_delete.len() - failed,
        orphans.len(),
        if failed > 0 { format!(", {} falha(s)", failed) } else { String::new() }
    );
    if failed > 0 {
        std::process::exit(1);
    }
}

async fn list_videos(State(state): State<Arc<AppState>>) -> Json<ListResponse> {
    let c = state.curation.lock().unwrap();
    let videos = list_video_names(&state.video_dir)
        .into_iter()
        .map(|name| {
            let mark = c.videos.get(&name).cloned().unwrap_or_default();
            VideoItem { name, mark }
        })
        .collect();
    Json(ListResponse { tags: c.tags.clone(), videos })
}

async fn set_mark(
    State(state): State<Arc<AppState>>,
    Json(req): Json<MarkRequest>,
) -> Result<StatusCode, (StatusCode, String)> {
    // Só aceita nomes de vídeos que existem de fato na pasta
    if req.name.contains('/') || req.name.contains('\\') || !is_video(&state.video_dir.join(&req.name)) {
        return Err((StatusCode::BAD_REQUEST, "vídeo inválido".into()));
    }

    let mut c = state.curation.lock().unwrap();
    let mut tags: Vec<String> = Vec::new();
    for t in req.tags {
        if !c.tags.contains(&t) {
            return Err((StatusCode::BAD_REQUEST, format!("tag desconhecida: {}", t)));
        }
        if !tags.contains(&t) {
            tags.push(t);
        }
    }
    // Mantém as tags na mesma ordem da lista de tags
    tags.sort_by_key(|t| c.tags.iter().position(|x| x == t));

    let mark = Mark { status: req.status, tags };
    if mark.is_empty() {
        c.videos.remove(&req.name);
    } else {
        c.videos.insert(req.name, mark);
    }

    save_curation(&state.video_dir, &c)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(StatusCode::OK)
}

async fn index_html() -> Html<&'static str> {
    Html(
        r#"<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="UTF-8">
<title>Curador de Vídeos - Louvor</title>
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body { background: #000; color: #fff; font-family: system-ui, sans-serif; overflow: hidden; height: 100vh; width: 100vw; }
  video { position: fixed; inset: 0; width: 100%; height: 100%; object-fit: cover; z-index: 1; transition: filter 0.2s; }
  .overlay {
    position: fixed; inset: 0; z-index: 2;
    display: flex; align-items: center; justify-content: center; text-align: center;
    padding: 5vw; pointer-events: none;
  }
  .lyrics {
    font-size: clamp(2rem, 4.5vw, 5rem);
    font-weight: 800; line-height: 1.3; text-transform: uppercase;
    transition: color 0.15s, text-shadow 0.15s;
  }
  .theme-white { color: #ffffff; text-shadow: 0 4px 18px rgba(0,0,0,0.85), 0 0 4px rgba(0,0,0,0.9); }
  .theme-black { color: #111111; text-shadow: 0 2px 14px rgba(255,255,255,0.85), 0 0 3px rgba(255,255,255,0.9); }
  .frame { position: fixed; inset: 0; z-index: 2; pointer-events: none; border: 0 solid transparent; transition: border 0.15s; }
  .frame.excluir { border: 20px solid #dc2626; }
  .hud {
    position: fixed; bottom: 20px; left: 20px; right: 20px; z-index: 3;
    display: flex; flex-direction: column; gap: 10px;
    background: rgba(15, 15, 15, 0.75); backdrop-filter: blur(8px);
    padding: 12px 20px; border-radius: 12px; border: 1px solid rgba(255,255,255,0.15);
    font-size: 14px; transition: opacity 0.3s;
  }
  body:not(.mode-1) .hud { opacity: 0; pointer-events: none; }
  .marks {
    position: fixed; bottom: 20px; right: 20px; z-index: 3;
    display: none; gap: 10px; align-items: center;
    background: rgba(15, 15, 15, 0.6); backdrop-filter: blur(8px);
    padding: 8px 14px; border-radius: 12px; font-size: 28px; line-height: 1;
  }
  body.mode-2 .marks:not(:empty) { display: flex; }
  .marks .star { color: #eab308; }
  .row { display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; }
  .group { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .badge { background: #2563eb; padding: 4px 10px; border-radius: 6px; font-weight: bold; }
  .summary { color: #bbb; }
  .btn { cursor: pointer; background: none; border: 1px solid #555; color: #fff; padding: 6px 12px; border-radius: 6px; font-size: 14px; }
  .btn.sel.active { background: #eab308; color: #000; border-color: #eab308; font-weight: bold; }
  .btn.del.active { background: #dc2626; color: #fff; border-color: #dc2626; font-weight: bold; }
  .btn.tag.active { background: #0d9488; color: #fff; border-color: #0d9488; font-weight: bold; }
  .btn kbd { margin-right: 4px; }
  .error { color: #f87171; }
  kbd { background: #333; padding: 2px 6px; border-radius: 4px; font-size: 12px; }
</style>
</head>
<body class="mode-1">
  <video id="player" autoplay loop muted playsinline></video>
  <div id="frame" class="frame"></div>
  <div class="overlay">
    <div id="lyrics" class="lyrics theme-white">
      Santo, Santo, Santo<br>
      É o Senhor Deus Todo-Poderoso<br>
      Que era, que é e que há de vir<br>
      A Ele toda a glória
    </div>
  </div>
  <div id="marks" class="marks"></div>
  <div id="hud" class="hud">
    <div class="row">
      <div class="group">
        <span id="counter" class="badge">0 / 0</span>
        <strong id="filename">Carregando...</strong>
        <span id="error" class="error"></span>
      </div>
      <span id="summary" class="summary"></span>
    </div>
    <div class="row">
      <div>
        <kbd>←</kbd> <kbd>→</kbd> Trocar &nbsp;|&nbsp;
        <kbd>C</kbd> Letra Branca/Preta &nbsp;|&nbsp;
        <kbd>H</kbd> Modo de Exibição
      </div>
      <div class="group">
        <button id="selBtn" class="btn sel" onclick="setStatus('selecionado')"><kbd>F</kbd>☆ Selecionar</button>
        <button id="delBtn" class="btn del" onclick="setStatus('excluir')"><kbd>X</kbd>Excluir</button>
        <span id="tags" class="group"></span>
      </div>
    </div>
  </div>

<script>
  let videos = [];
  let tagList = [];
  let idx = 0;
  let isWhite = true;
  let displayMode = 1;

  async function init() {
    const res = await fetch('/api/videos');
    const data = await res.json();
    videos = data.videos;
    tagList = data.tags;
    const tagsEl = document.getElementById('tags');
    tagList.forEach((t, i) => {
      const b = document.createElement('button');
      b.className = 'btn tag';
      b.dataset.tag = t;
      b.innerHTML = (i < 9 ? `<kbd>${i + 1}</kbd>` : '') + t;
      b.onclick = () => toggleTag(t);
      tagsEl.appendChild(b);
    });
    if (videos.length === 0) {
      document.getElementById('filename').innerText = 'Nenhum vídeo encontrado nesta pasta.';
      return;
    }
    loadVideo(0);
  }

  function hasTag(v, t) { return (v.tags || []).includes(t); }

  function applyPreview() {
    const v = videos[idx];
    const player = document.getElementById('player');
    const dim = hasTag(v, 'escurecer');
    player.style.filter = dim ? 'brightness(0.6)' : 'brightness(1)';
    player.playbackRate = hasTag(v, 'devagar') ? 0.5 : 1;
  }

  function render() {
    const v = videos[idx];
    document.getElementById('counter').innerText = `${idx + 1} / ${videos.length}`;
    document.getElementById('filename').innerText = v.name;

    const sel = document.getElementById('selBtn');
    sel.classList.toggle('active', v.status === 'selecionado');
    sel.innerHTML = '<kbd>F</kbd>' + (v.status === 'selecionado' ? '★ Selecionado' : '☆ Selecionar');
    const del = document.getElementById('delBtn');
    del.classList.toggle('active', v.status === 'excluir');
    del.innerHTML = '<kbd>X</kbd>' + (v.status === 'excluir' ? '✕ Excluir' : 'Excluir');
    document.getElementById('frame').className = 'frame' + (v.status === 'excluir' ? ' excluir' : '');

    document.querySelectorAll('#tags .btn').forEach(b => b.classList.toggle('active', hasTag(v, b.dataset.tag)));

    // Indicadores compactos do modo 2
    const marks = [];
    if (v.status === 'selecionado') marks.push('<span class="star" title="Selecionado">★</span>');
    if (hasTag(v, 'escurecer')) marks.push('<span title="Escurecido">🌙</span>');
    if (hasTag(v, 'devagar')) marks.push('<span title="Desacelerado">🐢</span>');
    if (hasTag(v, 'contador')) marks.push('<span title="Contador">⏱️</span>');

    // Vídeo de contador não leva letra por cima, em nenhum modo
    document.getElementById('lyrics').style.visibility = hasTag(v, 'contador') ? 'hidden' : 'visible';
    document.getElementById('marks').innerHTML = marks.join('');

    const nSel = videos.filter(x => x.status === 'selecionado').length;
    const nDel = videos.filter(x => x.status === 'excluir').length;
    document.getElementById('summary').innerText = `★ ${nSel} selecionados · ✕ ${nDel} p/ excluir`;
    applyPreview();
  }

  function loadVideo(i) {
    idx = (i + videos.length) % videos.length;
    const player = document.getElementById('player');
    player.src = '/media/' + encodeURIComponent(videos[idx].name);
    player.onloadeddata = applyPreview; // playbackRate é resetado ao trocar o src
    render();
  }

  async function save(v, status, tags) {
    const res = await fetch('/api/mark', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ name: v.name, status, tags }),
    });
    const err = document.getElementById('error');
    if (!res.ok) {
      err.innerText = 'Erro ao salvar: ' + await res.text();
      return;
    }
    err.innerText = '';
    v.status = status;
    v.tags = tags;
    if (v === videos[idx]) render();
  }

  function setStatus(s) {
    if (!videos.length) return;
    const v = videos[idx];
    save(v, v.status === s ? null : s, v.tags || []);
  }

  function toggleTag(t) {
    if (!videos.length) return;
    const v = videos[idx];
    const tags = hasTag(v, t) ? v.tags.filter(x => x !== t) : [...(v.tags || []), t];
    save(v, v.status || null, tags);
  }

  document.addEventListener('keydown', (e) => {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    const k = e.key.toLowerCase();
    if (e.key === 'ArrowRight' || e.key === 'ArrowDown') loadVideo(idx + 1);
    if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') loadVideo(idx - 1);
    if (k === 'c') {
      isWhite = !isWhite;
      document.getElementById('lyrics').className = 'lyrics ' + (isWhite ? 'theme-white' : 'theme-black');
    }
    if (k === 'f') setStatus('selecionado');
    if (k === 'x') setStatus('excluir');
    if (k === 'h') {
      // 1: tudo · 2: só indicadores no canto · 3: só o vídeo
      displayMode = displayMode % 3 + 1;
      document.body.className = 'mode-' + displayMode;
    }
    if (/^[1-9]$/.test(e.key) && tagList[+e.key - 1]) toggleTag(tagList[+e.key - 1]);
  });

  init();
</script>
</body>
</html>"#,
    )
}
