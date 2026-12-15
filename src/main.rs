use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{Html, Json},
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use std::{env, fs, path::PathBuf, sync::Arc};
use tower_http::services::ServeDir;

#[derive(Clone)]
struct AppState {
    video_dir: PathBuf,
}

#[derive(Serialize)]
struct VideoItem {
    name: String,
    favorite: bool,
}

#[derive(Deserialize)]
struct FavQuery {
    name: String,
}

#[tokio::main]
async fn main() {
    let dir_arg = env::args().nth(1).unwrap_or_else(|| ".".to_string());
    let video_dir = PathBuf::from(&dir_arg)
        .canonicalize()
        .expect("Pasta de vídeos inválida");

    println!("📂 Lendo vídeos de: {:?}", video_dir);
    println!("🚀 Abra no navegador: http://localhost:3030");

    let state = Arc::new(AppState {
        video_dir: video_dir.clone(),
    });

    let app = Router::new()
        .route("/", get(index_html))
        .route("/api/videos", get(list_videos))
        .route("/api/favorite", post(toggle_favorite))
        .nest_service("/media", ServeDir::new(video_dir))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3030")
        .await
        .unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn list_videos(State(state): State<Arc<AppState>>) -> Json<Vec<VideoItem>> {
    let fav_dir = state.video_dir.join("selecionados");
    let mut items = Vec::new();

    if let Ok(entries) = fs::read_dir(&state.video_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    let ext = ext.to_lowercase();
                    if matches!(ext.as_str(), "mp4" | "webm" | "mov" | "mkv") {
                        let name = entry.file_name().to_string_lossy().to_string();
                        let favorite = fav_dir.join(&name).exists();
                        items.push(VideoItem { name, favorite });
                    }
                }
            }
        }
    }
    items.sort_by(|a, b| a.name.cmp(&b.name));
    Json(items)
}

async fn toggle_favorite(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FavQuery>,
) -> StatusCode {
    let src = state.video_dir.join(&q.name);
    let fav_dir = state.video_dir.join("selecionados");
    let dst = fav_dir.join(&q.name);

    if dst.exists() {
        let _ = fs::remove_file(dst);
    } else if src.exists() {
        let _ = fs::create_dir_all(&fav_dir);
        let _ = fs::copy(src, dst);
    }
    StatusCode::OK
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
  .hud {
    position: fixed; bottom: 20px; left: 20px; right: 20px; z-index: 3;
    display: flex; justify-content: space-between; align-items: center;
    background: rgba(15, 15, 15, 0.75); backdrop-filter: blur(8px);
    padding: 12px 20px; border-radius: 12px; border: 1px solid rgba(255,255,255,0.15);
    font-size: 14px; transition: opacity 0.3s;
  }
  .hud.hidden { opacity: 0; }
  .badge { background: #2563eb; padding: 4px 10px; border-radius: 6px; font-weight: bold; }
  .fav-btn { cursor: pointer; background: none; border: 1px solid #555; color: #fff; padding: 6px 12px; border-radius: 6px; }
  .fav-btn.active { background: #eab308; color: #000; border-color: #eab308; font-weight: bold; }
  kbd { background: #333; padding: 2px 6px; border-radius: 4px; font-size: 12px; }
</style>
</head>
<body>
  <video id="player" autoplay loop muted playsinline></video>
  <div class="overlay">
    <div id="lyrics" class="lyrics theme-white">
      Santo, Santo, Santo<br>
      É o Senhor Deus Todo-Poderoso<br>
      Que era, que é e que há de vir<br>
      A Ele toda a glória
    </div>
  </div>
  <div id="hud" class="hud">
    <div>
      <span id="counter" class="badge">0 / 0</span>
      <strong id="filename" style="margin-left: 10px;">Carregando...</strong>
    </div>
    <div>
      <kbd>←</kbd> <kbd>→</kbd> Trocar &nbsp;|&nbsp;
      <kbd>C</kbd> Letra Branca/Preta &nbsp;|&nbsp;
      <kbd>D</kbd> Escurecer Vídeo &nbsp;|&nbsp;
      <kbd>F</kbd> Favoritar &nbsp;|&nbsp;
      <kbd>H</kbd> Ocultar Barra
    </div>
    <button id="favBtn" class="fav-btn" onclick="toggleFav()">☆ Selecionar</button>
  </div>

<script>
  let videos = [];
  let idx = 0;
  let isWhite = true;
  let darkDim = false;

  async function init() {
    const res = await fetch('/api/videos');
    videos = await res.json();
    if (videos.length === 0) {
      document.getElementById('filename').innerText = 'Nenhum vídeo encontrado nesta pasta.';
      return;
    }
    loadVideo(0);
  }

  function loadVideo(i) {
    idx = (i + videos.length) % videos.length;
    const v = videos[idx];
    const player = document.getElementById('player');
    player.src = '/media/' + encodeURIComponent(v.name);
    document.getElementById('counter').innerText = `${idx + 1} / ${videos.length}`;
    document.getElementById('filename').innerText = v.name;
    const btn = document.getElementById('favBtn');
    btn.className = v.favorite ? 'fav-btn active' : 'fav-btn';
    btn.innerText = v.favorite ? '★ Selecionado' : '☆ Selecionar';
  }

  async function toggleFav() {
    if (!videos.length) return;
    const v = videos[idx];
    await fetch('/api/favorite?name=' + encodeURIComponent(v.name), { method: 'POST' });
    v.favorite = !v.favorite;
    loadVideo(idx);
  }

  document.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowRight' || e.key === 'ArrowDown') loadVideo(idx + 1);
    if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') loadVideo(idx - 1);
    if (e.key.toLowerCase() === 'c') {
      isWhite = !isWhite;
      document.getElementById('lyrics').className = 'lyrics ' + (isWhite ? 'theme-white' : 'theme-black');
    }
    if (e.key.toLowerCase() === 'd') {
      darkDim = !darkDim;
      document.getElementById('player').style.filter = darkDim ? 'brightness(0.6)' : 'brightness(1)';
    }
    if (e.key.toLowerCase() === 'f') toggleFav();
    if (e.key.toLowerCase() === 'h') document.getElementById('hud').classList.toggle('hidden');
  });

  init();
</script>
</body>
</html>"#,
    )
}
