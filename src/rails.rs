//! Réseau ferré national (`rails.bin`), produit par `beta1-datachain`, lu par le serveur, qui y fait rouler les
//! trains d'une gare à l'autre (D-03).
//!
//! La chaîne recoud les voies des tiles, ne garde que celles où un train roule (LGV, voies principales, voies de
//! service qui mènent quelque part), puis réunit les tronçons bout à bout : un **nœud** est un aiguillage, un
//! croisement ou un bout de ligne.
//!
//! Corps : nombre de nœuds (varint), puis chaque nœud, strictement croissants : `x` et `y` (svarint, écart au
//! précédent), en 1/16 m dans la grille des tiles ; nombre de voies (varint), puis chaque voie, strictement
//! croissantes : nœud de départ (varint, écart à celui de la précédente), nœud d'arrivée (varint), nature (u8),
//! nombre de voies parallèles (u8), niveau (u8), nombre de points entre ses deux nœuds (varint), puis ces points
//! (svarint, écart au précédent) ; sur un pont, l'altitude de tous ses points, nœuds compris (svarint, écart à la
//! précédente). Une seule écriture. Enveloppe : [`crate::fichier`], signature `B1RF`.

use crate::codec::{Invalid, Reader, Result, Writer};
use crate::fichier;
use crate::geo::{Pos, TILE_SIZE, TileId};

/// Signature du fichier.
pub const MAGIC: &[u8; 4] = b"B1RF";
/// Version du format.
pub const VERSION: u8 = 1;
/// Quantification des coordonnées : 1/16 m, comme les tiles.
pub const QUANT: i32 = 16;
/// Côté d'une tile, en 1/16 m.
const TILE: i32 = TILE_SIZE as i32 * QUANT;

/// Point du réseau, en 1/16 m dans la grille des tiles.
pub type Point = [i32; 2];

/// Sorte de voie.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NatureVoie {
    /// Voie principale.
    #[default]
    Principale = 0,
    /// Voie de service : gares, triages, embranchements.
    Service = 1,
    /// Ligne à grande vitesse.
    Lgv = 2,
}

impl NatureVoie {
    /// Toutes les natures, dans l'ordre de leur code.
    pub const TOUTES: [NatureVoie; 3] = [NatureVoie::Principale, NatureVoie::Service, NatureVoie::Lgv];

    /// Nature d'un code.
    pub fn depuis(code: u8) -> Option<NatureVoie> {
        NatureVoie::TOUTES.get(usize::from(code)).copied()
    }
}

/// Où passe une voie.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Niveau {
    /// Au sol.
    #[default]
    Sol = 0,
    /// En tunnel : rien de ce qui tombe au sol ne l'atteint.
    Tunnel = 1,
    /// Sur un pont.
    Pont = 2,
}

impl Niveau {
    /// Tous les niveaux, dans l'ordre de leur code.
    pub const TOUS: [Niveau; 3] = [Niveau::Sol, Niveau::Tunnel, Niveau::Pont];
}

/// Une voie, d'un nœud à un autre.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Voie {
    /// Nœud de départ (indice).
    pub de: u32,
    /// Nœud d'arrivée (indice) ; le même : une boucle.
    pub a: u32,
    /// Sorte de voie.
    pub nature: NatureVoie,
    /// Voies parallèles que l'axe représente (0 : inconnu).
    pub voies: u8,
    /// Où elle passe.
    pub niveau: Niveau,
    /// Points entre ses deux nœuds.
    pub points: Vec<Point>,
    /// Sur un pont, altitude (dm) de tous ses points, ses deux nœuds compris ; ailleurs, aucune.
    pub altitudes: Vec<i16>,
}

/// Le réseau.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rails {
    noeuds: Vec<Point>,
    voies: Vec<Voie>,
}

/// Position d'un point du réseau.
pub fn pos([x, y]: Point) -> Pos {
    let local = |v: i32| (v.rem_euclid(TILE) - TILE / 2) as f32 / QUANT as f32;
    Pos { tile: TileId { ix: x.div_euclid(TILE), iy: y.div_euclid(TILE) }, local: [local(x), local(y)] }
}

/// Le point du réseau en `p`, au 1/16 m près ; `None` : hors de la grille.
pub fn point(p: Pos) -> Option<Point> {
    let p = p.normalized();
    let axe = |i: i32, v: f32| i.checked_mul(TILE)?.checked_add(TILE / 2 + (v * QUANT as f32).round() as i32);
    Some([axe(p.tile.ix, p.local[0])?, axe(p.tile.iy, p.local[1])?])
}

