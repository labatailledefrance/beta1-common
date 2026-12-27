//! Prévisions météo (`meteo.bin`), produites par `beta1-datachain` (`chaine
//! meteo`, CronJob `meteo`) depuis les modèles AROME et ARPEGE de Météo-France
//! (Licence Ouverte 2.0), lues par le serveur (A-11).
//!
//! Une **prévision** : l'heure du run, des échéances régulières (une par heure),
//! et quelques **grilles** en latitude et longitude (une par territoire). Chaque
//! point de chaque grille porte, à chaque échéance, une [`MeteoLocale`] de
//! [`MeteoLocale::TAILLE`] octets. S'y ajoutent des **mers** ([`Mer`]) : la hauteur des
//! vagues, sur des grilles plus fines, pour que l'abri d'une baie s'y voie. Le corps :
//!
//! ```text
//! heure du run (i64, ms UTC), pas des échéances (u32, ms), échéances (u16),
//! grilles (u8), puis par grille :
//!   latitude sud, longitude ouest, pas (i32, i32, u32, en millièmes de degré),
//!   lignes, colonnes (u16, u16, 2 au moins)
//! puis par échéance, par grille, par ligne (du sud au nord), par colonne
//! (d'ouest en est) : une MeteoLocale, vagues à zéro ;
//! puis mers (u8) et, par mer : sa grille (comme ci-dessus), pas de ses échéances (u32, ms),
//!   échéances (u16), puis par échéance, par ligne, par colonne : hauteur (u8, 1/10 m ;
//!   255 : pas de mer ici)
//! ```
//!
//! Enveloppe : [`crate::fichier`], signature `B1ME`. Entre deux échéances et
//! entre deux points, la météo est interpolée ([`Prevision::au_point`]).

use crate::codec::{Codec, Invalid, Reader, Result, Writer};
use crate::fichier;
use crate::geodesie::Geo;
use crate::protocol::{
    CarteMeteo, ETAGES, MAX_ECHEANCES, MAX_POINTS_METEO, MeteoLocale, PAS_PLAFOND, PrevisionVue, SANS_PLAFOND,
};

/// Signature du fichier.
pub const MAGIC: &[u8; 4] = b"B1ME";
/// Version du format.
pub const VERSION: u8 = 2;
/// Échéances au plus.
pub const ECHEANCES_MAX: usize = 240;
/// Grilles au plus.
pub const GRILLES_MAX: usize = 16;
/// Points au plus d'une grille.
pub const POINTS_MAX: usize = 1 << 16;
/// Points au plus d'une mer.
pub const POINTS_MER_MAX: usize = 1 << 20;
/// Point d'une mer qui n'en est pas : la terre, ou une eau trop abritée pour le modèle.
pub const PAS_DE_MER: u8 = u8::MAX;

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
    /// Les quatre points qui entourent la position fractionnaire (`l`, `c`) de la grille (sud-ouest, sud-est, nord-ouest,
    /// nord-est ; ligne puis colonne), et où elle est entre eux (vers le nord, vers l'est).
    fn autour(&self, (l, c): (f64, f64)) -> ([usize; 4], f32, f32) {
        let (l0, c0) = (
            (l.floor() as usize).min(usize::from(self.lignes) - 2),
            (c.floor() as usize).min(usize::from(self.colonnes) - 2),
        );
        let n = usize::from(self.colonnes);
        let so = l0 * n + c0;
        ([so, so + 1, so + n, so + n + 1], (l - l0 as f64) as f32, (c - c0 as f64) as f32)
    }
    /// Mesure à la position fractionnaire `ici` de la grille, bilinéaire entre les quatre points qui l'entourent ;
    /// `valeur` : celle d'un point (ligne puis colonne).
    fn entre_points(&self, ici: (f64, f64), valeur: impl Fn(usize) -> Mesure) -> Mesure {
        let ([so, se, no, ne], fl, fc) = self.autour(ici);
        let bas = Mesure::melange(&valeur(so), &valeur(se), fc);
        let haut = Mesure::melange(&valeur(no), &valeur(ne), fc);
        Mesure::melange(&bas, &haut, fl)
    }
    /// Mesure en `g` ([`entre_points`](Self::entre_points)) ; `None` hors de la grille.
    fn mesure(&self, g: Geo, valeur: impl Fn(usize) -> Mesure) -> Option<Mesure> {
        Some(self.entre_points(self.dedans(g)?, valeur))
    }
    /// La même étendue en `max` points au plus : elle-même si elle les a, sinon au plus petit pas qui y tient.
    fn eclaircie(&self, max: usize) -> Option<Grille> {
        let cotes = |pas: u32| {
            [self.lignes, self.colonnes].map(|n| (u64::from(n - 1) * u64::from(self.pas) / u64::from(pas)) as u16 + 1)
        };
        let (pas, [lignes, colonnes]) =
            (self.pas..).map(|pas| (pas, cotes(pas))).find(|(_, [l, c])| usize::from(*l) * usize::from(*c) <= max)?;
        (lignes >= 2 && colonnes >= 2).then_some(Grille { pas, lignes, colonnes, ..*self })
    }
    fn ecrire(&self, w: &mut Writer) {
        w.i32(self.sud);
        w.i32(self.ouest);
        w.u32(self.pas);
        w.u16(self.lignes);
        w.u16(self.colonnes);
    }
    fn lire(r: &mut Reader<'_>) -> Result<Grille> {
        Ok(Grille { sud: r.i32()?, ouest: r.i32()?, pas: r.u32()?, lignes: r.u16()?, colonnes: r.u16()? })
    }
    fn valide(&self, points_max: usize) -> bool {
        self.pas > 0
            && self.lignes >= 2
            && self.colonnes >= 2
            && self.points() <= points_max
            && (-90_000..=90_000).contains(&self.sud)
            && i64::from(self.sud) + i64::from(self.lignes - 1) * i64::from(self.pas) <= 90_000
            && (-180_000..=180_000).contains(&self.ouest)
            && i64::from(self.ouest) + i64::from(self.colonnes - 1) * i64::from(self.pas) <= 360_000
    }
}

