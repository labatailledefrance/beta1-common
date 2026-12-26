//! **Tempête de feu** (A-06, G-05) : un incendie assez dense et assez étendu aspire l'air autour de
//! lui ; des vents convergents s'ajoutent au vent réel.
//!
//! Le feu est compté par mailles de 250 m ([`compter`]). Des mailles assez denses, qui se touchent et
//! couvrent ensemble une assez grande surface, sont les **foyers** d'une tempête : l'air chaud qui en
//! monte appelle l'air du sol, comme un puits appelle l'eau d'une nappe. Le vent de chaque foyer va
//! vers lui, en raison de sa surface en feu et de l'inverse de la distance ; ils s'ajoutent. Au bord
//! d'un incendie rond et uniforme de rayon R, le vent vaut donc `aspiration` × R / 2 : quelque 20 m/s
//! pour les 2 km de rayon d'Hiroshima, à vérifier.
//!
//! Le serveur s'en sert pour la propagation, le client pour les flammes et la fumée : mêmes lois,
//! chacun depuis les cases en feu qu'il connaît.

use std::collections::BTreeMap;
use std::f32::consts::TAU;

use crate::catalogue::ReglesFeu;
use crate::geo::{Pos, TILE_SIZE, TileId};
use crate::protocol::Plages;
use crate::tile::sections::GRID;

/// Mailles par côté d'une tile.
pub const MAILLES: usize = 4;
/// Côté d'une maille (cases).
const COTE: usize = GRID / MAILLES;
/// Côté d'une maille (m).
pub(crate) const MAILLE: f32 = TILE_SIZE / MAILLES as f32;
/// Surface d'une case (m²).
pub(crate) const CASE: f32 = (TILE_SIZE / GRID as f32) * (TILE_SIZE / GRID as f32);

/// Cases en feu de chaque maille d'une tile, par lignes.
pub type Comptes = [u32; MAILLES * MAILLES];

/// Maille de la case `k` d'une tile.
pub fn maille(k: u32) -> usize {
    let (i, j) = (k as usize % GRID, k as usize / GRID);
    (j / COTE).min(MAILLES - 1) * MAILLES + (i / COTE).min(MAILLES - 1)
}

/// Centre de la maille `m`, en position locale de sa tile (m).
pub(crate) fn milieu(m: usize) -> [f32; 2] {
    [m % MAILLES, m / MAILLES].map(|v| (v as f32 + 0.5) * MAILLE - TILE_SIZE / 2.0)
}

/// Compte les cases en feu d'une tile par maille.
pub fn compter(en_feu: &Plages) -> Comptes {
    let mut n = [0; MAILLES * MAILLES];
    for &(debut, fin) in &en_feu.0 {
        let mut k = debut;
        while k < fin {
            // Jusqu'au bord de la maille, ou à la fin de la plage.
            let suite = fin.min(k + (COTE - k as usize % GRID % COTE) as u32);
            n[maille(k)] += suite - k;
            k = suite;
        }
    }
    n
}

/// Une maille d'une tempête.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Foyer {
    /// Son centre.
    pub centre: Pos,
    /// Sa surface en feu (m²).
    pub surface: f32,
}

/// Les tempêtes de feu en cours ; sans foyer, aucune.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tempete {
    /// Air aspiré par une surface en feu (1/s).
    pub aspiration: f32,
    /// Vent au plus (m/s).
    pub vent_max: f32,
    /// Leurs foyers.
    pub foyers: Vec<Foyer>,
}

/// Maille du pays : colonne et ligne.
type Place = (i32, i32);

/// Centre de la maille `(x, y)`.
fn centre((x, y): Place) -> Pos {
    let n = MAILLES as i32;
    let local = |v: i32| (v.rem_euclid(n) as f32 + 0.5) * MAILLE - TILE_SIZE / 2.0;
    Pos { tile: TileId { ix: x.div_euclid(n), iy: y.div_euclid(n) }, local: [local(x), local(y)] }
}

