//! Soleil et lune pour l'heure et le lieu réels (A-11 : cycle jour-nuit réel).
//!
//! Formules de basse précision de l'*Astronomical Almanac* (soleil à 0,01°
//! près, lune à 0,3° près entre 1950 et 2050), sans réfraction ni parallaxe :
//! largement assez pour éclairer une scène et décider s'il fait nuit. Le
//! serveur (vue de nuit) et le client (lumière, ciel) font le même calcul.
//! Hors du fingerprint : aucun message n'en dépend.

use crate::geodesie::Geo;

/// Position d'un astre dans le ciel local.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Astre {
    /// Azimut (radians), depuis le nord géographique, vers l'est.
    pub azimut: f64,
    /// Hauteur au-dessus de l'horizon (radians), négative sous l'horizon.
    pub hauteur: f64,
}

impl Astre {
    /// Direction de l'astre, vecteur unitaire (est, nord, zénith).
    pub fn direction(&self) -> [f64; 3] {
        let (sa, ca) = self.azimut.sin_cos();
        let (sh, ch) = self.hauteur.sin_cos();
        [ch * sa, ch * ca, sh]
    }
}

/// Lune : position et part éclairée du disque.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lune {
    /// Position.
    pub astre: Astre,
    /// Part éclairée du disque, de 0 (nouvelle lune) à 1 (pleine lune).
    pub eclairee: f64,
    /// Croissante (le côté éclairé est à l'ouest du disque vu de l'hémisphère nord).
    pub croissante: bool,
}

/// Jours depuis J2000.0 (1er janvier 2000, 12 h TT ; l'écart TT − UTC, une minute, est négligé).
fn jours_j2000(heure_ms: i64) -> f64 {
    heure_ms as f64 / 86_400_000.0 - 10_957.5
}

/// Longitude écliptique du soleil (degrés) et obliquité de l'écliptique (degrés).
fn soleil_ecliptique(n: f64) -> (f64, f64) {
    let l = 280.460 + 0.985_647_4 * n;
    let g = (357.528 + 0.985_600_3 * n).to_radians();
    (l + 1.915 * g.sin() + 0.020 * (2.0 * g).sin(), 23.439 - 0.000_000_4 * n)
}

/// Écliptique (longitude, latitude, degrés) → équatoriales (ascension droite, déclinaison, radians).
fn equatoriales(lambda: f64, beta: f64, eps: f64) -> (f64, f64) {
    let (l, b, e) = (lambda.to_radians(), beta.to_radians(), eps.to_radians());
    let (x, y, z) = (b.cos() * l.cos(), b.cos() * l.sin(), b.sin());
    let (y2, z2) = (y * e.cos() - z * e.sin(), y * e.sin() + z * e.cos());
    (y2.atan2(x), z2.clamp(-1.0, 1.0).asin())
}

/// Équatoriales → horizontales pour le lieu `g`, `n` jours après J2000.
fn horizontales(ad: f64, dec: f64, n: f64, g: Geo) -> Astre {
    // Temps sidéral de Greenwich (degrés), puis angle horaire local.
    let tsg = 280.460_618_37 + 360.985_647_366_29 * n;
    let h = (tsg + g.lon).to_radians() - ad;
    let phi = g.lat.to_radians();
    let hauteur = (phi.sin() * dec.sin() + phi.cos() * dec.cos() * h.cos()).clamp(-1.0, 1.0).asin();
    let azimut = (-h.sin()).atan2(dec.tan() * phi.cos() - phi.sin() * h.cos());
    Astre { azimut: azimut.rem_euclid(std::f64::consts::TAU), hauteur }
}

/// Soleil à l'heure `heure_ms` (UTC, millisecondes depuis 1970), vu de `g`.
pub fn soleil(heure_ms: i64, g: Geo) -> Astre {
    let n = jours_j2000(heure_ms);
    let (lambda, eps) = soleil_ecliptique(n);
    let (ad, dec) = equatoriales(lambda, 0.0, eps);
    horizontales(ad, dec, n, g)
}

