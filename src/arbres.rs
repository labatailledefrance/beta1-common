//! Arbres (B-04, G-05) : semés au chargement d'une tile d'après son occupation du sol, jamais stockés ;
//! couchés par le souffle d'une explosion.
//!
//! **Semis.** La BD TOPO ne décrit que des surfaces (forêts de feuillus, de conifères, mixtes, bois,
//! haies, landes, vergers, peupleraies). Chaque case candidate tire, par hachage de sa position, s'il y
//! pousse un arbre, son essence, sa taille et son orientation, selon le **peuplement** de sa classe de
//! végétation ([`TypePeuplement`], au catalogue). Même tile, mêmes arbres, sur toutes les machines, comme
//! une graine de génération procédurale : le serveur et le client les sèment chacun de leur côté.
//!
//! **Chute.** Le souffle abat les arbres selon les seuils de leur essence ([`Chute`]), couchés en éventail
//! depuis le point zéro ; juste sous une explosion aérienne, il vient d'en haut et les laisse debout. On
//! ne garde que la recette, les souffles qui en ont abattu sur la tile ([`SouffleArbres`]), dans l'ordre :
//! chacun en tire les mêmes arbres couchés, donc les mêmes cases barrées par leurs troncs.

use crate::catalogue::{Chute, Essence, TypeEssence, TypePeuplement};
use crate::emprise::CASE;
use crate::geo::{Pos, TileId};
use crate::gravats::case;
use crate::nucleaire::{Explosion, PSI};
use crate::protocol::SouffleArbres;
use crate::rng::{mix, uniform};
use crate::tile::codes::{OCC_FORESHORE, OCC_SALT, OCC_SEA, OCC_WATER};
use crate::tile::sections::{CELLS, GRID, Network};
use crate::voies;

/// Un arbre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arbre {
    /// Pied (m depuis le centre de la tile).
    pub pos: [f32; 2],
    /// Essence.
    pub essence: Essence,
    /// Hauteur (m).
    pub hauteur: f32,
    /// Orientation (rad).
    pub rotation: f32,
    /// Graine : modèle et largeur.
    pub graine: u32,
    /// Jeune arbre du sous-étage : dessiné de près seulement, il ne barre rien une fois couché.
    pub sous_etage: bool,
}

/// Hachage (splitmix64).
fn hacher(x: u64) -> u64 {
    mix(x.wrapping_add(0x9E37_79B9_7F4A_7C15))
}

/// Tirage `k` du hachage `h`, dans [0, 1[.
fn tirage(h: u64, k: u64) -> f32 {
    uniform(hacher(h ^ k.wrapping_mul(0x9E37_79B9)))
}

/// `t` de [0, 1[ dans [`a`, `b`[.
fn entre([a, b]: [f32; 2], t: f32) -> f32 {
    a + (b - a) * t
}

