//! Pistes d'aviation (bases aériennes, B-07) : les pistes en dur des lieux d'une tile et les pistes sommaires que
//! bâtit le génie, réduites à un segment (centre, axe, longueur) et une largeur, et le rattachement d'un emplacement d'avion à la
//! piste la plus proche.
//!
//! Le serveur s'en sert pour faire décoller, atterrir et rouler les avions ; le client,
//! pour prévoir ce que le serveur acceptera (ordre de se poser, pose d'un emplacement).
//! Même code des deux côtés : même réponse.
//!
//! Une piste en dur est rangée par la chaîne dans une seule tile, celle du centre de sa boîte
//! englobante, avec toute sa géométrie : une piste à cheval sur deux tiles n'est pas
//! coupée. Elle se désigne par sa tile et son rang parmi les pistes de la tile
//! ([`RefPiste`]), stables pour une publication de tiles.
//!
//! Une piste **sommaire** est faite de tronçons bâtis bout à bout ([`sommaire`]) ; elle ne sert qu'aux avions faits
//! pour ([`VoilureFixe::sommaire`]).

use crate::catalogue::{Emplacement, Gabarit, VoilureFixe};
use crate::emprise::Emprise;
use crate::geo::{Pos, TileId};
use crate::tile::codes::PLACE_KINDS;
use crate::tile::sections::{Geometry, Place, Ring};

mod axe;
pub mod sommaire;
mod vue;
pub use vue::*;

/// Une piste en dur plus courte que cela n'en est pas une (m) : bretelle, aire.
pub const LONGUEUR_MIN: f32 = 100.0;
/// Marge sur la longueur de roulage d'un avion : sa piste fait au moins le roulage, plus 20 %.
pub const MARGE: f32 = 1.2;
/// Ce qui peut manquer à cette longueur (m) : des tronçons bâtis bout à bout ne se raccordent pas au centimètre.
const MANQUE: f32 = 5.0;
/// Un ordre de se poser désigne la piste assez longue la plus proche du point, à moins de
/// cela de lui (m), parmi celles des tiles autour de lui ([`designee`]).
pub const RAYON_DESIGNATION: f32 = 9_000.0;

/// Une piste : un segment, son axe dans l'un de ses deux sens, et sa largeur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piste {
    /// Milieu, dans le repère de sa tile (m).
    pub centre: [f32; 2],
    /// Direction de l'axe (vecteur unitaire, l'un des deux sens).
    pub axe: [f32; 2],
    /// Longueur (m).
    pub longueur: f32,
    /// Largeur (m).
    pub largeur: f32,
}

/// Une piste désignée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RefPiste {
    /// Tile où elle est rangée : par la chaîne, ou celle du tronçon qui la désigne.
    pub tile: TileId,
    /// Laquelle.
    pub rang: Rang,
}

/// Ce qui désigne une piste dans sa tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rang {
    /// Piste en dur : son rang parmi celles de la tile ([`pistes`]).
    Dur(u16),
    /// Piste sommaire : le numéro de son plus ancien tronçon ([`sommaire`]).
    Sommaire(u32),
}

impl RefPiste {
    /// La piste en dur de rang `k` dans la tile `tile`.
    pub fn dur(tile: TileId, k: usize) -> RefPiste {
        RefPiste { tile, rang: Rang::Dur(k as u16) }
    }

    /// C'est une piste sommaire.
    pub fn sommaire(self) -> bool {
        matches!(self.rang, Rang::Sommaire(_))
    }
}

impl Piste {
    /// La piste d'une emprise de la BD TOPO : anneau extérieur, puis trous. `None` sans deux
    /// grands côtés droits et parallèles, ou sous [`LONGUEUR_MIN`].
    pub fn de_emprise(anneaux: &[Ring]) -> Option<Piste> {
        axe::piste(anneaux).filter(|p| p.longueur > LONGUEUR_MIN)
    }

    /// Elle est assez longue pour un avion qui roule `roulage` m, marge comprise.
    pub fn suffit(&self, roulage: f32) -> bool {
        self.longueur + MANQUE >= roulage * MARGE
    }

    /// Milieu, dans le monde, la piste étant rangée dans `tile`.
    pub fn milieu(&self, tile: TileId) -> Pos {
        Pos { tile, local: self.centre }.normalized()
    }

    /// Ce qu'elle couvre au sol, rangée dans `tile` : ni emplacement d'avion ni hélicoptère ne s'y posent.
    pub fn emprise(&self, tile: TileId) -> Emprise {
        Emprise { centre: self.milieu(tile), axe: self.axe, demi: [self.longueur / 2.0, self.largeur / 2.0] }
    }

