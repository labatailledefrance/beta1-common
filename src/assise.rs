//! Assise d'une construction (CONSTRUCTIONS.md, remblai) : à quelle hauteur elle se pose sur le relief, et la terre
//! qu'il faut dessous.
//!
//! Le client la montre avant la pose ; le serveur en allonge le chantier
//! ([`TypeConstruction::duree_sur`](crate::catalogue::TypeConstruction::duree_sur)). Même code des deux côtés.

use crate::catalogue::{PontDuGenie, TypeConstruction};
use crate::emprise::Emprise;
use crate::geo::Pos;

/// Là où un élément au sol se pose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Assise {
    /// Altitude de sa base au centre (m).
    pub base: f32,
    /// Ce qu'elle monte par mètre vers l'avant de son axe.
    pub pente: f32,
    /// Sol à ses quatre coins (m, dans l'ordre d'[`Emprise::coins`]), comme si l'élément était à plat : le remblai va
    /// de là à la base. Un pont n'en a pas.
    pub sols: [f32; 4],
}

impl Assise {
    /// Assise d'un élément au sol du type `t` sur `e` : au plus haut de ses coins ; un pont flottant, au niveau de
    /// l'eau ; un pont d'assaut, d'une rive à l'autre ; un tronçon de piste, au plus haut de chacun de ses bouts, qu'il
    /// partage avec ses voisins. `None` tant que le relief d'un coin n'est pas connu.
    pub fn de(t: &TypeConstruction, e: &Emprise, altitude: impl Fn(Pos) -> Option<f32>) -> Option<Assise> {
        let (base, sols) = au_plus_haut(e, &altitude)?;
        let pont = |base: f32, pente: f32| Assise { base, pente, sols: [base; 4] };
        let entre = |avant: f32, arriere: f32| ((avant + arriere) / 2.0, (avant - arriere) / (2.0 * e.demi[0]));
        Some(match t.pont {
            None if t.piste.is_some() => {
                let (avant, arriere) = (sols[0].max(sols[1]), sols[2].max(sols[3]));
                let (base, pente) = entre(avant, arriere);
                let bouts = [avant, avant, arriere, arriere];
                Assise { base, pente, sols: std::array::from_fn(|k| base - (bouts[k] - sols[k])) }
            }
            None => Assise { base, pente: 0.0, sols },
            Some(PontDuGenie::Flottant) => {
                pont(sols.iter().copied().chain(altitude(e.centre)).fold(f32::MAX, f32::min), 0.0)
            }
            Some(PontDuGenie::Assaut) => {
                let (base, pente) = entre((sols[0] + sols[1]) / 2.0, (sols[2] + sols[3]) / 2.0);
                pont(base, pente)
            }
        })
    }

    /// Terre à mettre sous l'élément du type `t` posé sur `e` (m³) : l'écart moyen entre sa base et le sol, sur toute
    /// son emprise. Aucune sous un terrassement, qui suit le sol, ni sous une remise en état, qui n'y reste pas.
    pub fn remblai(&self, t: &TypeConstruction, e: &Emprise) -> f32 {
        if t.terrassement.is_some() || t.remise.is_some() {
            return 0.0;
        }
        let ecart: f32 = self.sols.iter().map(|s| (self.base - s).max(0.0)).sum::<f32>() / 4.0;
        4.0 * e.demi[0] * e.demi[1] * ecart
    }
}

/// Le plus haut des coins de `e` (m), et le sol à chacun ; `None` tant que le relief de l'un n'est pas connu.
pub fn au_plus_haut(e: &Emprise, altitude: impl Fn(Pos) -> Option<f32>) -> Option<(f32, [f32; 4])> {
    let c = e.coins();
    let sols = [altitude(c[0])?, altitude(c[1])?, altitude(c[2])?, altitude(c[3])?];
    Some((sols.iter().copied().fold(f32::MIN, f32::max), sols))
}