/// Mesure physique d'un point, avant quantification.
#[derive(Clone, Copy, Debug, PartialEq)]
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
    /// Nébulosité des étages bas, moyen et haut (%).
    pub etages: [f32; ETAGES],
    /// Plafond (m au-dessus du sol) ; l'infini : aucun.
    pub plafond: f32,
    /// Vent à la hauteur de chaque étage, vers l'est et vers le nord (m/s).
    pub vents: [[f32; 2]; ETAGES],
    /// Hauteur significative des vagues (m).
    pub vagues: f32,
}

impl Default for Mesure {
    /// Air immobile à 0 °C, ciel sans nuage.
    fn default() -> Mesure {
        Mesure {
            vent: [0.0; 2],
            rafales: 0.0,
            temperature: 0.0,
            humidite: 0.0,
            nuages: 0.0,
            pluie: 0.0,
            neige: 0.0,
            etages: [0.0; ETAGES],
            plafond: f32::INFINITY,
            vents: [[0.0; 2]; ETAGES],
            vagues: 0.0,
        }
    }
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
            etages: self.etages.map(|x| q(x, 1.0, 0.0, 100.0) as u8),
            plafond: if self.plafond.is_finite() {
                q(self.plafond, 1.0 / PAS_PLAFOND, 0.0, f32::from(SANS_PLAFOND - 1)) as u8
            } else {
                SANS_PLAFOND
            },
            vents: self.vents.map(|v| v.map(|x| q(x, 1.0, -128.0, 127.0) as i8)),
            vagues: q(self.vagues, 10.0, 0.0, 255.0) as u8,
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
            etages: m.etages.map(f32::from),
            plafond: m.plafond_m().unwrap_or(f32::INFINITY),
            vents: m.vents.map(|v| v.map(f32::from)),
            vagues: m.vagues_m(),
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
            etages: std::array::from_fn(|k| m(a.etages[k], b.etages[k])),
            // Entre un ciel bouché et un ciel ouvert, pas de plafond moyen : le plus proche des deux.
            plafond: match (a.plafond.is_finite(), b.plafond.is_finite()) {
                (true, true) => m(a.plafond, b.plafond),
                _ if f < 0.5 => a.plafond,
                _ => b.plafond,
            },
            vents: std::array::from_fn(|k| std::array::from_fn(|i| m(a.vents[k][i], b.vents[k][i]))),
            vagues: m(a.vagues, b.vagues),
        }
    }
}

/// Hauteur des vagues d'un territoire (A-11), sur une grille assez fine pour que l'abri de la côte s'y voie.
#[derive(Clone, Debug, PartialEq)]
pub struct Mer {
    /// Grille.
    pub grille: Grille,
    /// Pas entre deux échéances (ms) ; la première est celle de la prévision.
    pub pas: u32,
    /// Nombre d'échéances.
    pub echeances: usize,
    /// Hauteur significative (1/10 m), par échéance, par point (ligne puis colonne) ; [`PAS_DE_MER`] : pas de mer.
    pub hauteurs: Vec<u8>,
}

