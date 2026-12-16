//! Análise de cores dos vídeos (`--analisar`): tira alguns quadros de cada
//! vídeo com o ffmpeg, calcula o brilho, as cores principais e a família de
//! cor, e grava em `analise.json` na pasta dos vídeos.
//!
//! A família vem só das partes coloridas: pixels quase pretos ou cinzas não
//! contam. Assim uma galáxia escura com estrelas azuladas fica em "Azul";
//! só vídeos realmente sem cor ficam em "Sem cor".

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub const ANALYSIS_FILE: &str = "analise.json";
/// Quadros por vídeo, espalhados pela duração.
const FRAMES: usize = 8;
const FRAME_W: usize = 96;
const FRAME_H: usize = 54;
/// Máximo de cores (fora o fundo) na paleta de cada vídeo.
const PALETTE_COLORS: usize = 5;
/// Fração das partes coloridas abaixo da qual uma família não entra na paleta.
const PALETTE_MIN_SHARE: f32 = 0.05;
/// Fatia máxima da faixa ocupada pelo fundo (preto/cinza), para as cores
/// continuarem visíveis num vídeo quase todo escuro.
const BACKGROUND_MAX_WIDTH: f32 = 0.4;
/// Nome dos blocos de fundo na paleta.
const BACKGROUND_DARK: &str = "Fundo escuro";
const BACKGROUND_LIGHT: &str = "Fundo claro";
/// Croma (OKLab) abaixo do qual o pixel é considerado cinza/preto.
const MIN_CHROMA: f32 = 0.03;
/// Croma médio abaixo do qual o vídeo todo é "Sem cor".
const NEUTRAL_MEAN_CHROMA: f32 = 0.012;

/// Famílias de cor pelo matiz OKLCh (graus): limite superior de cada faixa.
/// (Referências: vermelho 29°, laranja 53°, amarelo 97°, verde 142°,
/// ciano 195°, azul 264°, roxo 294°, magenta 328°, rosa-choque 353°.)
const FAMILIES: &[(f32, &str)] = &[
    (10.0, "Rosa"),
    (40.0, "Vermelho"),
    (75.0, "Laranja"),
    (120.0, "Amarelo"),
    (170.0, "Verde"),
    (225.0, "Ciano"),
    (280.0, "Azul"),
    (320.0, "Roxo"),
    (360.0, "Rosa"),
];
pub const NEUTRAL: &str = "Sem cor";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Swatch {
    /// "#rrggbb"
    pub cor: String,
    /// Largura na faixa da paleta (0–1; a soma dá 1).
    pub peso: f32,
    /// Família ("Azul"...) ou "Fundo escuro"/"Fundo claro".
    pub nome: String,
    /// Fração que representa: das partes coloridas (cores) ou da imagem
    /// (fundo).
    pub parte: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct VideoColors {
    /// Família de cor dominante ("Azul", "Laranja", ..., "Sem cor").
    pub familia: String,
    /// Brilho médio (OKLab L, 0 = preto, 1 = branco).
    pub brilho: f32,
    /// Croma médio (quanto o vídeo é colorido).
    pub saturacao: f32,
    /// Fundo (se houver) e depois as cores que aparecem, da mais presente
    /// para a menos.
    pub paleta: Vec<Swatch>,
    /// Tamanho do arquivo analisado: se mudar, o vídeo é analisado de novo.
    pub bytes: u64,
}

#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Analysis {
    pub videos: BTreeMap<String, VideoColors>,
}

impl Analysis {
    pub fn load(video_dir: &Path) -> Option<Analysis> {
        let text = std::fs::read_to_string(video_dir.join(ANALYSIS_FILE)).ok()?;
        match serde_json::from_str(&text) {
            Ok(a) => Some(a),
            Err(e) => {
                eprintln!("⚠️  {} inválido: {}", ANALYSIS_FILE, e);
                None
            }
        }
    }

    fn save(&self, video_dir: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let path = video_dir.join(ANALYSIS_FILE);
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
    }

    pub fn family(&self, video: &str) -> Option<&str> {
        self.videos.get(video).map(|v| v.familia.as_str())
    }
}

