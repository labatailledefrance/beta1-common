//! Passage des cases de 2 m d'une tile (règles de P-26) : qui y passe, ce qui coupe la
//! vue, où l'on bâtit.
//!
//! Le serveur s'en sert pour simuler ; le client et l'éditeur de scénario, pour montrer
//! d'avance ce que le serveur refusera (fantôme d'une construction, construction du
//! scénario sur une case occupée). Une seule définition, comme l'[emprise](crate::emprise).

use super::codes::{OCC_FOREIGN, OCC_SALT, OCC_SEA, OCC_WATER};
use super::relief::{NONE, Nodes};
use super::sections::{BITMAP_LEN, Bitmap, CELLS, GRID};

/// Un piéton (humain, unité à pied) passe.
pub const P_PIETON: u8 = 1;
/// Un zombie passe : partout à terre hors du bâti, dans l'eau douce et sur l'estran,
/// jamais en mer au-delà de l'estran ni à l'étranger (G-01, G-02).
pub const P_ZOMBIE: u8 = 2;
/// Bâti ou obstacle : personne ne passe, la vue est coupée.
pub const P_BATI: u8 = 4;
/// Eau (mer, cours d'eau, plan d'eau) : déplacement ralenti ; un piéton n'y passe qu'à gué ([`gues`]).
pub const P_EAU: u8 = 8;
/// Sous le tablier d'un pont debout, au-dessus de l'eau : de la terre, hors de la marée
/// (C-09, B-05). L'eau de l'occupation n'y sert qu'à l'affichage ; détruit, le pont rend
/// la case à l'eau.
pub const P_TABLIER: u8 = 16;

/// Passage de chaque case (bits `P_*`), indice `j * 500 + i`, j = 0 au sud, depuis
/// l'occupation du sol, les cases franchissables (section `Passable` ; toutes sans elle),
/// les cases exclues de la zone accessible (section `Zone`) et les cases sous les tabliers
/// des ponts debout (`water` des ponts de la tile, dans n'importe quel ordre).
///
/// L'eau douce arrête les piétons, sauf aux `gues` ([`gues`]) ; `None` : ils passent partout.
///
/// L'étranger ne laisse passer personne (G-01). La mer (hors des communes) n'est que de
/// l'eau : ni piéton ni zombie (G-02) ; son estran, que la marée couvre et découvre, se
/// calcule à part, depuis le relief ([`estran`], [`passage_estran`]). L'estran de la BD
/// TOPO (`OCC_FORESHORE`) n'entre pas dans le passage : le relief dit seul où va la mer.
/// Sous un tablier, l'eau ne compte pas : la case est de la terre ([`P_TABLIER`]).
pub fn calculer(
    occupation: &[u8],
    franchissable: Option<&Bitmap>,
    exclues: Option<&Bitmap>,
    tabliers: &[u32],
    gues: Option<&Bitmap>,
) -> Vec<u8> {
    let bit = |b: &Bitmap, k: usize| b.words.get(k >> 6).is_some_and(|w| w >> (k & 63) & 1 == 1);
    let mut sous_tablier = vec![false; CELLS];
    for &k in tabliers {
        if let Some(c) = sous_tablier.get_mut(k as usize) {
            *c = true;
        }
    }
    (0..CELLS)
        .map(|k| {
            let o = occupation.get(k).copied().unwrap_or(OCC_SEA);
            let franchissable = franchissable.is_none_or(|f| bit(f, k));
            let pietons = [exclues.is_none_or(|e| !bit(e, k)), gues.is_none_or(|g| bit(g, k))];
            case(o, franchissable, pietons, sous_tablier[k])
        })
        .collect()
}

/// Largeur d'un cours d'eau dans quatre directions : (colonnes, lignes) d'un pas, et sa longueur (m).
const TRAVERS: [(i32, i32, f32); 4] =
    [(1, 0, 2.0), (0, 1, 2.0), (1, 1, 2.0 * std::f32::consts::SQRT_2), (1, -1, 2.0 * std::f32::consts::SQRT_2)];

