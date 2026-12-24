//! Gravats d'un bâtiment effondré (B-02, P-08) : les cases de 2 m qu'ils couvrent.
//!
//! Ils tombent sur l'emprise du bâtiment et autour, d'une part de sa hauteur
//! ([`ReglesGravats::etalement`](crate::catalogue::ReglesGravats)). Une case que touche un bâtiment
//! voisin reste à lui : dans une rangée de maisons, celle qui s'effondre n'ouvre ni ne ferme rien
//! chez les autres.
//!
//! Le serveur ferme ces cases, le client y dessine les débris : même code, mêmes cases.

use crate::batiment;
use crate::emprise::CASE;
use crate::geo::TileId;
use crate::tile::sections::{Building, GRID};

/// Distance (m) entre un bâtiment et le centre d'une case qu'il touche, au plus : un peu plus que la
/// demi-diagonale d'une case.
const BORD: f32 = 1.5;

/// Cases (tile, `j * 500 + i`) que couvrent les gravats du bâtiment de rang `rang` de la tile `tile`,
/// dont `bats` sont les bâtiments ; croissantes, tiles voisines comprises. `etalement` : en part de
/// la hauteur du bâtiment.
pub fn cases(tile: TileId, bats: &[Building], rang: usize, etalement: f32) -> Vec<(TileId, u32)> {
    let Some((b, [bas, haut])) = bats.get(rang).and_then(|b| Some((b, boite(b)?))) else { return Vec::new() };
    let portee = (etalement * batiment::hauteur(b)).max(BORD);
    // Les seuls qui peuvent réclamer une de ses cases.
    let voisins: Vec<(usize, &Building)> =
        bats.iter().enumerate().filter(|(k, v)| *k != rang && pres(v, [bas, haut], portee + BORD)).collect();
    let indice = |x: f32| ((x + 500.0) / CASE).floor() as i32;
    let centre = |i: i32| (i as f32 + 0.5) * CASE - 500.0;
    let mut v = Vec::new();
    for j in indice(bas[1] - portee)..=indice(haut[1] + portee) {
        for i in indice(bas[0] - portee)..=indice(haut[0] + portee) {
            let p = [centre(i), centre(j)];
            let d = distance(b, p);
            let a_un_autre = || {
                voisins.iter().any(|(k, v)| {
                    let e = distance(v, p);
                    e <= BORD && (e, *k) < (d, rang)
                })
            };
            if d <= portee && !a_un_autre() {
                v.push(case(tile, i, j));
            }
        }
    }
    v.sort_unstable();
    v
}

/// La case (`i`, `j`) comptée depuis le coin sud-ouest de `tile`, dans la tile où elle tombe.
pub(crate) fn case(tile: TileId, i: i32, j: i32) -> (TileId, u32) {
    let g = GRID as i32;
    let t = TileId { ix: tile.ix.wrapping_add(i.div_euclid(g)), iy: tile.iy.wrapping_add(j.div_euclid(g)) };
    (t, (j.rem_euclid(g) * g + i.rem_euclid(g)) as u32)
}

/// Coins sud-ouest et nord-est de l'emprise d'un bâtiment ; `None` : sans emprise.
fn boite(b: &Building) -> Option<[[f32; 2]; 2]> {
    let mut points = b.polygons.iter().filter_map(|p| p.first()).flatten();
    let p = *points.next()?;
    Some(points.fold([p, p], |[a, c], q| [[a[0].min(q[0]), a[1].min(q[1])], [c[0].max(q[0]), c[1].max(q[1])]]))
}

/// La boîte du bâtiment `v` est à moins de `d` m de la boîte [`bas`, `haut`], sur chaque axe.
fn pres(v: &Building, [bas, haut]: [[f32; 2]; 2], d: f32) -> bool {
    boite(v).is_some_and(|[b, h]| (0..2).all(|k| b[k] - d <= haut[k] && h[k] + d >= bas[k]))
}

