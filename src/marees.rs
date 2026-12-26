//! Marées (`marees.bin`), produites par `beta1-datachain` (`chaine marees`)
//! depuis les constantes harmoniques du modèle **FES2022** (CNES, LEGOS,
//! NOVELTIS, CLS ; AVISO+), lues par le serveur (estran couvert ou découvert,
//! G-02) et le client (annuaire des marées, A-11).
//!
//! La marée est astronomique : la hauteur d'eau à un instant est une somme
//! d'**ondes** (M2, S2, K1…), chacune de période connue, dont seules
//! l'amplitude et la phase dépendent du lieu. Le fichier porte ces deux
//! nombres par onde et par tile côtière ; la hauteur se calcule pour n'importe
//! quelle date, passée ou future (annuaire à plusieurs semaines) :
//!
//! ```text
//! h(t) = niveau moyen + Σ f·A·cos(V(t) + u − G)
//! ```
//!
//! où `A` et `G` (retard de phase sur Greenwich) viennent du fichier, `V` est
//! l'argument astronomique de l'onde (temps et longitudes moyennes de la lune
//! et du soleil, nombres de Doodson, temps lunaire compté depuis le passage
//! **inférieur** de la lune moyenne) et `f`, `u` les **corrections nodales**
//! (cycle de 18,6 ans du nœud lunaire), formules de Schureman simplifiées
//! (Pugh, *Tides, Surges and Mean Sea-Level*, 1987).
//!
//! Le corps :
//!
//! ```text
//! ondes (u8), noms des ondes (string chacun, ceux de ONDES),
//! tiles (u32), puis par tile, dans l'ordre des TileId :
//!   tile (i32, i32), niveau moyen, plus haute et plus basse mer (i16 × 3, cm),
//!   par onde : amplitude (u16, mm), retard de phase (u16, 1/100 de degré)
//! ```
//!
//! Le **niveau moyen** est celui de la mer dans le système d'altitude du relief
//! de la tile (IGN69 en métropole) ; la plus haute et la plus basse mer sont
//! relatives au niveau moyen, sur un cycle nodal entier (19 ans de
//! prédiction) : valables à toute date. Enveloppe :
//! [`crate::fichier`], signature `B1MA`. Hors du fingerprint : aucun message
//! n'en dépend.

use crate::codec::{Invalid, Reader, Result, Writer};
use crate::fichier;
use crate::geo::{Pos, TILE_SIZE, TileId};

/// Signature du fichier.
pub const MAGIC: &[u8; 4] = b"B1MA";
/// Version du format.
pub const VERSION: u8 = 1;
/// Tiles au plus.
pub const TILES_MAX: usize = 1 << 20;
/// Pas des recherches dans le temps (ms) : dix minutes.
const PAS_RECHERCHE: i64 = 600_000;
/// Distance (m) au-delà de laquelle un point n'a plus de côte à lui.
pub const PORTEE_COTE: f32 = 50_000.0;

/// Correction nodale d'une onde (Pugh, tableau 4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nodale {
    /// Ondes solaires : f = 1, u = 0.
    Aucune,
    /// M2 et ondes lunaires semi-diurnes (N2, 2N2, MU2, NU2, LAMBDA2, EPS2, MS4).
    M2,
    /// Puissance de M2 (M3 : 3/2, M4 et MN4 : 2, M6 : 3, M8 : 4), en demis.
    M2Puissance(u8),
    /// MSF = S2 − M2 : f de M2, u opposé.
    M2Inverse,
    /// MKS2 = M2 + K2 − S2.
    M2K2,
    /// K1.
    K1,
    /// O1, Q1.
    O1,
    /// J1.
    J1,
    /// K2.
    K2,
    /// L2 (dépend aussi du périgée lunaire).
    L2,
    /// MF, MTM, MSQM.
    Mf,
    /// MM.
    Mm,
}

/// Une onde : nombres de Doodson (τ, s, h, p, N′, p₁) et phase de l'argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Onde {
    /// Nom, en majuscules, comme dans les fichiers de FES2022.
    pub nom: &'static str,
    /// Coefficients du temps lunaire moyen τ, des longitudes moyennes de la
    /// lune s et du soleil h, du périgée lunaire p, du nœud N′ = −N et du
    /// périgée solaire p₁.
    pub doodson: [i8; 6],
    /// Phase ajoutée à l'argument (degrés).
    pub phase: i16,
    /// Correction nodale.
    pub nodale: Nodale,
}

