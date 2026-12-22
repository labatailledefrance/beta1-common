//! Inventaire individuel des soldats (D-05) : ce qu'un fantassin peut porter, sac à dos compris,
//! et ce qu'il emporte au plein : les munitions de ses armes, des vivres, de l'eau et des soins.
//! Son plein tient toujours dans son inventaire : le catalogue refuse le contraire.

use super::{IdRessource, ReglesSante, TypeArme, TypeRessource, TypeUnite, fini};
use crate::codec::{Invalid, Reader, Result, Writer};

/// Masse (kg) et volume (L) : ce que porte un contenant, ou ce qu'il a dedans.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Contenance {
    /// Masse (kg).
    pub masse: f32,
    /// Volume (L).
    pub volume: f32,
}

impl Contenance {
    /// Avec `autre` en plus.
    pub fn plus(self, autre: Contenance) -> Contenance {
        Contenance { masse: self.masse + autre.masse, volume: self.volume + autre.volume }
    }

    /// Tient-il dans `place` ?
    pub fn tient_dans(self, place: Contenance) -> bool {
        self.masse <= place.masse && self.volume <= place.volume
    }

    fn valide(self) -> bool {
        self.masse > 0.0 && self.volume > 0.0
    }
}

/// Vivres, eau et soins d'un soldat, dans l'unité de compte de chaque ressource ([`ReglesSante`]).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Provisions {
    /// Rations de combat.
    pub rations: f32,
    /// Eau potable.
    pub eau: f32,
    /// Médicaments.
    pub medicaments: f32,
    /// Matériel médical : son pansement, la trousse d'un infirmier.
    pub materiel: f32,
}

impl Provisions {
    /// Chaque ressource et sa quantité, dans l'ordre des champs.
    pub fn par_ressource(&self, r: &ReglesSante) -> [(IdRessource, f32); 4] {
        [(r.ration, self.rations), (r.eau, self.eau), (r.medicaments, self.medicaments), (r.materiel, self.materiel)]
    }
}

/// Inventaire d'un type de soldat.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inventaire {
    /// Ce qu'il porte sur lui (gilet, ceinturon, poches).
    pub porte: Contenance,
    /// Ce que son sac à dos y ajoute ; `None` : pas de sac.
    pub sac: Option<Contenance>,
    /// Ce qu'il emporte au plein, en plus des munitions de ses armes.
    pub provisions: Provisions,
}

impl Inventaire {
    /// Tout ce qu'il peut porter, sac à dos compris.
    pub fn place(&self) -> Contenance {
        self.porte.plus(self.sac.unwrap_or_default())
    }
}

impl TypeUnite {
    /// Masse et volume de son plein : munitions de ses armes à leur dotation, et `provisions`
    /// (sans règles de santé, elles ne comptent pas).
    pub fn charge(
        &self,
        ressources: &[TypeRessource],
        armes: &[TypeArme],
        sante: Option<&ReglesSante>,
        provisions: &Provisions,
    ) -> Contenance {
        let munitions = self
            .armes
            .iter()
            .filter_map(|d| Some((armes.get(usize::from(d.arme.0))?, d)))
            .flat_map(|(a, d)| a.munitions.iter().zip(d.coups).map(|(m, coups)| (m.ressource, coups as f32)));
        let vivres = sante.map(|s| provisions.par_ressource(s)).into_iter().flatten();
        munitions
            .chain(vivres)
            .filter_map(|(r, q)| Some((ressources.get(usize::from(r.0))?, q)))
            .fold(Contenance::default(), |c, (t, q)| c.plus(Contenance { masse: q * t.masse, volume: q * t.volume }))
    }
}

pub(super) fn ecrire(w: &mut Writer, inventaire: &Option<Inventaire>) {
    let contenance = |w: &mut Writer, c: Contenance| {
        w.f32(c.masse);
        w.f32(c.volume);
    };
    let Some(x) = inventaire else { return w.u8(0) };
    w.u8(if x.sac.is_some() { 2 } else { 1 });
    contenance(w, x.porte);
    if let Some(s) = x.sac {
        contenance(w, s);
    }
    let p = x.provisions;
    for v in [p.rations, p.eau, p.medicaments, p.materiel] {
        w.f32(v);
    }
}

/// Lit ce qu'écrit [`ecrire`] : contenances positives, provisions positives ou nulles. Que le
/// plein y tienne se vérifie une fois les règles de santé lues ([`pleins_valides`]).
pub(super) fn lire(r: &mut Reader<'_>) -> Result<Option<Inventaire>> {
    let contenance = |r: &mut Reader<'_>| -> Result<Contenance> {
        let c = Contenance { masse: fini(r)?, volume: fini(r)? };
        if c.valide() { Ok(c) } else { Err(Invalid) }
    };
    let sac = match r.u8()? {
        0 => return Ok(None),
        1 => false,
        2 => true,
        _ => return Err(Invalid),
    };
    let porte = contenance(r)?;
    let sac = if sac { Some(contenance(r)?) } else { None };
    let provisions = Provisions { rations: fini(r)?, eau: fini(r)?, medicaments: fini(r)?, materiel: fini(r)? };
    let p = provisions;
    if [p.rations, p.eau, p.medicaments, p.materiel].iter().any(|v| *v < 0.0) {
        return Err(Invalid);
    }
    Ok(Some(Inventaire { porte, sac, provisions }))
}

/// Le plein de chaque type de soldat tient dans son inventaire.
pub(super) fn pleins_valides(c: &super::Contenu) -> bool {
    c.unites
        .iter()
        .filter_map(|u| Some((u, u.inventaire.as_ref()?)))
        .all(|(u, i)| u.charge(&c.ressources, &c.armes, c.sante.as_ref(), &i.provisions).tient_dans(i.place()))
}
