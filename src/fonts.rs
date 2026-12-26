//! Catálogo das fontes instaladas no sistema (via fontdb), agrupadas por
//! família, para a janela de escolha da fonte da letra. Ficam de fora as
//! fontes sem as letras do português, e famílias que desenham as letras do
//! mesmo jeito (ex.: as variantes Mono/Propo/DZ das Nerd Fonts) viram uma só.

use crate::style::FontChoice;
use eframe::egui;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

#[derive(Clone, Debug)]
pub struct Face {
    pub weight: u16,
    pub italic: bool,
    /// Distância da largura normal (0 = normal; condensadas/expandidas > 0).
    pub stretch_distance: u16,
    pub path: PathBuf,
    pub index: u32,
}

impl Face {
    /// "Negrito", "Normal itálico", ...
    pub fn label(&self) -> String {
        let name = match self.weight {
            0..=149 => "Fina",
            150..=249 => "Extrafina",
            250..=349 => "Leve",
            350..=449 => "Normal",
            450..=549 => "Média",
            550..=649 => "Seminegrito",
            650..=749 => "Negrito",
            750..=849 => "Extranegrito",
            _ => "Preta",
        };
        if self.italic {
            format!("{} itálico ({})", name, self.weight)
        } else {
            format!("{} ({})", name, self.weight)
        }
    }

    pub fn choice(&self, family: &str) -> FontChoice {
        FontChoice {
            family: family.to_string(),
            weight: self.weight,
            italic: self.italic,
            path: self.path.clone(),
            index: self.index,
        }
    }
}

pub struct Family {
    pub name: String,
    /// Ordenadas: normais antes das itálicas, da mais fina à mais grossa.
    pub faces: Vec<Face>,
}

impl Family {
    /// A face mais parecida com o peso/itálico desejados.
    pub fn closest(&self, weight: u16, italic: bool) -> &Face {
        self.faces
            .iter()
            .min_by_key(|f| (f.italic != italic, (f.weight as i32 - weight as i32).abs()))
            .expect("família sem faces")
    }
}

pub struct FontCatalog {
    pub families: Vec<Family>,
    /// Nome (minúsculo) de uma família agrupada → nome da que ficou na lista.
    aliases: HashMap<String, String>,
}

/// Letras que a fonte precisa ter para aparecer na lista.
const REQUIRED: &str = "AZaz09áâãàçéêíóôõúÁÂÃÀÇÉÊÍÓÔÕÚ";
/// Letras cujo desenho identifica a fonte (para agrupar variantes iguais).
const SAMPLE: &str = "AaBbCcEeGgJjKkMmQqRrSsTtWwYyçã,";

/// Acumula o desenho de um glifo num hash.
struct HashPen<'a>(&'a mut std::collections::hash_map::DefaultHasher);

impl HashPen<'_> {
    fn point(&mut self, x: f32, y: f32) {
        (x.round() as i32, y.round() as i32).hash(self.0);
    }
}

impl OutlinePen for HashPen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        0u8.hash(self.0);
        self.point(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        1u8.hash(self.0);
        self.point(x, y);
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        2u8.hash(self.0);
        self.point(cx0, cy0);
        self.point(x, y);
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        3u8.hash(self.0);
        self.point(cx0, cy0);
        self.point(cx1, cy1);
        self.point(x, y);
    }
    fn close(&mut self) {
        4u8.hash(self.0);
    }
}

/// Algumas fontes de símbolos (ex.: D050000L, Standard Symbols PS em .otf)
/// dizem ter as letras latinas, mas desenham símbolos no lugar: o nome interno
/// do glifo do "a" é "a1" ou "alpha", não "a". Só vale quando a fonte tem
/// nomes de verdade (muitas TrueType não têm).
fn letters_named_as_symbols(font: &FontRef, charmap: &skrifa::charmap::Charmap) -> bool {
    let names = skrifa::GlyphNames::new(font);
    "abc".chars().all(|c| {
        let Some(name) = charmap.map(c).and_then(|g| names.get(g)) else {
            return false;
        };
        let name = name.as_str();
        !name.is_empty()
            && !name.starts_with("gid")
            && name != c.to_string()
            && !name.eq_ignore_ascii_case(&format!("uni{:04X}", c as u32))
            && !name.eq_ignore_ascii_case(&format!("u{:04X}", c as u32))
    })
}

