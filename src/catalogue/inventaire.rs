//! Inventaire individuel des soldats (D-05) : ce qu'un fantassin peut porter, sac à dos compris,
//! et ce qu'il emporte au plein : les munitions de ses armes, des vivres, de l'eau, des soins, des piles et des
//! sacs mortuaires.
//! Son plein tient toujours dans son inventaire : le catalogue refuse le contraire.

use super::{Catalogue, IdRessource, ReglesColons, ReglesSante, TypeArme, TypeRessource, TypeUnite, fini};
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

/// Ce qu'une personne prend à chaque repas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Repas {
    /// Ressource : la ration d'un soldat, les vivres d'un civil.
    pub ressource: IdRessource,
    /// Quantité, dans son unité de compte ; plus de 0.
    pub quantite: f32,
}

impl Repas {
    /// Celui d'un soldat, ou d'un `civil` (A-18), qui mange comme les colons ; `None` : le catalogue n'a
    /// pas les règles qu'il faut.
    fn de(sante: Option<&ReglesSante>, colons: Option<&ReglesColons>, civil: bool) -> Option<Repas> {
        if civil {
            colons.map(|c| Repas { ressource: c.vivres, quantite: c.repas })
        } else {
            sante.map(|s| Repas { ressource: s.ration, quantite: 1.0 })
        }
    }
}

impl Catalogue {
    /// Ce que mange une unité du type `u` à chaque repas.
    pub fn repas(&self, u: &TypeUnite) -> Option<Repas> {
        Repas::de(self.sante(), self.colons(), u.civil)
    }

    /// Ce que sert à chacun la cuisine d'une tente ou d'un abri modulaire (A-17) : le repas d'un colon.
    pub fn repas_chaud(&self) -> Option<Repas> {
        Repas::de(self.sante(), self.colons(), true)
    }
}

/// Vivres, eau, soins, piles et sacs mortuaires d'une personne, dans l'unité de compte de chaque ressource ([`ReglesSante`]).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Provisions {
    /// Repas ([`Repas`]) : une ration de combat chacun pour un soldat.
    pub rations: f32,
    /// Eau potable.
    pub eau: f32,
    /// Médicaments.
    pub medicaments: f32,
    /// Matériel médical : son pansement, la trousse d'un infirmier.
    pub materiel: f32,
    /// Batteries et piles de son optique de nuit (A-11) ou de ses drones.
    pub piles: f32,
    /// Sacs mortuaires : un par corps qu'elle ramasse (A-16).
    pub sacs: f32,
}

impl Provisions {
    /// Chaque quantité, dans l'ordre de l'encodage.
    fn champs(&self) -> [f32; 6] {
        [self.rations, self.eau, self.medicaments, self.materiel, self.piles, self.sacs]
    }

    /// Chaque ressource et sa quantité, dans l'ordre des champs, pour qui mange des `repas`.
    pub fn par_ressource(&self, r: &ReglesSante, repas: Repas) -> [(IdRessource, f32); 6] {
        [
            (repas.ressource, self.rations * repas.quantite),
            (r.eau, self.eau),
            (r.medicaments, self.medicaments),
            (r.materiel, self.materiel),
            (r.piles, self.piles),
            (r.sacs, self.sacs),
        ]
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
    /// (sans règles de santé, ou pour un civil sans règles des colons, elles ne comptent pas). L'eau des tuyaux d'une
    /// lance n'est pas portée.
    pub fn charge(
        &self,
        ressources: &[TypeRessource],
        armes: &[TypeArme],
        (sante, colons): (Option<&ReglesSante>, Option<&ReglesColons>),
        provisions: &Provisions,
    ) -> Contenance {
        let munitions = self
            .armes
            .iter()
            .filter_map(|d| Some((armes.get(usize::from(d.arme.0))?, d)))
            .filter(|(a, _)| a.tuyaux == 0.0)
            .flat_map(|(a, d)| a.munitions.iter().zip(d.coups).map(|(m, coups)| (m.ressource, coups as f32)));
        let repas = Repas::de(sante, colons, self.civil);
        let vivres = sante.zip(repas).map(|(s, repas)| provisions.par_ressource(s, repas)).into_iter().flatten();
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
    for v in p.champs() {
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
    let provisions = Provisions {
        rations: fini(r)?,
        eau: fini(r)?,
        medicaments: fini(r)?,
        materiel: fini(r)?,
        piles: fini(r)?,
        sacs: fini(r)?,
    };
    if provisions.champs().iter().any(|v| *v < 0.0) {
        return Err(Invalid);
    }
    Ok(Some(Inventaire { porte, sac, provisions }))
}

/// Le plein de chaque type de soldat tient dans son inventaire.
pub(super) fn pleins_valides(c: &super::Contenu) -> bool {
    c.unites.iter().filter_map(|u| Some((u, u.inventaire.as_ref()?))).all(|(u, i)| {
        let regles = (c.sante.as_ref(), c.colons.as_ref());
        u.charge(&c.ressources, &c.armes, regles, &i.provisions).tient_dans(i.place())
    })
}
