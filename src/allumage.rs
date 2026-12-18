//! Allumage du feu par l'éclair d'une explosion nucléaire (A-06, G-05, P-27).
//!
//! Chaque case de 2 m prend feu quand la fluence reçue atteint son seuil propre (tiré d'une loi
//! log-normale autour du seuil de son combustible), si elle voit la boule de feu par-dessus le
//! relief. Le **même calcul** au serveur (précalcul en tâche de fond, rendu à tick fixé) et au
//! client : celui-ci allume ainsi le feu de l'éclair à l'écran partout au même instant, sans
//! attendre l'envoi des tiles, puis l'état du serveur le remplace tile par tile.

use crate::geo::{Pos, TileId};
use crate::nucleaire::{CAL_CM2, Explosion};
use crate::rng::{hash3, uniform};
use crate::tile::codes::{OCC_SALT, OCC_SEA, OCC_WATER};
use crate::tile::sections::{CELLS, GRID};

/// Case sans combustible.
pub const AUCUN: u8 = 255;
/// Côté d'une case de feu (m).
pub const CASE: f32 = 2.0;
/// Pas du relief grossier de la ligne de vue (m) et mailles par côté de tile.
pub const PAS_RELIEF: f32 = 20.0;
/// Mailles du relief grossier par côté de tile.
pub const N_RELIEF: usize = 50;
/// Écart type (log) du seuil d'allumage d'une case à l'autre.
pub const SIGMA: f32 = 0.4;
/// Pas de la ligne de vue (m).
const PAS_VUE: f32 = 40.0;

/// Combustible de chaque case d'une occupation du sol ([`AUCUN`] : rien ne brûle), d'après la
/// table végétation → combustible du catalogue.
pub fn combustibles(table: &[u8; 16], occupation: &[u8]) -> Vec<u8> {
    occupation
        .iter()
        .map(|&o| if o & (OCC_WATER | OCC_SEA | OCC_SALT) != 0 { AUCUN } else { table[usize::from(o & 15)] })
        .collect()
}

/// Facteur d'humidité sur les seuils (humidité relative en %) : l'air humide mouille la litière.
pub fn humide(humidite: f32) -> f32 {
    1.0 + 1.5 * (humidite / 100.0 - 0.4).max(0.0)
}

/// Graine des tirages de l'allumage d'une explosion, tirée de la graine du monde et de son tick.
pub fn graine(graine_monde: u64, tick: u64) -> u64 {
    hash3(graine_monde, tick, 0x6e75_6b65)
}

/// Altitude grossière en `l` (repère de la tile) : celle du centre de sa maille de [`PAS_RELIEF`].
pub fn point_grossier(l: [f32; 2]) -> [f32; 2] {
    let i = (((l[0] + 500.0) / PAS_RELIEF) as usize).min(N_RELIEF - 1);
    let j = (((l[1] + 500.0) / PAS_RELIEF) as usize).min(N_RELIEF - 1);
    [(i as f32 + 0.5) * PAS_RELIEF - 500.0, (j as f32 + 0.5) * PAS_RELIEF - 500.0]
}

/// Relief grossier d'une tile : l'altitude au centre de chacune de ses mailles, ligne 0 au sud.
pub fn relief_grossier(altitude: impl Fn([f32; 2]) -> f32) -> Vec<f32> {
    let mut r = vec![0.0f32; N_RELIEF * N_RELIEF];
    for j in 0..N_RELIEF {
        for k in 0..N_RELIEF {
            r[j * N_RELIEF + k] =
                altitude([(k as f32 + 0.5) * PAS_RELIEF - 500.0, (j as f32 + 0.5) * PAS_RELIEF - 500.0]);
        }
    }
    r
}

/// Altitude d'un relief grossier ([`relief_grossier`]) en `l`.
pub fn dans_relief(r: &[f32], l: [f32; 2]) -> f32 {
    let i = (((l[0] + 500.0) / PAS_RELIEF) as usize).min(N_RELIEF - 1);
    let j = (((l[1] + 500.0) / PAS_RELIEF) as usize).min(N_RELIEF - 1);
    r[j * N_RELIEF + i]
}

/// Paramètres de l'allumage d'une explosion, communs à toutes ses tiles.
#[derive(Clone, Debug)]
pub struct Allumage {
    /// Lois de l'explosion.
    pub e: Explosion,
    /// Point zéro au sol.
    pub pied: Pos,
    /// Graine des tirages ([`graine`]).
    pub graine: u64,
    /// Seuil médian (cal/cm²) de chaque combustible du catalogue, humidité comprise.
    pub seuils: Vec<f32>,
    /// Visibilité (m).
    pub visibilite: f32,
    /// Au-delà (m au sol), rien ne prend : la fluence reste sous le quart du plus bas seuil.
    pub rayon: f32,
    /// Altitude de l'explosion (m) : relief grossier au point zéro et hauteur.
    pub z: f32,
    /// Impulsion thermique : (part émise, instant en s), pour l'inverser sans recherche par case.
    impulsion: Vec<(f32, f32)>,
    t_fin: f32,
    p_max: f32,
}