const fn onde(nom: &'static str, doodson: [i8; 6], phase: i16, nodale: Nodale) -> Onde {
    Onde { nom, doodson, phase, nodale }
}

/// Les 34 ondes de FES2022.
pub const ONDES: [Onde; 34] = [
    onde("2N2", [2, -2, 0, 2, 0, 0], 0, Nodale::M2),
    onde("EPS2", [2, -3, 2, 1, 0, 0], 0, Nodale::M2),
    onde("J1", [1, 2, 0, -1, 0, 0], 90, Nodale::J1),
    onde("K1", [1, 1, 0, 0, 0, 0], 90, Nodale::K1),
    onde("K2", [2, 2, 0, 0, 0, 0], 0, Nodale::K2),
    onde("L2", [2, 1, 0, -1, 0, 0], 180, Nodale::L2),
    onde("LAMBDA2", [2, 1, -2, 1, 0, 0], 180, Nodale::M2),
    onde("M2", [2, 0, 0, 0, 0, 0], 0, Nodale::M2),
    onde("M3", [3, 0, 0, 0, 0, 0], 180, Nodale::M2Puissance(3)),
    onde("M4", [4, 0, 0, 0, 0, 0], 0, Nodale::M2Puissance(4)),
    onde("M6", [6, 0, 0, 0, 0, 0], 0, Nodale::M2Puissance(6)),
    onde("M8", [8, 0, 0, 0, 0, 0], 0, Nodale::M2Puissance(8)),
    onde("MF", [0, 2, 0, 0, 0, 0], 0, Nodale::Mf),
    onde("MKS2", [2, 0, 2, 0, 0, 0], 0, Nodale::M2K2),
    onde("MM", [0, 1, 0, -1, 0, 0], 0, Nodale::Mm),
    onde("MN4", [4, -1, 0, 1, 0, 0], 0, Nodale::M2Puissance(4)),
    onde("MS4", [4, 2, -2, 0, 0, 0], 0, Nodale::M2),
    onde("MSF", [0, 2, -2, 0, 0, 0], 0, Nodale::M2Inverse),
    onde("MSQM", [0, 4, -2, 0, 0, 0], 0, Nodale::Mf),
    onde("MTM", [0, 3, 0, -1, 0, 0], 0, Nodale::Mf),
    onde("MU2", [2, -2, 2, 0, 0, 0], 0, Nodale::M2),
    onde("N2", [2, -1, 0, 1, 0, 0], 0, Nodale::M2),
    onde("N4", [4, -2, 0, 2, 0, 0], 0, Nodale::M2Puissance(4)),
    onde("NU2", [2, -1, 2, -1, 0, 0], 0, Nodale::M2),
    onde("O1", [1, -1, 0, 0, 0, 0], -90, Nodale::O1),
    onde("P1", [1, 1, -2, 0, 0, 0], -90, Nodale::Aucune),
    onde("Q1", [1, -2, 0, 1, 0, 0], -90, Nodale::O1),
    onde("R2", [2, 2, -1, 0, 0, -1], 180, Nodale::Aucune),
    onde("S1", [1, 1, -1, 0, 0, 0], 180, Nodale::Aucune),
    onde("S2", [2, 2, -2, 0, 0, 0], 0, Nodale::Aucune),
    onde("S4", [4, 4, -4, 0, 0, 0], 0, Nodale::Aucune),
    onde("SA", [0, 0, 1, 0, 0, 0], 0, Nodale::Aucune),
    onde("SSA", [0, 0, 2, 0, 0, 0], 0, Nodale::Aucune),
    onde("T2", [2, 2, -3, 0, 0, 1], 0, Nodale::Aucune),
];

/// Indice d'une onde de [`ONDES`] par son nom (sans égard à la casse).
pub fn onde_par_nom(nom: &str) -> Option<usize> {
    ONDES.iter().position(|o| o.nom.eq_ignore_ascii_case(nom))
}

