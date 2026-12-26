//! Emprise au sol d'une construction (CONSTRUCTIONS.md, B-05) : un rectangle
//! orienté, sa géométrie et les cases de 2 m des tiles qu'il touche.
//!
//! Le serveur s'en sert pour refuser un chantier qui en recouvre un autre et pour
//! fermer les cases d'une construction bâtie ; le client, pour accrocher un
//! fantôme aux constructions voisines et prévoir ce que le serveur acceptera. Même
//! code des deux côtés : même réponse.

use std::f32::consts::TAU;

use crate::catalogue::TypeConstruction;
use crate::geo::{Pos, TileId};
use crate::tile::sections::GRID;

/// Côté d'une case de la grille des tiles (m).
pub const CASE: f32 = 2.0;
/// Tolérance des recouvrements (m) : deux éléments accolés ne se recouvrent pas.
pub const TOLERANCE: f32 = 0.05;
/// Écart de centre sous lequel un élément est sur un autre (m).
pub const EMPILE: f32 = 0.1;
/// Hauteur de l'œil d'un homme debout (m) : au-dessus, une construction coupe la vue, et une
/// construction franchissable passe par-dessus les autres ([`TypeConstruction::par_dessus`]).
pub const HAUTEUR_OEIL: f32 = 1.8;

/// Deux constructions `a` et `b` posées sur le même niveau se gênent : leurs emprises se
/// recouvrent, et aucune n'est par-dessus ([`TypeConstruction::par_dessus`]). Une remise en état passe sur une
/// construction que l'on franchit : on comble un cratère au milieu d'une piste ou d'un emplacement.
pub fn genent(a: (&TypeConstruction, &Emprise), b: (&TypeConstruction, &Emprise)) -> bool {
    let passe = |x: &TypeConstruction, y: &TypeConstruction| x.par_dessus() || x.remise.is_some() && y.franchissable;
    !passe(a.0, b.0) && !passe(b.0, a.0) && a.1.recouvre(b.1)
}

/// Emprise au sol d'un élément : un rectangle orienté.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Emprise {
    /// Centre.
    pub centre: Pos,
    /// Direction de la longueur (vecteur unitaire).
    pub axe: [f32; 2],
    /// Demi-longueur, demi-largeur (m).
    pub demi: [f32; 2],
}

impl Emprise {
    /// Emprise d'un élément de `longueur` × `largeur`, centré en `centre`, son axe au cap
    /// `cap` (1/256 de tour depuis l'est, sens direct).
    pub fn new(centre: Pos, cap: u8, longueur: f32, largeur: f32) -> Emprise {
        let a = f32::from(cap) / 256.0 * TAU;
        // libm : même axe au client (Linux, Windows, macOS) et au serveur.
        Emprise { centre, axe: [libm::cosf(a), libm::sinf(a)], demi: [longueur / 2.0, largeur / 2.0] }
    }

    /// Emprise d'un élément du type `t`.
    pub fn de(t: &TypeConstruction, centre: Pos, cap: u8) -> Emprise {
        Emprise::new(centre, cap, t.longueur, t.largeur)
    }