/// `None` se a fonte não serve para a letra (fonte de símbolos, falta algum
/// acento ou não tem contornos); senão, uma "impressão digital" do desenho das letras: fontes
/// com a mesma impressão aparecem iguais na projeção.
fn inspect(data: &[u8], index: u32) -> Option<u64> {
    let font = FontRef::from_index(data, index).ok()?;
    let charmap = font.charmap();
    // Fontes "symbol" (dingbats etc.) põem símbolos no lugar das letras
    if charmap.is_symbol() || !REQUIRED.chars().all(|c| charmap.map(c).is_some()) {
        return None;
    }
    if letters_named_as_symbols(&font, &charmap) {
        return None;
    }
    let outlines = font.outline_glyphs();
    let metrics = font.glyph_metrics(Size::unscaled(), LocationRef::default());
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for c in SAMPLE.chars() {
        let gid = charmap.map(c)?;
        let glyph = outlines.get(gid)?;
        let settings = DrawSettings::unhinted(Size::unscaled(), LocationRef::default());
        glyph.draw(settings, &mut HashPen(&mut hasher)).ok()?;
        metrics
            .advance_width(gid)
            .map(|w| w.round() as i32)
            .hash(&mut hasher);
    }
    Some(hasher.finish())
}

/// Faixa do eixo de peso (`wght`) de uma fonte variável; `None` numa fonte
/// comum, de um peso só.
pub fn weight_range(data: &[u8], index: u32) -> Option<(f32, f32)> {
    let font = FontRef::from_index(data, index).ok()?;
    let axis = font
        .axes()
        .iter()
        .find(|a| a.tag() == skrifa::Tag::new(b"wght"))?;
    (axis.max_value() > axis.min_value()).then(|| (axis.min_value(), axis.max_value()))
}

/// Pesos oferecidos numa fonte variável: as centenas dentro da faixa, mais as
/// pontas (ex.: 100–900 dá 100, 200, ..., 900; 250–750 dá 250, 300, ..., 750).
fn variable_weights(min: f32, max: f32) -> Vec<u16> {
    let (lo, hi) = (min.round().max(1.0) as u16, max.round().min(1000.0) as u16);
    let mut weights = vec![lo];
    weights.extend(
        (lo / 100 + 1..=hi / 100)
            .map(|c| c * 100)
            .filter(|&w| w > lo && w < hi),
    );
    if hi > lo {
        weights.push(hi);
    }
    weights
}

impl FontCatalog {
    fn scan() -> Self {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let mut by_name: BTreeMap<String, Family> = BTreeMap::new();
        let mut ids = HashMap::new();
        for info in db.faces() {
            let path = match &info.source {
                fontdb::Source::File(p) | fontdb::Source::SharedFile(p, _) => p.clone(),
                fontdb::Source::Binary(_) => continue,
            };
            let Some((name, _)) = info.families.first() else {
                continue;
            };
            ids.insert((path.clone(), info.index), info.id);
            // Fonte variável: um arquivo com todos os pesos; vira uma face por peso
            let weights = db
                .with_face_data(info.id, weight_range)
                .flatten()
                .map(|(min, max)| variable_weights(min, max))
                .unwrap_or_else(|| vec![info.weight.0]);
            let family = by_name
                .entry(name.to_lowercase())
                .or_insert_with(|| Family {
                    name: name.clone(),
                    faces: Vec::new(),
                });
            for weight in weights {
                let face = Face {
                    weight,
                    italic: info.style != fontdb::Style::Normal,
                    stretch_distance: (info.stretch.to_number() as i32 - 5).unsigned_abs() as u16,
                    path: path.clone(),
                    index: info.index,
                };
                // Mesmo peso/estilo em larguras ou formatos diferentes: fica a de
                // largura mais próxima da normal (ex.: DejaVu Serif, não a Condensed)
                match family
                    .faces
                    .iter_mut()
                    .find(|f| f.weight == face.weight && f.italic == face.italic)
                {
                    Some(f) if face.stretch_distance < f.stretch_distance => *f = face,
                    Some(_) => {}
                    None => family.faces.push(face),
                }
            }
        }
        let mut families: Vec<Family> = by_name.into_values().collect();
        for f in &mut families {
            f.faces.sort_by_key(|f| (f.italic, f.weight));
        }
        // Impressão digital da face normal de cada família (None = fora da lista)
        let prints: Vec<Option<u64>> = families
            .iter()
            .map(|fam| {
                let face = fam.closest(400, false);
                let id = *ids.get(&(face.path.clone(), face.index))?;
                db.with_face_data(id, inspect).flatten()
            })
            .collect();
        Self::group(families, &prints)
    }

