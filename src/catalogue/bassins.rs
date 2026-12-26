//! Bassin d'un port (LOCATIONS, ports) : les navires que ses quais reçoivent, selon leur longueur, leur tirant d'eau et la
//! marée. Au serveur, il règle le débit d'une escale ; au client, il dit pourquoi un navire reste au mouillage.

use super::{Escale, TypeNavire, fini};
use crate::codec::{Invalid, Reader, Result, Writer};

/// Bassin d'un port : trop long, ou trop profond pour l'eau qu'il y a, un navire reste au mouillage, et des chalands font
/// la navette.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bassin {
    /// Longueur du plus grand navire qui y accoste (m), plus de 0.
    pub longueur: f32,
    /// Tirant d'eau qu'il admet à la plus basse mer (m).
    pub tirant: f32,
    /// Part du débit de l'escale qui reste au mouillage, de 0 (exclu) à 1.
    pub chalands: f32,
}

/// Où un navire arrêté dans un port peut se mettre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Acces {
    /// À quai.
    AQuai,
    /// Au mouillage : aucun quai n'est assez long pour lui.
    TropLong,
    /// Au mouillage : pas assez d'eau à cette heure.
    TropProfond,
}

impl Bassin {
    /// Hauteur d'eau au-dessus de la plus basse mer (m) qu'il faut à un navire de ce type.
    pub fn eau(&self, t: &TypeNavire) -> f32 {
        (t.tirant_eau - self.tirant).max(0.0)
    }

    pub(super) fn ecrire(&self, w: &mut Writer) {
        for x in [self.longueur, self.tirant, self.chalands] {
            w.f32(x);
        }
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<Bassin> {
        let x = Bassin { longueur: fini(r)?, tirant: fini(r)?, chalands: fini(r)? };
        let valide = x.longueur > 0.0 && x.tirant >= 0.0 && x.chalands > 0.0 && x.chalands <= 1.0;
        if valide { Ok(x) } else { Err(Invalid) }
    }
}

impl Escale {
    /// Où s'y met un navire de type `t`, quand la mer est `eau` m au-dessus de la plus basse mer. Une escale sans bassin
    /// n'a pas de limite.
    pub fn acces(&self, t: &TypeNavire, eau: f32) -> Acces {
        match self.bassin {
            Some(b) if t.longueur > b.longueur => Acces::TropLong,
            Some(b) if eau < b.eau(t) => Acces::TropProfond,
            _ => Acces::AQuai,
        }
    }

    /// Part (0 exclu à 1) de son débit et de ses passages qu'y trouve ce navire.
    pub fn part(&self, acces: Acces) -> f32 {
        self.bassin.filter(|_| acces != Acces::AQuai).map_or(1.0, |b| b.chalands)
    }
}
