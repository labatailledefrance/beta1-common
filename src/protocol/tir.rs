//! Consigne de tir (D-02) : ce qu'une unité peut viser d'elle-même, à part de l'ordre qu'elle suit.

use super::*;

/// Distance (m) sous laquelle une unité tire toujours, quelle que soit sa consigne : au contact, elle se défend.
pub const PORTEE_CONTACT: u16 = 15;

/// Portée au plus d'une [`ConsigneTir`] (m) : bornes.
pub const PORTEES_TIR: std::ops::RangeInclusive<u16> = PORTEE_CONTACT..=10_000;

/// Sur qui une unité ouvre le feu d'elle-même.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum ModeTir {
    /// Sur tous les zombies à portée ; ceux qui errent, de près seulement.
    #[default]
    Libre = 0,
    /// Sur ceux qui chargent ; ceux qui errent, au contact.
    Riposte = 1,
    /// Au contact seulement.
    CessezLeFeu = 2,
}

impl ModeTir {
    /// Tous, dans l'ordre de leur octet.
    pub const TOUS: [ModeTir; 3] = [ModeTir::Libre, ModeTir::Riposte, ModeTir::CessezLeFeu];
}

impl Codec for ModeTir {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }
    fn lire(r: &mut Reader<'_>) -> Result<ModeTir> {
        ModeTir::TOUS.get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}

/// Consigne de tir d'une unité, d'un aéronef ou d'un navire : un réglage qu'il garde d'un ordre à l'autre. Une mission de
/// feu ou une frappe ordonnée n'en tient pas compte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ConsigneTir {
    /// Sur qui il tire.
    pub mode: ModeTir,
    /// Il ne tire pas plus loin (m), dans [`PORTEES_TIR`] ; `None` : jusqu'à la portée de chaque arme.
    pub portee: Option<u16>,
}

codec_struct!(ConsigneTir { mode: Lui, portee: Peut<U16> } si portee.is_none_or(|p| PORTEES_TIR.contains(&p)));

impl ConsigneTir {
    /// Portées (m) d'une arme sous cette consigne, d'après les siennes : sur un zombie qui charge, sur un zombie qui erre.
    /// Au contact, l'arme garde les siennes.
    pub fn portees(&self, [charge, errants]: [f32; 2]) -> [f32; 2] {
        let contact = f32::from(PORTEE_CONTACT);
        let plafond = self.portee.map_or(f32::INFINITY, f32::from);
        let permis = |oui: bool| if oui { plafond } else { contact };
        [charge.min(permis(self.mode != ModeTir::CessezLeFeu)), errants.min(permis(self.mode == ModeTir::Libre))]
    }
}

/// Groupes au plus dans un [`ServerMessage::ConsignesTir`].
pub const MAX_CONSIGNES_TIR: usize = 1024;

/// Ceux qui ont la même consigne de tir. Au-delà de [`MAX_PLAGES_MEMBRES`] plages, ils sont en plusieurs groupes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsigneTirVue {
    /// Leur consigne ; jamais celle par défaut.
    pub consigne: ConsigneTir,
    /// Leurs numéros (unités, aéronefs, navires).
    pub unites: Plages,
}

codec_struct!(ConsigneTirVue { consigne: Lui, unites: PlagesNumeros }
    si consigne != ConsigneTir::default() && !unites.is_empty());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portees_sous_consigne() {
        let armes = [800.0, 150.0];
        let p = |mode, portee| ConsigneTir { mode, portee }.portees(armes);
        assert_eq!(p(ModeTir::Libre, None), armes);
        assert_eq!(p(ModeTir::Libre, Some(300)), [300.0, 150.0]);
        assert_eq!(p(ModeTir::Libre, Some(50)), [50.0, 50.0]);
        assert_eq!(p(ModeTir::Riposte, None), [800.0, 15.0]);
        assert_eq!(p(ModeTir::Riposte, Some(100)), [100.0, 15.0]);
        assert_eq!(p(ModeTir::CessezLeFeu, Some(500)), [15.0, 15.0]);
        // Une arme qui porte moins loin que le contact n'y gagne rien.
        assert_eq!(ConsigneTir { mode: ModeTir::CessezLeFeu, portee: None }.portees([8.0, 4.0]), [8.0, 4.0]);
    }
}