    /// Ce qu'il en reste d'utilisable sous des cratères (B-05) : son plus long tronçon qu'aucun
    /// n'entame à moins de `bande` m de l'axe ; `None` sous [`LONGUEUR_MIN`]. `crateres` : centre et
    /// rayon (m) de chacun, dans un ordre quelconque.
    pub fn utilisable(
        &self,
        tile: TileId,
        crateres: impl IntoIterator<Item = (Pos, f32)>,
        bande: f32,
    ) -> Option<Piste> {
        let (milieu, demi) = (self.milieu(tile), self.longueur / 2.0);
        // Morceaux d'axe que les cratères prennent (abscisses depuis le milieu).
        let mut pris: Vec<[f32; 2]> = crateres
            .into_iter()
            .filter_map(|(p, rayon)| {
                let v = milieu.vector_to(p);
                let s = v[0] * self.axe[0] + v[1] * self.axe[1];
                let ecart = (v[1] * self.axe[0] - v[0] * self.axe[1]).abs();
                (ecart < bande + rayon && s.abs() < demi + rayon).then_some([s - rayon, s + rayon])
            })
            .collect();
        pris.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        let (mut debut, mut meilleur) = (-demi, [0.0, 0.0]);
        for [a, b] in pris.into_iter().chain([[demi, demi]]) {
            if a - debut > meilleur[1] - meilleur[0] {
                meilleur = [debut, a];
            }
            debut = debut.max(b);
        }
        let [a, b] = meilleur;
        let s = (a + b) / 2.0;
        let centre = [self.centre[0] + self.axe[0] * s, self.centre[1] + self.axe[1] * s];
        (b - a > LONGUEUR_MIN).then_some(Piste { centre, longueur: b - a, ..*self })
    }

    /// Abscisse de `p` le long de l'axe, depuis le milieu, bornée aux bouts de la piste (m).
    pub fn abscisse(&self, tile: TileId, p: Pos) -> f32 {
        let v = self.milieu(tile).vector_to(p);
        let s = v[0] * self.axe[0] + v[1] * self.axe[1];
        s.clamp(-self.longueur / 2.0, self.longueur / 2.0)
    }

    /// Point de l'axe à l'abscisse `s` depuis le milieu.
    pub fn point(&self, tile: TileId, s: f32) -> Pos {
        self.milieu(tile).offset([self.axe[0] * s, self.axe[1] * s])
    }

    /// Point de l'axe le plus proche de `p` : où l'on entre sur la piste, où l'on en sort.
    pub fn entree(&self, tile: TileId, p: Pos) -> Pos {
        self.point(tile, self.abscisse(tile, p))
    }

    /// Distance de `p` à la piste (au segment de son axe) (m).
    pub fn distance(&self, tile: TileId, p: Pos) -> f32 {
        self.entree(tile, p).distance(p)
    }

    /// Seuil de la piste parcourue dans le sens `sens` (vecteur unitaire) : son bout amont.
    pub fn seuil(&self, tile: TileId, sens: [f32; 2]) -> Pos {
        let d = self.longueur / 2.0;
        self.milieu(tile).offset([-sens[0] * d, -sens[1] * d])
    }

    /// Sens de la piste face au vent (`vent` : vecteur vers où va l'air, m/s) ; vent nul :
    /// le sens de son axe.
    pub fn face_au_vent(&self, vent: [f32; 2]) -> [f32; 2] {
        if vent[0] * self.axe[0] + vent[1] * self.axe[1] > 0.0 { [-self.axe[0], -self.axe[1]] } else { self.axe }
    }
}

/// Pistes en dur des lieux d'une tile (lieux « Piste », nature « Piste en dur »), dans
/// l'ordre des lieux : le rang d'une piste dans ce vecteur est celui de sa [`RefPiste`].
pub fn pistes(lieux: &[Place]) -> Vec<Piste> {
    let Some(piste) = PLACE_KINDS.iter().position(|k| *k == "Piste") else { return Vec::new() };
    lieux
        .iter()
        .filter(|l| usize::from(l.kind) == piste && l.detail.starts_with("Piste en dur"))
        .filter_map(|l| match &l.geometry {
            Geometry::Polygons(p) => p.first().and_then(|p| Piste::de_emprise(p)),
            _ => None,
        })
        .collect()
}

