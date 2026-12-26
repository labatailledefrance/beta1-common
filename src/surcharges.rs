//! Bâtiments d'une tile retouchés par les mods et le scénario (B-02, G-06), au chargement.
//!
//! La chaîne ignore les mods : une même publication sert à tous, et ce que
//! [`Batiments`](crate::catalogue::Batiments) y change s'applique ici, de la même façon au serveur et
//! au client. L'ordre compte :
//!
//! 1. [`Retouche::batiments`] ôte et ajoute à la liste des bâtiments : le rang d'un bâtiment, qu'un
//!    message désigne, est celui de la liste retouchée ;
//! 2. [`Retouche::batir`] ferme les cases des bâtiments ajoutés, et y ôte la végétation ; les arbres et
//!    les épaves se sèment après, sur une carte que serveur et client ont tous deux ;
//! 3. [`Retouche::degager`] rouvre celles des bâtiments supprimés, puis recalcule la zone accessible et
//!    les portes que ces changements touchent.
//!
//! Un bâtiment supprimé dont l'emprise déborde sur la tile voisine n'y est connu que de qui a lu sa
//! tile ([`Retouches::deborder`]) : le serveur le fait ; le client, qui ne simule rien, s'en passe.

use std::collections::BTreeMap;

use crate::batiment;
use crate::catalogue::{BatimentAjoute, Batiments};
use crate::geo::{TILE_SIZE, TileId};
use crate::tile::QUANT;
use crate::tile::codes::{OCC_FOREIGN, OCC_SALT, OCC_SEA, OCC_WATER, UNKNOWN};
use crate::tile::sections::{BITMAP_LEN, Bitmap, Building, CELLS, GRID, Polygon};

/// Premier identifiant d'un bâtiment ajouté : au-delà de tous ceux de la BD TOPO.
pub const AJOUTE: u64 = 1 << 48;
/// Quartet bas de l'occupation : la végétation.
const VEGETATION: u8 = 0x0f;
/// Une porte est touchée si un changement est à moins de cette distance (m) de son bâtiment.
const PRES: f32 = 10.0;
/// Distance (m) de la porte à la case où l'on arrive en sortant.
const SEUIL: f32 = 2.0;
/// Côté (m) d'une case.
const CASE: f32 = TILE_SIZE / GRID as f32;

/// Ce qui change dans une tile.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Retouche {
    /// Bâtiments supprimés, triés.
    pub supprimes: Vec<u64>,
    /// Bâtiments ajoutés, identifiants croissants à partir d'[`AJOUTE`].
    pub ajoutes: Vec<Building>,
    /// Bâtiments endommagés, triés, ajoutés compris : barre de vie déjà perdue (sur 255).
    pub endommages: Vec<(u64, u8)>,
    /// Emprises des bâtiments ajoutés d'une tile voisine qui débordent sur celle-ci.
    ajoutes_voisins: Vec<Polygon>,
    /// Emprises des bâtiments supprimés d'une tile voisine qui débordent sur celle-ci.
    supprimes_voisins: Vec<Polygon>,
}

/// Ce qui change, par tile.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Retouches(BTreeMap<TileId, Retouche>);

/// Ce qui, dans une tile, dépend de ses bâtiments (cases de 2 m).
#[derive(Debug, Clone, PartialEq)]
pub struct Grilles {
    /// Occupation du sol.
    pub occupation: Vec<u8>,
    /// Cases franchissables ; `None` : toutes.
    pub franchissable: Option<Bitmap>,
    /// Cases hors de la zone accessible ; `None` : aucune.
    pub exclues: Option<Bitmap>,
}

