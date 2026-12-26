//! Navires en haute mer (G-01) : hors de toute tile, d'un passage au suivant.

#[allow(unused_imports)]
use super::*;
use crate::geodesie::{self, Geo};

/// Navires au plus dans un [`ServerMessage::Traversees`].
pub const MAX_TRAVERSEES: usize = 1024;

/// Étapes d'une [`TraverseeVue`] au plus.
pub const MAX_ETAPES: usize = 128;

/// Un point d'une route en haute mer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EtapeMer {
    /// Latitude, en 1/100 000 de degré.
    pub lat: i32,
    /// Longitude, de même.
    pub lon: i32,
    /// Vitesse sur le grand cercle qui mène à ce point (cm/s), plus de 0.
    pub vitesse: u16,
}

codec_struct!(EtapeMer { lat: I32, lon: I32, vitesse: U16 }
    si lat.unsigned_abs() <= 9_000_000 && lon.unsigned_abs() <= 18_000_000 && vitesse > 0);

impl EtapeMer {
    /// Étape en `g`, atteinte à `vitesse` m/s.
    pub fn new(g: Geo, vitesse: f32) -> EtapeMer {
        let [lat, lon] = geodesie::arrondir(g);
        EtapeMer { lat, lon, vitesse: (vitesse * 100.0).round().clamp(1.0, f32::from(u16::MAX)) as u16 }
    }

    /// Le point.
    pub fn geo(&self) -> Geo {
        geodesie::depuis_arrondi([self.lat, self.lon])
    }

    /// Vitesse jusqu'à ce point (m/s).
    pub fn vitesse_ms(&self) -> f64 {
        f64::from(self.vitesse.max(1)) / 100.0
    }
}

/// Un navire qui passe d'un territoire à un autre par la haute mer.
#[derive(Debug, Clone, PartialEq)]
pub struct TraverseeVue {
    /// Numéro du navire.
    pub numero: u32,
    /// Son type (indice dans les navires du catalogue).
    pub genre: u16,
    /// Son rang dans les navires du scénario ([`NavireVue::rang`]).
    pub rang: u16,
    /// Il est en haute mer, hors de toute tile : il n'est plus dans [`ServerMessage::Unites`]. Sinon, il va
    /// encore y prendre le large, à la première étape.
    pub au_large: bool,
    /// Où son ordre l'envoie ; `None` : il est stoppé en haute mer.
    pub but: Option<Pos>,
    /// Unités à bord.
    pub unites: u16,
    /// Embarcations à bord.
    pub embarcations: u8,
    /// Stocks à bord (t).
    pub tonnes: u32,
    /// Colons à bord.
    pub colons: u32,
    /// Où en est l'ordre d'installer des colons, ou d'en chercher ([`NavireVue::convoi`]).
    pub convoi: Option<EtapeConvoi>,
    /// D'abord où il est au tick du message (au large), ou va prendre le large ; puis les passages de sa
    /// route, jusqu'à celui où il retrouve les tiles.
    pub etapes: Vec<EtapeMer>,
}

codec_struct!(TraverseeVue {
    numero: Varint, genre: U16, rang: U16, au_large: Booleen, but: Peut<Position>,
    unites: Varint, embarcations: U8, tonnes: Varint, colons: Varint, convoi: Peut<Lui>,
    etapes: Liste<Lui, MAX_ETAPES>
} si !etapes.is_empty() && (au_large || but.is_some()));

impl Cle for TraverseeVue {
    type Cle = u32;
    fn cle(&self) -> u32 {
        self.numero
    }
}

/// Où en est une traversée ([`TraverseeVue::apres`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnMer {
    /// Où est le navire, ou le point où il prendra le large.
    pub pos: Geo,
    /// Rang de l'étape qu'il rejoint ; après la dernière, il est au bout.
    pub suivante: usize,
    /// Ce qui lui reste de haute mer (m).
    pub distance: f64,
    /// Et le temps qu'il y mettra (s).
    pub duree: f64,
}

impl TraverseeVue {
    /// Où elle en est `secondes` après le tick du message : rien d'autre n'est envoyé tant que rien ne change.
    pub fn apres(&self, secondes: f64) -> EnMer {
        let mut t = if self.au_large && self.but.is_some() { secondes.max(0.0) } else { 0.0 };
        let mut pos = self.etapes.first().map_or(Geo { lat: 0.0, lon: 0.0 }, EtapeMer::geo);
        let mut suivante = 1;
        while let Some(e) = self.etapes.get(suivante) {
            let duree = geodesie::distance(pos, e.geo()) / e.vitesse_ms();
            if t < duree {
                pos = geodesie::entre(pos, e.geo(), t / duree);
                break;
            }
            t -= duree;
            pos = e.geo();
            suivante += 1;
        }
        let (mut distance, mut duree, mut de) = (0.0, 0.0, pos);
        for e in self.etapes.iter().skip(suivante) {
            let l = geodesie::distance(de, e.geo());
            distance += l;
            duree += l / e.vitesse_ms();
            de = e.geo();
        }
        EnMer { pos, suivante, distance, duree }
    }
}