/// Piste à laquelle se rattache l'emplacement `e` posé en `p` : la piste en dur la plus proche de lui, à sa portée ;
/// sans elle, pour un gros porteur, la piste sommaire la plus proche (aucun chasseur ne s'y pose).
/// `pistes` : les pistes connues, avec leur référence (celles d'autour de `p`).
pub fn rattacher<'a>(
    pistes: impl IntoIterator<Item = (RefPiste, &'a Piste)>,
    p: Pos,
    e: &Emplacement,
) -> Option<RefPiste> {
    let (sommaires, dures): (Vec<_>, Vec<_>) = pistes.into_iter().partition(|(r, _)| r.sommaire());
    la_plus_proche(dures, p, e.portee).or_else(|| {
        let accueille = e.gabarit == Gabarit::GrosPorteur;
        accueille.then(|| la_plus_proche(sommaires, p, e.portee)).flatten()
    })
}

/// L'emprise `e` déborde sur l'une de ces `pistes` : un emplacement d'avion se pose à côté, jamais dessus.
pub fn dessus<'a>(pistes: impl IntoIterator<Item = (RefPiste, &'a Piste)>, e: &Emprise) -> bool {
    pistes.into_iter().any(|(r, p)| p.emprise(r.tile).recouvre(e))
}

/// La plus proche de `p` (distance à son axe), à moins de `portee` ; à égalité, la plus petite [`RefPiste`].
fn la_plus_proche<'a>(
    pistes: impl IntoIterator<Item = (RefPiste, &'a Piste)>,
    p: Pos,
    portee: f32,
) -> Option<RefPiste> {
    let mut meilleure: Option<(f32, RefPiste)> = None;
    for (r, piste) in pistes {
        let d = piste.distance(r.tile, p);
        if d <= portee && meilleure.is_none_or(|(m, mr)| d < m || (d == m && r < mr)) {
            meilleure = Some((d, r));
        }
    }
    meilleure.map(|(_, r)| r)
}

/// Piste désignée par un point `p` (ordre de se poser) pour un avion de voilure `f` : la plus proche de lui (distance
/// à son axe), à moins de [`RAYON_DESIGNATION`], assez longue pour son roulage, et en dur s'il ne se pose pas
/// ailleurs ; à égalité, la plus petite [`RefPiste`]. `pistes` : celles d'autour de `p`.
pub fn designee<'a>(
    pistes: impl IntoIterator<Item = (RefPiste, &'a Piste)>,
    p: Pos,
    f: &VoilureFixe,
) -> Option<RefPiste> {
    let sert = |(r, x): &(RefPiste, &Piste)| x.suffit(f.roulage) && (f.sommaire || !r.sommaire());
    la_plus_proche(pistes.into_iter().filter(sert), p, RAYON_DESIGNATION)
}

/// Emplacements des avions posés au départ par un scénario, dans l'ordre du fichier : chacun
/// prend l'emplacement libre le plus proche de sa position qui l'accueille (gabarit, B-07), à
/// moins de la portée de rattachement de cet emplacement ; à égalité, le premier de la liste.
/// `avions` : (position, gabarit) ; `emplacements` : (position, portée, gabarit). Rend, pour
/// chaque avion, le rang de son emplacement (`None` : aucun de libre, le scénario est refusé
/// au démarrage).
pub fn affecter(avions: &[(Pos, Gabarit)], emplacements: &[(Pos, f32, Gabarit)]) -> Vec<Option<usize>> {
    let mut pris = vec![false; emplacements.len()];
    avions
        .iter()
        .map(|&(a, gabarit)| {
            let mut meilleur: Option<(f32, usize)> = None;
            for (k, &(e, portee, g)) in emplacements.iter().enumerate() {
                let d = a.distance(e);
                if !pris[k] && g.accueille(gabarit) && d <= portee && meilleur.is_none_or(|(m, _)| d < m) {
                    meilleur = Some((d, k));
                }
            }
            let k = meilleur.map(|(_, k)| k);
            if let Some(k) = k {
                pris[k] = true;
            }
            k
        })
        .collect()
}