impl Retouches {
    /// Tout ce que `changes` change, dans l'ordre : le même au serveur et au client.
    pub fn new<'a>(changes: impl IntoIterator<Item = &'a Batiments>) -> Retouches {
        let mut v = Retouches::default();
        let mut id = AJOUTE;
        for x in changes {
            for b in &x.supprimes {
                v.0.entry(b.tile).or_default().supprimes.push(b.batiment);
            }
            for (b, perte) in &x.endommages {
                v.0.entry(b.tile).or_default().endommages.push((b.batiment, *perte));
            }
            for b in &x.ajoutes {
                let bat = construire(b, id);
                for (t, emprise) in debords(b.tile, &bat) {
                    v.0.entry(t).or_default().ajoutes_voisins.push(emprise);
                }
                let r = v.0.entry(b.tile).or_default();
                if b.perte > 0 {
                    r.endommages.push((id, b.perte));
                }
                r.ajoutes.push(bat);
                id += 1;
            }
        }
        for r in v.0.values_mut() {
            r.supprimes.sort_unstable();
            r.supprimes.dedup();
            // Endommagé deux fois : le pire des deux.
            r.endommages.sort_unstable_by_key(|&(b, perte)| (b, std::cmp::Reverse(perte)));
            r.endommages.dedup_by_key(|x| x.0);
        }
        v
    }

    /// Rien ne change nulle part.
    pub fn est_vide(&self) -> bool {
        self.0.is_empty()
    }

    /// Ce qui change dans la tile `t`.
    pub fn de(&self, t: TileId) -> Option<&Retouche> {
        self.0.get(&t)
    }

    /// Tiles touchées, et ce qui y change.
    pub fn iter(&self) -> impl Iterator<Item = (TileId, &Retouche)> {
        self.0.iter().map(|(t, r)| (*t, r))
    }

    /// Les bâtiments `bats` de la tile `t`, supprimés, libèrent aussi ce qu'ils couvrent chez ses voisines.
    pub fn deborder(&mut self, t: TileId, bats: &[Building]) {
        for (voisine, emprise) in bats.iter().flat_map(|b| debords(t, b)) {
            self.0.entry(voisine).or_default().supprimes_voisins.push(emprise);
        }
    }
}

/// Le bâtiment ajouté `b`, comme la BD TOPO le décrirait.
fn construire(b: &BatimentAjoute, id: u64) -> Building {
    let metres = |v: i32| (f64::from(v) / QUANT) as f32;
    let contour: Vec<[f32; 2]> = b.contour.iter().map(|p| p.map(metres)).collect();
    let (k, n) = (usize::from(b.porte), contour.len());
    let porte = contour.get(k).map(|a| milieu(*a, contour[(k + 1) % n]));
    Building {
        id,
        nature: b.nature,
        usage1: b.usage,
        usage2: UNKNOWN,
        light: b.leger,
        height_dm: Some(u32::from(b.hauteur_dm)),
        floors: Some(u32::from(b.etages)),
        dwellings: Some(u32::from(b.logements)),
        roof_dm: Some(u32::from(b.toit_dm)),
        materials: None,
        door: porte.map(|abscisse| (k as u32, abscisse)),
        polygons: vec![vec![contour]],
    }
}

/// Abscisse du milieu du côté `a`-`b`, comme la chaîne la range (huitièmes de m).
fn milieu(a: [f32; 2], b: [f32; 2]) -> u32 {
    (longueur(a, b) * 4.0).round() as u32
}

/// `sqrt` est exact partout ; `hypot` dépend de la bibliothèque mathématique du système.
fn longueur(a: [f32; 2], b: [f32; 2]) -> f32 {
    let d = [b[0] - a[0], b[1] - a[1]];
    (d[0] * d[0] + d[1] * d[1]).sqrt()
}

/// Boîte de ces emprises : coins sud-ouest et nord-est ; `None` : rien.
fn boite<'a>(emprises: impl IntoIterator<Item = &'a Polygon>) -> Option<[[f32; 2]; 2]> {
    let mut points = emprises.into_iter().filter_map(|p| p.first()).flatten();
    let p = *points.next()?;
    Some(points.fold([p, p], |[a, c], q| [[a[0].min(q[0]), a[1].min(q[1])], [c[0].max(q[0]), c[1].max(q[1])]]))
}

/// Les emprises de `b`, bâtiment de la tile `t`, vues des tiles voisines qu'elles touchent.
fn debords(t: TileId, b: &Building) -> Vec<(TileId, Polygon)> {
    let demi = TILE_SIZE / 2.0;
    let mut v = Vec::new();
    for emprise in &b.polygons {
        let Some([bas, haut]) = boite([emprise]) else { continue };
        for (dx, dy) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))).filter(|d| *d != (0, 0)) {
            let d = [dx as f32 * TILE_SIZE, dy as f32 * TILE_SIZE];
            if (0..2).all(|k| bas[k] - d[k] < demi && haut[k] - d[k] > -demi) {
                let ici = emprise.iter().map(|r| r.iter().map(|p| [p[0] - d[0], p[1] - d[1]]).collect()).collect();
                v.push((TileId { ix: t.ix.wrapping_add(dx), iy: t.iy.wrapping_add(dy) }, ici));
            }
        }
    }
    v
}

/// `p` est dans l'emprise (règle pair-impair, comme la chaîne).
fn dedans(emprise: &Polygon, p: [f64; 2]) -> bool {
    let mut d = false;
    for anneau in emprise {
        for (k, a) in anneau.iter().enumerate() {
            let (a, b) = (a.map(f64::from), anneau[(k + 1) % anneau.len()].map(f64::from));
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                d = !d;
            }
        }
    }
    d
}

