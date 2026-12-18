//! Proporções de imagem com os nomes usados no mercado (16:9, 21:9...), para
//! vídeos e monitores.
//!
//! Os nomes comerciais nem sempre são a fração exata: 1366×768 é vendido como
//! 16:9 (é 683:384), e 2560×1080 e 3440×1440 como 21:9 (são 2,37 e 2,39). Por
//! isso cada nome cobre uma faixa em torno do valor dele.

/// Nome de mercado e a faixa de largura/altura que ele cobre (inclusive).
struct Named {
    name: &'static str,
    min: f64,
    max: f64,
}

/// `name` com tolerância de 1% em torno de `a/b`.
const fn near(name: &'static str, a: f64, b: f64) -> Named {
    Named {
        name,
        min: a / b * 0.99,
        max: a / b * 1.01,
    }
}

/// Telas e vídeos comuns (largura/altura), do mais estreito ao mais largo:
///
/// - Em pé (monitor girado, celular): 9:21, 9:16 (1080×1920), 10:16
///   (1200×1920), 2:3, 3:4, 4:5.
/// - 1:1: 1080×1080.
/// - 5:4: 1280×1024 (monitores antigos).
/// - 4:3: 640×480, 800×600, 1024×768, 1400×1050, 1600×1200 (TV e
///   projetores antigos; DVD e vídeos antigos).
/// - 3:2: 720×480 (DVD NTSC sem correção de aspecto), 2160×1440, 3000×2000
///   (notebooks Surface).
/// - 16:10: 1280×800, 1440×900, 1680×1050, 1920×1200, 2560×1600 (notebooks e
///   projetores WXGA/WUXGA).
/// - 5:3: 800×480, 1280×768 (telas pequenas, WXGA antigo).
/// - 16:9: 640×360, 854×480, 1280×720, 1366×768, 1600×900, 1920×1080,
///   2560×1440, 3840×2160, 7680×4320 (TVs, monitores e projetores atuais).
/// - 17:9: 2048×1080, 4096×2160 (cinema digital DCI, 1,90:1).
/// - 2:1: 2160×1080 (celulares, "18:9").
/// - 21:9: 2560×1080, 3440×1440, 3840×1600, 5120×2160 (monitores
///   ultrawide; também o cinema 2,35/2,39:1).
/// - 32:10: 3840×1200 (dois 16:10 lado a lado).
/// - 32:9: 3840×1080, 5120×1440 (super ultrawide; dois 16:9 lado a lado).
/// - 48:9: 5760×1080 (três 16:9 lado a lado, para três projetores).
const NAMED: &[Named] = &[
    // 21:9 em pé: a mesma faixa larga, invertida
    Named {
        name: "9:21",
        min: 1.0 / 2.42,
        max: 1.0 / 2.30,
    },
    near("9:16", 9.0, 16.0),
    near("10:16", 10.0, 16.0),
    near("2:3", 2.0, 3.0),
    near("3:4", 3.0, 4.0),
    near("4:5", 4.0, 5.0),
    near("1:1", 1.0, 1.0),
    near("5:4", 5.0, 4.0),
    near("4:3", 4.0, 3.0),
    near("3:2", 3.0, 2.0),
    near("16:10", 16.0, 10.0),
    near("5:3", 5.0, 3.0),
    near("16:9", 16.0, 9.0),
    near("17:9", 256.0, 135.0),
    near("2:1", 2.0, 1.0),
    // 2,33 (21:9 exato) até 2,40 (3840×1600 e o cinema 2,39:1)
    Named {
        name: "21:9",
        min: 2.30,
        max: 2.42,
    },
    near("32:10", 32.0, 10.0),
    near("32:9", 32.0, 9.0),
    near("48:9", 48.0, 9.0),
];

/// O nome de mercado da proporção de `w`×`h`, se ela tiver um.
pub fn market_name(w: i32, h: i32) -> Option<&'static str> {
    if w <= 0 || h <= 0 {
        return None;
    }
    let ratio = w as f64 / h as f64;
    NAMED
        .iter()
        .find(|n| ratio >= n.min && ratio <= n.max)
        .map(|n| n.name)
}