/// Gués d'une tile (A-08) : les cases d'eau d'où l'on atteint les deux rives en ligne droite sur `largeur` m d'eau au plus,
/// d'est en ouest, du nord au sud ou en diagonale. Un fossé, un ruisseau en est un partout ; un fleuve, nulle part.
///
/// Ce que devient l'eau au-delà du bord de la tile, on ne le sait pas : on la tient pour large.
pub fn gues(occupation: &[u8], largeur: f32) -> Bitmap {
    let mut words = vec![0u64; BITMAP_LEN / 8];
    let g = GRID as i32;
    let eau = |i: i32, j: i32| -> Option<bool> {
        let dedans = (0..g).contains(&i) && (0..g).contains(&j);
        let o = *occupation.get(dedans.then_some((j * g + i) as usize)?)?;
        Some(o != OCC_FOREIGN && o & (OCC_WATER | OCC_SALT | OCC_SEA) != 0)
    };
    for (di, dj, pas) in TRAVERS {
        for k in 0..CELLS as i32 {
            let (i, j) = (k % g, k / g);
            // Une rive derrière elle : la traversée commence là.
            if eau(i, j) != Some(true) || eau(i - di, j - dj) != Some(false) {
                continue;
            }
            let n = (1..).find(|n| eau(i + n * di, j + n * dj) != Some(true)).unwrap_or(1);
            if n as f32 * pas > largeur || eau(i + n * di, j + n * dj).is_none() {
                continue;
            }
            for c in (0..n).map(|n| ((j + n * dj) * g + i + n * di) as usize) {
                words[c >> 6] |= 1 << (c & 63);
            }
        }
    }
    Bitmap { words }
}

/// De l'eau douce, hors de la mer : un pont flottant du génie y tient ([`crate::pont`]).
pub fn eau_douce(occupation: u8) -> bool {
    occupation != OCC_FOREIGN && occupation & OCC_WATER != 0 && occupation & OCC_SEA == 0
}

/// Passage d'une case d'occupation `o` ([`calculer`]) ; piétons : dans la zone accessible, et l'eau s'y passe à gué.
fn case(o: u8, franchissable: bool, [dans_la_zone, gue]: [bool; 2], sous_tablier: bool) -> u8 {
    if o == OCC_FOREIGN {
        return 0;
    }
    if !franchissable && (o & OCC_SEA == 0 || sous_tablier) {
        return P_BATI;
    }
    if sous_tablier {
        return P_ZOMBIE | P_TABLIER | if dans_la_zone { P_PIETON } else { 0 };
    }
    if o & OCC_SEA != 0 {
        return P_EAU;
    }
    // Eau salée dans les terres (lagune, marais salant) : de l'eau, pas un chemin à pied.
    let salee = o & OCC_SALT != 0;
    let eau = if salee || o & OCC_WATER != 0 { P_EAU } else { 0 };
    let pieton = if !salee && dans_la_zone && (eau == 0 || gue) { P_PIETON } else { 0 };
    P_ZOMBIE | eau | pieton
}

/// Passage d'une case sous le tablier d'un pont détruit (B-05) : l'eau de son occupation `o`,
/// comme si le pont n'avait jamais été là ; le serveur la remet à son passage d'avant quand le
/// pont est réparé. `gue` : cette eau se passe à gué ([`gues`]).
pub fn sans_tablier(o: u8, gue: bool) -> u8 {
    case(o, true, [true, gue], false)
}

/// Altitude d'une case de 2 m (cm) : la moyenne des quatre nœuds de ses coins dans la
/// base de 2 m, ou `None` si l'un d'eux n'a pas de donnée.
pub fn altitude_case(relief: &Nodes, k: usize) -> Option<i32> {
    let (i, j) = (k % GRID, k / GRID);
    let mut somme = 0i64;
    for (di, dj) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let h = relief.get(i + di, j + dj);
        if h == NONE {
            return None;
        }
        somme += i64::from(h);
    }
    Some(somme.div_euclid(4) as i32)
}