/// Carrés de 1 m de la case (`i`, `j`) dont le centre est dans une de ces emprises. La chaîne en ferme une
/// case dès trois : libre si au moins deux le sont.
fn couverts(emprises: &[&Polygon], i: usize, j: usize) -> usize {
    let coin = [i, j].map(|v| v as f64 * f64::from(CASE) - f64::from(TILE_SIZE) / 2.0);
    [[0.5, 0.5], [1.5, 0.5], [0.5, 1.5], [1.5, 1.5]]
        .into_iter()
        .filter(|d| emprises.iter().any(|e| dedans(e, [coin[0] + d[0], coin[1] + d[1]])))
        .count()
}

/// Cases que touche la boîte de `emprise`, dans la tile.
fn cases(emprise: &Polygon) -> impl Iterator<Item = (usize, usize)> + use<> {
    let indice = |v: f32| ((v + TILE_SIZE / 2.0) / CASE).floor().clamp(0.0, (GRID - 1) as f32) as usize;
    let bornes = boite([emprise]).filter(|[bas, haut]| {
        let demi = TILE_SIZE / 2.0;
        (0..2).all(|k| bas[k] < demi && haut[k] > -demi)
    });
    bornes.into_iter().flat_map(move |[bas, haut]| {
        (indice(bas[1])..=indice(haut[1])).flat_map(move |j| (indice(bas[0])..=indice(haut[0])).map(move |i| (i, j)))
    })
}

/// Grille dont toutes les cases valent `oui`.
fn grille(oui: bool) -> Bitmap {
    let mut b = Bitmap { words: vec![0; BITMAP_LEN / 8] };
    (0..CELLS).filter(|_| oui).for_each(|k| mettre(&mut b, k, true));
    b
}

fn mettre(b: &mut Bitmap, k: usize, oui: bool) {
    let bit = 1u64 << (k & 63);
    if let Some(m) = b.words.get_mut(k >> 6) {
        *m = if oui { *m | bit } else { *m & !bit };
    }
}

fn lu(b: Option<&Bitmap>, k: usize, sinon: bool) -> bool {
    b.map_or(sinon, |b| b.words.get(k >> 6).is_some_and(|m| m >> (k & 63) & 1 == 1))
}

/// Retouche une tile : ses bâtiments `bats`, tels que la publication les range, et ce qui en dépend. `semer` est appelé
/// quand les bâtiments ajoutés sont là et que ceux qu'on supprime n'ont pas encore rendu leurs cases : ce qu'on y
/// sème (arbres, épaves) est le même au serveur et au client. Rend ce qu'il a semé, et le nombre de cases accessibles
/// que la retouche enferme.
pub fn appliquer<T>(
    retouche: Option<&Retouche>,
    bats: &mut Vec<Building>,
    g: &mut Grilles,
    semer: impl FnOnce(&Grilles) -> T,
) -> (T, usize) {
    let Some(r) = retouche else { return (semer(g), 0) };
    let publiees = g.franchissable.clone();
    let otes = r.batiments(bats);
    r.batir(g);
    let semes = semer(g);
    let enfermees = r.degager(g, publiees.as_ref(), bats, &otes);
    (semes, enfermees)
}

impl Grilles {
    /// Ni la mer, ni l'étranger.
    fn terre(&self, k: usize) -> bool {
        self.occupation.get(k).is_some_and(|&o| o != OCC_FOREIGN && o & OCC_SEA == 0)
    }

    /// On y circule, à terre : la case que la chaîne compte dans une zone.
    fn a_terre(&self, k: usize) -> bool {
        self.terre(k) && lu(self.franchissable.as_ref(), k, true)
    }

    /// On y arrive à pied sec depuis la zone accessible.
    fn praticable(&self, k: usize) -> bool {
        let eau = self.occupation.get(k).is_some_and(|o| o & (OCC_WATER | OCC_SALT) != 0);
        self.a_terre(k) && !eau && !lu(self.exclues.as_ref(), k, false)
    }
}

/// Étiquette d'une case hors de tout ensemble.
const HORS: u32 = u32::MAX;