// ------------------------------------------------------------ cores

/// sRGB (0–255) → OKLab (L, a, b).
fn oklab(rgb: [u8; 3]) -> [f32; 3] {
    let lin = |c: u8| {
        let c = c as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (lin(rgb[0]), lin(rgb[1]), lin(rgb[2]));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// Família pelo matiz OKLCh, em graus.
fn family_of_hue(hue: f32) -> &'static str {
    let h = hue.rem_euclid(360.0);
    FAMILIES
        .iter()
        .find(|(max, _)| h < *max)
        .map(|(_, name)| *name)
        .unwrap_or("Vermelho")
}

/// Analisa os pixels (RGB) de todos os quadros de um vídeo.
fn analyze_pixels(pixels: &[[u8; 3]], bytes: u64) -> VideoColors {
    let n = pixels.len().max(1) as f32;
    let labs: Vec<[f32; 3]> = pixels.iter().map(|p| oklab(*p)).collect();
    let brightness = labs.iter().map(|l| l[0]).sum::<f32>() / n;
    let chroma = |l: &[f32; 3]| (l[1] * l[1] + l[2] * l[2]).sqrt();
    let mean_chroma = labs.iter().map(chroma).sum::<f32>() / n;

    // Peso de cada família = soma do croma dos pixels coloridos
    let mut mass: BTreeMap<&str, f32> = BTreeMap::new();
    for l in &labs {
        let c = chroma(l);
        if c >= MIN_CHROMA {
            let hue = l[2].atan2(l[1]).to_degrees();
            *mass.entry(family_of_hue(hue)).or_default() += c;
        }
    }
    let family = if mean_chroma < NEUTRAL_MEAN_CHROMA {
        NEUTRAL
    } else {
        mass.iter()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(f, _)| *f)
            .unwrap_or(NEUTRAL)
    };

    VideoColors {
        familia: family.to_string(),
        brilho: round3(brightness),
        saturacao: round3(mean_chroma),
        paleta: palette(pixels, &labs),
        bytes,
    }
}

fn round3(x: f32) -> f32 {
    (x * 1000.0).round() / 1000.0
}

fn hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// Média RGB dos pixels escolhidos.
fn mean_rgb<'a>(pixels: impl Iterator<Item = &'a [u8; 3]>) -> [u8; 3] {
    let (mut sum, mut n) = ([0u64; 3], 0u64);
    for p in pixels {
        for d in 0..3 {
            sum[d] += p[d] as u64;
        }
        n += 1;
    }
    sum.map(|s| (s / n.max(1)) as u8)
}

