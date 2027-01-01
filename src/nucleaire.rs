//! Lois physiques d'une explosion (G-05) : impulsion thermique (double éclair), fluence, boule de
//! feu, souffle (surpression, arrivée du choc, phases positive et négative, vent), montée et
//! taille du nuage. Écrites une fois, partagées par le serveur (feux, dégâts) et le client
//! (rendu) : l'éclair, le front de choc et les premiers feux tombent au même instant des deux
//! côtés.
//!
//! **Une explosion est une explosion** : celle d'une bombe, d'un obus ou d'une roquette suit les
//! mêmes lois du souffle, mises à l'échelle par W^⅓ (Hopkinson-Cranz) : une explosion chimique
//! ([`Explosion::chimique`]) met tout son rendement dans le souffle, une explosion nucléaire la
//! moitié environ (G&D § 3.01, 1.22) : le souffle d'une tonne de TNT est celui de deux tonnes
//! nucléaires. Elle n'a pas d'impulsion thermique.
//!
//! Sources (domaine public) :
//! - Glasstone et Dolan, *The Effects of Nuclear Weapons*, 3ᵉ éd., 1977 (G&D) ;
//! - Brode, *Airblast from Nuclear Bursts — Analytic Approximations*, PSR Report 1419-3, 1987 :
//!   surpression de crête (éq. 62, version du texte, f(z) à 17,15), arrivée du choc (programme
//!   Fortran `PT`), phase positive (éq. 63), phase négative (éq. 61), impulsion thermique
//!   (éq. 75 à 80) et fluence (éq. 85 à 88) ;
//! - Miller, 1963 : rayon du chapeau.
//!
//! Les ajustements du nuage (sommet, base, montée) et de la boule de feu (rayon) sont faits par le
//! projet sur les figures et tables de G&D. Construction du projet, sans source : la forme du
//! premier éclair (log-normale), la forme du vent au cours du temps.
//!
//! Unités SI (m, s, Pa, J/m², K), rendement en kt ; les formules de Brode travaillent en pieds,
//! psi et millisecondes réduits par W^⅓. Fonctions de `libm` : mêmes valeurs au serveur et au
//! client, sous Linux, Windows et macOS.

/// Pression au niveau de la mer (Pa).
pub const P0: f32 = 101_325.0;
/// Vitesse du son au niveau de la mer (m/s).
pub const C0: f32 = 340.3;
/// Masse volumique de l'air au niveau de la mer (kg/m³).
pub const RHO0: f32 = 1.225;
/// Énergie d'une kilotonne (J).
pub const KT: f64 = 4.184e12;
/// Part de l'énergie rayonnée en chaleur par une explosion aérienne sous 15 000 ft
/// (G&D table 7.88, Brode éq. 82).
pub const PART_THERMIQUE: f32 = 0.35;
/// Hauteur de la tropopause (m), moyenne en hiver aux latitudes de la France (à prendre
/// d'ARPEGE avec le format météo v2).
pub const TROPOPAUSE: f32 = 11_000.0;
/// 1 cal/cm² en J/m².
pub const CAL_CM2: f32 = 41_840.0;
/// 1 psi en Pa.
pub const PSI: f32 = 6894.757;
/// Constante de Stefan-Boltzmann (W/m²/K⁴).
const SIGMA: f32 = 5.670_374e-8;
/// Pied (m).
const PIED: f32 = 0.3048;

/// Une explosion : rendement et hauteur au-dessus du sol (point zéro).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Explosion {
    /// Rendement nucléaire (kt) ; pour une explosion chimique, celui de même souffle.
    pub kt: f32,
    /// Hauteur de l'explosion au-dessus du sol (m).
    pub hauteur: f32,
    /// Nucléaire : une impulsion thermique (éclair, fluence) ; chimique : aucune.
    pub thermique: bool,
}

/// Souffle d'une explosion chimique rapporté à celui d'une explosion nucléaire de même rendement :
/// tout le rendement contre la moitié environ (G&D § 3.01).
pub const SOUFFLE_CHIMIQUE: f32 = 2.0;

/// Nuage à un instant : tore (la boule de feu montée), colonne de poussière, chapeau.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nuage {
    /// Hauteur du centre du tore au-dessus du point zéro au sol (m).
    pub centre: f32,
    /// Grand rayon du tore (m).
    pub rayon: f32,
    /// Petit rayon du tore (m) : demi-épaisseur.
    pub epaisseur: f32,
    /// Sommet du nuage (m).
    pub sommet: f32,
    /// Base du nuage (m).
    pub base: f32,
    /// Sommet de la colonne de poussière aspirée du sol (m).
    pub colonne: f32,
    /// Rayon de la colonne (m).
    pub rayon_colonne: f32,
    /// Étalement sous la tropopause (0 à 1) : le chapeau devient enclume.
    pub etalement: f32,
}

// ---------------------------------------------------------------------------- Brode 1987

impl crate::catalogue::Charge {
    /// La loi de son explosion, sans éclats (G-05) : nucléaire ou chimique, à sa hauteur.
    pub fn loi(&self) -> Explosion {
        if self.nucleaire {
            Explosion::new(self.rendement * 1.0e-6, self.hauteur)
        } else {
            Explosion::chimique(self.rendement, self.hauteur)
        }
    }

    /// Distance de sécurité (m) autour du point d'impact : jusqu'où ses éclats portent, ou son
    /// souffle atteint encore `blessure` (psi), la surpression qui blesse un humain (G-05).
    pub fn securite(&self, blessure: f32) -> f32 {
        self.loi().portee_surpression(blessure * PSI).max(self.eclats.map_or(0.0, |e| e.rayon))
    }
}

