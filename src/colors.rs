//! Análise de cores dos vídeos (`--analisar`): tira alguns quadros de cada
//! vídeo com o ffmpeg, calcula o brilho, as cores principais e a família de
//! cor, e grava em `analise.json` na pasta dos vídeos. Na mesma passada mede
//! a emenda do loop (ver `loopcut.rs`).
//!
//! A família vem só das partes coloridas: pixels quase pretos ou cinzas não
//! contam. Assim uma galáxia escura com estrelas azuladas fica em "Azul";
//! só vídeos realmente sem cor ficam em "Sem cor".

use crate::ffmpeg::tool;
use crate::jobs::{for_each_parallel, Job};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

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
/// Croma a partir do qual o pixel tem cor forte, de verdade.
const STRONG_CHROMA: f32 = 0.06;
/// Fração da imagem com cor forte abaixo da qual o vídeo é "Sem cor", por
/// mais pixels levemente tingidos que tenha: um céu cinza com um leve tom
/// amarelado não é amarelo. (Nos vídeos medidos, os que têm cor, mesmo
/// pouca, passam de 0,8%; os cinzas tingidos ficam em 0–0,1%.)
const NEUTRAL_STRONG_SHARE: f32 = 0.005;
/// Sem uma família com mais que esta fração das cores, e com as cores
/// juntas num lado do círculo (concentração ao menos `MIX_MIN_CONCENTRATION`,
/// de 0 a 1), a família vem do matiz médio: azul com rosa é roxo.
const MIX_MAX_TOP_SHARE: f32 = 0.5;
const MIX_MIN_CONCENTRATION: f32 = 0.6;
/// Laranja ou amarelo apagado e claro é "Bege" (pão, madeira, papel): até
/// as partes mais vivas (os 10% de pixels coloridos com mais croma) ficam
/// abaixo de `BEIGE_MAX_VIVID`, e o brilho médio das partes coloridas passa
/// de `BEIGE_MIN_BRIGHTNESS`. O brilho separa o bege das fagulhas e luzes
/// douradas num fundo preto, tão apagadas quanto ele mas escuras (e que o
/// olho vê douradas).
const BEIGE_MAX_VIVID: f32 = 0.075;
const BEIGE_MIN_BRIGHTNESS: f32 = 0.40;
pub const BEIGE: &str = "Bege";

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
    /// Emenda do loop: razão entre a diferença do último quadro para o
    /// primeiro e o movimento normal do vídeo (ver `loopcut.rs`). Ausente nos
    /// arquivos de antes dessa medida: só ela é medida de novo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emenda: Option<f32>,
    /// Tem som que se ouve (uma trilha muda não conta; ver
    /// `ffmpeg::audible`). Ausente nos arquivos de antes dessa medida: só ela
    /// é medida de novo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub som: Option<bool>,
}

impl VideoColors {
    /// Tudo medido, inclusive a emenda e o som.
    pub fn complete(&self) -> bool {
        self.emenda.is_some() && self.som.is_some()
    }
}

