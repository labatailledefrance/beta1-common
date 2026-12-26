//! Géodésie (C-01, C-03) : ellipsoïde GRS80, ECEF, projections des territoires.
//!
//! Portée de P-26 (`proj.rs`, validé contre PROJ dans P-06). Le jeu reste en
//! tile + position locale ; ce module ne sert qu'à passer d'une zone de
//! projection à une autre, à poser la carte sur le globe, et à suivre les
//! navires en haute mer (G-01) : le fingerprint en dépend.

use crate::geo::{Pos, TILE_SIZE, TileId, ZONE_STRIDE};

/// Demi-grand axe de GRS80 (m).
pub const A: f64 = 6_378_137.0;
/// Aplatissement de GRS80.
pub const F: f64 = 1.0 / 298.257_222_101;
/// Excentricité au carré.
pub const E2: f64 = F * (2.0 - F);
/// Rayon moyen de la Terre (m), pour les distances sur la sphère.
pub const RAYON_MOYEN: f64 = 6_371_008.8;

/// Point géographique, en degrés.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geo {
    /// Latitude (degrés, positive au nord).
    pub lat: f64,
    /// Longitude (degrés, positive à l'est).
    pub lon: f64,
}

/// Latitude et longitude au 1/100 000 de degré : le mètre, à peu près.
pub fn arrondir(g: Geo) -> [i32; 2] {
    [g.lat.clamp(-90.0, 90.0), g.lon.clamp(-180.0, 180.0)].map(|x| (x * 1e5).round() as i32)
}

/// Le point d'une latitude et d'une longitude au 1/100 000 de degré ([`arrondir`]).
pub fn depuis_arrondi([lat, lon]: [i32; 2]) -> Geo {
    Geo { lat: f64::from(lat) / 1e5, lon: f64::from(lon) / 1e5 }
}

/// Point de l'ellipsoïde à la hauteur `h` (m), en ECEF.
pub fn ecef_h(g: Geo, h: f64) -> [f64; 3] {
    let (sp, cp) = g.lat.to_radians().sin_cos();
    let (sl, cl) = g.lon.to_radians().sin_cos();
    let n = A / (1.0 - E2 * sp * sp).sqrt();
    [(n + h) * cp * cl, (n + h) * cp * sl, (n * (1.0 - E2) + h) * sp]
}

/// Point de l'ellipsoïde (hauteur nulle), en ECEF.
pub fn ecef(g: Geo) -> [f64; 3] {
    ecef_h(g, 0.0)
}

/// Repère local en `g` : est, nord, haut (vecteurs unitaires ECEF).
pub fn repere(g: Geo) -> [[f64; 3]; 3] {
    let (sp, cp) = g.lat.to_radians().sin_cos();
    let (sl, cl) = g.lon.to_radians().sin_cos();
    [[-sl, cl, 0.0], [-sp * cl, -sp * sl, cp], [cp * cl, cp * sl, sp]]
}

/// Point ECEF → géographique (méthode de Bowring, exacte au millimètre près de la surface).
pub fn depuis_ecef(p: [f64; 3]) -> Geo {
    let r = p[0].hypot(p[1]);
    let b = A * (1.0 - F);
    let ep2 = (A * A - b * b) / (b * b);
    let th = (p[2] * A).atan2(r * b);
    let (st, ct) = th.sin_cos();
    let lat = (p[2] + ep2 * b * st.powi(3)).atan2(r - E2 * A * ct.powi(3));
    Geo { lat: lat.to_degrees(), lon: p[1].atan2(p[0]).to_degrees() }
}

/// Direction du centre de la Terre vers `g` (verticale géodésique).
pub fn unitaire(g: Geo) -> [f64; 3] {
    repere(g)[2]
}

/// Point du grand cercle de `a` à `b`, à la fraction `f` (0 : `a`, 1 : `b`).
pub fn entre(a: Geo, b: Geo, f: f64) -> Geo {
    let (u, v) = (unitaire(a), unitaire(b));
    let c = (u[0] * v[0] + u[1] * v[1] + u[2] * v[2]).clamp(-1.0, 1.0);
    let w = c.acos();
    if w < 1e-9 {
        return b;
    }
    let (p, q) = (((1.0 - f) * w).sin() / w.sin(), (f * w).sin() / w.sin());
    let n = [p * u[0] + q * v[0], p * u[1] + q * v[1], p * u[2] + q * v[2]];
    Geo { lat: n[2].atan2(n[0].hypot(n[1])).to_degrees(), lon: n[1].atan2(n[0]).to_degrees() }
}