/// Lune à l'heure `heure_ms` (UTC, millisecondes depuis 1970), vue de `g`.
pub fn lune(heure_ms: i64, g: Geo) -> Lune {
    let n = jours_j2000(heure_ms);
    let t = n / 36_525.0;
    let s = |a: f64, b: f64| (a + b * t).to_radians().sin();
    let lambda = 218.32 + 481_267.881 * t + 6.29 * s(135.0, 477_198.87) - 1.27 * s(259.3, -413_335.36)
        + 0.66 * s(235.7, 890_534.22)
        + 0.21 * s(269.9, 954_397.74)
        - 0.19 * s(357.5, 35_999.05)
        - 0.11 * s(186.5, 966_404.03);
    let beta = 5.13 * s(93.3, 483_202.02) + 0.28 * s(228.2, 960_400.89)
        - 0.28 * s(318.3, 6_003.15)
        - 0.17 * s(217.6, -407_332.21);
    let (lambda_soleil, eps) = soleil_ecliptique(n);
    let (ad, dec) = equatoriales(lambda, beta, eps);
    // Élongation : angle lune – soleil vu de la Terre.
    let ecart = (lambda - lambda_soleil).to_radians();
    let elongation = (beta.to_radians().cos() * ecart.cos()).clamp(-1.0, 1.0).acos();
    Lune { astre: horizontales(ad, dec, n, g), eclairee: (1.0 - elongation.cos()) / 2.0, croissante: ecart.sin() > 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Millisecondes UTC d'une date (calendrier grégorien proleptique).
    fn ms(an: i64, mois: i64, jour: i64, h: i64, mn: i64) -> i64 {
        // Jours depuis 1970 (algorithme de H. Hinnant, days_from_civil).
        let y = if mois <= 2 { an - 1 } else { an };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (mois + if mois > 2 { -3 } else { 9 }) + 2) / 5 + jour - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        ((era * 146_097 + doe - 719_468) * 86_400 + h * 3600 + mn * 60) * 1000
    }

    const PARIS: Geo = Geo { lat: 48.8566, lon: 2.3522 };

    #[test]
    fn date_de_reference() {
        assert_eq!(ms(1970, 1, 1, 0, 0), 0);
        assert_eq!(ms(2000, 1, 1, 12, 0), 946_728_000_000);
    }

    #[test]
    fn soleil_de_midi_au_solstice() {
        // Paris, 21 juin 2024 : midi solaire vers 11 h 52 UTC, hauteur 90 − 48,86 + 23,44 = 64,58°, plein sud.
        let a = soleil(ms(2024, 6, 21, 11, 52), PARIS);
        assert!((a.hauteur.to_degrees() - 64.58).abs() < 0.3, "{}", a.hauteur.to_degrees());
        assert!((a.azimut.to_degrees() - 180.0).abs() < 2.0, "{}", a.azimut.to_degrees());
        // Au solstice d'hiver : 90 − 48,86 − 23,44 = 17,7°.
        let b = soleil(ms(2024, 12, 21, 11, 51), PARIS);
        assert!((b.hauteur.to_degrees() - 17.7).abs() < 0.3, "{}", b.hauteur.to_degrees());
    }

    #[test]
    fn lever_et_coucher() {
        // Paris, 21 juin 2024 : lever 3 h 47 UTC (azimut 52°), coucher 19 h 58 UTC (308°),
        // à −0,83° (réfraction et demi-disque) ; on tolère 0,5°.
        let l = soleil(ms(2024, 6, 21, 3, 47), PARIS);
        assert!((l.hauteur.to_degrees() + 0.83).abs() < 0.5, "{}", l.hauteur.to_degrees());
        assert!((l.azimut.to_degrees() - 52.0).abs() < 2.0, "{}", l.azimut.to_degrees());
        let c = soleil(ms(2024, 6, 21, 19, 58), PARIS);
        assert!((c.hauteur.to_degrees() + 0.83).abs() < 0.5, "{}", c.hauteur.to_degrees());
        assert!((c.azimut.to_degrees() - 308.0).abs() < 2.0, "{}", c.azimut.to_degrees());
        // De nuit, sous l'horizon ; à La Réunion (hémisphère sud), le soleil de midi est au nord.
        assert!(soleil(ms(2024, 6, 21, 0, 0), PARIS).hauteur < -0.2);
        let r = soleil(ms(2024, 12, 21, 8, 20), Geo { lat: -21.1, lon: 55.5 });
        assert!(r.hauteur.to_degrees() > 85.0, "{}", r.hauteur.to_degrees());
    }

    #[test]
    fn phases_de_la_lune() {
        // Pleine lune le 25 janvier 2024 à 17 h 54 UTC, nouvelle lune le 11 janvier 2024 à 11 h 57.
        let p = lune(ms(2024, 1, 25, 17, 54), PARIS);
        assert!(p.eclairee > 0.99, "{}", p.eclairee);
        let n = lune(ms(2024, 1, 11, 11, 57), PARIS);
        assert!(n.eclairee < 0.01, "{}", n.eclairee);
        // Premier quartier le 18 janvier 2024 à 3 h 53 : moitié éclairée, croissante.
        let q = lune(ms(2024, 1, 18, 3, 53), PARIS);
        assert!((q.eclairee - 0.5).abs() < 0.03 && q.croissante, "{q:?}");
        assert!(!lune(ms(2024, 2, 2, 23, 18), PARIS).croissante);
    }

    #[test]
    fn lune_dans_le_ciel() {
        // Pleine lune du 25 janvier 2024 : opposée au soleil, haute vers minuit à Paris
        // (déclinaison +20° environ : hauteur ≈ 90 − 48,9 + 20 ≈ 61°), au sud.
        let l = lune(ms(2024, 1, 26, 0, 0), PARIS).astre;
        assert!((l.hauteur.to_degrees() - 61.0).abs() < 3.0, "{}", l.hauteur.to_degrees());
        assert!((l.azimut.to_degrees() - 180.0).abs() < 15.0, "{}", l.azimut.to_degrees());
        let d = l.direction();
        assert!(((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) - 1.0).abs() < 1e-12);
    }
}
