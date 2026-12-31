//! Les pistes où des avions peuvent aller (B-07), et pourquoi un aéronef n'exécute pas un ordre.
//!
//! Une piste est **en service** quand elle a au moins un emplacement bâti : sans lui, aucun avion ne s'y pose. Le serveur les
//! envoie toutes, partout dans le monde : le joueur les choisit sur la carte et le globe, où ni leur tile ni leurs
//! emplacements ne sont chargés, et sait avant d'ordonner laquelle convient ([`PisteVue::refus`]).

use super::{Piste, Rang, RefPiste};
use crate::catalogue::{Gabarit, VoilureFixe};
use crate::codec::format::*;
use crate::codec::{Codec, Invalid, Reader, Result, Writer, codec_struct};
use crate::geo::Pos;

/// Pistes au plus dans un [`ServerMessage::Pistes`](crate::protocol::ServerMessage::Pistes).
pub const MAX_PISTES: usize = 1024;

/// Une piste en service.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PisteVue {
    /// Ce qui la désigne.
    pub reference: RefPiste,
    /// Elle-même, entière, dans le repère de la tile de sa référence.
    pub piste: Piste,
    /// Longueur que les cratères en laissent d'un seul tenant (m) ; 0 : plus rien.
    pub utile: f32,
    /// Emplacements libres, par gabarit, dans l'ordre de [`Gabarit::TOUS`] ; 255 : autant ou plus.
    pub libres: [u8; 2],
    /// Sa base a sa garnison, ou elle s'en passe.
    pub tenue: bool,
}

impl PisteVue {
    /// Son milieu : un ordre d'aller s'y poser la désigne.
    pub fn milieu(&self) -> Pos {
        self.piste.milieu(self.reference.tile)
    }

    /// Pourquoi un avion de voilure `f` ne peut pas s'y poser ; `None` : il le peut.
    pub fn refus(&self, f: &VoilureFixe) -> Option<RefusVol> {
        let assez = Piste { longueur: self.utile, ..self.piste }.suffit(f.roulage);
        if !assez || (self.reference.sommaire() && !f.sommaire) {
            return Some(RefusVol::Piste);
        }
        if !self.tenue {
            return Some(RefusVol::Garnison);
        }
        let libre = Gabarit::TOUS.iter().zip(self.libres).any(|(g, n)| n > 0 && g.accueille(f.gabarit));
        (!libre).then_some(RefusVol::Emplacement)
    }
}

impl Cle for PisteVue {
    type Cle = RefPiste;
    fn cle(&self) -> RefPiste {
        self.reference
    }
}

codec_struct!(PisteVue {
    reference: Lui, piste: Lui, utile: Positif, libres: Fixes, tenue: Booleen
} si en_reste(&piste, utile));

/// Ce qui reste d'une piste n'est pas plus long qu'elle.
fn en_reste(piste: &Piste, utile: f32) -> bool {
    utile <= piste.longueur
}

codec_struct!(RefPiste { tile: Tuile, rang: Lui });

impl Codec for Rang {
    fn ecrire(&self, w: &mut Writer) {
        match *self {
            Rang::Dur(k) => {
                w.u8(0);
                w.u16(k);
            }
            Rang::Sommaire(n) => {
                w.u8(1);
                w.u32(n);
            }
        }
    }
    fn lire(r: &mut Reader<'_>) -> Result<Rang> {
        match r.u8()? {
            0 => Ok(Rang::Dur(r.u16()?)),
            1 => Ok(Rang::Sommaire(r.u32()?)),
            _ => Err(Invalid),
        }
    }
}

codec_struct!(Piste {
    centre: Tableau<F32>, axe: Tableau<F32>, longueur: Positif, largeur: Positif
} si unitaire(axe));

/// Une direction : un vecteur de longueur 1.
fn unitaire(v: [f32; 2]) -> bool {
    (v[0].hypot(v[1]) - 1.0).abs() < 0.01
}

/// Pourquoi un aéronef n'exécute pas un ordre ([`ServerMessage::VolRefuse`](crate::protocol::ServerMessage::VolRefuse)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum RefusVol {
    /// Avion : aucune piste assez longue près du point.
    Piste = 0,
    /// Avion : la base n'a pas sa garnison.
    Garnison = 1,
    /// Avion : aucun emplacement libre à son gabarit sur la piste.
    Emplacement = 2,
    /// Hélicoptère : aucune place où se poser près du point.
    Place = 3,
    /// Posé, il n'a pas assez de carburant pour partir.
    Carburant = 4,
}

impl RefusVol {
    /// Tous, dans l'ordre de leur octet.
    pub const TOUS: [RefusVol; 5] =
        [RefusVol::Piste, RefusVol::Garnison, RefusVol::Emplacement, RefusVol::Place, RefusVol::Carburant];
}

impl Codec for RefusVol {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }
    fn lire(r: &mut Reader<'_>) -> Result<RefusVol> {
        RefusVol::TOUS.get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::TileId;

    fn voilure(gabarit: Gabarit, sommaire: bool) -> VoilureFixe {
        VoilureFixe {
            vitesse_min: 60.0,
            roulage: 750.0,
            virage: 0.1,
            vitesse_roulage: 10.0,
            portee_bruit: 8000.0,
            gabarit,
            embarque: false,
            sommaire,
        }
    }

    #[test]
    fn une_piste_convient_ou_dit_pourquoi() {
        let tile = TileId { ix: 104, iy: 6848 };
        let piste = Piste { centre: [10.0, 0.0], axe: [1.0, 0.0], longueur: 1000.0, largeur: 30.0 };
        let p = PisteVue { reference: RefPiste::dur(tile, 0), piste, utile: 1000.0, libres: [1, 0], tenue: true };
        let (chasseur, gros) = (voilure(Gabarit::Chasseur, false), voilure(Gabarit::GrosPorteur, true));
        assert_eq!((p.refus(&chasseur), p.refus(&gros)), (None, Some(RefusVol::Emplacement)));
        assert_eq!(PisteVue { libres: [0, 3], ..p }.refus(&chasseur), None, "il prend un grand emplacement");
        assert_eq!(PisteVue { utile: 800.0, ..p }.refus(&chasseur), Some(RefusVol::Piste), "coupée par un cratère");
        assert_eq!(PisteVue { tenue: false, ..p }.refus(&chasseur), Some(RefusVol::Garnison));
        let terre = PisteVue { reference: RefPiste { tile, rang: Rang::Sommaire(5) }, libres: [0, 1], ..p };
        assert_eq!((terre.refus(&chasseur), terre.refus(&gros)), (Some(RefusVol::Piste), None));
        assert_eq!(p.milieu(), Pos { tile, local: [10.0, 0.0] });
    }
}