/// Sème les arbres d'une tile : `occupation` brute (500 × 500 cases de 2 m, ligne 0 au sud), `reseau`
/// au sol (ni route ni voie ferrée sous un arbre), peuplements du catalogue.
pub fn semer(tile: TileId, occupation: &[u8], reseau: Option<&Network>, peuplements: &[TypePeuplement]) -> Vec<Arbre> {
    let mut v = Vec::new();
    if occupation.len() != CELLS || peuplements.is_empty() {
        return v;
    }
    let voies = reseau.map(voies::couvertes);
    let peuplement: [Option<&TypePeuplement>; 16] =
        std::array::from_fn(|veg| peuplements.iter().find(|p| usize::from(p.vegetation) == veg));
    let graine_tile = hacher(u64::from(tile.ix as u32) << 32 | u64::from(tile.iy as u32));
    for (k, &o) in occupation.iter().enumerate() {
        let Some(p) = peuplement[usize::from(o & 15)] else { continue };
        let eau = o & (OCC_WATER | OCC_FORESHORE | OCC_SEA | OCC_SALT) != 0;
        if eau || voies.as_ref().is_some_and(|v| v[k]) {
            continue;
        }
        let (i, j) = (k % GRID, k / GRID);
        let h = hacher(graine_tile ^ (k as u64).wrapping_mul(0x2545_F491_4F6C_DD1D));
        let pas = usize::from(p.pas);
        let sous_etage = if i % pas == 0 && j % pas == 0 {
            if tirage(h, 1) >= p.densite {
                continue;
            }
            None
        } else {
            match &p.sous_etage {
                Some(s) if tirage(h, 5) < s.densite => Some(s),
                _ => continue,
            }
        };
        // Un rang reste droit ; ailleurs, l'arbre est dispersé dans sa maille, le jeune dans sa case.
        let jeu = match sous_etage {
            Some(_) => 1.8,
            None if p.rangs => 0.3,
            None => f32::from(p.pas) * CASE * 0.9,
        };
        let x = i as f32 * CASE - 500.0 + 1.0 + (tirage(h, 2) - 0.5) * jeu;
        let y = j as f32 * CASE - 500.0 + 1.0 + (tirage(h, 3) - 0.5) * jeu;
        // Essence tirée selon sa part ; la dernière prend l'arrondi.
        let (t, mut cumul) = (tirage(h, 11), 0.0);
        let tiree = p.essences.iter().find(|e| {
            cumul += e.part;
            t < cumul
        });
        let Some(e) = tiree.or(p.essences.last()) else { continue };
        v.push(Arbre {
            pos: [x.clamp(-499.9, 499.9), y.clamp(-499.9, 499.9)],
            essence: e.essence,
            hauteur: sous_etage.map_or_else(|| entre(e.hauteurs, tirage(h, 12)), |s| entre(s.hauteurs, tirage(h, 6))),
            rotation: tirage(h, 4) * std::f32::consts::TAU,
            graine: (h >> 7) as u32,
            sous_etage: sous_etage.is_some(),
        });
    }
    v
}

/// Tirage d'un arbre face au souffle, dans [0, 1[ : il tombe si la part abattue de son essence le
/// dépasse. Tiré de son orientation, que le shader du client connaît aussi.
pub fn alea_souffle(rotation: f32) -> f32 {
    ((rotation / std::f32::consts::TAU).rem_euclid(1.0) * 7.31).fract()
}

/// Sous une explosion en l'air, jusqu'à cette part de sa hauteur : le souffle vient d'en haut, les arbres
/// restent debout, effeuillés (G-05).
pub const PART_DEBOUT: f32 = 0.6;

/// Intervalles de la table d'un [`Front`].
const INTERVALLES: usize = 128;

/// Souffle au sol entre deux distances du point zéro : surpression de crête (psi) et durée de la phase
/// positive (s), en table. Les lois coûtent trop pour les dizaines de milliers d'arbres d'une tile.
struct Front {
    debut: f32,
    pas: f32,
    table: [[f32; 2]; INTERVALLES + 1],
}

impl Front {
    fn new(loi: &Explosion, debut: f32, fin: f32) -> Front {
        let pas = ((fin - debut) / INTERVALLES as f32).max(1e-3);
        let ligne = |k: usize| {
            let r = debut + k as f32 * pas;
            [loi.surpression(r) / PSI, loi.duree_positive(r)]
        };
        Front { debut, pas, table: std::array::from_fn(ligne) }
    }

    fn en(&self, r: f32) -> [f32; 2] {
        let x = ((r - self.debut) / self.pas).clamp(0.0, INTERVALLES as f32);
        let k = (x as usize).min(INTERVALLES - 1);
        let (a, b, f) = (self.table[k], self.table[k + 1], x - k as f32);
        [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]
    }
}

fn loi(s: &SouffleArbres) -> Explosion {
    Explosion { kt: s.kt, hauteur: s.hauteur, thermique: false }
}

/// Distance au sol (m) au-delà de laquelle le souffle `s` n'abat plus aucun arbre, au plus ; 0 : il n'en
/// abat pas.
pub fn portee(s: &SouffleArbres, essences: &[TypeEssence]) -> f32 {
    let debut = essences.iter().filter_map(|e| e.chute.as_ref()).map(Chute::debut).reduce(f32::min);
    debut.map_or(0.0, |psi| loi(s).portee_surpression(psi * PSI))
}