/// Étiquettes des cases `retenue`s, par ensembles d'un seul tenant (4 voisins, comme la chaîne), et le nombre de
/// ces ensembles ; [`HORS`] ailleurs.
fn ensembles(retenue: impl Fn(usize) -> bool) -> (Vec<u32>, usize) {
    let (mut v, mut n, mut pile) = (vec![HORS; CELLS], 0, Vec::new());
    for depart in 0..CELLS {
        if v[depart] != HORS || !retenue(depart) {
            continue;
        }
        v[depart] = n;
        pile.push(depart);
        while let Some(k) = pile.pop() {
            for q in voisines(k).into_iter().flatten() {
                if v[q] == HORS && retenue(q) {
                    v[q] = n;
                    pile.push(q);
                }
            }
        }
        n += 1;
    }
    (v, n as usize)
}

/// Les quatre cases voisines, dans la tile.
fn voisines(k: usize) -> [Option<usize>; 4] {
    let (i, j) = (k % GRID, k / GRID);
    [(i > 0).then(|| k - 1), (i + 1 < GRID).then(|| k + 1), (j > 0).then(|| k - GRID), (j + 1 < GRID).then(|| k + GRID)]
}

/// La case touche le bord de la tile : sa zone continue chez la voisine.
fn au_bord(k: usize) -> bool {
    voisines(k).iter().any(Option::is_none)
}

impl Retouche {
    /// Ôte et ajoute à la liste des bâtiments de la tile ; rend ceux qu'elle ôte.
    pub fn batiments(&self, bats: &mut Vec<Building>) -> Vec<Building> {
        let (otes, mut gardes): (Vec<_>, Vec<_>) =
            std::mem::take(bats).into_iter().partition(|b| self.supprimes.binary_search(&b.id).is_ok());
        gardes.extend(self.ajoutes.iter().cloned());
        *bats = gardes;
        otes
    }

    /// Ferme les cases des bâtiments ajoutés, et ôte la végétation qu'ils touchent.
    pub fn batir(&self, g: &mut Grilles) {
        for emprise in self.ajoutes.iter().flat_map(|b| &b.polygons).chain(&self.ajoutes_voisins) {
            for (i, j) in cases(emprise) {
                let (k, n) = (j * GRID + i, couverts(&[emprise], i, j));
                if let Some(o) = g.occupation.get_mut(k).filter(|o| n > 0 && **o != OCC_FOREIGN) {
                    *o &= !VEGETATION;
                }
                if n >= 3 {
                    let f = g.franchissable.get_or_insert_with(|| grille(true));
                    mettre(f, k, false);
                }
            }
        }
    }

    /// Rouvre les cases des bâtiments ôtés (`otes`, de [`Retouche::batiments`]), puis recalcule la zone
    /// accessible et les portes des bâtiments `bats` que les changements touchent. `avant` : les cases franchissables
    /// de la publication. Rend le nombre de cases accessibles que la retouche enferme.
    pub fn degager(&self, g: &mut Grilles, avant: Option<&Bitmap>, bats: &mut [Building], otes: &[Building]) -> usize {
        let retirees: Vec<&Polygon> = otes.iter().flat_map(|b| &b.polygons).chain(&self.supprimes_voisins).collect();
        if retirees.is_empty() && self.ajoutes.is_empty() && self.ajoutes_voisins.is_empty() {
            return 0;
        }
        for &emprise in &retirees {
            let autour: Vec<&Polygon> = bats
                .iter()
                .flat_map(|b| &b.polygons)
                .chain(&self.ajoutes_voisins)
                .filter(|e| se_touchent([emprise], [*e], 0.0))
                .collect();
            let avec: Vec<&Polygon> = autour.iter().chain(&retirees).copied().collect();
            for (i, j) in cases(emprise) {
                let k = j * GRID + i;
                if !lu(g.franchissable.as_ref(), k, true) && couverts(&avec, i, j) >= 3 && couverts(&autour, i, j) < 3 {
                    g.franchissable.iter_mut().for_each(|f| mettre(f, k, true));
                }
            }
        }
        let enfermees = rezoner(g, avant);
        let changees: Vec<&Polygon> =
            self.ajoutes.iter().flat_map(|b| &b.polygons).chain(&self.ajoutes_voisins).chain(retirees).collect();
        // Les portes des bâtiments ajoutés aussi : la leur peut donner sur un mur.
        for b in
            bats.iter_mut().filter(|b| b.door.is_some() && se_touchent(&b.polygons, changees.iter().copied(), PRES))
        {
            rouvrir_porte(b, g);
        }
        enfermees
    }
}

/// Les boîtes de ces emprises sont à moins de `d` m, sur chaque axe.
fn se_touchent<'a>(a: impl IntoIterator<Item = &'a Polygon>, b: impl IntoIterator<Item = &'a Polygon>, d: f32) -> bool {
    let Some([bas, haut]) = boite(a) else { return false };
    b.into_iter().filter_map(|e| boite([e])).any(|[x, y]| (0..2).all(|k| bas[k] - d <= y[k] && haut[k] + d >= x[k]))
}