/// Surpression de crête au sol (psi), Brode éq. 62 (version du texte). `x`, `y` : distance au
/// sol et hauteur réduites (ft/kt^⅓).
fn brode_crete(x: f32, y: f32) -> f32 {
    let p = |a: f32, b: f32| libm::powf(a, b);
    let x = x.max(1e-3);
    let y = y.max(1e-3);
    let rr = libm::hypotf(x, y);
    let r = rr / 1000.0;
    let yk = y / 1000.0;
    let z = (y / x).min(100.0);
    let a = 1.22 - 3.908 * z * z / (1.0 + 810.2 * p(z, 5.0));
    let b = 2.321 + 6.195 * p(z, 18.0) / (1.0 + 1.113 * p(z, 18.0))
        - 0.03831 * p(z, 17.0) / (1.0 + 0.02415 * p(z, 17.0))
        + 0.6692 / (1.0 + 4164.0 * p(z, 8.0));
    let c = 4.153 - 1.149 * p(z, 18.0) / (1.0 + 1.641 * p(z, 18.0)) - 1.1 / (1.0 + 2.771 * p(z, 2.5));
    let d = -4.166 + 25.76 * p(z, 1.75) / (1.0 + 1.382 * p(z, 18.0)) + 8.257 * z / (1.0 + 3.219 * z);
    let e = 1.0 - 0.004642 * p(z, 18.0) / (1.0 + 0.003886 * p(z, 18.0));
    let f = 0.6096 + 2.879 * p(z, 9.25) / (1.0 + 2.359 * p(z, 14.5)) - 17.15 * z * z / (1.0 + 71.66 * p(z, 3.0));
    let g = 1.83 + 5.361 * z * z / (1.0 + 0.3139 * p(z, 6.0));
    let h = 8.808 * p(z, 1.5) / (1.0 + 154.5 * p(z, 3.5))
        - (0.2905 + 64.67 * p(z, 5.0)) / (1.0 + 441.5 * p(z, 5.0))
        - 1.389 * z / (1.0 + 49.03 * p(z, 5.0))
        + 1.094 * r * r / ((781.2 - 123.4 * r + 37.98 * p(r, 1.5) + r * r) * (1.0 + 2.0 * yk));
    let j = 0.000629 * p(yk, 4.0) / (3.493e-9 + p(yk, 4.0)) - 2.67 * yk * yk / (1.0 + 1.0e7 * p(yk, 4.3));
    let k = 5.18 + 0.2803 * p(yk, 3.5) / (3.788e-6 + p(yk, 4.0));
    10.47 / p(r, a) + b / p(r, c) + d * e / (1.0 + f * p(r, g)) + h + j / p(r, k)
}

/// Arrivée du choc en air libre (ms/kt^⅓) à la distance réduite `r` (kft/kt^⅓) (Brode u(R)).
fn brode_u(r: f32) -> f32 {
    let r2 = r * r;
    let r8 = r2 * r2 * r2 * r2;
    (0.543 - 21.8 * r + 386.0 * r2 + 2383.0 * r2 * r) * r8
        / (2.99e-14 - 1.91e-10 * r2 + 1.032e-6 * r2 * r2 - 4.43e-6 * r2 * r2 * r2
            + (1.028 + 2.087 * r + 2.69 * r2) * r8)
}

/// Arrivée du choc d'une explosion au sol (ms/kt^⅓) (Brode w(R)).
fn brode_w(r: f32) -> f32 {
    let r2 = r * r;
    let r8 = r2 * r2 * r2 * r2;
    (1.086 - 34.605 * r + 486.3 * r2 + 2383.0 * r2 * r) * r8
        / (3.0137e-13 - 1.2128e-9 * r2 + 4.128e-6 * r2 * r2 - 1.116e-5 * r2 * r2 * r2
            + (1.632 + 2.629 * r + 2.69 * r2) * r8)
}

/// Distance réduite (ft/kt^⅓) où commence la réflexion de Mach, pour une hauteur réduite `y`.
fn brode_xm(y: f32) -> f32 {
    170.0 * y / (1.0 + 60.0 * libm::powf(y, 0.25)) + 2.89 * libm::powf(y / 100.0, 2.5)
}

/// Arrivée du choc au sol (ms/kt^⅓) (programme Fortran `PT` de Brode).
fn brode_arrivee(x: f32, y: f32) -> f32 {
    let x = x.max(1e-3);
    let r = libm::hypotf(x, y) / 1000.0;
    let xm = brode_xm(y);
    let u = brode_u(r);
    if x < xm { u } else { u * xm / x + brode_w(r) * (1.0 - xm / x) }
}

/// Durée de la phase positive (ms/kt^⅓) (Brode éq. 63), `tau` l'arrivée réduite.
fn brode_phase_positive(x: f32, y: f32, tau: f32) -> f32 {
    let p = |a: f32, b: f32| libm::powf(a, b);
    let s2 = 1.0
        - 15.18 * p(y / 100.0, 3.5) / (1.0 + 15.18 * p(y / 100.0, 3.5))
        - (0.02441 * p(y / 1.0e6, 2.0) / (1.0 + 9000.0 * p(y / 100.0, 7.0))) * (1.0e10 / (0.441 + p(x / 100.0, 10.0)));
    ((1_640_700.0 + 24_629.0 * tau + 416.15 * tau * tau) / (10_880.0 + 619.76 * tau + tau * tau))
        * (0.4
            + 0.001204 * p(tau, 1.5) / (1.0 + 0.001559 * p(tau, 1.5))
            + (0.6126 + 0.5486 * p(tau, 0.25) / (1.0 + 0.00357 * p(tau, 1.5))
                - 3.47 * p(tau, 0.637) / (1.0 + 5.696 * p(tau, 0.645)))
                * s2)
}

