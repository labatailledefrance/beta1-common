//! Axe d'une piste d'après son emprise (B-07).
//!
//! L'emprise de la BD TOPO n'est souvent pas la piste seule : ses bretelles, ses voies de circulation et
//! ses parkings y sont fondus, et l'herbe entre eux y fait des trous. La piste s'y reconnaît à ses deux
//! **grands côtés** : droits, parallèles, avec du revêtement entre les deux. Des arêtes alignées font un
//! même côté, qu'une bretelle interrompt sans le finir. Parmi les paires de côtés, celle qui en a le plus
//! long l'emporte, à largeur égale : une voie de circulation est aussi longue que sa piste, mais plus
//! étroite. Une emprise ne donne qu'une piste, même quand deux s'y croisent.

use super::Piste;
use crate::tile::sections::Ring;

type Point = [f32; 2];

/// Largeur d'une piste (m), d'un grand côté à l'autre.
const LARGEUR: [f32; 2] = [12.0, 100.0];
/// Largeur (m) d'une piste de gros porteur : au-delà, plus large ne vaut pas mieux.
const PLEINE: f32 = 45.0;
/// Il faut une arête de cette longueur (m) pour donner la direction d'un côté.
const ARETE_MIN: f32 = 20.0;
/// Écart de direction (sinus) entre deux arêtes d'un même côté, ou entre les deux côtés.
const PARALLELE: f32 = 0.02;
/// Écart (m) d'une arête à la droite de son côté.
const ALIGNEE: f32 = 1.5;
/// Points de l'axe où l'on cherche le revêtement ; un sur dix peut en manquer.
const SONDES: usize = 20;

fn scalaire(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

/// Positif quand `b` est à gauche de `a`.
fn vectoriel(a: Point, b: Point) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}

/// Une arête de l'emprise, le revêtement à sa gauche.
struct Arete {
    debut: Point,
    /// Direction (vecteur unitaire).
    dir: Point,
    longueur: f32,
}

/// Un grand côté : la droite d'une arête, et ce que les arêtes alignées sur elle en occupent.
struct Cote {
    origine: Point,
    dir: Point,
    /// Étendue le long de la droite (m), depuis l'origine.
    etendue: [f32; 2],
    /// Longueur totale de ses arêtes (m).
    garni: f32,
}

impl Cote {
    /// `p` vu du côté : distance le long de la droite, puis écart, positif à gauche.
    fn repere(&self, p: Point) -> Point {
        let v = [p[0] - self.origine[0], p[1] - self.origine[1]];
        [scalaire(self.dir, v), vectoriel(self.dir, v)]
    }
}

/// Arêtes des anneaux : l'extérieur parcouru dans le sens direct, les trous dans l'autre.
fn aretes(anneaux: &[Ring]) -> Vec<Arete> {
    let mut l = Vec::new();
    for (k, anneau) in anneaux.iter().enumerate() {
        let segments = anneau.iter().copied().zip(anneau.iter().copied().cycle().skip(1));
        let direct = segments.clone().map(|(a, b)| vectoriel(a, b)).sum::<f32>() > 0.0;
        for (a, b) in segments {
            let (debut, fin) = if direct == (k == 0) { (a, b) } else { (b, a) };
            let v = [fin[0] - debut[0], fin[1] - debut[1]];
            let longueur = scalaire(v, v).sqrt();
            if longueur > 0.0 {
                l.push(Arete { debut, dir: [v[0] / longueur, v[1] / longueur], longueur });
            }
        }
    }
    l
}

/// Le côté que donne chaque arête assez longue.
fn cotes(aretes: &[Arete]) -> Vec<Cote> {
    let cote = |germe: &Arete| {
        let mut c = Cote { origine: germe.debut, dir: germe.dir, etendue: [0.0; 2], garni: 0.0 };
        for a in aretes {
            let [x, ecart] = c.repere(a.debut);
            let meme_sens = scalaire(c.dir, a.dir) > 0.0 && vectoriel(c.dir, a.dir).abs() <= PARALLELE;
            if meme_sens && ecart.abs() <= ALIGNEE {
                c.garni += a.longueur;
                c.etendue = [c.etendue[0].min(x), c.etendue[1].max(x + a.longueur)];
            }
        }
        c
    };
    aretes.iter().filter(|a| a.longueur >= ARETE_MIN).map(cote).collect()
}

/// `p` est-il sur le revêtement ? (parité des arêtes croisées, trous compris)
fn revetu(anneaux: &[Ring], p: Point) -> bool {
    let croisees = anneaux
        .iter()
        .flat_map(|r| r.iter().zip(r.iter().cycle().skip(1)))
        .filter(|(a, b)| (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]));
    croisees.count() % 2 == 1
}

