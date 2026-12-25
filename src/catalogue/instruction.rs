//! Instruction (G-06, A-18) : former en cours de partie une unité d'un autre genre (des miliciens qui
//! deviennent fantassins, des fantassins aguerris qui rejoignent les forces spéciales), dans un camp
//! d'entraînement tenu ; et leur encodage dans le catalogue.

use super::{Contenu, IdUnite, TypeUnite, ecrire_types, fini, lire_types};
use crate::codec::{Invalid, Reader, Result, Writer};
use crate::lieux::{Lieu, Lieux};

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

/// Camps d'entraînement : lesquels des lieux de la carte en sont, et la garnison qui les tient (LOCATIONS).
/// Sans elle, l'instruction s'arrête, et reprend quand elle revient.
#[derive(Debug, Clone, PartialEq)]
pub struct ReglesCamps {
    /// Leurs noms ([`Lieu::nom`]), strictement croissants.
    pub lieux: Vec<String>,
    /// Rayon de leur emprise autour du lieu (m), plus de 0.
    pub rayon: f32,
    /// Garnison : au moins ce nombre d'unités de `unites` dans l'emprise.
    pub garnison: u16,
    /// Types d'unités qui comptent pour la garnison (le génie), strictement croissants.
    pub unites: Vec<IdUnite>,
}

impl ReglesCamps {
    /// Les camps parmi les lieux de la publication, dans leur ordre : le même au serveur et au client.
    pub fn camps<'a>(&'a self, lieux: &'a Lieux) -> impl Iterator<Item = &'a Lieu> {
        lieux.lieux().iter().filter(|l| self.lieux.binary_search(&l.nom).is_ok())
    }

    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.varint(self.lieux.len() as u64);
        for l in &self.lieux {
            w.string(l);
        }
        w.f32(self.rayon);
        w.u16(self.garnison);
        ecrire_types(w, &self.unites);
    }

    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu) -> Result<ReglesCamps> {
        let k = r.count()?;
        let mut lieux: Vec<String> = Vec::new();
        for _ in 0..k {
            let l = r.string()?;
            if lieux.last().is_some_and(|p| *p >= l) {
                return Err(Invalid);
            }
            lieux.push(l);
        }
        let x = ReglesCamps { lieux, rayon: fini(r)?, garnison: r.u16()?, unites: lire_types(r)? };
        let valide = x.rayon > 0.0
            && (x.garnison == 0 || !x.unites.is_empty())
            && x.unites.iter().all(|u| usize::from(u.0) < c.unites.len());
        if valide { Ok(x) } else { Err(Invalid) }
    }
}