/// Sous-pression (psi, négative) de la phase négative à `tn` (0 à 1, part de sa durée), pour
/// une surpression de crête `ps` (psi) (Brode éq. 61).
fn brode_negative(ps: f32, tn: f32) -> f32 {
    if tn <= 0.0 || tn >= 1.0 {
        return 0.0;
    }
    let p = |a: f32, b: f32| libm::powf(a, b);
    let an = 0.2532 * ps / (1.0 + 0.1262 * ps) + 413.2 * p(ps / 100.0, 4.0) / (1.0 + 668.1 * p(ps / 100.0, 5.0));
    let bn = 2.481 * ps / (1.0 + 0.004272 * p(ps, 1.7));
    let cn = 18.55 * p(ps / 100.0, 8.0) / (1.0 + 2.75 * p(ps / 100.0, 7.335));
    -14.696 * an * tn * (1.0 - tn) / (1.0 + bn * tn * tn + cn * tn * tn * tn)
}

// ---------------------------------------------------------------------------- thermique

/// Primitive de l'impulsion normalisée 2τ²/(1+τ⁴) (en unités de t_max), nulle en 0 ; π/√2 à
/// l'infini (Brode éq. 78).
fn impulsion_cumulee(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let r2 = core::f32::consts::SQRT_2;
    libm::atan2f(r2 * x, 1.0 - x * x) / r2 + libm::logf((x * x - r2 * x + 1.0) / (x * x + r2 * x + 1.0)) / (2.0 * r2)
}

/// Intégrale totale de l'impulsion normalisée : π/√2.
const IMPULSION_TOTALE: f32 = core::f32::consts::PI / core::f32::consts::SQRT_2;

/// Boule de feu d'un tir de 20 kt (G&D fig. 2.121, lue à ±10 %) : temps (s), rayon (pieds).
/// Mise à l'échelle : temps et rayons × (W/20)^0,4 (G&D § 2.126).
const BOULE_20KT: [(f32, f32); 7] =
    [(1.0e-4, 50.0), (1.0e-3, 123.0), (4.0e-3, 200.0), (0.016, 380.0), (0.1, 557.0), (0.4, 700.0), (1.0, 730.0)];

impl Explosion {
    /// Explosion de `kt` kilotonnes à `hauteur` mètres du sol.
    pub fn new(kt: f32, hauteur: f32) -> Explosion {
        Explosion { kt: kt.max(0.001), hauteur: hauteur.max(0.0), thermique: true }
    }

    /// Explosion chimique de `kg` kilogrammes d'équivalent TNT à `hauteur` mètres du sol (bombe,
    /// obus, roquette, missile) : le souffle seul.
    pub fn chimique(kg: f32, hauteur: f32) -> Explosion {
        Explosion { kt: (SOUFFLE_CHIMIQUE * kg * 1.0e-6).max(1.0e-9), hauteur: hauteur.max(0.0), thermique: false }
    }

    /// 300 kt à 1,5 km : la vraie tête de l'ASMP-A, repère des lois (celle du jeu est au catalogue, G-05).
    pub fn tna() -> Explosion {
        Explosion::new(300.0, 1500.0)
    }

    /// 100 kt à 1 km : la vraie tête du M51, de même.
    pub fn tno() -> Explosion {
        Explosion::new(100.0, 1000.0)
    }

    /// W^⅓.
    fn m(&self) -> f32 {
        libm::cbrtf(self.kt)
    }

    /// Distance au sol et hauteur réduites (ft/kt^⅓).
    fn reduites(&self, distance_sol: f32) -> (f32, f32) {
        let k = 1.0 / (PIED * self.m());
        (distance_sol.max(0.0) * k, self.hauteur * k)
    }

    // ------------------------------------------------------------------ thermique

    /// Temps du premier éclair (s) : W^⅓ ms (Brode éq. 79).
    pub fn t_premier(&self) -> f32 {
        1.0e-3 * self.m()
    }

    /// Temps du minimum entre les deux éclairs (s) : 3,13 W^0,44 ms (Brode éq. 80).
    pub fn t_min(&self) -> f32 {
        3.13e-3 * libm::powf(self.kt, 0.44)
    }

    /// Temps du second maximum (s) : 0,0417 W^0,44 (G&D § 7.85, Brode éq. 76). 300 kt : 0,51 s.
    pub fn t_max(&self) -> f32 {
        0.0417 * libm::powf(self.kt, 0.44)
    }

    /// Énergie thermique totale (J).
    pub fn energie_thermique(&self) -> f64 {
        if !self.thermique {
            return 0.0;
        }
        f64::from(PART_THERMIQUE) * f64::from(self.kt) * KT
    }

    /// Puissance rayonnée au second maximum (W), normalisée sur l'énergie thermique.
    pub fn puissance_max(&self) -> f32 {
        (self.energie_thermique() / f64::from(self.t_max() * IMPULSION_TOTALE)) as f32
    }