/// Estran d'une tile (A-11, G-02) : les cases dont le relief est sous la plus haute mer
/// (`plus_haute_mer`, cm, dans le système d'altitude du relief) et que la mer atteint, de
/// proche en proche (4 voisins), depuis les cases de mer de la tile. Rend (case, altitude
/// en cm), triées par altitude puis par case : à une hauteur d'eau donnée, les cases
/// couvertes sont un préfixe ([`couvertes`]).
///
/// `relief` : la base de 2 m de la tile (501 × 501 nœuds) ; `passage` : celui de
/// [`calculer`], où l'étranger, le bâti et les tabliers arrêtent la mer. Une case de mer sans relief
/// reste de la mer ; un estran que la mer n'atteint que par une tile voisine n'est pas vu.
pub fn estran(occupation: &[u8], passage: &[u8], relief: &Nodes, plus_haute_mer: i32) -> Vec<(u32, i32)> {
    if relief.side != GRID + 1 || occupation.len() < CELLS || passage.len() < CELLS {
        return Vec::new();
    }
    let altitude: Vec<Option<i32>> = (0..CELLS).map(|k| altitude_case(relief, k)).collect();
    let sous = |k: usize| {
        passage[k] != 0 && passage[k] & (P_BATI | P_TABLIER) == 0 && altitude[k].is_some_and(|h| h < plus_haute_mer)
    };
    let mut vu = vec![false; CELLS];
    let mut file: Vec<usize> = (0..CELLS)
        .filter(|&k| occupation[k] & OCC_SEA != 0 && passage[k] != 0 && passage[k] & P_TABLIER == 0)
        .collect();
    for &k in &file {
        vu[k] = true;
    }
    while let Some(k) = file.pop() {
        let (i, j) = (k % GRID, k / GRID);
        let voisins = [
            (i > 0).then(|| k - 1),
            (i + 1 < GRID).then(|| k + 1),
            (j > 0).then(|| k - GRID),
            (j + 1 < GRID).then(|| k + GRID),
        ];
        for v in voisins.into_iter().flatten() {
            if !vu[v] && sous(v) {
                vu[v] = true;
                file.push(v);
            }
        }
    }
    let mut cases: Vec<(u32, i32)> =
        (0..CELLS).filter(|&k| vu[k] && sous(k)).filter_map(|k| Some((k as u32, altitude[k]?))).collect();
    cases.sort_by_key(|&(k, h)| (h, k));
    cases
}

/// Nombre de cases de l'estran (trié par [`estran`]) sous une hauteur d'eau (cm) : elles
/// sont couvertes.
pub fn couvertes(estran: &[(u32, i32)], hauteur: i32) -> usize {
    estran.partition_point(|&(_, h)| h < hauteur)
}

/// Passage d'une case d'estran : couverte, de l'eau où le zombie marche au fond (il ne va
/// pas au-delà, G-02) ; découverte, une case à terre garde son passage de [`calculer`]
/// (`statique`), une case de mer devient de la grève (eau douce gardée : un ruisseau, qui se passe à `gue` ou non).
pub fn passage_estran(statique: u8, occupation: u8, gue: bool, couverte: bool) -> u8 {
    if couverte {
        P_ZOMBIE | P_EAU
    } else if occupation & OCC_SEA == 0 {
        statique
    } else if occupation & OCC_WATER != 0 {
        P_ZOMBIE | P_EAU | if gue { P_PIETON } else { 0 }
    } else {
        P_ZOMBIE | P_PIETON
    }
}

/// On peut poser un élément au sol sur une case de ce passage : terre où l'on marche,
/// hors de l'eau (une case fermée par une construction voisine compte aussi : le serveur
/// le sait, pas le passage de la tile).
pub fn constructible(passage: u8) -> bool {
    passage & P_PIETON != 0 && passage & P_EAU == 0
}