/// Longitudes moyennes (degrés) à `heure_ms` (UTC, ms depuis 1970) :
/// τ, s, h, p, N′, p₁ (Meeus, *Astronomical Algorithms*, ch. 47 ; l'écart
/// TT − UTC, une minute, est négligé).
pub fn longitudes(heure_ms: i64) -> [f64; 6] {
    let jours = heure_ms as f64 / 86_400_000.0 - 10_957.5;
    let t = jours / 36_525.0;
    let s = 218.316_447_7 + 481_267.881_234_21 * t;
    let h = 280.466_46 + 36_000.769_83 * t;
    let p = 83.353_246_5 + 4_069.013_728_7 * t;
    let n = 125.044_52 - 1_934.136_261 * t;
    let p1 = 282.937_68 + 1.719_46 * t;
    // Temps lunaire moyen de Doodson, nul au passage inférieur de la lune moyenne
    // (IERS 2010 : τ = GMST + π − s) : 15° par heure UT depuis minuit, + h − s.
    let ut = heure_ms.rem_euclid(86_400_000) as f64 / 3_600_000.0;
    let tau = 15.0 * ut + h - s;
    [tau, s, h, p, -n, p1]
}

/// Correction nodale (f, u en degrés) d'une onde, pour le nœud `n` et le
/// périgée lunaire `p` (degrés).
pub fn nodale(c: Nodale, n: f64, p: f64) -> (f64, f64) {
    let (n1, n2, n3) = (n.to_radians(), (2.0 * n).to_radians(), (3.0 * n).to_radians());
    let m2 = || (1.0004 - 0.0373 * n1.cos() + 0.0002 * n2.cos(), -2.14 * n1.sin());
    let k2 = || {
        (
            1.0241 + 0.2863 * n1.cos() + 0.0083 * n2.cos() - 0.0015 * n3.cos(),
            -17.74 * n1.sin() + 0.68 * n2.sin() - 0.04 * n3.sin(),
        )
    };
    match c {
        Nodale::Aucune => (1.0, 0.0),
        Nodale::M2 => m2(),
        Nodale::M2Puissance(k) => {
            let (f, u) = m2();
            let e = f64::from(k) / 2.0;
            (f.powf(e), u * e)
        }
        Nodale::M2Inverse => {
            let (f, u) = m2();
            (f, -u)
        }
        Nodale::M2K2 => {
            let ((f1, u1), (f2, u2)) = (m2(), k2());
            (f1 * f2, u1 + u2)
        }
        Nodale::K1 => (
            1.0060 + 0.1150 * n1.cos() - 0.0088 * n2.cos() + 0.0006 * n3.cos(),
            -8.86 * n1.sin() + 0.68 * n2.sin() - 0.07 * n3.sin(),
        ),
        Nodale::O1 => (
            1.0089 + 0.1871 * n1.cos() - 0.0147 * n2.cos() + 0.0014 * n3.cos(),
            10.80 * n1.sin() - 1.34 * n2.sin() + 0.19 * n3.sin(),
        ),
        Nodale::J1 => (
            1.0129 + 0.1676 * n1.cos() - 0.0170 * n2.cos() + 0.0016 * n3.cos(),
            -12.94 * n1.sin() + 1.34 * n2.sin() - 0.19 * n3.sin(),
        ),
        Nodale::K2 => k2(),
        Nodale::L2 => {
            let (p2, a, b) = ((2.0 * p).to_radians(), (2.0 * p - n).to_radians(), (2.0 * p - 2.0 * n).to_radians());
            let fc = 1.0 - 0.2505 * p2.cos() - 0.1102 * a.cos() - 0.0156 * b.cos() - 0.0370 * n1.cos();
            let fs = -0.2505 * p2.sin() - 0.1102 * a.sin() - 0.0156 * b.sin() - 0.0370 * n1.sin();
            (fc.hypot(fs), fs.atan2(fc).to_degrees())
        }
        Nodale::Mf => (1.043 + 0.414 * n1.cos(), -23.7 * n1.sin() + 2.7 * n2.sin() - 0.4 * n3.sin()),
        Nodale::Mm => (1.0 - 0.130 * n1.cos(), 0.0),
    }
}