    /// Puissance rayonnée rapportée au second maximum à l'instant `t` (s) : premier éclair
    /// (bosse log-normale de même hauteur centrée sur `t_premier`, 0,3 % de l'énergie), creux à
    /// environ 2 % vers `t_min`, second maximum (Brode éq. 75), décroissance de quelques
    /// secondes. C'est la courbe des détecteurs des satellites (bhangmètres).
    pub fn puissance(&self, t: f32) -> f32 {
        if t <= 0.0 {
            return 0.0;
        }
        let t1 = self.t_premier();
        let s = libm::logf(self.t_min() / t1) / libm::sqrtf(2.0 * libm::logf(100.0));
        let l = libm::logf(t / t1);
        let premier = libm::expf(-l * l / (2.0 * s * s));
        let x = t / self.t_max();
        let x2 = x * x;
        premier + 2.0 * x2 / (1.0 + x2 * x2)
    }

    /// Part de l'énergie thermique déjà émise à l'instant `t` (0 à 1, second éclair).
    pub fn part_emise(&self, t: f32) -> f32 {
        (impulsion_cumulee(t / self.t_max()) / IMPULSION_TOTALE).clamp(0.0, 1.0)
    }

    /// Transmission de l'air sur la distance oblique `d` (m) par une visibilité `v` (m),
    /// diffusion comprise : (1 + 1,9 d/v) e^(−2,9 d/v) (Brode éq. 86).
    pub fn transmission(d: f32, v: f32) -> f32 {
        let x = d / v.max(100.0);
        ((1.0 + 1.9 * x) * libm::expf(-2.9 * x)).clamp(0.0, 1.0)
    }

    /// Fluence (J/m²) reçue face à l'explosion à la distance oblique `d` (m), par une visibilité
    /// `v` (m), une fois toute l'impulsion émise (Brode éq. 85 à 88). 300 kt à 1,5 km, 20 km
    /// de visibilité : 21,5 cal/cm² à 5 km au sol, 9,7 à 7 km, 3,7 à 10 km.
    pub fn fluence(&self, d: f32, v: f32) -> f32 {
        self.fluence_nuages(d, v, 1.0, 1.0)
    }

    /// Fluence avec les facteurs des nuages : `a` pour une couche entre l'explosion et le sol
    /// (1 sans nuage, jusqu'à 1/10), `b` pour un plafond au-dessus de l'explosion ou de la neige
    /// au sol (1 à 1,9).
    pub fn fluence_nuages(&self, d: f32, v: f32, a: f32, b: f32) -> f32 {
        let d = f64::from(d.max(1.0));
        let q = self.energie_thermique() / (4.0 * core::f64::consts::PI * d * d);
        q as f32 * a * b * Explosion::transmission(d as f32, v)
    }

    // ------------------------------------------------------------------ boule de feu

    /// Rayon maximal de la boule de feu (m) : 730 pieds à 20 kt, × (W/20)^0,4 (300 kt : 657 m).
    pub fn rayon_boule_max(&self) -> f32 {
        BOULE_20KT[BOULE_20KT.len() - 1].1 * PIED * libm::powf(self.kt / 20.0, 0.4)
    }

    /// Rayon de la boule de feu (m) à l'instant `t` (s) : courbe de G&D fig. 2.121 mise à
    /// l'échelle, interpolée en log-log ; avant son premier point, Taylor-Sedov.
    pub fn rayon_boule(&self, t: f32) -> f32 {
        if t <= 0.0 {
            return 0.0;
        }
        let k = libm::powf(self.kt / 20.0, 0.4);
        let t20 = t / k;
        let (t0, r0) = BOULE_20KT[0];
        if t20 <= t0 {
            let e = f64::from(self.kt) * KT;
            return 1.033 * libm::pow(e * f64::from(t) * f64::from(t) / f64::from(RHO0), 0.2) as f32;
        }
        let mut r = BOULE_20KT[BOULE_20KT.len() - 1].1;
        for w in BOULE_20KT.windows(2) {
            let ((ta, ra), (tb, rb)) = (w[0], w[1]);
            if t20 <= tb {
                let f = libm::logf(t20 / ta) / libm::logf(tb / ta);
                r = libm::expf(libm::logf(ra) + f * libm::logf(rb / ra));
                break;
            }
        }
        let _ = r0;
        r * PIED * k
    }

    /// Température apparente de la surface de la boule de feu (K) à l'instant `t` : corps
    /// noir de la puissance rayonnée sur sa surface (G&D éq. 7.83.1). 300 kt : environ 3 500 K au
    /// creux, 6 500 K au second maximum ; plus de rouge visible au-delà d'une minute.
    pub fn temperature(&self, t: f32) -> f32 {
        if t <= 0.0 {
            return 0.0;
        }
        let r = self.rayon_boule(t).max(1.0);
        let p = self.puissance_max() * self.puissance(t);
        libm::powf(p / (SIGMA * 4.0 * core::f32::consts::PI * r * r), 0.25)
    }

    // ------------------------------------------------------------------ souffle

    /// Distance oblique du point du sol à `distance_sol` (m) du point zéro.
    pub fn oblique(&self, distance_sol: f32) -> f32 {
        libm::hypotf(distance_sol, self.hauteur)
    }

    /// Surpression de crête au sol (Pa) à `distance_sol` (m) (Brode éq. 62). 300 kt à 1,5 km :
    /// 14,9 psi à 2 km, 3,85 à 5 km, 0,91 à 13 km ; 33,6 sous le point zéro.
    pub fn surpression(&self, distance_sol: f32) -> f32 {
        // Au-delà de 30 km (à 300 kt ; à l'échelle W^⅓), l'ajustement de Brode sort de son domaine
        // (il devient négatif vers 50 km) : l'onde y décroît comme une onde acoustique sphérique,
        // en 1/r depuis la dernière valeur sûre.
        let loin = 30_000.0 * libm::cbrtf(self.kt / 300.0);
        if distance_sol > loin {
            return self.surpression(loin) * self.oblique(loin) / self.oblique(distance_sol);
        }
        let (x, y) = self.reduites(distance_sol);
        brode_crete(x, y).max(0.0) * PSI
    }

