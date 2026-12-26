//! **Fumée au sol** (A-06) : ce qu'un incendie laisse voir à qui se trouve sous son vent.
//!
//! La loi est celle des études de dispersion, le **panache gaussien** : la fumée part de chaque maille
//! en feu ([`crate::tempete`]), file avec le vent et s'étale en s'éloignant, en largeur comme en
//! hauteur ; un vent plus fort la dilue. Par temps calme, elle s'étale en rond autour du feu.
//! L'opacité de tous les foyers s'ajoute ; on voit jusqu'à la distance où elle éteint tout contraste
//! (Koschmieder).
//!
//! Le serveur en tire la vue de chacun et ce qu'on respire, le client le montre : une seule loi,
//! chacun depuis les cases en feu qu'il connaît.

use std::collections::BTreeMap;
use std::f32::consts::PI;

use crate::geo::{Pos, TILE_SIZE, TileId};
use crate::tempete::{CASE, Comptes, MAILLE, MAILLES, milieu};

/// Distance au-delà de laquelle la fumée d'un foyer ne compte plus, en tiles.
const PORTEE: i32 = 5;
/// Opacité qui éteint le contraste d'une silhouette sur le ciel.
const OPACITE_VUE: f32 = 3.9;
/// Vent (m/s) sous lequel la fumée hésite, et s'étale autour du feu.
const VENT_CALME: f32 = 1.0;
/// Épaisseur de la couche de fumée au-dessus des flammes (m).
const EPAISSEUR: f32 = 10.0;
/// Étalement par mètre parcouru, en largeur et en hauteur (air ni stable ni instable : à vérifier).
const ETALEMENT: [f32; 2] = [0.1, 0.06];
/// Visibilité (m) au-delà de laquelle une fumée ne gêne personne : la tile n'a pas de voile.
pub const LIMITE: f32 = 3000.0;

/// Visibilité (m) que laisse la fumée au centre de chaque maille d'une tile, infinie là où il n'y en
/// a pas.
pub type Voile = [f32; MAILLES * MAILLES];

/// Un foyer : son centre, vu du centre de la tile (m), son côté (m), ce qu'il émet (m²/s).
struct Source {
    centre: [f32; 2],
    cote: f32,
    debit: f32,
}

impl Source {
    /// Opacité par mètre qu'il donne en `p` (m, du centre de la tile), par ce vent.
    fn opacite(&self, p: [f32; 2], vent: [f32; 2]) -> f32 {
        let d = [p[0] - self.centre[0], p[1] - self.centre[1]];
        let force = vent[0].hypot(vent[1]);
        let porte = (force / VENT_CALME).min(1.0);
        let demi = self.cote / 2.0;
        let mut x = 0.0;
        if porte > 0.0 {
            // Le long du vent, puis en travers ; dans le foyer, seul ce qui brûle au vent du point compte.
            let (long, travers) =
                ((d[0] * vent[0] + d[1] * vent[1]) / force, (d[1] * vent[0] - d[0] * vent[1]) / force);
            let (part, loin) = (((long + demi) / self.cote).clamp(0.0, 1.0), long.max(0.0));
            let (large, haut) = (0.3 * self.cote + ETALEMENT[0] * loin, EPAISSEUR + ETALEMENT[1] * loin);
            let ecart = travers / large;
            x += porte * part * (-ecart * ecart / 2.0).exp() / (PI * force.max(VENT_CALME) * large * haut);
        }
        if porte < 1.0 {
            let loin = (d[0].hypot(d[1]) - demi).max(0.0);
            x += (1.0 - porte) / (2.0 * PI * VENT_CALME * (demi + loin) * (EPAISSEUR + ETALEMENT[1] * loin));
        }
        self.debit * x
    }
}

/// Voile de fumée de la tile `t` par ce vent (m/s, est puis nord), depuis les cases en feu de chaque
/// maille ; `emission` : surface d'extinction (m²) que donne chaque seconde un mètre carré en feu.
/// `None` : aucune fumée qui gêne.
pub fn voile(emission: f32, feux: &BTreeMap<TileId, Comptes>, t: TileId, vent: [f32; 2]) -> Option<Voile> {
    let mut sources = Vec::new();
    for dy in -PORTEE..=PORTEE {
        for dx in -PORTEE..=PORTEE {
            let Some(c) = feux.get(&TileId { ix: t.ix + dx, iy: t.iy + dy }) else { continue };
            let tile = [dx as f32 * TILE_SIZE, dy as f32 * TILE_SIZE];
            let mailles = c.iter().enumerate().filter(|(_, n)| **n > 0).map(|(m, n)| {
                let l = milieu(m);
                Source { centre: [tile[0] + l[0], tile[1] + l[1]], cote: MAILLE, debit: emission * *n as f32 * CASE }
            });
            if dx.abs().max(dy.abs()) <= 1 {
                sources.extend(mailles);
                continue;
            }
            // De loin, une tile en feu est un seul foyer.
            let (mut somme, mut nombre) = (Source { centre: [0.0; 2], cote: 0.0, debit: 0.0 }, 0.0f32);
            for s in mailles {
                somme.centre = [0, 1].map(|k| somme.centre[k] + s.centre[k] * s.debit);
                somme.debit += s.debit;
                nombre += 1.0;
            }
            if somme.debit > 0.0 {
                let centre = somme.centre.map(|x| x / somme.debit);
                sources.push(Source { centre, cote: MAILLE * nombre.sqrt(), ..somme });
            }
        }
    }
    if sources.is_empty() {
        return None;
    }
    let v: Voile = std::array::from_fn(|m| {
        let opacite: f32 = sources.iter().map(|s| s.opacite(milieu(m), vent)).sum();
        if opacite > 0.0 { OPACITE_VUE / opacite } else { f32::INFINITY }
    });
    v.iter().any(|&x| x < LIMITE).then_some(v)
}