impl Allumage {
    /// `seuils` : seuils d'allumage à 100 et 300 kt de chaque combustible du catalogue
    /// ([`crate::catalogue::TypeCombustible::seuils_allumage`]), dans son ordre ; `humide` : [`humide`].
    pub fn new(
        e: Explosion,
        pied: Pos,
        graine: u64,
        seuils: &[[f32; 2]],
        humide: f32,
        visibilite: f32,
        z: f32,
    ) -> Allumage {
        let s_min = seuils.iter().map(|s| seuil(*s, e.kt)).fold(f32::MAX, f32::min) * humide;
        let seuils: Vec<f32> = seuils.iter().map(|s| seuil(*s, e.kt) * humide).collect();
        let mut rayon = 0.0f32;
        while e.fluence(e.oblique(rayon), visibilite) / CAL_CM2 > 0.25 * s_min && rayon < 40_000.0 {
            rayon += 100.0;
        }
        let t_fin = 20.0 * e.t_max();
        let impulsion: Vec<(f32, f32)> = (0..=2048)
            .map(|k| {
                let t = k as f32 / 2048.0 * t_fin;
                (e.part_emise(t), t)
            })
            .collect();
        let p_max = impulsion[impulsion.len() - 1].0;
        Allumage { e, pied: pied.normalized(), graine, seuils, visibilite, rayon, z, impulsion, t_fin, p_max }
    }

    /// Instant (s après l'explosion) où la part `part` de l'énergie thermique est émise.
    fn instant_de(&self, part: f32) -> f32 {
        if part >= self.p_max {
            return self.t_fin * (1.0 + (part - self.p_max) / (1.0 - self.p_max).max(1e-6));
        }
        let i = self.impulsion.partition_point(|(p, _)| *p < part).min(self.impulsion.len() - 1);
        self.impulsion[i].1
    }

    /// Cases de la tile `t` qui prennent feu, par ordre croissant, avec leur instant (s après
    /// l'explosion) : `combustible(k)` de chaque case, `relief(p)` grossier partout (ligne de
    /// vue), `haut_max` : relief le plus haut de la zone (au-dessus, la ligne de vue est libre).
    pub fn tile(
        &self,
        t: TileId,
        combustible: &dyn Fn(u32) -> u8,
        relief: &dyn Fn(Pos) -> f32,
        haut_max: f32,
    ) -> Vec<(u32, f32)> {
        let e = &self.e;
        let mut cases = Vec::new();
        for k in 0..CELLS as u32 {
            let c = combustible(k);
            if c == AUCUN {
                continue;
            }
            let p = Pos {
                tile: t,
                local: [
                    (k as usize % GRID) as f32 * CASE + 1.0 - 500.0,
                    (k as usize / GRID) as f32 * CASE + 1.0 - 500.0,
                ],
            };
            let v = self.pied.vector_to(p);
            let d_sol = v[0].hypot(v[1]);
            if d_sol > self.rayon {
                continue;
            }
            let Some(&s_) = self.seuils.get(c as usize) else { continue };
            let q = e.fluence(e.oblique(d_sol), self.visibilite) / CAL_CM2;
            let pr = phi((q.ln() - s_.ln()) / SIGMA);
            if pr < 1e-4 {
                continue;
            }
            let tirage =
                uniform(hash3(self.graine, (u64::from(t.ix as u32) << 32) | u64::from(t.iy as u32), u64::from(k)));
            if tirage >= pr {
                continue;
            }
            // Ligne de vue sur le relief grossier.
            let z0 = relief(p) + 2.0;
            let dz = self.z - z0;
            let mut vu = true;
            let mut xx = PAS_VUE;
            while xx < d_sol {
                let f = xx / d_sol;
                let z = z0 + dz * f;
                if z > haut_max {
                    break;
                }
                if relief(p.offset([-v[0] * f, -v[1] * f])) > z {
                    vu = false;
                    break;
                }
                xx += PAS_VUE;
            }
            if !vu {
                continue;
            }
            // Seuil propre de la case, tiré de la même loi : elle prend pendant l'impulsion.
            let s_case = s_ * (f64::from(SIGMA) * phi_inverse(f64::from(tirage))).exp() as f32;
            cases.push((k, self.instant_de((s_case / q).min(1.0))));
        }
        cases
    }
}

/// Seuil à `kt` d'un combustible de seuils `[à 100 kt, à 300 kt]` (cal/cm²), en loi de
/// puissance entre les deux.
pub fn seuil(s: [f32; 2], kt: f32) -> f32 {
    s[0] * (kt / 100.0).powf((s[1] / s[0]).ln() / 3f32.ln())
}

