//! Fleuves où entrent les navires (G-01) : jusqu'où, et sur quelle eau.
//!
//! La carte marine d'une publication s'arrête à l'embouchure : au-delà, l'eau est celle d'une commune, dont le
//! relief ne donne que la surface. Un mod dit où passe un chenal et combien d'eau il garde ; les rives, elles,
//! viennent des tiles.

use super::{ecrire_tiles, lire_tiles};
use crate::codec::{Invalid, Reader, Result, Writer};
use crate::geo::TileId;

/// Profondeur la plus grande d'un fleuve (cm).
pub const PROFONDEUR_FLEUVE_MAX: u16 = 5000;

/// Un fleuve, ou le bief d'un fleuve, ouvert aux navires.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fleuve {
    /// Identifiant.
    pub id: String,
    /// Eau que son chenal garde à toute heure (cm), au moins 1. Là où deux fleuves se recouvrent, la plus grande
    /// l'emporte.
    pub profondeur: u16,
    /// Tiles qu'il traverse, triées, sans doublon ; ce qui n'y est pas de l'eau reste à terre.
    pub tiles: Vec<TileId>,
}

impl Fleuve {
    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.u16(self.profondeur);
        ecrire_tiles(w, &self.tiles);
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant.
    pub(super) fn lire(r: &mut Reader<'_>, id: String) -> Result<Fleuve> {
        let profondeur = r.u16()?;
        let tiles = lire_tiles(r)?;
        if !(1..=PROFONDEUR_FLEUVE_MAX).contains(&profondeur) || tiles.is_empty() {
            return Err(Invalid);
        }
        Ok(Fleuve { id, profondeur, tiles })
    }
}
