//! Règles des gravats d'un bâtiment effondré (B-02), et leur encodage dans le catalogue.

use super::fini;
use crate::codec::{Invalid, Reader, Result, Writer};

/// Règles des gravats (B-02, A-05) : ce qu'un bâtiment effondré laisse au sol
/// ([`crate::gravats`]), infranchissable pour les humains et les véhicules jusqu'à ce que le génie
/// le dégage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReglesGravats {
    /// Étalement autour de l'emprise, en part de la hauteur du bâtiment, dans [0, 1].
    pub etalement: f32,
    /// Hauteur du tas (m) : ce que les zombies ont à monter pour le franchir.
    pub hauteur: f32,
    /// Coût de son franchissement dans leur chemin, en cases de rue.
    pub cout: u16,
}

impl ReglesGravats {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.f32(self.etalement);
        w.f32(self.hauteur);
        w.u16(self.cout);
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<ReglesGravats> {
        let x = ReglesGravats { etalement: fini(r)?, hauteur: fini(r)?, cout: r.u16()? };
        let valide = (0.0..=1.0).contains(&x.etalement) && x.hauteur > 0.0 && x.hauteur <= 100.0;
        if valide { Ok(x) } else { Err(Invalid) }
    }
}