/// Distance (m) du point `p` à l'emprise d'un bâtiment ; 0 dedans, pas dans une cour.
fn distance(b: &Building, p: [f32; 2]) -> f32 {
    let mut d = f32::INFINITY;
    for poly in &b.polygons {
        let mut dedans = false;
        for anneau in poly {
            for (k, a) in anneau.iter().enumerate() {
                let c = anneau[(k + 1) % anneau.len()];
                if (a[1] > p[1]) != (c[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (c[1] - a[1]) * (c[0] - a[0]) {
                    dedans = !dedans;
                }
                d = d.min(au_segment(p, *a, c));
            }
        }
        if dedans {
            return 0.0;
        }
    }
    d
}

/// Distance (m) du point `p` au segment `a`-`c`.
fn au_segment(p: [f32; 2], a: [f32; 2], c: [f32; 2]) -> f32 {
    let (u, v) = ([c[0] - a[0], c[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let l2 = u[0] * u[0] + u[1] * u[1];
    let s = if l2 > 0.0 { ((u[0] * v[0] + u[1] * v[1]) / l2).clamp(0.0, 1.0) } else { 0.0 };
    let e = [v[0] - s * u[0], v[1] - s * u[1]];
    // `sqrt` est exact partout ; `hypot` dépend de la bibliothèque mathématique du système.
    (e[0] * e[0] + e[1] * e[1]).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const T: TileId = TileId { ix: 146, iy: 6837 };

    /// Une maison de 6,5 m de haut sur l'emprise `[x0, x1] × [y0, y1]`.
    fn maison([x0, x1]: [f32; 2], [y0, y1]: [f32; 2]) -> Building {
        Building {
            id: 1,
            nature: 0,
            usage1: 0,
            usage2: 0,
            light: false,
            height_dm: Some(65),
            floors: None,
            dwellings: None,
            roof_dm: None,
            materials: None,
            door: None,
            polygons: vec![vec![vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]]],
        }
    }

    /// Les cases dont les coins sud-ouest sont à `x`, `y` (m) dans la tile.
    fn k(x: i32, y: i32) -> u32 {
        ((y + 500) / 2 * GRID as i32 + (x + 500) / 2) as u32
    }

    #[test]
    fn emprise_et_son_tour() {
        let b = [maison([0.0, 10.0], [0.0, 8.0])];
        // 0,3 × 6,5 m : 1,95 m autour, soit une case de plus de chaque côté ; les cases des coins
        // aussi, dont le centre est à √2 m.
        let v = cases(T, &b, 0, 0.3);
        assert_eq!(v.len(), 7 * 6);
        assert!(v.contains(&(T, k(-2, -2))) && v.contains(&(T, k(10, 8))) && !v.contains(&(T, k(12, 0))));
        assert!(v.is_sorted());
        // Sans étalement, les cases que le bâtiment peut toucher, quand même.
        assert_eq!(cases(T, &b, 0, 0.0).len(), 7 * 6);
        // Deux fois plus : 3,9 m, deux cases, sauf celles des coins (4,2 m).
        assert_eq!(cases(T, &b, 0, 0.6).len(), 9 * 8 - 4);
        assert!(cases(T, &b, 1, 0.3).is_empty());
        assert!(cases(T, &[Building { polygons: vec![], ..b[0].clone() }], 0, 0.3).is_empty());
    }

    #[test]
    fn les_voisins_gardent_leurs_cases() {
        // Trois maisons mitoyennes : celle du milieu ne déborde que devant et derrière.
        let b = [maison([-10.0, 0.0], [0.0, 8.0]), maison([0.0, 10.0], [0.0, 8.0]), maison([10.0, 20.0], [0.0, 8.0])];
        let milieu = cases(T, &b, 1, 0.3);
        assert!(!milieu.contains(&(T, k(-2, 4))) && !milieu.contains(&(T, k(10, 4))));
        assert!(milieu.contains(&(T, k(0, 4))) && milieu.contains(&(T, k(4, -2))) && milieu.contains(&(T, k(4, 8))));
        // Aucune case à deux d'entre elles ; toutes celles de la rangée à l'une.
        let toutes: Vec<_> = (0..3).flat_map(|r| cases(T, &b, r, 0.3)).collect();
        let uniques: BTreeSet<_> = toutes.iter().copied().collect();
        assert_eq!(toutes.len(), uniques.len());
        assert_eq!(uniques.len(), 17 * 6);
    }

    #[test]
    fn la_cour_et_la_tile_voisine() {
        // Une cour de 12 m : ses cases à plus de 1,95 m des murs restent libres.
        let mut b = maison([0.0, 24.0], [0.0, 24.0]);
        b.polygons[0].push(vec![[6.0, 6.0], [6.0, 18.0], [18.0, 18.0], [18.0, 6.0]]);
        let v = cases(T, &[b], 0, 0.3);
        assert!(v.contains(&(T, k(6, 10))) && !v.contains(&(T, k(8, 10))) && !v.contains(&(T, k(12, 12))));
        // Contre le bord est de la tile : le débord tombe dans la voisine.
        let v = cases(T, &[maison([490.0, 500.0], [0.0, 8.0])], 0, 0.3);
        let est = TileId { ix: T.ix + 1, iy: T.iy };
        assert_eq!(v.iter().filter(|c| c.0 == est).count(), 6);
        assert!(v.contains(&(est, (250 * GRID) as u32)));
    }
}