    /// Ses coins, dans l'ordre : avant droit, avant gauche, arrière gauche, arrière droit.
    pub fn coins(&self) -> [Pos; 4] {
        let ([ax, ay], [l, w]) = (self.axe, self.demi);
        [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)].map(|(s, t)| {
            let (x, y) = (s * l, t * w);
            self.centre.offset([x * ax - y * ay, x * ay + y * ax])
        })
    }

    /// Coordonnées de `p` dans le repère de l'élément (le long de l'axe, en travers).
    pub fn repere(&self, p: Pos) -> [f32; 2] {
        let v = self.centre.vector_to(p);
        let [ax, ay] = self.axe;
        [v[0] * ax + v[1] * ay, -v[0] * ay + v[1] * ax]
    }

    /// `p` est dans l'emprise élargie de `marge`.
    pub fn contient(&self, p: Pos, marge: f32) -> bool {
        let r = self.repere(p);
        r[0].abs() <= self.demi[0] + marge && r[1].abs() <= self.demi[1] + marge
    }

    /// Distance de `p` à l'emprise (0 dedans).
    pub fn distance(&self, p: Pos) -> f32 {
        let r = self.repere(p);
        let dx = (r[0].abs() - self.demi[0]).max(0.0);
        let dy = (r[1].abs() - self.demi[1]).max(0.0);
        dx.hypot(dy)
    }

    /// Point du bord le plus proche de `p`, poussé de `ecart` vers l'extérieur : la place
    /// d'où l'on travaille.
    pub fn place(&self, p: Pos, ecart: f32) -> Pos {
        let r = self.repere(p);
        let signe = |v: f32| if v < 0.0 { -1.0 } else { 1.0 };
        let q = if r[0].abs() - self.demi[0] > r[1].abs() - self.demi[1] {
            [signe(r[0]) * (self.demi[0] + ecart), r[1].clamp(-self.demi[1], self.demi[1])]
        } else {
            [r[0].clamp(-self.demi[0], self.demi[0]), signe(r[1]) * (self.demi[1] + ecart)]
        };
        let [ax, ay] = self.axe;
        self.centre.offset([q[0] * ax - q[1] * ay, q[0] * ay + q[1] * ax])
    }

    /// Places de travail tout autour, à `ecart` du bord, environ tous les 1,5 m.
    pub fn places(&self, ecart: f32) -> Vec<Pos> {
        let [ax, ay] = self.axe;
        let monde = |x: f32, y: f32| self.centre.offset([x * ax - y * ay, x * ay + y * ax]);
        let mut v = Vec::new();
        for (k, l) in [(0usize, 1usize), (1, 0)] {
            let n = (2.0 * self.demi[k] / 1.5).ceil().max(1.0) as usize;
            for i in 0..n {
                let t = -self.demi[k] + (i as f32 + 0.5) * 2.0 * self.demi[k] / n as f32;
                for s in [-1.0, 1.0] {
                    let h = s * (self.demi[l] + ecart);
                    v.push(if k == 0 { monde(t, h) } else { monde(h, t) });
                }
            }
        }
        v
    }

    /// Rayon de la projection de l'emprise sur la direction unitaire `n`.
    fn rayon_sur(&self, n: [f32; 2]) -> f32 {
        let [ax, ay] = self.axe;
        self.demi[0] * (ax * n[0] + ay * n[1]).abs() + self.demi[1] * (-ay * n[0] + ax * n[1]).abs()
    }

    /// Les deux emprises se recouvrent au-delà de [`TOLERANCE`] (axes séparateurs).
    pub fn recouvre(&self, o: &Emprise) -> bool {
        let d = self.centre.vector_to(o.centre);
        let axes = [self.axe, [-self.axe[1], self.axe[0]], o.axe, [-o.axe[1], o.axe[0]]];
        axes.iter().all(|&n| (d[0] * n[0] + d[1] * n[1]).abs() < self.rayon_sur(n) + o.rayon_sur(n) - TOLERANCE)
    }

    /// Cases de 2 m que l'emprise touche (au-delà d'un centimètre), triées : (tile, indice).
    pub fn cases(&self) -> Vec<(TileId, usize)> {
        let c = self.centre.local;
        let ex = self.rayon_sur([1.0, 0.0]);
        let ey = self.rayon_sur([0.0, 1.0]);
        let demi_tile = GRID as f32 * CASE / 2.0;
        // Cases comptées depuis le coin sud-ouest de la tile du centre (débordent sur les voisines).
        let g = |v: f32| ((v + demi_tile) / CASE).floor() as i64;
        let (gx0, gx1, gy0, gy1) = (g(c[0] - ex), g(c[0] + ex), g(c[1] - ey), g(c[1] + ey));
        let n = GRID as i64;
        let mut cases = Vec::new();
        for gy in gy0..=gy1 {
            for gx in gx0..=gx1 {
                let centre_case =
                    [-demi_tile + (gx as f32 + 0.5) * CASE - c[0], -demi_tile + (gy as f32 + 0.5) * CASE - c[1]];
                let touche = [self.axe, [-self.axe[1], self.axe[0]]].iter().all(|&a| {
                    let r_case = CASE / 2.0 * (a[0].abs() + a[1].abs());
                    (centre_case[0] * a[0] + centre_case[1] * a[1]).abs() < r_case + self.rayon_sur(a) - 0.01
                }) && centre_case[0].abs() < CASE / 2.0 + ex - 0.01
                    && centre_case[1].abs() < CASE / 2.0 + ey - 0.01;
                if touche {
                    let tile = TileId {
                        ix: self.centre.tile.ix + gx.div_euclid(n) as i32,
                        iy: self.centre.tile.iy + gy.div_euclid(n) as i32,
                    };
                    cases.push((tile, (gy.rem_euclid(n) * n + gx.rem_euclid(n)) as usize));
                }
            }
        }
        cases.sort_unstable();
        cases
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const ICI: Pos = Pos { tile: TileId { ix: 396, iy: 6931 }, local: [0.0, 0.0] };

    #[test]
    fn emprise_et_cases() {
        // Un élément de 1 × 1 m centré au milieu d'une case n'en touche qu'une.
        let e = Emprise::new(ICI.offset([1.0, 1.0]), 0, 1.0, 1.0);
        assert_eq!(e.cases(), vec![(ICI.tile, 250 * GRID + 250)]);
        // Sur un coin de quatre cases, il les touche toutes.
        let e = Emprise::new(ICI, 0, 1.0, 1.0);
        assert_eq!(e.cases().len(), 4);
        // Au bord d'une tile, il déborde sur la voisine.
        let bord = Pos { tile: ICI.tile, local: [499.5, 0.5] };
        let e = Emprise::new(bord, 0, 2.0, 0.5);
        let tiles: BTreeSet<TileId> = e.cases().iter().map(|(t, _)| *t).collect();
        assert_eq!(tiles.len(), 2);
        // Tourné d'un huitième de tour, un conteneur de 12 × 2,4 m touche une bande en diagonale.
        let e = Emprise::new(ICI.offset([1.0, 1.0]), 32, 12.0, 2.4);
        let n = e.cases().len();
        assert!((10..=24).contains(&n), "{n} cases");
        assert!(e.contient(ICI.offset([1.0 + 4.0, 1.0 + 4.0]), 0.0));
        assert!(!e.contient(ICI.offset([1.0 + 4.0, 1.0 - 4.0]), 0.0));
    }

    #[test]
    fn recouvrements_et_places() {
        let a = Emprise::new(ICI, 0, 1.18, 1.18);
        // Accolés : pas de recouvrement ; à moitié : recouvrement.
        assert!(!a.recouvre(&Emprise::new(ICI.offset([1.18, 0.0]), 0, 1.18, 1.18)));
        assert!(a.recouvre(&Emprise::new(ICI.offset([0.6, 0.0]), 0, 1.18, 1.18)));
        // Tourné, en coin : recouvrement ; loin : non.
        assert!(a.recouvre(&Emprise::new(ICI.offset([1.0, 0.5]), 32, 1.18, 1.18)));
        assert!(!a.recouvre(&Emprise::new(ICI.offset([3.0, 0.0]), 32, 1.18, 1.18)));
        // Place de travail : du côté de l'unité, hors de l'emprise.
        let p = a.place(ICI.offset([5.0, 0.2]), 1.2);
        assert!((a.distance(p) - 1.2).abs() < 1e-3);
        assert!(ICI.vector_to(p)[0] > 0.0);
        let p = a.place(ICI.offset([0.1, -0.2]), 1.2);
        assert!((a.distance(p) - 1.2).abs() < 1e-3);
        // Places tout autour d'un conteneur de 12 × 2,4 m : sur les deux longs côtés et les bouts.
        let c = Emprise::new(ICI, 64, 12.0, 2.4);
        let places = c.places(1.2);
        assert_eq!(places.len(), 2 * 8 + 2 * 2);
        assert!(places.iter().all(|p| (c.distance(*p) - 1.2).abs() < 1e-3));
    }
}
