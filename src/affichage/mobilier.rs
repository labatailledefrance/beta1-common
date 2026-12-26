//! Mobilier et signalisation des rues (G-06, C-09) : ce que le client pose au bord des rues,
//! sans effet en jeu. Un **élément** est un modèle et sa règle : semé le long des rues
//! (lampadaire, banc), ou posé au bout d'une route d'après les marques que la chaîne a rangées
//! dans les tiles (feu, STOP). Les règles sont dans le client, leurs nombres viennent des mods.
//!
//! Toutes les longueurs sont en **millimètres**.

use crate::asset::modele_valide;
use crate::codec::{Invalid, Reader, Result, Writer};
use crate::identifiant::identifiant_valide;

/// Éléments au plus.
pub const ELEMENTS_MAX: usize = 64;
/// Plus petit écart entre deux éléments semés le long d'une rue (mm).
pub const ECART_MIN: u32 = 2_000;
/// Plus grande longueur (mm) : 1 km.
pub const LONGUEUR_MAX: u32 = 1_000_000;
/// Plus grand recul depuis le bord de la chaussée (mm).
pub const RECUL_MAX: u32 = 20_000;

/// Plus grande hauteur d'une lampe (mm).
pub const HAUTEUR_MAX: u32 = 50_000;

/// Feu tricolore, à la ligne d'effet des feux.
pub const FEUX: u8 = 0;
/// Panneau de STOP.
pub const STOP: u8 = 1;
/// Panneau de cédez-le-passage.
pub const CEDEZ: u8 = 2;
/// Sens interdit, au bout d'une rue à sens unique.
pub const SENS_INTERDIT: u8 = 3;
/// Route prioritaire, hors agglomération.
pub const PRIORITE: u8 = 4;
/// Panneau de direction, en agglomération.
pub const DIRECTION: u8 = 5;
/// Signaux au bout d'une route, dans l'ordre de leurs codes ; un nouveau s'ajoute à la fin.
pub const SIGNAUX: [&str; 6] = ["feux", "stop", "cedez", "sens_interdit", "priorite", "direction"];

/// Rang d'un signal dans [`SIGNAUX`].
pub fn signal(id: &str) -> Option<u8> {
    SIGNAUX.iter().position(|s| *s == id).map(|k| k as u8)
}

/// Où se pose un élément.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Semé le long des rues, en agglomération.
    Rue {
        /// Écart visé entre deux éléments d'un même côté.
        ecart: u32,
        /// Pas dans une rue dont la chaussée est plus étroite.
        largeur_min: u32,
        /// Des deux côtés à partir de cette largeur de chaussée ; d'un seul en deçà.
        deux_cotes: u32,
        /// Pas dans une rue de moindre importance (de 1, la plus grande, à 6).
        importance: u8,
    },
    /// Au bout d'une route qui arrive à un carrefour.
    Signal {
        /// Rang dans [`SIGNAUX`].
        signal: u8,
        /// Distance en amont de la marque qu'il annonce.
        avance: u32,
    },
}

/// Lumière d'un élément (G-04) : allumée la nuit, là où la commune a le courant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lumiere {
    /// Hauteur de la lampe au-dessus du sol.
    pub hauteur: u32,
    /// De l'élément à la lampe, du côté qu'il tourne vers la rue.
    pub avance: u32,
    /// Rayon du sol qu'elle éclaire.
    pub rayon: u32,
    /// Rouge, vert, bleu.
    pub couleur: [u8; 3],
}

/// Un élément du mobilier ou de la signalisation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// Identifiant (nom du fichier du mod).
    pub id: String,
    /// Nom du modèle dans `modeles/objets-projet.p24v`.
    pub modele: String,
    /// Côté du modèle tourné vers la rue, ou vers le conducteur (degrés, 0 : son +X, sens direct).
    pub face: u16,
    /// Du bord de la chaussée au milieu de l'élément.
    pub recul: u32,
    /// Part des places prises (%, 1 à 100), les autres restant vides.
    pub part: u8,
    /// Où il se pose.
    pub place: Place,
    /// Sa lumière, s'il en a une.
    pub lumiere: Option<Lumiere>,
}

impl Element {
    /// Bornes de chaque nombre (celles que vérifie le décodage).
    pub fn valide(&self) -> bool {
        let place = match self.place {
            Place::Rue { ecart, largeur_min, deux_cotes, importance } => {
                (ECART_MIN..=LONGUEUR_MAX).contains(&ecart)
                    && largeur_min <= LONGUEUR_MAX
                    && deux_cotes <= LONGUEUR_MAX
                    && (1..=6).contains(&importance)
            }
            Place::Signal { signal, avance } => usize::from(signal) < SIGNAUX.len() && avance <= LONGUEUR_MAX,
        };
        let lumiere = |l: Lumiere| {
            l.hauteur <= HAUTEUR_MAX && l.avance <= RECUL_MAX && (ECART_MIN..=LONGUEUR_MAX).contains(&l.rayon)
        };
        place
            && self.lumiere.is_none_or(lumiere)
            && identifiant_valide(&self.id)
            && modele_valide(&self.modele)
            && self.face < 360
            && self.recul <= RECUL_MAX
            && (1..=100).contains(&self.part)
    }

    fn ecrire(&self, w: &mut Writer) {
        w.string(&self.id);
        w.string(&self.modele);
        w.varint(u64::from(self.face));
        w.varint(u64::from(self.recul));
        w.u8(self.part);
        match self.place {
            Place::Rue { ecart, largeur_min, deux_cotes, importance } => {
                w.u8(0);
                for v in [ecart, largeur_min, deux_cotes] {
                    w.varint(u64::from(v));
                }
                w.u8(importance);
            }
            Place::Signal { signal, avance } => {
                w.u8(1);
                w.u8(signal);
                w.varint(u64::from(avance));
            }
        }
        w.u8(u8::from(self.lumiere.is_some()));
        if let Some(l) = self.lumiere {
            for v in [l.hauteur, l.avance, l.rayon] {
                w.varint(u64::from(v));
            }
            l.couleur.iter().for_each(|c| w.u8(*c));
        }
    }