/// Arguments de toutes les ondes à un instant, communs à toutes les tiles :
/// calculés une fois par tick, puis chaque tile ne fait que ses produits.
#[derive(Clone, Debug, PartialEq)]
pub struct Arguments {
    /// Par onde de [`ONDES`] : f, puis V + u (radians).
    pub ondes: [(f64, f64); ONDES.len()],
}

impl Arguments {
    /// Arguments à `heure_ms` (UTC, ms depuis 1970).
    pub fn new(heure_ms: i64) -> Arguments {
        let l = longitudes(heure_ms);
        // Les corrections nodales varient sur 18,6 ans : N et p au même instant suffisent.
        let (n, p) = (-l[4], l[3]);
        let ondes = std::array::from_fn(|k| {
            let o = &ONDES[k];
            let v: f64 = o.doodson.iter().zip(&l).map(|(&d, &x)| f64::from(d) * x).sum::<f64>() + f64::from(o.phase);
            let (f, u) = nodale(o.nodale, n, p);
            (f, (v + u).rem_euclid(360.0).to_radians())
        });
        Arguments { ondes }
    }
}

/// Constantes d'une tile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Constantes {
    /// Tile.
    pub tile: TileId,
    /// Niveau moyen de la mer dans le système d'altitude du relief (cm).
    pub niveau_moyen: i16,
    /// Plus haute mer prédite, au-dessus du niveau moyen (cm).
    pub plus_haute: i16,
    /// Plus basse mer prédite, au-dessus du niveau moyen (cm, négative).
    pub plus_basse: i16,
    /// Par onde du fichier : amplitude (mm), retard de phase (1/100 de degré, < 36 000).
    pub ondes: Vec<(u16, u16)>,
}

impl Constantes {
    /// Plus haute mer prédite dans le système d'altitude du relief (cm) : le haut de
    /// l'estran ([`crate::tile::passage::estran`]).
    pub fn plus_haute_mer(&self) -> i32 {
        i32::from(self.niveau_moyen) + i32::from(self.plus_haute)
    }

    /// Plus basse mer prédite dans le système d'altitude du relief (cm) : le zéro des hauteurs d'eau d'un annuaire.
    pub fn plus_basse_mer(&self) -> i32 {
        i32::from(self.niveau_moyen) + i32::from(self.plus_basse)
    }
}

/// Fichier des marées.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marees {
    /// Indices dans [`ONDES`] des ondes du fichier, sans doublon.
    ondes: Vec<u8>,
    /// Tiles, dans l'ordre des TileId, sans doublon.
    tiles: Vec<Constantes>,
}

impl Marees {
    /// Fichier ; `None` si une onde est en double ou inconnue, si une tile est
    /// en double ou n'a pas une constante par onde, ou si une phase dépasse 360°.
    pub fn new(ondes: Vec<u8>, mut tiles: Vec<Constantes>) -> Option<Marees> {
        let mut vues = [false; ONDES.len()];
        for &o in &ondes {
            if std::mem::replace(vues.get_mut(usize::from(o))?, true) {
                return None;
            }
        }
        tiles.sort_by_key(|c| c.tile);
        if tiles.len() > TILES_MAX
            || tiles.windows(2).any(|w| w[0].tile == w[1].tile)
            || tiles.iter().any(|c| c.ondes.len() != ondes.len() || c.ondes.iter().any(|o| o.1 >= 36_000))
        {
            return None;
        }
        Some(Marees { ondes, tiles })
    }

    /// Ondes du fichier (indices dans [`ONDES`]).
    pub fn ondes(&self) -> &[u8] {
        &self.ondes
    }

    /// Tiles, dans l'ordre.
    pub fn tiles(&self) -> &[Constantes] {
        &self.tiles
    }

    /// Constantes d'une tile, si elle est côtière.
    pub fn constantes(&self, t: TileId) -> Option<&Constantes> {
        self.tiles.binary_search_by_key(&t, |c| c.tile).ok().map(|k| &self.tiles[k])
    }

