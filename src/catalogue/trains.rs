//! Trains (UNITS.md, véhicules lourds) : du matériel électrique trouvé en gare, qui ne se recompose pas.

use super::*;
use crate::asset::modele_valide;

/// Indice d'un type de train dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdTrain(pub u16);

/// Voitures d'un train au plus.
pub const MAX_VOITURES: usize = 32;

/// Longueur d'une voiture au plus (m).
pub const LONGUEUR_VOITURE_MAX: f32 = 40.0;

/// Une voiture d'un train, locomotive comprise.
#[derive(Debug, Clone, PartialEq)]
pub struct Voiture {
    /// Son modèle 3D : le nom sous lequel les assets le servent.
    pub modele: String,
    /// Longueur entre ses deux attelages (m), dans ]0, [`LONGUEUR_VOITURE_MAX`]].
    pub longueur: f32,
}

/// Type de train compilé (D-03) : il roule d'une gare à l'autre, sur les seules voies ferrées, tant que les régions
/// qu'il traverse ont du courant ; ni carburant, ni arme.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeTrain {
    /// Identifiant.
    pub id: String,
    /// Vitesse (m/s).
    pub vitesse: f32,
    /// Accélération et freinage (m/s²).
    pub acceleration: f32,
    /// Ses voitures, de la tête à la queue, de 1 à [`MAX_VOITURES`].
    pub voitures: Vec<Voiture>,
    /// Personnes à bord au plus, conducteur compris : au moins une.
    pub passagers: u16,
    /// Véhicules à bord au plus, sur ses wagons plats.
    pub vehicules: u16,
    /// Fret au plus (kg) ; 0 : aucun.
    pub charge: f32,
    /// Portée du bruit de sa marche (m) : les zombies qui l'entendent y vont.
    pub portee_bruit: f32,
    /// Part des gares où il y en a un au départ, dans [0, 1] ; celles de tous les types font 1 au plus.
    pub part_des_gares: f32,
    /// Surpression de crête (psi) qui l'immobilise, puis le détruit (G-05).
    pub seuils: [f32; 2],
}

impl TypeTrain {
    /// Longueur (m).
    pub fn longueur(&self) -> f32 {
        self.voitures.iter().map(|v| v.longueur).sum()
    }

    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.u8(self.voitures.len() as u8);
        for v in &self.voitures {
            w.string(&v.modele);
            w.f32(v.longueur);
        }
        w.u16(self.passagers);
        w.u16(self.vehicules);
        for v in [self.vitesse, self.acceleration, self.charge, self.portee_bruit, self.part_des_gares] {
            w.f32(v);
        }
        self.seuils.iter().for_each(|s| w.f32(*s));
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; `avant` : les types déjà lus.
    pub(super) fn lire(r: &mut Reader<'_>, avant: &[TypeTrain], id: String) -> Result<TypeTrain> {
        let n = usize::from(r.u8()?);
        let mut voitures = Vec::with_capacity(n.min(MAX_VOITURES));
        for _ in 0..n {
            voitures.push(Voiture { modele: r.string()?, longueur: fini(r)? });
        }
        let (passagers, vehicules) = (r.u16()?, r.u16()?);
        let t = TypeTrain {
            id,
            voitures,
            passagers,
            vehicules,
            vitesse: fini(r)?,
            acceleration: fini(r)?,
            charge: fini(r)?,
            portee_bruit: fini(r)?,
            part_des_gares: fini(r)?,
            seuils: [fini(r)?, fini(r)?],
        };
        let voiture = |v: &Voiture| modele_valide(&v.modele) && v.longueur > 0.0 && v.longueur <= LONGUEUR_VOITURE_MAX;
        let parts: f32 = avant.iter().map(|x| x.part_des_gares).sum();
        let valide = (1..=MAX_VOITURES).contains(&t.voitures.len())
            && t.voitures.iter().all(voiture)
            && t.passagers >= 1
            && t.vitesse > 0.0
            && t.acceleration > 0.0
            && t.charge >= 0.0
            && t.portee_bruit >= 0.0
            && t.part_des_gares >= 0.0
            && parts + t.part_des_gares <= 1.0
            && t.seuils[0] > 0.0
            && t.seuils[0] < t.seuils[1];
        if valide { Ok(t) } else { Err(Invalid) }
    }
}
