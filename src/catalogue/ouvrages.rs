//! Ouvrages d'art du réseau routier (B-02, B-05) : ce que le souffle d'une explosion fait à un
//! pont. Un pont du jeu (une traversée) prend le type de sa charge limite : celui dont la charge
//! est la plus grande sans la dépasser.

use super::fini;
use crate::codec::{Invalid, Reader, Result, Writer};

/// Type d'ouvrage d'art : passerelle, pont, grand pont…
#[derive(Debug, Clone, PartialEq)]
pub struct TypeOuvrage {
    /// Identifiant.
    pub id: String,
    /// Charge limite (t) à partir de laquelle un pont est de ce type ; deux types n'ont jamais
    /// la même.
    pub charge: f32,
    /// Surpressions de crête (psi) qui l'endommagent (la moitié de sa barre de vie), puis le
    /// détruisent.
    pub seuils: [f32; 2],
}

/// Écrit un type d'ouvrage (après son identifiant, écrit par l'appelant).
pub(super) fn ecrire(w: &mut Writer, o: &TypeOuvrage) {
    for v in [o.charge, o.seuils[0], o.seuils[1]] {
        w.f32(v);
    }
}

/// Lit un type d'ouvrage d'identifiant `id` ; `avant` : ceux déjà lus.
pub(super) fn lire(r: &mut Reader<'_>, avant: &[TypeOuvrage], id: String) -> Result<TypeOuvrage> {
    let (charge, s1, s2) = (fini(r)?, fini(r)?, fini(r)?);
    if charge < 0.0 || s1 <= 0.0 || s2 < s1 || avant.iter().any(|o| o.charge == charge) {
        return Err(Invalid);
    }
    Ok(TypeOuvrage { id, charge, seuils: [s1, s2] })
}

/// Type d'un pont de charge limite `charge` (t) : la plus grande charge de type qui ne la
/// dépasse pas ; aucun si elle est sous toutes.
pub fn type_de(ouvrages: &[TypeOuvrage], charge: f32) -> Option<&TypeOuvrage> {
    ouvrages.iter().filter(|o| o.charge <= charge).max_by(|a, b| a.charge.total_cmp(&b.charge))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_selon_la_charge() {
        let o = |id: &str, charge| TypeOuvrage { id: id.into(), charge, seuils: [1.0, 2.0] };
        let v = [o("grand-pont", 80.0), o("passerelle", 0.0), o("pont", 12.0)];
        assert_eq!(type_de(&v, 4.0).unwrap().id, "passerelle");
        assert_eq!(type_de(&v, 12.0).unwrap().id, "pont");
        assert_eq!(type_de(&v, 44.0).unwrap().id, "pont");
        assert_eq!(type_de(&v, 120.0).unwrap().id, "grand-pont");
        assert!(type_de(&v[..1], 4.0).is_none());
    }
}
