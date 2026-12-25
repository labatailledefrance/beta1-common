//! Épaves des routes (B-05, SYSTEMES.md, véhicules) : les véhicules civils abandonnés quand le pays est tombé.
//!
//! Aucune liste n'en est gardée ni envoyée : elles se sèment par hachage, tronçon par tronçon, d'après les routes de la
//! tile et les règles du catalogue. La plupart sont au bord, et laissent passer ; quelques-unes, assez longues pour elle,
//! sont en travers de la chaussée et la barrent. Le serveur ferme leurs cases et le client les dessine : même code, mêmes
//! épaves, au même rang. Seules celles que le génie a dégagées sont retenues.

use std::f32::consts::TAU;

use crate::catalogue::{ModeleEpave, ReglesEpaves};
use crate::emprise::Emprise;
use crate::geo::{Pos, TileId};
use crate::rng::{hash3, uniform};
use crate::tile::codes::{OCC_FOREIGN, OCC_SALT, OCC_SEA, OCC_WATER};
use crate::tile::sections::{Bitmap, GRID, Road};

/// Libre aux abords d'un carrefour (m).
const DEGAGEMENT: f32 = 8.0;
/// Écart au plus entre le cap d'une épave au bord et celui de la route (1/256 de tour) : un peu moins de 20°.
const DEVERS: f32 = 13.0;
/// Le même, autour de la perpendiculaire, pour une épave en travers : un peu plus de 30°.
const DEVERS_EN_TRAVERS: f32 = 24.0;
/// Deux épaves plus éloignées que ça ne se touchent jamais (m).
const PORTEE: f32 = 35.0;
/// Natures de route qui ont des épaves : celles où roulait le trafic, sauf les ronds-points.
const NATURES: std::ops::RangeInclusive<u8> = 0..=3;

/// Une épave d'une tile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Epave {
    /// Son modèle, dans [`ReglesEpaves::modeles`].
    pub modele: u8,
    /// Son centre.
    pub pos: Pos,
    /// Son cap (1/256 de tour depuis l'est, sens direct).
    pub cap: u8,
    /// En travers : elle barre la chaussée.
    pub barre: bool,
}

impl Epave {
    /// Son modèle.
    pub fn modele<'a>(&self, r: &'a ReglesEpaves) -> Option<&'a ModeleEpave> {
        r.modeles.get(usize::from(self.modele))
    }

    /// Son emprise au sol.
    pub fn emprise(&self, m: &ModeleEpave) -> Emprise {
        Emprise::new(self.pos, self.cap, m.longueur, m.largeur)
    }
}

/// Épaves de la tile `t`, dans un ordre fixe : le rang de chacune est son nom. `occupation` et `franchissable` : ce que
/// la tile dit de ses cases ; une épave n'est ni dans l'eau, ni dans un mur, ni à cheval sur deux tiles. À ne semer que
/// là où le pays est tombé ([`Depart::tombee`](crate::protocol::Depart::tombee)).
pub fn semer(
    r: &ReglesEpaves,
    t: TileId,
    routes: &[Road],
    occupation: &[u8],
    franchissable: Option<&Bitmap>,
) -> Vec<Epave> {
    let au_sec = |k: usize| {
        let o = occupation.get(k).copied().unwrap_or(OCC_SEA);
        o != OCC_FOREIGN && o & (OCC_WATER | OCC_SALT | OCC_SEA) == 0
    };
    let libre = |k: usize| au_sec(k) && franchissable.is_none_or(|b| b.get(k % GRID, k / GRID));
    let mut epaves: Vec<(Epave, Emprise)> = Vec::new();
    for route in routes.iter().filter(|x| encombree(r, x)) {
        for x in du_troncon(r, t, route) {
            let Some(m) = x.modele(r) else { continue };
            let e = x.emprise(m);
            let touche = |(_, o): &(Epave, Emprise)| o.centre.distance(e.centre) < PORTEE && o.recouvre(&e);
            let tient = e.cases().into_iter().all(|(tile, k)| tile == t && libre(k));
            if tient && epaves.len() < usize::from(u16::MAX) && !epaves.iter().any(touche) {
                epaves.push((x, e));
            }
        }
    }
    epaves.into_iter().map(|(x, _)| x).collect()
}

/// Des épaves encombrent cette route : une vraie chaussée au sol, assez large.
fn encombree(r: &ReglesEpaves, x: &Road) -> bool {
    x.level == 0 && !x.fictive && NATURES.contains(&x.nature) && x.width_dm as f32 / 10.0 >= r.largeur_min
}

