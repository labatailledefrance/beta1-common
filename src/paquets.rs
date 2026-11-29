//! Liste nationale des paquets de tiles (`paquets.bin`), produite par
//! `beta1-datachain`, lue par le client.
//!
//! Les tiles sont rangées par département, en paquets de 16 × 16
//! (`departements/Dxxx/paquets/bloc_x{bx}_y{by}.p07`). Le serveur trouve une
//! tile en ouvrant tous les paquets au démarrage ; le client, qui les lit par
//! plages HTTP, ne peut pas : cette liste lui dit dans quels départements
//! chercher le paquet d'une tile (un bloc à cheval sur une limite existe dans
//! chacun des départements concernés). Comme un enregistrement SRV : on
//! demande où est le service avant d'aller le chercher.
//!
//! Corps :
//!
//! ```text
//! nombre de départements (varint)
//! par département, dans l'ordre croissant des noms :
//!   nom (chaîne, `D` puis 3 chiffres ou lettres majuscules)
//!   nombre de paquets, moins 1 (varint)
//!   paquets (bx, by) en ordre croissant : bx et by en svarint
//! ```
//!
//! Une seule écriture : noms et paquets strictement croissants, varints
//! minimaux. Enveloppe : [`crate::fichier`], signature `B1PQ`.

use std::collections::BTreeMap;

use crate::codec::{Invalid, Reader, Result, Writer};
use crate::fichier;

/// Signature du fichier.
pub const MAGIC: &[u8; 4] = b"B1PQ";
/// Version du format.
pub const VERSION: u8 = 1;
/// Paquets au plus (la France en a quelques milliers) : borne contre un fichier hostile.
pub const MAX_PAQUETS: usize = 1 << 20;

/// Paquet : (bx, by), en blocs de [`PACK_SIDE`](crate::tile::PACK_SIDE) tiles.
pub type Bloc = (i32, i32);

/// Liste des paquets de chaque département.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Paquets {
    departements: Vec<(String, Vec<Bloc>)>,
    // Bloc → rangs des départements qui l'ont.
    par_bloc: BTreeMap<Bloc, Vec<u16>>,
}

