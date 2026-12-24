//! Cratères des explosions au sol (B-05) : leur forme, les cases de 2 m qu'ils couvrent, ce qu'ils
//! gênent.
//!
//! Le relief creusé n'est ni stocké ni transmis : la **recette** suffit, le centre et le rayon de
//! chaque cratère. Le serveur en tire ce qui ne roule plus et ne se bâtit plus, le client le trou qu'il
//! dessine : même code, mêmes cratères. Combler, c'est retirer une ligne de la liste.
//!
//! Analogie : une surcouche sur une image en lecture seule ; la tile publiée ne change jamais.

use crate::catalogue::{ReglesCrateres, TypeConstruction};
use crate::emprise::{CASE, Emprise};
use crate::geo::{Pos, TileId};
use crate::gravats::case;

/// Dénivelé (m) que laisse un cratère de rayon `rayon` (m) à `d` m de son centre : une cuvette, un
/// bourrelet de terre rejetée qui redescend jusqu'à [`portee`], puis plus rien.
pub fn denivele(r: &ReglesCrateres, rayon: f32, d: f32) -> f32 {
    let (fond, levre) = (r.profondeur * rayon, r.levre * rayon);
    if d < rayon {
        let x = d / rayon;
        (fond + levre) * x * x - fond
    } else {
        let reste = ((portee(r, rayon) - d) / (portee(r, rayon) - rayon)).max(0.0);
        levre * reste * reste
    }
}

/// Distance (m) au centre d'un cratère de rayon `rayon` au-delà de laquelle le sol est intact.
pub fn portee(r: &ReglesCrateres, rayon: f32) -> f32 {
    r.etendue * rayon
}

/// Cases (tile, `j * 500 + i`) dont le centre est dans le cratère, et celle du sien ; croissantes.
pub fn cases(centre: Pos, rayon: f32) -> Vec<(TileId, u32)> {
    let c = centre.normalized();
    let indice = |x: f32| ((x + 500.0) / CASE).floor() as i32;
    let milieu = |i: i32| (i as f32 + 0.5) * CASE - 500.0;
    let [x, y] = c.local;
    let mut v = Vec::new();
    for j in indice(y - rayon)..=indice(y + rayon) {
        for i in indice(x - rayon)..=indice(x + rayon) {
            let d = [milieu(i) - x, milieu(j) - y];
            let dedans = d[0] * d[0] + d[1] * d[1] <= rayon * rayon;
            if dedans || (i, j) == (indice(x), indice(y)) {
                v.push(case(c.tile, i, j));
            }
        }
    }
    v.sort_unstable();
    v
}

/// Un cratère empêche-t-il de bâtir un élément du type `t` sur l'emprise `e` ? On ne pose rien sur un
/// trou, sauf de quoi remettre le sol en état et ce qui se tend par-dessus.
pub fn gene(t: &TypeConstruction, e: &Emprise, centre: Pos, rayon: f32) -> bool {
    t.remise.is_none() && !t.par_dessus() && e.distance(centre) < rayon
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::sections::GRID;

    const T: TileId = TileId { ix: 146, iy: 6837 };
    const REGLES: ReglesCrateres = ReglesCrateres { profondeur: 0.5, levre: 0.1, etendue: 1.5, bande: 15.0 };

    #[test]
    fn une_cuvette_et_son_bourrelet() {
        let z = |d| denivele(&REGLES, 4.0, d);
        assert_eq!(z(0.0), -2.0, "le fond");
        assert!((z(4.0) - 0.4).abs() < 1e-6, "la lèvre");
        assert!((z(3.999) - z(4.0)).abs() < 0.01, "sans marche");
        assert!(z(5.0) > 0.0 && z(5.0) < z(4.0));
        assert_eq!((z(6.0), z(50.0)), (0.0, 0.0));
        // De plus en plus haut jusqu'à la lèvre.
        assert!((0..40).map(|k| k as f32 / 10.0).is_sorted_by(|a, b| z(*a) < z(*b)));
    }

    #[test]
    fn cases_d_un_petit_et_d_un_grand_cratere() {
        // Au milieu d'une case : elle seule sous 2 m, puis ses quatre voisines.
        let p = Pos { tile: T, local: [1.0, 1.0] };
        let k = |i: usize, j: usize| (T, (j * GRID + i) as u32);
        assert_eq!(cases(p, 1.7), [k(250, 250)]);
        assert_eq!(cases(p, 2.0), [k(250, 249), k(249, 250), k(250, 250), k(251, 250), k(250, 251)]);
        // Au coin de quatre cases : aucun centre à moins de 1,2 m, la sienne compte quand même.
        assert_eq!(cases(Pos { tile: T, local: [0.0, 0.0] }, 1.2), [k(250, 250)]);
        assert_eq!(cases(Pos { tile: T, local: [0.0, 0.0] }, 1.5).len(), 4);
    }

    #[test]
    fn un_cratere_a_cheval_sur_deux_tiles() {
        let v = cases(Pos { tile: T, local: [499.9, 1.0] }, 3.7);
        assert!(v.is_sorted());
        let est = TileId { ix: T.ix + 1, ..T };
        assert_eq!(v.iter().map(|c| c.0).collect::<std::collections::BTreeSet<_>>(), [T, est].into());
        // Une position au-delà du bord désigne le même cratère.
        assert_eq!(cases(Pos { tile: est, local: [-500.1, 1.0] }, 3.7), v);
    }
}