    /// Surcharge (A-11) : les tiles côtières de `cibles` prennent les constantes de la tile
    /// `source` (un point voisin juste du modèle) ; une cible qui n'est pas côtière, ou une
    /// source absente, ne change rien.
    pub fn surcharger(&mut self, source: TileId, cibles: &[TileId]) {
        let Some(s) = self.constantes(source).cloned() else { return };
        for &t in cibles {
            if let Ok(k) = self.tiles.binary_search_by_key(&t, |c| c.tile) {
                self.tiles[k] = Constantes { tile: t, ..s.clone() };
            }
        }
    }

    /// Hauteur de la marée au-dessus du niveau moyen (m), pour des arguments
    /// déjà calculés.
    pub fn maree(&self, c: &Constantes, a: &Arguments) -> f64 {
        self.ondes
            .iter()
            .zip(&c.ondes)
            .map(|(&o, &(amp, g))| {
                let (f, vu) = a.ondes[usize::from(o)];
                f * f64::from(amp) / 1000.0 * (vu - (f64::from(g) / 100.0).to_radians()).cos()
            })
            .sum()
    }

    /// Hauteur d'eau dans le système d'altitude du relief (m) sur la tile `t`,
    /// si elle est côtière : une case d'estran plus basse est sous l'eau.
    pub fn hauteur(&self, t: TileId, a: &Arguments) -> Option<f64> {
        let c = self.constantes(t)?;
        Some(f64::from(c.niveau_moyen) / 100.0 + self.maree(c, a))
    }

    /// Tile côtière dont le centre est le plus proche de `p`, dans son territoire et à moins de [`PORTEE_COTE`] ; `None`
    /// loin de toute côte.
    pub fn cote(&self, p: Pos) -> Option<&Constantes> {
        let zone = p.tile.zone();
        // Par anneaux de tiles autour de la sienne : un port est au bord de l'eau, la recherche s'arrête aussitôt.
        let anneau = |k: i32| {
            let lignes = (-k..=k).flat_map(move |dx| {
                let pas = if dx.abs() == k { 1 } else { (2 * k).max(1) };
                (-k..=k).step_by(pas as usize).map(move |dy| TileId { ix: p.tile.ix + dx, iy: p.tile.iy + dy })
            });
            lignes.filter(move |t| t.zone() == zone).filter_map(move |t| self.constantes(t))
        };
        let distance = |c: &Constantes| Pos { tile: c.tile, local: [0.0; 2] }.distance(p);
        let max = (PORTEE_COTE / TILE_SIZE) as i32;
        let premier = (0..=max).find(|&k| anneau(k).next().is_some())?;
        // Le coin d'un anneau est plus loin que le milieu des suivants.
        let candidates = (premier..=premier + premier / 2 + 2).flat_map(anneau);
        candidates.min_by(|a, b| distance(a).total_cmp(&distance(b))).filter(|c| distance(c) <= PORTEE_COTE)
    }

    /// Hauteur d'eau au-dessus de la plus basse mer (m) sur la tile de `c`.
    pub fn eau(&self, c: &Constantes, a: &Arguments) -> f64 {
        (self.maree(c, a) - f64::from(c.plus_basse) / 100.0).max(0.0)
    }

    /// Première heure (ms UTC) entre `de` et `a`, à dix minutes près, où il y a `eau` m au-dessus de la plus basse mer sur
    /// la tile de `c` ; `None` : pas dans ce délai.
    pub fn attente(&self, c: &Constantes, eau: f64, de: i64, a: i64) -> Option<i64> {
        (de..=a).step_by(PAS_RECHERCHE as usize).find(|ms| self.eau(c, &Arguments::new(*ms)) >= eau)
    }