/// Nom de département valide : `D` puis 3 chiffres ou lettres majuscules (`D029`, `D02A`, `D971`).
pub fn nom_valide(nom: &str) -> bool {
    let b = nom.as_bytes();
    b.len() == 4 && b[0] == b'D' && b[1..].iter().all(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
}

impl Paquets {
    /// Trie et dédoublonne ; un nom invalide, ou trop de paquets, est refusé.
    pub fn new(departements: BTreeMap<String, Vec<Bloc>>) -> Result<Paquets> {
        let mut v = Vec::with_capacity(departements.len());
        let mut total = 0usize;
        for (nom, mut blocs) in departements {
            if !nom_valide(&nom) || blocs.is_empty() {
                return Err(Invalid);
            }
            blocs.sort_unstable();
            blocs.dedup();
            total += blocs.len();
            v.push((nom, blocs));
        }
        if total > MAX_PAQUETS || v.len() > usize::from(u16::MAX) {
            return Err(Invalid);
        }
        Ok(Paquets::indexer(v))
    }

    fn indexer(departements: Vec<(String, Vec<Bloc>)>) -> Paquets {
        let mut par_bloc: BTreeMap<Bloc, Vec<u16>> = BTreeMap::new();
        for (k, (_, blocs)) in departements.iter().enumerate() {
            for b in blocs {
                par_bloc.entry(*b).or_default().push(k as u16);
            }
        }
        Paquets { departements, par_bloc }
    }

    /// Départements et leurs paquets, dans l'ordre.
    pub fn departements(&self) -> &[(String, Vec<Bloc>)] {
        &self.departements
    }

    /// Départements qui ont le paquet `bloc`.
    pub fn de(&self, bloc: Bloc) -> impl Iterator<Item = &str> {
        self.par_bloc
            .get(&bloc)
            .into_iter()
            .flatten()
            .filter_map(|&k| self.departements.get(usize::from(k)).map(|(n, _)| n.as_str()))
    }

    /// Nombre total de paquets.
    pub fn len(&self) -> usize {
        self.departements.iter().map(|(_, b)| b.len()).sum()
    }

    /// Aucun paquet.
    pub fn is_empty(&self) -> bool {
        self.departements.is_empty()
    }

    /// Corps non compressé, dans sa seule écriture.
    pub fn encode_body(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.varint(self.departements.len() as u64);
        for (nom, blocs) in &self.departements {
            w.string(nom);
            w.varint(blocs.len() as u64 - 1);
            for &(bx, by) in blocs {
                w.svarint(bx.into());
                w.svarint(by.into());
            }
        }
        w.buf
    }

    /// Lit un corps ; refuse tout ce que [`encode_body`](Self::encode_body) n'écrirait pas.
    pub fn decode_body(b: &[u8]) -> Result<Paquets> {
        let mut r = Reader::new(b);
        let n = r.count()?;
        if n > usize::from(u16::MAX) {
            return Err(Invalid);
        }
        let mut v: Vec<(String, Vec<Bloc>)> = Vec::with_capacity(n);
        let mut total = 0usize;
        for _ in 0..n {
            let nom = r.string()?;
            if !nom_valide(&nom) || v.last().is_some_and(|(p, _)| *p >= nom) {
                return Err(Invalid);
            }
            let m = usize::try_from(r.varint()?).map_err(|_| Invalid)?.checked_add(1).ok_or(Invalid)?;
            // Deux octets au moins par paquet.
            total = total.saturating_add(m);
            if total > MAX_PAQUETS || m > r.remaining() / 2 {
                return Err(Invalid);
            }
            let mut blocs: Vec<Bloc> = Vec::with_capacity(m);
            for _ in 0..m {
                let bx = i32::try_from(r.svarint()?).map_err(|_| Invalid)?;
                let by = i32::try_from(r.svarint()?).map_err(|_| Invalid)?;
                if blocs.last().is_some_and(|&p| p >= (bx, by)) {
                    return Err(Invalid);
                }
                blocs.push((bx, by));
            }
            v.push((nom, blocs));
        }
        r.finish()?;
        Ok(Paquets::indexer(v))
    }

    /// Fichier complet ; `compress` est le compresseur zstd de l'appelant.
    pub fn encode(&self, compress: impl FnOnce(&[u8]) -> Vec<u8>) -> Vec<u8> {
        fichier::envelopper(MAGIC, VERSION, &self.encode_body(), compress)
    }

    /// Lit un fichier complet : signature, version, empreinte, corps.
    pub fn decode(b: &[u8]) -> Result<Paquets> {
        Paquets::decode_body(&fichier::ouvrir(MAGIC, VERSION, b)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exemple() -> Paquets {
        let mut d = BTreeMap::new();
        d.insert("D029".to_string(), vec![(9, 427), (8, 427), (9, 428), (9, 427)]);
        d.insert("D022".to_string(), vec![(9, 428), (-1, -3)]);
        d.insert("D02A".to_string(), vec![(i32::MAX, i32::MIN)]);
        Paquets::new(d).unwrap()
    }

    #[test]
    fn aller_retour() {
        let p = exemple();
        assert_eq!(p.len(), 6);
        assert_eq!(p.de((9, 428)).collect::<Vec<_>>(), ["D022", "D029"]);
        assert_eq!(p.de((8, 427)).collect::<Vec<_>>(), ["D029"]);
        assert_eq!(p.de((0, 0)).count(), 0);
        let c = p.encode_body();
        assert_eq!(Paquets::decode_body(&c), Ok(p.clone()));
        let f = p.encode(fichier::brut);
        assert_eq!(Paquets::decode(&f), Ok(p));
    }

    #[test]
    fn une_seule_ecriture() {
        let mut d = BTreeMap::new();
        d.insert("D29".to_string(), vec![(0, 0)]);
        assert_eq!(Paquets::new(d), Err(Invalid));
        let mut d = BTreeMap::new();
        d.insert("D029".to_string(), vec![]);
        assert_eq!(Paquets::new(d), Err(Invalid));
        // Paquets dans le désordre : refusés.
        let mut w = Writer::default();
        w.varint(1);
        w.string("D029");
        w.varint(1);
        for v in [1, 0, 0, 0] {
            w.svarint(v);
        }
        assert_eq!(Paquets::decode_body(&w.buf), Err(Invalid));
        // Départements dans le désordre : refusés.
        let mut w = Writer::default();
        w.varint(2);
        for n in ["D029", "D022"] {
            w.string(n);
            w.varint(0);
            w.svarint(0);
            w.svarint(0);
        }
        assert_eq!(Paquets::decode_body(&w.buf), Err(Invalid));
        let mut c = exemple().encode_body();
        c.push(0);
        assert_eq!(Paquets::decode_body(&c), Err(Invalid));
    }
}