/// Recalcule la zone accessible, dans la tile seule. Un ensemble de cases d'un seul tenant est accessible s'il
/// touche une case qui l'était **et** qu'il rejoint encore le bord de la tile par l'une d'elles, ou, pour une
/// zone qui ne le touchait pas (une île), qu'il en garde la plus grande part. Une cour que l'on ouvre le devient,
/// une rue que l'on bouche aux deux bouts ne l'est plus. Rend le nombre de cases accessibles enfermées.
fn rezoner(g: &mut Grilles, avant: Option<&Bitmap>) -> usize {
    let ici: &Grilles = g;
    let (zones, nb_zones) = ensembles(|k| ici.terre(k) && lu(avant, k, true) && !lu(ici.exclues.as_ref(), k, false));
    let (ensembles, nb) = ensembles(|k| ici.a_terre(k));
    let mut ouverte = vec![false; nb_zones];
    let mut accessible = vec![false; nb];
    // Cases de chaque zone fermée sur elle-même que garde chaque ensemble.
    let mut parts: BTreeMap<(u32, u32), usize> = BTreeMap::new();
    for k in (0..CELLS).filter(|&k| zones[k] != HORS && au_bord(k)) {
        ouverte[zones[k] as usize] = true;
        if ensembles[k] != HORS {
            accessible[ensembles[k] as usize] = true;
        }
    }
    for k in (0..CELLS).filter(|&k| zones[k] != HORS && ensembles[k] != HORS && !ouverte[zones[k] as usize]) {
        *parts.entry((zones[k], ensembles[k])).or_default() += 1;
    }
    let mut meilleures: BTreeMap<u32, (usize, u32)> = BTreeMap::new();
    for ((zone, ensemble), n) in parts {
        let m = meilleures.entry(zone).or_insert((n, ensemble));
        if n > m.0 {
            *m = (n, ensemble);
        }
    }
    for (_, ensemble) in meilleures.into_values() {
        accessible[ensemble as usize] = true;
    }
    let mut exclues = grille(false);
    let mut enfermees = 0;
    for k in (0..CELLS).filter(|&k| ensembles[k] != HORS && !accessible[ensembles[k] as usize]) {
        mettre(&mut exclues, k, true);
        enfermees += usize::from(zones[k] != HORS);
    }
    g.exclues = (exclues.count() > 0).then_some(exclues);
    enfermees
}

