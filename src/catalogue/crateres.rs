//! Règles des cratères (B-05), et leur encodage dans le catalogue.

use super::fini;
use crate::codec::{Invalid, Reader, Result, Writer};

/// Règles des cratères (B-05) : la forme de ce qu'une explosion au sol creuse ([`crate::crateres`]), et
/// ce qu'il en reste pour un avion. Le rayon, lui, est celui de l'arme
/// ([`Charge::cratere`](super::Charge::cratere)).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReglesCrateres {
    /// Profondeur au centre, en part du rayon, dans ]0, 2].
    pub profondeur: f32,
    /// Hauteur du bourrelet de terre au bord, en part du rayon, dans [0, 1].
    pub levre: f32,
    /// Jusqu'où il s'étend depuis le centre, en rayons, dans ]1, 4].
    pub etendue: f32,
    /// Bande libre qu'il faut à un avion de part et d'autre de l'axe de sa piste (m), dans [0, 100].
    pub bande: f32,
}

impl ReglesCrateres {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        for x in [self.profondeur, self.levre, self.etendue, self.bande] {
            w.f32(x);
        }
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<ReglesCrateres> {
        let x = ReglesCrateres { profondeur: fini(r)?, levre: fini(r)?, etendue: fini(r)?, bande: fini(r)? };
        let valide = x.profondeur > 0.0
            && x.profondeur <= 2.0
            && (0.0..=1.0).contains(&x.levre)
            && x.etendue > 1.0
            && x.etendue <= 4.0
            && (0.0..=100.0).contains(&x.bande);
        if valide { Ok(x) } else { Err(Invalid) }
    }
}
