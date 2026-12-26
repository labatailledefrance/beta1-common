//! Heure légale des territoires (A-11) : le client l'affiche, le serveur y règle la journée des colons (A-15).
//! Hors du fingerprint : aucun message n'en dépend.

/// Millisecondes d'un jour.
const JOUR: i64 = 86_400_000;

/// Décalage de l'heure légale (minutes) dans la zone `zone` ([`crate::geo::ZONES`]) à l'heure `heure_ms` (UTC).
pub fn decalage(zone: u8, heure_ms: i64) -> i64 {
    let ete_europe = || {
        // Heure d'été européenne : du dernier dimanche de mars au dernier dimanche d'octobre, à 1 h UTC.
        let (an, _, _) = civil(heure_ms.div_euclid(JOUR));
        let dernier_dimanche = |mois: i64| {
            let fin = jours(an, mois + 1, 1) - 1;
            fin - (fin + 4).rem_euclid(7)
        };
        let debut = dernier_dimanche(3) * JOUR + 3_600_000;
        let fin = dernier_dimanche(10) * JOUR + 3_600_000;
        (debut..fin).contains(&heure_ms)
    };
    match zone {
        0 => 60 + if ete_europe() { 60 } else { 0 },
        1 => -240,
        2 => -180,
        3 => 240,
        4 => 180,
        // Saint-Pierre-et-Miquelon : −3 h, −2 h en été (règle nord-américaine, approchée par l'européenne).
        5 => -180 + if ete_europe() { 60 } else { 0 },
        _ => 0,
    }
}

/// Jours depuis 1970 d'une date civile (algorithme de H. Hinnant).
pub fn jours(an: i64, mois: i64, jour: i64) -> i64 {
    let (an, mois) = if mois > 12 { (an + 1, mois - 12) } else { (an, mois) };
    let y = if mois <= 2 { an - 1 } else { an };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (mois + if mois > 2 { -3 } else { 9 }) + 2) / 5 + jour - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// Date civile (an, mois, jour) de `j` jours depuis 1970.
pub fn civil(j: i64) -> (i64, i64, i64) {
    let z = j + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Heure légale du jour (h, de 0 à 24) dans la zone `zone` à l'heure `heure_ms` (UTC).
pub fn heure_du_jour(zone: u8, heure_ms: i64) -> f32 {
    ((heure_ms + decalage(zone, heure_ms) * 60_000).rem_euclid(JOUR) as f64 / 3_600_000.0) as f32
}

/// Jour légal (compté depuis le 1er janvier 1970) dans la zone `zone` à l'heure `heure_ms` (UTC).
pub fn jour_legal(zone: u8, heure_ms: i64) -> i64 {
    (heure_ms + decalage(zone, heure_ms) * 60_000).div_euclid(JOUR)
}

/// Instant (ms UTC) où commence le jour légal `jour` ([`jour_legal`]) dans la zone `zone`.
pub fn minuit(zone: u8, jour: i64) -> i64 {
    jour * JOUR - decalage(zone, jour * JOUR) * 60_000
}

/// Instant (ms UTC) du même jour légal que `heure_ms`, dans la zone `zone`, où il est `h` heures (heure légale, de 0 à
/// 24).
pub fn a_l_heure(zone: u8, heure_ms: i64, h: f32) -> i64 {
    let d = decalage(zone, heure_ms) * 60_000;
    let voulu = jour_legal(zone, heure_ms) * JOUR + (f64::from(h.clamp(0.0, 24.0)) * 3_600_000.0) as i64;
    voulu - d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(an: i64, mois: i64, jour: i64, h: i64, mn: i64) -> i64 {
        (jours(an, mois, jour) * 1440 + h * 60 + mn) * 60_000
    }

    #[test]
    fn dates() {
        assert_eq!(ms(1970, 1, 1, 0, 0), 0);
        assert_eq!(ms(2026, 11, 30, 12, 0), 1_796_040_000_000);
        assert_eq!(civil(jours(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(civil(jours(2026, 13, 1)), (2027, 1, 1));
    }

    #[test]
    fn heure_d_ete_et_territoires() {
        let h = |zone, t| (heure_du_jour(zone, t) * 60.0).round() as i64;
        // Hiver : UTC+1 ; été : UTC+2 ; bascules du 29 mars et du 25 octobre 2026 à 1 h UTC.
        assert_eq!(h(0, ms(2026, 11, 30, 12, 5)), 13 * 60 + 5);
        assert_eq!(h(0, ms(2026, 6, 21, 12, 0)), 14 * 60);
        assert_eq!([ms(2026, 3, 29, 0, 59), ms(2026, 3, 29, 1, 0)].map(|t| h(0, t)), [119, 180]);
        assert_eq!([ms(2026, 10, 25, 0, 59), ms(2026, 10, 25, 1, 0)].map(|t| h(0, t)), [179, 120]);
        assert_eq!(h(1, ms(2026, 11, 30, 2, 0)), 22 * 60);
        assert_eq!(h(3, ms(2026, 11, 30, 22, 30)), 150);
    }

    #[test]
    fn meme_jour_legal() {
        // Minuit passé à Paris, pas encore en UTC.
        let soir = ms(2026, 12, 1, 23, 30);
        assert_eq!(jour_legal(0, soir), jours(2026, 12, 2));
        assert_eq!(minuit(0, jours(2026, 12, 2)), ms(2026, 12, 1, 23, 0));
        assert_eq!(minuit(3, jours(2026, 7, 2)), ms(2026, 7, 1, 20, 0));
        for t in [ms(2030, 12, 3, 22, 40), ms(2030, 7, 14, 3, 5)] {
            let midi = a_l_heure(0, t, 12.0);
            assert_eq!((jour_legal(0, midi), heure_du_jour(0, midi)), (jour_legal(0, t), 12.0));
        }
        assert_eq!(heure_du_jour(3, a_l_heure(3, soir, 18.5)), 18.5);
    }
}