/// Les 9 tiles autour de `t`, elle comprise, dans un ordre fixe : où chercher les pistes
/// proches d'un point (une piste plus longue que 1 km peut avoir son milieu dans une
/// tile voisine).
pub fn tiles_autour(t: TileId) -> impl Iterator<Item = TileId> {
    (-1..=1).flat_map(move |dy| (-1..=1).map(move |dx| TileId { ix: t.ix + dx, iy: t.iy + dy }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::sections::Geometry;

    fn tile() -> TileId {
        TileId { ix: 104, iy: 6848 }
    }

    /// Piste de 1 000 m sur 30 m, axe est-ouest, centrée sur la tile, avec une bretelle.
    fn piste() -> Piste {
        let points =
            [[-500.0, -15.0], [500.0, -15.0], [500.0, 15.0], [20.0, 15.0], [20.0, 80.0], [0.0, 80.0], [-500.0, 15.0]];
        Piste::de_emprise(&[points.to_vec()]).unwrap()
    }

    #[test]
    fn axe_au_milieu_des_grands_cotes() {
        let p = piste();
        assert!((p.longueur - 1000.0).abs() < 0.01 && (p.largeur - 30.0).abs() < 0.01);
        assert!(p.axe[0].abs() > 0.9999, "axe est-ouest : {:?}", p.axe);
        assert!(p.centre[0].abs() < 0.01 && p.centre[1].abs() < 0.01);
        let courte = vec![[0.0, 0.0], [90.0, 0.0], [90.0, 20.0], [0.0, 20.0]];
        assert!(Piste::de_emprise(&[courte]).is_none(), "trop courte");
    }

    #[test]
    fn entree_seuil_et_vent() {
        let p = piste();
        let t = tile();
        let parking = Pos { tile: t, local: [200.0, 150.0] };
        let e = p.entree(t, parking);
        assert!((e.local[0] - 200.0).abs() < 0.01 && e.local[1].abs() < 0.01, "{:?}", e.local);
        assert!((p.distance(t, parking) - 150.0).abs() < 0.01);
        // Au-delà du bout : l'entrée est le bout (au bord de la tile, il passe dans la voisine).
        let bout_est = Pos { tile: t, local: [500.0, 0.0] };
        let loin = Pos { tile: t, local: [900.0, 0.0] };
        assert!(p.entree(t, loin).distance(bout_est) < 1.0);
        // Vent d'ouest (l'air va vers l'est) : on décolle vers l'ouest, le seuil est à l'est.
        let sens = p.face_au_vent([5.0, 0.0]);
        assert!(sens[0] < 0.0);
        assert!(p.seuil(t, sens).distance(bout_est) < 1.0);
    }

    #[test]
    fn des_crateres_ne_laissent_que_le_plus_long_troncon() {
        let t = tile();
        let p = Piste { centre: [0.0, 0.0], axe: [1.0, 0.0], longueur: 1000.0, largeur: 30.0 };
        let a = |x: f32, y: f32| (Pos { tile: t, local: [x, y] }.normalized(), 4.0);
        let reste = |crateres: &[(Pos, f32)]| p.utilisable(t, crateres.iter().copied(), 15.0);
        assert_eq!(reste(&[]), Some(p));
        // À côté de la bande, ou au-delà du bout : rien ne change.
        assert_eq!(reste(&[a(100.0, 19.5), a(100.0, -30.0), a(510.0, 0.0)]), Some(p));
        // Un trou à 200 m à l'est du milieu, de part et d'autre de l'axe : il reste 696 m à l'ouest.
        for y in [0.0, 18.0, -18.0] {
            let r = reste(&[a(200.0, y)]).unwrap();
            assert_eq!((r.longueur, r.centre, r.axe), (696.0, [-152.0, 0.0], p.axe));
        }
        // Un chapelet : l'ordre ne compte pas, les trous qui se chevauchent non plus.
        let l = [a(200.0, 0.0), a(-300.0, 0.0), a(-297.0, 5.0), a(-100.0, 0.0)];
        let r = reste(&l).unwrap();
        assert_eq!((r.longueur, r.centre), (296.0, [352.0, 0.0]));
        assert_eq!(reste(&[l[3], l[1], l[0], l[2]]), Some(r));
        // Tous les 90 m : plus une piste.
        let partout: Vec<_> = (-5..=5).map(|k| a(k as f32 * 90.0, 0.0)).collect();
        assert_eq!(reste(&partout), None);
    }

    #[test]
    fn rattachement_a_la_plus_proche() {
        let t = tile();
        let a = piste();
        let b = Piste { centre: [0.0, 400.0], axe: [1.0, 0.0], longueur: 800.0, largeur: 30.0 };
        let refs = [(RefPiste::dur(t, 0), &a), (RefPiste::dur(t, 1), &b)];
        let pres_de_b = Pos { tile: t, local: [100.0, 330.0] };
        let de = |portee| Emplacement { portee, gabarit: Gabarit::Chasseur };
        assert_eq!(rattacher(refs, pres_de_b, &de(300.0)), Some(RefPiste::dur(t, 1)));
        assert_eq!(rattacher(refs, Pos { tile: t, local: [100.0, 200.0] }, &de(50.0)), None, "hors de portée");
        // Désignée : la plus proche assez longue, marge comprise.
        assert_eq!(designee(refs, pres_de_b, &voilure(800.0, false)), Some(RefPiste::dur(t, 0)));
        assert_eq!(designee(refs, pres_de_b, &voilure(1800.0, false)), None);
    }

    #[test]
    fn un_emplacement_se_pose_a_cote_de_la_piste() {
        let (t, p) = (tile(), piste());
        // Un emplacement de 20 m sur 20, à `y` m de l'axe d'une piste de 30 m de large.
        let sur = |x: f32, y: f32, cap: u8| {
            dessus(
                [(RefPiste::dur(t, 0), &p)],
                &Emprise::new(Pos { tile: t, local: [x, y] }.normalized(), cap, 20.0, 20.0),
            )
        };
        assert_eq!([sur(0.0, 0.0, 0), sur(100.0, 24.0, 0), sur(100.0, -24.0, 0)], [true; 3]);
        assert_eq!([sur(100.0, 25.0, 0), sur(100.0, 26.0, 0), sur(511.0, 0.0, 0)], [false; 3], "au bord, au bout");
        assert!(sur(100.0, 28.0, 32), "de biais, un coin dépasse");
    }

    fn voilure(roulage: f32, sommaire: bool) -> VoilureFixe {
        VoilureFixe {
            vitesse_min: 60.0,
            roulage,
            virage: 0.1,
            vitesse_roulage: 8.0,
            portee_bruit: 12_000.0,
            gabarit: Gabarit::GrosPorteur,
            embarque: false,
            sommaire,
        }
    }

    #[test]
    fn une_piste_sommaire_ne_sert_qu_a_qui_sait_s_y_poser() {
        let t = tile();
        let (dure, terre) = (piste(), Piste { centre: [0.0, 400.0], axe: [1.0, 0.0], longueur: 900.0, largeur: 30.0 });
        let sommaire = RefPiste { tile: t, rang: Rang::Sommaire(7) };
        let refs = [(sommaire, &terre), (RefPiste::dur(t, 0), &dure)];
        let pres_de_la_terre = Pos { tile: t, local: [0.0, 330.0] };
        // Un A400M prend la plus proche ; un Rafale, la piste en dur.
        assert_eq!(designee(refs, pres_de_la_terre, &voilure(750.0, true)), Some(sommaire));
        assert_eq!(designee(refs, pres_de_la_terre, &voilure(750.0, false)), Some(RefPiste::dur(t, 0)));
        // Un emplacement préfère une piste en dur à sa portée ; celui d'un chasseur n'en veut pas d'autre.
        let de = |portee, gabarit| Emplacement { portee, gabarit };
        let rattache = |portee, gabarit| rattacher(refs, pres_de_la_terre, &de(portee, gabarit));
        assert_eq!(rattache(500.0, Gabarit::GrosPorteur), Some(RefPiste::dur(t, 0)));
        assert_eq!(rattache(200.0, Gabarit::GrosPorteur), Some(sommaire));
        assert_eq!(rattache(200.0, Gabarit::Chasseur), None);
    }

    #[test]
    fn affectation_dans_l_ordre_du_fichier() {
        let t = tile();
        let p = |x: f32| Pos { tile: t, local: [x, 0.0] };
        let (c, g) = (Gabarit::Chasseur, Gabarit::GrosPorteur);
        let emplacements = [(p(0.0), 300.0, g), (p(100.0), 300.0, c)];
        // Le premier avion prend le plus proche ; le deuxième, le suivant ; le troisième, rien.
        assert_eq!(affecter(&[(p(90.0), c), (p(95.0), c), (p(50.0), c)], &emplacements), [Some(1), Some(0), None]);
        // Hors de portée.
        assert_eq!(affecter(&[(p(450.0), c)], &emplacements), [None]);
        // Un gros porteur ne prend pas l'emplacement de chasseur, même plus proche.
        assert_eq!(affecter(&[(p(90.0), g), (p(95.0), g)], &emplacements), [Some(0), None]);
    }

    #[test]
    fn pistes_en_dur_seules() {
        let kind = PLACE_KINDS.iter().position(|k| *k == "Piste").unwrap() as u8;
        let rect = |x: f32| vec![vec![[x, 0.0], [x + 600.0, 0.0], [x + 600.0, 30.0], [x, 30.0]]];
        let lieu = |detail: &str, x: f32| Place {
            kind,
            id: 1,
            name: String::new(),
            detail: detail.into(),
            geometry: Geometry::Polygons(vec![rect(x)]),
        };
        let l = [lieu("Piste en herbe / ", 0.0), lieu("Piste en dur / ", 100.0)];
        let p = pistes(&l);
        assert_eq!(p.len(), 1);
        assert!((p[0].centre[0] - 400.0).abs() < 0.01);
    }
}
