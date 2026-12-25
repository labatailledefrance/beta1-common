//! Obus éclairants (A-11) : une **fusée** qui s'ouvre en l'air et descend en brûlant sous son parachute ; son encodage
//! dans le catalogue.
//!
//! Elle vole comme une bombe jusqu'au-dessus de son point visé, et n'explose pas ([`TypeBombe::fusee`](super::TypeBombe)).

use super::fini;
use crate::codec::{Invalid, Reader, Result, Writer};

/// Durée au plus où une fusée brûle (s).
pub const DUREE_FUSEE_MAX: f32 = 600.0;

/// Fusée éclairante : la nuit, tireurs et zombies voient comme de jour ce qu'elle éclaire, et sa lumière attire les
/// zombies comme un bruit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fusee {
    /// Rayon éclairé au sol (m).
    pub rayon: f32,
    /// Durée où elle brûle (s), au plus [`DUREE_FUSEE_MAX`].
    pub duree: f32,
    /// Hauteur où elle s'ouvre (m) ; elle s'éteint au sol.
    pub hauteur: f32,
    /// Distance d'où sa lumière attire les zombies (m).
    pub attirance: f32,
}

impl Fusee {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        for x in [self.rayon, self.duree, self.hauteur, self.attirance] {
            w.f32(x);
        }
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<Fusee> {
        let x = Fusee { rayon: fini(r)?, duree: fini(r)?, hauteur: fini(r)?, attirance: fini(r)? };
        let valide = x.rayon > 0.0
            && x.duree > 0.0
            && x.duree <= DUREE_FUSEE_MAX
            && x.hauteur > 0.0
            && x.hauteur <= 5000.0
            && x.attirance >= 0.0;
        if valide { Ok(x) } else { Err(Invalid) }
    }
}
