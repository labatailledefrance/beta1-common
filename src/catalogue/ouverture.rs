//! Ordres donnés au départ d'un scénario (G-06) : la partie s'ouvre avec ses patrouilles, ses gardes et ses navettes déjà
//! à l'œuvre, sans attendre un joueur.
//!
//! Au départ, les constructions et les dépôts n'ont pas encore de numéro : une consigne qui en vise un le désigne par son
//! point, et le serveur prend le plus proche.

#[allow(unused_imports)]
use super::*;
use crate::protocol::{Consigne, ecrire_consigne, lire_consigne};

/// Un ordre du départ.
#[derive(Debug, Clone, PartialEq)]
pub struct OrdreInitial {
    /// À qui.
    pub qui: Destinataire,
    /// Ce qu'on lui demande.
    pub consigne: ConsigneInitiale,
}

/// Qui reçoit un [`OrdreInitial`] : le rang de ce qu'a posé le scénario.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destinataire {
    /// Un groupe ad hoc ([`Scenario::groupes`]).
    Groupe(u16),
    /// Une formation ([`Scenario::formations`]).
    Formation(u16),
    /// Un des groupes que pose une formation : le rang de la formation, puis le sien ([`FormationInitiale::places`]).
    Place(u16, u16),
    /// Un groupe naval ou une patrouille d'aéronefs ([`Scenario::constitues`]).
    Constitue(u16),
}

/// Consigne d'un [`OrdreInitial`].
#[derive(Debug, Clone, PartialEq)]
pub enum ConsigneInitiale {
    /// Telle quelle : elle ne vise que des points ([`ConsigneInitiale::admet`]).
    Telle(Consigne),
    /// Monter à la tour de guet la plus proche de ce point.
    Poster(Pos),
    /// Traiter les corps, affecté au site le plus proche de ce point (A-16).
    TraiterCorps(Pos),
    /// Navette de fret, sans fin, du dépôt le plus proche de `de` à celui le plus proche de `vers`.
    Navette {
        /// Où charger.
        de: Pos,
        /// Ce qu'on y charge.
        ressource: IdRessource,
        /// Où décharger.
        vers: Pos,
    },
}

const TELLE: u8 = 0;
const POSTER: u8 = 1;
const TRAITER_CORPS: u8 = 2;
const NAVETTE: u8 = 3;

impl ConsigneInitiale {
    /// Une consigne qui ne vise que des points, et qui dure : rejoindre, parcourir, patrouiller, bâtir, approvisionner.
    pub fn admet(c: &Consigne) -> bool {
        matches!(
            c,
            Consigne::Rejoindre { .. }
                | Consigne::Parcourir(_)
                | Consigne::Patrouiller(_)
                | Consigne::Batir { .. }
                | Consigne::Approvisionner { .. }
        )
    }
}

impl OrdreInitial {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        let (genre, rang, place) = match self.qui {
            Destinataire::Groupe(n) => (0, n, None),
            Destinataire::Formation(n) => (1, n, None),
            Destinataire::Constitue(n) => (2, n, None),
            Destinataire::Place(n, k) => (3, n, Some(k)),
        };
        w.u8(genre);
        w.u16(rang);
        place.into_iter().for_each(|k| w.u16(k));
        match &self.consigne {
            ConsigneInitiale::Telle(c) => {
                w.u8(TELLE);
                ecrire_consigne(w, c);
            }
            ConsigneInitiale::Poster(p) => {
                w.u8(POSTER);
                w.pos(*p);
            }
            ConsigneInitiale::TraiterCorps(p) => {
                w.u8(TRAITER_CORPS);
                w.pos(*p);
            }
            ConsigneInitiale::Navette { de, ressource, vers } => {
                w.u8(NAVETTE);
                w.pos(*de);
                w.u16(ressource.0);
                w.pos(*vers);
            }
        }
    }

    /// Lit un ordre ; le scénario a tant de `groupes` et de groupes `constitues`, et ces `formations`.
    pub(super) fn lire(
        r: &mut Reader<'_>,
        c: &Contenu,
        (groupes, formations, constitues): (usize, &[FormationInitiale], usize),
    ) -> Result<OrdreInitial> {
        let (genre, rang) = (r.u8()?, r.u16()?);
        let n = usize::from(rang);
        let qui = match genre {
            0 if n < groupes => Destinataire::Groupe(rang),
            1 if n < formations.len() => Destinataire::Formation(rang),
            2 if n < constitues => Destinataire::Constitue(rang),
            3 => {
                let k = r.u16()?;
                if formations.get(n).is_none_or(|f| usize::from(k) >= f.places.len()) {
                    return Err(Invalid);
                }
                Destinataire::Place(rang, k)
            }
            _ => return Err(Invalid),
        };
        let consigne = match r.u8()? {
            TELLE => {
                let x = lire_consigne(r)?;
                if !ConsigneInitiale::admet(&x) {
                    return Err(Invalid);
                }
                ConsigneInitiale::Telle(x)
            }
            POSTER => ConsigneInitiale::Poster(r.pos()?),
            TRAITER_CORPS => ConsigneInitiale::TraiterCorps(r.pos()?),
            NAVETTE => ConsigneInitiale::Navette { de: r.pos()?, ressource: ressource(r, c)?, vers: r.pos()? },
            _ => return Err(Invalid),
        };
        Ok(OrdreInitial { qui, consigne })
    }
}
