//! Règles des cours d'eau (A-08), et leur encodage dans le catalogue.

use super::fini;
use crate::codec::{Invalid, Reader, Result, Writer};

/// Règles des cours d'eau (A-08) : seuls les étroits se passent à gué ; les autres arrêtent les humains et les
/// véhicules, pas les zombies, qui marchent au fond.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReglesEaux {
    /// Largeur au plus d'un cours d'eau qui se passe à gué (m), dans [0, 100] ([`crate::tile::passage::gues`]).
    pub gue: f32,
    /// Allure de qui le passe, en part de sa vitesse, dans ]0, 1].
    pub allure: f32,
}

impl ReglesEaux {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.f32(self.gue);
        w.f32(self.allure);
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<ReglesEaux> {
        let x = ReglesEaux { gue: fini(r)?, allure: fini(r)? };
        let valide = (0.0..=100.0).contains(&x.gue) && x.allure > 0.0 && x.allure <= 1.0;
        if valide { Ok(x) } else { Err(Invalid) }
    }
}
