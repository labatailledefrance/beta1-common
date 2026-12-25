//! Types de lieux (LOCATIONS, règles communes) : qui tient un lieu de la carte, et ce qu'il y faut ; leur
//! encodage dans le catalogue. Un lieu sans type s'utilise sans garnison.

use super::{Catalogue, Contenu, IdRegiment, IdUnite, ecrire_types, fini, lire_types};
use crate::codec::{Invalid, Reader, Result, Writer};
use crate::lieux::{CATEGORIES, Lieu, MAX_NOM};

/// Type de lieu : la garnison sans laquelle les lieux qui en sont ne s'utilisent pas.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeLieu {
    /// Identifiant.
    pub id: String,
    /// Catégorie de ses lieux (indice dans [`CATEGORIES`]).
    pub categorie: u8,
    /// Ses lieux ont l'un de ces morceaux dans leur nom : en minuscules, strictement croissants. Aucun :
    /// tous ceux de la catégorie qu'aucun autre type ne reconnaît.
    pub noms: Vec<String>,
    /// Rayon de l'emprise autour du lieu (m), plus de 0.
    pub rayon: f32,
    /// Garnison : au moins ce nombre de personnes qui comptent ([`Catalogue::garde`]) dans l'emprise.
    pub garnison: u16,
    /// Types d'unités qui comptent, strictement croissants ; aucun : toutes, à pied.
    pub unites: Vec<IdUnite>,
    /// Régiments seuls à le tenir, strictement croissants ; aucun : tous, sauf ceux qui ont leurs propres
    /// lieux (G-06 : la brigade portuaire ne tient que les ports).
    pub regiments: Vec<IdRegiment>,
    /// C'est un camp d'entraînement : on s'y instruit (A-18).
    pub instruction: bool,
}

impl TypeLieu {
    /// Un de ses morceaux de nom est dans `nom`, en minuscules.
    fn reconnait(&self, nom: &str) -> bool {
        self.noms.iter().any(|n| nom.contains(n.as_str()))
    }

    pub(super) fn ecrire(&self, w: &mut Writer, _: &Contenu) {
        w.u8(self.categorie);
        w.varint(self.noms.len() as u64);
        for n in &self.noms {
            w.string(n);
        }
        w.f32(self.rayon);
        w.u16(self.garnison);
        ecrire_types(w, &self.unites);
        w.varint(self.regiments.len() as u64);
        for r in &self.regiments {
            w.u16(r.0);
        }
        w.u8(u8::from(self.instruction));
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; `avant` : les types déjà lus. Deux types d'une
    /// même catégorie ne peuvent pas être tous deux sans nom.
    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu, avant: &[TypeLieu], id: String) -> Result<TypeLieu> {
        let categorie = r.u8()?;
        let mut noms: Vec<String> = Vec::new();
        for _ in 0..r.count()? {
            let n = r.string()?;
            let valide = !n.is_empty() && n.len() <= MAX_NOM && n == n.to_lowercase();
            if !valide || noms.last().is_some_and(|p| *p >= n) {
                return Err(Invalid);
            }
            noms.push(n);
        }
        let (rayon, garnison, unites) = (fini(r)?, r.u16()?, lire_types(r)?);
        let mut regiments: Vec<IdRegiment> = Vec::new();
        for _ in 0..r.count()? {
            let x = IdRegiment(r.u16()?);
            if usize::from(x.0) >= c.regiments.len() || regiments.last().is_some_and(|p| *p >= x) {
                return Err(Invalid);
            }
            regiments.push(x);
        }
        let instruction = match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err(Invalid),
        };
        let a_pied = |u: &IdUnite| c.unites.get(usize::from(u.0)).is_some_and(|t| t.vehicule.is_none());
        let en_double = noms.is_empty() && avant.iter().any(|x| x.categorie == categorie && x.noms.is_empty());
        if usize::from(categorie) >= CATEGORIES.len() || rayon <= 0.0 || !unites.iter().all(a_pied) || en_double {
            return Err(Invalid);
        }
        Ok(TypeLieu { id, categorie, noms, rayon, garnison, unites, regiments, instruction })
    }
}

impl Catalogue {
    /// Types de lieux.
    pub fn lieux(&self) -> &[TypeLieu] {
        &self.contenu.lieux
    }

    /// Type d'un lieu, d'après sa catégorie et son nom : le même au serveur et au client. De plusieurs qui le
    /// reconnaissent, celui de la garnison la plus forte (une base navale est aussi un port).
    pub fn type_lieu(&self, l: &Lieu) -> Option<&TypeLieu> {
        let nom = l.nom.to_lowercase();
        let ici = || self.contenu.lieux.iter().filter(|t| t.categorie == l.categorie);
        // Le premier par identifiant, à garnisons égales.
        let nommes = ici().filter(|t| t.reconnait(&nom)).min_by_key(|t| std::cmp::Reverse(t.garnison));
        nommes.or_else(|| ici().find(|t| t.noms.is_empty()))
    }

    /// Une unité de ce type et de ce régiment compte dans la garnison d'un lieu de type `t`.
    pub fn garde(&self, t: &TypeLieu, genre: IdUnite, regiment: Option<IdRegiment>) -> bool {
        let du_regiment = match regiment {
            _ if t.regiments.is_empty() => !regiment.is_some_and(|r| self.specialise(r)),
            Some(r) => t.regiments.binary_search(&r).is_ok(),
            None => false,
        };
        let du_type = t.unites.is_empty() || t.unites.binary_search(&genre).is_ok();
        du_regiment && du_type && self.unite(genre).is_some_and(|u| u.vehicule.is_none())
    }

    /// Le régiment `r` a ses propres lieux : il ne compte dans aucun autre.
    fn specialise(&self, r: IdRegiment) -> bool {
        self.contenu.lieux.iter().any(|t| t.regiments.binary_search(&r).is_ok())
    }
}
