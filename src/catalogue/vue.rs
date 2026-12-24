//! Vue de nuit au catalogue (A-11) : ce que distingue la nuit un zombie, une unité ou un équipage
//! d'aéronef sans optique ; son encodage dans le catalogue envoyé au handshake.

use super::fini;
use crate::codec::{Invalid, Reader, Result, Writer};

/// Distances de vue la nuit, par temps clair. Entre les deux, la lune
/// ([`crate::vue::Conditions::distance`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VueDeNuit {
    /// Par nuit noire (m).
    pub noire: f32,
    /// Sous la pleine lune au zénith (m), au moins celle de la nuit noire.
    pub pleine_lune: f32,
}

impl VueDeNuit {
    /// Écrit les deux distances.
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.f32(self.noire);
        w.f32(self.pleine_lune);
    }

    /// Lit les deux distances.
    pub(super) fn lire(r: &mut Reader<'_>) -> Result<VueDeNuit> {
        let v = VueDeNuit { noire: fini(r)?, pleine_lune: fini(r)? };
        if v.noire > 0.0 && v.noire <= v.pleine_lune { Ok(v) } else { Err(Invalid) }
    }
}

/// Écrit la vue de nuit de qui peut avoir une optique (`None`).
pub(super) fn ecrire(w: &mut Writer, v: Option<VueDeNuit>) {
    w.u8(u8::from(v.is_some()));
    if let Some(v) = v {
        v.ecrire(w);
    }
}

/// Lit ce qu'écrit [`ecrire`].
pub(super) fn lire(r: &mut Reader<'_>) -> Result<Option<VueDeNuit>> {
    match r.u8()? {
        0 => Ok(None),
        1 => VueDeNuit::lire(r).map(Some),
        _ => Err(Invalid),
    }
}