/// Paleta pensada para mostrar quais cores aparecem, não quanto espaço
/// ocupam: o fundo (pixels sem cor, em até dois tons) fica com uma fatia
/// limitada da faixa, e cada família de cor com pelo menos 5% das partes
/// coloridas ganha um bloco, na cor dos seus pixels mais vivos. Assim um
/// pouco de vermelho num vídeo escuro e azul ainda aparece.
fn palette(pixels: &[[u8; 3]], labs: &[[f32; 3]]) -> Vec<Swatch> {
    let total = pixels.len().max(1) as f32;
    let chroma = |l: &[f32; 3]| (l[1] * l[1] + l[2] * l[2]).sqrt();

    // Pixels coloridos por família: (índice, croma)
    let mut families: BTreeMap<&str, Vec<(usize, f32)>> = BTreeMap::new();
    let mut neutral = Vec::new();
    for (i, l) in labs.iter().enumerate() {
        let c = chroma(l);
        if c >= MIN_CHROMA {
            let hue = l[2].atan2(l[1]).to_degrees();
            families.entry(family_of_hue(hue)).or_default().push((i, c));
        } else {
            neutral.push(i);
        }
    }
    let mass = |v: &Vec<(usize, f32)>| v.iter().map(|(_, c)| c).sum::<f32>();
    let colored_mass: f32 = families.values().map(mass).sum();
    // (família, fração das partes coloridas, pixels)
    type FamilyPixels<'a> = (&'a str, f32, Vec<(usize, f32)>);
    let mut colors: Vec<FamilyPixels> = families
        .into_iter()
        .map(|(f, v)| (f, mass(&v) / colored_mass.max(1e-6), v))
        .filter(|(_, share, _)| *share >= PALETTE_MIN_SHARE)
        .collect();
    colors.sort_by(|a, b| b.1.total_cmp(&a.1));
    colors.truncate(PALETTE_COLORS);

    // Fundo: tons escuro e claro (cada um só se tiver pelo menos 10% do fundo)
    let (dark, light): (Vec<usize>, Vec<usize>) = neutral.iter().partition(|i| labs[**i][0] < 0.6);
    let backgrounds: Vec<(&str, Vec<usize>)> = [(BACKGROUND_DARK, dark), (BACKGROUND_LIGHT, light)]
        .into_iter()
        .filter(|(_, v)| !v.is_empty() && v.len() as f32 >= 0.1 * neutral.len() as f32)
        .collect();
    let background_area = neutral.len() as f32 / total;
    let background_width = if colors.is_empty() {
        1.0
    } else {
        background_area.min(BACKGROUND_MAX_WIDTH)
    };
    let kept_neutral: usize = backgrounds.iter().map(|(_, v)| v.len()).sum();

    let mut swatches = Vec::new();
    for (name, v) in &backgrounds {
        let part = v.len() as f32 / kept_neutral.max(1) as f32;
        swatches.push(Swatch {
            cor: hex(mean_rgb(v.iter().map(|i| &pixels[*i]))),
            peso: round3(background_width * part),
            nome: name.to_string(),
            parte: round3(v.len() as f32 / total),
        });
    }
    let colors_width = if backgrounds.is_empty() {
        1.0
    } else {
        1.0 - background_width
    };
    let kept_share: f32 = colors.iter().map(|(_, s, _)| s).sum();
    for (name, share, mut v) in colors {
        // A cor do bloco: média do quarto mais vivo dos pixels da família
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        let top = v.len().div_ceil(4);
        swatches.push(Swatch {
            cor: hex(mean_rgb(v[..top].iter().map(|(i, _)| &pixels[*i]))),
            peso: round3(colors_width * share / kept_share),
            nome: name.to_string(),
            parte: round3(share),
        });
    }
    swatches
}

// ------------------------------------------------------------ ffmpeg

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
pub fn ffmpeg_available() -> bool {
    ["ffmpeg", "ffprobe"]
        .iter()
        .all(|t| tool(t).arg("-version").output().is_ok())
}