/// Couche les `arbres` de la tile `tile` qu'abat le souffle `s` parmi ceux encore debout : `couches` (un
/// par arbre) prend le sens de leur chute (vecteur unitaire), du point zéro vers l'arbre. Rend leurs
/// rangs, croissants.
pub fn coucher(
    s: &SouffleArbres,
    tile: TileId,
    arbres: &[Arbre],
    essences: &[TypeEssence],
    couches: &mut [Option<[f32; 2]>],
) -> Vec<u32> {
    let centre = s.pied.vector_to(Pos { tile, local: [0.0; 2] });
    let norme = |v: [f32; 2]| (v[0] * v[0] + v[1] * v[1]).sqrt();
    // Le point le plus proche et le plus lointain de la tile.
    let proche = norme(centre.map(|c| (c.abs() - 500.0).max(0.0))).max(PART_DEBOUT * s.hauteur);
    let loin = norme(centre.map(|c| c.abs() + 500.0)).min(portee(s, essences));
    let mut tombes = Vec::new();
    if proche >= loin {
        return tombes;
    }
    let front = Front::new(&loi(s), proche, loin);
    let chute = Essence::TOUTES.map(|e| essences.iter().find(|x| x.essence == e).and_then(|x| x.chute.as_ref()));
    for (k, (a, couche)) in arbres.iter().zip(couches).enumerate() {
        let v = [centre[0] + a.pos[0], centre[1] + a.pos[1]];
        let r = norme(v);
        if couche.is_some() || r < proche || r > loin {
            continue;
        }
        let Some(c) = chute[a.essence as usize] else { continue };
        let [psi, duree] = front.en(r);
        if alea_souffle(a.rotation) < c.part(psi, duree) {
            // Au pied même de l'arbre, une chute vers l'est en vaut une autre.
            *couche = Some(if r > 0.01 { [v[0] / r, v[1] / r] } else { [1.0, 0.0] });
            tombes.push(k as u32);
        }
    }
    tombes
}

