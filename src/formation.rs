//! Où se placent les hommes. L'éditeur de scénario montre les mêmes places que le serveur : une seule définition.
//!
//! - Un **groupe** (G-06) : l'ordre des cases de 2 m où le serveur pose ses membres, en anneaux carrés autour du
//!   point, tourné avec le cap du groupe ([`cases`]) ; ses hommes serrés, ses véhicules à leur écart ([`espacees`]).
//! - Une **formation** (D-01) : le dispositif de ses subordonnées ([`dispositif`], [`deploiement`]), et tous les
//!   groupes qu'elle pose, échelon par échelon ([`groupes`]) ; ou ses groupes serrés, dans la forme choisie
//!   ([`disposer`]).

use crate::catalogue::{Catalogue, IdFormation, IdUnite};
use crate::emprise::CASE;
use crate::geo::{Pos, cap_radians};
use crate::protocol::Disposition;

/// Cap du nord (1/256 de tour depuis l'est, sens direct) : la formation n'est pas tournée.
pub const NORD: u8 = 64;

/// Cases de l'anneau carré de rayon `r` autour de (0, 0), dans un ordre fixe.
pub fn anneau(r: i32) -> Vec<(i32, i32)> {
    if r == 0 {
        return vec![(0, 0)];
    }
    let mut c = Vec::with_capacity(8 * r as usize);
    for d in -r..r {
        c.push((d, -r));
        c.push((r, d));
        c.push((-d, r));
        c.push((-r, -d));
    }
    c
}

/// Décalages (en cases, i vers l'est, j vers le nord) des anneaux 0 à `rayon`, tournés
/// du cap `cap` (1/256 de tour depuis l'est, sens direct) autour du centre : au nord, les
/// anneaux tels quels ; sinon chaque case tournée puis arrondie, sans doublon, dans l'ordre.
pub fn cases(cap: u8, rayon: i32) -> Vec<(i32, i32)> {
    let mut v = Vec::with_capacity(((2 * rayon + 1) * (2 * rayon + 1)) as usize);
    if cap == NORD {
        for r in 0..=rayon {
            v.extend(anneau(r));
        }
        return v;
    }
    let a = cap_radians(cap.wrapping_sub(NORD));
    // libm : mêmes cases au client (Linux, Windows, macOS) et au serveur.
    let (s, c) = (libm::sinf(a), libm::cosf(a));
    let mut vues = std::collections::HashSet::with_capacity(v.capacity());
    for r in 0..=rayon {
        for (di, dj) in anneau(r) {
            let (x, y) = (di as f32, dj as f32);
            let q = ((x * c - y * s).round() as i32, (x * s + y * c).round() as i32);
            if vues.insert(q) {
                v.push(q);
            }
        }
    }
    v
}

/// Cases des membres d'un groupe autour de son point, dans l'ordre de commandement : à chacun la première de l'`ordre`
/// ([`cases`]) qui est `libre` et à sa distance des autres. Deux membres gardent entre eux la moyenne de
/// leurs `ecarts` (m) : les hommes restent ensemble, leur camion se gare à côté. S'arrête au premier qui ne tient pas.
pub fn espacees(ordre: &[(i32, i32)], ecarts: &[f32], libre: impl Fn(i32, i32) -> bool) -> Vec<(i32, i32)> {
    let mut places: Vec<(i32, i32)> = Vec::with_capacity(ecarts.len());
    for ecart in ecarts {
        let loin = |(i, j): (i32, i32), (a, b): (i32, i32), autre: f32| {
            // En carré, sur des entiers : même réponse partout.
            let d2 = ((i - a) * (i - a) + (j - b) * (j - b)) as f32 * CASE * CASE;
            let e = (ecart + autre) / 2.0;
            d2 > 0.0 && d2 >= e * e
        };
        let place = ordre
            .iter()
            .copied()
            .find(|&c| libre(c.0, c.1) && places.iter().zip(ecarts).all(|(&p, &autre)| loin(c, p, autre)));
        match place {
            Some(c) => places.push(c),
            None => break,
        }
    }
    places
}

/// Largeur d'un rang du dispositif : trois subordonnées de front, les suivantes derrière (deux
/// échelons, comme une compagnie à deux sections de tête et une de réserve).
pub const LARGEUR_RANG: usize = 3;

