//! Cases de 2 m que couvrent les routes et les voies ferrées au sol (B-04, C-09) : là où aucun arbre
//! ne pousse, et ce que le client peint sous ses rubans. Un pont, un tunnel ou un tronçon fictif n'en
//! couvre aucune.

use crate::emprise::CASE;
use crate::tile::sections::{GRID, Network, Railway, Road};

/// Marge (m) ajoutée à la demi-largeur d'une route : une case compte dès que la route la frôle, sinon
/// un sentier de 1,5 m disparaîtrait.
const MARGE: f32 = 0.5;

/// Largeur (m) d'une route : celle de la BD TOPO, sinon selon sa nature.
pub fn largeur(r: &Road) -> f32 {
    if r.width_dm > 0 {
        return (r.width_dm as f32 / 10.0).max(1.5);
    }
    match r.nature {
        0 | 1 => 10.0,
        5 | 6 => 3.0,
        7 => 1.5,
        _ => 5.0,
    }
}

/// Appelle `f` sur les cases (`j * 500 + i`) que couvre une route au sol ; plusieurs fois sur celles que
/// deux de ses segments touchent.
pub fn sous_route(r: &Road, f: impl FnMut(usize)) {
    if r.level == 0 && !r.fictive {
        trait_epais(&r.points, largeur(r) / 2.0 + MARGE, f);
    }
}

/// Appelle `f` sur les cases que couvre une voie ferrée au sol : 3 m, et 4,5 m de plus par voie.
pub fn sous_voie_ferree(v: &Railway, f: impl FnMut(usize)) {
    if v.level == 0 {
        trait_epais(&v.points, (3.0 + 4.5 * f32::from(v.tracks.max(1) - 1)) / 2.0, f);
    }
}

/// Cases d'une tile (`j * 500 + i`) qu'une route ou une voie ferrée au sol couvre.
pub fn couvertes(reseau: &Network) -> Vec<bool> {
    let mut v = vec![false; GRID * GRID];
    for r in &reseau.railways {
        sous_voie_ferree(r, |k| v[k] = true);
    }
    for r in &reseau.roads {
        sous_route(r, |k| v[k] = true);
    }
    v
}

/// Appelle `f` sur les cases dont le centre est à moins de `demi` m de la ligne `points`.
fn trait_epais(points: &[[f32; 3]], demi: f32, mut f: impl FnMut(usize)) {
    let centre = |k: usize| k as f32 * CASE - 500.0 + 1.0;
    // Cases d'un intervalle (m), bornées à la tile.
    let cases = |a: f32, b: f32| {
        let bas = ((a + 500.0) / CASE).floor().clamp(0.0, GRID as f32) as usize;
        let haut = ((b + 500.0) / CASE).ceil().clamp(0.0, GRID as f32) as usize;
        bas..haut
    };
    for s in points.windows(2) {
        let ([px, py, _], [qx, qy, _]) = (s[0], s[1]);
        let (dx, dy) = (qx - px, qy - py);
        let l2 = (dx * dx + dy * dy).max(1e-6);
        for j in cases(py.min(qy) - demi, py.max(qy) + demi) {
            for i in cases(px.min(qx) - demi, px.max(qx) + demi) {
                let (cx, cy) = (centre(i), centre(j));
                let t = (((cx - px) * dx + (cy - py) * dy) / l2).clamp(0.0, 1.0);
                let (ex, ey) = (cx - px - t * dx, cy - py - t * dy);
                if ex * ex + ey * ey <= demi * demi {
                    f(j * GRID + i);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(x: f32, y: f32) -> usize {
        let c = |v: f32| ((v + 500.0) / CASE) as usize;
        c(y) * GRID + c(x)
    }

    fn route(nature: u8, width_dm: u32, level: i8, y: f32) -> Road {
        Road { nature, width_dm, level, points: vec![[-200.0, y, 0.0], [200.0, y, 0.0]], ..Road::default() }
    }

    #[test]
    fn une_route_couvre_sa_chaussee() {
        let ferree = Railway {
            id: 1,
            rank: 0,
            nature: 0,
            level: 0,
            electrified: false,
            tracks: 2,
            offset_dm: 0,
            points: vec![[0.0, 100.0, 0.0], [0.0, 700.0, 0.0]],
        };
        let fictive = Road { fictive: true, ..route(2, 60, 0, -300.0) };
        let reseau = Network {
            roads: vec![route(2, 60, 0, -100.0), route(7, 0, 0, -200.0), route(2, 60, 1, -150.0), fictive],
            railways: vec![ferree],
        };
        let v = couvertes(&reseau);
        let sur = |x, y| v[case(x, y)];
        // Une route de 6 m : 3 m de part et d'autre, pas au-delà.
        assert!(sur(0.0, -100.0) && sur(0.0, -102.5) && !sur(0.0, -106.0) && !sur(210.0, -100.0));
        // Un sentier reste d'un seul tenant ; ni pont ni tronçon fictif.
        assert!((-199..199).all(|x| sur(x as f32, -200.0) || sur(x as f32, -201.0)));
        assert!(!sur(0.0, -150.0) && !sur(0.0, -300.0));
        // Deux voies ferrées, jusqu'au bord de la tile.
        assert!(sur(3.0, 300.0) && !sur(5.0, 300.0) && sur(1.0, 499.0));
    }
}
