//! Conditions de vue (A-11) : ce que l'heure, la lune, les nuages, la pluie et le brouillard
//! laissent voir en un lieu. Le serveur en tire la vue des zombies et des humains, le client les
//! montre : un seul calcul.

use crate::astres::{lune, soleil};
use crate::catalogue::VueDeNuit;
use crate::geodesie::Geo;
use crate::protocol::{MeteoLocale, VISIBILITE_CLAIRE};

/// Hauteur du soleil (degrés) sous laquelle la nuit est complète : la fin du crépuscule nautique,
/// quand l'horizon ne se distingue plus.
const NUIT: f64 = -12.0;

/// Conditions de vue en un lieu, à une heure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Conditions {
    /// Lumière du soleil : 1 quand il est levé, 0 la nuit, entre les deux au crépuscule.
    pub jour: f32,
    /// Lumière de la lune, de 0 à 1 (pleine lune au zénith, ciel clair) ; 0 en plein jour, où
    /// elle ne compte pas.
    pub lune: f32,
    /// Visibilité (m) : brume, brouillard, pluie, neige ([`MeteoLocale::visibilite`]).
    pub visibilite: f32,
}

impl Conditions {
    /// En plein jour, par temps clair.
    pub const PLEIN_JOUR: Conditions = Conditions { jour: 1.0, lune: 0.0, visibilite: VISIBILITE_CLAIRE };

    /// Conditions en `g` à l'heure `heure_ms` (UTC, millisecondes depuis 1970), sous la météo `m`.
    pub fn new(heure_ms: i64, g: Geo, m: &MeteoLocale) -> Conditions {
        let jour = (1.0 - soleil(heure_ms, g).hauteur.to_degrees() / NUIT).clamp(0.0, 1.0) as f32;
        let lune = if jour < 1.0 {
            let l = lune(heure_ms, g);
            let ciel = 1.0 - f64::from(m.nuages.min(100)) / 100.0;
            (l.eclairee * l.astre.hauteur.sin().max(0.0) * ciel) as f32
        } else {
            0.0
        };
        Conditions { jour, lune, visibilite: m.visibilite() }
    }

    /// Les mêmes dans une fumée qui ne laisserait voir qu'à `visibilite` m ([`crate::fumee`]) : deux voiles
    /// l'un derrière l'autre.
    pub fn enfumees(self, visibilite: f32) -> Conditions {
        Conditions { visibilite: 1.0 / (1.0 / self.visibilite + 1.0 / visibilite), ..self }
    }

    /// Distance de vue (m) de qui voit à `de_jour` m en plein jour par temps clair. `de_nuit` : ce
    /// que la nuit lui laisse ; `None` : il a une optique de nuit, qui ne perce pas le brouillard.
    ///
    /// Le mauvais temps atténue la vue de tous, d'autant plus qu'elle porte loin : deux voiles l'un
    /// derrière l'autre, dont les opacités s'ajoutent. On ne voit guère au-delà de la visibilité.
    pub fn distance(&self, de_jour: f32, de_nuit: Option<VueDeNuit>) -> f32 {
        let vue = de_nuit.map_or(de_jour, |n| {
            let nuit = (n.noire + (n.pleine_lune - n.noire) * self.lune).min(de_jour);
            nuit + (de_jour - nuit) * self.jour
        });
        vue / (1.0 + vue * (1.0 / self.visibilite - 1.0 / VISIBILITE_CLAIRE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BREST: Geo = Geo { lat: 48.39, lon: -4.49 };
    const YEUX: VueDeNuit = VueDeNuit { noire: 50.0, pleine_lune: 150.0 };
    /// 21 juin 2026, 0 h UTC.
    const SOLSTICE: i64 = 1_782_000_000_000;
    const HEURE: i64 = 3_600_000;

    fn clair() -> MeteoLocale {
        MeteoLocale { nuages: 0, ..MeteoLocale::CALME }
    }

    #[test]
    fn le_jour_le_crepuscule_la_nuit() {
        let c = |h| Conditions::new(SOLSTICE + h, BREST, &clair());
        assert_eq!(c(12 * HEURE), Conditions::PLEIN_JOUR);
        // Coucher vers 20 h 25 UTC : une heure après, le crépuscule.
        let soir = c(21 * HEURE + HEURE / 2).jour;
        assert!(soir > 0.0 && soir < 1.0, "{soir}");
        // La vue baisse sans saut, du jour à la nuit.
        let vues: Vec<f32> = (0..5).map(|k| c(20 * HEURE + k * HEURE / 2).distance(400.0, Some(YEUX))).collect();
        assert!(vues.is_sorted_by(|a, b| a >= b) && vues[0] == 400.0 && vues[4] < 200.0, "{vues:?}");
        // Avec une optique de nuit, rien ne change.
        assert_eq!(c(24 * HEURE).distance(400.0, None), 400.0);
    }

    #[test]
    fn la_lune_et_les_nuages() {
        // Un mois d'hiver, à minuit : la nuit est complète, la lune va et vient.
        let hiver = SOLSTICE + 180 * 24 * HEURE;
        let nuits = |m: MeteoLocale| (0..30).map(move |j| Conditions::new(hiver + j * 24 * HEURE, BREST, &m));
        assert!(nuits(clair()).all(|c| c.jour == 0.0));
        let lunes: Vec<f32> = nuits(clair()).map(|c| c.lune).collect();
        assert!(lunes.contains(&0.0) && lunes.iter().any(|&l| l > 0.7), "{lunes:?}");
        assert!(nuits(MeteoLocale { nuages: 100, ..clair() }).all(|c| c.lune == 0.0), "couvert : nuit noire");
        let c = |lune| Conditions { jour: 0.0, lune, visibilite: VISIBILITE_CLAIRE };
        assert_eq!(c(0.0).distance(400.0, Some(YEUX)), 50.0);
        assert_eq!(c(1.0).distance(400.0, Some(YEUX)), 150.0);
        assert_eq!(c(1.0).distance(100.0, Some(YEUX)), 100.0, "jamais plus loin que de jour");
    }

    #[test]
    fn le_mauvais_temps_voile_la_vue_de_tous() {
        let m = MeteoLocale { humidite: 100, ..clair() };
        let c = Conditions::new(SOLSTICE + 12 * HEURE, BREST, &m);
        assert!(c.visibilite < 250.0, "{}", c.visibilite);
        let vues = [100.0, 800.0, 4000.0].map(|d| c.distance(d, None));
        assert!(vues.is_sorted() && vues[0] > 60.0 && vues[2] < c.visibilite, "{vues:?}");
        assert_eq!(c.distance(800.0, Some(YEUX)), vues[1], "de jour, l'optique n'y change rien");
        // Une fumée épaisse, en plein jour : on ne voit qu'à quelques dizaines de mètres ; sans fumée, rien ne change.
        let c = Conditions::PLEIN_JOUR.enfumees(50.0);
        assert!((25.0..50.0).contains(&c.distance(400.0, None)) && c.distance(400.0, None) > 40.0);
        assert_eq!(Conditions::PLEIN_JOUR.enfumees(f32::INFINITY), Conditions::PLEIN_JOUR);
        // Une forte averse retire un quart à qui voit loin, presque rien à qui voit près.
        let c = Conditions::new(SOLSTICE + 12 * HEURE, BREST, &MeteoLocale { pluie: 250, ..clair() });
        let [pres, loin] = [100.0, 800.0].map(|d| c.distance(d, None) / d);
        assert!(pres > 0.95 && (0.7..0.8).contains(&loin), "{pres} {loin}");
    }
}