/// Cases constructibles d'un passage, en bits : ce que le client garde par tile.
pub fn constructibles(passage: &[u8]) -> Bitmap {
    let mut words = vec![0u64; BITMAP_LEN / 8];
    for (k, &p) in passage.iter().enumerate().take(CELLS) {
        if constructible(p) {
            words[k >> 6] |= 1 << (k & 63);
        }
    }
    Bitmap { words }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::codes::OCC_FORESHORE;

    #[test]
    fn regles() {
        let mut occ = vec![0u8; CELLS];
        occ[1] = OCC_SEA;
        occ[2] = OCC_WATER;
        occ[3] = OCC_FORESHORE;
        occ[6] = OCC_FOREIGN;
        occ[7] = OCC_SALT;
        let mut franchissable = constructibles(&vec![P_PIETON; CELLS]);
        franchissable.words[0] &= !(1 << 4);
        let mut exclues = Bitmap { words: vec![0; BITMAP_LEN / 8] };
        exclues.words[0] |= 1 << 5;
        let p = calculer(&occ, Some(&franchissable), Some(&exclues), &[], None);
        // Terre, mer (ni piéton ni zombie), eau douce, estran de la BD TOPO (de la terre), bâti,
        // hors de la zone, étranger (personne), eau salée dans les terres.
        assert_eq!(
            p[..8],
            [
                P_ZOMBIE | P_PIETON,
                P_EAU,
                P_ZOMBIE | P_EAU | P_PIETON,
                P_ZOMBIE | P_PIETON,
                P_BATI,
                P_ZOMBIE,
                0,
                P_ZOMBIE | P_EAU
            ]
        );
        let c = constructibles(&p);
        assert_eq!(
            (0..8).map(|k| c.get(k, 0)).collect::<Vec<_>>(),
            [true, false, false, true, false, false, false, false]
        );
        assert_eq!(c.count(), CELLS - 6);
        // Sans sections : tout est franchissable et dans la zone.
        assert!(calculer(&vec![0; CELLS], None, None, &[], None).iter().all(|&x| x == P_ZOMBIE | P_PIETON));
    }

    #[test]
    fn sous_un_tablier() {
        // Mer, eau douce, eau salée et mer hors de la zone sous un pont debout : de la terre ;
        // le pont détruit (plus de tabliers), de l'eau.
        let mut occ = vec![0u8; CELLS];
        occ[1] = OCC_SEA;
        occ[2] = OCC_WATER;
        occ[3] = OCC_SALT;
        occ[4] = OCC_SEA;
        let mut exclues = Bitmap { words: vec![0; BITMAP_LEN / 8] };
        exclues.words[0] |= 1 << 4;
        let debout = calculer(&occ, None, Some(&exclues), &[4, 1, 2, 3, CELLS as u32], None);
        let terre = P_ZOMBIE | P_PIETON | P_TABLIER;
        assert_eq!(debout[..5], [P_ZOMBIE | P_PIETON, terre, terre, terre, P_ZOMBIE | P_TABLIER]);
        assert!(constructible(debout[1]), "on bâtit sur un pont, comme avant");
        let detruit = calculer(&occ, None, Some(&exclues), &[], None);
        assert_eq!(detruit[..5], [P_ZOMBIE | P_PIETON, P_EAU, P_ZOMBIE | P_EAU | P_PIETON, P_ZOMBIE | P_EAU, P_EAU]);
        assert_eq!((1..5).map(|k| sans_tablier(occ[k], true)).collect::<Vec<_>>(), detruit[1..5]);
    }

    #[test]
    fn un_tablier_arrete_la_mer() {
        // La grève de `cote`, avec un pont au-dessus de la mer et de la grève (j = 10) :
        // ses cases ne sont ni une source de la mer ni de l'estran.
        let (occ, _, relief) = cote();
        let tablier: Vec<u32> = (90..130).map(|i| (10 * GRID + i) as u32).collect();
        let mut franchissable = constructibles(&vec![P_PIETON; CELLS]);
        franchissable.words[150 >> 6] &= !(1 << (150 & 63));
        let passage = calculer(&occ, Some(&franchissable), None, &tablier, None);
        let e = estran(&occ, &passage, &relief, 400);
        assert!(!e.iter().any(|&(k, _)| tablier.contains(&k)));
        assert_eq!(e.len(), 70 * GRID - 1 - 30, "moins les 30 cases de grève sous le pont");
    }

    /// Une côte : mer à l'ouest (i < 100, sans relief), grève en pente de -3 m à +7 m
    /// (i de 100 à 199), terre au-dessus ; une cuvette sous la plus haute mer, dans les
    /// terres et sans lien avec la mer (i de 300 à 309) ; un mur au pied de la grève.
    fn cote() -> (Vec<u8>, Vec<u8>, Nodes) {
        let mut occ = vec![0u8; CELLS];
        let mut relief = Nodes::new(2);
        for j in 0..=GRID {
            for i in 0..=GRID {
                relief.cm[j * (GRID + 1) + i] = match i {
                    0..=99 => NONE,
                    100..=200 => -300 + (i as i32 - 100) * 10,
                    300..=310 => -100,
                    _ => 2_000,
                };
            }
        }
        for j in 0..GRID {
            for i in 0..100 {
                occ[j * GRID + i] = OCC_SEA;
            }
        }
        let mut franchissable = constructibles(&vec![P_PIETON; CELLS]);
        // Le mur : la case (150, 0) seulement.
        franchissable.words[150 >> 6] &= !(1 << (150 & 63));
        let passage = calculer(&occ, Some(&franchissable), None, &[], None);
        (occ, passage, relief)
    }

    #[test]
    fn estran_par_le_relief() {
        let (occ, passage, relief) = cote();
        // Plus haute mer à +4 m : la grève de i = 100 à 169 (case 169 : nœuds à 390 et 400, moyenne 395).
        let e = estran(&occ, &passage, &relief, 400);
        assert_eq!(e.len(), 70 * GRID - 1, "70 colonnes, moins le mur");
        assert!(e.windows(2).all(|w| (w[0].1, w[0].0) < (w[1].1, w[1].0)));
        assert!(e.iter().all(|&(k, _)| (100..170).contains(&(k as usize % GRID))));
        assert!(!e.iter().any(|&(k, _)| k == 150), "le bâti n'est pas de l'estran");
        // La cuvette, sous la plus haute mer mais loin de la mer, n'en est pas.
        assert!(!e.iter().any(|&(k, _)| (300..310).contains(&(k as usize % GRID))));
        // Mi-marée à 0 : les cases de -3 m à 0 (i de 100 à 129) sont couvertes.
        let n = couvertes(&e, 0);
        assert!(e[..n].iter().all(|&(k, h)| h < 0 && (k as usize % GRID) < 130));
        assert_eq!(n, 30 * GRID);
        assert_eq!(couvertes(&e, i32::MIN), 0);
        assert_eq!(couvertes(&e, 400), e.len());
        // Sans relief de 2 m, pas d'estran.
        assert!(estran(&occ, &passage, &Nodes::new(4), 400).is_empty());
    }

    #[test]
    fn passage_de_l_estran() {
        let t = P_ZOMBIE | P_PIETON;
        assert_eq!(passage_estran(t, 0, true, true), P_ZOMBIE | P_EAU);
        assert_eq!(passage_estran(P_ZOMBIE, 0, true, false), P_ZOMBIE, "une case à terre garde son passage");
        assert_eq!(passage_estran(P_EAU, OCC_SEA, true, false), P_ZOMBIE | P_PIETON);
        let ruisseau = |gue| passage_estran(P_EAU, OCC_SEA | OCC_WATER, gue, false);
        assert_eq!([true, false].map(ruisseau), [P_ZOMBIE | P_EAU | P_PIETON, P_ZOMBIE | P_EAU]);
    }

    #[test]
    fn on_passe_a_gue_les_seuls_cours_d_eau_etroits() {
        let mut occ = vec![0u8; CELLS];
        for t in 0..GRID {
            // Un ruisseau de 2 m en biais, un canal de 4 m et un fleuve de 40 m d'ouest en est ; un fossé au bord de la
            // tile, dont l'autre rive est chez la voisine.
            occ[t * GRID + t] = OCC_WATER;
            for j in [100, 101].into_iter().chain(300..320) {
                occ[j * GRID + t] = OCC_WATER;
            }
            occ[t * GRID + GRID - 1] = OCC_WATER;
        }
        let g = gues(&occ, 6.0);
        assert!(g.get(50, 50) && g.get(250, 250), "le ruisseau");
        assert!(g.get(400, 100) && g.get(400, 101), "le canal");
        assert!((300..320).all(|j| !g.get(400, j)), "le fleuve");
        assert!(!g.get(GRID - 1, 200) && !g.get(400, 200), "ni le bord de la tile, ni la terre");
        assert!(!gues(&occ, 3.0).get(400, 100), "un gué plus court");
        // Les piétons y passent, lentement ; ailleurs, les zombies seuls.
        let p = calculer(&occ, None, None, &[], Some(&g));
        assert_eq!(p[100 * GRID + 400], P_ZOMBIE | P_EAU | P_PIETON);
        assert_eq!(p[310 * GRID + 400], P_ZOMBIE | P_EAU);
        assert_eq!(sans_tablier(OCC_WATER, false), P_ZOMBIE | P_EAU);
        assert_eq!([OCC_WATER, OCC_WATER | OCC_SEA, OCC_SALT, 0].map(eau_douce), [true, false, false, false]);
    }
}
