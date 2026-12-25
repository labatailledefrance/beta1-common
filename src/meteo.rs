//! Prévisions météo (`meteo.bin`), produites par `beta1-datachain` (`chaine
//! meteo`, CronJob `meteo`) depuis le modèle ARPEGE de Météo-France (Licence
//! Ouverte 2.0), lues par le serveur (A-11).
//!
//! Une **prévision** : l'heure du run, des échéances régulières (une par heure),
//! et quelques **grilles** en latitude et longitude (une par territoire). Chaque
//! point de chaque grille porte, à chaque échéance, une [`MeteoLocale`] de 8
//! octets. Le corps :
//!
//! ```text
//! heure du run (i64, ms UTC), pas des échéances (u32, ms), échéances (u16),
//! grilles (u8), puis par grille :
//!   latitude sud, longitude ouest, pas (i32, i32, u32, en millièmes de degré),
//!   lignes, colonnes (u16, u16, 2 au moins)
//! puis par échéance, par grille, par ligne (du sud au nord), par colonne
//! (d'ouest en est) : une MeteoLocale (8 octets)
//! ```
//!
//! Enveloppe : [`crate::fichier`], signature `B1ME`. Entre deux échéances et
//! entre deux points, la météo est interpolée ([`Prevision::au_point`]).

use crate::codec::{Codec, Invalid, Reader, Result, Writer};
use crate::fichier;
use crate::geodesie::Geo;
use crate::protocol::{CarteMeteo, MAX_ECHEANCES, MAX_POINTS_METEO, MeteoLocale, PrevisionVue};

/// Signature du fichier.
pub const MAGIC: &[u8; 4] = b"B1ME";
/// Version du format.
pub const VERSION: u8 = 1;
/// Échéances au plus.
pub const ECHEANCES_MAX: usize = 240;
/// Grilles au plus.
pub const GRILLES_MAX: usize = 16;
/// Points au plus d'une grille.
pub const POINTS_MAX: usize = 1 << 16;

/// Grille régulière en latitude et longitude.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grille {
    /// Latitude de la première ligne (millièmes de degré).
    pub sud: i32,
    /// Longitude de la première colonne (millièmes de degré).
    pub ouest: i32,
    /// Pas entre deux lignes ou deux colonnes (millièmes de degré).
    pub pas: u32,
    /// Lignes (2 au moins).
    pub lignes: u16,
    /// Colonnes (2 au moins).
    pub colonnes: u16,
}

impl Grille {
    /// Points de la grille.
    pub fn points(&self) -> usize {
        usize::from(self.lignes) * usize::from(self.colonnes)
    }
    /// Point (ligne, colonne) en géographique.
    pub fn geo(&self, ligne: usize, colonne: usize) -> Geo {
        let p = f64::from(self.pas) / 1000.0;
        Geo {
            lat: f64::from(self.sud) / 1000.0 + ligne as f64 * p,
            lon: f64::from(self.ouest) / 1000.0 + colonne as f64 * p,
        }
    }
    /// Position fractionnaire (ligne, colonne) de `g`, si `g` est dans la grille.
    fn dedans(&self, g: Geo) -> Option<(f64, f64)> {
        let p = f64::from(self.pas) / 1000.0;
        let l = (g.lat - f64::from(self.sud) / 1000.0) / p;
        let c = (g.lon - f64::from(self.ouest) / 1000.0) / p;
        let dans = |v: f64, n: u16| (0.0..=f64::from(n - 1)).contains(&v);
        (dans(l, self.lignes) && dans(c, self.colonnes)).then_some((l, c))
    }
    /// Mesure en `g`, bilinéaire entre les quatre points qui l'entourent ; `valeur` : celle d'un point (ligne puis
    /// colonne). `None` hors de la grille.
    fn mesure(&self, g: Geo, valeur: impl Fn(usize) -> Mesure) -> Option<Mesure> {
        let (l, c) = self.dedans(g)?;
        let (l0, c0) = (
            (l.floor() as usize).min(usize::from(self.lignes) - 2),
            (c.floor() as usize).min(usize::from(self.colonnes) - 2),
        );
        let (fl, fc) = ((l - l0 as f64) as f32, (c - c0 as f64) as f32);
        let v = |dl: usize, dc: usize| valeur((l0 + dl) * usize::from(self.colonnes) + c0 + dc);
        let bas = Mesure::melange(&v(0, 0), &v(0, 1), fc);
        let haut = Mesure::melange(&v(1, 0), &v(1, 1), fc);
        Some(Mesure::melange(&bas, &haut, fl))
    }
    fn valide(&self) -> bool {
        self.pas > 0
            && self.lignes >= 2
            && self.colonnes >= 2
            && self.points() <= POINTS_MAX
            && (-90_000..=90_000).contains(&self.sud)
            && i64::from(self.sud) + i64::from(self.lignes - 1) * i64::from(self.pas) <= 90_000
            && (-180_000..=180_000).contains(&self.ouest)
            && i64::from(self.ouest) + i64::from(self.colonnes - 1) * i64::from(self.pas) <= 360_000
    }
}