/// La piste passe-t-elle sur du revêtement d'un bout à l'autre ?
fn revetue(anneaux: &[Ring], p: &Piste) -> bool {
    let sondes = (0..SONDES).filter(|&k| {
        let s = ((k as f32 + 0.5) / SONDES as f32 - 0.5) * p.longueur;
        revetu(anneaux, [p.centre[0] + p.axe[0] * s, p.centre[1] + p.axe[1] * s])
    });
    sondes.count() >= SONDES - SONDES / 10
}

/// La piste d'une emprise (anneau extérieur, puis trous) ; `None` si elle n'a pas deux grands côtés.
pub(super) fn piste(anneaux: &[Ring]) -> Option<Piste> {
    let cotes = cotes(&aretes(anneaux));
    let mut meilleure: Option<(f32, Piste)> = None;
    for (k, c) in cotes.iter().enumerate() {
        for d in &cotes[k + 1..] {
            // L'autre côté est parcouru en sens inverse, à gauche : du revêtement entre les deux.
            let [x, largeur] = c.repere(d.origine);
            let en_face = scalaire(c.dir, d.dir) < 0.0 && vectoriel(c.dir, d.dir).abs() <= PARALLELE;
            if !en_face || !(LARGEUR[0]..=LARGEUR[1]).contains(&largeur) {
                continue;
            }
            let note = (c.garni + d.garni) * largeur.min(PLEINE);
            if meilleure.is_some_and(|(m, _)| note <= m) {
                continue;
            }
            let [de, a] = [c.etendue[0].min(x - d.etendue[1]), c.etendue[1].max(x - d.etendue[0])];
            let (s, y) = ((de + a) / 2.0, largeur / 2.0);
            let centre = [c.origine[0] + c.dir[0] * s - c.dir[1] * y, c.origine[1] + c.dir[1] * s + c.dir[0] * y];
            let p = Piste { centre, axe: c.dir, longueur: a - de, largeur };
            if revetue(anneaux, &p) {
                meilleure = Some((note, p));
            }
        }
    }
    meilleure.map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Piste de 1 000 m sur 40 et sa voie de circulation de 20 m, reliées aux deux bouts : l'herbe entre
    /// elles est un trou. Un parking déborde au nord-est.
    fn aerodrome() -> Vec<Ring> {
        let dehors = vec![[0.0, 0.0], [1000.0, 0.0], [1000.0, 300.0], [800.0, 300.0], [800.0, 120.0], [0.0, 120.0]];
        let herbe = vec![[20.0, 40.0], [980.0, 40.0], [980.0, 100.0], [20.0, 100.0]];
        vec![dehors, herbe]
    }

    fn proche(p: Piste, centre: Point, longueur: f32) {
        assert!((p.centre[0] - centre[0]).abs() < 0.5 && (p.centre[1] - centre[1]).abs() < 0.5, "{p:?}");
        assert!(p.axe[0].abs() > 0.9999 && (p.longueur - longueur).abs() < 0.5, "{p:?}");
    }

    #[test]
    fn la_piste_pas_la_voie_de_circulation_ni_la_diagonale() {
        let mut a = aerodrome();
        proche(piste(&a).unwrap(), [500.0, 20.0], 1000.0);
        // Le sens des anneaux ne compte pas.
        a[0].reverse();
        proche(piste(&a).unwrap(), [500.0, 20.0], 1000.0);
        a[1].reverse();
        proche(piste(&a).unwrap(), [500.0, 20.0], 1000.0);
    }

    #[test]
    fn une_bretelle_interrompt_un_cote_sans_le_finir() {
        let l = vec![
            [0.0, 0.0],
            [900.0, 0.0],
            [900.0, 30.0],
            [500.0, 30.0],
            [500.0, 90.0],
            [480.0, 90.0],
            [480.0, 30.0],
            [0.0, 30.0],
        ];
        proche(piste(&[l]).unwrap(), [450.0, 15.0], 900.0);
    }

    #[test]
    fn sans_deux_grands_cotes_pas_de_piste() {
        assert_eq!(piste(&[]), None);
        assert_eq!(piste(&[vec![[0.0, 0.0], [300.0, 0.0], [300.0, 200.0]]]), None, "un triangle");
        assert_eq!(piste(&[vec![[0.0, 0.0], [300.0, 0.0], [300.0, 6.0], [0.0, 6.0]]]), None, "un chemin");
        // Deux voies parallèles : l'herbe entre elles n'est pas une piste.
        let voies = vec![
            vec![[0.0, 0.0], [600.0, 0.0], [600.0, 60.0], [0.0, 60.0]],
            vec![[10.0, 10.0], [590.0, 10.0], [590.0, 50.0], [10.0, 50.0]],
        ];
        assert_eq!(piste(&voies), None);
    }
}
