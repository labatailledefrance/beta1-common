//! Couches de la carte (C-02) qui montrent tout un territoire, et pas seulement les environs de la vue : la météo et
//! les constructions qui comptent.

use crate::codec::format::*;
use crate::codec::{Reader, Result, Writer, codec_struct};
use crate::geo::Pos;

use super::MeteoLocale;

/// Points au plus d'une [`CarteMeteo`] : 19 octets chacun, 78 ko.
pub const MAX_POINTS_METEO: usize = 4096;

/// Météo de tout un territoire à une heure donnée (A-11) : une grille régulière en latitude et longitude. En un lieu :
/// [`CarteMeteo::au_point`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarteMeteo {
    /// Latitude de la première ligne (millièmes de degré).
    pub sud: i32,
    /// Longitude de la première colonne (millièmes de degré).
    pub ouest: i32,
    /// Pas entre deux lignes ou deux colonnes (millièmes de degré).
    pub pas: u32,
    /// Lignes (2 au moins).
    pub lignes: u16,
    /// Colonnes (2 au moins).
    pub colonnes: u16,
    /// Météo de chaque point, ligne par ligne depuis le sud-ouest.
    pub points: Vec<MeteoLocale>,
}

codec_struct!(CarteMeteo {
    sud: I32, ouest: I32, pas: U32, lignes: U16, colonnes: U16, points: Liste<Lui, MAX_POINTS_METEO>
} si pas > 0 && lignes >= 2 && colonnes >= 2 && usize::from(lignes) * usize::from(colonnes) == points.len());

/// Constructions au plus dans un [`ServerMessage::Installations`](super::ServerMessage::Installations).
pub const MAX_INSTALLATIONS: usize = 4096;

/// Une construction bâtie qui a un rôle ([`role`](crate::catalogue::TypeConstruction::role)) : la carte la montre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InstallationVue {
    /// Son numéro.
    pub numero: u32,
    /// Son type (indice dans les constructions du catalogue).
    pub genre: u16,
    /// Son centre.
    pub pos: Pos,
}

impl Numerote for InstallationVue {
    fn numero(&self) -> u32 {
        self.numero
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        w.u16(self.genre);
        w.pos(self.pos);
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<InstallationVue> {
        Ok(InstallationVue { numero, genre: r.u16()?, pos: r.pos()? })
    }
}
