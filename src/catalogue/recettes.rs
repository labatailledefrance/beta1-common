//! Recettes de la production (A-09) : ce qu'une usine ou une raffinerie consomme et rend, par lot, et les
//! arrivages des ports d'outre-mer (G-03) ; leur encodage dans le catalogue.

use super::{Contenu, IdRessource, ecrire_lots, fini, lire_lots};
use crate::codec::{Invalid, Reader, Result, Writer};

/// Indice d'une recette dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdRecette(pub u16);

/// Une recette : un lot de `intrants` donne un lot de `produits`. Son nom affiché est le texte `recette-<id>`.
#[derive(Debug, Clone, PartialEq)]
pub struct Recette {
    /// Identifiant.
    pub id: String,
    /// Ce qu'un lot consomme, pris aux dépôts du site : au moins une ressource, strictement croissantes,
    /// quantités de plus de 0.
    pub intrants: Vec<(IdRessource, f32)>,
    /// Ce qu'il rend, de même.
    pub produits: Vec<(IdRessource, f32)>,
    /// Durée d'un lot (s), plus de 0, quand le site a juste sa garnison : le double de monde va deux fois plus
    /// vite, et plus de monde encore n'y change rien.
    pub duree: f32,
}

impl Recette {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        ecrire_lots(w, &self.intrants);
        ecrire_lots(w, &self.produits);
        w.f32(self.duree);
    }

    /// Lit la recette d'identifiant `id`, après son identifiant.
    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu, id: String) -> Result<Recette> {
        let x = Recette { id, intrants: lire_lots(r, c)?, produits: lire_lots(r, c)?, duree: fini(r)? };
        let valide = !x.intrants.is_empty() && !x.produits.is_empty() && x.duree > 0.0;
        if valide { Ok(x) } else { Err(Invalid) }
    }
}

/// Arrivages d'un port d'outre-mer (G-03) : ce que des pays non spécifiés y livrent, sans qu'on voie comment.
/// Un port de métropole du même type n'en reçoit pas.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrivages {
    /// Temps d'un arrivage au suivant (s), plus de 0 ; le premier est au début de la partie.
    pub periode: f32,
    /// Ce que chacun apporte : au moins une ressource, strictement croissantes, quantités de plus de 0.
    pub stocks: Vec<(IdRessource, f32)>,
}

impl Arrivages {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.f32(self.periode);
        ecrire_lots(w, &self.stocks);
    }

    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu) -> Result<Arrivages> {
        let x = Arrivages { periode: fini(r)?, stocks: lire_lots(r, c)? };
        if x.periode > 0.0 && !x.stocks.is_empty() { Ok(x) } else { Err(Invalid) }
    }
}
