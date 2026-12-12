//! Fragments tile × commune (`fragments.bin`), produits par `beta1-datachain`, lus par
//! le serveur : à quelles communes appartient chaque tile, et combien d'habitants de la
//! tile vivent dans chacune (A-19). Le serveur y répartit les zombies d'une tile inerte
//! entre ses communes, au prorata des habitants (P-07), pour la vue contrôle (C-02).
//!
//! Corps : nombre de tiles (varint), puis par tile, tiles strictement croissantes : la
//! tile ([`Writer::tile`]), le nombre de fragments (varint, 1 au moins), puis par
//! fragment, codes strictement croissants : le code de la commune (varint ; le premier
//! entier, les suivants en écart au précédent moins un) et ses habitants (varint). Une
//! seule écriture. Enveloppe : [`crate::fichier`], signature `B1FR`.

use crate::codec::{Invalid, Reader, Result, Writer};
use crate::fichier;
use crate::geo::TileId;

/// Signature du fichier.
pub const MAGIC: &[u8; 4] = b"B1FR";
/// Version du format.
pub const VERSION: u8 = 1;
/// Tiles au plus (l'index national en a moins de 800 000).
pub const MAX_TILES: usize = 1 << 21;
/// Fragments au plus par tile.
pub const MAX_FRAGMENTS: usize = 64;

/// Une commune dans une tile : son code et les habitants de la tile qui y vivent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fragment {
    /// Code numérique de la commune ([`commune_code`](crate::tile::codes::commune_code)).
    pub code: u32,
    /// Habitants de la tile dans cette commune.
    pub habitants: u32,
}

/// Fragments de toutes les tiles de la publication.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fragments {
    tiles: Vec<(TileId, Vec<Fragment>)>,
}

impl Fragments {
    /// Trie les tiles et leurs fragments, puis vérifie tout comme à la lecture.
    pub fn new(mut tiles: Vec<(TileId, Vec<Fragment>)>) -> Result<Fragments> {
        for (_, f) in &mut tiles {
            f.sort_by_key(|x| x.code);
        }
        tiles.sort_by_key(|(t, _)| *t);
        let x = Fragments { tiles };
        x.verifier()?;
        Ok(x)
    }

    /// Tiles et leurs fragments, tiles croissantes.
    pub fn tiles(&self) -> &[(TileId, Vec<Fragment>)] {
        &self.tiles
    }

    /// Fragments de la tile `t` (vide : tile inconnue, en mer ou à l'étranger).
    pub fn de(&self, t: TileId) -> &[Fragment] {
        self.tiles.binary_search_by_key(&t, |(x, _)| *x).map_or(&[], |k| self.tiles[k].1.as_slice())
    }

    fn verifier(&self) -> Result<()> {
        if self.tiles.len() > MAX_TILES {
            return Err(Invalid);
        }
        for (k, (t, f)) in self.tiles.iter().enumerate() {
            let suite = k == 0 || self.tiles[k - 1].0 < *t;
            let fragments = !f.is_empty() && f.len() <= MAX_FRAGMENTS && f.windows(2).all(|w| w[0].code < w[1].code);
            if !(suite && fragments) {
                return Err(Invalid);
            }
        }
        Ok(())
    }

    /// Corps non compressé.
    pub fn encode_body(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.varint(self.tiles.len() as u64);
        for (t, f) in &self.tiles {
            w.tile(*t);
            w.varint(f.len() as u64);
            let mut suivant = 0u64;
            for x in f {
                w.varint(u64::from(x.code) - suivant);
                suivant = u64::from(x.code) + 1;
                w.varint(u64::from(x.habitants));
            }
        }
        w.buf
    }

    /// Lit un corps ; refuse tout ce que [`encode_body`](Self::encode_body) n'écrirait pas.
    pub fn decode_body(b: &[u8]) -> Result<Fragments> {
        let mut r = Reader::new(b);
        let n = r.count()?;
        if n > MAX_TILES {
            return Err(Invalid);
        }
        let mut tiles = Vec::with_capacity(n.min(1 << 16));
        for _ in 0..n {
            let t = r.tile()?;
            let k = r.count()?;
            if k > MAX_FRAGMENTS {
                return Err(Invalid);
            }
            let mut f = Vec::with_capacity(k);
            let mut suivant = 0u64;
            for _ in 0..k {
                let code = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                let code = u32::try_from(code).map_err(|_| Invalid)?;
                suivant = u64::from(code) + 1;
                let habitants = u32::try_from(r.varint()?).map_err(|_| Invalid)?;
                f.push(Fragment { code, habitants });
            }
            tiles.push((t, f));
        }
        r.finish()?;
        let x = Fragments { tiles };
        x.verifier()?;
        Ok(x)
    }