/// Mesure physique d'un point, avant quantification.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mesure {
    /// Vent à 10 m vers l'est et vers le nord (m/s).
    pub vent: [f32; 2],
    /// Rafales (m/s).
    pub rafales: f32,
    /// Température à 2 m (°C).
    pub temperature: f32,
    /// Humidité relative (%).
    pub humidite: f32,
    /// Nébulosité totale (%).
    pub nuages: f32,
    /// Pluie (mm/h).
    pub pluie: f32,
    /// Neige (mm/h d'eau).
    pub neige: f32,
}

impl Mesure {
    /// Quantifiée au pas du protocole (bornée, arrondie ; NaN compte pour 0).
    pub fn quantifier(&self) -> MeteoLocale {
        let q = |v: f32, k: f32, a: f32, b: f32| {
            let v = if v.is_finite() { v } else { 0.0 };
            (v * k).round().clamp(a, b)
        };
        MeteoLocale {
            vent: [q(self.vent[0], 2.0, -128.0, 127.0) as i8, q(self.vent[1], 2.0, -128.0, 127.0) as i8],
            rafales: q(self.rafales, 2.0, 0.0, 255.0) as u8,
            temperature: q(self.temperature, 1.0, -128.0, 127.0) as i8,
            humidite: q(self.humidite, 1.0, 0.0, 100.0) as u8,
            nuages: q(self.nuages, 1.0, 0.0, 100.0) as u8,
            pluie: q(self.pluie, 10.0, 0.0, 255.0) as u8,
            neige: q(self.neige, 10.0, 0.0, 255.0) as u8,
        }
    }
    /// Mesure d'une météo quantifiée.
    pub fn de(m: &MeteoLocale) -> Mesure {
        Mesure {
            vent: m.vent_ms(),
            rafales: m.rafales_ms(),
            temperature: f32::from(m.temperature),
            humidite: f32::from(m.humidite),
            nuages: f32::from(m.nuages),
            pluie: m.pluie_mmh(),
            neige: m.neige_mmh(),
        }
    }
    fn melange(a: &Mesure, b: &Mesure, f: f32) -> Mesure {
        let m = |x: f32, y: f32| x + (y - x) * f;
        Mesure {
            vent: [m(a.vent[0], b.vent[0]), m(a.vent[1], b.vent[1])],
            rafales: m(a.rafales, b.rafales),
            temperature: m(a.temperature, b.temperature),
            humidite: m(a.humidite, b.humidite),
            nuages: m(a.nuages, b.nuages),
            pluie: m(a.pluie, b.pluie),
            neige: m(a.neige, b.neige),
        }
    }
}

/// Prévision : run, échéances, grilles et valeurs.
#[derive(Clone, Debug, PartialEq)]
pub struct Prevision {
    /// Heure du run (ms UTC) : celle de la première échéance.
    pub run: i64,
    /// Pas entre deux échéances (ms).
    pub pas: u32,
    /// Nombre d'échéances.
    pub echeances: usize,
    /// Grilles.
    pub grilles: Vec<Grille>,
    /// Valeurs : par échéance, par grille, par point (ligne puis colonne).
    pub valeurs: Vec<MeteoLocale>,
}

impl Prevision {
    /// Prévision vide (toutes les valeurs à [`MeteoLocale::CALME`]) ; `None` hors des bornes du format.
    pub fn new(run: i64, pas: u32, echeances: usize, grilles: Vec<Grille>) -> Option<Prevision> {
        if pas == 0
            || echeances == 0
            || echeances > ECHEANCES_MAX
            || grilles.is_empty()
            || grilles.len() > GRILLES_MAX
            || !grilles.iter().all(Grille::valide)
        {
            return None;
        }
        let n = echeances * grilles.iter().map(Grille::points).sum::<usize>();
        Some(Prevision { run, pas, echeances, grilles, valeurs: vec![MeteoLocale::CALME; n] })
    }

