//! Liaison d'un joueur (H-05) : ce que le serveur lui envoie moins souvent quand son lien ne suit plus, le lointain
//! d'abord, les accusés des ordres, les votes et les alertes jamais.

use crate::codec::{Codec, Invalid, Reader, Result, Writer};

/// Ce que supporte le lien d'un joueur ; chaque niveau garde les restrictions des précédents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum NiveauLiaison {
    /// Tout passe.
    #[default]
    Libre = 0,
    /// L'état lointain (densités, communes, positions de la carte) arrive moins souvent.
    LointainRalenti = 1,
    /// Le client ne télécharge plus qu'une tile à la fois.
    TilesUneAUne = 2,
    /// L'état proche (zombies et unités sous la caméra) arrive moins souvent.
    ProcheRalenti = 3,
    /// L'essentiel seulement : un état par seconde, sans le lointain.
    Engorgee = 4,
}

impl NiveauLiaison {
    /// Tous, du plus libre au plus engorgé, dans l'ordre de leur octet.
    pub const TOUS: [NiveauLiaison; 5] = [
        NiveauLiaison::Libre,
        NiveauLiaison::LointainRalenti,
        NiveauLiaison::TilesUneAUne,
        NiveauLiaison::ProcheRalenti,
        NiveauLiaison::Engorgee,
    ];
}

impl Codec for NiveauLiaison {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }
    fn lire(r: &mut Reader<'_>) -> Result<NiveauLiaison> {
        NiveauLiaison::TOUS.get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}
