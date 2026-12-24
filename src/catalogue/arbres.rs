//! Arbres du catalogue (B-04, G-05) : essences et ce qui les abat, peuplement de chaque classe de
//! végétation ; leur encodage dans le catalogue envoyé au handshake.

use super::feu::{self, booleen};
use super::fini;
use crate::codec::{Invalid, Reader, Result, Writer};
use crate::tile::codes::VEGETATION;

/// Pas au plus de la grille d'un peuplement (cases de 2 m).
const PAS_MAX: u8 = 50;
/// Hauteur d'un arbre au plus (m).
const HAUTEUR_ARBRE_MAX: f32 = 100.0;

/// Essence, dans l'ordre des codes des modèles d'arbres (`arbres.p24a`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Essence {
    /// Chêne, hêtre, frêne, châtaignier, bouleau ; arbres tropicaux en outre-mer.
    Feuillu = 0,
    /// Sapin, épicéa, pin ; arbres tropicaux en outre-mer.
    Conifere = 1,
    /// Peuplier.
    Peuplier = 2,
    /// Pommier, poirier, olivier.
    Fruitier = 3,
    /// Arbuste de lande ou de haie.
    Buisson = 4,
}

impl Essence {
    /// Toutes, dans l'ordre de leur code.
    pub const TOUTES: [Essence; 5] =
        [Essence::Feuillu, Essence::Conifere, Essence::Peuplier, Essence::Fruitier, Essence::Buisson];

    /// Essence d'un code.
    pub fn de(code: u8) -> Option<Essence> {
        Essence::TOUTES.get(usize::from(code)).copied()
    }
}

/// Part des arbres d'une essence qui tombent à chacun de ses deux seuils.
const PARTS_AUX_SEUILS: [f32; 2] = [0.3, 0.9];

/// Ce qui abat une essence (G-05), et ce qu'elle barre une fois couchée (B-05).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chute {
    /// Surpressions de crête (psi) d'un souffle qui dure, où tombent 30 % et 90 % des arbres.
    pub seuils: [f32; 2],
    /// Temps de réponse de l'arbre (s) : un souffle dont la phase positive dure autant doit être deux fois
    /// plus fort pour l'abattre.
    pub reponse: f32,
    /// Part de sa hauteur qui barre le passage, depuis le pied.
    pub encombrement: f32,
}

impl Chute {
    /// Part des arbres de l'essence, dans [0, 1], qu'abat une surpression de crête `psi` tenue `duree` s
    /// (phase positive).
    pub fn part(&self, psi: f32, duree: f32) -> f32 {
        let tenue = psi / (1.0 + self.reponse / duree.max(1e-4));
        let ([a, b], [pa, pb]) = (self.seuils, PARTS_AUX_SEUILS);
        (pa + (pb - pa) * (tenue - a) / (b - a)).clamp(0.0, 1.0)
    }

    /// Surpression de crête (psi) sous laquelle aucun ne tombe, si longue soit-elle.
    pub fn debut(&self) -> f32 {
        let ([a, b], [pa, pb]) = (self.seuils, PARTS_AUX_SEUILS);
        a - pa * (b - a) / (pb - pa)
    }
}

/// Essence d'arbre (B-04).
#[derive(Debug, Clone, PartialEq)]
pub struct TypeEssence {
    /// Identifiant.
    pub id: String,
    /// Essence : ses modèles ; une fois au plus dans le catalogue.
    pub essence: Essence,
    /// Ce qui l'abat ; `None` : elle plie sans tomber.
    pub chute: Option<Chute>,
}

/// Jeunes arbres sous les grands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SousEtage {
    /// Probabilité d'un jeune arbre par case de 2 m hors de la grille des grands.
    pub densite: f32,
    /// Hauteurs (m), au moins et au plus.
    pub hauteurs: [f32; 2],
}

/// Une essence dans un peuplement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartEssence {
    /// Essence.
    pub essence: Essence,
    /// Part de ses arbres, dans ]0, 1].
    pub part: f32,
    /// Hauteurs des grands arbres (m), au moins et au plus.
    pub hauteurs: [f32; 2],
}

/// Peuplement d'une classe de végétation (B-04) : ce qui y pousse, et à quelle densité.
#[derive(Debug, Clone, PartialEq)]
pub struct TypePeuplement {
    /// Identifiant.
    pub id: String,
    /// Classe de végétation de l'occupation (1 à 10, [`VEGETATION`]), une par peuplement.
    pub vegetation: u8,
    /// Pas de la grille des grands arbres (cases de 2 m).
    pub pas: u8,
    /// Probabilité d'un grand arbre à chaque nœud de la grille, dans ]0, 1].
    pub densite: f32,
    /// Plantés en rangs (verger, peupleraie) ; sinon, dispersés.
    pub rangs: bool,
    /// Jeunes arbres entre les grands.
    pub sous_etage: Option<SousEtage>,
    /// Essences, dont les parts font 1.
    pub essences: Vec<PartEssence>,
}