/// Places prises du morceau `x`. Elles se comptent sur le tronçon entier : elles se suivent d'une tile à l'autre.
fn du_troncon<'a>(r: &'a ReglesEpaves, t: TileId, x: &'a Road) -> impl Iterator<Item = Epave> + 'a {
    let part = usize::from(x.importance).checked_sub(1).and_then(|k| r.parts.get(k)).copied().unwrap_or(0.0);
    let metres = |dm: u32| dm as f32 / 10.0;
    let libre =
        [metres(x.ends[0].margin_dm) + DEGAGEMENT, metres(x.length_dm) - metres(x.ends[1].margin_dm) - DEGAGEMENT];
    let debut = metres(x.offset_dm);
    let fin = debut + longueur(&x.points);
    let id = x.id;
    let tirage = move |place: u32, quoi: u64| uniform(hash3(id, quoi, u64::from(place)));
    let places = (debut / r.ecart).floor() as u32..=(fin / r.ecart).floor() as u32;
    places.filter(move |&n| tirage(n, 0) < part).filter_map(move |n| {
        let s = (n as f32 + tirage(n, 1)) * r.ecart;
        if s < libre[0] || s > libre[1] || s < debut || s >= fin {
            return None;
        }
        let (p, d) = axe(&x.points, s - debut)?;
        let (modele, m) = choisir(r, tirage(n, 2))?;
        // De quoi passer d'un côté ou de l'autre : elle ne barrerait rien, elle reste au bord.
        let contournable = (metres(x.width_dm) - m.longueur) / 2.0 >= 2.0 * r.libre;
        let barre = tirage(n, 3) < r.travers && !contournable;
        let ecart = 2.0 * tirage(n, 4) - 1.0;
        // Au bord : ce qui reste libre autour de l'axe d'abord, puis le plus loin qu'elle puisse être de lui.
        let bord = (metres(x.width_dm) / 2.0 - r.empiete).max(r.libre) + m.largeur / 2.0;
        let (cote, tour, devers) = match (barre, tirage(n, 5) < 0.5) {
            (true, _) => (0.0, 64.0, DEVERS_EN_TRAVERS),
            (false, true) => (-bord, 0.0, DEVERS),
            (false, false) => (bord, 128.0, DEVERS),
        };
        // De biais, son coin avance vers l'axe : elle recule d'autant.
        let biais = libm::sinf(ecart.abs() * devers / 256.0 * TAU) * m.longueur / 2.0;
        let cote = if barre { cote } else { cote + biais.copysign(cote) };
        // libm : mêmes épaves au client (Linux, Windows, macOS) et au serveur.
        let route = libm::atan2f(d[1], d[0]) / TAU * 256.0;
        let cap = libm::roundf(route + tour + ecart * devers).rem_euclid(256.0) as u8;
        let pos = Pos { tile: t, local: [p[0] - d[1] * cote, p[1] + d[0] * cote] };
        let dedans = pos.local.iter().all(|v| v.abs() < 500.0);
        dedans.then_some(Epave { modele, pos, cap, barre })
    })
}

/// Modèle que donne le tirage `u` (0 à 1), selon les poids.
fn choisir(r: &ReglesEpaves, u: f32) -> Option<(u8, &ModeleEpave)> {
    let total: u32 = r.modeles.iter().map(|m| u32::from(m.poids)).sum();
    let mut reste = (u * total as f32) as u32;
    for (k, m) in r.modeles.iter().enumerate() {
        match reste.checked_sub(u32::from(m.poids)) {
            Some(x) => reste = x,
            None => return Some((u8::try_from(k).ok()?, m)),
        }
    }
    None
}

/// Longueur à plat d'une ligne (m). Racine carrée seule : le même arrondi sur tous les systèmes.
fn longueur(points: &[[f32; 3]]) -> f32 {
    points.windows(2).map(|p| pas(p[0], p[1])).sum()
}

fn pas(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (x, y) = (b[0] - a[0], b[1] - a[1]);
    (x * x + y * y).sqrt()
}

