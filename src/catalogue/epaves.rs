//! Règles des épaves des routes (B-05, SYSTEMES.md, véhicules), et leur encodage dans le catalogue.

use super::{Contenu, IdRessource, fini};
use crate::codec::{Invalid, Reader, Result, Writer};

/// Modèles d'épave au plus.
pub const MAX_MODELES_EPAVE: usize = 64;

/// Règles des épaves (B-05) : les véhicules civils abandonnés sur les routes ([`crate::epaves`]), que le serveur et le
/// client sèment par le même calcul.
#[derive(Debug, Clone, PartialEq)]
pub struct ReglesEpaves {
    /// Écart entre deux places le long d'une route (m), dans [5, 10 000].
    pub ecart: f32,
    /// Part des places prises, par importance de la route (1 à 6), dans [0, 1].
    pub parts: [f32; 6],
    /// Part des épaves en travers de la chaussée, qui la barrent, dans [0, 1] ; les autres sont au bord.
    pub travers: f32,
    /// Largeur de chaussée au moins (m).
    pub largeur_min: f32,
    /// Libre de part et d'autre de l'axe devant une épave au bord (m) : de quoi passer.
    pub libre: f32,
    /// Ce qu'une épave au bord prend de la chaussée, si elle est assez large (m).
    pub empiete: f32,
    /// Coût d'une de ses cases dans le chemin des zombies, en cases de rue.
    pub cout: u16,
    /// Ce qu'on en tire quand on la dégage, compté en pièces ([`ModeleEpave::pieces`]).
    pub ressource: IdRessource,
    /// Modèles, au moins un.
    pub modeles: Vec<ModeleEpave>,
}

/// Un modèle d'épave.
#[derive(Debug, Clone, PartialEq)]
pub struct ModeleEpave {
    /// Nom de son modèle 3D.
    pub modele: String,
    /// Encombrement (m).
    pub longueur: f32,
    /// Largeur (m).
    pub largeur: f32,
    /// Hauteur (m).
    pub hauteur: f32,
    /// Fréquence, relative à celle des autres modèles ; au moins 1.
    pub poids: u16,
    /// Pièces qu'elle donne une fois dégagée.
    pub pieces: u8,
}

impl ReglesEpaves {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.f32(self.ecart);
        for p in self.parts {
            w.f32(p);
        }
        for x in [self.travers, self.largeur_min, self.libre, self.empiete] {
            w.f32(x);
        }
        w.u16(self.cout);
        w.u16(self.ressource.0);
        w.varint(self.modeles.len() as u64);
        for m in &self.modeles {
            w.string(&m.modele);
            for x in [m.longueur, m.largeur, m.hauteur] {
                w.f32(x);
            }
            w.u16(m.poids);
            w.u8(m.pieces);
        }
    }

    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu) -> Result<ReglesEpaves> {
        let ecart = fini(r)?;
        let mut parts = [0.0; 6];
        for p in &mut parts {
            *p = fini(r)?;
        }
        let [travers, largeur_min, libre, empiete] = [fini(r)?, fini(r)?, fini(r)?, fini(r)?];
        let (cout, ressource) = (r.u16()?, IdRessource(r.u16()?));
        let n = r.varint()? as usize;
        if !(1..=MAX_MODELES_EPAVE).contains(&n) {
            return Err(Invalid);
        }
        let mut modeles = Vec::with_capacity(n);
        for _ in 0..n {
            let modele = r.string()?;
            let [longueur, largeur, hauteur] = [fini(r)?, fini(r)?, fini(r)?];
            let m = ModeleEpave { modele, longueur, largeur, hauteur, poids: r.u16()?, pieces: r.u8()? };
            let valide = m.largeur > 0.0 && m.longueur >= m.largeur && m.longueur <= 30.0 && m.hauteur > 0.0;
            if !valide || m.hauteur > 100.0 || m.poids == 0 {
                return Err(Invalid);
            }
            modeles.push(m);
        }
        let part = |x: &f32| (0.0..=1.0).contains(x);
        let valide = (5.0..=10_000.0).contains(&ecart)
            && parts.iter().chain([&travers]).all(part)
            && [largeur_min, libre, empiete].iter().all(|x| (0.0..=100.0).contains(x))
            && usize::from(ressource.0) < c.ressources.len();
        if !valide {
            return Err(Invalid);
        }
        Ok(ReglesEpaves { ecart, parts, travers, largeur_min, libre, empiete, cout, ressource, modeles })
    }
}
