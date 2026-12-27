//! Pistes sommaires (CONSTRUCTIONS.md, B-07) : des tronçons de terre compactée, bâtis bout à bout sur un même axe,
//! font une piste.
//!
//! Le serveur et le client les assemblent avec ce même code, d'après les seuls tronçons bâtis : un tronçon démonté au
//! milieu en fait deux, un tronçon de plus en réunit deux. Une piste sommaire porte le numéro de son plus ancien
//! tronçon ([`Rang::Sommaire`]).

use super::{LONGUEUR_MIN, Piste, Rang, RefPiste};
use crate::emprise::Emprise;
use crate::geo::Pos;

/// Écart (m) au raccord exact de deux tronçons qui se suivent.
const RACCORD: f32 = 0.5;
/// Sinus de l'angle entre les axes de deux tronçons qui se suivent, au plus : un cap ne s'écarte pas d'un cran.
const PARALLELE: f32 = 0.01;
/// Une piste sommaire se cherche à moins de cela d'un point (m), distance à son axe.
const RAYON: f32 = 1_500.0;
/// Écart (m) entre deux points où l'on mesure le relief sous un tronçon.
const PAS: f32 = 10.0;

/// Un tronçon bâti.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Troncon {
    /// Numéro de la construction.
    pub numero: u32,
    /// Son emprise, dont la longueur est dans l'axe de la piste.
    pub emprise: Emprise,
}

impl Troncon {
    /// `o` le prolonge, à un bout ou à l'autre.
    fn touche(&self, o: &Troncon) -> bool {
        let (a, b) = (&self.emprise, &o.emprise);
        let [long, travers] = a.repere(b.centre);
        a.demi == b.demi
            && (a.axe[0] * b.axe[1] - a.axe[1] * b.axe[0]).abs() < PARALLELE
            && travers.abs() < RACCORD
            && (long.abs() - 2.0 * a.demi[0]).abs() < RACCORD
    }
}

/// Une piste sommaire.
#[derive(Debug, Clone, PartialEq)]
pub struct Sommaire {
    /// Ce qui la désigne.
    pub reference: RefPiste,
    /// Elle-même, dans le repère de la tile de sa référence.
    pub piste: Piste,
    /// Ses tronçons, numéros croissants.
    pub troncons: Vec<u32>,
}

/// Les pistes que font ces tronçons bâtis, par numéro croissant : ceux qui se touchent, tant qu'ils dépassent
/// [`LONGUEUR_MIN`] ensemble.
pub fn assembler(mut troncons: Vec<Troncon>) -> Vec<Sommaire> {
    troncons.sort_unstable_by_key(|t| t.numero);
    let mut pistes = Vec::new();
    while !troncons.is_empty() {
        let mut suite = vec![troncons.remove(0)];
        let mut k = 0;
        while let Some(&t) = suite.get(k) {
            let (touchent, autres): (Vec<Troncon>, Vec<Troncon>) = troncons.into_iter().partition(|o| t.touche(o));
            suite.extend(touchent);
            troncons = autres;
            k += 1;
        }
        pistes.extend(d_un_tenant(&suite));
    }
    pistes
}

/// La piste de tronçons d'un seul tenant, le plus ancien en tête.
fn d_un_tenant(suite: &[Troncon]) -> Option<Sommaire> {
    let premier = suite.first()?;
    let (e, tile) = (premier.emprise, premier.emprise.centre.tile);
    let mut bouts = [0.0_f32; 2];
    for t in suite {
        let s = e.repere(t.emprise.centre)[0];
        bouts = [bouts[0].min(s), bouts[1].max(s)];
    }
    let (longueur, milieu) = (bouts[1] - bouts[0] + 2.0 * e.demi[0], (bouts[0] + bouts[1]) / 2.0);
    let centre = [e.centre.local[0] + e.axe[0] * milieu, e.centre.local[1] + e.axe[1] * milieu];
    let mut troncons: Vec<u32> = suite.iter().map(|t| t.numero).collect();
    troncons.sort_unstable();
    (longueur > LONGUEUR_MIN).then_some(Sommaire {
        reference: RefPiste { tile, rang: Rang::Sommaire(premier.numero) },
        piste: Piste { centre, axe: e.axe, longueur, largeur: 2.0 * e.demi[1] },
        troncons,
    })
}

/// Celles qui passent près de `p` : où chercher, avec les pistes en dur des tiles d'autour, celle où l'on se pose ou
/// se rattache.
pub fn autour(pistes: &[Sommaire], p: Pos) -> impl Iterator<Item = (RefPiste, Piste)> {
    let proches = pistes.iter().filter(move |x| x.piste.distance(x.reference.tile, p) <= RAYON);
    proches.map(|x| (x.reference, x.piste))
}

