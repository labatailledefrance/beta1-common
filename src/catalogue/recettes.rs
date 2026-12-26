//! Recettes de la production (A-09) : ce qu'une usine ou une raffinerie consomme et rend, par lot, et les
//! arrivages des ports d'outre-mer (G-03) ; leur encodage dans le catalogue.

use super::{Contenu, IdAeronef, IdNavire, IdRessource, IdUnite, ecrire_lots, fini, lire_lots};
use crate::codec::{Invalid, Reader, Result, Writer};

/// Indice d'une recette dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdRecette(pub u16);

/// Ce qu'une usine monte : un véhicule, un aéronef ou un navire (A-09).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engin {
    /// Un véhicule terrestre.
    Unite(IdUnite),
    /// Un hélicoptère ou un avion.
    Aeronef(IdAeronef),
    /// Un navire.
    Navire(IdNavire),
}

/// L'engin neuf que rend un lot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnginNeuf {
    /// Lequel.
    pub quoi: Engin,
    /// Personnes de la garnison qui en deviennent l'équipage, en plus de celles que le lieu exige.
    pub equipage: u8,
    /// Jusqu'où il peut être mis en service (m), plus de 0 : l'emplacement libre d'un avion, l'eau d'un navire. Un
    /// véhicule ou un hélicoptère sort au plus près.
    pub portee: f32,
}

impl EnginNeuf {
    fn ecrire(&self, w: &mut Writer) {
        let (sorte, id) = match self.quoi {
            Engin::Unite(x) => (UNITE, x.0),
            Engin::Aeronef(x) => (AERONEF, x.0),
            Engin::Navire(x) => (NAVIRE, x.0),
        };
        w.u8(sorte);
        w.u16(id);
        w.u8(self.equipage);
        w.f32(self.portee);
    }

    /// Lit l'engin que dit l'octet `sorte`.
    fn lire(sorte: u8, r: &mut Reader<'_>, c: &Contenu) -> Result<EnginNeuf> {
        let id = r.u16()?;
        let k = usize::from(id);
        let (quoi, connu) = match sorte {
            // Une personne ne se fabrique pas.
            UNITE => (Engin::Unite(IdUnite(id)), c.unites.get(k).is_some_and(|t| t.vehicule.is_some())),
            AERONEF => (Engin::Aeronef(IdAeronef(id)), k < c.aeronefs.len()),
            NAVIRE => (Engin::Navire(IdNavire(id)), k < c.navires.len()),
            _ => return Err(Invalid),
        };
        let x = EnginNeuf { quoi, equipage: r.u8()?, portee: fini(r)? };
        if connu && x.portee > 0.0 { Ok(x) } else { Err(Invalid) }
    }
}

/// Octet qui dit ce qu'une recette monte.
const RIEN: u8 = 0;
const UNITE: u8 = 1;
const AERONEF: u8 = 2;
const NAVIRE: u8 = 3;

/// Une recette : un lot de `intrants` donne un lot de `produits`, ou un engin neuf, ou les deux. Son nom affiché est le
/// texte `recette-<id>`.
#[derive(Debug, Clone, PartialEq)]
pub struct Recette {
    /// Identifiant.
    pub id: String,
    /// Ce qu'un lot consomme, pris aux dépôts du site : au moins une ressource, strictement croissantes,
    /// quantités de plus de 0.
    pub intrants: Vec<(IdRessource, f32)>,
    /// Ce qu'il rend, de même ; vide seulement si le lot monte un engin.
    pub produits: Vec<(IdRessource, f32)>,
    /// L'engin qu'il monte.
    pub engin: Option<EnginNeuf>,
    /// Durée d'un lot (s), plus de 0, quand le site a juste sa garnison : le double de monde va deux fois plus
    /// vite, pas davantage ; les colons qui y travaillent s'y ajoutent ([`Emploi`](super::Emploi)).
    pub duree: f32,
}

impl Recette {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        ecrire_lots(w, &self.intrants);
        ecrire_lots(w, &self.produits);
        w.f32(self.duree);
        match &self.engin {
            None => w.u8(RIEN),
            Some(x) => x.ecrire(w),
        }
    }

    /// Lit la recette d'identifiant `id`, après son identifiant.
    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu, id: String) -> Result<Recette> {
        let (intrants, produits, duree) = (lire_lots(r, c)?, lire_lots(r, c)?, fini(r)?);
        let engin = match r.u8()? {
            RIEN => None,
            sorte => Some(EnginNeuf::lire(sorte, r, c)?),
        };
        let x = Recette { id, intrants, produits, engin, duree };
        let valide = !x.intrants.is_empty() && (!x.produits.is_empty() || x.engin.is_some()) && x.duree > 0.0;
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