/// Cases (tile, `j * 500 + i`) que barre l'arbre `a` de la tile `tile`, couché dans le sens `sens` :
/// celles sous son tronc et le bas de sa houppe ; croissantes, tiles voisines comprises. Un jeune arbre
/// n'en barre aucune.
pub fn barrees(tile: TileId, a: &Arbre, sens: [f32; 2], essences: &[TypeEssence]) -> Vec<(TileId, u32)> {
    let chute = essences.iter().find(|e| e.essence == a.essence).and_then(|e| e.chute.as_ref());
    let longueur = chute.map_or(0.0, |c| c.encombrement * a.hauteur);
    if a.sous_etage || longueur <= 0.0 {
        return Vec::new();
    }
    let n = longueur.ceil() as u32;
    let sous = |k: u32| {
        let d = longueur * k as f32 / n as f32;
        let [i, j] = [0, 1].map(|x| ((a.pos[x] + sens[x] * d + 500.0) / CASE).floor() as i32);
        case(tile, i, j)
    };
    let mut v: Vec<(TileId, u32)> = (0..=n).map(sous).collect();
    v.sort_unstable();
    v.dedup();
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::{PartEssence, SousEtage};
    use crate::tile::sections::Road;

    const T: TileId = TileId { ix: 102, iy: 6848 };

    /// Feuillus et conifères des seuils de Glasstone et Dolan ; un buisson plie.
    fn essences() -> Vec<TypeEssence> {
        let chute = |seuils| Some(Chute { seuils, reponse: 0.2, encombrement: 0.7 });
        vec![
            TypeEssence { id: "buisson".into(), essence: Essence::Buisson, chute: None },
            TypeEssence { id: "conifere".into(), essence: Essence::Conifere, chute: chute([2.25, 3.3]) },
            TypeEssence { id: "feuillu".into(), essence: Essence::Feuillu, chute: chute([1.6, 2.0]) },
        ]
    }

    /// Une forêt mixte, une lande.
    fn peuplements() -> Vec<TypePeuplement> {
        let part = |essence, part, hauteurs| PartEssence { essence, part, hauteurs };
        vec![
            TypePeuplement {
                id: "foret-mixte".into(),
                vegetation: 3,
                pas: 3,
                densite: 0.72,
                rangs: false,
                sous_etage: Some(SousEtage { densite: 0.25, hauteurs: [3.0, 9.0] }),
                essences: vec![part(Essence::Conifere, 0.45, [11.0, 22.0]), part(Essence::Feuillu, 0.55, [10.0, 20.0])],
            },
            TypePeuplement {
                id: "lande".into(),
                vegetation: 6,
                pas: 3,
                densite: 0.12,
                rangs: false,
                sous_etage: None,
                essences: vec![part(Essence::Buisson, 1.0, [1.2, 3.0])],
            },
        ]
    }

    #[test]
    fn semis_deterministe_et_dense() {
        let (o, p) = (vec![3u8; CELLS], peuplements());
        let a = semer(T, &o, None, &p);
        assert_eq!(a, semer(T, &o, None, &p));
        // Forêt fermée : environ 200 dominants et 550 jeunes arbres à l'hectare (100 ha par tile).
        let (jeunes, dominants): (Vec<Arbre>, Vec<Arbre>) = a.iter().partition(|x| x.sous_etage);
        assert!((17_000..23_000).contains(&dominants.len()), "{}", dominants.len());
        assert!((50_000..60_000).contains(&jeunes.len()), "{}", jeunes.len());
        assert!(jeunes.iter().all(|x| (3.0..=9.0).contains(&x.hauteur)));
        let coniferes = dominants.iter().filter(|x| x.essence == Essence::Conifere).count() as f32;
        assert!((0.42..0.48).contains(&(coniferes / dominants.len() as f32)));
        assert!(dominants.iter().all(|x| (10.0..=22.0).contains(&x.hauteur)));
        assert!(a.iter().all(|x| x.pos[0].abs() < 500.0 && x.pos[1].abs() < 500.0));
        // Autre tile, autres arbres.
        assert_ne!(semer(TileId { ix: 103, iy: 6848 }, &o, None, &p)[..10], a[..10]);
        // Une lande n'a pas de sous-étage.
        assert!(semer(T, &vec![6u8; CELLS], None, &p).iter().all(|x| !x.sous_etage && x.essence == Essence::Buisson));
    }

    #[test]
    fn rien_sur_les_routes_l_eau_et_la_prairie() {
        let mut o = vec![3u8; CELLS];
        // La moitié ouest dans l'eau ; une route d'ouest en est.
        for (k, c) in o.iter_mut().enumerate() {
            if k % GRID < 250 {
                *c |= OCC_WATER;
            }
        }
        let route =
            Road { nature: 2, width_dm: 60, points: vec![[-500.0, 0.0, 0.0], [500.0, 0.0, 0.0]], ..Road::default() };
        let reseau = Network { roads: vec![route], railways: vec![] };
        let a = semer(T, &o, Some(&reseau), &peuplements());
        assert!(!a.is_empty() && a.iter().all(|x| x.pos[0] > -2.7), "{:?}", a.iter().find(|x| x.pos[0] <= -2.7));
        // Quatre cases sous la chaussée ; un arbre s'écarte de la sienne de 2,7 m au plus.
        assert!(a.iter().all(|x| x.pos[1].abs() > 2.2));
        assert!(semer(T, &vec![0u8; CELLS], None, &peuplements()).is_empty(), "prairie");
        assert!(semer(T, &vec![8u8; CELLS], None, &peuplements()).is_empty(), "classe sans peuplement");
        assert!(semer(T, &[], None, &peuplements()).is_empty());
    }

    /// Sens de chaque arbre couché.
    type Couches = Vec<Option<[f32; 2]>>;

    /// Arbres d'une forêt mixte autour d'un souffle, et sens de ceux qu'il couche.
    fn foret(pied: [f32; 2], loi: Explosion) -> (Vec<Arbre>, Couches, Vec<u32>) {
        let a = semer(T, &vec![3u8; CELLS], None, &peuplements());
        let mut couches = vec![None; a.len()];
        let s = SouffleArbres::new(Pos { tile: T, local: pied }, &loi);
        let tombes = coucher(&s, T, &a, &essences(), &mut couches);
        (a, couches, tombes)
    }

    #[test]
    fn un_obus_ne_couche_que_les_arbres_tout_pres() {
        // 10 kg de TNT : quelques mètres. La même surpression, plus loin, ne dure pas assez.
        let rayon = |kg| {
            let (a, couches, tombes) = foret([0.0, 0.0], Explosion::chimique(kg, 0.0));
            assert_eq!(couches.iter().flatten().count(), tombes.len());
            tombes.iter().map(|&k| a[k as usize].pos).map(|p| (p[0] * p[0] + p[1] * p[1]).sqrt()).fold(0.0, f32::max)
        };
        let (obus, bombe) = (rayon(10.0), rayon(200.0));
        assert!((1.0..9.0).contains(&obus), "{obus} m");
        assert!(bombe > obus && bombe < 40.0, "{bombe} m");
    }

    #[test]
    fn une_arme_nucleaire_couche_une_foret_en_eventail() {
        // 300 kt à 1,5 km, le point zéro à 4 km à l'ouest : 5 psi environ.
        let (a, couches, tombes) = foret([-4000.0, 0.0], Explosion::new(300.0, 1500.0));
        let part = tombes.len() as f32 / a.len() as f32;
        assert!(part > 0.9, "{part}");
        for (x, sens) in a.iter().zip(&couches).filter_map(|(x, c)| Some((x, (*c)?))) {
            let v = [x.pos[0] + 4000.0, x.pos[1]];
            assert!((v[0] * sens[1] - v[1] * sens[0]).abs() < 1.0 && sens[0] > 0.9, "vers l'extérieur");
        }
        // Les conifères tiennent mieux que les feuillus ; les deux tombent en partie plus loin.
        let (a, couches, _) = foret([-8000.0, 0.0], Explosion::new(300.0, 1500.0));
        let part = |e| {
            let des: Vec<bool> =
                a.iter().zip(&couches).filter(|(x, _)| x.essence == e).map(|(_, c)| c.is_some()).collect();
            des.iter().filter(|c| **c).count() as f32 / des.len() as f32
        };
        assert!(part(Essence::Feuillu) > part(Essence::Conifere) + 0.1, "{}", part(Essence::Feuillu));
        // Sous l'explosion, le souffle vient d'en haut.
        assert!(foret([0.0, 0.0], Explosion::new(300.0, 1500.0)).2.is_empty());
    }

    #[test]
    fn un_arbre_couche_le_reste() {
        let a = semer(T, &vec![3u8; CELLS], None, &peuplements());
        let mut couches = vec![None; a.len()];
        let mut souffler = |x: f32| {
            let s = SouffleArbres::new(Pos { tile: T, local: [x, 0.0] }, &Explosion::chimique(2000.0, 0.0));
            (coucher(&s, T, &a, &essences(), &mut couches), couches.clone())
        };
        let (premiers, avant) = souffler(-10.0);
        let (suivants, apres) = souffler(10.0);
        assert!(!premiers.is_empty() && !suivants.is_empty());
        assert!(premiers.iter().all(|&k| apres[k as usize] == avant[k as usize] && !suivants.contains(&k)));
        assert!(souffler(10.0).0.is_empty(), "le même souffle, deux fois");
    }

    #[test]
    fn un_tronc_couche_barre_ses_cases() {
        let a = Arbre {
            pos: [1.0, 1.0],
            essence: Essence::Feuillu,
            hauteur: 20.0,
            rotation: 0.0,
            graine: 0,
            sous_etage: false,
        };
        let vers = |a: &Arbre, sens| barrees(T, a, sens, &essences());
        // 70 % de 20 m, vers l'est : huit cases, de x = 0 à x = 16.
        let est: Vec<u32> = (0..8).map(|i| 250 * 500 + 250 + i).collect();
        assert_eq!(vers(&a, [1.0, 0.0]), est.iter().map(|&k| (T, k)).collect::<Vec<_>>());
        // Au bord, il tombe chez la voisine.
        let au_bord = Arbre { pos: [495.0, 1.0], ..a };
        let v = vers(&au_bord, [1.0, 0.0]);
        assert_eq!(v.iter().filter(|(t, _)| *t == TileId { ix: T.ix + 1, iy: T.iy }).count(), 5);
        assert_eq!(v.iter().filter(|(t, _)| *t == T).count(), 3);
        // Ni un jeune arbre ni un buisson ne barrent le passage.
        assert!(vers(&Arbre { sous_etage: true, ..a }, [1.0, 0.0]).is_empty());
        assert!(vers(&Arbre { essence: Essence::Buisson, ..a }, [1.0, 0.0]).is_empty());
    }
}
