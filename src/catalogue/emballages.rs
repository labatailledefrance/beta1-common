//! Emballages du catalogue (A-09, D-05) : ce qui tient dans une caisse et sur une palette, et
//! ce qu'y gagne la manutention. Une caisse ou une palette ne porte qu'une ressource : un stock
//! emballé reste un compteur, dont le nombre de colis se déduit ici, au serveur comme au client.

use super::{Contenu, IdRessource, TypeRessource, UniteCompte, fini, ressource};
use crate::codec::{Invalid, Reader, Result, Writer};

/// Forme d'un colis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Colis {
    /// Caisse : maniée à la main, comprise dans l'objet emballé.
    Caisse = 0,
    /// Palette : maniée au hayon ; il faut la déballer pour distribuer ce qu'elle porte.
    Palette = 1,
}

impl Colis {
    /// Toutes, dans l'ordre de leur code.
    pub const TOUTES: [Colis; 2] = [Colis::Caisse, Colis::Palette];
}

/// Un genre de colis. Kilogrammes, litres, secondes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeEmballage {
    /// Masse au plus d'un colis (kg).
    pub masse: f32,
    /// Volume au plus d'un colis (L).
    pub volume: f32,
    /// Contenant vide pris par colis à l'emballage et rendu au déballage ; `None` : aucun.
    pub contenant: Option<IdRessource>,
    /// Le chargement et le déchargement vont tant de fois plus vite qu'en vrac (au moins 1).
    pub rapidite: f32,
    /// Débit de l'emballage et du déballage (kg/s).
    pub debit: f32,
}

impl TypeEmballage {
    /// Quantité de `t` par colis ; 0 : elle n'y tient pas.
    pub fn par_colis(&self, t: &TypeRessource) -> f32 {
        if t.masse > self.masse || t.volume > self.volume {
            return 0.0;
        }
        let par = |place: f32, unite: f32| if unite > 0.0 { place / unite } else { f32::MAX };
        let q = par(self.masse, t.masse).min(par(self.volume, t.volume));
        if t.unite == UniteCompte::Piece { q.floor() } else { q }
    }

    /// Colis qu'il faut pour `quantite` de `t`, le dernier entamé compris.
    pub fn colis(&self, t: &TypeRessource, quantite: f32) -> u32 {
        let par = self.par_colis(t);
        // Un millième de colis : un reste d'arrondi n'en fait pas un de plus.
        if par > 0.0 && quantite > 0.0 { (quantite / par - 1e-3).ceil().max(1.0) as u32 } else { 0 }
    }
}

/// Emballages du jeu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Emballages {
    /// Caisse.
    pub caisse: TypeEmballage,
    /// Palette.
    pub palette: TypeEmballage,
}

impl Emballages {
    /// Le genre de colis demandé.
    pub fn de(&self, colis: Colis) -> &TypeEmballage {
        match colis {
            Colis::Caisse => &self.caisse,
            Colis::Palette => &self.palette,
        }
    }

    pub(super) fn ecrire(&self, w: &mut Writer) {
        for x in [self.caisse, self.palette] {
            for v in [x.masse, x.volume, x.rapidite, x.debit] {
                w.f32(v);
            }
            match x.contenant {
                None => w.u8(0),
                Some(r) => {
                    w.u8(1);
                    w.u16(r.0);
                }
            }
        }
    }

    /// Lit les emballages ; les contenants sont des ressources déjà lues.
    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu) -> Result<Emballages> {
        let mut un = || -> Result<TypeEmballage> {
            let (masse, volume, rapidite, debit) = (fini(r)?, fini(r)?, fini(r)?, fini(r)?);
            let contenant = match r.u8()? {
                0 => None,
                1 => Some(ressource(r, c)?),
                _ => return Err(Invalid),
            };
            if masse <= 0.0 || volume <= 0.0 || rapidite < 1.0 || debit <= 0.0 {
                return Err(Invalid);
            }
            Ok(TypeEmballage { masse, volume, contenant, rapidite, debit })
        };
        Ok(Emballages { caisse: un()?, palette: un()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_ressource(unite: UniteCompte, masse: f32, volume: f32) -> TypeRessource {
        TypeRessource { id: "x".into(), unite, masse, volume }
    }

    #[test]
    fn colis_d_une_quantite() {
        let p = TypeEmballage { masse: 1000.0, volume: 1500.0, contenant: None, rapidite: 5.0, debit: 10.0 };
        // La masse limite l'obus de 45 kg : 22 par palette, jamais 22,2.
        let obus = type_ressource(UniteCompte::Piece, 45.0, 30.0);
        assert_eq!(p.par_colis(&obus), 22.0);
        assert_eq!([0.0, 1.0, 22.0, 23.0, 44.0].map(|q| p.colis(&obus, q)), [0, 1, 1, 2, 2]);
        // Le volume limite la ration de 3 L.
        assert_eq!(p.par_colis(&type_ressource(UniteCompte::Piece, 1.5, 3.0)), 500.0);
        // Un liquide se partage.
        assert_eq!(p.par_colis(&type_ressource(UniteCompte::Litre, 0.8, 1.0)), 1250.0);
        // Trop lourd pour la palette : il voyage en vrac.
        let mur = type_ressource(UniteCompte::Piece, 3500.0, 1500.0);
        assert_eq!((p.par_colis(&mur), p.colis(&mur, 3.0)), (0.0, 0));
    }
}
