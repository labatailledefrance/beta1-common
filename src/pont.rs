//! Ponts du génie (A-08, B-05, CONSTRUCTIONS.md, franchissement) : où un élément tient, et ce qui le suit.
//!
//! Un **pont d'assaut** repose sur la terre par ses deux bouts, et enjambe ce qu'il y a entre eux. Un **pont
//! flottant** se bâtit module après module : le premier touche la berge, chacun des autres celui d'avant. Le serveur
//! en juge la pose et l'ordre des travaux ; le client, le fantôme. Même code des deux côtés : même réponse.

use crate::catalogue::PontDuGenie;
use crate::emprise::{CASE, Emprise};
use crate::geo::{Pos, TileId};
use crate::tile::sections::GRID;

/// Jeu admis entre deux modules bout à bout (m).
const JEU: f32 = 0.5;
/// Cosinus de l'angle au plus entre deux modules bout à bout : moins d'un cran de cap (1/256 de tour).
const ALIGNES: f32 = 0.9998;

/// Ce qu'il y a sous une case de 2 m d'un pont du génie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dessous {
    /// De la terre où l'on marche.
    Terre,
    /// De l'eau douce ([`crate::tile::passage::eau_douce`]).
    Eau,
    /// Rien qui porte un pont : bâtiment, mer, hors des terres, tile inconnue.
    Rien,
}

/// Un élément du pont `p` tient-il sur l'emprise `e` ? `dessous` : ce qu'il y a sous une case.
pub fn tient(p: PontDuGenie, e: &Emprise, dessous: impl Fn(TileId, usize) -> Dessous) -> bool {
    let mut eau = false;
    for (t, k) in e.cases() {
        match dessous(t, k) {
            Dessous::Rien => return false,
            Dessous::Eau if p == PontDuGenie::Assaut && au_bout(e, t, k) => return false,
            Dessous::Eau => eau = true,
            Dessous::Terre => {}
        }
    }
    eau || p == PontDuGenie::Assaut
}

/// L'élément posé sur `e` touche-t-il la berge ?
pub fn a_la_berge(e: &Emprise, dessous: impl Fn(TileId, usize) -> Dessous) -> bool {
    e.cases().into_iter().any(|(t, k)| dessous(t, k) == Dessous::Terre)
}

/// Les modules posés sur `a` et sur `b` sont bout à bout : on passe de l'un à l'autre.
pub fn se_suivent(a: &Emprise, b: &Emprise) -> bool {
    let [long, travers] = a.repere(b.centre).map(f32::abs);
    let alignes = (a.axe[0] * b.axe[0] + a.axe[1] * b.axe[1]).abs() > ALIGNES;
    alignes && (long - a.demi[0] - b.demi[0]).abs() < JEU && travers < JEU
}

/// Le centre de la case `k` de la tile `t` est à moins d'une case d'un bout de l'emprise.
fn au_bout(e: &Emprise, t: TileId, k: usize) -> bool {
    let centre = |x: usize| (x as f32 + 0.5) * CASE - GRID as f32 * CASE / 2.0;
    let [long, _] = e.repere(Pos { tile: t, local: [centre(k % GRID), centre(k / GRID)] });
    long.abs() > e.demi[0] - CASE
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICI: Pos = Pos { tile: TileId { ix: 146, iy: 6837 }, local: [0.0, 0.0] };

    /// Une rivière du nord au sud, de `x` à `x + largeur` m, dans la tile.
    fn riviere(x: f32, largeur: f32) -> impl Fn(TileId, usize) -> Dessous + Copy {
        move |t, k| {
            let c = ((k % GRID) as f32 + 0.5) * CASE - 500.0;
            if t != ICI.tile {
                Dessous::Rien
            } else if c > x && c < x + largeur {
                Dessous::Eau
            } else {
                Dessous::Terre
            }
        }
    }

    #[test]
    fn un_pont_d_assaut_a_les_deux_bouts_au_sec() {
        let e = Emprise::new(ICI, 0, 26.0, 4.0);
        let tient = |x, largeur| tient(PontDuGenie::Assaut, &e, riviere(x, largeur));
        assert!(tient(-10.0, 20.0), "vingt mètres d'eau au milieu");
        assert!(tient(200.0, 20.0), "ou aucune : un cratère, un fossé");
        assert!(!tient(-10.0, 30.0) && !tient(-20.0, 20.0), "un bout dans l'eau");
        let bord = Emprise::new(ICI.offset([495.0, 0.0]), 0, 26.0, 4.0);
        assert!(!super::tient(PontDuGenie::Assaut, &bord, riviere(0.0, 10.0)), "tile inconnue");
    }

    #[test]
    fn un_pont_flottant_va_de_la_berge_a_l_autre() {
        let module = |x: f32| Emprise::new(ICI.offset([x, 0.0]), 0, 10.0, 10.0);
        let eau = riviere(0.0, 60.0);
        let flotte = |x| tient(PontDuGenie::Flottant, &module(x), eau);
        assert!(flotte(3.0) && flotte(30.0));
        assert!(!flotte(-20.0), "à sec, il ne flotte pas");
        assert!(a_la_berge(&module(3.0), eau) && !a_la_berge(&module(30.0), eau));
        // Bout à bout, au même cap ou tourné d'un demi-tour ; ni de côté, ni de travers, ni trop loin.
        let a = module(3.0);
        let b = |x: f32, y: f32, cap: u8| Emprise::new(ICI.offset([x, y]), cap, 10.0, 10.0);
        assert!(se_suivent(&a, &b(13.0, 0.0, 0)) && se_suivent(&a, &b(-7.0, 0.2, 128)));
        assert!(!se_suivent(&a, &b(3.0, 10.0, 0)) && !se_suivent(&a, &b(13.0, 0.0, 2)));
        assert!(!se_suivent(&a, &b(14.0, 0.0, 0)) && !se_suivent(&a, &a));
    }
}
