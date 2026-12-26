//! Règles des bâtiments (B-02, A-06), et leur encodage dans le catalogue : ce que le souffle, l'éclair et le feu leur
//! font, selon leur classe.

use super::feu::booleen;
use super::fini;
use crate::codec::{Invalid, Reader, Result, Writer};

/// Classes de bâtiments, dans l'ordre de [`ReglesBatiments::classes`] : construction légère, bois, maçonnerie, béton,
/// hangar, massif (église, château, tour), ouvrage (fort, blockhaus). Le serveur range chaque bâtiment dans la sienne
/// d'après les attributs de la BD TOPO.
pub const CLASSES_BATIMENTS: [&str; 7] = ["leger", "bois", "maconnerie", "beton", "hangar", "massif", "ouvrage"];

/// Une classe de bâtiments.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClasseBatiment {
    /// Surpressions de crête (psi) qui soufflent les vitres, arrachent le toit et éventrent la façade, l'effondrent ;
    /// strictement croissantes.
    pub souffle: [f32; 3],
    /// Fluence (cal/cm²) à laquelle un éclair allume, par les fenêtres, la moitié de ceux qu'il peut allumer.
    pub fluence: f32,
    /// Part qu'un éclair peut allumer, dans [0, 1].
    pub eclair: f32,
    /// Durée moyenne de son feu (min) ; 0 : il ne brûle pas.
    pub feu: f32,
    /// Il s'effondre en brûlant ; sinon, il en reste une carcasse.
    pub effondre: bool,
}

/// Règles des bâtiments.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReglesBatiments {
    /// Dans l'ordre de [`CLASSES_BATIMENTS`].
    pub classes: [ClasseBatiment; CLASSES_BATIMENTS.len()],
    /// Écart type (logarithme) des seuils de souffle d'un bâtiment à l'autre d'une même classe.
    pub ecart: f32,
    /// Part des bâtiments que le souffle allume en les éventrant (chauffage, gaz, court-circuits), dans [0, 1].
    pub eventres: f32,
    /// De même, en les effondrant.
    pub effondres: f32,
    /// Chance, toutes les 30 s, qu'un bâtiment en feu allume un voisin dont les murs touchent les siens, dans [0, 1].
    pub contagion: f32,
    /// Écart des murs (m) sur lequel cette chance est divisée par e.
    pub ecart_contagion: f32,
    /// Distance des centres (m) au-delà de laquelle un bâtiment n'en allume plus un autre.
    pub portee_contagion: f32,
    /// Chance, toutes les 30 s, que la végétation ou un objet en feu contre ses murs l'allume, dans [0, 1].
    pub vegetation: f32,
    /// Chance qu'une arme incendiaire (bombe, lance-flammes, grenade) allume un bâtiment dont elle atteint les murs, dans
    /// [0, 1].
    pub incendiaire: f32,
}

impl ClasseBatiment {
    fn ecrire(&self, w: &mut Writer) {
        for x in self.souffle.into_iter().chain([self.fluence, self.eclair, self.feu]) {
            w.f32(x);
        }
        w.u8(u8::from(self.effondre));
    }

    fn lire(r: &mut Reader<'_>) -> Result<ClasseBatiment> {
        let x = ClasseBatiment {
            souffle: [fini(r)?, fini(r)?, fini(r)?],
            fluence: fini(r)?,
            eclair: fini(r)?,
            feu: fini(r)?,
            effondre: booleen(r)?,
        };
        let [vitres, eventre, effondre] = x.souffle;
        let valide = vitres > 0.0
            && vitres < eventre
            && eventre < effondre
            && x.fluence > 0.0
            && (0.0..=1.0).contains(&x.eclair)
            && x.feu >= 0.0;
        if valide { Ok(x) } else { Err(Invalid) }
    }
}

impl ReglesBatiments {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        for c in &self.classes {
            c.ecrire(w);
        }
        let voisins = [self.contagion, self.ecart_contagion, self.portee_contagion, self.vegetation, self.incendiaire];
        for x in [self.ecart, self.eventres, self.effondres].into_iter().chain(voisins) {
            w.f32(x);
        }
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<ReglesBatiments> {
        let mut classes = Vec::with_capacity(CLASSES_BATIMENTS.len());
        for _ in CLASSES_BATIMENTS {
            classes.push(ClasseBatiment::lire(r)?);
        }
        let x = ReglesBatiments {
            classes: classes.try_into().map_err(|_| Invalid)?,
            ecart: fini(r)?,
            eventres: fini(r)?,
            effondres: fini(r)?,
            contagion: fini(r)?,
            ecart_contagion: fini(r)?,
            portee_contagion: fini(r)?,
            vegetation: fini(r)?,
            incendiaire: fini(r)?,
        };
        let parts = [x.eventres, x.effondres, x.contagion, x.vegetation, x.incendiaire];
        let valide = (0.0..=1.0).contains(&x.ecart)
            && parts.iter().all(|p| (0.0..=1.0).contains(p))
            && x.ecart_contagion > 0.0
            && x.portee_contagion >= 0.0;
        if valide { Ok(x) } else { Err(Invalid) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLASSE: ClasseBatiment =
        ClasseBatiment { souffle: [0.9, 3.5, 6.5], fluence: 12.0, eclair: 0.5, feu: 75.0, effondre: false };
    const REGLES: ReglesBatiments = ReglesBatiments {
        classes: [CLASSE; 7],
        ecart: 0.25,
        eventres: 0.08,
        effondres: 0.15,
        contagion: 0.08,
        ecart_contagion: 6.0,
        portee_contagion: 40.0,
        vegetation: 0.25,
        incendiaire: 0.6,
    };

    fn relire(x: &ReglesBatiments) -> Result<ReglesBatiments> {
        let mut w = Writer::default();
        x.ecrire(&mut w);
        let mut r = Reader::new(&w.buf);
        let lues = ReglesBatiments::lire(&mut r)?;
        r.finish()?;
        Ok(lues)
    }

    #[test]
    fn aller_retour_et_refus() {
        assert_eq!(relire(&REGLES), Ok(REGLES));
        let classe = |c| ReglesBatiments { classes: [CLASSE, CLASSE, CLASSE, c, CLASSE, CLASSE, CLASSE], ..REGLES };
        for faux in [
            classe(ClasseBatiment { souffle: [0.0, 3.5, 6.5], ..CLASSE }),
            classe(ClasseBatiment { souffle: [3.5, 3.5, 6.5], ..CLASSE }),
            classe(ClasseBatiment { souffle: [0.9, 6.5, 3.5], ..CLASSE }),
            classe(ClasseBatiment { fluence: 0.0, ..CLASSE }),
            classe(ClasseBatiment { eclair: 1.5, ..CLASSE }),
            classe(ClasseBatiment { feu: -1.0, ..CLASSE }),
            ReglesBatiments { ecart: 2.0, ..REGLES },
            ReglesBatiments { eventres: -0.1, ..REGLES },
            ReglesBatiments { contagion: 1.1, ..REGLES },
            ReglesBatiments { ecart_contagion: 0.0, ..REGLES },
            ReglesBatiments { vegetation: f32::NAN, ..REGLES },
            ReglesBatiments { incendiaire: 1.2, ..REGLES },
        ] {
            assert_eq!(relire(&faux), Err(Invalid), "{faux:?}");
        }
    }
}