    /// Tira as famílias sem impressão e junta as de impressão igual, ficando
    /// a de nome mais curto (as outras viram apelidos dela).
    fn group(families: Vec<Family>, prints: &[Option<u64>]) -> Self {
        let mut keeper: HashMap<u64, usize> = HashMap::new();
        for (i, (fam, print)) in families.iter().zip(prints).enumerate() {
            let Some(print) = print else { continue };
            let k = keeper.entry(*print).or_insert(i);
            let current = &families[*k].name;
            if (fam.name.len(), &fam.name) < (current.len(), current) {
                *k = i;
            }
        }
        let kept: HashMap<usize, u64> = keeper.iter().map(|(p, i)| (*i, *p)).collect();
        let mut aliases = HashMap::new();
        for (fam, print) in families.iter().zip(prints) {
            if let Some(k) = print.map(|p| keeper[&p]) {
                if families[k].name != fam.name {
                    aliases.insert(fam.name.to_lowercase(), families[k].name.clone());
                }
            }
        }
        let families = families
            .into_iter()
            .enumerate()
            .filter(|(i, _)| kept.contains_key(i))
            .map(|(_, f)| f)
            .collect();
        FontCatalog { families, aliases }
    }

    /// Um catálogo com estas famílias, sem ler o disco (para os testes).
    #[cfg(test)]
    pub fn from_families(families: Vec<Family>) -> Self {
        FontCatalog {
            families,
            aliases: HashMap::new(),
        }
    }

    /// A família com esse nome, ou a que a representa na lista.
    pub fn find(&self, name: &str) -> Option<&Family> {
        let name = self
            .aliases
            .get(&name.to_lowercase())
            .map(String::as_str)
            .unwrap_or(name);
        self.families
            .iter()
            .find(|f| f.name.eq_ignore_ascii_case(name))
    }
}

/// Catálogo carregado em segundo plano; `get()` devolve `None` até terminar.
#[derive(Clone)]
pub struct LazyCatalog(Arc<OnceLock<FontCatalog>>);

impl LazyCatalog {
    pub fn start(ctx: &egui::Context) -> Self {
        let cell = Arc::new(OnceLock::new());
        let (c, ctx) = (cell.clone(), ctx.clone());
        let spawned = std::thread::Builder::new()
            .name("fontes".into())
            .spawn(move || {
                let _ = c.set(FontCatalog::scan());
                ctx.request_repaint_of(egui::ViewportId::ROOT);
            });
        if spawned.is_err() {
            let _ = cell.set(FontCatalog::scan());
        }
        LazyCatalog(cell)
    }

    pub fn get(&self) -> Option<&FontCatalog> {
        self.0.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(weight: u16, italic: bool) -> Face {
        Face {
            weight,
            italic,
            stretch_distance: 0,
            path: PathBuf::new(),
            index: 0,
        }
    }

    #[test]
    fn face_mais_proxima_prefere_mesmo_estilo() {
        let fam = Family {
            name: "X".into(),
            faces: vec![face(400, false), face(700, false), face(700, true)],
        };
        assert_eq!(fam.closest(800, false).weight, 700);
        assert!(!fam.closest(800, false).italic);
        assert!(fam.closest(400, true).italic);
        assert_eq!(fam.closest(300, false).weight, 400);
    }

    fn family(name: &str) -> Family {
        Family {
            name: name.into(),
            faces: vec![face(400, false)],
        }
    }

    #[test]
    fn pesos_da_fonte_variavel() {
        assert_eq!(
            variable_weights(100.0, 900.0),
            [100, 200, 300, 400, 500, 600, 700, 800, 900]
        );
        assert_eq!(
            variable_weights(250.0, 750.0),
            [250, 300, 400, 500, 600, 700, 750]
        );
        assert_eq!(variable_weights(400.0, 400.0), [400]);
    }

    #[test]
    fn agrupa_variantes_e_tira_fontes_sem_acentos() {
        let fams = ["Meslo Mono", "Meslo", "Meslo Propo", "Símbolos", "DejaVu"]
            .map(family)
            .into();
        let cat = FontCatalog::group(fams, &[Some(1), Some(1), Some(1), None, Some(2)]);
        let names: Vec<_> = cat.families.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Meslo", "DejaVu"]);
        assert_eq!(cat.find("meslo propo").unwrap().name, "Meslo");
        assert_eq!(cat.find("DejaVu").unwrap().name, "DejaVu");
        assert!(cat.find("Símbolos").is_none());
    }
}
