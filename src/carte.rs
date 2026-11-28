//! Carte de fond (C-02, C-03) : pyramide de tuiles de 250 × 250 pixels,
//! produite par `beta1-datachain` dans la publication, lue par le client
//! (portée de P-26 `pyramide`).
//!
//! Au niveau `n`, une tuile couvre 2ⁿ × 2ⁿ tiles de 1 km (4 m par pixel au
//! niveau 0, 4 km par pixel au niveau 10, soit 1 024 km de côté). Elle porte la
//! **classe** de chaque pixel (mer, bois, bâti, routes…), la **commune** de
//! chaque pixel (code INSEE numérique, pour les limites) et 51 × 51
//! **altitudes** (une tous les cinq pixels, pour l'ombrage). Le niveau 0 vient
//! des tiles ; chaque niveau au-dessus réduit quatre tuiles en une
//! ([`Tuile::reduire`]). Comme les niveaux de zoom d'un serveur de tuiles
//! cartographiques : on ne lit jamais que la résolution utile.
//!
//! Rangement : `carte/n<niveau>/<bx>_<by>.p07`, des paquets de 16 × 16 tuiles
//! au format des paquets de tiles ([`crate::tile::encode_pack`]), une tuile
//! repérée par (x, y) = coin sud-ouest / 2ⁿ. Au niveau 0, un paquet de tiles
//! donne exactement un paquet de carte. Une tuile existe si une tile de
//! l'index national tombe dedans : le client le sait sans liste.
//!
//! Une tuile, dans son paquet : taille brute (u32), puis corps zstd :
//!
//! ```text
//! classes : 250 × 250 octets, ligne 0 au nord
//! palette des communes : nombre (varint), codes strictement croissants (varint)
//! communes : un indice par pixel, 1 octet si la palette en a 256 au plus, sinon 2
//! altitudes : 51 × 51 différences (dm, à la précédente de la ligne, ou au-dessous
//!             en début de ligne), octets bas puis octets hauts ; ligne 0 au sud
//! ```
//!
//! Une seule écriture : classes connues, palette croissante dont chaque code
//! sert, indices dans la palette.

use crate::codec::{Invalid, Reader, Result, Writer};
use crate::tile::decompress;

/// Pixels par côté d'une tuile.
pub const N: usize = 250;
/// Niveaux : 0 (1 km) à 10 (1 024 km).
pub const NIVEAUX: u32 = 11;
/// Altitudes par côté (une tous les cinq pixels).
pub const H: usize = 51;
/// Taille brute maximale d'une tuile : classes, palette (5 octets par code),
/// indices sur 2 octets, altitudes.
pub const MAX_BRUT: usize = N * N + 5 + 5 * N * N + 2 * N * N + 2 * H * H;

/// Classes de la carte, de la moins à la plus prioritaire à la réduction.
pub const MER: u8 = 0;
/// Estran.
pub const ESTRAN: u8 = 1;
/// Champ, culture, terrain nu.
pub const CHAMP: u8 = 2;
/// Prairie, lande.
pub const PRE: u8 = 3;
/// Bois, forêt.
pub const BOIS: u8 = 4;
/// Eau douce.
pub const EAU: u8 = 5;
/// Bâti.
pub const BATI: u8 = 6;
/// Route locale.
pub const ROUTE3: u8 = 7;
/// Route principale.
pub const ROUTE2: u8 = 8;
/// Autoroute.
pub const ROUTE1: u8 = 9;
/// Hors de France, ou hors des données.
pub const HORS: u8 = 10;
/// Pas de commune (mer, étranger).
pub const SANS_COMMUNE: u32 = 0;

/// Coin sud-ouest (tile, zone comprise dans `ix`) de la tuile du niveau `n`
/// qui contient la tile (ix, iy) : 2 048 est un multiple de tous les côtés.
pub fn coin(ix: i32, iy: i32, n: u32) -> (i32, i32) {
    let c = 1 << n;
    (ix.div_euclid(c) * c, iy.div_euclid(c) * c)
}

/// Repère de la tuile du niveau `n` dans son paquet : coin / 2ⁿ.
pub fn repere(ix: i32, iy: i32, n: u32) -> (i32, i32) {
    (ix.div_euclid(1 << n), iy.div_euclid(1 << n))
}