/// Proporção para mostrar: o nome de mercado ("16:9", "21:9"); senão a fração
/// reduzida, se for simples ("24:5"); senão "2,75:1".
pub fn label(w: i32, h: i32) -> String {
    if w <= 0 || h <= 0 {
        return String::new();
    }
    if let Some(name) = market_name(w, h) {
        return name.to_string();
    }
    let g = gcd(w, h);
    let (a, b) = (w / g, h / g);
    if a <= 50 && b <= 50 {
        format!("{a}:{b}")
    } else {
        let ratio = (w as f64 / h as f64 * 100.0).round() / 100.0;
        format!("{}:1", format!("{ratio}").replace('.', ","))
    }
}

/// As duas imagens têm proporções diferentes? Iguais se têm o mesmo nome de
/// mercado (um vídeo 2560×1080 numa tela 3440×1440: os dois são 21:9) ou se
/// diferem em até 1%.
pub fn differs(a: (i32, i32), b: (i32, i32)) -> bool {
    let ((w, h), (sw, sh)) = (a, b);
    if w <= 0 || h <= 0 || sw <= 0 || sh <= 0 {
        return false;
    }
    if let (Some(x), Some(y)) = (market_name(w, h), market_name(sw, sh)) {
        return x != y;
    }
    let ra = w as f64 / h as f64;
    let rb = sw as f64 / sh as f64;
    (ra - rb).abs() / rb > 0.01
}

fn gcd(mut a: i32, mut b: i32) -> i32 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nomes_de_mercado_das_telas_comuns() {
        let cases: &[(i32, i32, &str)] = &[
            (1440, 3440, "9:21"),
            (1080, 1920, "9:16"),
            (1200, 1920, "10:16"),
            (1080, 1620, "2:3"),
            (1080, 1440, "3:4"),
            (1080, 1350, "4:5"),
            (1080, 1080, "1:1"),
            (1280, 1024, "5:4"),
            (640, 480, "4:3"),
            (800, 600, "4:3"),
            (1024, 768, "4:3"),
            (1400, 1050, "4:3"),
            (480, 360, "4:3"),
            (720, 480, "3:2"),
            (540, 360, "3:2"),
            (2160, 1440, "3:2"),
            (1280, 800, "16:10"),
            (1440, 900, "16:10"),
            (1680, 1050, "16:10"),
            (1920, 1200, "16:10"),
            (2560, 1600, "16:10"),
            (800, 480, "5:3"),
            (1280, 768, "5:3"),
            (640, 360, "16:9"),
            (854, 480, "16:9"),
            (856, 480, "16:9"),
            (1280, 720, "16:9"),
            (1360, 768, "16:9"),
            (1366, 768, "16:9"),
            (1600, 900, "16:9"),
            (1896, 1064, "16:9"),
            (1920, 1080, "16:9"),
            (2560, 1440, "16:9"),
            (3840, 2160, "16:9"),
            (400, 224, "16:9"),
            (2048, 1080, "17:9"),
            (4096, 2160, "17:9"),
            (2160, 1080, "2:1"),
            (2520, 1080, "21:9"),
            (2560, 1080, "21:9"),
            (3440, 1440, "21:9"),
            (3840, 1600, "21:9"),
            (5120, 2160, "21:9"),
            (1920, 804, "21:9"),
            (3840, 1200, "32:10"),
            (3840, 1080, "32:9"),
            (5120, 1440, "32:9"),
            (5760, 1080, "48:9"),
        ];
        for &(w, h, name) in cases {
            assert_eq!(label(w, h), name, "{w}×{h}");
        }
    }

    #[test]
    fn sem_nome_de_mercado() {
        assert_eq!(label(2304, 480), "24:5");
        assert_eq!(label(2750, 1000), "11:4");
        assert_eq!(label(2751, 1000), "2,75:1");
        assert_eq!(label(0, 1080), "");
    }

    #[test]
    fn proporcoes_diferentes() {
        assert!(!differs((1920, 1080), (1920, 1080)));
        assert!(!differs((1280, 720), (1366, 768)));
        assert!(!differs((2560, 1080), (3440, 1440)));
        assert!(differs((1920, 1080), (3440, 1440)));
        assert!(differs((1920, 1080), (1920, 1200)));
        assert!(differs((640, 480), (1920, 1080)));
        // Sem nome de mercado: compara os números
        assert!(!differs((2304, 480), (2305, 480)));
        assert!(differs((2304, 480), (1920, 1080)));
    }
}
