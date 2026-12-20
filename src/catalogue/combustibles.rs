//! Combustibles du catalogue (SYSTEMES, feu ; A-06, G-05) : comment brûle chaque classe de
//! végétation ; leur encodage dans le catalogue envoyé au handshake.

use super::fini;
use crate::codec::{Invalid, Reader, Result, Writer};
use crate::tile::codes::VEGETATION;

/// Combustible compilé : comment brûle une classe de végétation de l'occupation du sol. Mètres,
/// secondes.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeCombustible {
    /// Identifiant.
    pub id: String,
    /// Classe de végétation de l'occupation (1 à 10, [`VEGETATION`]), une par combustible.
    pub vegetation: u8,
    /// Vitesse de propagation sans vent, végétation sèche (m/s).
    pub vitesse: f32,
    /// Durée de combustion d'une case (s).
    pub duree: f32,
    /// Effet du vent (par m/s) : la vitesse est multipliée par exp(facteur × vent dans le sens du feu).
    pub facteur_vent: f32,
    /// Humidité de l'air (%) à partir de laquelle le feu ne se propage plus.
    pub humidite_extinction: f32,
    /// Seuil médian d'allumage par l'éclair d'une explosion nucléaire (cal/cm²), à 100 et à
    /// 300 kt, air sec (G-05) ; interpolé en log entre les deux.
    pub seuils_allumage: [f32; 2],
}

/// Écrit un combustible (après son identifiant, écrit par l'appelant).
pub(super) fn ecrire(w: &mut Writer, x: &TypeCombustible) {
    w.u8(x.vegetation);
    for v in [x.vitesse, x.duree, x.facteur_vent, x.humidite_extinction] {
        w.f32(v);
    }
    w.f32(x.seuils_allumage[0]);
    w.f32(x.seuils_allumage[1]);
}

/// Lit un combustible d'identifiant `id` ; `avant` : ceux déjà lus (une classe de végétation
/// chacun).
pub(super) fn lire(r: &mut Reader<'_>, avant: &[TypeCombustible], id: String) -> Result<TypeCombustible> {
    let vegetation = r.u8()?;
    let (vitesse, duree, facteur_vent, humidite_extinction) = (fini(r)?, fini(r)?, fini(r)?, fini(r)?);
    let seuils_allumage = [fini(r)?, fini(r)?];
    let valide = (1..VEGETATION.len() as u8).contains(&vegetation)
        && seuils_allumage.iter().all(|&x| x > 0.0)
        && !avant.iter().any(|x| x.vegetation == vegetation)
        && vitesse > 0.0
        && duree > 0.0
        && facteur_vent >= 0.0
        && (0.0..=100.0).contains(&humidite_extinction);
    if !valide {
        return Err(Invalid);
    }
    Ok(TypeCombustible { id, vegetation, vitesse, duree, facteur_vent, humidite_extinction, seuils_allumage })
}