/// Loi normale centrée réduite (fonction de répartition).
pub fn phi(x: f32) -> f32 {
    let t = 1.0 / (1.0 + 0.327_591_1 * x.abs() / std::f32::consts::SQRT_2);
    let y = 1.0
        - (((((1.061_405_4 * t - 1.453_152_1) * t) + 1.421_413_8) * t - 0.284_496_74) * t + 0.254_829_6)
            * t
            * (-(x * x) / 2.0).exp();
    if x >= 0.0 { 0.5 * (1.0 + y) } else { 0.5 * (1.0 - y) }
}

/// Réciproque de la loi normale (Acklam) : le seuil propre d'une case, tiré de la même loi.
#[allow(clippy::excessive_precision)]
pub fn phi_inverse(p: f64) -> f64 {
    let p = p.clamp(1e-12, 1.0 - 1e-12);
    let a = [
        -3.969_683_028_665_376e1,
        2.209_460_984_245_205e2,
        -2.759_285_104_469_687e2,
        1.383_577_518_672_69e2,
        -3.066_479_806_614_716e1,
        2.506_628_277_459_239,
    ];
    let b = [
        -5.447_609_879_822_406e1,
        1.615_858_368_580_409e2,
        -1.556_989_798_598_866e2,
        6.680_131_188_771_972e1,
        -1.328_068_155_288_572e1,
    ];
    let c = [
        -7.784_894_002_430_293e-3,
        -3.223_964_580_411_365e-1,
        -2.400_758_277_161_838,
        -2.549_732_539_343_734,
        4.374_664_141_464_968,
        2.938_163_982_698_783,
    ];
    let d = [7.784_695_709_041_462e-3, 3.224_671_290_700_398e-1, 2.445_134_137_142_996, 3.754_408_661_907_416];
    let bas = 0.02425;
    let queue = |q: f64| {
        (((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5])
            / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0)
    };
    if p < bas {
        queue((-2.0 * p.ln()).sqrt())
    } else if p > 1.0 - bas {
        -queue((-2.0 * (1.0 - p).ln()).sqrt())
    } else {
        let q = p - 0.5;
        let r = q * q;
        (((((a[0] * r + a[1]) * r + a[2]) * r + a[3]) * r + a[4]) * r + a[5]) * q
            / (((((b[0] * r + b[1]) * r + b[2]) * r + b[3]) * r + b[4]) * r + 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seuil_propre_et_loi_normale() {
        for p in [0.001, 0.1, 0.5, 0.9, 0.999] {
            let x = phi_inverse(p) as f32;
            assert!((phi(x) - p as f32).abs() < 2e-3, "{p} → {x} → {}", phi(x));
        }
        let lande = [6.7, 7.6];
        assert!((seuil(lande, 100.0) - 6.7).abs() < 1e-4 && (seuil(lande, 300.0) - 7.6).abs() < 1e-3);
    }

    #[test]
    fn allumage_d_une_tile_de_foret() {
        let pied = Pos { tile: TileId { ix: 171, iy: 6825 }, local: [300.0, 300.0] };
        // Feuillus, lande (Glasstone & Dolan, table 7.40).
        let seuils = [[4.5, 5.1], [6.7, 7.6]];
        let a = Allumage::new(
            Explosion::new(300.0, 1500.0),
            pied,
            graine(42, 601),
            &seuils,
            humide(70.0),
            30_000.0,
            1550.0,
        );
        assert!(a.rayon > 5_000.0 && a.rayon < 40_000.0, "rayon {}", a.rayon);
        // Feuillus partout, relief plat à 50 m : la tile voisine du point zéro prend presque toute.
        let pres = TileId { ix: 172, iy: 6825 };
        let cases = a.tile(pres, &|_| 0, &|_| 50.0, 60.0);
        assert!(cases.len() > CELLS * 9 / 10, "{} cases", cases.len());
        assert!(cases.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(cases.iter().all(|&(_, t)| t >= 0.0 && t.is_finite()));
        // Le même calcul donne le même résultat ; rien au-delà du rayon, ni sans combustible.
        assert_eq!(a.tile(pres, &|_| 0, &|_| 50.0, 60.0), cases);
        let loin = TileId { ix: 171 + (a.rayon / 1000.0) as i32 + 2, iy: 6825 };
        assert!(a.tile(loin, &|_| 0, &|_| 50.0, 60.0).is_empty());
        assert!(a.tile(pres, &|_| AUCUN, &|_| 50.0, 60.0).is_empty());
        // Une crête de 2 km entre le point zéro et la tile la cache.
        let derriere =
            a.tile(pres, &|_| 0, &|p| if p.tile == pied.tile && p.local[0] > 400.0 { 2000.0 } else { 50.0 }, 2000.0);
        assert!(derriere.len() < cases.len() / 4, "{} cases derrière la crête", derriere.len());
    }
}