/// Distance sur la sphère moyenne (m).
pub fn distance(a: Geo, b: Geo) -> f64 {
    let (u, v) = (unitaire(a), unitaire(b));
    (u[0] * v[0] + u[1] * v[1] + u[2] * v[2]).clamp(-1.0, 1.0).acos() * RAYON_MOYEN
}

/// Projection d'une zone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Projection {
    /// Lambert conique conforme sécant.
    Lcc {
        /// Latitude d'origine.
        lat0: f64,
        /// Méridien central.
        lon0: f64,
        /// Premier parallèle automécoïque.
        lat1: f64,
        /// Second parallèle automécoïque.
        lat2: f64,
        /// Abscisse de l'origine (m).
        x0: f64,
        /// Ordonnée de l'origine (m).
        y0: f64,
    },
    /// Mercator transverse (série de Krüger à l'ordre 6).
    Tm {
        /// Méridien central.
        lon0: f64,
        /// Facteur d'échelle sur le méridien central.
        k0: f64,
        /// Fausse abscisse (m).
        x0: f64,
        /// Fausse ordonnée (m).
        y0: f64,
    },
}

/// UTM, fuseau `fuseau`, hémisphère sud si `sud`.
pub fn utm(fuseau: u32, sud: bool) -> Projection {
    Projection::Tm {
        lon0: -183.0 + 6.0 * f64::from(fuseau),
        k0: 0.9996,
        x0: 500_000.0,
        y0: if sud { 10_000_000.0 } else { 0.0 },
    }
}

fn e() -> f64 {
    E2.sqrt()
}

fn lcc_m(phi: f64) -> f64 {
    let s = phi.sin();
    phi.cos() / (1.0 - E2 * s * s).sqrt()
}

fn lcc_t(phi: f64) -> f64 {
    let s = phi.sin();
    let e = e();
    (std::f64::consts::FRAC_PI_4 - phi / 2.0).tan() / ((1.0 - e * s) / (1.0 + e * s)).powf(e / 2.0)
}

struct LccK {
    n: f64,
    af: f64,
    rho0: f64,
}

fn lcc_k(lat0: f64, lat1: f64, lat2: f64) -> LccK {
    let (p0, p1, p2) = (lat0.to_radians(), lat1.to_radians(), lat2.to_radians());
    let (m1, m2) = (lcc_m(p1), lcc_m(p2));
    let (t0, t1, t2) = (lcc_t(p0), lcc_t(p1), lcc_t(p2));
    let n = (m1.ln() - m2.ln()) / (t1.ln() - t2.ln());
    let f = m1 / (n * t1.powf(n));
    LccK { n, af: A * f, rho0: A * f * t0.powf(n) }
}

// Coefficients de Krüger, développés à l'ordre n⁶ (Karney 2011).
fn kruger() -> (f64, [f64; 6], [f64; 6]) {
    let n = F / (2.0 - F);
    let (n2, n3, n4, n5, n6) = (n * n, n.powi(3), n.powi(4), n.powi(5), n.powi(6));
    let aa = A / (1.0 + n) * (1.0 + n2 / 4.0 + n4 / 64.0 + n6 / 256.0);
    let al = [
        n / 2.0 - 2.0 * n2 / 3.0 + 5.0 * n3 / 16.0 + 41.0 * n4 / 180.0 - 127.0 * n5 / 288.0 + 7891.0 * n6 / 37800.0,
        13.0 * n2 / 48.0 - 3.0 * n3 / 5.0 + 557.0 * n4 / 1440.0 + 281.0 * n5 / 630.0 - 1983433.0 * n6 / 1935360.0,
        61.0 * n3 / 240.0 - 103.0 * n4 / 140.0 + 15061.0 * n5 / 26880.0 + 167603.0 * n6 / 181440.0,
        49561.0 * n4 / 161280.0 - 179.0 * n5 / 168.0 + 6601661.0 * n6 / 7257600.0,
        34729.0 * n5 / 80640.0 - 3418889.0 * n6 / 1995840.0,
        212378941.0 * n6 / 319334400.0,
    ];
    let be = [
        n / 2.0 - 2.0 * n2 / 3.0 + 37.0 * n3 / 96.0 - n4 / 360.0 - 81.0 * n5 / 512.0 + 96199.0 * n6 / 604800.0,
        n2 / 48.0 + n3 / 15.0 - 437.0 * n4 / 1440.0 + 46.0 * n5 / 105.0 - 1118711.0 * n6 / 3870720.0,
        17.0 * n3 / 480.0 - 37.0 * n4 / 840.0 - 209.0 * n5 / 4480.0 + 5569.0 * n6 / 90720.0,
        4397.0 * n4 / 161280.0 - 11.0 * n5 / 504.0 - 830251.0 * n6 / 7257600.0,
        4583.0 * n5 / 161280.0 - 108847.0 * n6 / 3991680.0,
        20648693.0 * n6 / 638668800.0,
    ];
    (aa, al, be)
}