#[derive(Serialize, Deserialize, Default, Debug, Clone)]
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
    let mean_chroma = labs.iter().map(chroma).sum::<f32>() / n;
    let strong = labs.iter().filter(|l| chroma(l) >= STRONG_CHROMA).count() as f32 / n;

    // Peso de cada família = soma do croma dos pixels coloridos; e a soma
    // das cores como vetores (a, b), para o matiz médio
    let mut mass: BTreeMap<&str, f32> = BTreeMap::new();
    let (mut sum_a, mut sum_b, mut total) = (0.0f32, 0.0f32, 0.0f32);
    // Croma de cada pixel colorido e o brilho somado (pesado pelo croma), para o bege
    let mut chromas = Vec::new();
    let mut lightness = 0.0f32;
    for l in &labs {
        let c = chroma(l);
        if c >= MIN_CHROMA {
            let hue = l[2].atan2(l[1]).to_degrees();
            *mass.entry(family_of_hue(hue)).or_default() += c;
            sum_a += l[1];
            sum_b += l[2];
            total += c;
            chromas.push(c);
            lightness += l[0] * c;
        }
    }
    let top = mass.iter().max_by(|a, b| a.1.total_cmp(b.1));
    let family = if mean_chroma < NEUTRAL_MEAN_CHROMA || strong < NEUTRAL_STRONG_SHARE {
        NEUTRAL
    } else {
        match top {
            None => NEUTRAL,
            Some((f, m)) => {
                // Famílias vizinhas quase empatadas (o céu do entardecer:
                // azul, rosa e roxo): vale a mistura delas
                let concentration = (sum_a * sum_a + sum_b * sum_b).sqrt() / total.max(1e-6);
                if *m / total.max(1e-6) <= MIX_MAX_TOP_SHARE
                    && concentration >= MIX_MIN_CONCENTRATION
                {
                    family_of_hue(sum_b.atan2(sum_a).to_degrees())
                } else {
                    f
                }
            }
        }
    };

    let family = if matches!(family, "Laranja" | "Amarelo") {
        chromas.sort_by(f32::total_cmp);
        let vivid = chromas[chromas.len() * 9 / 10];
        if vivid < BEIGE_MAX_VIVID && lightness / total >= BEIGE_MIN_BRIGHTNESS {
            BEIGE
        } else {
            family
        }
    } else {
        family
    };

    VideoColors {
        familia: family.to_string(),
        brilho: round3(brightness),
        saturacao: round3(mean_chroma),
        paleta: palette(pixels, &labs),
        bytes,
        emenda: None,
        som: None,
    }
}

/// Croma (intensidade da cor) de uma cor OKLab: 0 é cinza.
fn chroma(lab: &[f32; 3]) -> f32 {
    (lab[1] * lab[1] + lab[2] * lab[2]).sqrt()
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

/// Duração da imagem: a da trilha de vídeo, que pode ser menor que a do
/// arquivo (ex.: áudio mais longo; pedir um quadro depois do fim da imagem
/// não devolve nada). Sem ela, a do arquivo.
fn duration_secs(path: &Path) -> Result<f64, String> {
    let out = tool("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=duration:format=duration",
            "-of",
            "default=nw=1:nk=1",
        ])
        .arg(path)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("ffprobe: {}", e))?;
    // Uma linha para a trilha de vídeo e outra para o arquivo ("N/A" quando
    // não se sabe): vale a menor conhecida
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.trim().parse::<f64>().ok())
        .filter(|d| *d > 0.0)
        .reduce(f64::min)
        .ok_or_else(|| "duração desconhecida".to_string())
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

fn analyze_colors(path: &Path, duration: f64, bytes: u64) -> Result<VideoColors, String> {
    let mut pixels = Vec::with_capacity(FRAMES * FRAME_W * FRAME_H);
    for k in 0..FRAMES {
        let t = duration * (k as f64 + 0.5) / FRAMES as f64;
        pixels.extend(frame_at(path, t)?);
    }
    Ok(analyze_pixels(&pixels, bytes))
}

/// Cores (se `previous` não as tem já), emenda e som de um vídeo, só o que
/// falta. Se só a emenda ou o som falhar, o resto volta junto com o erro, para
/// não medir tudo de novo.
fn analyze_video(
    path: &Path,
    bytes: u64,
    previous: Option<&VideoColors>,
) -> Result<VideoColors, (Option<VideoColors>, String)> {
    let duration = duration_secs(path).map_err(|e| (None, e))?;
    let mut colors = match previous {
        Some(v) => v.clone(),
        None => analyze_colors(path, duration, bytes).map_err(|e| (None, e))?,
    };
    if colors.emenda.is_none() {
        match crate::loopcut::measure(path, duration) {
            Ok(ratio) => colors.emenda = Some(ratio),
            Err(e) => return Err((Some(colors), format!("emenda do loop: {e}"))),
        }
    }
    if colors.som.is_none() {
        match crate::ffmpeg::audible(path) {
            Ok(som) => colors.som = Some(som),
            Err(e) => return Err((Some(colors), format!("som: {e}"))),
        }
    }
    Ok(colors)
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
        result: Result<&'a VideoColors, &'a str>,
    },
}