/// Une tuile de la carte.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tuile {
    /// Classe de chaque pixel, ligne 0 au nord.
    pub classe: Vec<u8>,
    /// Commune de chaque pixel (code INSEE numérique, [`SANS_COMMUNE`]), ligne 0 au nord.
    pub commune: Vec<u32>,
    /// Altitudes (dm), ligne 0 au sud.
    pub alt: Vec<i16>,
}

impl Tuile {
    /// Tuile hors des données.
    pub fn vide() -> Tuile {
        Tuile { classe: vec![HORS; N * N], commune: vec![SANS_COMMUNE; N * N], alt: vec![0; H * H] }
    }

    /// Corps non compressé, dans sa seule écriture.
    pub fn encode_body(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.bytes(&self.classe);
        let mut palette = self.commune.clone();
        palette.sort_unstable();
        palette.dedup();
        w.varint(palette.len() as u64);
        let mut prec = 0u64;
        for (k, &c) in palette.iter().enumerate() {
            // Premier code entier, puis l'écart moins un : croissant, une seule écriture.
            w.varint(if k == 0 { u64::from(c) } else { u64::from(c) - prec - 1 });
            prec = u64::from(c);
        }
        let large = palette.len() > 256;
        for c in &self.commune {
            let i = palette.binary_search(c).unwrap_or(0);
            if large {
                w.u16(i as u16);
            } else {
                w.u8(i as u8);
            }
        }
        let d = differences(&self.alt);
        for v in &d {
            w.u8(*v as u8);
        }
        for v in &d {
            w.u8((*v >> 8) as u8);
        }
        w.buf
    }

    /// Lit un corps non compressé ; refuse tout ce que [`encode_body`](Self::encode_body) n'écrirait pas.
    pub fn decode_body(b: &[u8]) -> Result<Tuile> {
        let mut r = Reader::new(b);
        let classe = r.slice(N * N)?.to_vec();
        if classe.iter().any(|&c| c > HORS) {
            return Err(Invalid);
        }
        let n = r.count()?;
        if n == 0 || n > N * N {
            return Err(Invalid);
        }
        let mut palette = Vec::with_capacity(n);
        let mut prec = 0u64;
        for k in 0..n {
            let v = r.varint()?;
            let c = if k == 0 { v } else { prec.checked_add(v).and_then(|x| x.checked_add(1)).ok_or(Invalid)? };
            palette.push(u32::try_from(c).map_err(|_| Invalid)?);
            prec = c;
        }
        let large = n > 256;
        let mut vus = vec![false; n];
        let mut commune = Vec::with_capacity(N * N);
        for _ in 0..N * N {
            let i = if large { usize::from(r.u16()?) } else { usize::from(r.u8()?) };
            let c = *palette.get(i).ok_or(Invalid)?;
            vus[i] = true;
            commune.push(c);
        }
        // Un code de la palette qui ne sert pas : une autre écriture possible.
        if vus.iter().any(|v| !v) {
            return Err(Invalid);
        }
        let bas = r.slice(H * H)?;
        let haut = r.slice(H * H)?;
        r.finish()?;
        let d: Vec<i16> = bas.iter().zip(haut).map(|(&l, &h)| i16::from_le_bytes([l, h])).collect();
        Ok(Tuile { classe, commune, alt: cumuler(&d) })
    }

    /// Tuile telle que rangée dans son paquet : taille brute, puis corps zstd
    /// (`compress` est le compresseur de l'appelant).
    pub fn encode(&self, compress: impl FnOnce(&[u8]) -> Vec<u8>) -> Vec<u8> {
        let corps = self.encode_body();
        let mut out = (corps.len() as u32).to_le_bytes().to_vec();
        out.extend(compress(&corps));
        out
    }

    /// Lit une tuile de son paquet.
    pub fn decode(b: &[u8]) -> Result<Tuile> {
        let (brut, z) = b.split_first_chunk::<4>().ok_or(Invalid)?;
        let brut = u32::from_le_bytes(*brut) as usize;
        if brut > MAX_BRUT {
            return Err(Invalid);
        }
        Tuile::decode_body(&decompress(z, brut)?)
    }