impl Mer {
    /// Mer sans eau (tout à [`PAS_DE_MER`]) ; `None` hors des bornes du format.
    pub fn new(grille: Grille, pas: u32, echeances: usize) -> Option<Mer> {
        if pas == 0 || !(1..=ECHEANCES_MAX).contains(&echeances) || !grille.valide(POINTS_MER_MAX) {
            return None;
        }
        Some(Mer { grille, pas, echeances, hauteurs: vec![PAS_DE_MER; echeances * grille.points()] })
    }

    /// Hauteur des vagues (m) en `g`, `depuis` ms après la première échéance : entre les points de mer qui l'entourent.
    /// `None` hors de la grille, ou si aucun n'est en mer : la terre, une rade, un estuaire, où l'eau est abritée.
    fn au_point(&self, g: Geo, depuis: i64) -> Option<f32> {
        let (points, fl, fc) = self.grille.autour(self.grille.dedans(g)?);
        let (e0, e1, ft) = entre(depuis, self.pas, self.echeances);
        let (mut somme, mut poids) = (0.0, 0.0);
        for (e, pe) in [(e0, 1.0 - ft), (e1, ft)] {
            let coins = [(1.0 - fl) * (1.0 - fc), (1.0 - fl) * fc, fl * (1.0 - fc), fl * fc];
            for (&k, p) in points.iter().zip(coins) {
                let h = self.hauteurs[e * self.grille.points() + k];
                if h != PAS_DE_MER {
                    somme += f32::from(h) / 10.0 * p * pe;
                    poids += p * pe;
                }
            }
        }
        (poids > 1e-3).then(|| somme / poids)
    }

    fn ecrire(&self, w: &mut Writer) {
        self.grille.ecrire(w);
        w.u32(self.pas);
        w.u16(self.echeances as u16);
        w.bytes(&self.hauteurs);
    }

    fn lire(r: &mut Reader<'_>) -> Result<Mer> {
        let (grille, pas, echeances) = (Grille::lire(r)?, r.u32()?, usize::from(r.u16()?));
        // La place est prise une fois la taille vérifiée.
        if pas == 0 || !(1..=ECHEANCES_MAX).contains(&echeances) || !grille.valide(POINTS_MER_MAX) {
            return Err(Invalid);
        }
        Ok(Mer { grille, pas, echeances, hauteurs: r.slice(echeances * grille.points())?.to_vec() })
    }
}

/// Les deux échéances d'une suite de `echeances`, une toutes les `pas` ms, qui entourent l'instant `depuis` (ms après la
/// première), et où il est entre elles (de 0 à 1) ; bornées à la première et à la dernière.
fn entre(depuis: i64, pas: u32, echeances: usize) -> (usize, usize, f32) {
    let t = (depuis as f64 / f64::from(pas)).clamp(0.0, (echeances - 1) as f64);
    let e0 = (t.floor() as usize).min(echeances.saturating_sub(2));
    (e0, (e0 + 1).min(echeances - 1), (t - e0 as f64).clamp(0.0, 1.0) as f32)
}

/// Prévision : run, échéances, grilles, valeurs et mers.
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
    /// Mers : la première qui contient un point y donne les vagues.
    pub mers: Vec<Mer>,
}

