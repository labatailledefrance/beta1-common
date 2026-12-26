//! Transport aérien : véhicules en soute, parachutistes (D-05), treuil, charge sous élingue et héliportage des
//! hélicoptères, ravitaillement en vol ; leur encodage.

use super::feu::lire_option;
use super::{Motorisation, fini};
use crate::codec::{Invalid, Reader, Result, Writer};

/// Soute à véhicules d'un avion de transport : posé, des véhicules y montent par la rampe et s'y rangent l'un derrière
/// l'autre, avec ceux qu'ils portent. Elle porte des véhicules ou du fret, pas les deux à la fois.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SouteVehicules {
    /// Masse des véhicules au plus (kg).
    pub masse: f32,
    /// Longueur du plancher (m).
    pub longueur: f32,
    /// Largeur du plancher (m).
    pub largeur: f32,
}

impl SouteVehicules {
    /// `nouveau` y tient-il, avec ceux qui y sont déjà ?
    pub fn accueille<'a>(&self, dedans: impl IntoIterator<Item = &'a Motorisation>, nouveau: &Motorisation) -> bool {
        let depart = (nouveau.masse, nouveau.longueur);
        let (masse, longueur) = dedans.into_iter().fold(depart, |(m, l), v| (m + v.masse, l + v.longueur));
        nouveau.largeur <= self.largeur && masse <= self.masse && longueur <= self.longueur
    }

    pub(super) fn ecrire(&self, w: &mut Writer) {
        for v in [self.masse, self.longueur, self.largeur] {
            w.f32(v);
        }
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<SouteVehicules> {
        let s = SouteVehicules { masse: fini(r)?, longueur: fini(r)?, largeur: fini(r)? };
        if s.masse.min(s.longueur).min(s.largeur) > 0.0 { Ok(s) } else { Err(Invalid) }
    }
}

/// Saut des passagers en parachute (ordre Larguer) : ils quittent l'aéronef le long de l'axe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Saut {
    /// Hauteur du saut au-dessus du sol (m).
    pub hauteur: f32,
    /// Vitesse de descente sous voile (m/s).
    pub descente: f32,
    /// Écart entre deux parachutistes le long de l'axe (m).
    pub intervalle: f32,
}

impl Saut {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        for v in [self.hauteur, self.descente, self.intervalle] {
            w.f32(v);
        }
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<Saut> {
        let s = Saut { hauteur: fini(r)?, descente: fini(r)?, intervalle: fini(r)? };
        if s.hauteur.min(s.descente).min(s.intervalle) > 0.0 { Ok(s) } else { Err(Invalid) }
    }
}

/// Treuil d'un hélicoptère : là où il ne peut pas se poser, ou au-dessus d'un bâtiment, on monte à bord et on en descend
/// un par un pendant qu'il se tient en vol stationnaire bas ([`PhaseVol::Treuil`](crate::protocol::PhaseVol::Treuil)).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Treuil {
    /// Hauteur du vol stationnaire au-dessus du sol, ou du toit (m).
    pub hauteur: f32,
    /// Durée de la montée d'une personne, câble descendu puis remonté (s).
    pub montee: f32,
    /// Durée de la descente d'une personne, à la corde lisse (s).
    pub descente: f32,
}

impl Treuil {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        for v in [self.hauteur, self.montee, self.descente] {
            w.f32(v);
        }
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<Treuil> {
        let t = Treuil { hauteur: fini(r)?, montee: fini(r)?, descente: fini(r)? };
        if t.hauteur.min(t.montee).min(t.descente) > 0.0 { Ok(t) } else { Err(Invalid) }
    }
}

/// Élingue d'un hélicoptère : il emporte un véhicule léger suspendu sous lui, avec ceux qu'il porte. Accroché quand
/// l'hélicoptère est posé, le véhicule est déposé là où il allait se poser.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Elingue {
    /// Masse suspendue au plus (kg).
    pub masse: f32,
    /// Longueur des sangles (m) : le véhicule pend à cette distance sous l'hélicoptère.
    pub longueur: f32,
    /// Vitesse de croisière avec une charge suspendue (m/s), au plus celle de l'hélicoptère.
    pub vitesse: f32,
}

impl Elingue {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        for v in [self.masse, self.longueur, self.vitesse] {
            w.f32(v);
        }
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<Elingue> {
        let e = Elingue { masse: fini(r)?, longueur: fini(r)?, vitesse: fini(r)? };
        if e.masse.min(e.longueur).min(e.vitesse) > 0.0 { Ok(e) } else { Err(Invalid) }
    }
}

/// Héliportage (ordre `Transborder`) : un hélicoptère vide un navire à pont d'envol de ses formations à pied, par
/// rotations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heliportage {
    /// Durée d'un embarquement sur le pont (s) : ceux d'une rotation montent ensemble.
    pub chargement: f32,
}

impl Heliportage {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.f32(self.chargement);
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<Heliportage> {
        let h = Heliportage { chargement: fini(r)? };
        if h.chargement > 0.0 { Ok(h) } else { Err(Invalid) }
    }
}

/// Ce qui décide de ce qu'un aéronef peut faire en vol sur place, au décodage.
pub(super) struct SurPlace {
    /// À voilure fixe : il ne tient pas en l'air sur place.
    pub avion: bool,
    /// Il a une soute à véhicules.
    pub soute: bool,
    /// Passagers au plus.
    pub places: u16,
    /// Vitesse de croisière (m/s).
    pub vitesse: f32,
}

impl SurPlace {
    /// Lit le treuil, l'élingue et l'héliportage, et refuse ceux qu'il ne peut pas avoir. Le treuil et l'héliportage servent
    /// à des passagers, le treuil plus bas que la croisière (à `croisiere` m). Un véhicule va dans une soute ou sous
    /// élingue : pas les deux à la fois.
    pub(super) fn lire(
        &self,
        r: &mut Reader<'_>,
        croisiere: f32,
    ) -> Result<(Option<Treuil>, Option<Elingue>, Option<Heliportage>)> {
        let (treuil, elingue) = (lire_option(r, Treuil::lire)?, lire_option(r, Elingue::lire)?);
        let heliportage = lire_option(r, Heliportage::lire)?;
        let passagers = !self.avion && self.places > 0;
        let au_treuil = |t: Treuil| passagers && t.hauteur < croisiere;
        let suspendue = |e: Elingue| !self.avion && !self.soute && e.longueur < croisiere && e.vitesse <= self.vitesse;
        let valide =
            treuil.is_none_or(au_treuil) && elingue.is_none_or(suspendue) && (passagers || heliportage.is_none());
        if valide { Ok((treuil, elingue, heliportage)) } else { Err(Invalid) }
    }
}

/// Avion ravitailleur : en vol, il donne le carburant de son réservoir aux aéronefs qui ont une perche.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RavitailleurEnVol {
    /// Aéronefs servis à la fois (nacelles, tuyau de soute).
    pub tuyaux: u8,
    /// Débit d'un tuyau (L/s).
    pub debit: f32,
}

impl RavitailleurEnVol {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.u8(self.tuyaux);
        w.f32(self.debit);
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<RavitailleurEnVol> {
        let x = RavitailleurEnVol { tuyaux: r.u8()?, debit: fini(r)? };
        if x.tuyaux > 0 && x.debit > 0.0 { Ok(x) } else { Err(Invalid) }
    }
}