/// Ramène un angle (radians) dans ]−π, π].
fn ramener(mut a: f64) -> f64 {
    use std::f64::consts::{PI, TAU};
    a = a.rem_euclid(TAU);
    if a > PI { a - TAU } else { a }
}

impl Projection {
    /// Géographique → grille (est, nord), en mètres.
    pub fn avant(&self, g: Geo) -> [f64; 2] {
        match *self {
            Projection::Lcc { lat0, lon0, lat1, lat2, x0, y0 } => {
                let k = lcc_k(lat0, lat1, lat2);
                let rho = k.af * lcc_t(g.lat.to_radians()).powf(k.n);
                let th = k.n * ramener((g.lon - lon0).to_radians());
                [x0 + rho * th.sin(), y0 + k.rho0 - rho * th.cos()]
            }
            Projection::Tm { lon0, k0, x0, y0 } => {
                let (aa, al, _) = kruger();
                let e = e();
                let phi = g.lat.to_radians();
                let dl = ramener((g.lon - lon0).to_radians());
                let s = phi.sin();
                let t = (s.atanh() - e * (e * s).atanh()).sinh();
                let xi_p = t.atan2(dl.cos());
                let eta_p = (dl.sin() / (1.0 + t * t).sqrt()).atanh();
                let (mut xi, mut eta) = (xi_p, eta_p);
                for (j, a) in al.iter().enumerate() {
                    let k2 = 2.0 * (j + 1) as f64;
                    xi += a * (k2 * xi_p).sin() * (k2 * eta_p).cosh();
                    eta += a * (k2 * xi_p).cos() * (k2 * eta_p).sinh();
                }
                [x0 + k0 * aa * eta, y0 + k0 * aa * xi]
            }
        }
    }

    /// Grille → géographique (hauteur nulle).
    pub fn inverse(&self, p: [f64; 2]) -> Geo {
        match *self {
            Projection::Lcc { lat0, lon0, lat1, lat2, x0, y0 } => {
                let k = lcc_k(lat0, lat1, lat2);
                let (dx, dy) = (p[0] - x0, k.rho0 - (p[1] - y0));
                let sgn = k.n.signum();
                let rho = sgn * (dx * dx + dy * dy).sqrt();
                let th = (sgn * dx).atan2(sgn * dy);
                let t = (rho / k.af).powf(1.0 / k.n);
                let e = e();
                let mut phi = std::f64::consts::FRAC_PI_2 - 2.0 * t.atan();
                for _ in 0..15 {
                    let s = phi.sin();
                    phi =
                        std::f64::consts::FRAC_PI_2 - 2.0 * (t * ((1.0 - e * s) / (1.0 + e * s)).powf(e / 2.0)).atan();
                }
                Geo { lat: phi.to_degrees(), lon: lon0 + (th / k.n).to_degrees() }
            }
            Projection::Tm { lon0, k0, x0, y0 } => {
                let (aa, _, be) = kruger();
                let e = e();
                let xi = (p[1] - y0) / (k0 * aa);
                let eta = (p[0] - x0) / (k0 * aa);
                let (mut xi_p, mut eta_p) = (xi, eta);
                for (j, b) in be.iter().enumerate() {
                    let k2 = 2.0 * (j + 1) as f64;
                    xi_p -= b * (k2 * xi).sin() * (k2 * eta).cosh();
                    eta_p -= b * (k2 * xi).cos() * (k2 * eta).sinh();
                }
                let tau_p = xi_p.sin() / (eta_p.sinh().powi(2) + xi_p.cos().powi(2)).sqrt();
                let dl = eta_p.sinh().atan2(xi_p.cos());
                // τ depuis τ' (Newton, Karney 2011).
                let mut tau = tau_p;
                for _ in 0..8 {
                    let sig = (e * (e * tau / (1.0 + tau * tau).sqrt()).atanh()).sinh();
                    let tp = tau * (1.0 + sig * sig).sqrt() - sig * (1.0 + tau * tau).sqrt();
                    let d = (tau_p - tp) / (1.0 + tp * tp).sqrt() * (1.0 + (1.0 - E2) * tau * tau)
                        / ((1.0 - E2) * (1.0 + tau * tau).sqrt());
                    tau += d;
                    if d.abs() < 1e-15 {
                        break;
                    }
                }
                Geo { lat: tau.atan().to_degrees(), lon: ramener((lon0 + dl.to_degrees()).to_radians()).to_degrees() }
            }
        }
    }
}

