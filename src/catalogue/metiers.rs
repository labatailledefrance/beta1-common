//! Métiers des colons (A-15, A-18), et les emplois d'un lieu : ce qu'une usine, une raffinerie ou un hôpital offre à
//! ceux qui vivent autour ; leur encodage dans le catalogue.

use super::{Catalogue, Contenu, fini};
use crate::codec::{Invalid, Reader, Result, Writer};

/// Indice d'un métier dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdMetier(pub u16);

/// Un métier. Son nom affiché est le texte `metier-<id>`.
#[derive(Debug, Clone, PartialEq)]
pub struct Metier {
    /// Identifiant.
    pub id: String,
    /// Part des colons qui l'ont, dans ]0, 1] ; toutes ensemble, 1 au plus : les autres n'en ont pas.
    pub part: f32,
}

impl Metier {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.f32(self.part);
    }

    /// Lit le métier d'identifiant `id`, après son identifiant ; `avant` : ceux déjà lus.
    pub(super) fn lire(r: &mut Reader<'_>, avant: &[Metier], id: String) -> Result<Metier> {
        let part = fini(r)?;
        let autres: f32 = avant.iter().map(|m| m.part).sum();
        if part > 0.0 && autres + part <= 1.0 { Ok(Metier { id, part }) } else { Err(Invalid) }
    }
}

/// Ce qu'un lieu offre aux colons qui vivent autour (A-15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Emploi {
    /// Colons qu'il peut faire travailler, au moins 1.
    pub postes: u16,
    /// Le métier qu'il demande.
    pub metier: IdMetier,
}

impl Emploi {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.u16(self.postes);
        w.u16(self.metier.0);
    }

    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu) -> Result<Emploi> {
        let x = Emploi { postes: r.u16()?, metier: IdMetier(r.u16()?) };
        if x.postes > 0 && usize::from(x.metier.0) < c.metiers.len() { Ok(x) } else { Err(Invalid) }
    }
}

impl Catalogue {
    /// Métiers, triés par identifiant.
    pub fn metiers(&self) -> &[Metier] {
        &self.contenu.metiers
    }

    /// Un métier par son indice.
    pub fn metier(&self, id: IdMetier) -> Option<&Metier> {
        self.contenu.metiers.get(usize::from(id.0))
    }

    /// Le métier d'un colon, d'après un aléa uniforme `u` dans [0, 1[ : chacun a sa part ; `None` : aucun.
    pub fn metier_de(&self, u: f32) -> Option<IdMetier> {
        let mut jusque = 0.0;
        let k = self.contenu.metiers.iter().position(|m| {
            jusque += m.part;
            u < jusque
        });
        k.map(|k| IdMetier(k as u16))
    }
}