impl Rails {
    /// Trie les nœuds et les voies, puis vérifie tout comme à la lecture. Les voies désignent les nœuds par leur
    /// indice dans `noeuds`.
    pub fn new(noeuds: Vec<Point>, mut voies: Vec<Voie>) -> Result<Rails> {
        let mut ordre: Vec<usize> = (0..noeuds.len()).collect();
        ordre.sort_unstable_by_key(|&k| noeuds[k]);
        let mut rangs = vec![0u32; noeuds.len()];
        for (rang, &k) in ordre.iter().enumerate() {
            rangs[k] = u32::try_from(rang).map_err(|_| Invalid)?;
        }
        for v in &mut voies {
            let rang = |k: u32| rangs.get(k as usize).copied().ok_or(Invalid);
            (v.de, v.a) = (rang(v.de)?, rang(v.a)?);
        }
        voies.sort_unstable();
        let r = Rails { noeuds: ordre.into_iter().map(|k| noeuds[k]).collect(), voies };
        r.verifier()?;
        Ok(r)
    }

    /// Nœuds, croissants.
    pub fn noeuds(&self) -> &[Point] {
        &self.noeuds
    }

    /// Voies, croissantes.
    pub fn voies(&self) -> &[Voie] {
        &self.voies
    }

    /// Points de la voie `v`, ses deux nœuds compris.
    pub fn ligne<'a>(&'a self, v: &'a Voie) -> impl DoubleEndedIterator<Item = Point> + 'a {
        let bout = |k: u32| self.noeuds.get(k as usize).copied();
        bout(v.de).into_iter().chain(v.points.iter().copied()).chain(bout(v.a))
    }

    fn verifier(&self) -> Result<()> {
        let n = self.noeuds.len();
        let bouts = |v: &Voie| (v.de as usize) < n && (v.a as usize) < n;
        let noeuds = self.noeuds.windows(2).all(|w| w[0] < w[1]);
        let voies = self.voies.iter().all(bouts) && self.voies.windows(2).all(|w| w[0] < w[1]);
        // Sans longueur, un train n'y avancerait pas.
        let longues = self.voies.iter().all(|v| v.de != v.a || !v.points.is_empty());
        let hautes = |v: &Voie| if v.niveau == Niveau::Pont { v.points.len() + 2 } else { 0 };
        let ponts = self.voies.iter().all(|v| v.altitudes.len() == hautes(v));
        if noeuds && voies && longues && ponts { Ok(()) } else { Err(Invalid) }
    }

    /// Corps non compressé.
    pub fn encode_body(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.varint(self.noeuds.len() as u64);
        let mut avant = [0; 2];
        for &p in &self.noeuds {
            avant = ecrire_point(&mut w, avant, p);
        }
        w.varint(self.voies.len() as u64);
        let mut de = 0;
        for v in &self.voies {
            w.varint(u64::from(v.de - de));
            de = v.de;
            w.varint(u64::from(v.a));
            w.u8(v.nature as u8);
            w.u8(v.voies);
            w.u8(v.niveau as u8);
            w.varint(v.points.len() as u64);
            let mut avant = self.noeuds.get(v.de as usize).copied().unwrap_or_default();
            for &p in &v.points {
                avant = ecrire_point(&mut w, avant, p);
            }
            let mut avant = 0;
            for &z in &v.altitudes {
                w.svarint(i64::from(z) - avant);
                avant = i64::from(z);
            }
        }
        w.buf
    }

    /// Lit un corps ; refuse tout ce que [`encode_body`](Self::encode_body) n'écrirait pas.
    pub fn decode_body(b: &[u8]) -> Result<Rails> {
        let mut r = Reader::new(b);
        let n = r.count()?;
        let mut noeuds = Vec::with_capacity(n.min(1 << 16));
        let mut avant = [0; 2];
        for _ in 0..n {
            avant = lire_point(&mut r, avant)?;
            noeuds.push(avant);
        }
        let n = r.count()?;
        let mut voies = Vec::with_capacity(n.min(1 << 16));
        let mut de = 0u32;
        for _ in 0..n {
            let ecart = u32::try_from(r.varint()?).map_err(|_| Invalid)?;
            de = de.checked_add(ecart).ok_or(Invalid)?;
            let a = u32::try_from(r.varint()?).map_err(|_| Invalid)?;
            let nature = NatureVoie::depuis(r.u8()?).ok_or(Invalid)?;
            let paralleles = r.u8()?;
            let niveau = Niveau::TOUS.get(usize::from(r.u8()?)).copied().ok_or(Invalid)?;
            let k = r.count()?;
            let mut points = Vec::with_capacity(k.min(1 << 12));
            let mut avant = *noeuds.get(de as usize).ok_or(Invalid)?;
            for _ in 0..k {
                avant = lire_point(&mut r, avant)?;
                points.push(avant);
            }
            let mut altitudes = Vec::new();
            let mut avant = 0i64;
            for _ in 0..if niveau == Niveau::Pont { k + 2 } else { 0 } {
                avant = avant.checked_add(r.svarint()?).ok_or(Invalid)?;
                altitudes.push(i16::try_from(avant).map_err(|_| Invalid)?);
            }
            voies.push(Voie { de, a, nature, voies: paralleles, niveau, points, altitudes });
        }
        r.finish()?;
        let x = Rails { noeuds, voies };
        x.verifier()?;
        Ok(x)
    }