/// A análise e os vídeos que falharam (nome e erro), ou o erro que impediu
/// tudo (sem ffmpeg, não gravou o arquivo).
pub type AnalysisResult = Result<(Analysis, Vec<(String, String)>), String>;

/// Analisa os vídeos novos ou alterados (em paralelo), tira os que não
/// existem mais e grava `analise.json`. Devolve a análise e os que falharam
/// (nome e erro).
pub fn analyze_folder(
    video_dir: &Path,
    videos: &[String],
    from_scratch: bool,
    on_progress: &(dyn Fn(Progress) + Sync),
) -> AnalysisResult {
    if !crate::ffmpeg::available() {
        return Err(format!(
            "Preciso do ffmpeg para analisar os vídeos. {}",
            crate::ffmpeg::missing_hint()
        ));
    }
    // Do zero: ignora o que já foi medido (o arquivo antigo só é trocado no
    // fim, então parar no meio o mantém)
    let mut analysis = if from_scratch {
        Analysis::default()
    } else {
        Analysis::load(video_dir).unwrap_or_default()
    };
    let stored = analysis.videos.len();
    analysis.videos.retain(|name, _| videos.contains(name));
    let removed = analysis.videos.len() != stored;

    let size = |name: &str| {
        std::fs::metadata(video_dir.join(name))
            .map(|m| m.len())
            .unwrap_or(0)
    };
    // Novos ou alterados: tudo; já analisados mas sem a emenda ou o som: só
    // o que falta
    let todo: Vec<(String, u64, Option<VideoColors>)> = videos
        .iter()
        .filter_map(|n| {
            let bytes = size(n);
            match analysis.videos.get(n) {
                Some(v) if v.bytes == bytes && v.complete() => None,
                Some(v) if v.bytes == bytes => Some((n.clone(), bytes, Some(v.clone()))),
                _ => Some((n.clone(), bytes, None)),
            }
        })
        .collect();
    on_progress(Progress::Start {
        todo: todo.len(),
        skipped: videos.len() - todo.len(),
    });

    let done = AtomicUsize::new(0);
    let results = Mutex::new(Vec::new());
    // Metade dos núcleos: a análise roda sozinha em segundo plano e não pode
    // disputar com o vídeo que está tocando
    let workers = std::thread::available_parallelism()
        .map(|n| (n.get() / 2).max(1))
        .unwrap_or(2);
    for_each_parallel(
        &todo,
        workers,
        || false,
        |(name, bytes, previous)| {
            let result = analyze_video(&video_dir.join(name), *bytes, previous.as_ref());
            let n = done.fetch_add(1, Ordering::Relaxed) + 1;
            on_progress(Progress::Video {
                done: n,
                todo: todo.len(),
                name,
                result: result.as_ref().map_err(|(_, e)| e.as_str()),
            });
            results.lock().unwrap().push((name.clone(), result));
        },
    );

    let mut failed = Vec::new();
    for (name, result) in results.into_inner().unwrap() {
        match result {
            Ok(v) => {
                analysis.videos.insert(name, v);
            }
            Err((colors, e)) => {
                if let Some(v) = colors {
                    analysis.videos.insert(name.clone(), v);
                }
                failed.push((name, e));
            }
        }
    }
    failed.sort();
    // Numa pasta só de leitura (pendrive protegido, rede), a análise vale
    // enquanto o app estiver aberto: o erro vai junto com os que falharam
    if !todo.is_empty() || removed {
        if let Err(e) = analysis.save(video_dir) {
            failed.push((
                ANALYSIS_FILE.to_string(),
                format!("não deu para gravar: {e}"),
            ));
        }
    }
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
            Ok(v) => println!(
                "  [{}/{}] {} → {}{}{}",
                done,
                todo,
                name,
                v.familia,
                match v.emenda {
                    Some(r) if crate::loopcut::is_cut(r) => format!(" · corte no loop ({r})"),
                    _ => String::new(),
                },
                if v.som == Some(true) {
                    " · com som"
                } else {
                    ""
                }
            ),
            Err(e) => eprintln!("  [{}/{}] ⚠️  {}: {}", done, todo, name, e),
        },
    };
    let (analysis, failed) = match analyze_folder(video_dir, videos, false, &print) {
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
    if !failed.is_empty() {
        eprintln!("⚠️  {} vídeo(s) não puderam ser analisados", failed.len());
        return 1;
    }
    0
}