    /// Fichier complet ; `compress` est le compresseur zstd de l'appelant.
    pub fn encode(&self, compress: impl FnOnce(&[u8]) -> Vec<u8>) -> Vec<u8> {
        fichier::envelopper(MAGIC, VERSION, &self.encode_body(), compress)
    }

    /// Lit un fichier complet : signature, version, empreinte, corps.
    pub fn decode(b: &[u8]) -> Result<Fragments> {
        Fragments::decode_body(&fichier::ouvrir(MAGIC, VERSION, b)?)
    }
}

/// Répartit `n` zombies entre des fragments au prorata de leurs habitants, au plus fort
/// reste (égalité : le premier) ; sans habitant, tout au premier fragment. Déterministe,
/// la somme vaut toujours `n`.
pub fn repartir(n: u32, fragments: &[Fragment]) -> Vec<u32> {
    let total: u64 = fragments.iter().map(|f| u64::from(f.habitants)).sum();
    if fragments.is_empty() {
        return Vec::new();
    }
    if total == 0 {
        let mut v = vec![0; fragments.len()];
        v[0] = n;
        return v;
    }
    let mut parts: Vec<u32> =
        fragments.iter().map(|f| (u64::from(n) * u64::from(f.habitants) / total) as u32).collect();
    let mut restes: Vec<(u64, usize)> =
        fragments.iter().enumerate().map(|(k, f)| ((u64::from(n) * u64::from(f.habitants)) % total, k)).collect();
    restes.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let reste = n - parts.iter().sum::<u32>();
    for &(_, k) in restes.iter().take(reste as usize) {
        parts[k] += 1;
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exemple() -> Fragments {
        Fragments::new(vec![
            (TileId { ix: 141, iy: 6828 }, vec![Fragment { code: 29_240, habitants: 800 }]),
            (
                TileId { ix: 140, iy: 6828 },
                vec![Fragment { code: 29_240, habitants: 100 }, Fragment { code: 29_022, habitants: 50 }],
            ),
        ])
        .unwrap()
    }

    #[test]
    fn aller_retour_et_une_seule_ecriture() {
        let x = exemple();
        assert_eq!(x.tiles()[0].0, TileId { ix: 140, iy: 6828 }, "tiles triées");
        assert_eq!(x.de(TileId { ix: 140, iy: 6828 })[0].code, 29_022, "fragments triés");
        assert!(x.de(TileId { ix: 1, iy: 1 }).is_empty());
        assert_eq!(Fragments::decode_body(&x.encode_body()), Ok(x.clone()));
        assert_eq!(Fragments::decode(&x.encode(fichier::brut)), Ok(x.clone()));
        let b = x.encode_body();
        for n in 0..b.len() {
            assert!(Fragments::decode_body(&b[..n]).is_err());
        }
    }

    #[test]
    fn refus() {
        let t = TileId { ix: 1, iy: 1 };
        // Tile sans fragment, tile en double, commune en double.
        assert_eq!(Fragments::new(vec![(t, vec![])]), Err(Invalid));
        let f = vec![Fragment { code: 1, habitants: 1 }];
        assert_eq!(Fragments::new(vec![(t, f.clone()), (t, f.clone())]), Err(Invalid));
        assert_eq!(Fragments::new(vec![(t, vec![f[0], f[0]])]), Err(Invalid));
    }

    #[test]
    fn repartition_au_prorata() {
        let f = [Fragment { code: 1, habitants: 100 }, Fragment { code: 2, habitants: 50 }];
        assert_eq!(repartir(30, &f), vec![20, 10]);
        // Restes : 10 × 100/150 = 6,67 et 3,33 → 7 et 3.
        assert_eq!(repartir(10, &f), vec![7, 3]);
        for n in 0..50 {
            assert_eq!(repartir(n, &f).iter().sum::<u32>(), n);
        }
        let vides = [Fragment { code: 1, habitants: 0 }, Fragment { code: 2, habitants: 0 }];
        assert_eq!(repartir(5, &vides), vec![5, 0]);
        assert!(repartir(5, &[]).is_empty());
    }
}