    fn lire(r: &mut Reader<'_>) -> Result<Element> {
        let entier = |r: &mut Reader<'_>| r.varint().and_then(|x| u32::try_from(x).map_err(|_| Invalid));
        let (id, modele) = (r.string()?, r.string()?);
        let face = u16::try_from(r.varint()?).map_err(|_| Invalid)?;
        let recul = entier(r)?;
        let part = r.u8()?;
        let place = match r.u8()? {
            0 => Place::Rue { ecart: entier(r)?, largeur_min: entier(r)?, deux_cotes: entier(r)?, importance: r.u8()? },
            1 => Place::Signal { signal: r.u8()?, avance: entier(r)? },
            _ => return Err(Invalid),
        };
        let lumiere = match r.u8()? {
            0 => None,
            1 => Some(Lumiere {
                hauteur: entier(r)?,
                avance: entier(r)?,
                rayon: entier(r)?,
                couleur: [r.u8()?, r.u8()?, r.u8()?],
            }),
            _ => return Err(Invalid),
        };
        let e = Element { id, modele, face, recul, part, place, lumiere };
        if e.valide() { Ok(e) } else { Err(Invalid) }
    }
}

/// Écrit les éléments.
pub(super) fn ecrire(elements: &[Element], w: &mut Writer) {
    w.varint(elements.len() as u64);
    for e in elements {
        e.ecrire(w);
    }
}

/// Lit les éléments, triés par identifiant ; un signal n'a qu'un élément.
pub(super) fn lire(r: &mut Reader<'_>) -> Result<Vec<Element>> {
    let n = r.count()?;
    if n > ELEMENTS_MAX {
        return Err(Invalid);
    }
    let mut elements: Vec<Element> = Vec::with_capacity(n);
    let mut signaux = [false; SIGNAUX.len()];
    for _ in 0..n {
        let e = Element::lire(r)?;
        if elements.last().is_some_and(|p| p.id >= e.id) {
            return Err(Invalid);
        }
        if let Place::Signal { signal, .. } = e.place
            && std::mem::replace(&mut signaux[usize::from(signal)], true)
        {
            return Err(Invalid);
        }
        elements.push(e);
    }
    Ok(elements)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LUMIERE: Lumiere = Lumiere { hauteur: 8_000, avance: 1_600, rayon: 12_000, couleur: [255, 210, 150] };

    fn lampadaire() -> Element {
        Element {
            id: "lampadaire".into(),
            modele: "lampadaire".into(),
            face: 0,
            recul: 600,
            part: 100,
            place: Place::Rue { ecart: 28_000, largeur_min: 4_000, deux_cotes: 9_000, importance: 5 },
            lumiere: Some(LUMIERE),
        }
    }

    fn stop() -> Element {
        let place = Place::Signal { signal: STOP, avance: 500 };
        Element {
            id: "panneau-stop".into(),
            modele: "panneau-stop".into(),
            face: 270,
            part: 40,
            place,
            lumiere: None,
            ..lampadaire()
        }
    }

    fn relire(elements: &[Element]) -> Result<Vec<Element>> {
        let mut w = Writer::default();
        ecrire(elements, &mut w);
        let mut r = Reader::new(&w.buf);
        let lus = lire(&mut r)?;
        r.finish()?;
        Ok(lus)
    }

    #[test]
    fn aller_retour() {
        let elements = [lampadaire(), stop()];
        assert_eq!(relire(&elements), Ok(elements.to_vec()));
        assert_eq!(relire(&[]), Ok(vec![]));
        assert_eq!((signal("feux"), signal("direction"), signal("danger")), (Some(FEUX), Some(DIRECTION), None));
    }

    #[test]
    fn refus() {
        let rue = |ecart, importance| Place::Rue { ecart, largeur_min: 0, deux_cotes: 0, importance };
        for faux in [
            vec![stop(), lampadaire()],
            vec![lampadaire(), lampadaire()],
            // Deux éléments pour un même signal.
            vec![stop(), Element { id: "stop-de-bois".into(), ..stop() }],
            vec![Element { modele: String::new(), ..lampadaire() }],
            vec![Element { face: 360, ..lampadaire() }],
            vec![Element { recul: RECUL_MAX + 1, ..lampadaire() }],
            vec![Element { part: 0, ..lampadaire() }],
            vec![Element { part: 101, ..lampadaire() }],
            vec![Element { place: rue(ECART_MIN - 1, 1), ..lampadaire() }],
            vec![Element { place: rue(ECART_MIN, 0), ..lampadaire() }],
            vec![Element { place: rue(ECART_MIN, 7), ..lampadaire() }],
            vec![Element { place: Place::Signal { signal: 6, avance: 0 }, ..lampadaire() }],
            vec![Element { lumiere: Some(Lumiere { hauteur: HAUTEUR_MAX + 1, ..LUMIERE }), ..lampadaire() }],
            vec![Element { lumiere: Some(Lumiere { rayon: 0, ..LUMIERE }), ..lampadaire() }],
            vec![Element { place: Place::Signal { signal: 0, avance: LONGUEUR_MAX + 1 }, ..lampadaire() }],
        ] {
            assert_eq!(relire(&faux), Err(Invalid), "{faux:?}");
        }
    }
}
