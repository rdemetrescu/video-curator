//! Corte na volta do loop: compara o último quadro do vídeo com o primeiro
//! (a emenda) e com o movimento normal dele (quadros seguidos no meio). Um
//! vídeo que muda pouco de um quadro para o outro, mas muda muito na emenda,
//! dá um pulo visível a cada volta.
//!
//! O resultado é a razão emenda / movimento: perto de 1, a volta é suave; a
//! partir de [`CUT_RATIO`], é um corte. (Medido nos vídeos da pasta de teste:
//! abaixo de 3 eram suaves, entre 3 e 10 duvidosos, de 10 para cima pulos que
//! se veem na tela.)

use crate::ffmpeg::tool;
use std::path::Path;

/// Razão a partir da qual a volta do loop conta como corte.
pub const CUT_RATIO: f32 = 10.0;
/// Quadros reduzidos, em tons de cinza: basta para ver o pulo.
const W: usize = 64;
const H: usize = 36;
/// Quadros seguidos tirados do meio do vídeo para medir o movimento.
const MOTION_FRAMES: usize = 6;
/// Movimento mínimo considerado (num vídeo quase parado, qualquer
/// diferencinha na emenda daria uma razão enorme).
const MIN_MOTION: f32 = 0.3;
/// Vídeos mais curtos que isso não são medidos (razão 0).
const MIN_DURATION: f64 = 2.0;

/// Corte na emenda: a razão chegou a [`CUT_RATIO`].
pub fn is_cut(ratio: f32) -> bool {
    ratio >= CUT_RATIO
}

/// Razão emenda / movimento do vídeo (ver o começo do módulo), com uma casa
/// decimal.
pub fn measure(path: &Path, duration: f64) -> Result<f32, String> {
    if duration < MIN_DURATION {
        return Ok(0.0);
    }
    let first = frames(path, &["-ss", "0"], 1)?;
    // Do último segundo, fica o último quadro
    let last = frames(path, &["-sseof", "-1"], 0)?;
    let middle = frames(
        path,
        &["-ss", &format!("{:.3}", duration / 2.0)],
        MOTION_FRAMES,
    )?;
    let (Some(first), Some(last)) = (first.first(), last.last()) else {
        return Err("ffmpeg não devolveu o começo ou o fim do vídeo".into());
    };
    if middle.len() < 2 {
        return Err("ffmpeg não devolveu os quadros do meio do vídeo".into());
    }
    let motion: Vec<f32> = middle.windows(2).map(|w| diff(&w[0], &w[1])).collect();
    Ok(round1(ratio(diff(last, first), &motion)))
}

/// Razão entre a diferença na emenda e o movimento típico (o valor do meio
/// para baixo entre as diferenças de quadros seguidos).
fn ratio(seam: f32, motion: &[f32]) -> f32 {
    let mut motion = motion.to_vec();
    motion.sort_by(f32::total_cmp);
    let typical = motion
        .get((motion.len() / 2).saturating_sub(1))
        .copied()
        .unwrap_or(0.0);
    seam / typical.max(MIN_MOTION)
}

/// Diferença média por pixel (0–255) entre dois quadros.
fn diff(a: &[u8], b: &[u8]) -> f32 {
    let total: u64 = a.iter().zip(b).map(|(x, y)| x.abs_diff(*y) as u64).sum();
    total as f32 / a.len().max(1) as f32
}

fn round1(x: f32) -> f32 {
    (x * 10.0).round() / 10.0
}

/// Quadros reduzidos (W×H, cinza) a partir de `seek`; `count` 0 = até o fim.
fn frames(path: &Path, seek: &[&str], count: usize) -> Result<Vec<Vec<u8>>, String> {
    let mut cmd = tool("ffmpeg");
    cmd.args(["-nostdin", "-v", "error"])
        .args(seek)
        .arg("-i")
        .arg(path);
    if count > 0 {
        cmd.args(["-frames:v", &count.to_string()]);
    }
    let out = cmd
        .args([
            "-an",
            "-vf",
            &format!("scale={W}:{H}:flags=area,format=gray"),
            "-f",
            "rawvideo",
            "-",
        ])
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("ffmpeg: {}", e))?;
    let frames: Vec<Vec<u8>> = out
        .stdout
        .as_chunks::<{ W * H }>()
        .0
        .iter()
        .map(|f| f.to_vec())
        .collect();
    if frames.is_empty() {
        return Err(format!(
            "ffmpeg não devolveu os quadros: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn razao_compara_a_emenda_com_o_movimento() {
        // Movimento típico 1 (o valor do meio para baixo de 0,5 1 1 2 9)
        assert_eq!(ratio(12.0, &[9.0, 1.0, 0.5, 2.0, 1.0]), 12.0);
        assert!(is_cut(ratio(12.0, &[9.0, 1.0, 0.5, 2.0, 1.0])));
        assert!(!is_cut(ratio(2.0, &[1.0, 1.0, 1.0])));
        // Vídeo quase parado: o movimento conta como pelo menos 0,3
        assert_eq!(ratio(1.5, &[0.0, 0.0]), 5.0);
    }

    #[test]
    fn diferenca_media_por_pixel() {
        assert_eq!(diff(&[0, 10, 20, 30], &[10, 0, 20, 70]), 15.0);
    }
}
