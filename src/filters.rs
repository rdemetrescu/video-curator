//! Filtros da lista de vídeos: avaliação (a) e tipo (t), pelas marcações, e
//! emenda do loop (l), pela análise. O filtro de cor fica com a análise
//! (`colors.rs`). Todos se combinam (E): um vídeo aparece se passa em todos.

use crate::curation::{Mark, Status, TAG_CONTADOR};

/// Filtro pela avaliação (favoritado ou marcado para excluir).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RatingFilter {
    #[default]
    All,
    Selected,
    Excluded,
    /// Nem favoritado nem marcado para excluir.
    Unrated,
}

impl RatingFilter {
    pub const ALL: [RatingFilter; 4] = [
        RatingFilter::All,
        RatingFilter::Selected,
        RatingFilter::Excluded,
        RatingFilter::Unrated,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RatingFilter::All => "Todos",
            RatingFilter::Selected => "Favoritos",
            RatingFilter::Excluded => "Excluídos",
            RatingFilter::Unrated => "Não avaliados",
        }
    }

    pub fn passes(self, mark: &Mark) -> bool {
        match self {
            RatingFilter::All => true,
            RatingFilter::Selected => mark.status == Some(Status::Selecionado),
            RatingFilter::Excluded => mark.status == Some(Status::Excluir),
            RatingFilter::Unrated => mark.status.is_none(),
        }
    }
}

/// Filtro pelo tipo: fundos (a maioria) ou contadores (tag "contador").
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum KindFilter {
    #[default]
    All,
    Backgrounds,
    Counters,
}

impl KindFilter {
    pub const ALL: [KindFilter; 3] = [
        KindFilter::All,
        KindFilter::Backgrounds,
        KindFilter::Counters,
    ];

    pub fn label(self) -> &'static str {
        match self {
            KindFilter::All => "Todos",
            KindFilter::Backgrounds => "Fundos",
            KindFilter::Counters => "Contadores",
        }
    }

    pub fn passes(self, mark: &Mark) -> bool {
        match self {
            KindFilter::All => true,
            KindFilter::Backgrounds => !mark.has_tag(TAG_CONTADOR),
            KindFilter::Counters => mark.has_tag(TAG_CONTADOR),
        }
    }
}

/// Filtro pela emenda do loop (medida na análise; ver `loopcut.rs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LoopFilter {
    #[default]
    All,
    /// Pulo visível na volta do loop.
    Cut,
    /// Emenda medida e sem pulo.
    Smooth,
}

impl LoopFilter {
    pub const ALL: [LoopFilter; 3] = [LoopFilter::All, LoopFilter::Cut, LoopFilter::Smooth];

    pub fn label(self) -> &'static str {
        match self {
            LoopFilter::All => "Todos",
            LoopFilter::Cut => "Loop com corte",
            LoopFilter::Smooth => "Loop sem corte",
        }
    }

    /// `cut`: o vídeo tem corte no loop (`None`: ainda não medido).
    pub fn passes(self, cut: Option<bool>) -> bool {
        match self {
            LoopFilter::All => true,
            LoopFilter::Cut => cut == Some(true),
            LoopFilter::Smooth => cut == Some(false),
        }
    }
}

/// O próximo da lista, dando a volta.
pub fn cycle<T: Copy + PartialEq>(list: &[T], current: T) -> T {
    let i = list.iter().position(|x| *x == current).unwrap_or(0);
    list[(i + 1) % list.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(status: Option<Status>, tags: &[&str]) -> Mark {
        Mark {
            status,
            tags: tags.iter().map(|t| t.to_string()).collect(),
        }
    }

    #[test]
    fn avaliacao() {
        let fav = mark(Some(Status::Selecionado), &[]);
        let exc = mark(Some(Status::Excluir), &[]);
        let none = mark(None, &[]);
        assert!(RatingFilter::Selected.passes(&fav) && !RatingFilter::Selected.passes(&exc));
        assert!(RatingFilter::Excluded.passes(&exc) && !RatingFilter::Excluded.passes(&none));
        assert!(RatingFilter::Unrated.passes(&none) && !RatingFilter::Unrated.passes(&fav));
        assert!([&fav, &exc, &none]
            .iter()
            .all(|m| RatingFilter::All.passes(m)));
    }

    #[test]
    fn tipo() {
        let counter = mark(None, &[TAG_CONTADOR]);
        let background = mark(None, &["escurecer"]);
        assert!(KindFilter::Counters.passes(&counter) && !KindFilter::Counters.passes(&background));
        assert!(
            KindFilter::Backgrounds.passes(&background)
                && !KindFilter::Backgrounds.passes(&counter)
        );
    }

    #[test]
    fn ciclo_da_volta() {
        assert_eq!(
            cycle(&RatingFilter::ALL, RatingFilter::Unrated),
            RatingFilter::All
        );
        assert_eq!(
            cycle(&KindFilter::ALL, KindFilter::All),
            KindFilter::Backgrounds
        );
    }
}
