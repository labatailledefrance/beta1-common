//! Instruction (G-06, A-18) : former en cours de partie une unité d'un autre genre (des miliciens qui
//! deviennent fantassins, des fantassins aguerris qui rejoignent les forces spéciales), dans un camp
//! d'entraînement tenu ; et leur encodage dans le catalogue.

use super::{Contenu, IdUnite, TypeUnite, ecrire_types, fini, lire_types};
use crate::codec::{Invalid, Reader, Result, Writer};

/// Instruction d'une formation : qui peut la suivre, et combien de temps elle dure.
#[derive(Debug, Clone, PartialEq)]
pub struct Instruction {
    /// Durée (s), plus de 0.
    pub duree: f32,
    /// Expérience qu'il faut déjà avoir, dans [0, 1] (A-18).
    pub experience: f32,
    /// Types d'unités qui peuvent la suivre, à pied, strictement croissants.
    pub depuis: Vec<IdUnite>,
}

impl Instruction {
    /// Une unité de ce type et de cette expérience peut la suivre.
    pub fn admet(&self, genre: IdUnite, experience: f32) -> bool {
        self.depuis.binary_search(&genre).is_ok() && experience >= self.experience
    }

    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.f32(self.duree);
        w.f32(self.experience);
        ecrire_types(w, &self.depuis);
    }

    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu) -> Result<Instruction> {
        let x = Instruction { duree: fini(r)?, experience: fini(r)?, depuis: lire_types(r)? };
        let a_pied = |u: &IdUnite| c.unites.get(usize::from(u.0)).is_some_and(TypeUnite::a_pied);
        let valide =
            x.duree > 0.0 && (0.0..=1.0).contains(&x.experience) && !x.depuis.is_empty() && x.depuis.iter().all(a_pied);
        if valide { Ok(x) } else { Err(Invalid) }
    }
}