/// Places d'un **dispositif** de `n` subordonnées autour de `centre`, face au cap `cap`
/// (1/256 de tour depuis l'est) : en rangs de [`LARGEUR_RANG`], de gauche à droite, le premier
/// rang sur le centre, les suivants derrière, à `ecart` les uns des autres ; le commandement
/// (membres directs) une demi-distance derrière le premier rang, au centre. Sans subordonnées,
/// le commandement est au centre. Rend (place du commandement, places des subordonnées).
pub fn dispositif(centre: Pos, cap: u8, ecart: f32, n: usize) -> (Pos, Vec<Pos>) {
    if n == 0 {
        return (centre, Vec::new());
    }
    let angle = cap_radians(cap);
    let (s, c) = (libm::sinf(angle), libm::cosf(angle));
    // Devant, et à droite (un quart de tour en sens horaire).
    let (devant, droite) = ([c, s], [s, -c]);
    let place = |lateral: f32, recul: f32| {
        centre.offset([droite[0] * lateral - devant[0] * recul, droite[1] * lateral - devant[1] * recul])
    };
    let mut places = Vec::with_capacity(n);
    for k in 0..n {
        let (rang, i) = (k / LARGEUR_RANG, k % LARGEUR_RANG);
        let dans_le_rang = (n - rang * LARGEUR_RANG).min(LARGEUR_RANG);
        let lateral = (i as f32 - (dans_le_rang - 1) as f32 / 2.0) * ecart;
        places.push(place(lateral, rang as f32 * ecart));
    }
    (place(0.0, ecart / 2.0), places)
}

/// Écart entre deux groupes d'une disposition, sur le côté et d'avant en arrière (m) : un groupe a au plus
/// [`VEHICULES_PAR_PLACE`] véhicules, en file derrière sa place, et ses hommes à pied à côté.
pub const ECARTS_SERRES: [f32; 2] = [30.0, 60.0];
/// Véhicules au plus à une place d'une disposition : au-delà, le groupe en prend une autre.
pub const VEHICULES_PAR_PLACE: usize = 3;
/// Une ligne est tant de fois plus large que profonde ; une colonne, l'inverse.
const ALLONGEMENT: f32 = 6.0;

/// Places de `n` groupes en `disposition` autour de `centre`, face au cap `cap` (1/256 de tour depuis l'est) : en rangs, de
/// gauche à droite, du premier au dernier, centrés ; en cercle, le premier au centre, les autres en anneaux.
/// [`Disposition::Etendue`] n'a pas de places à elle : ce sont celles du dispositif de chaque échelon, ici un carré.
pub fn disposer(disposition: Disposition, centre: Pos, cap: u8, n: usize) -> Vec<Pos> {
    let [cote, fond] = ECARTS_SERRES;
    let angle = cap_radians(cap);
    let (s, c) = (libm::sinf(angle), libm::cosf(angle));
    // `lateral` vers la droite, `recul` vers l'arrière.
    let place = |lateral: f32, recul: f32| centre.offset([s * lateral - c * recul, -c * lateral - s * recul]);
    if disposition == Disposition::Cercle {
        let mut places = Vec::with_capacity(n);
        let mut anneau = 0;
        while places.len() < n {
            let rayon = anneau as f32 * fond;
            let tour = std::f32::consts::TAU * rayon;
            let k = ((tour / fond) as usize).max(1).min(n - places.len());
            places.extend((0..k).map(|i| {
                let a = std::f32::consts::TAU * i as f32 / k as f32;
                place(rayon * libm::sinf(a), -rayon * libm::cosf(a))
            }));
            anneau += 1;
        }
        return places;
    }
    let allongement = match disposition {
        Disposition::Ligne => ALLONGEMENT,
        Disposition::Colonne => 1.0 / ALLONGEMENT,
        Disposition::Etendue | Disposition::Groupee | Disposition::Cercle => 1.0,
    };
    let front = (libm::sqrtf(n as f32 * allongement * fond / cote).ceil() as usize).clamp(1, n.max(1));
    let rangs = n.div_ceil(front);
    let recul_du_premier = -(rangs.saturating_sub(1) as f32) / 2.0 * fond;
    (0..n)
        .map(|k| {
            let (rang, i) = (k / front, k % front);
            let dans_le_rang = (n - rang * front).min(front);
            let lateral = (i as f32 - (dans_le_rang - 1) as f32 / 2.0) * cote;
            place(lateral, recul_du_premier + rang as f32 * fond)
        })
        .collect()
}

