//! Enveloppe des fichiers nationaux d'une publication (`monde.bin`, `paquets.bin`) :
//!
//! ```text
//! signature (4 octets), version (u8), taille brute (u64), taille compressée (u64),
//! corps compressé (zstd), empreinte BLAKE3 de tout ce qui précède
//! ```
//!
//! La même que celle de `index.bin` ([`crate::index`]).

use crate::codec::{Invalid, Reader, Result};
use crate::tile::decompress;

const HASH: usize = 32;
const ENTETE: usize = 4 + 1 + 8 + 8;

/// Fichier complet ; `compress` est le compresseur zstd de l'appelant.
pub(crate) fn envelopper(
    magic: &[u8; 4],
    version: u8,
    corps: &[u8],
    compress: impl FnOnce(&[u8]) -> Vec<u8>,
) -> Vec<u8> {
    let z = compress(corps);
    let mut out = Vec::with_capacity(ENTETE + z.len() + HASH);
    out.extend_from_slice(magic);
    out.push(version);
    out.extend_from_slice(&(corps.len() as u64).to_le_bytes());
    out.extend_from_slice(&(z.len() as u64).to_le_bytes());
    out.extend_from_slice(&z);
    let h = blake3::hash(&out);
    out.extend_from_slice(h.as_bytes());
    out
}

/// Corps décompressé d'un fichier : signature, version et empreinte vérifiées,
/// taille brute bornée par celle d'une section de tile.
pub(crate) fn ouvrir(magic: &[u8; 4], version: u8, b: &[u8]) -> Result<Vec<u8>> {
    let corps = b.len().checked_sub(HASH).ok_or(Invalid)?;
    if corps < ENTETE || &b[..4] != magic || b[4] != version || blake3::hash(&b[..corps]).as_bytes() != &b[corps..] {
        return Err(Invalid);
    }
    let mut r = Reader::new(&b[5..corps]);
    let brut = usize::try_from(r.u64()?).map_err(|_| Invalid)?;
    let z = usize::try_from(r.u64()?).map_err(|_| Invalid)?;
    let donnees = r.slice(z)?;
    r.finish()?;
    decompress(donnees, brut)
}

/// Compresseur d'essai : trames zstd de blocs bruts (non compressés), lisibles par ruzstd.
#[cfg(test)]
pub(crate) fn brut(b: &[u8]) -> Vec<u8> {
    // Signature, descripteur (taille de contenu sur 8 octets, segment unique), taille.
    let mut out = vec![0x28, 0xB5, 0x2F, 0xFD, 0xE0];
    out.extend_from_slice(&(b.len() as u64).to_le_bytes());
    let blocs: Vec<&[u8]> = if b.is_empty() { vec![b] } else { b.chunks(100_000).collect() };
    let n = blocs.len();
    for (k, c) in blocs.into_iter().enumerate() {
        let dernier = u32::from(k + 1 == n);
        out.extend_from_slice(&(dernier | (c.len() as u32) << 3).to_le_bytes()[..3]);
        out.extend_from_slice(c);
    }
    out
}