    /// Quatre filles (sud-ouest, sud-est, nord-ouest, nord-est ; `None` hors des
    /// données) → une tuile du niveau `n`. Les routes restent visibles selon le
    /// niveau (autoroutes jusqu'à 512 m par pixel) ; ailleurs, la classe la plus
    /// fréquente des quatre pixels.
    pub fn reduire(f: [Option<&Tuile>; 4], n: u32) -> Tuile {
        let mut t = Tuile::vide();
        let seuil = if n >= 5 {
            ROUTE1
        } else if n >= 2 {
            ROUTE2
        } else {
            ROUTE3
        };
        let base = |c: u8| if (ROUTE3..=ROUTE1).contains(&c) { CHAMP } else { c };
        for (q, s) in f.iter().enumerate() {
            let Some(s) = s else { continue };
            let (dx, dy) = (q % 2, q / 2);
            for j in 0..N / 2 {
                for i in 0..N / 2 {
                    let k = [
                        (j * 2) * N + i * 2,
                        (j * 2) * N + i * 2 + 1,
                        (j * 2 + 1) * N + i * 2,
                        (j * 2 + 1) * N + i * 2 + 1,
                    ];
                    let route = k.iter().map(|&k| s.classe[k]).filter(|c| n < 8 && (seuil..=ROUTE1).contains(c)).max();
                    let cl = route.unwrap_or_else(|| {
                        let compte = |c: u8| k.iter().filter(|&&q| base(s.classe[q]) == c).count();
                        k.iter().map(|&q| base(s.classe[q])).max_by_key(|&c| (compte(c), c != HORS, c)).unwrap_or(HORS)
                    });
                    // Lignes au nord : la fille du nord (dy = 1) occupe la moitié haute.
                    let p = (j + (1 - dy) * N / 2) * N + i + dx * N / 2;
                    t.classe[p] = cl;
                    t.commune[p] = s.commune[k[0]];
                }
            }
            for j in 0..H / 2 + 1 {
                for i in 0..H / 2 + 1 {
                    t.alt[(j + dy * (H / 2)) * H + i + dx * (H / 2)] = s.alt[(j * 2) * H + i * 2];
                }
            }
        }
        t
    }

    /// Ombrage de chaque pixel (128 : plat ; plus clair face au nord-ouest),
    /// ligne 0 au nord ; les pentes sont exagérées de loin (niveau `n`).
    pub fn ombrage(&self, n: u32) -> Vec<u8> {
        let pas = 20.0 * (1u32 << n.min(NIVEAUX - 1)) as f32;
        let k = 92.0 * (1.0 + 0.45 * n as f32) / (pas * 20.0);
        let z = |i: usize, j: usize| f32::from(self.alt[j.min(H - 1) * H + i.min(H - 1)]);
        let pente: Vec<f32> = (0..H * H)
            .map(|q| {
                let (i, j) = (q % H, q / H);
                let (a, b, c, d) = (i.saturating_sub(1), (i + 1).min(H - 1), j.saturating_sub(1), (j + 1).min(H - 1));
                (z(b, j) - z(a, j)) * 2.0 / (b - a) as f32 - (z(i, d) - z(i, c)) * 2.0 / (d - c) as f32
            })
            .collect();
        let mut px = Vec::with_capacity(N * N);
        for j in 0..N {
            for i in 0..N {
                let cl = self.classe[j * N + i];
                let om = if matches!(cl, MER | EAU | HORS) {
                    128.0
                } else {
                    let (x, y) = ((i as f32 + 0.5) / 5.0, (N as f32 - 0.5 - j as f32) / 5.0);
                    let (a, b) = (x as usize, y as usize);
                    let (u, v) = (x - a as f32, y - b as f32);
                    let s = |a: usize, b: usize| pente[b.min(H - 1) * H + a.min(H - 1)];
                    let g = (s(a, b) * (1.0 - u) + s(a + 1, b) * u) * (1.0 - v)
                        + (s(a, b + 1) * (1.0 - u) + s(a + 1, b + 1) * u) * v;
                    128.0 + g * k
                };
                px.push(om.clamp(45.0, 215.0) as u8);
            }
        }
        px
    }
}

