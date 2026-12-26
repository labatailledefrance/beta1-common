//! Signes de la carte (C-06) : celui qu'un type porte dans son cadre, quand ce que le catalogue dit de lui (à pied, à
//! roues, à chenilles, voilure fixe ou tournante) n'y suffit pas.

use super::GenreModele;
use crate::codec::{Invalid, Reader, Result, Writer};
use crate::identifiant::identifiant_valide;

/// Signe particulier d'un type d'unité ou d'aéronef.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Signe {
    /// Un chef d'infanterie.
    Chef = 0,
    /// Un fantassin qui sert une arme collective.
    Mitrailleur = 1,
    /// Un aéronef sans personne à bord.
    Drone = 2,
}

impl Signe {
    /// Tous, dans l'ordre de leur code.
    pub const TOUS: [Signe; 3] = [Signe::Chef, Signe::Mitrailleur, Signe::Drone];

    /// Un type de ce genre peut porter ce signe.
    pub fn convient(self, genre: GenreModele) -> bool {
        match self {
            Signe::Chef | Signe::Mitrailleur => genre == GenreModele::Unite,
            Signe::Drone => genre == GenreModele::Aeronef,
        }
    }
}

/// Le signe d'un type du catalogue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SigneDeType {
    /// Unité ou aéronef.
    pub genre: GenreModele,
    /// Identifiant du type au catalogue.
    pub id: String,
    /// Son signe.
    pub signe: Signe,
}

/// Écrit les signes.
pub(super) fn ecrire(v: &[SigneDeType], w: &mut Writer) {
    w.varint(v.len() as u64);
    for s in v {
        w.u8(s.genre as u8);
        w.string(&s.id);
        w.u8(s.signe as u8);
    }
}

/// Lit les signes : triés par genre et identifiant, sans doublon.
pub(super) fn lire(r: &mut Reader<'_>) -> Result<Vec<SigneDeType>> {
    let mut v: Vec<SigneDeType> = Vec::new();
    for _ in 0..r.count()? {
        let genre = match r.u8()? {
            0 => GenreModele::Unite,
            1 => GenreModele::Aeronef,
            _ => return Err(Invalid),
        };
        let id = r.string()?;
        let signe = *Signe::TOUS.get(usize::from(r.u8()?)).ok_or(Invalid)?;
        let apres = v.last().is_none_or(|p| (p.genre, p.id.as_str()) < (genre, id.as_str()));
        if !apres || !identifiant_valide(&id) || !signe.convient(genre) {
            return Err(Invalid);
        }
        v.push(SigneDeType { genre, id, signe });
    }
    Ok(v)
}

/// Le signe du type `id`, parmi des signes triés.
pub(super) fn chercher(v: &[SigneDeType], genre: GenreModele, id: &str) -> Option<Signe> {
    v.binary_search_by(|x| (x.genre, x.id.as_str()).cmp(&(genre, id))).ok().map(|k| v[k].signe)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in crate::affichage) fn signe(genre: GenreModele, id: &str, signe: Signe) -> SigneDeType {
        SigneDeType { genre, id: id.into(), signe }
    }

    fn relire(v: &[SigneDeType]) -> Result<Vec<SigneDeType>> {
        let mut w = Writer::default();
        ecrire(v, &mut w);
        let mut r = Reader::new(&w.buf);
        let lus = lire(&mut r)?;
        r.finish()?;
        Ok(lus)
    }

    #[test]
    fn aller_retour_et_refus() {
        use GenreModele::{Aeronef, Navire, Unite};
        for (k, s) in Signe::TOUS.into_iter().enumerate() {
            assert_eq!(s as usize, k);
        }
        let v = [signe(Unite, "chef-de-groupe", Signe::Chef), signe(Aeronef, "spyranger", Signe::Drone)];
        assert_eq!(relire(&v).as_deref(), Ok(&v[..]));
        assert_eq!(chercher(&v, Aeronef, "spyranger"), Some(Signe::Drone));
        assert_eq!(chercher(&v, Unite, "spyranger"), None);
        for faux in [
            vec![v[1].clone(), v[0].clone()],
            vec![v[0].clone(), v[0].clone()],
            vec![signe(Unite, "fusilier", Signe::Drone)],
            vec![signe(Aeronef, "tigre-hap", Signe::Chef)],
            vec![signe(Navire, "fremm", Signe::Drone)],
            vec![signe(Unite, "", Signe::Chef)],
        ] {
            assert_eq!(relire(&faux), Err(Invalid), "{faux:?}");
        }
    }
}