    /// Indice de la valeur (échéance, grille, point).
    pub fn indice(&self, echeance: usize, grille: usize, point: usize) -> usize {
        let par_echeance: usize = self.grilles.iter().map(Grille::points).sum();
        echeance * par_echeance + self.grilles[..grille].iter().map(Grille::points).sum::<usize>() + point
    }

    /// Heure de la dernière échéance (ms UTC).
    pub fn fin(&self) -> i64 {
        self.run + (self.echeances as i64 - 1) * i64::from(self.pas)
    }

    /// La grille qui sert en `g` : la première qui le contient.
    fn grille(&self, g: Geo) -> Option<usize> {
        self.grilles.iter().position(|x| x.dedans(g).is_some())
    }

    /// Les deux échéances qui entourent l'heure `heure` (ms UTC), et où elle est entre elles (de 0 à 1) ; bornée à la
    /// première et à la dernière.
    fn entre(&self, heure: i64) -> (usize, usize, f32) {
        let t = ((heure - self.run) as f64 / f64::from(self.pas)).clamp(0.0, (self.echeances - 1) as f64);
        let e0 = (t.floor() as usize).min(self.echeances.saturating_sub(2));
        (e0, (e0 + 1).min(self.echeances - 1), (t - e0 as f64).clamp(0.0, 1.0) as f32)
    }

    /// Météo en `g` à l'heure `heure` (ms UTC) : bilinéaire dans la première
    /// grille qui contient `g`, linéaire entre deux échéances, bornée à la
    /// première et à la dernière ; `None` hors de toutes les grilles.
    pub fn au_point(&self, g: Geo, heure: i64) -> Option<MeteoLocale> {
        let k = self.grille(g)?;
        let (e0, e1, ft) = self.entre(heure);
        let a = |e: usize| self.grilles[k].mesure(g, |p| Mesure::de(&self.valeurs[self.indice(e, k, p)]));
        Some(Mesure::melange(&a(e0)?, &a(e1)?, ft).quantifier())
    }

    /// Météo de tout le territoire de `g` à l'heure `heure` (ms UTC) : la grille qui le contient ; `None` hors de
    /// toutes les grilles, ou si elle est trop fine pour un message.
    pub fn carte(&self, g: Geo, heure: i64) -> Option<CarteMeteo> {
        let k = self.grille(g)?;
        let gr = self.grilles[k];
        if gr.points() > MAX_POINTS_METEO {
            return None;
        }
        let (e0, e1, ft) = self.entre(heure);
        let v = |e: usize, p: usize| Mesure::de(&self.valeurs[self.indice(e, k, p)]);
        let points = (0..gr.points()).map(|p| Mesure::melange(&v(e0, p), &v(e1, p), ft).quantifier()).collect();
        let Grille { sud, ouest, pas, lignes, colonnes } = gr;
        Some(CarteMeteo { sud, ouest, pas, lignes, colonnes, points })
    }

    /// Les échéances à venir en `g`, à partir de celle en cours à l'heure `heure` (ms UTC) ;
    /// [`PrevisionVue::AUCUNE`] une fois la prévision passée, ou hors de toutes les grilles.
    pub fn a_venir(&self, g: Geo, heure: i64) -> PrevisionVue {
        let pas = i64::from(self.pas);
        let premiere = heure.saturating_sub(self.run).div_euclid(pas).max(0);
        let debut = self.run + premiere * pas;
        let echeances: Vec<MeteoLocale> = (premiere..self.echeances as i64)
            .take(MAX_ECHEANCES)
            .map_while(|e| self.au_point(g, self.run + e * pas))
            .collect();
        if echeances.is_empty() {
            return PrevisionVue::AUCUNE;
        }
        PrevisionVue { run: self.run, debut, pas: self.pas, echeances }
    }

    /// Corps non compressé.
    pub fn encode_body(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.i64(self.run);
        w.u32(self.pas);
        w.u16(self.echeances as u16);
        w.u8(self.grilles.len() as u8);
        for g in &self.grilles {
            w.i32(g.sud);
            w.i32(g.ouest);
            w.u32(g.pas);
            w.u16(g.lignes);
            w.u16(g.colonnes);
        }
        for v in &self.valeurs {
            v.ecrire(&mut w);
        }
        w.buf
    }

