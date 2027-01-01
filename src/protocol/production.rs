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

/// Tâches au plus dans la file d'un site.
pub const MAX_FILE: usize = 16;
/// Lots au plus d'une tâche.
pub const MAX_LOTS_TACHE: u16 = 999;

/// Ce qu'un joueur change à la file d'un site ([`Consigne::Produire`]). Une tâche se désigne par sa place et sa recette :
/// si un autre joueur a changé la file entre-temps, le geste ne fait rien.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GesteFile {
    /// Ajouter une tâche au bout, avant celle sans fin s'il y en a une. Sans fin, elle la remplace. La même recette que
    /// la dernière tâche lui ajoute des lots.
    Ajouter {
        /// Une des recettes de son type (indice dans celles du catalogue).
        recette: u16,
        /// Lots à faire, [`MAX_LOTS_TACHE`] au plus ; 0 : sans fin.
        lots: u16,
    },
    /// Retirer une tâche ; ce que son lot entamé a reçu est perdu.
    Retirer {
        /// Sa place, de 0 (en cours).
        place: u8,
        /// Sa recette.
        recette: u16,
    },
    /// Déplacer une tâche ; rien de ce qu'elle a reçu n'est perdu. Celle sans fin reste la dernière.
    Deplacer {
        /// Sa place.
        place: u8,
        /// Sa recette.
        recette: u16,
        /// Sa nouvelle place.
        vers: u8,
    },
    /// Vider la file : le site s'arrête.
    Vider,
}

const AJOUTER: u8 = 0;
const RETIRER: u8 = 1;
const DEPLACER: u8 = 2;
const VIDER: u8 = 3;

/// Une place qui existe dans une file.
fn lire_place(r: &mut Reader<'_>) -> Result<u8> {
    Some(r.u8()?).filter(|p| usize::from(*p) < MAX_FILE).ok_or(Invalid)
}

fn lire_lots(r: &mut Reader<'_>) -> Result<u16> {
    Some(r.u16()?).filter(|l| *l <= MAX_LOTS_TACHE).ok_or(Invalid)
}

impl Codec for GesteFile {
    fn ecrire(&self, w: &mut Writer) {
        match *self {
            GesteFile::Ajouter { recette, lots } => {
                w.u8(AJOUTER);
                w.u16(recette);
                w.u16(lots);
            }
            GesteFile::Retirer { place, recette } => {
                w.u8(RETIRER);
                w.u8(place);
                w.u16(recette);
            }
            GesteFile::Deplacer { place, recette, vers } => {
                w.u8(DEPLACER);
                w.u8(place);
                w.u16(recette);
                w.u8(vers);
            }
            GesteFile::Vider => w.u8(VIDER),
        }
    }

    fn lire(r: &mut Reader<'_>) -> Result<GesteFile> {
        Ok(match r.u8()? {
            AJOUTER => GesteFile::Ajouter { recette: r.u16()?, lots: lire_lots(r)? },
            RETIRER => GesteFile::Retirer { place: lire_place(r)?, recette: r.u16()? },
            DEPLACER => GesteFile::Deplacer { place: lire_place(r)?, recette: r.u16()?, vers: lire_place(r)? },
            VIDER => GesteFile::Vider,
            _ => return Err(Invalid),
        })
    }
}

/// Une tâche de la file d'un site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacheVue {
    /// Sa recette (indice dans celles du catalogue).
    pub recette: u16,
    /// Lots qui lui restent, celui en cours compris ; 0 : sans fin.
    pub lots: u16,
    /// Part faite de son lot : 0 à 255.
    pub avancement: u8,
}

codec_struct!(TacheVue { recette: U16, lots: U16, avancement: U8 } si lots <= MAX_LOTS_TACHE);

/// Une file qui peut exister : au moins une tâche, et seule la dernière est sans fin.
fn file_valide(file: &[TacheVue]) -> bool {
    file.split_last().is_some_and(|(_, avant)| avant.iter().all(|t| t.lots > 0))
}

/// Un site qui a une production choisie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductionVue {
    /// Catégorie du lieu ([`crate::lieux::Lieu::categorie`]).
    pub categorie: u8,
    /// Son rang dans sa catégorie ([`crate::lieux::Lieux::rang`]).
    pub rang: u32,
    /// Où il en est.
    pub etat: EtatProduction,
    /// Sa file, de la tâche en cours à la dernière : de 1 à [`MAX_FILE`].
    pub file: Vec<TacheVue>,
    /// Lots finis depuis le début, toutes recettes confondues.
    pub lots: u32,
    /// Colons qui y travaillent (A-15).
    pub ouvriers: u32,
    /// Ceux d'entre eux qui sont du métier.
    pub qualifies: u32,
}

codec_struct!(ProductionVue {
    categorie: U8, rang: Varint, etat: Lui, file: Liste<Lui, MAX_FILE>, lots: Varint,
    ouvriers: Varint, qualifies: Varint
} si crate::lieux::code_valide(categorie) && qualifies <= ouvriers && file_valide(&file));

impl Cle for ProductionVue {
    type Cle = (u8, u32);
    fn cle(&self) -> (u8, u32) {
        (self.categorie, self.rang)
    }
}
