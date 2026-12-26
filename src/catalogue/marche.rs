//! Règles de la marche motorisée (D-01), et leur encodage dans le catalogue.

use super::fini;
use crate::codec::{Invalid, Reader, Result, Writer};

/// Règles de la marche motorisée (D-01) : des unités à pied envoyées loin montent dans les véhicules qui vont au même
/// endroit et ont des places libres, et en descendent à l'arrivée.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReglesMarche {
    /// Distance au but (m) en deçà de laquelle on y va à pied, dans [50, 5000] ; un véhicule arrêté plus près dépose ceux
    /// qu'il emmène.
    pub a_pied: f32,
    /// On monte dans un véhicule à cette distance au plus (m), dans ]0, 1000].
    pub rayon: f32,
    /// Il attend ceux qui y viennent pendant ce temps au plus (s), dans [1, 3600].
    pub attente: f32,
    /// Qui n'a pas pu y monter part à pied, et n'en cherche pas d'autre pendant ce temps (s), dans [0, 86400].
    pub renoncement: f32,
}

impl ReglesMarche {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        for x in [self.a_pied, self.rayon, self.attente, self.renoncement] {
            w.f32(x);
        }
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<ReglesMarche> {
        let x = ReglesMarche { a_pied: fini(r)?, rayon: fini(r)?, attente: fini(r)?, renoncement: fini(r)? };
        let valide = (50.0..=5000.0).contains(&x.a_pied)
            && x.rayon > 0.0
            && x.rayon <= 1000.0
            && (1.0..=3600.0).contains(&x.attente)
            && (0.0..=86400.0).contains(&x.renoncement);
        if valide { Ok(x) } else { Err(Invalid) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REGLES: ReglesMarche = ReglesMarche { a_pied: 500.0, rayon: 150.0, attente: 90.0, renoncement: 120.0 };

    fn relire(x: &ReglesMarche) -> Result<ReglesMarche> {
        let mut w = Writer::default();
        x.ecrire(&mut w);
        let mut r = Reader::new(&w.buf);
        let lues = ReglesMarche::lire(&mut r)?;
        r.finish()?;
        Ok(lues)
    }

    #[test]
    fn aller_retour_et_refus() {
        assert_eq!(relire(&REGLES), Ok(REGLES));
        for faux in [
            ReglesMarche { a_pied: 10.0, ..REGLES },
            ReglesMarche { a_pied: f32::NAN, ..REGLES },
            ReglesMarche { rayon: 0.0, ..REGLES },
            ReglesMarche { rayon: 2000.0, ..REGLES },
            ReglesMarche { attente: 0.0, ..REGLES },
            ReglesMarche { renoncement: -1.0, ..REGLES },
        ] {
            assert_eq!(relire(&faux), Err(Invalid), "{faux:?}");
        }
    }
}