    /// Fichier complet ; `compress` est le compresseur zstd de l'appelant.
    pub fn encode(&self, compress: impl FnOnce(&[u8]) -> Vec<u8>) -> Vec<u8> {
        fichier::envelopper(MAGIC, VERSION, &self.encode_body(), compress)
    }

    /// Lit un fichier complet : signature, version, empreinte, corps.
    pub fn decode(b: &[u8]) -> Result<Rails> {
        Rails::decode_body(&fichier::ouvrir(MAGIC, VERSION, b)?)
    }
}

/// Écrit `p` en écart à `avant`, et le rend.
fn ecrire_point(w: &mut Writer, avant: Point, p: Point) -> Point {
    for k in 0..2 {
        w.svarint(i64::from(p[k]) - i64::from(avant[k]));
    }
    p
}

/// Point écrit en écart à `avant`.
fn lire_point(r: &mut Reader<'_>, avant: Point) -> Result<Point> {
    let mut axe = |v: i32| -> Result<i32> {
        let x = i64::from(v).checked_add(r.svarint()?).ok_or(Invalid)?;
        i32::try_from(x).map_err(|_| Invalid)
    };
    Ok([axe(avant[0])?, axe(avant[1])?])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une ligne de trois nœuds, un pont, un raccord souterrain et une boucle ; nœuds et voies en désordre.
    fn reseau() -> Rails {
        let voie = |de, a, points: &[Point]| Voie { de, a, voies: 2, points: points.to_vec(), ..Voie::default() };
        Rails::new(
            vec![[32_000, 160], [-16, 0], [16_000, 80]],
            vec![
                Voie { niveau: Niveau::Pont, altitudes: vec![1_250, -30], ..voie(2, 0, &[]) },
                voie(1, 2, &[[100, 5], [9_000, 90]]),
                Voie { nature: NatureVoie::Service, niveau: Niveau::Tunnel, ..voie(1, 2, &[[8_000, 900]]) },
                Voie { nature: NatureVoie::Lgv, ..voie(0, 0, &[[33_000, 0], [33_000, 900]]) },
            ],
        )
        .unwrap()
    }

    #[test]
    fn aller_retour() {
        let r = reseau();
        assert_eq!(r.noeuds(), [[-16, 0], [16_000, 80], [32_000, 160]]);
        assert_eq!(r.voies().iter().map(|v| (v.de, v.a)).collect::<Vec<_>>(), [(0, 1), (0, 1), (1, 2), (2, 2)]);
        let ligne: Vec<Point> = r.ligne(&r.voies()[0]).collect();
        assert_eq!(ligne, [[-16, 0], [100, 5], [9_000, 90], [16_000, 80]]);
        assert_eq!(Rails::decode_body(&r.encode_body()), Ok(r.clone()));
        assert_eq!(Rails::decode(&r.encode(fichier::brut)), Ok(r));
    }

    #[test]
    fn un_corps_faux_est_refuse() {
        let b = reseau().encode_body();
        for n in 0..b.len() {
            assert!(Rails::decode_body(&b[..n]).is_err(), "tronqué à {n}");
        }
        assert!(Rails::decode_body(&[&b[..], &[0]].concat()).is_err(), "octet en trop");
        let voie = |de, a| Voie { de, a, ..Voie::default() };
        assert!(Rails::new(vec![[0, 0]], vec![voie(0, 1)]).is_err(), "nœud inconnu");
        assert!(Rails::new(vec![[0, 0]], vec![voie(0, 0)]).is_err(), "boucle sans longueur");
        let pont = Voie { niveau: Niveau::Pont, altitudes: vec![10], ..voie(0, 1) };
        assert!(Rails::new(vec![[0, 0], [16, 0]], vec![pont]).is_err(), "altitudes d'un pont incomplètes");
        let au_sol = Voie { altitudes: vec![10, 10], ..voie(0, 1) };
        assert!(Rails::new(vec![[0, 0], [16, 0]], vec![au_sol]).is_err(), "altitudes d'une voie au sol");
        assert!(Rails::new(vec![[0, 0], [0, 0]], vec![]).is_err(), "deux nœuds au même point");
        assert!(Rails::new(vec![[0, 0], [16, 0]], vec![voie(0, 1), voie(0, 1)]).is_err(), "deux fois la même voie");
    }

    #[test]
    fn un_point_a_sa_position() {
        assert_eq!(pos([8_000, 8_016]), Pos::new(0, 0, 0.0, 1.0));
        assert_eq!(pos([-16, 0]), Pos::new(-1, 0, 499.0, -500.0));
        for p in [[8_000, 8_016], [-16, 0], [123_456_789, -9_876_543]] {
            assert_eq!(point(pos(p)), Some(p));
        }
        assert_eq!(point(Pos::new(i32::MAX, 0, 0.0, 0.0)), None);
    }
}