/// Dénivelé (m) du relief sous l'emprise `e` ; `None` si `altitude` ne le connaît pas partout.
pub fn denivele(e: &Emprise, altitude: impl Fn(Pos) -> Option<f32>) -> Option<f32> {
    let [nx, ny] = e.demi.map(|d| (2.0 * d / PAS).ceil().max(1.0) as usize);
    let mut bornes = [f32::INFINITY, f32::NEG_INFINITY];
    for i in 0..=nx {
        for j in 0..=ny {
            let x = e.demi[0] * (2.0 * i as f32 / nx as f32 - 1.0);
            let y = e.demi[1] * (2.0 * j as f32 / ny as f32 - 1.0);
            let z = altitude(e.centre.offset([x * e.axe[0] - y * e.axe[1], x * e.axe[1] + y * e.axe[0]]))?;
            bornes = [bornes[0].min(z), bornes[1].max(z)];
        }
    }
    Some(bornes[1] - bornes[0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::TileId;

    const ICI: Pos = Pos { tile: TileId { ix: 104, iy: 6848 }, local: [450.0, 0.0] };

    /// Tronçon de 60 × 30 m, à `x` m d'ici vers l'est et `y` vers le nord.
    fn troncon(numero: u32, x: f32, y: f32, cap: u8) -> Troncon {
        Troncon { numero, emprise: Emprise::new(ICI.offset([x, y]).normalized(), cap, 60.0, 30.0) }
    }

    fn proche(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn des_troncons_bout_a_bout_font_une_piste() {
        // Dans le désordre, l'un tourné d'un demi-tour, à cheval sur deux tiles.
        let ligne = |sans: &[u32]| {
            let tous = [(12, 60.0, 128), (9, 0.0, 0), (15, 240.0, 0), (14, 180.0, 0), (13, 120.0, 0)];
            let gardes = tous.iter().filter(|x| !sans.contains(&x.0));
            assembler(gardes.map(|&(n, x, cap)| troncon(n, x, 0.0, cap)).collect())
        };
        let entiere = ligne(&[]);
        assert_eq!(entiere.len(), 1);
        let p = &entiere[0];
        assert_eq!(
            (p.reference, &p.troncons[..]),
            (RefPiste { tile: ICI.tile, rang: Rang::Sommaire(9) }, &[9, 12, 13, 14, 15][..])
        );
        assert!(proche(p.piste.longueur, 300.0));
        assert!(proche(p.piste.milieu(p.reference.tile).distance(ICI.offset([120.0, 0.0])), 0.0));
        // Un tronçon de moins au milieu : deux pistes ; le plus ancien de moins : elle change de nom.
        let coupee = ligne(&[13]);
        assert_eq!(coupee.iter().map(|x| x.troncons.clone()).collect::<Vec<_>>(), [vec![9, 12], vec![14, 15]]);
        assert!(coupee.iter().all(|x| proche(x.piste.longueur, 120.0)));
        assert_eq!(ligne(&[9])[0].reference.rang, Rang::Sommaire(12));
        // Un tronçon seul n'est pas une piste.
        assert_eq!(ligne(&[9, 13, 14, 15]), []);
    }

    #[test]
    fn cote_a_cote_ou_de_travers_ils_ne_se_suivent_pas() {
        for (x, y, cap) in [(0.0, 30.0, 0), (60.0, 2.0, 0), (60.0, 0.0, 1), (62.0, 0.0, 0)] {
            assert_eq!(assembler(vec![troncon(1, 0.0, 0.0, 0), troncon(2, x, y, cap)]), [], "{x} {y} {cap}");
        }
    }

    #[test]
    fn cherchees_pres_d_un_point() {
        let pistes = assembler(vec![troncon(1, 0.0, 0.0, 0), troncon(2, 60.0, 0.0, 0)]);
        let combien = |x: f32| autour(&pistes, ICI.offset([x, 0.0]).normalized()).count();
        assert_eq!([combien(500.0), combien(1580.0), combien(1700.0)], [1, 1, 0]);
    }

    #[test]
    fn denivele_sous_l_emprise() {
        let e = troncon(1, 0.0, 0.0, 64).emprise;
        // Une pente de 2 % vers le nord, dans l'axe du tronçon.
        let pente = |p: Pos| Some(ICI.vector_to(p)[1] * 0.02);
        assert!(proche(denivele(&e, pente).unwrap(), 1.2));
        assert_eq!(denivele(&e, |p| (ICI.vector_to(p)[1] < 25.0).then_some(0.0)), None, "relief pas encore lu");
    }
}
