//! Installations électriques d'une base (G-04, CONSTRUCTIONS.md, soutien) : ce qui donne du courant à ce qui l'entoure, et ce
//! qui ne sert pas sans courant.

use super::{Contenu, IdRessource, fini, ressource};
use crate::codec::{Invalid, Reader, Result, Writer};

/// Ce qu'une installation électrique bâtie a de plus qu'une autre construction. Une installation qui consomme du courant
/// prend celui de sa région ; région éteinte, celui d'un groupe à portée.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Electrique {
    /// Groupe électrogène : il donne du courant.
    Groupe(GroupeElectrogene),
    /// Éclairage de périmètre : la nuit, on voit comme de jour ce qu'il éclaire.
    Eclairage(Eclairage),
    /// Point de traitement de l'eau : il en fait de l'eau potable.
    Eau(TraitementEau),
}

/// Un groupe électrogène de base : il ne tourne que si une installation à sa portée a besoin de lui.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroupeElectrogene {
    /// Carburant, pris aux dépôts à la portée des matériaux de la construction.
    pub ressource: IdRessource,
    /// Ce qu'il en brûle par heure de marche, plus de 0.
    pub par_heure: f32,
    /// Rayon (m) où il alimente les autres installations, plus de 0.
    pub rayon: f32,
}

/// Un éclairage de périmètre (A-11) : allumé la nuit seulement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eclairage {
    /// Rayon (m) de ce qu'il éclaire, plus de 0.
    pub rayon: f32,
    /// Distance (m) d'où il attire les zombies, comme un bruit.
    pub attirance: f32,
}

/// Un point de traitement de l'eau : il range dans son propre dépôt ce qu'il produit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TraitementEau {
    /// Ce qu'il traite, pris au dépôt là où il n'a pas d'eau douce à portée.
    pub brute: IdRessource,
    /// Ce qu'il en fait, litre pour litre.
    pub potable: IdRessource,
    /// Quantité par heure de marche, plus de 0.
    pub par_heure: f32,
    /// Portée (m) de sa pompe : il se sert lui-même dans l'eau douce qui est à moins de cela.
    pub portee: f32,
    /// Ce que ses cuves gardent de ce qu'il en fait, plus de 0 : pleines, il s'arrête.
    pub cuves: f32,
}

impl Electrique {
    /// Il consomme du courant ; sinon, il en donne.
    pub fn consomme(&self) -> bool {
        !matches!(self, Electrique::Groupe(_))
    }

    pub(super) fn ecrire(&self, w: &mut Writer) {
        match *self {
            Electrique::Groupe(g) => {
                w.u8(1);
                w.u16(g.ressource.0);
                w.f32(g.par_heure);
                w.f32(g.rayon);
            }
            Electrique::Eclairage(e) => {
                w.u8(2);
                w.f32(e.rayon);
                w.f32(e.attirance);
            }
            Electrique::Eau(e) => {
                w.u8(3);
                w.u16(e.brute.0);
                w.u16(e.potable.0);
                w.f32(e.par_heure);
                w.f32(e.portee);
                w.f32(e.cuves);
            }
        }
    }

    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu) -> Result<Electrique> {
        let (x, valide) = match r.u8()? {
            1 => {
                let g = GroupeElectrogene { ressource: ressource(r, c)?, par_heure: fini(r)?, rayon: fini(r)? };
                (Electrique::Groupe(g), g.par_heure > 0.0 && g.rayon > 0.0)
            }
            2 => {
                let e = Eclairage { rayon: fini(r)?, attirance: fini(r)? };
                (Electrique::Eclairage(e), e.rayon > 0.0 && e.attirance >= 0.0)
            }
            3 => {
                let (brute, potable) = (ressource(r, c)?, ressource(r, c)?);
                let e = TraitementEau { brute, potable, par_heure: fini(r)?, portee: fini(r)?, cuves: fini(r)? };
                (Electrique::Eau(e), brute != potable && e.par_heure > 0.0 && e.portee >= 0.0 && e.cuves > 0.0)
            }
            _ => return Err(Invalid),
        };
        if valide { Ok(x) } else { Err(Invalid) }
    }
}
