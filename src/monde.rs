//! Masque des terres du monde (`monde.bin`), produit par `beta1-datachain`
//! depuis Natural Earth (domaine public, B-06), lu par le client pour le
//! globe (C-03) : les terres hors du jeu y sont grisées.
//!
//! Projection équirectangulaire : colonne 0 à 180° O, ligne 0 à 90° N, pixels
//! carrés en degrés (largeur = 2 × hauteur). Le corps :
//!
//! ```text
//! largeur (u16), hauteur (u16), bits : 1 par pixel (1 = terre), ligne par
//! ligne, bit de poids faible d'abord
//! ```
//!
//! La largeur est un multiple de 16 et vaut deux fois la hauteur : une seule
//! écriture possible. Enveloppe : [`crate::fichier`], signature `B1MO`.

use crate::codec::{Invalid, Reader, Result, Writer};
use crate::fichier;
use crate::geodesie::Geo;

/// Signature du fichier.
pub const MAGIC: &[u8; 4] = b"B1MO";
/// Version du format.
pub const VERSION: u8 = 1;
/// Largeur maximale (pixels) : 16 384, soit 2,4 km par pixel à l'équateur.
pub const LARGEUR_MAX: usize = 16_384;

/// Masque des terres.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Monde {
    largeur: usize,
    hauteur: usize,
    bits: Vec<u8>,
}

impl Monde {
    /// Masque de `largeur` pixels, sans terre ; `None` si la largeur n'est pas
    /// un multiple de 16 dans les bornes.
    pub fn vide(largeur: usize) -> Option<Monde> {
        (largeur > 0 && largeur.is_multiple_of(16) && largeur <= LARGEUR_MAX).then(|| Monde {
            largeur,
            hauteur: largeur / 2,
            bits: vec![0; largeur * largeur / 16],
        })
    }

    /// Largeur (pixels).
    pub fn largeur(&self) -> usize {
        self.largeur
    }

    /// Hauteur (pixels).
    pub fn hauteur(&self) -> usize {
        self.hauteur
    }

    /// Pixel `(x, y)` en terre ; hors du masque : mer.
    pub fn terre_px(&self, x: usize, y: usize) -> bool {
        if x >= self.largeur || y >= self.hauteur {
            return false;
        }
        let k = y * self.largeur + x;
        self.bits[k / 8] >> (k % 8) & 1 == 1
    }

    /// Pose le pixel `(x, y)` (ignoré hors du masque).
    pub fn poser(&mut self, x: usize, y: usize, terre: bool) {
        if x >= self.largeur || y >= self.hauteur {
            return;
        }
        let k = y * self.largeur + x;
        if terre {
            self.bits[k / 8] |= 1 << (k % 8);
        } else {
            self.bits[k / 8] &= !(1 << (k % 8));
        }
    }

    /// Terre au point `g`.
    pub fn terre(&self, g: Geo) -> bool {
        let pas = 360.0 / self.largeur as f64;
        let x = ((g.lon + 180.0) / pas).floor().rem_euclid(self.largeur as f64) as usize;
        let y = ((90.0 - g.lat) / pas).floor().clamp(0.0, self.hauteur as f64 - 1.0) as usize;
        self.terre_px(x, y)
    }

    /// Un octet par pixel (255 : terre, 0 : mer), ligne par ligne : texture `R8Unorm`.
    pub fn octets(&self) -> Vec<u8> {
        (0..self.largeur * self.hauteur).map(|k| if self.bits[k / 8] >> (k % 8) & 1 == 1 { 255 } else { 0 }).collect()
    }

    /// Corps non compressé.
    pub fn encode_body(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.u16(self.largeur as u16);
        w.u16(self.hauteur as u16);
        w.bytes(&self.bits);
        w.buf
    }

    /// Lit un corps ; refuse toute autre écriture que celle d'[`encode_body`](Self::encode_body).
    pub fn decode_body(b: &[u8]) -> Result<Monde> {
        let mut r = Reader::new(b);
        let (largeur, hauteur) = (usize::from(r.u16()?), usize::from(r.u16()?));
        let mut m = Monde::vide(largeur).ok_or(Invalid)?;
        if hauteur != m.hauteur {
            return Err(Invalid);
        }
        let n = m.bits.len();
        m.bits.copy_from_slice(r.slice(n)?);
        r.finish()?;
        Ok(m)
    }

    /// Fichier complet ; `compress` est le compresseur zstd de l'appelant.
    pub fn encode(&self, compress: impl FnOnce(&[u8]) -> Vec<u8>) -> Vec<u8> {
        fichier::envelopper(MAGIC, VERSION, &self.encode_body(), compress)
    }

    /// Lit un fichier complet : signature, version, empreinte, corps.
    pub fn decode(b: &[u8]) -> Result<Monde> {
        Monde::decode_body(&fichier::ouvrir(MAGIC, VERSION, b)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour() {
        let mut m = Monde::vide(32).unwrap();
        // La Bretagne, à peu près : 4° O, 48° N.
        let g = Geo { lat: 48.0, lon: -4.0 };
        assert!(!m.terre(g));
        m.poser(15, 3, true);
        assert!(m.terre(g));
        assert!(!m.terre(Geo { lat: -48.0, lon: -4.0 }));
        assert_eq!(m.octets().iter().filter(|&&o| o == 255).count(), 1);
        let f = m.encode(fichier::brut);
        assert_eq!(Monde::decode(&f), Ok(m.clone()));
        let mut faux = f;
        faux[30] ^= 1;
        assert_eq!(Monde::decode(&faux), Err(Invalid));
        // Antiméridien et pôles : dans le masque.
        assert!(!m.terre(Geo { lat: 90.0, lon: 180.0 }));
        assert!(!m.terre(Geo { lat: -90.0, lon: -180.0 }));
    }

    #[test]
    fn une_seule_ecriture() {
        let m = Monde::vide(16).unwrap();
        let mut c = m.encode_body();
        assert_eq!(c.len(), 4 + 16);
        assert_eq!(Monde::decode_body(&c), Ok(m));
        // Hauteur fausse, largeur non multiple de 16, octet en trop : refusés.
        let mut h = c.clone();
        h[2] = 9;
        assert_eq!(Monde::decode_body(&h), Err(Invalid));
        let mut l = c.clone();
        l[0] = 24;
        l[2] = 12;
        assert_eq!(Monde::decode_body(&l), Err(Invalid));
        c.push(0);
        assert_eq!(Monde::decode_body(&c), Err(Invalid));
        assert_eq!(Monde::vide(LARGEUR_MAX + 16), None);
    }
}