/// Maille de sa tile où se trouve `p` : l'indice d'un [`Voile`].
pub fn maille(p: Pos) -> usize {
    let n = |x: f32| (((x + TILE_SIZE / 2.0) / MAILLE) as usize).min(MAILLES - 1);
    let p = p.normalized();
    n(p.local[1]) * MAILLES + n(p.local[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICI: TileId = TileId { ix: 146, iy: 6837 };
    const EMISSION: f32 = 0.025;

    /// Une maille entièrement en feu, à l'ouest de la tile, sur la deuxième ligne.
    fn feu() -> BTreeMap<TileId, Comptes> {
        let mut c = Comptes::default();
        c[MAILLES] = 15_000;
        BTreeMap::from([(ICI, c)])
    }

    #[test]
    fn la_fumee_suit_le_vent() {
        let v = voile(EMISSION, &feu(), ICI, [5.0, 0.0]).unwrap();
        // Dans le feu on n'y voit rien ; sous le vent, de mieux en mieux.
        let ligne = &v[MAILLES..2 * MAILLES];
        assert!(ligne.is_sorted() && ligne[0] < 100.0 && ligne[3] < 400.0, "{ligne:?}");
        // De côté, presque rien ; au vent, rien.
        assert!(v[3 * MAILLES + 1] > 1000.0, "{v:?}");
        let est = voile(EMISSION, &feu(), ICI, [-5.0, 0.0]).unwrap();
        assert_eq!(est[MAILLES + 1], f32::INFINITY, "au vent du feu");
        // Un vent plus fort dilue ; plus rien ne brûle, plus de fumée.
        let fort = voile(EMISSION, &feu(), ICI, [15.0, 0.0]).unwrap();
        assert!(fort[MAILLES + 2] > 2.0 * v[MAILLES + 2]);
        assert_eq!(voile(EMISSION, &BTreeMap::new(), ICI, [5.0, 0.0]), None);
    }

    #[test]
    fn elle_passe_aux_tiles_voisines() {
        let a = |dx, vent| voile(EMISSION, &feu(), TileId { ix: ICI.ix + dx, iy: ICI.iy }, vent);
        // D'une tile à la suivante, sans saut : la fin de l'une, le début de l'autre.
        let (v, w) = (a(0, [5.0, 0.0]).unwrap(), a(1, [5.0, 0.0]).unwrap());
        assert!(w[MAILLES] > v[2 * MAILLES - 1] && w[MAILLES] < 2.0 * v[2 * MAILLES - 1], "{v:?} {w:?}");
        // Plus loin, la tile en feu ne compte que pour un foyer : la même chose ou presque.
        let (x, y) = (a(1, [5.0, 0.0]).unwrap()[2 * MAILLES - 1], a(2, [5.0, 0.0]).unwrap()[MAILLES]);
        assert!(y > x && y < 1.6 * x, "{x} {y}");
        assert_eq!(a(-2, [5.0, 0.0]), None, "au vent");
        assert_eq!(a(6, [5.0, 0.0]), None, "trop loin");
    }

    #[test]
    fn par_temps_calme_elle_reste_autour() {
        let v = voile(EMISSION, &feu(), ICI, [0.0, 0.0]).unwrap();
        assert!((v[0] - v[2 * MAILLES]).abs() < 1.0, "autant d'un côté que de l'autre : {v:?}");
        assert!(v[0] < 200.0 && v[0] < v[MAILLES + 3], "{v:?}");
        // Du calme à la brise, sans saut.
        let [a, b] = [0.99, 1.01].map(|u| voile(EMISSION, &feu(), ICI, [u, 0.0]).unwrap()[MAILLES + 1]);
        assert!((a / b - 1.0).abs() < 0.1, "{a} {b}");
    }

    #[test]
    fn la_maille_d_un_point() {
        let a = |x, y| maille(Pos { tile: ICI, local: [x, y] });
        assert_eq!((a(-499.0, -499.0), a(499.0, -499.0), a(-499.0, 499.0)), (0, 3, 12));
        for m in 0..MAILLES * MAILLES {
            let [x, y] = milieu(m);
            assert_eq!(a(x, y), m);
        }
    }
}
