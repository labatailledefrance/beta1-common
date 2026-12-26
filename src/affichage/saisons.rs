//! Saisons des arbres à feuilles caduques (A-11, B-04) : quand leur feuillage prend sa couleur d'automne, tombe, puis
//! repousse. Affichage seul : un arbre nu cache et brûle comme avant.
//!
//! Les jours se comptent dans une année ordinaire, de 0 (1er janvier) à 364. Un arbre sans saison garde ses feuilles.

use super::Teinte;
use crate::codec::{Invalid, Reader, Result, Writer};

/// Le 1er août, tous les arbres sont en feuilles : la repousse finit avant, l'automne commence après.
pub const ETE: u16 = 212;
/// Jours d'une année ordinaire.
pub const JOURS: u16 = 365;
/// Longueur du nom d'un arbre au plus.
const ARBRE_MAX: usize = 64;

/// L'année du feuillage d'un arbre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saison {
    /// Nom du modèle de l'arbre (`blender/arbres.py` de beta1-assets).
    pub arbre: String,
    /// Ses premières feuilles prennent leur couleur d'automne.
    pub couleur: u16,
    /// Elles commencent à tomber.
    pub chute: u16,
    /// Il est nu.
    pub nu: u16,
    /// Ses bourgeons s'ouvrent.
    pub bourgeons: u16,
    /// Il est en feuilles.
    pub feuilles: u16,
    /// Couleur d'automne (sRGB) d'une feuille moyenne.
    pub teinte: Teinte,
}

/// Nom de modèle d'arbre : minuscules ASCII, chiffres, tirets et tirets bas.
pub fn arbre_valide(nom: &str) -> bool {
    (1..=ARBRE_MAX).contains(&nom.len())
        && nom.bytes().all(|o| o.is_ascii_lowercase() || o.is_ascii_digit() || matches!(o, b'-' | b'_'))
}

impl Saison {
    /// Ses jours se suivent, de part et d'autre de l'[`ETE`].
    pub fn valide(&self) -> bool {
        arbre_valide(&self.arbre)
            && self.bourgeons < self.feuilles
            && self.feuilles <= ETE
            && ETE <= self.couleur
            && self.couleur < self.chute
            && self.chute < self.nu
            && self.nu < JOURS
    }
}

/// Écrit les saisons.
pub(super) fn ecrire(v: &[Saison], w: &mut Writer) {
    w.varint(v.len() as u64);
    for s in v {
        w.string(&s.arbre);
        for j in [s.couleur, s.chute, s.nu, s.bourgeons, s.feuilles] {
            w.u16(j);
        }
        w.bytes(&s.teinte);
    }
}

/// Lit les saisons : triées par arbre, sans doublon.
pub(super) fn lire(r: &mut Reader<'_>) -> Result<Vec<Saison>> {
    let mut v: Vec<Saison> = Vec::new();
    for _ in 0..r.count()? {
        let arbre = r.string()?;
        let (couleur, chute, nu) = (r.u16()?, r.u16()?, r.u16()?);
        let (bourgeons, feuilles) = (r.u16()?, r.u16()?);
        let s = Saison { arbre, couleur, chute, nu, bourgeons, feuilles, teinte: r.bytes::<3>()? };
        if !s.valide() || v.last().is_some_and(|p| p.arbre >= s.arbre) {
            return Err(Invalid);
        }
        v.push(s);
    }
    Ok(v)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in crate::affichage) fn saison(arbre: &str) -> Saison {
        Saison {
            arbre: arbre.into(),
            couleur: 282,
            chute: 308,
            nu: 343,
            bourgeons: 104,
            feuilles: 129,
            teinte: [149, 101, 48],
        }
    }

    fn relire(v: &[Saison]) -> Result<Vec<Saison>> {
        let mut w = Writer::default();
        ecrire(v, &mut w);
        let mut r = Reader::new(&w.buf);
        let lues = lire(&mut r)?;
        r.finish()?;
        Ok(lues)
    }

    #[test]
    fn aller_retour() {
        let v = [saison("chene"), saison("pin_maritime")];
        assert_eq!(relire(&v).as_deref(), Ok(&v[..]));
    }

    #[test]
    fn refus() {
        for faux in [
            vec![saison("hetre"), saison("chene")],
            vec![saison("chene"), saison("chene")],
            vec![saison("")],
            vec![saison("../chene")],
            vec![Saison { couleur: ETE - 1, ..saison("chene") }],
            vec![Saison { feuilles: ETE + 1, ..saison("chene") }],
            vec![Saison { chute: 282, ..saison("chene") }],
            vec![Saison { nu: JOURS, ..saison("chene") }],
            vec![Saison { bourgeons: 129, ..saison("chene") }],
        ] {
            assert_eq!(relire(&faux), Err(Invalid), "{faux:?}");
        }
    }
}
