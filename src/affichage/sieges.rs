//! Où l'on voit ceux qui sont à bord d'un véhicule ouvert ou d'une embarcation (E-01) : une place par personne, dans le
//! repère de son modèle. Le serveur ne connaît que des nombres (équipage, passagers) ; le client assoit un personnage à
//! chaque place occupée.
//!
//! Analogie : le plan de salle d'un théâtre. La billetterie compte les entrées, le plan dit où s'assied chacune.

use super::GenreModele;
use crate::asset::modele_valide;
use crate::codec::{Invalid, Reader, Result, Writer};
use crate::identifiant::identifiant_valide;

/// Postures, dans l'ordre des codes ; les animations des personnages de beta1-assets les suivent : assis les mains sur
/// les cuisses, assis au volant, à califourchon au guidon, debout derrière une arme de bord.
pub const POSTURES: [&str; 4] = ["passager", "volant", "guidon", "servant"];
/// Rang de la posture debout dans [`POSTURES`] : sa place est aux pieds, celle des autres sur l'assise.
pub const SERVANT: u8 = 3;
/// Places au plus d'un type.
pub const PLACES_MAX: usize = 32;
/// Plus grande coordonnée d'une place (cm).
pub const PORTEE_MAX: i16 = 5_000;

/// Une place où l'on voit quelqu'un.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Siege {
    /// Celle d'un passager, prise dans l'ordre ; sinon de l'équipage, toujours à bord (le conducteur d'abord).
    pub passager: bool,
    /// Posture, rang dans [`POSTURES`].
    pub posture: u8,
    /// Vers où elle regarde, en degrés depuis l'avant du modèle, sens horaire (0 à 359).
    pub cap: u16,
    /// Où : sur l'assise, ou aux pieds pour un servant ; cm, repère du modèle (x vers l'avant, y vers la gauche, z vers
    /// le haut).
    pub position: [i16; 3],
    /// Son personnage (`modeles/<nom>.vat`), quand on ne sait pas qui l'occupe.
    pub personnage: String,
}

/// Places visibles d'un type d'unité ou de navire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sieges {
    /// Genre du type : unité ou navire.
    pub genre: GenreModele,
    /// Identifiant du type au catalogue.
    pub id: String,
    /// Ses places, de une à [`PLACES_MAX`].
    pub places: Vec<Siege>,
}

/// Écrit les places de chaque type.
pub(super) fn ecrire(v: &[Sieges], w: &mut Writer) {
    w.varint(v.len() as u64);
    for s in v {
        w.u8(s.genre as u8);
        w.string(&s.id);
        w.varint(s.places.len() as u64);
        for p in &s.places {
            w.u8(u8::from(p.passager));
            w.u8(p.posture);
            w.u16(p.cap);
            for x in p.position {
                w.i16(x);
            }
            w.string(&p.personnage);
        }
    }
}

/// Lit une place.
fn place(r: &mut Reader<'_>) -> Result<Siege> {
    let passager = match r.u8()? {
        0 => false,
        1 => true,
        _ => return Err(Invalid),
    };
    let (posture, cap) = (r.u8()?, r.u16()?);
    let position = [r.i16()?, r.i16()?, r.i16()?];
    let personnage = r.string()?;
    let bornee = position.iter().all(|x| (-PORTEE_MAX..=PORTEE_MAX).contains(x));
    if usize::from(posture) >= POSTURES.len() || cap >= 360 || !bornee || !modele_valide(&personnage) {
        return Err(Invalid);
    }
    Ok(Siege { passager, posture, cap, position, personnage })
}

/// Lit les places de chaque type : triés par genre et identifiant, sans doublon ; l'équipage avant les passagers.
pub(super) fn lire(r: &mut Reader<'_>) -> Result<Vec<Sieges>> {
    let mut v: Vec<Sieges> = Vec::new();
    for _ in 0..r.count()? {
        let genre = match r.u8()? {
            0 => GenreModele::Unite,
            3 => GenreModele::Navire,
            _ => return Err(Invalid),
        };
        let id = r.string()?;
        let apres = v.last().is_none_or(|p| (p.genre, p.id.as_str()) < (genre, id.as_str()));
        let n = r.count()?;
        if !apres || !identifiant_valide(&id) || n == 0 || n > PLACES_MAX {
            return Err(Invalid);
        }
        let places = (0..n).map(|_| place(r)).collect::<Result<Vec<_>>>()?;
        if !places.is_sorted_by_key(|p| p.passager) {
            return Err(Invalid);
        }
        v.push(Sieges { genre, id, places });
    }
    Ok(v)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn siege(passager: bool) -> Siege {
        Siege { passager, posture: 1, cap: 270, position: [-26, 0, 81], personnage: "soldat".into() }
    }

    pub(in crate::affichage) fn sieges(genre: GenreModele, id: &str) -> Sieges {
        Sieges { genre, id: id.into(), places: vec![siege(false), siege(true)] }
    }

    #[test]
    fn tries_bornes_et_equipage_d_abord() {
        let relu = |v: &[Sieges]| {
            let mut w = Writer::default();
            ecrire(v, &mut w);
            let mut r = Reader::new(&w.buf);
            let x = lire(&mut r)?;
            r.finish()?;
            Ok::<_, Invalid>(x)
        };
        let (unite, navire) = (GenreModele::Unite, GenreModele::Navire);
        let bons = [sieges(unite, "quad"), sieges(unite, "vps"), sieges(navire, "canot")];
        assert_eq!(relu(&bons).as_deref(), Ok(&bons[..]));
        let avec = |p: Siege| vec![Sieges { places: vec![p], ..sieges(unite, "quad") }];
        for mauvais in [
            vec![sieges(unite, "vps"), sieges(unite, "quad")],
            vec![sieges(unite, "quad"), sieges(unite, "quad")],
            vec![sieges(GenreModele::Aeronef, "nh90")],
            vec![Sieges { places: Vec::new(), ..sieges(unite, "quad") }],
            vec![Sieges { places: vec![siege(true), siege(false)], ..sieges(unite, "quad") }],
            vec![Sieges { places: vec![siege(true); PLACES_MAX + 1], ..sieges(unite, "quad") }],
            avec(Siege { posture: 4, ..siege(false) }),
            avec(Siege { cap: 360, ..siege(false) }),
            avec(Siege { position: [0, 0, PORTEE_MAX + 1], ..siege(false) }),
            avec(Siege { personnage: "../soldat".into(), ..siege(false) }),
        ] {
            assert_eq!(relu(&mauvais), Err(Invalid), "{mauvais:?}");
        }
    }

    #[test]
    fn le_servant_est_le_dernier_debout() {
        assert_eq!(POSTURES[usize::from(SERVANT)], "servant");
    }
}