impl Prevision {
    /// Prévision vide (toutes les valeurs à [`MeteoLocale::CALME`], sans mer) ; `None` hors des bornes du format.
    pub fn new(run: i64, pas: u32, echeances: usize, grilles: Vec<Grille>) -> Option<Prevision> {
        if pas == 0
            || echeances == 0
            || echeances > ECHEANCES_MAX
            || grilles.is_empty()
            || grilles.len() > GRILLES_MAX
            || !grilles.iter().all(|g| g.valide(POINTS_MAX))
        {
            return None;
        }
        let n = echeances * grilles.iter().map(Grille::points).sum::<usize>();
        Some(Prevision { run, pas, echeances, grilles, valeurs: vec![MeteoLocale::CALME; n], mers: Vec::new() })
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

    /// Hauteur des vagues (m) en `g` à l'heure `heure` (ms UTC) ; 0 à terre et dans les eaux abritées.
    pub fn vagues(&self, g: Geo, heure: i64) -> f32 {
        let mer = self.mers.iter().find(|m| m.grille.dedans(g).is_some());
        mer.and_then(|m| m.au_point(g, heure.saturating_sub(self.run))).unwrap_or(0.0)
    }

    /// Météo en `g` à l'heure `heure` (ms UTC) : bilinéaire dans la première
    /// grille qui contient `g`, linéaire entre deux échéances, bornée à la
    /// première et à la dernière ; `None` hors de toutes les grilles.
    pub fn au_point(&self, g: Geo, heure: i64) -> Option<MeteoLocale> {
        let k = self.grille(g)?;
        let (e0, e1, ft) = entre(heure.saturating_sub(self.run), self.pas, self.echeances);
        let a = |e: usize| self.grilles[k].mesure(g, |p| Mesure::de(&self.valeurs[self.indice(e, k, p)]));
        Some(Mesure { vagues: self.vagues(g, heure), ..Mesure::melange(&a(e0)?, &a(e1)?, ft) }.quantifier())
    }

    /// Météo de tout le territoire de `g` à l'heure `heure` (ms UTC) : la grille qui le contient, à un pas plus large si
    /// elle est trop fine pour un message ; `None` hors de toutes les grilles.
    pub fn carte(&self, g: Geo, heure: i64) -> Option<CarteMeteo> {
        let k = self.grille(g)?;
        let fine = self.grilles[k];
        let large = fine.eclaircie(MAX_POINTS_METEO)?;
        let (e0, e1, ft) = entre(heure.saturating_sub(self.run), self.pas, self.echeances);
        // Points de la grille fine d'un point à l'autre de la large.
        let ecart = f64::from(large.pas) / f64::from(fine.pas);
        let point = |p: usize| {
            let (l, c) = (p / usize::from(large.colonnes), p % usize::from(large.colonnes));
            let ici = (l as f64 * ecart, c as f64 * ecart);
            let a = |e: usize| fine.entre_points(ici, |q| Mesure::de(&self.valeurs[self.indice(e, k, q)]));
            let vagues = self.vagues(large.geo(l, c), heure);
            Mesure { vagues, ..Mesure::melange(&a(e0), &a(e1), ft) }.quantifier()
        };
        let points = (0..large.points()).map(point).collect();
        let Grille { sud, ouest, pas, lignes, colonnes } = large;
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
            g.ecrire(&mut w);
        }
        for v in &self.valeurs {
            v.ecrire(&mut w);
        }
        w.u8(self.mers.len() as u8);
        for m in &self.mers {
            m.ecrire(&mut w);
        }
        w.buf
    }