    /// Distance au sol (m) jusqu'où la surpression de crête atteint encore `pa` (Pa) : la plus
    /// grande, l'onde pouvant croître un peu loin du point zéro d'une explosion aérienne
    /// (réflexion de Mach) ; 0 si elle ne l'atteint nulle part.
    pub fn portee_surpression(&self, pa: f32) -> f32 {
        // Du plus loin au plus près, par pas géométriques de 2 % : la première distance où l'onde atteint `pa` est la
        // bonne. Au-delà de `loin`, elle décroît en 1/r : l'ajustement de Brode, coûteux, ne s'y évalue qu'une fois.
        let echelle = libm::cbrtf(self.kt / 300.0);
        let (loin, fin) = (30_000.0 * echelle, 30.0 * 30_000.0 * echelle);
        let au_dela = self.surpression(loin) * self.oblique(loin);
        let atteint = |d: f32| {
            let crete = if d > loin { au_dela / self.oblique(d) } else { self.surpression(d) };
            crete >= pa
        };
        let pas = core::iter::successors(Some(0.01f32), |d| Some(d * 1.02));
        let pas: Vec<f32> = pas.take_while(|d| *d < fin).collect();
        let Some(mut a) = pas.into_iter().rfind(|d| atteint(*d)) else { return 0.0 };
        let mut b = a * 1.02;
        for _ in 0..30 {
            let (m, avant) = (0.5 * (a + b), (a, b));
            if atteint(m) {
                a = m;
            } else {
                b = m;
            }
            if (a, b) == avant {
                break;
            }
        }
        a
    }

    /// Temps d'arrivée du choc au sol (s) à `distance_sol` (m). 300 kt à 1,5 km : 4,3 s à 2 km,
    /// 11,3 s à 5 km, 33,7 s à 13 km.
    pub fn arrivee(&self, distance_sol: f32) -> f32 {
        let (x, y) = self.reduites(distance_sol);
        1.0e-3 * self.m() * brode_arrivee(x, y)
    }

    /// Temps d'arrivée du choc (s) en air libre à la distance oblique `r` (m) de l'explosion.
    pub fn arrivee_oblique(&self, r: f32) -> f32 {
        1.0e-3 * self.m() * brode_u(r / (PIED * self.m() * 1000.0))
    }

    /// Rayon (m) du front de choc en air libre à l'instant `t`.
    pub fn front_libre(&self, t: f32) -> f32 {
        let (mut a, mut b) = (0.0f32, 80_000.0f32);
        for _ in 0..40 {
            let m = 0.5 * (a + b);
            if self.arrivee_oblique(m) < t { a = m } else { b = m }
        }
        a
    }

    /// Distance au sol (m) atteinte par le front de choc à l'instant `t` (0 avant qu'il ne
    /// touche le sol sous le point zéro).
    pub fn front_au_sol(&self, t: f32) -> f32 {
        if t < self.arrivee(0.0) {
            return 0.0;
        }
        let (mut a, mut b) = (0.0f32, 80_000.0f32);
        for _ in 0..40 {
            let m = 0.5 * (a + b);
            if self.arrivee(m) < t { a = m } else { b = m }
        }
        a
    }

    /// Durée de la phase positive (s) au sol à `distance_sol` (m) (Brode éq. 63).
    pub fn duree_positive(&self, distance_sol: f32) -> f32 {
        let (x, y) = self.reduites(distance_sol);
        let tau = brode_arrivee(x, y);
        1.0e-3 * self.m() * brode_phase_positive(x, y, tau)
    }

    /// Durée de la phase négative (s) : 1 051 W^⅓ ms, quelle que soit la distance (Brode).
    pub fn duree_negative(&self) -> f32 {
        1.051 * self.m()
    }

    /// Sous-pression la plus forte de la phase négative (Pa, positive) à `distance_sol` (m).
    pub fn sous_pression(&self, distance_sol: f32) -> f32 {
        let ps = self.surpression(distance_sol) / PSI;
        (1..64).map(|k| -brode_negative(ps, k as f32 / 64.0)).fold(0.0, f32::max) * PSI
    }

    /// Vent de crête derrière le front (m/s) au sol à `distance_sol` (m) (Rankine-Hugoniot).
    pub fn vent_crete(&self, distance_sol: f32) -> f32 {
        vent_de_crete(self.surpression(distance_sol))
    }

    /// Vent au sol (m/s) à `distance_sol` (m) et à l'instant `t` (s), compté positivement en
    /// s'éloignant du point zéro : nul avant le choc ; phase positive, le vent de Rankine-Hugoniot
    /// d'une surpression qui décroît en (1 − τ)e^(−τ) ; puis phase négative, vent vers le point
    /// zéro de l'acoustique linéaire, ΔP⁻/(ρ₀c₀) : la réaspiration.
    pub fn vent(&self, distance_sol: f32, t: f32) -> f32 {
        let ta = self.arrivee(distance_sol);
        if t < ta {
            return 0.0;
        }
        let dp = self.duree_positive(distance_sol).max(0.01);
        let ps = self.surpression(distance_sol);
        if ps <= 0.0 {
            return 0.0;
        }
        let tau = (t - ta) / dp;
        if tau < 1.0 {
            return vent_de_crete(ps * (1.0 - tau) * libm::expf(-tau));
        }
        let tn = (t - ta - dp) / self.duree_negative();
        brode_negative(ps / PSI, tn) * PSI / (RHO0 * C0)
    }