/// Projection de la zone `zone` (ordre de [`ZONES`](crate::geo::ZONES)) : Lambert-93, puis UTM
/// 20N, 22N, 40S, 38S, 21N. `None` pour une zone inconnue.
pub fn projection(zone: u8) -> Option<Projection> {
    Some(match zone {
        0 => Projection::Lcc { lat0: 46.5, lon0: 3.0, lat1: 49.0, lat2: 44.0, x0: 700_000.0, y0: 6_600_000.0 },
        1 => utm(20, false),
        2 => utm(22, false),
        3 => utm(40, true),
        4 => utm(38, true),
        5 => utm(21, false),
        _ => return None,
    })
}

/// Coordonnées de grille (m) d'une position, dans sa zone.
pub fn grille(p: Pos) -> [f64; 2] {
    let t = f64::from(TILE_SIZE);
    [
        f64::from(p.tile.zone_ix()) * t + t / 2.0 + f64::from(p.local[0]),
        f64::from(p.tile.iy) * t + t / 2.0 + f64::from(p.local[1]),
    ]
}

/// Position → géographique ; `None` pour une zone inconnue.
pub fn geo_de(p: Pos) -> Option<Geo> {
    Some(projection(p.tile.zone())?.inverse(grille(p)))
}

/// Milieu de chaque territoire, dans l'ordre de [`ZONES`](crate::geo::ZONES) : métropole, Antilles, Guyane,
/// La Réunion, Mayotte, Saint-Pierre-et-Miquelon.
const TERRITOIRES: [Geo; 6] = [
    Geo { lat: 46.6, lon: 2.5 },
    Geo { lat: 16.0, lon: -61.5 },
    Geo { lat: 4.0, lon: -53.0 },
    Geo { lat: -21.1, lon: 55.5 },
    Geo { lat: -12.8, lon: 45.2 },
    Geo { lat: 46.9, lon: -56.3 },
];
/// Distance au plus (m) d'un point d'un territoire à son milieu.
const RAYON_TERRITOIRE: f64 = 800_000.0;

/// Zone de projection du territoire où est `g`, ou devant ses côtes ; `None` loin de tous.
pub fn zone_de(g: Geo) -> Option<u8> {
    let loin = |z: &u8| distance(g, TERRITOIRES[usize::from(*z)]);
    (0..TERRITOIRES.len() as u8).min_by(|a, b| loin(a).total_cmp(&loin(b))).filter(|z| loin(z) < RAYON_TERRITOIRE)
}

/// Position dans la zone `zone` d'un point géographique, sans vérifier
/// l'emprise du territoire ; `None` si le point est trop loin du domaine de la
/// projection (à plus de 18° du méridien central ou de 32° de la latitude
/// moyenne du territoire) ou hors de la bande de la zone.
pub fn dans_zone(zone: u8, g: Geo) -> Option<Pos> {
    let pr = projection(zone)?;
    let (la, lo) = match pr {
        Projection::Lcc { lat0, lon0, .. } => (lat0, lon0),
        Projection::Tm { lon0, y0, .. } => (if y0 > 0.0 { -17.0 } else { 20.0 }, lon0),
    };
    if ramener((g.lon - lo).to_radians()).to_degrees().abs() > 18.0 || (g.lat - la).abs() > 32.0 {
        return None;
    }
    let [x, y] = pr.avant(g);
    let t = f64::from(TILE_SIZE);
    let (ix, iy) = ((x / t).floor(), (y / t).floor());
    if !(0.0..f64::from(ZONE_STRIDE)).contains(&ix) || !(f64::from(i32::MIN)..f64::from(i32::MAX)).contains(&iy) {
        return None;
    }
    let tile = TileId::from_zone(zone, ix as i32, iy as i32)?;
    Some(Pos { tile, local: [(x - ix * t - t / 2.0) as f32, (y - iy * t - t / 2.0) as f32] }.normalized())
}

