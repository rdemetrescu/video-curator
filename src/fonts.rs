//! Catálogo das fontes instaladas no sistema (via fontdb), agrupadas por
//! família, para a janela de escolha da fonte da letra.

use crate::style::FontChoice;
use eframe::egui;
use std::collections::BTreeMap;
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
}

impl FontCatalog {
    fn scan() -> Self {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let mut by_name: BTreeMap<String, Family> = BTreeMap::new();
        for info in db.faces() {
            let path = match &info.source {
                fontdb::Source::File(p) | fontdb::Source::SharedFile(p, _) => p.clone(),
                fontdb::Source::Binary(_) => continue,
            };
            let Some((name, _)) = info.families.first() else {
                continue;
            };
            let face = Face {
                weight: info.weight.0,
                italic: info.style != fontdb::Style::Normal,
                stretch_distance: (info.stretch.to_number() as i32 - 5).unsigned_abs() as u16,
                path,
                index: info.index,
            };
            let family = by_name
                .entry(name.to_lowercase())
                .or_insert_with(|| Family {
                    name: name.clone(),
                    faces: Vec::new(),
                });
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
        let mut families: Vec<Family> = by_name.into_values().collect();
        for f in &mut families {
            f.faces.sort_by_key(|f| (f.italic, f.weight));
        }
        FontCatalog { families }
    }

    pub fn find(&self, name: &str) -> Option<&Family> {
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
}