    // ------------------------------------------------------------------ nuage

    /// Sommet du nuage stabilisé (m) : ajustement du projet sur G&D fig. 9.96, 11,8 km à
    /// 100 kt, 15,7 km à 300 kt (× (W/100)^0,26).
    pub fn sommet_stabilise(&self) -> f32 {
        11_800.0 * libm::powf(self.kt / 100.0, 0.26)
    }

    /// Base du nuage stabilisé (m) : environ la moitié du sommet (G&D § 2.17 ; 7,7 km à 300 kt).
    pub fn base_stabilisee(&self) -> f32 {
        0.49 * self.sommet_stabilise()
    }

    /// Rayon du chapeau stabilisé (m) : 2 340 W^0,431 pieds (Miller, 1963 ; 300 kt : 8,3 km).
    pub fn rayon_stabilise(&self) -> f32 {
        2340.0 * PIED * libm::powf(self.kt, 0.431)
    }

    /// Part de la montée du sommet faite à l'instant `t` (0 à 1) : ajustement du projet sur
    /// G&D table 2.12 (1 Mt) : 1 − e^(−t/τ), τ = 107 s à 1 Mt (15 % à 18 s, 46 % à 66 s, 75 % à
    /// 150 s, 88 % à 228 s), τ selon la racine de la hauteur finale ; départ adouci.
    pub fn montee(&self, t: f32) -> f32 {
        let tau = 107.0 * libm::sqrtf(self.sommet_stabilise() / 20_500.0);
        let t = t.max(0.0);
        (1.0 - libm::expf(-t / tau)) * (1.0 - libm::expf(-(t / 6.0) * (t / 6.0)))
    }

    /// Nuage à l'instant `t` (s) : la boule montée en tore, la colonne de poussière, l'enclume.
    pub fn nuage(&self, t: f32) -> Nuage {
        let t = t.max(0.0);
        let rb = self.rayon_boule(t);
        let g = self.montee(t);
        let sommet = self.hauteur + rb + (self.sommet_stabilise() - self.hauteur - rb) * g;
        // Sous une dizaine de kilotonnes, le chapeau de Miller est plus étroit que le nuage n'est haut : il reste un tore.
        let epaisseur_finale =
            (0.5 * (self.sommet_stabilise() - self.base_stabilisee())).min(0.6 * self.rayon_stabilise());
        let epaisseur = rb + (epaisseur_finale - rb) * g;
        let centre = sommet - epaisseur;
        // Le tore s'élargit en montant ; le chapeau finit au rayon de Miller (tore + épaisseur).
        let rayon = 0.3 * rb + ((self.rayon_stabilise() - epaisseur_finale).max(0.0) - 0.3 * rb) * g;
        // Enclume : au-delà de la tropopause, le nuage s'étale.
        let etalement = ((sommet - TROPOPAUSE) / 3000.0).clamp(0.0, 1.0) * g;
        // Colonne : la poussière soulevée par le choc réfléchi monte derrière la boule, avec
        // quelques secondes de retard, moins vite qu'elle (G&D § 2.09).
        let depart = self.arrivee(0.0) + 2.0;
        let colonne = if t > depart { (centre - epaisseur) * (1.0 - libm::expf(-(t - depart) / 50.0)) } else { 0.0 };
        Nuage {
            centre,
            rayon,
            epaisseur,
            sommet,
            base: centre - epaisseur,
            colonne,
            // Pied : environ le quart du rayon du chapeau à ces rendements (G&D § 2.17).
            rayon_colonne: 0.15 * self.rayon_boule_max() + 0.2 * (rayon + epaisseur) * g,
            etalement,
        }
    }
}