/// Vrai nord dans la grille de `zone` en `g` (vecteur unitaire est, nord) et
/// facteur d'échelle de la projection (longueur sur la grille / sur l'ellipsoïde).
pub fn nord(zone: u8, g: Geo) -> Option<([f64; 2], f64)> {
    let pr = projection(zone)?;
    let h = 1e-4;
    let (s, n) = (Geo { lat: g.lat - h, ..g }, Geo { lat: g.lat + h, ..g });
    let (a, b) = (pr.avant(s), pr.avant(n));
    let d = [b[0] - a[0], b[1] - a[1]];
    let l = d[0].hypot(d[1]);
    let (p, q) = (ecef(s), ecef(n));
    let m = ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
    Some(([d[0] / l, d[1] / l], l / m))
}

#[cfg(test)]
mod tests {
    use super::*;

    const POINTS: [(u8, f64, f64); 8] = [
        (0, 48.6360, -1.5114),
        (0, 41.387, 9.159),
        (1, 14.6037, -61.073),
        (1, 18.07, -63.083),
        (2, 4.922, -52.313),
        (3, -20.882, 55.45),
        (4, -12.78, 45.228),
        (5, 46.78, -56.175),
    ];

    #[test]
    fn aller_retour_de_chaque_zone() {
        for (z, lat, lon) in POINTS {
            let g = Geo { lat, lon };
            let Some(p) = dans_zone(z, g) else { panic!("{z} hors zone") };
            assert_eq!(p.tile.zone(), z);
            let Some(r) = geo_de(p) else { panic!("{z}") };
            // Au centimètre (la distance sur la sphère, par acos, ne descend pas sous 0,1 m).
            let ecart = |a: Geo, b: Geo| ((a.lat - b.lat).abs() + (a.lon - b.lon).abs()) * 111_320.0;
            assert!(ecart(r, g) < 0.01, "{z} {r:?}");
            assert!(ecart(depuis_ecef(ecef(g)), g) < 0.001);
        }
    }

    #[test]
    fn valeurs_de_reference_proj() {
        // Le Mont-Saint-Michel en Lambert-93 (P-06, PROJ) : tile (367, 6846).
        let Some(p) = dans_zone(0, Geo { lat: 48.6360, lon: -1.5114 }) else { panic!() };
        assert_eq!((p.tile.zone_ix(), p.tile.iy), (367, 6846));
        // Origine de Lambert-93 : (3° E, 46,5° N) → (700 000, 6 600 000).
        let Some(l93) = projection(0) else { panic!() };
        let o = l93.avant(Geo { lat: 46.5, lon: 3.0 });
        assert!((o[0] - 700_000.0).abs() < 1e-6 && (o[1] - 6_600_000.0).abs() < 1e-6);
        // Méridien central d'UTM 40S à l'équateur : (500 000, 10 000 000).
        let Some(u) = projection(3) else { panic!() };
        let o = u.avant(Geo { lat: 0.0, lon: 57.0 });
        assert!((o[0] - 500_000.0).abs() < 1e-6 && (o[1] - 10_000_000.0).abs() < 1e-6);
        assert_eq!(projection(6), None);
    }

    #[test]
    fn grand_cercle_et_nord() {
        let m = entre(Geo { lat: 48.6, lon: -1.5 }, Geo { lat: -20.9, lon: 55.4 }, 1.0);
        assert!((m.lat + 20.9).abs() < 1e-6 && (m.lon - 55.4).abs() < 1e-6);
        // Sur le méridien central, le nord de la grille est le vrai nord.
        let Some((d, k)) = nord(0, Geo { lat: 46.5, lon: 3.0 }) else { panic!() };
        assert!(d[0].abs() < 1e-9 && (d[1] - 1.0).abs() < 1e-9);
        assert!((k - 1.0).abs() < 2e-3, "{k}");
        // À l'ouest du méridien, Lambert-93 tourne le nord vers l'est.
        let Some((d, _)) = nord(0, Geo { lat: 48.4, lon: -4.5 }) else { panic!() };
        assert!(d[0] > 0.05);
    }

    #[test]
    fn hors_domaine() {
        assert_eq!(dans_zone(0, Geo { lat: -20.9, lon: 55.4 }), None);
        assert_eq!(dans_zone(3, Geo { lat: 48.6, lon: -1.5 }), None);
        assert_eq!(dans_zone(9, Geo { lat: 48.6, lon: -1.5 }), None);
    }
}
