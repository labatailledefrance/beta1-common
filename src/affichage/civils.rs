//! Identité et allure des civils (A-15) : leurs prénoms, leurs noms, leurs modèles.
//!
//! Le nom d'un colon ne se garde nulle part et ne voyage pas : il se retrouve d'après son numéro, le même pour tous les
//! joueurs ([`Civils::identite`]), comme un nom de machine tiré de son adresse. Il ne sert qu'à l'affichage : changer
//! les listes rebaptise les gens, sans remettre le monde à zéro.

use crate::catalogue::identifiant_valide;
use crate::codec::{Invalid, Reader, Result, Writer};
use crate::rng::hash3;

/// Prénoms, ou noms, au plus dans une liste.
pub const NOMS_MAX: usize = 1_024;
/// Lettres au plus d'un nom.
const LETTRES_MAX: usize = 32;
/// Sels des tirages : le sexe, le prénom, le nom.
const SELS: [u64; 3] = [0x7365_7865, 0x7072_656e_6f6d, 0x006e_6f6d];

/// Ce qui fait l'identité d'un civil.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Civils {
    /// Prénoms des femmes, triés, sans doublon, au moins un.
    pub femmes: Vec<String>,
    /// Prénoms des hommes, de même.
    pub hommes: Vec<String>,
    /// Noms de famille, de même.
    pub familles: Vec<String>,
    /// Personnage d'une femme : `modeles/<nom>.vat` de beta1-assets.
    pub modele_femme: String,
    /// Personnage d'un homme.
    pub modele_homme: String,
}

/// Qui est un civil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Identite<'a> {
    /// Une femme ; sinon un homme.
    pub femme: bool,
    /// Son prénom.
    pub prenom: &'a str,
    /// Son nom.
    pub nom: &'a str,
    /// Son personnage.
    pub modele: &'a str,
}

/// Un nom qui s'affiche : des lettres, des traits d'union, des apostrophes et des espaces, ces trois-là jamais au bout.
pub fn nom_valide(n: &str) -> bool {
    let bout = |c: Option<char>| c.is_some_and(char::is_alphabetic);
    n.chars().count() <= LETTRES_MAX
        && bout(n.chars().next())
        && bout(n.chars().next_back())
        && n.chars().all(|c| c.is_alphabetic() || matches!(c, '-' | '\'' | ' '))
}

/// L'un des noms de `liste`, d'après le tirage `h`.
fn un(liste: &[String], h: u64) -> &str {
    liste.get((h % liste.len().max(1) as u64) as usize).map_or("", String::as_str)
}

impl Civils {
    /// Identité du colon `numero`.
    pub fn identite(&self, numero: u32) -> Identite<'_> {
        let tirage = |sel: usize| hash3(u64::from(numero), SELS[sel], 0) >> 16;
        let femme = tirage(0).is_multiple_of(2);
        let (prenoms, modele) =
            if femme { (&self.femmes, &self.modele_femme) } else { (&self.hommes, &self.modele_homme) };
        Identite { femme, prenom: un(prenoms, tirage(1)), nom: un(&self.familles, tirage(2)), modele }
    }

    fn valide(&self) -> bool {
        let liste = |l: &Vec<String>| {
            !l.is_empty() && l.len() <= NOMS_MAX && l.iter().all(|n| nom_valide(n)) && l.windows(2).all(|p| p[0] < p[1])
        };
        [&self.femmes, &self.hommes, &self.familles].into_iter().all(liste)
            && [&self.modele_femme, &self.modele_homme].into_iter().all(|m| identifiant_valide(m))
    }
}

/// Écrit les civils, s'il y en a.
pub(super) fn ecrire(civils: Option<&Civils>, w: &mut Writer) {
    w.u8(u8::from(civils.is_some()));
    let Some(c) = civils else { return };
    for liste in [&c.femmes, &c.hommes, &c.familles] {
        w.varint(liste.len() as u64);
        liste.iter().for_each(|n| w.string(n));
    }
    w.string(&c.modele_femme);
    w.string(&c.modele_homme);
}

/// Lit ce qu'écrit [`ecrire`].
pub(super) fn lire(r: &mut Reader<'_>) -> Result<Option<Civils>> {
    match r.u8()? {
        0 => return Ok(None),
        1 => {}
        _ => return Err(Invalid),
    }
    let mut liste = || -> Result<Vec<String>> {
        let n = r.count()?;
        if n > NOMS_MAX { Err(Invalid) } else { (0..n).map(|_| r.string()).collect() }
    };
    let (femmes, hommes, familles) = (liste()?, liste()?, liste()?);
    let c = Civils { femmes, hommes, familles, modele_femme: r.string()?, modele_homme: r.string()? };
    if c.valide() { Ok(Some(c)) } else { Err(Invalid) }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub fn complet() -> Civils {
        let v = |l: &[&str]| l.iter().map(|x| (*x).to_owned()).collect();
        Civils {
            femmes: v(&["Anaïs", "Marie-Ève"]),
            hommes: v(&["Loïc", "Paul"]),
            familles: v(&["Hoarau", "L'Hostis", "Le Gall"]),
            modele_femme: "colon-femme".to_owned(),
            modele_homme: "colon-homme".to_owned(),
        }
    }

    #[test]
    fn identite_tiree_du_numero() {
        let c = complet();
        let toutes: Vec<_> = (0..400).map(|n| c.identite(n)).collect();
        assert_eq!(c.identite(7), toutes[7]);
        let femmes = toutes.iter().filter(|i| i.femme).count();
        assert!((150..250).contains(&femmes), "{femmes} femmes sur 400");
        for i in &toutes {
            assert_eq!(c.femmes.iter().any(|p| p == i.prenom), i.femme);
            assert_eq!(i.modele, if i.femme { "colon-femme" } else { "colon-homme" });
        }
        assert!(c.familles.iter().all(|f| toutes.iter().any(|i| i.nom == f)));
    }

    #[test]
    fn listes_refusees() {
        let refuse = |c: Civils| {
            let mut w = Writer::default();
            ecrire(Some(&c), &mut w);
            assert_eq!(lire(&mut Reader::new(&w.buf)), Err(Invalid));
        };
        for faux in ["", "-Paul", "Paul ", "Paul2", "a\u{202e}b"] {
            refuse(Civils { hommes: vec![faux.to_owned()], ..complet() });
        }
        refuse(Civils { familles: Vec::new(), ..complet() });
        refuse(Civils { femmes: vec!["Zoé".to_owned(), "Anne".to_owned()], ..complet() });
        refuse(Civils { modele_femme: "../colon".to_owned(), ..complet() });
    }
}
