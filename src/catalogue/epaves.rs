//! Règles des épaves des routes (B-05, SYSTEMES.md, véhicules), et leur encodage dans le catalogue.

use super::{Contenu, IdRessource, IdUnite, fini};
use crate::codec::format::{Peut, U16};
use crate::codec::{Format, Invalid, Reader, Result, Writer};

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
    /// Ce qu'il en est de celles qui peuvent repartir ; `None` : aucune.
    pub remise: Option<RemiseEnRoute>,
}

/// Les épaves qui peuvent repartir (SYSTEMES.md, véhicules civils trouvés) : dans quel état on les trouve, et ce que
/// coûte de les remettre en route. L'état de chacune se tire par hachage ([`crate::epaves::Epave::trouvee`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RemiseEnRoute {
    /// Part de celles qui peuvent repartir, parmi celles dont le modèle a une unité, dans [0, 1].
    pub part: f32,
    /// Part d'entre elles à la batterie à plat, dans [0, 1].
    pub batterie: f32,
    /// Part d'entre elles sans leurs clés, dans [0, 1].
    pub cles: f32,
    /// Part d'entre elles au réservoir vide, dans [0, 1].
    pub a_sec: f32,
    /// Ce qu'il reste au plus dans le réservoir des autres, en part du plein, dans [0, 1].
    pub reste: f32,
    /// Ce qu'elles ont perdu au plus de leur barre de vie, dans [0, 1[ : aucune n'est détruite.
    pub degats: f32,
    /// Durée du travail d'une personne (s) : l'ouvrir, l'examiner, la démarrer.
    pub duree: f32,
    /// Durée en plus sans les clés (s).
    pub duree_cles: f32,
    /// Durée en plus, batterie à plat (s) : les câbles.
    pub duree_batterie: f32,
    /// Batterie à plat : un véhicule en état de rouler, à l'arrêt à moins de cela (m), donne son courant.
    pub cables: f32,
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
    /// Le véhicule qu'elle redevient, remise en route ; `None` : aucun.
    pub unite: Option<IdUnite>,
}

impl RemiseEnRoute {
    fn ecrire(&self, w: &mut Writer) {
        for x in [self.part, self.batterie, self.cles, self.a_sec, self.reste, self.degats] {
            w.f32(x);
        }
        for x in [self.duree, self.duree_cles, self.duree_batterie, self.cables] {
            w.f32(x);
        }
    }

    fn lire(r: &mut Reader<'_>) -> Result<RemiseEnRoute> {
        let [part, batterie, cles, a_sec, reste, degats] = [fini(r)?, fini(r)?, fini(r)?, fini(r)?, fini(r)?, fini(r)?];
        let [duree, duree_cles, duree_batterie, cables] = [fini(r)?, fini(r)?, fini(r)?, fini(r)?];
        let valide = [part, batterie, cles, a_sec, reste].iter().all(|x| (0.0..=1.0).contains(x))
            && (0.0..1.0).contains(&degats)
            && duree > 0.0
            && [duree_cles, duree_batterie, cables].iter().all(|x| *x >= 0.0);
        let e = RemiseEnRoute { part, batterie, cles, a_sec, reste, degats, duree, duree_cles, duree_batterie, cables };
        if valide { Ok(e) } else { Err(Invalid) }
    }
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
            Peut::<U16>::ecrire(w, &m.unite.map(|u| u.0));
        }
        w.u8(u8::from(self.remise.is_some()));
        if let Some(x) = self.remise {
            x.ecrire(w);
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
            let (poids, pieces) = (r.u16()?, r.u8()?);
            let unite = Peut::<U16>::lire(r)?.map(IdUnite);
            let m = ModeleEpave { modele, longueur, largeur, hauteur, poids, pieces, unite };
            let valide = m.largeur > 0.0 && m.longueur >= m.largeur && m.longueur <= 30.0 && m.hauteur > 0.0;
            // Elle redevient un véhicule, pas une personne.
            let vehicule = |u: IdUnite| c.unites.get(usize::from(u.0)).is_some_and(|t| t.vehicule.is_some());
            if !valide || m.hauteur > 100.0 || m.poids == 0 || !m.unite.is_none_or(vehicule) {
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
        let remise = match r.u8()? {
            0 => None,
            1 => Some(RemiseEnRoute::lire(r)?),
            _ => return Err(Invalid),
        };
        Ok(ReglesEpaves { ecart, parts, travers, largeur_min, libre, empiete, cout, ressource, modeles, remise })
    }
}
