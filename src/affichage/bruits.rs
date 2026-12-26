//! Bruits des objets du jeu (E-02) : le son de chacun, et quand on l'entend. Les fichiers viennent de la publication
//! d'assets (`sons/<son>.wav`) ; un son est commun à tous les mods, son nom n'a pas de préfixe.
//!
//! Rien pour un objet : le client lui donne le bruit de sa famille (fusil, mitrailleuse, canon, rotor, réacteur…).

use crate::codec::{Invalid, Reader, Result, Writer};
use crate::identifiant::identifiant_valide;

/// Quand un objet se fait entendre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Occasion {
    /// Une arme tire.
    Tir = 0,
    /// Une arme tire, loin de l'oreille.
    TirLointain = 1,
    /// Une munition part d'un aéronef.
    Depart = 2,
    /// Une munition arrive : ses dernières secondes de vol.
    Arrivee = 3,
    /// Un véhicule de cette classe d'itinéraire roule.
    Route = 4,
    /// Un aéronef vole.
    Vol = 5,
    /// Un aéronef monte, à pleine puissance.
    Montee = 6,
}

impl Occasion {
    /// Toutes, dans l'ordre de leur code.
    pub const TOUTES: [Occasion; 7] = [
        Occasion::Tir,
        Occasion::TirLointain,
        Occasion::Depart,
        Occasion::Arrivee,
        Occasion::Route,
        Occasion::Vol,
        Occasion::Montee,
    ];
}

/// Le bruit d'un objet du catalogue, à une occasion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bruit {
    /// Quand on l'entend ; dit aussi le genre de l'objet.
    pub occasion: Occasion,
    /// Identifiant de l'objet au catalogue : arme, munition, classe d'itinéraire ou aéronef.
    pub id: String,
    /// Nom du son.
    pub son: String,
}

/// Écrit les bruits.
pub(super) fn ecrire(v: &[Bruit], w: &mut Writer) {
    w.varint(v.len() as u64);
    for b in v {
        w.u8(b.occasion as u8);
        w.string(&b.id);
        w.string(&b.son);
    }
}

/// Lit les bruits : triés par occasion et identifiant, sans doublon.
pub(super) fn lire(r: &mut Reader<'_>) -> Result<Vec<Bruit>> {
    let mut v: Vec<Bruit> = Vec::new();
    for _ in 0..r.count()? {
        let occasion = *Occasion::TOUTES.get(usize::from(r.u8()?)).ok_or(Invalid)?;
        let (id, son) = (r.string()?, r.string()?);
        let apres = v.last().is_none_or(|p| (p.occasion, p.id.as_str()) < (occasion, id.as_str()));
        if !apres || !identifiant_valide(&id) || !identifiant_valide(&son) {
            return Err(Invalid);
        }
        v.push(Bruit { occasion, id, son });
    }
    Ok(v)
}

/// Le son de l'objet `id` à cette occasion, parmi des bruits triés.
pub(super) fn chercher<'a>(v: &'a [Bruit], occasion: Occasion, id: &str) -> Option<&'a str> {
    v.binary_search_by(|x| (x.occasion, x.id.as_str()).cmp(&(occasion, id))).ok().map(|k| v[k].son.as_str())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in crate::affichage) fn bruit(occasion: Occasion, id: &str, son: &str) -> Bruit {
        Bruit { occasion, id: id.into(), son: son.into() }
    }

    fn relire(v: &[Bruit]) -> Result<Vec<Bruit>> {
        let mut w = Writer::default();
        ecrire(v, &mut w);
        let mut r = Reader::new(&w.buf);
        let lus = lire(&mut r)?;
        r.finish()?;
        Ok(lus)
    }

    #[test]
    fn aller_retour_et_recherche() {
        for (k, o) in Occasion::TOUTES.into_iter().enumerate() {
            assert_eq!(o as usize, k);
        }
        let v = [
            bruit(Occasion::Tir, "hk416f", "tir-hk416f"),
            bruit(Occasion::TirLointain, "hk416f", "tir-hk416f-lointain"),
            bruit(Occasion::Vol, "a400m", "turbopropulseur"),
        ];
        assert_eq!(relire(&v).as_deref(), Ok(&v[..]));
        assert_eq!(chercher(&v, Occasion::TirLointain, "hk416f"), Some("tir-hk416f-lointain"));
        assert_eq!(chercher(&v, Occasion::Montee, "a400m"), None);
    }

    #[test]
    fn refus() {
        let (a, b) = (bruit(Occasion::Tir, "a", "x"), bruit(Occasion::Tir, "b", "x"));
        for faux in [
            vec![b.clone(), a.clone()],
            vec![a.clone(), a.clone()],
            vec![bruit(Occasion::Depart, "a", "x"), b],
            vec![bruit(Occasion::Tir, "a", "../x")],
            vec![bruit(Occasion::Tir, "a", "mod:x")],
            vec![bruit(Occasion::Tir, "", "x")],
        ] {
            assert_eq!(relire(&faux), Err(Invalid), "{faux:?}");
        }
        let mut w = Writer::default();
        ecrire(&[a], &mut w);
        w.buf[1] = Occasion::TOUTES.len() as u8;
        assert_eq!(lire(&mut Reader::new(&w.buf)), Err(Invalid), "occasion inconnue");
    }
}
