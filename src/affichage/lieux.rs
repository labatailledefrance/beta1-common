//! Catégories de lieux sur la carte (C-02) : le symbole de chacune, ce qu'on en montre d'emblée, et la place qu'il faut
//! à ses lieux quand on s'éloigne. Un mod en ajoute aux [catégories de la chaîne](crate::lieux::CATEGORIES).
//!
//! De loin, une carte routière ne garde que les grandes villes : ici, un lieu ne se montre que s'il est à [`ecart`]
//! pixels de tout lieu plus important de sa catégorie. Le client dit lequel est le plus important, d'après la garnison de
//! son type et les habitants des environs.
//!
//! [`ecart`]: CategorieLieux::ecart

use std::collections::BTreeSet;

use super::Teinte;
use crate::codec::{Invalid, Reader, Result, Writer};
use crate::identifiant::identifiant_valide;
use crate::lieux::MAX_CATEGORIES;

/// Couleurs pour daltoniens, celles de la palette d'Okabe et Ito, dans l'ordre des codes.
pub const PALETTE: [&str; 8] = ["blanc", "orange", "bleu-ciel", "vert-bleu", "jaune", "bleu", "vermillon", "pourpre"];
/// Formes au centre d'un symbole, dans l'ordre des codes.
pub const FORMES: [&str; 7] = ["rond", "carre", "triangle", "losange", "plus", "sautoir", "hexagone"];

/// Une catégorie de lieux, telle qu'on la montre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategorieLieux {
    /// Identifiant (nom du fichier du mod) : celui d'une catégorie de la chaîne, ou une nouvelle.
    pub id: String,
    /// Son icône : `icones/lieux/<icone>.png` de beta1-assets.
    pub icone: String,
    /// Couleur de son symbole.
    pub couleur: Teinte,
    /// Pour daltoniens : rangs d'une couleur dans [`PALETTE`] et d'une forme dans [`FORMES`]. La paire distingue la
    /// catégorie, jamais la couleur seule (WCAG 1.4.1).
    pub daltonisme: (u8, u8),
    /// Montrée tant que le joueur n'en décide pas autrement.
    pub visible: bool,
    /// Le nom de ses lieux est écrit sur la carte.
    pub nommee: bool,
    /// Pixels entre un de ses lieux et tout autre plus important ; 0 : ils se montrent tous, de loin comme de près.
    pub ecart: u8,
}

/// Écrit les catégories.
pub(super) fn ecrire(v: &[CategorieLieux], w: &mut Writer) {
    w.varint(v.len() as u64);
    for c in v {
        w.string(&c.id);
        w.string(&c.icone);
        w.bytes(&c.couleur);
        for x in [c.daltonisme.0, c.daltonisme.1, u8::from(c.visible), u8::from(c.nommee), c.ecart] {
            w.u8(x);
        }
    }
}

/// Lit les catégories : identifiants strictement croissants, pas deux de la même couleur et de la même forme.
pub(super) fn lire(r: &mut Reader<'_>) -> Result<Vec<CategorieLieux>> {
    let n = r.count()?;
    if n > MAX_CATEGORIES {
        return Err(Invalid);
    }
    let booleen = |r: &mut Reader<'_>| match r.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(Invalid),
    };
    let mut v: Vec<CategorieLieux> = Vec::with_capacity(n);
    let mut symboles = BTreeSet::new();
    for _ in 0..n {
        let (id, icone, couleur) = (r.string()?, r.string()?, r.bytes::<3>()?);
        let daltonisme = (r.u8()?, r.u8()?);
        let c = CategorieLieux {
            id,
            icone,
            couleur,
            daltonisme,
            visible: booleen(r)?,
            nommee: booleen(r)?,
            ecart: r.u8()?,
        };
        let connus = usize::from(daltonisme.0) < PALETTE.len() && usize::from(daltonisme.1) < FORMES.len();
        let apres = v.last().is_none_or(|p| p.id < c.id);
        if !(connus && apres && identifiant_valide(&c.id) && identifiant_valide(&c.icone))
            || !symboles.insert(daltonisme)
        {
            return Err(Invalid);
        }
        v.push(c);
    }
    Ok(v)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in crate::affichage) fn categorie(id: &str, daltonisme: (u8, u8)) -> CategorieLieux {
        CategorieLieux {
            id: id.into(),
            icone: "port".into(),
            couleur: [60, 200, 200],
            daltonisme,
            visible: true,
            nommee: false,
            ecart: 40,
        }
    }

    #[test]
    fn triees_et_distinctes() {
        let relu = |v: &[CategorieLieux]| {
            let mut w = Writer::default();
            ecrire(v, &mut w);
            let mut r = Reader::new(&w.buf);
            let x = lire(&mut r)?;
            r.finish()?;
            Ok::<_, Invalid>(x)
        };
        let bonnes = [categorie("gares", (0, 1)), categorie("musees", (1, 1)), categorie("ports", (0, 2))];
        assert_eq!(relu(&bonnes).as_deref(), Ok(&bonnes[..]));
        for mauvaises in [
            vec![categorie("ports", (0, 1)), categorie("gares", (0, 2))],
            vec![categorie("gares", (0, 1)), categorie("ports", (0, 1))],
            vec![categorie("gares", (8, 0))],
            vec![categorie("gares", (0, 7))],
            vec![categorie("Gares", (0, 0))],
            vec![CategorieLieux { icone: "../port".into(), ..categorie("gares", (0, 0)) }],
        ] {
            assert_eq!(relu(&mauvaises), Err(Invalid), "{mauvaises:?}");
        }
    }
}