impl Tempete {
    /// Les tempêtes que font ces cases en feu.
    pub fn new(r: &ReglesFeu, comptes: &BTreeMap<TileId, Comptes>) -> Tempete {
        let seuil = r.densite * (COTE * COTE) as f32;
        let n = MAILLES as i32;
        let mut denses: BTreeMap<Place, u32> = BTreeMap::new();
        for (t, c) in comptes {
            for (m, &en_feu) in c.iter().enumerate().filter(|(_, x)| **x as f32 >= seuil) {
                denses.insert((t.ix * n + (m as i32) % n, t.iy * n + (m as i32) / n), en_feu);
            }
        }
        let mut foyers = Vec::new();
        while let Some((&depart, _)) = denses.first_key_value() {
            // Les mailles denses d'un seul tenant, coins compris.
            let (mut grappe, mut pile) = (Vec::new(), vec![depart]);
            while let Some((x, y)) = pile.pop() {
                let Some(en_feu) = denses.remove(&(x, y)) else { continue };
                grappe.push(Foyer { centre: centre((x, y)), surface: en_feu as f32 * CASE });
                pile.extend((-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy))));
            }
            if grappe.len() as f32 * MAILLE * MAILLE >= r.surface {
                foyers.extend(grappe);
            }
        }
        Tempete { aspiration: r.aspiration, vent_max: r.vent_max, foyers }
    }

    /// Vent qu'elles créent en `p` (m/s, est puis nord), à ajouter au vent réel.
    pub fn vent(&self, p: Pos) -> [f32; 2] {
        let mut v = [0.0f32; 2];
        for f in &self.foyers {
            let d = p.vector_to(f.centre);
            // Adouci sous une demi-maille : l'air monte partout dans la maille, pas en son centre.
            let carre = d[0] * d[0] + d[1] * d[1] + MAILLE * MAILLE / 4.0;
            let force = self.aspiration * f.surface / (TAU * carre);
            v = [v[0] + force * d[0], v[1] + force * d[1]];
        }
        let n = v[0].hypot(v[1]);
        if n > self.vent_max { v.map(|x| x * self.vent_max / n) } else { v }
    }

    /// Vent au centre de chaque maille de la tile `t` ([`maille`]).
    pub fn champ(&self, t: TileId) -> [[f32; 2]; MAILLES * MAILLES] {
        let n = MAILLES as i32;
        std::array::from_fn(|m| self.vent(centre((t.ix * n + m as i32 % n, t.iy * n + m as i32 / n))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REGLES: ReglesFeu = ReglesFeu {
        eau_batiment: 10.0,
        densite: 0.3,
        surface: 500_000.0,
        aspiration: 0.02,
        vent_max: 25.0,
        pente: 3.9,
        fumee: 0.025,
        prise: 0.1,
        vehicule: 6.0,
    };
    const PLEINE: Comptes = [(COTE * COTE) as u32; MAILLES * MAILLES];

    fn t(ix: i32, iy: i32) -> TileId {
        TileId { ix, iy }
    }

    #[test]
    fn mailles_comptees() {
        assert_eq!(compter(&Plages(vec![(0, (GRID * GRID) as u32)])), PLEINE, "tile entière en une plage");
        // De la fin d'une ligne au début de la suivante : première et dernière colonnes.
        let mut attendu = [0; MAILLES * MAILLES];
        (attendu[MAILLES - 1], attendu[0]) = (10, 5);
        assert_eq!(compter(&Plages(vec![(490, 505)])), attendu);
        assert_eq!(maille((GRID * GRID - 1) as u32), MAILLES * MAILLES - 1);
    }

    #[test]
    fn dense_et_etendu() {
        // Une tile pleine : 1 km², une tempête. Clairsemée, ou une seule maille : aucune.
        let une = |c: Comptes| Tempete::new(&REGLES, &BTreeMap::from([(t(10, 10), c)])).foyers.len();
        assert_eq!(une(PLEINE), 16);
        assert_eq!(une(PLEINE.map(|x| x / 5)), 0, "clairsemé");
        let mut seule = [0; MAILLES * MAILLES];
        seule[5] = (COTE * COTE) as u32;
        assert_eq!(une(seule), 0, "trop petit");
        // À cheval sur deux tiles, d'un seul tenant : comptées ensemble.
        let mut est = [0; MAILLES * MAILLES];
        let mut ouest = est;
        for j in 0..MAILLES {
            (ouest[j * MAILLES + MAILLES - 1], est[j * MAILLES]) = (PLEINE[0], PLEINE[0]);
        }
        let deux = Tempete::new(&REGLES, &BTreeMap::from([(t(10, 10), ouest), (t(11, 10), est)]));
        assert_eq!(deux.foyers.len(), 8);
    }

    #[test]
    fn vents_convergents() {
        // Un carré de 5 km en feu : le vent va vers son centre, croît jusqu'au bord, décroît au-delà.
        let feu: BTreeMap<TileId, Comptes> =
            (0..5).flat_map(|x| (0..5).map(move |y| (t(10 + x, 10 + y), PLEINE))).collect();
        let x = Tempete::new(&REGLES, &feu);
        let milieu = Pos { tile: t(12, 12), local: [0.0; 2] };
        let est = |d: f32| x.vent(milieu.offset([d, 0.0]).normalized());
        assert!(est(0.0)[0].abs() < 0.1 && est(0.0)[1].abs() < 0.1, "calme au centre");
        assert!(est(1000.0)[0] < -5.0, "de l'est vers le centre : {:?}", est(1000.0));
        assert!(est(2500.0)[0] < est(1000.0)[0], "plus fort au bord");
        assert!(est(10_000.0)[0] > est(2500.0)[0] && est(10_000.0)[0] < 0.0, "il décroît au loin");
        assert!(est(2500.0)[0] >= -REGLES.vent_max - 1e-3, "borné");
        let champ = x.champ(t(12, 12));
        assert!(champ[0][0] > 0.0 && champ[0][1] > 0.0, "coin sud-ouest : vers le nord-est");
        assert_eq!(Tempete::default().vent(milieu), [0.0; 2]);
    }
}