/// Análise rodando em segundo plano (sozinha, ao abrir a pasta ou com vídeos
/// novos, ou pelo botão das configurações).
pub struct AnalysisJob {
    pub dir: PathBuf,
    job: Job<JobState>,
}

#[derive(Default)]
struct JobState {
    done: usize,
    todo: usize,
    result: Option<AnalysisResult>,
}

impl AnalysisJob {
    /// Começa a analisar `dir`; `wake` é chamado a cada vídeo (para a tela
    /// redesenhar).
    /// `from_scratch`: analisa todos de novo, como se não houvesse análise.
    pub fn start(
        dir: PathBuf,
        from_scratch: bool,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let thread_dir = dir.clone();
        let job = Job::spawn(JobState::default(), move |worker| {
            let videos = crate::curation::list_video_names(&thread_dir);
            let progress = |p: Progress| {
                worker.with(|st| match p {
                    Progress::Start { todo, .. } => st.todo = todo,
                    Progress::Video { done, .. } => st.done = done,
                });
                wake();
            };
            let result = analyze_folder(&thread_dir, &videos, from_scratch, &progress);
            worker.with(|st| st.result = Some(result));
            wake();
        });
        AnalysisJob { dir, job }
    }

    /// (feitos, total) até agora.
    pub fn progress(&self) -> (usize, usize) {
        self.job.with(|st| (st.done, st.todo))
    }

    /// O resultado, quando terminar.
    pub fn take_result(&self) -> Option<AnalysisResult> {
        self.job.with(|st| st.result.take())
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
    fn cinza_levemente_tingido_e_sem_cor() {
        // Céu cinza com um leve tom amarelado (como crucifixion_clouds): os
        // pixels passam do mínimo para contar como coloridos, mas nenhum tem
        // cor forte
        let mut px = vec![[77u8, 70, 78]; 500];
        px.extend(vec![[220u8, 212, 185]; 500]);
        let v = analyze_pixels(&px, 0);
        assert_eq!(v.familia, NEUTRAL);
        // Pouca cor forte, mas o bastante: 1% de estrelas azuis
        let mut px = vec![[3u8, 3, 8]; 990];
        px.extend(vec![[60u8, 120, 255]; 10]);
        assert_eq!(analyze_pixels(&px, 0).familia, "Azul");
    }

    #[test]
    fn azul_com_rosa_e_roxo() {
        // Entardecer: azul (40%) e rosa (35%) quase empatados, um pouco de
        // roxo: pela maior fatia daria azul; a mistura é roxa
        let mut px = vec![[40u8, 50, 150]; 400];
        px.extend(vec![[190u8, 90, 140]; 350]);
        px.extend(vec![[110u8, 70, 150]; 250]);
        assert_eq!(analyze_pixels(&px, 0).familia, "Roxo");
        // Cores opostas (azul e laranja): a mistura não vale, fica a maior
        let mut px = vec![[40u8, 70, 200]; 450];
        px.extend(vec![[230u8, 120, 30]; 400]);
        px.extend(vec![[200u8, 40, 40]; 150]);
        assert_eq!(analyze_pixels(&px, 0).familia, "Azul");
    }

    #[test]
    fn laranja_apagado_e_claro_e_bege() {
        // Pão sobre a mesa: laranja apagado e claro
        let mut px = vec![[50u8, 45, 42]; 500];
        px.extend(vec![[170u8, 135, 105]; 500]);
        assert_eq!(analyze_pixels(&px, 0).familia, BEIGE);
        // Fagulhas douradas num fundo preto: tão apagadas, mas escuras
        let mut px = vec![[5u8, 4, 3]; 500];
        px.extend(vec![[90u8, 60, 25]; 500]);
        assert_eq!(analyze_pixels(&px, 0).familia, "Laranja");
        // Laranja vivo e claro continua laranja
        let mut px = vec![[50u8, 45, 42]; 500];
        px.extend(vec![[240u8, 140, 40]; 500]);
        assert_eq!(analyze_pixels(&px, 0).familia, "Laranja");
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