fn duration_secs(path: &Path) -> Result<f64, String> {
    let out = tool("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("ffprobe: {}", e))?;
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .map_err(|_| "duração desconhecida".to_string())
}

/// Um quadro reduzido (FRAME_W×FRAME_H, RGB) no instante `secs`.
fn frame_at(path: &Path, secs: f64) -> Result<Vec<[u8; 3]>, String> {
    let out = tool("ffmpeg")
        // -nostdin: sem ele, rodando pelo terminal (--analisar), o ffmpeg lê
        // as teclas digitadas (e "q" o interrompe)
        .args([
            "-nostdin",
            "-v",
            "error",
            "-ss",
            &format!("{:.3}", secs),
            "-i",
        ])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            &format!("scale={}:{}:flags=area", FRAME_W, FRAME_H),
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-",
        ])
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("ffmpeg: {}", e))?;
    if out.stdout.len() != FRAME_W * FRAME_H * 3 {
        return Err(format!(
            "ffmpeg não devolveu o quadro: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(out.stdout.as_chunks::<3>().0.to_vec())
}

fn analyze_video(path: &Path, bytes: u64) -> Result<VideoColors, String> {
    let duration = duration_secs(path)?;
    let mut pixels = Vec::with_capacity(FRAMES * FRAME_W * FRAME_H);
    for k in 0..FRAMES {
        let t = duration * (k as f64 + 0.5) / FRAMES as f64;
        pixels.extend(frame_at(path, t)?);
    }
    Ok(analyze_pixels(&pixels, bytes))
}

/// Andamento da análise.
pub enum Progress<'a> {
    /// `todo` vídeos a analisar; `skipped` já estavam analisados.
    Start { todo: usize, skipped: usize },
    /// Um vídeo terminou (`done` de `todo`).
    Video {
        done: usize,
        todo: usize,
        name: &'a str,
        result: &'a Result<VideoColors, String>,
    },
}

/// Analisa os vídeos novos ou alterados (em paralelo), tira os que não
/// existem mais e grava `analise.json`. Devolve a análise e quantos falharam.
pub fn analyze_folder(
    video_dir: &Path,
    videos: &[String],
    on_progress: &(dyn Fn(Progress) + Sync),
) -> Result<(Analysis, usize), String> {
    if !ffmpeg_available() {
        let hint = if cfg!(windows) {
            "Coloque o ffmpeg.exe e o ffprobe.exe na mesma pasta do video-curator.exe \
             (ou instale o ffmpeg)."
        } else {
            "Instale o ffmpeg (no Ubuntu: sudo apt install ffmpeg)."
        };
        return Err(format!(
            "Preciso do ffmpeg para analisar as cores. {}",
            hint
        ));
    }
    let mut analysis = Analysis::load(video_dir).unwrap_or_default();
    analysis.videos.retain(|name, _| videos.contains(name));

    let size = |name: &str| {
        std::fs::metadata(video_dir.join(name))
            .map(|m| m.len())
            .unwrap_or(0)
    };
    let todo: Vec<(String, u64)> = videos
        .iter()
        .map(|n| (n.clone(), size(n)))
        .filter(|(n, bytes)| analysis.videos.get(n).map(|v| v.bytes) != Some(*bytes))
        .collect();
    on_progress(Progress::Start {
        todo: todo.len(),
        skipped: videos.len() - todo.len(),
    });

    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let results = Mutex::new(Vec::new());
    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(todo.len().max(1));
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some((name, bytes)) = todo.get(i) else {
                    break;
                };
                let result = analyze_video(&video_dir.join(name), *bytes);
                let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                on_progress(Progress::Video {
                    done: n,
                    todo: todo.len(),
                    name,
                    result: &result,
                });
                results.lock().unwrap().push((name.clone(), result));
            });
        }
    });

    let mut failed = 0;
    for (name, result) in results.into_inner().unwrap() {
        match result {
            Ok(v) => {
                analysis.videos.insert(name, v);
            }
            Err(_) => failed += 1,
        }
    }
    analysis
        .save(video_dir)
        .map_err(|e| format!("Não consegui gravar {}: {}", ANALYSIS_FILE, e))?;
    Ok((analysis, failed))
}

/// Grupos de cor da análise, do maior para o menor.
pub fn group_counts(analysis: &Analysis) -> Vec<(&str, usize)> {
    let mut groups: BTreeMap<&str, usize> = BTreeMap::new();
    for v in analysis.videos.values() {
        *groups.entry(v.familia.as_str()).or_default() += 1;
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    groups
}

/// `--analisar` no terminal. Devolve o código de saída.
pub fn run_analysis(video_dir: &Path, videos: &[String]) -> i32 {
    let print = |p: Progress| match p {
        Progress::Start { todo, skipped } => println!(
            "🎨 Analisando cores: {} vídeo(s) novo(s) ou alterado(s), {} já analisado(s)",
            todo, skipped
        ),
        Progress::Video {
            done,
            todo,
            name,
            result,
        } => match result {
            Ok(v) => println!("  [{}/{}] {} → {}", done, todo, name, v.familia),
            Err(e) => eprintln!("  [{}/{}] ⚠️  {}: {}", done, todo, name, e),
        },
    };
    let (analysis, failed) = match analyze_folder(video_dir, videos, &print) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("❌ {}", e);
            return 1;
        }
    };
    println!("\n📊 Grupos de cor:");
    for (family, count) in group_counts(&analysis) {
        println!("  {:<10} {}", family, count);
    }
    println!("\n📝 Gravado em {:?}", video_dir.join(ANALYSIS_FILE));
    if failed > 0 {
        eprintln!("⚠️  {} vídeo(s) não puderam ser analisados", failed);
        return 1;
    }
    0
}

/// Análise rodando em segundo plano (pela janela de filtros).
pub struct AnalysisJob {
    pub dir: PathBuf,
    shared: Arc<Mutex<JobState>>,
}