/// Ce qu'une formation place elle-même : son commandement et ses subordonnées ([`deploiement`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Deploiement<'a> {
    /// Place de son commandement.
    pub commandement: Pos,
    /// Ses membres directs, dans l'ordre de commandement ; aucun : le chef de sa première subordonnée la commande.
    pub membres: &'a [IdUnite],
    /// Modèle et centre de chacune de ses subordonnées, dans l'ordre.
    pub subordonnees: Vec<(IdFormation, Pos)>,
}

/// Déploiement d'une formation du modèle `modele` centrée sur `centre`, face au cap `cap` ; `None` si le modèle est
/// inconnu.
pub fn deploiement(catalogue: &Catalogue, modele: IdFormation, centre: Pos, cap: u8) -> Option<Deploiement<'_>> {
    let t = catalogue.formation(modele)?;
    let modeles: Vec<IdFormation> =
        t.elements.iter().flat_map(|e| std::iter::repeat_n(e.modele, usize::from(e.nombre))).collect();
    let (commandement, places) = dispositif(centre, cap, t.ecart, modeles.len());
    Some(Deploiement { commandement, membres: &t.membres, subordonnees: modeles.into_iter().zip(places).collect() })
}

/// Groupes que pose une formation du modèle `modele` centrée sur `centre`, face au cap `cap` : le commandement de
/// chacune de ses formations à sa place ([`deploiement`]), en profondeur d'abord ; aucun si le modèle est inconnu.
pub fn groupes(catalogue: &Catalogue, modele: IdFormation, centre: Pos, cap: u8) -> Vec<(Pos, &[IdUnite])> {
    let mut v = Vec::new();
    let mut pile = vec![(modele, centre)];
    // Chaque subordonnée est d'un échelon plus petit (vérifié au décodage) : la descente finit.
    while let Some((modele, centre)) = pile.pop() {
        let Some(d) = deploiement(catalogue, modele, centre, cap) else { continue };
        if !d.membres.is_empty() {
            v.push((d.commandement, d.membres));
        }
        pile.extend(d.subordonnees.into_iter().rev());
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nord_sans_rotation() {
        let v = cases(NORD, 2);
        assert_eq!(v.len(), 25);
        assert_eq!(v[..3], [(0, 0), (-1, -1), (1, -1)]);
    }

    #[test]
    fn hommes_serres_camion_a_part() {
        let partout = |_: i32, _: i32| true;
        // Trois hommes et un camion : eux côte à côte, lui à 8,5 m au moins de chacun.
        let v = espacees(&cases(NORD, 20), &[2.0, 2.0, 2.0, 15.0], partout);
        assert_eq!(v[..3], cases(NORD, 1)[..3]);
        let d = |a: (i32, i32), b: (i32, i32)| 2.0 * f64::from((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)).sqrt();
        assert!(v[..3].iter().all(|&h| (8.5..15.0).contains(&d(h, v[3]))), "{v:?}");
        // Des véhicules seuls : à leur écart.
        let v = espacees(&cases(10, 50), &[15.0; 4], partout);
        assert!((0..4).all(|i| (0..i).all(|j| d(v[i], v[j]) >= 15.0)));
        // Une case prise se saute ; faute de place, il en manque.
        assert_eq!(espacees(&cases(NORD, 3), &[2.0], |i, _| i > 0), [(1, -1)]);
        assert_eq!(espacees(&cases(NORD, 3), &[2.0, 2.0], |i, j| (i, j) == (0, 0)).len(), 1);
    }

    #[test]
    fn quart_de_tour() {
        // Tournée d'un quart de tour vers l'ouest (cap 128) : (i, j) devient (-j, i).
        let ouest = cases(128, 3);
        let nord = cases(NORD, 3);
        assert_eq!(ouest.len(), nord.len());
        for (a, b) in ouest.iter().zip(&nord) {
            assert_eq!(*a, (-b.1, b.0));
        }
    }

    #[test]
    fn sans_doublon_et_centre_d_abord() {
        for cap in [0u8, 10, 48, 100, 200] {
            let v = cases(cap, 5);
            assert_eq!(v[0], (0, 0));
            let mut u = v.clone();
            u.sort_unstable();
            u.dedup();
            assert_eq!(u.len(), v.len(), "cap {cap}");
            // Les cases tournées restent à moins d'un anneau et demi du centre.
            assert!(v.iter().all(|(i, j)| i.abs() <= 8 && j.abs() <= 8));
        }
    }

    const CENTRE: Pos = Pos { tile: crate::geo::TileId { ix: 100, iy: 6800 }, local: [0.0, 0.0] };

    fn ecarts(places: &[Pos]) -> Vec<[f32; 2]> {
        places.iter().map(|&p| CENTRE.vector_to(p)).collect()
    }

    #[test]
    fn dispositif_face_au_nord() {
        // Trois sections au nord : un rang, de l'ouest à l'est ; le commandement derrière.
        let (pc, places) = dispositif(CENTRE, NORD, 100.0, 3);
        for (a, b) in ecarts(&places).iter().zip([[-100.0, 0.0], [0.0, 0.0], [100.0, 0.0]]) {
            assert!((a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3, "{places:?}");
        }
        let pc = CENTRE.vector_to(pc);
        assert!(pc[0].abs() < 1e-3 && (pc[1] + 50.0).abs() < 1e-3, "{pc:?}");
        // Cinq : trois devant, deux derrière, centrés.
        let v = ecarts(&dispositif(CENTRE, NORD, 10.0, 5).1);
        assert!((v[3][0] + 5.0).abs() < 1e-3 && (v[3][1] + 10.0).abs() < 1e-3, "{v:?}");
        assert!((v[4][0] - 5.0).abs() < 1e-3, "{v:?}");
        // Sans subordonnées : le commandement au centre.
        assert_eq!(dispositif(CENTRE, 0, 10.0, 0), (CENTRE, vec![]));
    }

    #[test]
    fn dispositif_tourne_avec_le_cap() {
        // Face à l'est : la droite est au sud, le recul à l'ouest.
        let (pc, places) = dispositif(CENTRE, 0, 100.0, 2);
        let v = ecarts(&places);
        assert!(v[0][1] > 49.0 && v[1][1] < -49.0, "{v:?}");
        assert!(CENTRE.vector_to(pc)[0] < -49.0);
    }
    #[test]
    fn les_dispositions_serrent_les_groupes_sans_les_superposer() {
        let etendue = |v: &[[f32; 2]], k: usize| {
            let bornes = v.iter().fold([f32::MAX, f32::MIN], |b, p| [b[0].min(p[k]), b[1].max(p[k])]);
            bornes[1] - bornes[0]
        };
        for d in Disposition::TOUTES {
            assert!(disposer(d, CENTRE, NORD, 0).is_empty());
            assert_eq!(disposer(d, CENTRE, 10, 1), [CENTRE], "{d:?} : un seul groupe est au point");
            for n in [2, 7, 40, 150] {
                let v = ecarts(&disposer(d, CENTRE, NORD, n));
                assert_eq!(v.len(), n);
                let serres = (0..n).flat_map(|i| (0..i).map(move |j| (i, j)));
                let pres = serres.map(|(i, j)| (v[i][0] - v[j][0]).hypot(v[i][1] - v[j][1])).fold(f32::MAX, f32::min);
                assert!(pres >= ECARTS_SERRES[0] - 0.1, "{d:?}, {n} : {pres} m");
                let milieu = v.iter().fold([0.0; 2], |m, p| [m[0] + p[0] / n as f32, m[1] + p[1] / n as f32]);
                assert!(milieu[0].hypot(milieu[1]) < 45.0, "{d:?}, {n} : centrée, {milieu:?}");
            }
        }
        // Un régiment entier : face au nord, la ligne s'étire d'ouest en est, la colonne du sud au nord.
        let taille = |d| {
            let v = ecarts(&disposer(d, CENTRE, NORD, 150));
            [etendue(&v, 0), etendue(&v, 1)]
        };
        let groupee = taille(Disposition::Groupee);
        assert!(groupee.iter().all(|x| (400.0..650.0).contains(x)), "{groupee:?}");
        let (ligne, colonne) = (taille(Disposition::Ligne), taille(Disposition::Colonne));
        assert!(ligne[0] > 4.0 * ligne[1] && ligne[0] < 1500.0, "{ligne:?}");
        assert!(colonne[1] > 4.0 * colonne[0] && colonne[1] < 1500.0, "{colonne:?}");
        assert!(taille(Disposition::Cercle).iter().all(|x| *x < 1000.0));
        // Elles tournent avec la marche : vers l'est, la ligne est du sud au nord.
        let est = ecarts(&disposer(Disposition::Ligne, CENTRE, 0, 150));
        assert!(etendue(&est, 1) > 4.0 * etendue(&est, 0));
    }
}