/// Laisse sa porte à `b` si l'on peut encore en sortir ; sinon, la met au milieu du côté le plus proche d'où
/// l'on sort. Aucun : elle reste, et le bâtiment est fermé.
fn rouvrir_porte(b: &mut Building, g: &Grilles) {
    let Some(porte) = batiment::point_de_porte(b) else { return };
    let libre = |[x, y]: [f32; 2]| {
        let (i, j) = (((x + TILE_SIZE / 2.0) / CASE).floor(), ((y + TILE_SIZE / 2.0) / CASE).floor());
        let cases = 0.0..GRID as f32;
        cases.contains(&i) && cases.contains(&j) && g.praticable(j as usize * GRID + i as usize)
    };
    let dans_un_mur = |p: [f32; 2]| b.polygons.iter().any(|e| dedans(e, p.map(f64::from)));
    // Devant le point `p` du côté `a`-`c` : du côté qui n'est pas dans le bâtiment.
    let sort = |p: [f32; 2], a: [f32; 2], c: [f32; 2]| {
        let l = longueur(a, c);
        let n = [(c[1] - a[1]) / l, (a[0] - c[0]) / l];
        let devant = [1.0, -1.0].map(|s| [p[0] + s * SEUIL * n[0], p[1] + s * SEUIL * n[1]]);
        l >= 1.0 && devant.into_iter().any(|q| !dans_un_mur(q) && libre(q))
    };
    let mut meilleure: Option<(f32, (u32, u32))> = None;
    let mut rang = 0;
    for anneau in b.polygons.iter().filter_map(|p| p.first()) {
        for (k, a) in anneau.iter().enumerate() {
            let (c, ici) = (anneau[(k + 1) % anneau.len()], rang + k as u32);
            if b.door.is_some_and(|(cote, _)| cote == ici) && sort(porte, *a, c) {
                return;
            }
            let p = [(a[0] + c[0]) / 2.0, (a[1] + c[1]) / 2.0];
            let d = longueur(p, porte);
            if meilleure.is_none_or(|(m, _)| d < m) && sort(p, *a, c) {
                meilleure = Some((d, (ici, milieu(*a, c))));
            }
        }
        rang += anneau.len() as u32;
    }
    if let Some((_, porte)) = meilleure {
        b.door = Some(porte);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::BatimentDesigne;

    const A: TileId = TileId { ix: 146, iy: 6837 };
    const EST: TileId = TileId { ix: 147, iy: 6837 };

    /// Emprise de `[x0, x1] × [y0, y1]` (m).
    fn rectangle([x0, x1]: [f32; 2], [y0, y1]: [f32; 2]) -> Polygon {
        vec![vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]]
    }

    /// Bâtiment de la BD TOPO, sa porte au milieu de son côté sud.
    fn maison(id: u64, x: [f32; 2], y: [f32; 2]) -> Building {
        Building {
            id,
            nature: 0,
            usage1: 0,
            usage2: UNKNOWN,
            light: false,
            height_dm: Some(60),
            floors: Some(2),
            dwellings: None,
            roof_dm: None,
            materials: None,
            door: Some((0, ((x[1] - x[0]) * 4.0) as u32)),
            polygons: vec![rectangle(x, y)],
        }
    }

    /// Bâtiment ajouté dans `tile`, sa porte au sud.
    fn ajout(tile: TileId, [x0, x1]: [i32; 2], [y0, y1]: [i32; 2]) -> BatimentAjoute {
        BatimentAjoute {
            tile,
            contour: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(|p| p.map(|v| v * 16)).to_vec(),
            porte: 0,
            nature: 0,
            usage: 0,
            leger: false,
            hauteur_dm: 60,
            toit_dm: 0,
            etages: 2,
            logements: 1,
            perte: 0,
        }
    }

    /// Une tile de lande, fermée sous `bats`, comme la chaîne la publie.
    fn lande(bats: &[Building]) -> Grilles {
        let (mut f, murs) = (grille(true), bats.iter().flat_map(|b| &b.polygons).collect::<Vec<_>>());
        for (i, j) in murs.iter().flat_map(|e| cases(e)).filter(|&(i, j)| couverts(&murs, i, j) >= 3) {
            mettre(&mut f, j * GRID + i, false);
        }
        Grilles { occupation: vec![6; CELLS], franchissable: Some(f), exclues: None }
    }

    /// Case de la position (m).
    fn case([x, y]: [f32; 2]) -> usize {
        ((y + 500.0) / CASE) as usize * GRID + ((x + 500.0) / CASE) as usize
    }

    /// Applique `r` à la tile de lande bâtie de `bats` : ce qu'elle devient, et les cases enfermées.
    fn appliquer(r: &Retouche, bats: &mut Vec<Building>) -> (Grilles, usize) {
        appliquer_a(r, bats, lande(bats))
    }

    fn appliquer_a(r: &Retouche, bats: &mut Vec<Building>, mut g: Grilles) -> (Grilles, usize) {
        let ((), enfermees) = super::appliquer(Some(r), bats, &mut g, |_| ());
        (g, enfermees)
    }

    fn retouches(b: Batiments) -> Retouches {
        Retouches::new([&b])
    }

    fn designe(batiment: u64) -> BatimentDesigne {
        BatimentDesigne { tile: A, batiment }
    }

    #[test]
    fn liste_retouchee() {
        let mod_ =
            Batiments { supprimes: vec![designe(2)], endommages: vec![(designe(3), 40)], ..Batiments::default() };
        let scenario = Batiments {
            supprimes: vec![designe(2), designe(9)],
            ajoutes: vec![
                BatimentAjoute { perte: 255, ..ajout(A, [100, 110], [0, 10]) },
                ajout(EST, [0, 10], [0, 10]),
                ajout(A, [200, 210], [0, 10]),
            ],
            endommages: vec![(designe(1), 7), (designe(3), 90)],
        };
        let r = Retouches::new([&mod_, &scenario]);
        assert_eq!(r.iter().map(|(t, _)| t).collect::<Vec<_>>(), [A, EST]);
        let a = r.de(A).unwrap();
        // Un bâtiment effondré d'avance ; le pire des deux dégâts du 3.
        assert_eq!(a.endommages, [(1, 7), (3, 90), (AJOUTE, 255)]);
        let mut bats = [1, 2, 3].map(|k| maison(k, [k as f32 * 20.0, k as f32 * 20.0 + 10.0], [0.0, 10.0])).to_vec();
        let otes = a.batiments(&mut bats);
        assert_eq!(otes.iter().map(|b| b.id).collect::<Vec<_>>(), [2]);
        // Ceux qu'on ajoute viennent après, dans l'ordre, leurs identifiants uniques dans le monde.
        assert_eq!(bats.iter().map(|b| b.id).collect::<Vec<_>>(), [1, 3, AJOUTE, AJOUTE + 2]);
        assert_eq!(bats[2].polygons, [rectangle([100.0, 110.0], [0.0, 10.0])]);
        assert_eq!(batiment::point_de_porte(&bats[2]), Some([105.0, 0.0]));
        assert!(r.de(TileId { ix: 0, iy: 0 }).is_none());
    }

    #[test]
    fn ajout_ferme_ses_cases_et_celles_de_la_voisine() {
        let r = retouches(Batiments { ajoutes: vec![ajout(A, [480, 520], [0, 20])], ..Batiments::default() });
        let (g, enfermees) = appliquer(r.de(A).unwrap(), &mut Vec::new());
        assert_eq!(enfermees, 0);
        let f = g.franchissable.as_ref().unwrap();
        assert_eq!(CELLS - f.count(), 10 * 10, "moitié du bâtiment");
        assert!(!lu(Some(f), case([490.0, 10.0]), true) && lu(Some(f), case([470.0, 10.0]), true));
        // Ni arbre ni lande dans le bâtiment.
        assert_eq!((g.occupation[case([490.0, 10.0])], g.occupation[case([470.0, 10.0])]), (0, 6));
        // L'autre moitié, chez la voisine, qui n'a pas d'autre bâtiment ; sa grille est créée au besoin.
        let voisine = r.de(EST).unwrap();
        assert!(voisine.ajoutes.is_empty());
        let nue = Grilles { franchissable: None, ..lande(&[]) };
        let (g, _) = appliquer_a(voisine, &mut Vec::new(), nue);
        assert_eq!(CELLS - g.franchissable.as_ref().unwrap().count(), 10 * 10);
        assert!(!lu(g.franchissable.as_ref(), case([-490.0, 10.0]), true));
        // À l'étranger, rien ne pousse et rien ne se défriche.
        let mut etranger = Grilles { occupation: vec![OCC_FOREIGN; CELLS], franchissable: None, exclues: None };
        r.de(A).unwrap().batir(&mut etranger);
        assert!(etranger.occupation.iter().all(|&o| o == OCC_FOREIGN));
    }

    #[test]
    fn suppression_rouvre_sans_toucher_au_voisin() {
        // Deux maisons mitoyennes, le mur commun au milieu d'une case.
        let mut bats = vec![maison(1, [0.0, 11.0], [0.0, 10.0]), maison(2, [11.0, 20.0], [0.0, 10.0])];
        let r = retouches(Batiments { supprimes: vec![designe(1)], ..Batiments::default() });
        let mut g = lande(&bats);
        // Ce qu'on sème voit encore la maison : le client ne sait pas toujours quelles cases elle rend.
        let (murs, _) =
            super::appliquer(r.de(A), &mut bats, &mut g, |g| !lu(g.franchissable.as_ref(), case([5.0, 5.0]), true));
        assert!(murs);
        assert_eq!(bats.len(), 1);
        let f = g.franchissable.as_ref();
        assert!(lu(f, case([5.0, 5.0]), false) && !lu(f, case([15.0, 5.0]), true));
        assert_eq!(CELLS - f.unwrap().count(), 4 * 5, "la maison qui reste, moins sa demi-case");
        assert!(g.exclues.is_none());
    }

    #[test]
    fn suppression_chez_la_voisine() {
        let hangar = maison(7, [470.0, 530.0], [0.0, 20.0]);
        let mut r = retouches(Batiments { supprimes: vec![designe(7)], ..Batiments::default() });
        assert!(r.de(EST).is_none(), "sans avoir lu la tile, on ne sait pas qu'il déborde");
        r.deborder(A, std::slice::from_ref(&hangar));
        let debord = Building { polygons: vec![rectangle([-530.0, -470.0], [0.0, 20.0])], ..hangar };
        let (g, _) = appliquer_a(r.de(EST).unwrap(), &mut Vec::new(), lande(&[debord]));
        assert_eq!(g.franchissable.map(|f| f.count()), Some(CELLS));
    }

    /// Quatre ailes autour d'une cour de 20 m, d'identifiants 1 (sud), 2 (nord), 3 (ouest), 4 (est).
    fn cloitre() -> Vec<Building> {
        vec![
            maison(1, [0.0, 40.0], [0.0, 10.0]),
            maison(2, [0.0, 40.0], [30.0, 40.0]),
            maison(3, [0.0, 10.0], [10.0, 30.0]),
            maison(4, [30.0, 40.0], [10.0, 30.0]),
        ]
    }

    #[test]
    fn cour_ouverte_par_une_suppression() {
        let mut bats = cloitre();
        let mut g = lande(&bats);
        let mut cour = grille(false);
        cases(&rectangle([11.0, 29.0], [11.0, 29.0])).for_each(|(i, j)| mettre(&mut cour, j * GRID + i, true));
        g.exclues = Some(cour);
        let r = retouches(Batiments { supprimes: vec![designe(1)], ..Batiments::default() });
        let (g, enfermees) = appliquer_a(r.de(A).unwrap(), &mut bats, g);
        assert_eq!(enfermees, 0);
        assert!(g.exclues.is_none(), "la cour donne sur la lande");
        assert!(lu(g.franchissable.as_ref(), case([20.0, 5.0]), false));
    }

    #[test]
    fn cour_fermee_par_un_ajout() {
        // Un U ouvert au sud ; on le ferme.
        let mut bats = cloitre().split_off(1);
        let r = retouches(Batiments { ajoutes: vec![ajout(A, [0, 40], [0, 10])], ..Batiments::default() });
        let (g, enfermees) = appliquer(r.de(A).unwrap(), &mut bats);
        assert_eq!(enfermees, 10 * 10);
        assert_eq!(g.exclues.as_ref().map(Bitmap::count), Some(100));
        assert!(lu(g.exclues.as_ref(), case([20.0, 20.0]), false));
        // Une île coupée en deux : la plus grande part reste accessible.
        let mut ile = lande(&[]);
        for (k, o) in ile.occupation.iter_mut().enumerate() {
            let (i, j) = (k % GRID, k / GRID);
            *o = if (200..300).contains(&i) && (200..220).contains(&j) { 0 } else { OCC_SEA };
        }
        let mur = retouches(Batiments { ajoutes: vec![ajout(A, [-60, -40], [-110, -50])], ..Batiments::default() });
        let (g, enfermees) = appliquer_a(mur.de(A).unwrap(), &mut Vec::new(), ile);
        assert_eq!(enfermees, 20 * 20, "le bout ouest, de 40 m");
        assert!(!lu(g.exclues.as_ref(), case([0.0, -80.0]), true));
    }

    #[test]
    fn porte_deplacee_quand_un_mur_la_bouche() {
        let mut bats = vec![maison(1, [0.0, 20.0], [0.0, 10.0]), maison(2, [300.0, 320.0], [0.0, 10.0])];
        let avant = bats.clone();
        // Contre le côté sud, celui de la porte.
        let r = retouches(Batiments { ajoutes: vec![ajout(A, [-10, 30], [-20, 0])], ..Batiments::default() });
        appliquer(r.de(A).unwrap(), &mut bats);
        assert_eq!(bats[0].door.map(|(cote, _)| cote), Some(2), "le nord, le plus proche");
        assert_eq!(batiment::point_de_porte(&bats[0]), Some([10.0, 10.0]));
        assert_eq!(bats[1], avant[1], "loin du mur, rien ne change");
        assert_eq!(batiment::point_de_porte(&bats[2]), Some([10.0, -20.0]), "celle du bâtiment ajouté donne au sud");
        // Assez de place devant : elle reste.
        let mut bats = avant.clone();
        let r = retouches(Batiments { ajoutes: vec![ajout(A, [-10, 30], [-20, -6])], ..Batiments::default() });
        appliquer(r.de(A).unwrap(), &mut bats);
        assert_eq!(bats[0], avant[0]);
        // Aucune issue : elle reste aussi, et le bâtiment est fermé.
        let mut bats = avant[..1].to_vec();
        let mur = |x, y| ajout(A, x, y);
        let r = retouches(Batiments {
            ajoutes: vec![
                mur([-10, 30], [-20, 0]),
                mur([-10, 30], [10, 30]),
                mur([-10, 0], [0, 10]),
                mur([20, 30], [0, 10]),
            ],
            ..Batiments::default()
        });
        appliquer(r.de(A).unwrap(), &mut bats);
        assert_eq!(bats[0], avant[0]);
    }

    #[test]
    fn degats_seuls_ne_touchent_a_rien() {
        let mut bats = cloitre();
        let r = retouches(Batiments { endommages: vec![(designe(1), 200)], ..Batiments::default() });
        let g = lande(&bats);
        let (apres, enfermees) = appliquer_a(r.de(A).unwrap(), &mut bats, g.clone());
        assert_eq!((apres, enfermees, bats), (g, 0, cloitre()));
    }
}