    /// Lit un corps ; refuse toute autre écriture que celle d'[`encode_body`](Self::encode_body).
    pub fn decode_body(b: &[u8]) -> Result<Prevision> {
        let mut r = Reader::new(b);
        let (run, pas, echeances, n) = (r.i64()?, r.u32()?, usize::from(r.u16()?), usize::from(r.u8()?));
        let mut grilles = Vec::with_capacity(n);
        for _ in 0..n {
            grilles.push(Grille {
                sud: r.i32()?,
                ouest: r.i32()?,
                pas: r.u32()?,
                lignes: r.u16()?,
                colonnes: r.u16()?,
            });
        }
        let mut p = Prevision::new(run, pas, echeances, grilles).ok_or(Invalid)?;
        if r.remaining() != p.valeurs.len() * 8 {
            return Err(Invalid);
        }
        for v in &mut p.valeurs {
            *v = MeteoLocale::lire(&mut r)?;
        }
        r.finish()?;
        Ok(p)
    }

    /// Fichier complet ; `compress` est le compresseur zstd de l'appelant.
    pub fn encode(&self, compress: impl FnOnce(&[u8]) -> Vec<u8>) -> Vec<u8> {
        fichier::envelopper(MAGIC, VERSION, &self.encode_body(), compress)
    }

    /// Lit un fichier complet : signature, version, empreinte, corps.
    pub fn decode(b: &[u8]) -> Result<Prevision> {
        Prevision::decode_body(&fichier::ouvrir(MAGIC, VERSION, b)?)
    }
}

