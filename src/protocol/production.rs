//! Production des usines et des raffineries (A-09).

#[allow(unused_imports)]
use super::*;

/// Où en est un site de production.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EtatProduction {
    /// Il produit.
    Marche,
    /// Il n'a pas sa garnison.
    SansGarnison,
    /// Il est tenu, sans courant (G-04).
    SansCourant,
    /// Il lui manque cette ressource (indice dans celles du catalogue).
    Manque(u16),
    /// L'engin est fini : il lui manque son équipage, des personnes de plus que la garnison exigée.
    SansEquipage,
    /// L'engin fini n'a pas où être mis en service (un emplacement d'avion, de l'eau) : rien d'autre ne se monte.
    SansPlace,
}

const MARCHE: u8 = 0;
const SANS_GARNISON: u8 = 1;
const SANS_COURANT: u8 = 2;
const MANQUE: u8 = 3;
const SANS_EQUIPAGE: u8 = 4;
const SANS_PLACE: u8 = 5;

impl Codec for EtatProduction {
    fn ecrire(&self, w: &mut Writer) {
        match self {
            EtatProduction::Marche => w.u8(MARCHE),
            EtatProduction::SansGarnison => w.u8(SANS_GARNISON),
            EtatProduction::SansCourant => w.u8(SANS_COURANT),
            EtatProduction::SansEquipage => w.u8(SANS_EQUIPAGE),
            EtatProduction::SansPlace => w.u8(SANS_PLACE),
            EtatProduction::Manque(ressource) => {
                w.u8(MANQUE);
                w.u16(*ressource);
            }
        }
    }

    fn lire(r: &mut Reader<'_>) -> Result<EtatProduction> {
        Ok(match r.u8()? {
            MARCHE => EtatProduction::Marche,
            SANS_GARNISON => EtatProduction::SansGarnison,
            SANS_COURANT => EtatProduction::SansCourant,
            MANQUE => EtatProduction::Manque(r.u16()?),
            SANS_EQUIPAGE => EtatProduction::SansEquipage,
            SANS_PLACE => EtatProduction::SansPlace,
            _ => return Err(Invalid),
        })
    }
}

/// Un site qui a une production choisie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProductionVue {
    /// Catégorie du lieu (indice dans [`crate::lieux::CATEGORIES`]).
    pub categorie: u8,
    /// Son rang dans sa catégorie ([`crate::lieux::Lieux::rang`]).
    pub rang: u32,
    /// Sa recette (indice dans celles du catalogue).
    pub recette: u16,
    /// Où il en est.
    pub etat: EtatProduction,
    /// Part faite du lot en cours : 0 à 255.
    pub avancement: u8,
    /// Lots finis depuis le début, toutes recettes confondues.
    pub lots: u32,
    /// Colons qui y travaillent (A-15).
    pub ouvriers: u32,
    /// Ceux d'entre eux qui sont du métier.
    pub qualifies: u32,
}

codec_struct!(ProductionVue {
    categorie: U8, rang: Varint, recette: U16, etat: Lui, avancement: U8, lots: Varint,
    ouvriers: Varint, qualifies: Varint
} si usize::from(categorie) < crate::lieux::CATEGORIES.len() && qualifies <= ouvriers);

impl Cle for ProductionVue {
    type Cle = (u8, u32);
    fn cle(&self) -> (u8, u32) {
        (self.categorie, self.rang)
    }
}