    /// Lit un corps ; refuse toute autre écriture que celle d'[`encode_body`](Self::encode_body).
    pub fn decode_body(b: &[u8]) -> Result<Prevision> {
        let mut r = Reader::new(b);
        let (run, pas, echeances, n) = (r.i64()?, r.u32()?, usize::from(r.u16()?), usize::from(r.u8()?));
        let mut grilles = Vec::with_capacity(n);
        for _ in 0..n {
            grilles.push(Grille::lire(&mut r)?);
        }
        let mut p = Prevision::new(run, pas, echeances, grilles).ok_or(Invalid)?;
        if r.remaining() < p.valeurs.len() * MeteoLocale::TAILLE {
            return Err(Invalid);
        }
        for v in &mut p.valeurs {
            *v = MeteoLocale::lire(&mut r)?;
        }
        let mers = usize::from(r.u8()?);
        if mers > GRILLES_MAX {
            return Err(Invalid);
        }
        for _ in 0..mers {
            p.mers.push(Mer::lire(&mut r)?);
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
        // Une côte au milieu de la mer d'Iroise : à l'ouest, 2 puis 4 m de vagues ; à l'est, la terre.
        let mer = Grille { sud: 48_000, ouest: -5_000, pas: 100, lignes: 6, colonnes: 5 };
        let mut m = Mer::new(mer, 10_800_000, 2).unwrap();
        for (k, h) in m.hauteurs.iter_mut().enumerate().filter(|(k, _)| k % 5 < 2) {
            *h = if k < 30 { 20 } else { 40 };
        }
        p.mers.push(m);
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
                    etages: [90.0, 0.0, 30.0],
                    // Un plafond, mais pas au nord du 44e parallèle à la première échéance.
                    plafond: if e == 0 && k / 63 > 12 { f32::INFINITY } else { 400.0 + 200.0 * e as f32 },
                    vents: [[10.0, 0.0], [20.0, -4.0], [40.0, -8.0]],
                    ..Mesure::default()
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
    fn plafond_et_vent_en_altitude() {
        let p = metropole();
        let g = p.grilles[0].geo(4, 2);
        let m = p.au_point(g, p.run).unwrap();
        assert_eq!((m.etages, m.plafond_m()), ([90, 0, 30], Some(400.0)));
        assert!(m.sol_cache(500.0) && !m.sol_cache(400.0) && !m.sol_cache(0.0));
        assert_eq!(p.au_point(g, p.run + 1_800_000).unwrap().plafond_m(), Some(500.0));
        // Ciel ouvert, puis bouché : l'un ou l'autre, jamais une moyenne.
        let nord = p.grilles[0].geo(30, 2);
        let a = |h: i64| p.au_point(nord, p.run + h).unwrap().plafond_m();
        assert_eq!([a(0), a(1_000_000), a(2_600_000), a(3_600_000)], [None, None, Some(600.0), Some(600.0)]);
        // Le vent, du sol au plus haut étage, et au-delà.
        assert_eq!(m.vent_a(10.0), m.vent_ms());
        assert_eq!(m.vent_a(3500.0), [15.0, -2.0]);
        assert_eq!([m.vent_a(10_400.0), m.vent_a(15_000.0)], [[40.0, -8.0]; 2]);
    }

    #[test]
    fn vagues_au_large_et_a_l_abri() {
        let p = metropole();
        let a = |lat, lon, h| p.vagues(Geo { lat, lon }, p.run + h);
        assert_eq!(a(48.25, -4.95, 0), 2.0);
        assert!((a(48.25, -4.95, 5_400_000) - 3.0).abs() < 1e-3, "à mi-chemin des deux échéances");
        assert_eq!(a(48.25, -4.95, 99_000_000), 4.0);
        // Contre la côte, la mer d'à côté ; derrière elle, comme hors de la grille, une eau abritée.
        assert_eq!(a(48.25, -4.82, 0), 2.0);
        assert_eq!([a(48.25, -4.65, 0), a(43.0, 5.0, 0)], [0.0; 2]);
        let m = p.au_point(Geo { lat: 48.25, lon: -4.95 }, p.run).unwrap();
        assert!(m.vagues_m() == 2.0 && m.mer_forte(1.5) && !m.mer_forte(2.0) && !m.mer_forte(0.0));
        // La carte les montre aussi.
        let c = p.carte(Geo { lat: 48.25, lon: -4.95 }, p.run).unwrap();
        assert_eq!(c.points.iter().map(|m| m.vagues).max(), Some(20));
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
    fn carte_d_une_grille_trop_fine_pour_un_message() {
        let fine = Grille { sud: 41_000, ouest: -5_800, pas: 100, lignes: 106, colonnes: 159 };
        let mut p = Prevision::new(0, 3_600_000, 1, vec![fine]).unwrap();
        for (k, v) in p.valeurs.iter_mut().enumerate() {
            // Il fait plus chaud vers l'est, les nuages montent vers le nord.
            (v.temperature, v.nuages) = ((k % 159 / 4) as i8, (k / 159 * 100 / 105) as u8);
        }
        let brest = Geo { lat: 48.39, lon: -4.49 };
        let c = p.carte(brest, 0).unwrap();
        let points = c.points.len();
        assert_eq!(points, usize::from(c.lignes) * usize::from(c.colonnes));
        assert!((MAX_POINTS_METEO * 9 / 10..=MAX_POINTS_METEO).contains(&points), "{points}");
        // Le même territoire, à un pas près, et la même météo.
        let bord = Geo { lat: 51.5 - f64::from(c.pas) / 1000.0, lon: 10.0 - f64::from(c.pas) / 1000.0 };
        for g in [brest, Geo { lat: 48.86, lon: 2.35 }, Geo { lat: 41.0, lon: -5.8 }, bord] {
            let (a, b) = (c.au_point(g).unwrap(), p.au_point(g, 0).unwrap());
            let ecart = (a.temperature.abs_diff(b.temperature), a.nuages.abs_diff(b.nuages));
            assert!(ecart.0 <= 1 && ecart.1 <= 2, "{g:?} : {a:?} {b:?}");
        }
        // Un message plus grand que la grille la garde telle quelle ; une bande trop étroite n'en a pas.
        assert_eq!(fine.eclaircie(fine.points()), Some(fine));
        assert_eq!(Grille { lignes: 2, colonnes: 10_000, ..fine }.eclaircie(5_000), None);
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
        // Grille d'une seule ligne, pas nul, nébulosité d'un étage hors bornes : refusés.
        let valeurs = 15 + 2 * 16;
        for (k, v) in [(31, 1u8), (27, 0), (valeurs + 8, 101)] {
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