#[derive(Default)]
struct JobState {
    done: usize,
    todo: usize,
    result: Option<Result<(Analysis, usize), String>>,
}

impl AnalysisJob {
    /// Começa a analisar `dir`; `wake` é chamado a cada vídeo (para a tela
    /// redesenhar).
    pub fn start(dir: PathBuf, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let shared = Arc::new(Mutex::new(JobState::default()));
        let (thread_dir, thread_shared) = (dir.clone(), shared.clone());
        std::thread::spawn(move || {
            let videos = crate::curation::list_video_names(&thread_dir);
            let progress = |p: Progress| {
                let mut st = thread_shared.lock().unwrap();
                match p {
                    Progress::Start { todo, .. } => st.todo = todo,
                    Progress::Video { done, .. } => st.done = done,
                }
                drop(st);
                wake();
            };
            let result = analyze_folder(&thread_dir, &videos, &progress);
            thread_shared.lock().unwrap().result = Some(result);
            wake();
        });
        AnalysisJob { dir, shared }
    }

    /// (feitos, total) até agora.
    pub fn progress(&self) -> (usize, usize) {
        let st = self.shared.lock().unwrap();
        (st.done, st.todo)
    }

    /// O resultado, quando terminar.
    pub fn take_result(&self) -> Option<Result<(Analysis, usize), String>> {
        self.shared.lock().unwrap().result.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn family(rgb: [u8; 3]) -> &'static str {
        let l = oklab(rgb);
        family_of_hue(l[2].atan2(l[1]).to_degrees())
    }

    #[test]
    fn familias_das_cores_basicas() {
        assert_eq!(family([255, 0, 0]), "Vermelho");
        assert_eq!(family([255, 128, 0]), "Laranja");
        assert_eq!(family([255, 220, 0]), "Amarelo");
        assert_eq!(family([0, 200, 0]), "Verde");
        assert_eq!(family([0, 220, 220]), "Ciano");
        assert_eq!(family([0, 0, 255]), "Azul");
        assert_eq!(family([128, 0, 255]), "Roxo");
        assert_eq!(family([255, 0, 160]), "Rosa");
    }

    #[test]
    fn fundo_preto_com_pontos_azuis_e_azul() {
        // 95% preto + 5% de "estrelas" azuladas: a cor vem das estrelas
        let mut px = vec![[3u8, 3, 8]; 950];
        px.extend(vec![[90u8, 140, 255]; 50]);
        let v = analyze_pixels(&px, 0);
        assert_eq!(v.familia, "Azul");
        assert!(v.brilho < 0.2);
        // Só cinzas: neutro
        let v = analyze_pixels(&vec![[40u8, 40, 40]; 1000], 0);
        assert_eq!(v.familia, NEUTRAL);
        assert_eq!(v.paleta.len(), 1);
        assert_eq!(v.paleta[0].nome, BACKGROUND_DARK);
        assert_eq!(v.paleta[0].peso, 1.0);
    }

    #[test]
    fn paleta_mostra_cor_minoritaria_num_video_escuro() {
        // 80% fundo escuro, 15% azul, 5% vermelho escuro (como faíscas)
        let mut px = vec![[20u8, 20, 26]; 800];
        px.extend(vec![[40u8, 90, 220]; 150]);
        px.extend(vec![[150u8, 20, 20]; 50]);
        let v = analyze_pixels(&px, 0);
        assert_eq!(v.familia, "Azul");
        let names: Vec<&str> = v.paleta.iter().map(|s| s.nome.as_str()).collect();
        assert_eq!(names, [BACKGROUND_DARK, "Azul", "Vermelho"]);
        // O fundo fica limitado; as larguras somam 1
        assert!((v.paleta[0].peso - BACKGROUND_MAX_WIDTH).abs() < 1e-3);
        let sum: f32 = v.paleta.iter().map(|s| s.peso).sum();
        assert!((sum - 1.0).abs() < 0.01);
        // O bloco vermelho é vermelho (não a média com o fundo)
        assert_eq!(v.paleta[2].cor, "#961414");
        assert!(v.paleta[2].parte > 0.1);
    }
}
