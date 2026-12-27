//! Monuments (B-02, E-01) : un modèle fidèle à la place des bâtiments que le client bâtirait lui-même. Affichage seul :
//! l'emprise, la porte, la capacité et la barre de vie restent celles des bâtiments de la BD TOPO qu'il habille.
//!
//! Un bâtiment habillé qui s'effondre laisse ses gravats, comme les autres ; le monument tombe avec le premier de sa
//! liste, le principal.

use crate::asset::modele_valide;
use crate::codec::{Invalid, Reader, Result, Writer};
use crate::geo::ZONES;
use crate::identifiant::identifiant_valide;

/// Bâtiments qu'un monument habille au plus.
pub const BATIMENTS_MAX: usize = 255;
/// Plus haute altitude (cm), et plus basse sous le niveau de la mer.
const ALTITUDE_MAX: u32 = 1_000_000;

/// Un monument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Monument {
    /// Identifiant (nom du fichier du mod).
    pub id: String,
    /// Nom de son modèle, au format des véhicules : origine au sol, +X devant, +Y à gauche.
    pub modele: String,
    /// Bâtiments de la BD TOPO qu'il habille : on ne les dessine pas. Le principal, avec qui il tombe, puis les autres,
    /// croissants.
    pub batiments: Vec<u64>,
    /// Zone de projection de sa position (voir [`ZONES`]).
    pub zone: u8,
    /// Où est l'origine du modèle : x, y dans la projection de la zone, altitude (cm).
    pub position: [i32; 3],
    /// Où regarde son devant : dixièmes de degré, 0 au nord de la projection, dans le sens horaire.
    pub cap: u16,
    /// Il se voit jusqu'à l'horizon ; sinon, aussi loin que les autres bâtiments.
    pub loin: bool,
}

impl Monument {
    /// Le bâtiment avec qui il tombe.
    pub fn principal(&self) -> Option<u64> {
        self.batiments.first().copied()
    }

    /// Bornes de chaque champ.
    pub fn valide(&self) -> bool {
        identifiant_valide(&self.id)
            && modele_valide(&self.modele)
            && (1..=BATIMENTS_MAX).contains(&self.batiments.len())
            && self.batiments[1..].windows(2).all(|w| w[0] < w[1])
            && usize::from(self.zone) < ZONES.len()
            && self.position[2].unsigned_abs() <= ALTITUDE_MAX
            && self.cap < 3600
    }
}

/// Écrit les monuments.
pub(super) fn ecrire(v: &[Monument], w: &mut Writer) {
    w.varint(v.len() as u64);
    for m in v {
        w.string(&m.id);
        w.string(&m.modele);
        w.varint(m.batiments.len() as u64);
        for b in &m.batiments {
            w.varint(*b);
        }
        w.u8(m.zone);
        for x in m.position {
            w.svarint(i64::from(x));
        }
        w.u16(m.cap);
        w.u8(m.loin.into());
    }
}

/// Lit les monuments : triés par identifiant, un bâtiment dans un seul.
pub(super) fn lire(r: &mut Reader<'_>) -> Result<Vec<Monument>> {
    let mut v: Vec<Monument> = Vec::new();
    for _ in 0..r.count()? {
        let (id, modele) = (r.string()?, r.string()?);
        let mut batiments = Vec::new();
        for _ in 0..r.count()? {
            batiments.push(r.varint()?);
        }
        let zone = r.u8()?;
        let mut position = [0; 3];
        for x in &mut position {
            *x = r.svarint().and_then(|x| i32::try_from(x).map_err(|_| Invalid))?;
        }
        let cap = r.u16()?;
        let loin = match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err(Invalid),
        };
        let m = Monument { id, modele, batiments, zone, position, cap, loin };
        if !m.valide() || v.last().is_some_and(|p| p.id >= m.id) {
            return Err(Invalid);
        }
        v.push(m);
    }
    let mut tous: Vec<u64> = v.iter().flat_map(|m| m.batiments.iter().copied()).collect();
    tous.sort_unstable();
    if tous.windows(2).any(|w| w[0] == w[1]) {
        return Err(Invalid);
    }
    Ok(v)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in crate::affichage) fn monument(id: &str, batiments: &[u64]) -> Monument {
        Monument {
            id: id.into(),
            modele: "tour-eiffel".into(),
            batiments: batiments.to_vec(),
            zone: 0,
            position: [64_823_800, 686_225_600, 3_350],
            cap: 3150,
            loin: true,
        }
    }

    fn relire(v: &[Monument]) -> Result<Vec<Monument>> {
        let mut w = Writer::default();
        ecrire(v, &mut w);
        let mut r = Reader::new(&w.buf);
        let lus = lire(&mut r)?;
        r.finish()?;
        Ok(lus)
    }

    #[test]
    fn aller_retour() {
        let v = [
            Monument { loin: false, position: [-1, 1, -250], ..monument("chambord", &[7]) },
            monument("eiffel", &[5, 2, 8]),
        ];
        assert_eq!(relire(&v).as_deref(), Ok(&v[..]));
        assert_eq!(relire(&[]), Ok(Vec::new()));
    }

    #[test]
    fn refus() {
        let m = || monument("eiffel", &[2, 5]);
        for faux in [
            vec![m(), monument("chambord", &[7])],
            vec![monument("chambord", &[5]), m()],
            vec![monument("eiffel", &[])],
            vec![monument("eiffel", &[5, 5])],
            vec![monument("eiffel", &[5, 8, 2])],
            vec![Monument { modele: "../eiffel".into(), ..m() }],
            vec![Monument { zone: ZONES.len() as u8, ..m() }],
            vec![Monument { position: [0, 0, 1_000_001], ..m() }],
            vec![Monument { cap: 3600, ..m() }],
        ] {
            assert_eq!(relire(&faux), Err(Invalid), "{faux:?}");
        }
    }
}