    /// Pleines et basses mers de la tile `t` entre `de` et `a` (ms UTC) :
    /// (heure, hauteur dans le système du relief en m, pleine mer), pas de
    /// recherche de 10 min, extremum affiné par une parabole.
    pub fn extremes(&self, t: TileId, de: i64, a: i64) -> Vec<(i64, f64, bool)> {
        const PAS: i64 = PAS_RECHERCHE;
        let Some(c) = self.constantes(t) else { return Vec::new() };
        let h = |ms: i64| f64::from(c.niveau_moyen) / 100.0 + self.maree(c, &Arguments::new(ms));
        let mut out = Vec::new();
        let (mut t0, mut h0, mut h1) = (de, h(de - PAS), h(de));
        while t0 < a {
            let h2 = h(t0 + PAS);
            let pleine = h1 > h0 && h1 >= h2;
            if pleine || (h1 < h0 && h1 <= h2) {
                // Sommet de la parabole passant par les trois points.
                let d = h0 - 2.0 * h1 + h2;
                let x = if d.abs() > 1e-12 { (0.5 * (h0 - h2) / d).clamp(-1.0, 1.0) } else { 0.0 };
                let tm = t0 + (x * PAS as f64).round() as i64;
                out.push((tm, h1 - 0.25 * (h0 - h2) * x, pleine));
            }
            (t0, h0, h1) = (t0 + PAS, h1, h2);
        }
        out
    }

    /// Corps non compressé.
    pub fn encode_body(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.u8(self.ondes.len() as u8);
        for &o in &self.ondes {
            w.string(ONDES[usize::from(o)].nom);
        }
        w.u32(self.tiles.len() as u32);
        for c in &self.tiles {
            w.tile(c.tile);
            w.i16(c.niveau_moyen);
            w.i16(c.plus_haute);
            w.i16(c.plus_basse);
            for &(amp, g) in &c.ondes {
                w.u16(amp);
                w.u16(g);
            }
        }
        w.buf
    }

    /// Relit un corps.
    pub fn decode_body(b: &[u8]) -> Result<Marees> {
        let mut r = Reader::new(b);
        let k = usize::from(r.u8()?);
        let mut ondes = Vec::with_capacity(k);
        for _ in 0..k {
            ondes.push(onde_par_nom(&r.string()?).ok_or(Invalid)? as u8);
        }
        let n = r.u32()? as usize;
        if n > TILES_MAX || n.saturating_mul(8 + 6 + 4 * k) > r.remaining() {
            return Err(Invalid);
        }
        let mut tiles = Vec::with_capacity(n);
        for _ in 0..n {
            let tile = r.tile()?;
            let (niveau_moyen, plus_haute, plus_basse) = (r.i16()?, r.i16()?, r.i16()?);
            let mut o = Vec::with_capacity(k);
            for _ in 0..k {
                o.push((r.u16()?, r.u16()?));
            }
            tiles.push(Constantes { tile, niveau_moyen, plus_haute, plus_basse, ondes: o });
        }
        r.finish()?;
        if tiles.windows(2).any(|w| w[0].tile >= w[1].tile) {
            return Err(Invalid);
        }
        Marees::new(ondes, tiles).ok_or(Invalid)
    }

    /// Fichier complet ; `compress` est le compresseur zstd de l'appelant.
    pub fn encode(&self, compress: impl FnOnce(&[u8]) -> Vec<u8>) -> Vec<u8> {
        fichier::envelopper(MAGIC, VERSION, &self.encode_body(), compress)
    }