fn hauteurs(r: &mut Reader<'_>) -> Result<[f32; 2]> {
    let [a, b] = [fini(r)?, fini(r)?];
    if a > 0.0 && a <= b && b <= HAUTEUR_ARBRE_MAX { Ok([a, b]) } else { Err(Invalid) }
}

impl Chute {
    fn ecrire(&self, w: &mut Writer) {
        for v in [self.seuils[0], self.seuils[1], self.reponse, self.encombrement] {
            w.f32(v);
        }
    }

    fn lire(r: &mut Reader<'_>) -> Result<Chute> {
        let x = Chute { seuils: [fini(r)?, fini(r)?], reponse: fini(r)?, encombrement: fini(r)? };
        let [a, b] = x.seuils;
        // Sans souffle, rien ne tombe : le début de la chute est au-dessus de 0.
        let valide = a > 0.0 && b > a && x.debut() > 0.0 && x.reponse >= 0.0 && (0.0..=1.0).contains(&x.encombrement);
        if valide { Ok(x) } else { Err(Invalid) }
    }
}

impl TypeEssence {
    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.u8(self.essence as u8);
        feu::ecrire_option(w, self.chute.as_ref(), Chute::ecrire);
    }

    /// Lit l'objet d'identifiant `id` ; `avant` : ceux déjà lus.
    pub(super) fn lire(r: &mut Reader<'_>, avant: &[TypeEssence], id: String) -> Result<TypeEssence> {
        let essence = Essence::de(r.u8()?).ok_or(Invalid)?;
        if avant.iter().any(|x| x.essence == essence) {
            return Err(Invalid);
        }
        Ok(TypeEssence { id, essence, chute: feu::lire_option(r, Chute::lire)? })
    }
}

impl SousEtage {
    fn ecrire(&self, w: &mut Writer) {
        for v in [self.densite, self.hauteurs[0], self.hauteurs[1]] {
            w.f32(v);
        }
    }

    fn lire(r: &mut Reader<'_>) -> Result<SousEtage> {
        let x = SousEtage { densite: fini(r)?, hauteurs: hauteurs(r)? };
        if x.densite > 0.0 && x.densite <= 1.0 { Ok(x) } else { Err(Invalid) }
    }
}

impl TypePeuplement {
    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.u8(self.vegetation);
        w.u8(self.pas);
        w.f32(self.densite);
        w.u8(u8::from(self.rangs));
        feu::ecrire_option(w, self.sous_etage.as_ref(), SousEtage::ecrire);
        w.varint(self.essences.len() as u64);
        for e in &self.essences {
            w.u8(e.essence as u8);
            for v in [e.part, e.hauteurs[0], e.hauteurs[1]] {
                w.f32(v);
            }
        }
    }

    /// Lit l'objet d'identifiant `id` ; `avant` : ceux déjà lus ; `essences` : celles du catalogue.
    pub(super) fn lire(
        r: &mut Reader<'_>,
        avant: &[TypePeuplement],
        essences: &[TypeEssence],
        id: String,
    ) -> Result<TypePeuplement> {
        let (vegetation, pas, densite, rangs) = (r.u8()?, r.u8()?, fini(r)?, booleen(r)?);
        let valide = (1..VEGETATION.len() as u8).contains(&vegetation)
            && !avant.iter().any(|x| x.vegetation == vegetation)
            && (1..=PAS_MAX).contains(&pas)
            && densite > 0.0
            && densite <= 1.0;
        if !valide {
            return Err(Invalid);
        }
        let sous_etage = feu::lire_option(r, SousEtage::lire)?;
        let mut parts: Vec<PartEssence> = Vec::new();
        for _ in 0..r.count()? {
            let essence = Essence::de(r.u8()?).ok_or(Invalid)?;
            let e = PartEssence { essence, part: fini(r)?, hauteurs: hauteurs(r)? };
            let connue = essences.iter().any(|x| x.essence == essence);
            if !connue || e.part <= 0.0 || parts.iter().any(|x| x.essence == essence) {
                return Err(Invalid);
            }
            parts.push(e);
        }
        // Une liste vide ne fait pas 1.
        if (parts.iter().map(|e| e.part).sum::<f32>() - 1.0).abs() > 1e-3 {
            return Err(Invalid);
        }
        Ok(TypePeuplement { id, vegetation, pas, densite, rangs, sous_etage, essences: parts })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_abattue() {
        let c = Chute { seuils: [1.6, 2.0], reponse: 0.2, encombrement: 0.7 };
        // Un souffle très long : les seuils de l'essence.
        assert!((c.part(1.6, 1e6) - 0.3).abs() < 1e-3 && (c.part(2.0, 1e6) - 0.9).abs() < 1e-3);
        assert!((c.debut() - 1.4).abs() < 1e-3);
        assert_eq!((c.part(1.4, 1e6), c.part(3.0, 1e6), c.part(0.0, 1e6)), (0.0, 1.0, 0.0));
        // Aussi long que la réponse de l'arbre : deux fois plus fort pour le même effet.
        assert!((c.part(3.2, 0.2) - 0.3).abs() < 1e-3);
        // Un obus, quelques millisecondes : presque rien.
        assert_eq!(c.part(10.0, 0.005), 0.0);
    }
}