impl CarteMeteo {
    /// Météo en `g`, bilinéaire entre les quatre points qui l'entourent ; `None` hors du territoire.
    pub fn au_point(&self, g: Geo) -> Option<MeteoLocale> {
        let &CarteMeteo { sud, ouest, pas, lignes, colonnes, .. } = self;
        let gr = Grille { sud, ouest, pas, lignes, colonnes };
        let calme = MeteoLocale::CALME;
        gr.mesure(g, |p| Mesure::de(self.points.get(p).unwrap_or(&calme))).map(|m| m.quantifier())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Métropole au quart de degré, deux échéances d'une heure.
    fn metropole() -> Prevision {
        let g = Grille { sud: 41_000, ouest: -5_500, pas: 250, lignes: 43, colonnes: 63 };
        let antilles = Grille { sud: 14_000, ouest: -63_500, pas: 250, lignes: 18, colonnes: 15 };
        let mut p = Prevision::new(1_795_867_200_000, 3_600_000, 2, vec![g, antilles]).unwrap();
        for e in 0..2 {
            for k in 0..g.points() {
                let i = p.indice(e, 0, k);
                p.valeurs[i] = Mesure {
                    vent: [(k % 63) as f32 * 0.5, -3.0],
                    rafales: 10.0,
                    temperature: 5.0 + e as f32 * 4.0,
                    humidite: 80.0,
                    nuages: (k / 63) as f32,
                    pluie: e as f32,
                    neige: 0.0,
                }
                .quantifier();
            }
        }
        p
    }

    #[test]
    fn aller_retour() {
        let p = metropole();
        let b = p.encode(fichier::brut);
        assert_eq!(Prevision::decode(&b), Ok(p.clone()));
        let mut abime = b.clone();
        abime[40] ^= 1;
        assert!(Prevision::decode(&abime).is_err());
        assert_eq!(Prevision::decode_body(&p.encode_body()), Ok(p));
    }

    #[test]
    fn interpolation() {
        let p = metropole();
        // Point de grille exact (ligne 4, colonne 2) à la première échéance.
        let g = p.grilles[0].geo(4, 2);
        let m = p.au_point(g, p.run).unwrap();
        assert_eq!((m.vent, m.temperature, m.nuages, m.pluie), ([2, -6], 5, 4, 0));
        // Entre deux colonnes et à mi-chemin des échéances.
        let g = Geo { lat: g.lat, lon: g.lon + 0.125 };
        let m = p.au_point(g, p.run + 1_800_000).unwrap();
        assert_eq!((m.vent[0], m.temperature, m.pluie), (3, 7, 5));
        // Avant et après : bornée.
        assert_eq!(p.au_point(g, p.run - 1).unwrap().temperature, 5);
        assert_eq!(p.au_point(g, p.fin() + 99_000_000).unwrap().temperature, 9);
        // Bords de la grille compris ; hors grille : rien. Aux Antilles : calme.
        assert!(p.au_point(p.grilles[0].geo(42, 62), p.run).is_some());
        assert!(p.au_point(Geo { lat: 60.0, lon: 2.0 }, p.run).is_none());
        assert_eq!(p.au_point(Geo { lat: 14.6, lon: -61.0 }, p.run), Some(MeteoLocale::CALME));
    }

    #[test]
    fn carte_d_un_territoire() {
        let p = metropole();
        let brest = Geo { lat: 48.39, lon: -4.49 };
        let h = p.run + 1_800_000;
        let c = p.carte(brest, h).unwrap();
        assert_eq!((c.lignes, c.colonnes, c.points.len()), (43, 63, 43 * 63));
        // Aux points de la grille, la même météo que la prévision ; ailleurs, à un pas de quantification près.
        for (l, k) in [(0, 0), (4, 2), (42, 62)] {
            let g = p.grilles[0].geo(l, k);
            assert_eq!(c.au_point(g), p.au_point(g, h));
        }
        let (a, b) = (c.au_point(brest).unwrap(), p.au_point(brest, h).unwrap());
        assert!(a.vent[0].abs_diff(b.vent[0]) <= 1 && a.temperature.abs_diff(b.temperature) <= 1, "{a:?} {b:?}");
        // Un autre territoire a la sienne ; ailleurs, rien.
        let fort_de_france = Geo { lat: 14.6, lon: -61.0 };
        assert_eq!(p.carte(fort_de_france, h).map(|c| c.points.len()), Some(18 * 15));
        assert_eq!(c.au_point(fort_de_france), None);
        assert_eq!(p.carte(Geo { lat: 60.0, lon: 2.0 }, h), None);
    }

    #[test]
    fn echeances_a_venir() {
        let p = metropole();
        let g = p.grilles[0].geo(4, 2);
        // Avant le run et pendant sa première heure : tout ; ensuite, l'échéance en cours et la suite.
        for h in [p.run - 5_000_000, p.run, p.run + 3_599_999] {
            let v = p.a_venir(g, h);
            assert_eq!((v.run, v.debut, v.pas, v.echeances.len()), (p.run, p.run, p.pas, 2));
            assert_eq!(v.echeances.iter().map(|m| m.temperature).collect::<Vec<_>>(), [5, 9]);
            assert_eq!(v.heure(1), p.fin());
        }
        let v = p.a_venir(g, p.run + 3_600_000);
        assert_eq!((v.debut, v.echeances.len(), v.echeances[0].temperature), (p.fin(), 1, 9));
        // La prévision passée, ou hors des grilles : rien.
        assert_eq!(p.a_venir(g, p.fin() + 3_600_000), PrevisionVue::AUCUNE);
        assert_eq!(p.a_venir(g, i64::MAX), PrevisionVue::AUCUNE);
        assert_eq!(p.a_venir(Geo { lat: 60.0, lon: 2.0 }, p.run), PrevisionVue::AUCUNE);
    }

    #[test]
    fn corps_stricts() {
        let p = metropole();
        let b = p.encode_body();
        for n in [0, 10, 18, b.len() - 1] {
            assert!(Prevision::decode_body(&b[..n]).is_err(), "{n}");
        }
        let mut long = b.clone();
        long.push(0);
        assert!(Prevision::decode_body(&long).is_err());
        // Grille d'une seule ligne, pas nul, humidité hors bornes : refusés.
        for (k, v) in [(31, 1u8), (27, 0), (b.len() - 4, 101)] {
            let mut x = b.clone();
            x[k] = v;
            if k == 27 {
                x[24..28].copy_from_slice(&[0; 4]);
            }
            if k == 31 {
                x[30..32].copy_from_slice(&1u16.to_le_bytes());
            }
            assert!(Prevision::decode_body(&x).is_err(), "{k}");
        }
        assert!(Prevision::new(0, 1, 0, vec![p.grilles[0]]).is_none());
        assert!(Prevision::new(0, 1, 1, vec![]).is_none());
    }

    #[test]
    fn quantification() {
        let m = Mesure {
            vent: [100.0, -100.0],
            rafales: -3.0,
            temperature: f32::NAN,
            humidite: 140.0,
            ..Default::default()
        };
        let q = m.quantifier();
        assert_eq!((q.vent, q.rafales, q.temperature, q.humidite), ([127, -128], 0, 0, 100));
    }
}