/// Point d'une ligne à l'abscisse `s`, et sa direction.
fn axe(points: &[[f32; 3]], mut s: f32) -> Option<([f32; 2], [f32; 2])> {
    for p in points.windows(2) {
        let l = pas(p[0], p[1]);
        if l > 0.0 && s <= l {
            let d = [(p[1][0] - p[0][0]) / l, (p[1][1] - p[0][1]) / l];
            return Some(([p[0][0] + d[0] * s, p[0][1] + d[1] * s], d));
        }
        s -= l;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::IdRessource;
    use crate::tile::sections::{BITMAP_LEN, CELLS, RoadEnd};

    const T: TileId = TileId { ix: 146, iy: 6837 };

    fn regles() -> ReglesEpaves {
        let m = |modele: &str, longueur, largeur, poids| ModeleEpave {
            modele: modele.into(),
            longueur,
            largeur,
            hauteur: 1.5,
            poids,
            pieces: 1,
        };
        ReglesEpaves {
            ecart: 20.0,
            parts: [0.5, 0.5, 0.5, 0.5, 0.0, 0.0],
            travers: 0.2,
            largeur_min: 5.0,
            libre: 1.6,
            empiete: 1.0,
            cout: 3,
            ressource: IdRessource(0),
            modeles: vec![m("citadine", 4.0, 1.75, 9), m("bus", 12.0, 2.55, 1)],
        }
    }

    /// Une route d'ouest en est, de part en part de la tile.
    fn route(id: u64, y: f32, largeur_dm: u32) -> Road {
        Road {
            id,
            nature: 2,
            importance: 3,
            width_dm: largeur_dm,
            offset_dm: 2_000,
            length_dm: 14_000,
            points: vec![[-500.0, y, 0.0], [100.0, y, 0.0], [500.0, y, 0.0]],
            ..Road::default()
        }
    }

    #[test]
    fn au_bord_on_passe_en_travers_non() {
        let r = regles();
        let routes: Vec<Road> = (0..20).map(|k| route(k, k as f32 * 45.0 - 430.0, 60)).collect();
        let epaves = semer(&r, T, &routes, &[0; CELLS], None);
        // Vingt routes de cinquante places, prises à moitié.
        assert!((400..600).contains(&epaves.len()), "{}", epaves.len());
        let barrent = epaves.iter().filter(|e| e.barre).count();
        assert!((60..140).contains(&barrent), "{barrent}");
        for x in &epaves {
            let e = x.emprise(x.modele(&r).unwrap());
            let y = ((x.pos.local[1] + 430.0) / 45.0).round() * 45.0 - 430.0;
            let sur_l_axe = (-40..=40).any(|k| {
                let p = Pos { tile: T, local: [x.pos.local[0] + k as f32 * 0.25, y] };
                e.contient(p, if x.barre { 0.0 } else { r.libre - 0.05 })
            });
            assert_eq!(sur_l_axe, x.barre, "{x:?}");
        }
        for (k, a) in epaves.iter().enumerate() {
            let emprise = |x: &Epave| x.emprise(x.modele(&r).unwrap());
            assert!(epaves[..k].iter().all(|b| !emprise(a).recouvre(&emprise(b))), "l'une dans l'autre");
        }
        assert_eq!(epaves, semer(&r, T, &routes, &[0; CELLS], None));
    }

    #[test]
    fn une_voiture_ne_barre_pas_un_boulevard() {
        let r = regles();
        let routes: Vec<Road> = (0..20).map(|k| route(k, k as f32 * 45.0 - 430.0, 120)).collect();
        let epaves = semer(&r, T, &routes, &[0; CELLS], None);
        let barrent: Vec<u8> = epaves.iter().filter(|e| e.barre).map(|e| e.modele).collect();
        assert!(!barrent.is_empty() && barrent.iter().all(|&m| m == 1), "les seuls bus : {barrent:?}");
    }

    #[test]
    fn ou_il_n_y_en_a_pas() {
        let r = regles();
        let n = |x: Road| semer(&r, T, &[x], &[0; CELLS], None).len();
        assert!(n(route(1, 0.0, 60)) > 10);
        assert_eq!(n(route(1, 0.0, 40)), 0, "trop étroite");
        assert_eq!(n(Road { importance: 5, ..route(1, 0.0, 60) }), 0, "sans trafic");
        assert_eq!(n(Road { level: 1, ..route(1, 0.0, 60) }), 0, "sur un pont");
        assert_eq!(n(Road { nature: 4, ..route(1, 0.0, 60) }), 0, "un giratoire");
        // Loin des carrefours : ici, tout le morceau est à moins de 1 400 m du bout.
        let bout = RoadEnd { margin_dm: 13_000, marks: 0 };
        assert_eq!(n(Road { ends: [RoadEnd::default(), bout], ..route(1, 0.0, 60) }), 0, "au carrefour");
        // Ni dans l'eau, ni dans un mur.
        assert!(semer(&r, T, &[route(1, 0.0, 60)], &[OCC_WATER; CELLS], None).is_empty());
        let murs = Bitmap { words: vec![0; BITMAP_LEN / 8] };
        assert!(semer(&r, T, &[route(1, 0.0, 60)], &[0; CELLS], Some(&murs)).is_empty());
    }

    #[test]
    fn les_places_suivent_le_troncon() {
        // Le même tronçon, coupé en deux morceaux : les mêmes épaves, sauf à la coupure.
        let r = regles();
        let entiere = route(7, 0.0, 60);
        let coupee = [
            Road { points: vec![[-500.0, 0.0, 0.0], [100.0, 0.0, 0.0]], ..entiere.clone() },
            Road { rank: 1, offset_dm: 8_000, points: vec![[100.0, 0.0, 0.0], [500.0, 0.0, 0.0]], ..entiere.clone() },
        ];
        assert_eq!(semer(&r, T, &coupee, &[0; CELLS], None), semer(&r, T, &[entiere], &[0; CELLS], None));
    }
}