    /// Relit un fichier complet.
    pub fn decode(b: &[u8]) -> Result<Marees> {
        Marees::decode_body(&fichier::ouvrir(MAGIC, VERSION, b)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::ZONE_STRIDE;

    fn brest() -> Marees {
        // Constantes de Brest, ordre de grandeur (amplitude mm, phase 1/100°).
        let ondes = ["M2", "S2", "N2", "K2", "K1", "O1"].iter().map(|n| onde_par_nom(n).unwrap() as u8).collect();
        let c = Constantes {
            tile: TileId { ix: 146, iy: 6838 },
            niveau_moyen: 40,
            plus_haute: 380,
            plus_basse: -380,
            ondes: vec![(2050, 13_800), (750, 17_900), (410, 11_900), (210, 17_600), (70, 7_500), (70, 32_600)],
        };
        Marees::new(ondes, vec![c]).unwrap()
    }

    #[test]
    fn surcharge() {
        let mut m = brest();
        let conquet = m.tiles()[0].clone();
        let mut t = Constantes { tile: TileId { ix: 150, iy: 6830 }, niveau_moyen: 10, ..conquet.clone() };
        t.ondes[0] = (2200, 14_000);
        m = Marees::new(m.ondes().to_vec(), vec![conquet.clone(), t]).unwrap();
        // Une cible côtière prend les constantes de la source ; une cible absente reste absente.
        m.surcharger(conquet.tile, &[TileId { ix: 150, iy: 6830 }, TileId { ix: 151, iy: 6830 }]);
        let x = m.constantes(TileId { ix: 150, iy: 6830 }).unwrap();
        assert_eq!((x.niveau_moyen, x.ondes[0]), (40, (2050, 13_800)));
        assert!(m.constantes(TileId { ix: 151, iy: 6830 }).is_none());
        assert_eq!(x.plus_haute_mer(), 420);
        // Source absente : rien ne change.
        let avant = m.clone();
        m.surcharger(TileId { ix: 1, iy: 1 }, &[conquet.tile]);
        assert_eq!(m, avant);
    }

    #[test]
    fn tau_au_passage_de_la_lune() {
        // Passage supérieur de la lune au méridien de Greenwich (azimut sud, vu de
        // 45° N) : τ, nul au passage inférieur, y vaut 180°, à l'écart lune vraie −
        // lune moyenne près (équation du centre, réduction à l'équateur : ±12° sur un mois).
        let g = crate::geodesie::Geo { lat: 45.0, lon: 0.0 };
        let (mut passages, mut somme) = (0, 0.0);
        let mut t = 1_800_000_000_000;
        let mut az0 = crate::astres::lune(t, g).astre.azimut;
        while passages < 30 {
            t += 60_000;
            let l = crate::astres::lune(t, g).astre;
            if az0 < std::f64::consts::PI && l.azimut >= std::f64::consts::PI && l.hauteur > 0.0 {
                let tau = longitudes(t)[0].rem_euclid(360.0) - 180.0;
                assert!(tau.abs() < 13.0, "τ = {tau:.1}° au passage {passages}");
                somme += tau;
                passages += 1;
            }
            az0 = l.azimut;
        }
        assert!((somme / 30.0f64).abs() < 4.0);
    }

    #[test]
    fn arguments_de_schureman() {
        // À minuit UT, l'angle horaire du soleil moyen T vaut 180° : arguments V
        // de Schureman (tableau 2), corrections nodales à part. Une erreur de 180°
        // sur τ retourne les ondes diurnes et M3, pas les semi-diurnes.
        let l = longitudes(1_796_256_000_000); // 2026-12-03T00:00Z
        let (s, h, p) = (l[1], l[2], l[3]);
        let v = |nom| {
            let o = &ONDES[onde_par_nom(nom).unwrap()];
            o.doodson.iter().zip(&l).map(|(&d, &x)| f64::from(d) * x).sum::<f64>() + f64::from(o.phase)
        };
        let t = 180.0;
        for (nom, attendu) in [
            ("M2", 2.0 * t - 2.0 * s + 2.0 * h),
            ("S2", 2.0 * t),
            ("K2", 2.0 * t + 2.0 * h),
            ("K1", t + h - 90.0),
            ("O1", t - 2.0 * s + h + 90.0),
            ("P1", t - h + 90.0),
            ("Q1", t - 3.0 * s + h + p + 90.0),
            ("J1", t + s + h - p - 90.0),
            ("S1", t),
            ("M3", 3.0 * t - 3.0 * s + 3.0 * h),
        ] {
            let e = (v(nom) - attendu + 180.0).rem_euclid(360.0) - 180.0;
            assert!(e.abs() < 1e-6, "{nom} : écart de {e}°");
        }
    }

    #[test]
    fn noms_uniques() {
        for (k, o) in ONDES.iter().enumerate() {
            assert_eq!(onde_par_nom(o.nom), Some(k));
        }
        assert_eq!(onde_par_nom("m2"), onde_par_nom("M2"));
    }

    #[test]
    fn vitesses() {
        // Vitesse angulaire (degrés par heure) tirée des longitudes : M2, S2, K1, O1.
        let h = 3_600_000;
        let t0 = 1_800_000_000_000;
        let (a, b) = (Arguments::new(t0), Arguments::new(t0 + h));
        let vitesse = |nom| {
            let k = onde_par_nom(nom).unwrap();
            let (v0, v1) = (a.ondes[k].1.to_degrees(), b.ondes[k].1.to_degrees());
            (v1 - v0).rem_euclid(360.0)
        };
        assert!((vitesse("M2") - 28.984_104).abs() < 1e-3);
        assert!((vitesse("S2") - 30.0).abs() < 1e-6);
        assert!((vitesse("K1") - 15.041_069).abs() < 1e-3);
        assert!((vitesse("O1") - 13.943_036).abs() < 1e-3);
    }

    #[test]
    fn deux_pleines_mers_par_jour() {
        let m = brest();
        let t0 = 1_800_000_000_000;
        let e = m.extremes(TileId { ix: 146, iy: 6838 }, t0, t0 + 86_400_000);
        let pleines = e.iter().filter(|x| x.2).count();
        assert!((1..=2).contains(&pleines), "{e:?}");
        assert!(e.len() >= 3 && e.len() <= 5);
        // Alternance pleine / basse.
        assert!(e.windows(2).all(|w| w[0].2 != w[1].2));
        for (_, h, pleine) in &e {
            assert!(if *pleine { *h > 0.4 } else { *h < 0.4 });
            assert!((h - 0.4).abs() < 3.9);
        }
    }

    #[test]
    fn l_eau_qui_manque_vient_avec_la_maree() {
        let m = brest();
        let (t, t0) = (TileId { ix: 146, iy: 6838 }, 1_800_000_000_000);
        let c = m.constantes(t).unwrap();
        let eau = |ms| m.eau(c, &Arguments::new(ms));
        // De la basse mer, on attend l'eau quelques heures ; ce qu'il y a déjà, pas du tout.
        let basse = m.extremes(t, t0, t0 + 86_400_000).iter().find(|e| !e.2).unwrap().0;
        let assez = eau(basse) + 1.0;
        let quand = m.attente(c, assez, basse, basse + 86_400_000).unwrap();
        assert!((basse + 600_000..basse + 6 * 3_600_000).contains(&quand));
        assert!(eau(quand) >= assez && eau(quand - PAS_RECHERCHE) < assez);
        assert_eq!(m.attente(c, eau(basse) - 0.1, basse, basse + 1), Some(basse));
        // Jamais tant d'eau.
        assert_eq!(m.attente(c, 30.0, t0, t0 + 86_400_000), None);
    }

    #[test]
    fn la_cote_la_plus_proche() {
        let c = |ix, iy| Constantes { tile: TileId { ix, iy }, ..brest().tiles()[0].clone() };
        // Une tile au coin du troisième anneau, une plus proche au milieu du quatrième ; une autre dans la zone voisine.
        let ailleurs = TileId::from_zone(1, 0, 6838).unwrap();
        let m = Marees::new(brest().ondes().to_vec(), vec![c(103, 103), c(104, 100), c(ailleurs.ix, 6838)]).unwrap();
        let cote = |ix, iy| m.cote(Pos::new(ix, iy, 0.0, 0.0)).map(|c| (c.tile.ix, c.tile.iy));
        assert_eq!(cote(100, 100), Some((104, 100)));
        assert_eq!((cote(104, 100), cote(103, 104)), (Some((104, 100)), Some((103, 103))));
        assert_eq!((cote(104, 149), cote(104, 154)), (Some((103, 103)), None));
        assert_eq!(cote(ZONE_STRIDE - 1, 6838), None);
    }

    #[test]
    fn aller_retour() {
        let m = brest();
        let b = m.encode(fichier::brut);
        assert_eq!(Marees::decode(&b).unwrap(), m);
        let a = Arguments::new(1_800_000_000_000);
        assert!(m.hauteur(TileId { ix: 146, iy: 6838 }, &a).is_some());
        assert!(m.hauteur(TileId { ix: 0, iy: 0 }, &a).is_none());
    }

    #[test]
    fn refus() {
        assert!(Marees::new(vec![7, 7], vec![]).is_none());
        assert!(Marees::new(vec![200], vec![]).is_none());
        let c = Constantes {
            tile: TileId { ix: 1, iy: 1 },
            niveau_moyen: 0,
            plus_haute: 0,
            plus_basse: 0,
            ondes: vec![(1, 36_000)],
        };
        assert!(Marees::new(vec![7], vec![c]).is_none());
        assert!(Marees::decode_body(&[1, 0]).is_err());
    }
}