/// Différences des altitudes : à la précédente de la ligne, ou à celle du
/// dessous en début de ligne (repris de P-26).
fn differences(alt: &[i16]) -> Vec<i16> {
    (0..H * H)
        .map(|k| {
            let ref_ = if k % H > 0 {
                alt[k - 1]
            } else if k > 0 {
                alt[k - H]
            } else {
                0
            };
            alt[k].wrapping_sub(ref_)
        })
        .collect()
}

fn cumuler(d: &[i16]) -> Vec<i16> {
    let mut alt = vec![0i16; H * H];
    for k in 0..H * H {
        let ref_ = if k % H > 0 {
            alt[k - 1]
        } else if k > 0 {
            alt[k - H]
        } else {
            0
        };
        alt[k] = d[k].wrapping_add(ref_);
    }
    alt
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exemple(communes: u32) -> Tuile {
        let mut t = Tuile::vide();
        for k in 0..N * N {
            t.classe[k] = (k % 11) as u8;
            t.commune[k] = if k % 7 == 0 { SANS_COMMUNE } else { 29_000 + (k as u32 % communes) };
        }
        for (k, a) in t.alt.iter_mut().enumerate() {
            *a = (k as i32 * 37 % 9000 - 300) as i16;
        }
        t
    }

    #[test]
    fn aller_retour_petite_et_grande_palette() {
        for n in [3, 600] {
            let t = exemple(n);
            let b = t.encode_body();
            assert_eq!(Tuile::decode_body(&b), Ok(t.clone()));
            let mut long = b.clone();
            long.push(0);
            assert_eq!(Tuile::decode_body(&long), Err(Invalid));
        }
        assert_eq!(Tuile::decode_body(&Tuile::vide().encode_body()), Ok(Tuile::vide()));
    }

    #[test]
    fn une_seule_ecriture() {
        let b = Tuile::vide().encode_body();
        // Classe inconnue.
        let mut c = b.clone();
        c[0] = HORS + 1;
        assert_eq!(Tuile::decode_body(&c), Err(Invalid));
        // Palette de deux codes dont un seul sert.
        let mut w = Writer::default();
        w.bytes(&vec![HORS; N * N]);
        w.varint(2);
        w.varint(0);
        w.varint(4);
        w.bytes(&vec![0; N * N]);
        w.bytes(&vec![0; 2 * H * H]);
        assert_eq!(Tuile::decode_body(&w.buf), Err(Invalid));
    }

    #[test]
    fn coins_et_reperes() {
        assert_eq!(coin(147, 6839, 0), (147, 6839));
        assert_eq!(coin(147, 6839, 3), (144, 6832));
        assert_eq!(repere(147, 6839, 3), (18, 854));
        // Une zone (2 048 tiles) est un multiple de toutes les tuiles : jamais à cheval.
        assert_eq!(coin(2048 + 5, 1800, 10).0, 2048);
    }

    #[test]
    fn reduction_et_ombrage() {
        let mut bois = Tuile::vide();
        bois.classe.fill(BOIS);
        bois.commune.fill(29_019);
        let mut route = bois.clone();
        route.classe[0] = ROUTE1;
        let t = Tuile::reduire([Some(&bois), None, None, Some(&route)], 1);
        // Sud-ouest (bas gauche) : bois ; nord-est (haut droite) : l'autoroute garde son pixel.
        assert_eq!(t.classe[(N - 1) * N], BOIS);
        assert_eq!(t.classe[N / 2], ROUTE1);
        // Sud-est et nord-ouest absents : hors des données.
        assert_eq!(t.classe[(N - 1) * N + N - 1], HORS);
        assert_eq!(t.classe[0], HORS);
        assert_eq!(t.commune[(N - 1) * N], 29_019);
        let plat = bois.ombrage(0);
        assert!(plat.iter().all(|&v| v == 128));
        let mut pente = bois;
        for j in 0..H {
            for i in 0..H {
                pente.alt[j * H + i] = (i * 50) as i16;
            }
        }
        assert!(pente.ombrage(0).iter().all(|&v| v != 128));
    }
}