/// Vent de crête derrière le front (m/s) pour une surpression `p` (Pa) (Rankine-Hugoniot).
/// 5 psi (34,5 kPa) : environ 73 m/s (G&D table 3.07 : 163 mph).
pub fn vent_de_crete(p: f32) -> f32 {
    let x = p / P0;
    (5.0 * x / 7.0) * C0 / libm::sqrtf(1.0 + 6.0 * x / 7.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proche(a: f32, b: f32, tol: f32) -> bool {
        (a - b).abs() <= tol * b.abs()
    }

    #[test]
    fn souffle_de_brode() {
        // Valeurs de la transcription de référence de Brode (P-27), 300 kt à 1,5 km et 100 kt à 1 km.
        let cas = [
            (Explosion::tna(), 0.0, 33.5597, 1.900, 1.141),
            (Explosion::tna(), 2000.0, 14.9176, 4.252, 1.753),
            (Explosion::tna(), 5000.0, 3.8507, 11.337, 2.456),
            (Explosion::tna(), 13_000.0, 0.9068, 33.727, 2.938),
            (Explosion::tno(), 2000.0, 9.2182, 4.153, 1.399),
            (Explosion::tno(), 13_000.0, 0.4705, 34.842, 2.107),
        ];
        for (e, r, psi, ta, dp) in cas {
            let p = e.surpression(r) / PSI;
            assert!(proche(p, psi, 0.01), "{} kt à {r} m : {p} psi au lieu de {psi}", e.kt);
            assert!(proche(e.arrivee(r), ta, 0.01), "arrivée {} au lieu de {ta}", e.arrivee(r));
            assert!(proche(e.duree_positive(r), dp, 0.01), "phase positive {} au lieu de {dp}", e.duree_positive(r));
        }
        let e = Explosion::tna();
        // Phase négative : 7,0 s ; sous-pression d'environ 1,15 psi à 5 km.
        assert!(proche(e.duree_negative(), 7.0, 0.02));
        assert!(proche(e.sous_pression(5000.0) / PSI, 1.153, 0.03), "{}", e.sous_pression(5000.0) / PSI);
        // Rankine-Hugoniot : 5 psi, environ 73 m/s ; 3,85 psi à 5 km : environ 58 m/s.
        assert!((vent_de_crete(5.0 * PSI) - 73.0).abs() < 2.0);
        assert!((e.vent_crete(5000.0) - 58.0).abs() < 3.0);
        // Le vent s'inverse après la phase positive : la réaspiration.
        let ta = e.arrivee(5000.0);
        let dp = e.duree_positive(5000.0);
        assert!(e.vent(5000.0, ta + 0.01) > 50.0);
        let retour = (1..100).map(|k| e.vent(5000.0, ta + dp + k as f32 * 0.07)).fold(0.0, f32::min);
        assert!((-25.0..-10.0).contains(&retour), "vent de retour {retour}");
        assert_eq!(e.vent(5000.0, ta - 0.1), 0.0);
        let r = e.front_au_sol(ta);
        assert!((r - 5000.0).abs() < 5.0, "front {r}");
        // Loin, hors du domaine de Brode : toujours positive, décroissante, vent fini.
        let mut avant = f32::MAX;
        for k in 1..=150 {
            let d = k as f32 * 1000.0;
            let p = e.surpression(d);
            assert!(p > 0.0 && p < avant, "surpression à {d} m : {p}");
            avant = p;
            for s in [0.0, 1.0, 5.0, 12.0] {
                assert!(e.vent(d, e.arrivee(d) + s).is_finite(), "vent à {d} m");
            }
        }
    }

    #[test]
    fn double_eclair() {
        let e = Explosion::tna();
        assert!(proche(e.t_max(), 0.513, 0.01));
        assert!(proche(e.t_min(), 0.0385, 0.02));
        // Premier éclair à pleine hauteur, creux à quelques pour cent, second maximum.
        let p1 = (1..400).map(|k| e.puissance(k as f32 * 5e-5)).fold(0.0, f32::max);
        let creux = (1..400).map(|k| e.puissance(0.02 + k as f32 * 1e-4)).fold(f32::MAX, f32::min);
        assert!(p1 > 0.95 && creux < 0.05, "premier {p1}, creux {creux}");
        assert!((e.puissance(e.t_max()) - 1.0).abs() < 1e-2);
        let part = e.part_emise(10.0 * e.t_max());
        assert!((0.89..0.93).contains(&part), "part {part}");
        assert!((e.part_emise(1e6) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn explosion_chimique() {
        // Souffle d'un kilo de TNT au sol, contre Kingery et Bulmash (UFC 3-340-02, fig. 2-15,
        // explosion hémisphérique) : 250 kPa à 2 m, 110 kPa à 3 m, 40 kPa à 5 m, à 20 % près.
        let e = Explosion::chimique(1.0, 0.0);
        for (d, kpa) in [(2.0, 250.0), (3.0, 110.0), (5.0, 40.0)] {
            let p = e.surpression(d) / 1000.0;
            assert!((p / kpa - 1.0).abs() < 0.2, "{d} m : {p} kPa");
        }
        // Mise à l'échelle par W^⅓ : 1 000 kg à 10 fois la distance.
        let grosse = Explosion::chimique(1000.0, 0.0);
        assert!((grosse.surpression(30.0) / e.surpression(3.0) - 1.0).abs() < 0.01);
        // Ni éclair ni fluence.
        assert_eq!(e.energie_thermique(), 0.0);
        assert_eq!(grosse.fluence(10.0, 20_000.0), 0.0);
        // La portée d'une surpression : la plus grande distance qui l'atteint.
        let r = grosse.portee_surpression(15.0 * PSI);
        assert!(grosse.surpression(r * 0.99) >= 15.0 * PSI && grosse.surpression(r * 1.01) < 15.0 * PSI);
        // Une explosion nucléaire aérienne : la portée passe la bosse de la réflexion de Mach ;
        // au sol, sa crête n'atteint pas 50 psi.
        let tna = Explosion::tna();
        let r = tna.portee_surpression(15.0 * PSI);
        assert!((1500.0..2500.0).contains(&r) && tna.surpression(r * 1.01) < 15.0 * PSI, "{r}");
        assert_eq!(tna.portee_surpression(50.0 * PSI), 0.0);
    }

    /// La portée est celle qu'on trouve en essayant toutes les distances, de la plus courte à la plus longue.
    #[test]
    fn portee_la_plus_grande() {
        for (kt, hauteur) in [(1e-6, 0.0), (1e-5, 0.0), (1e-4, 2.0), (0.02, 0.0), (15.0, 600.0), (300.0, 1500.0)] {
            let x = Explosion { kt, hauteur, thermique: false };
            for pa in [0.05, 0.2, 0.7, 1.5, 4.0, 15.0, 40.0, 1000.0].map(|psi| psi * PSI) {
                let fin = 30.0 * 30_000.0 * libm::cbrtf(kt / 300.0);
                let pas = core::iter::successors(Some(0.01f32), |d| Some(d * 1.02)).take_while(|d| *d < fin);
                let attendue = pas.filter(|d| x.surpression(*d) >= pa).last().map_or(0.0, |mut a| {
                    let mut b = a * 1.02;
                    for _ in 0..30 {
                        let m = 0.5 * (a + b);
                        *(if x.surpression(m) >= pa { &mut a } else { &mut b }) = m;
                    }
                    a
                });
                assert_eq!(x.portee_surpression(pa), attendue, "{kt} kt à {hauteur} m, {} psi", pa / PSI);
            }
        }
    }

    #[test]
    fn fluence_de_brode() {
        let e = Explosion::tna();
        for (r, q) in [(5000.0, 21.5), (7000.0, 9.7), (10_000.0, 3.7)] {
            let f = e.fluence(e.oblique(r), 20_000.0) / CAL_CM2;
            assert!(proche(f, q, 0.03), "{f} cal/cm² à {r} m au lieu de {q}");
        }
        assert!(e.fluence(5000.0, 5000.0) < e.fluence(5000.0, 40_000.0), "la brume protège");
    }

    #[test]
    fn boule_de_feu() {
        let e = Explosion::tna();
        assert!(proche(e.rayon_boule_max(), 657.0, 0.01));
        // Au creux, vers 270 m (G&D § 2.127 : 90 W^0,4 pieds).
        let r = e.rayon_boule(e.t_min());
        assert!((230.0..330.0).contains(&r), "rayon au creux {r}");
        assert!(e.rayon_boule(5.0) > 0.99 * e.rayon_boule_max());
        let t = e.temperature(e.t_max());
        assert!((5500.0..8500.0).contains(&t), "température {t}");
        let creux = e.temperature(e.t_min());
        assert!((2800.0..4500.0).contains(&creux), "température au creux {creux}");
        assert!(e.temperature(60.0) < 900.0, "plus de rouge visible après une minute");
    }

    #[test]
    fn nuage() {
        let e = Explosion::tna();
        assert!(proche(e.sommet_stabilise(), 15_700.0, 0.01));
        assert!(proche(e.base_stabilisee(), 7700.0, 0.02));
        assert!(proche(e.rayon_stabilise(), 8340.0, 0.01));
        let n0 = e.nuage(0.0);
        assert!(n0.centre <= e.hauteur + 1.0);
        let f = e.nuage(1200.0);
        assert!(proche(f.sommet, e.sommet_stabilise(), 0.02));
        assert!(f.etalement > 0.5, "enclume au-delà de la tropopause");
        // Montée du sommet la plus rapide : une centaine de m/s.
        let vmax = (10..600).map(|k| e.nuage(k as f32).sommet - e.nuage(k as f32 - 1.0).sommet).fold(0.0, f32::max);
        assert!((80.0..180.0).contains(&vmax), "vitesse de montée {vmax}");
    }

    /// Une petite arme, à hauteur réduite égale : même souffle à distance réduite égale, et un nuage bien formé.
    #[test]
    fn petite_arme() {
        let (petite, grosse) = (Explosion::new(1.0, 220.0), Explosion::tna());
        let k = libm::cbrtf(300.0);
        for d in [0.0, 300.0, 1000.0] {
            assert!(proche(petite.surpression(d), grosse.surpression(d * k), 0.05), "à {d} m");
        }
        assert!(petite.rayon_boule_max() < petite.hauteur, "la boule de feu ne touche pas le sol");
        let n = petite.nuage(600.0);
        assert!(n.rayon > 0.0 && n.rayon + n.epaisseur < 1.1 * petite.rayon_stabilise(), "un tore : {n:?}");
        assert!(n.base > petite.hauteur && n.etalement == 0.0, "{n:?}");
    }

    #[test]
    #[ignore]
    fn tableau() {
        for e in [Explosion::tna(), Explosion::tno()] {
            println!(
                "{} kt à {} m : t_max {:.3} s, t_min {:.4} s, boule {:.0} m",
                e.kt,
                e.hauteur,
                e.t_max(),
                e.t_min(),
                e.rayon_boule_max()
            );
            for r in [0.0, 1000.0, 2000.0, 3000.0, 5000.0, 7000.0, 10_000.0, 13_000.0, 20_000.0] {
                println!(
                    "  sol {r:>6.0} m : {:6.2} psi, arrivée {:6.2} s, vent {:5.1} m/s, retour {:5.1} m/s, fluence {:5.1} cal/cm²",
                    e.surpression(r) / PSI,
                    e.arrivee(r),
                    e.vent_crete(r),
                    e.sous_pression(r) / (RHO0 * C0),
                    e.fluence(e.oblique(r), 20_000.0) / CAL_CM2
                );
            }
            for t in [0.001, 0.005, 0.01, 0.04, 0.1, 0.5, 1.0, 3.0, 10.0, 30.0, 60.0] {
                println!(
                    "  t {t:>6.3} s : P {:.3}, R {:5.0} m, T {:5.0} K",
                    e.puissance(t),
                    e.rayon_boule(t),
                    e.temperature(t)
                );
            }
            for t in [10.0, 30.0, 60.0, 120.0, 240.0, 600.0] {
                let n = e.nuage(t);
                println!(
                    "  t {t:>4.0} s : sommet {:5.0}, centre {:5.0}, base {:5.0}, rayon {:5.0}, épaisseur {:5.0}, colonne {:5.0}, étalement {:.2}",
                    n.sommet, n.centre, n.base, n.rayon, n.epaisseur, n.colonne, n.etalement
                );
            }
        }
    }
}
