//! Commandements, régiments et modèles de formations (D-01).

use super::feu::{ecrire_option, lire_option};
#[allow(unused_imports)]
use super::*;

/// Indice d'un commandement dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdCommandement(pub u16);

/// Tout ce qui est au-dessus du régiment : brigade, division, corps, commandement, armée. Il range l'organigramme du jeu
/// comme celui des armées, sans se commander.
#[derive(Debug, Clone, PartialEq)]
pub struct Commandement {
    /// Identifiant.
    pub id: String,
    /// Celui dont il dépend ; `None` : au sommet.
    pub parent: Option<IdCommandement>,
    /// Sa place parmi ceux qui dépendent du même, le plus petit d'abord.
    pub rang: u16,
}

/// Commandements les uns au-dessus des autres au plus.
pub const MAX_CHAINE_COMMANDEMENT: usize = 16;

/// Indice d'un régiment dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdRegiment(pub u16);

/// Régiment, ou toute unité de ce rang (escadron de chasse, flottille, force navale), et ses traits (SYSTEMES, traits de
/// régiment) : ils modifient le comportement de ses soldats. Premier exemple : la Légion étrangère, qui résiste à la débandade.
#[derive(Debug, Clone, PartialEq)]
pub struct Regiment {
    /// Identifiant.
    pub id: String,
    /// Facteur des pertes de moral de ses soldats, dans [0, 1] (1 : sans trait).
    pub moral: f32,
    /// Facteur du seuil de débandade, dans [0, 1] (0 : il ne se débande jamais).
    pub debandade: f32,
    /// Commandement dont il dépend (sa brigade).
    pub commandement: Option<IdCommandement>,
}

/// Indice d'un modèle de formation dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdFormation(pub u16);

/// Subordonnées d'un modèle de formation : `nombre` formations du modèle `modele`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementFormation {
    /// Modèle, d'un échelon plus petit.
    pub modele: IdFormation,
    /// Nombre, au moins 1.
    pub nombre: u8,
}

/// Modèle de formation (D-01) : une organisation réelle (groupe de combat, section, compagnie,
/// régiment), que le scénario pose d'un coup avec toutes ses subordonnées, comme un chart
/// déploie tout un arbre de ressources. Son **ordre de commandement** : ses membres directs
/// dans l'ordre, puis celui de chacune de ses subordonnées, dans l'ordre ; le premier vivant
/// la commande.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeFormation {
    /// Identifiant.
    pub id: String,
    /// Échelon.
    pub echelon: Echelon,
    /// Membres directs (son commandement), dans l'ordre de commandement ; peut être vide.
    pub membres: Vec<IdUnite>,
    /// Subordonnées, dans l'ordre ([`MAX_ELEMENTS_FORMATION`] entrées au plus).
    pub elements: Vec<ElementFormation>,
    /// Écart entre ses subordonnées en dispositif (m), dans ]0, [`ECART_FORMATION_MAX`]].
    pub ecart: f32,
    /// Numérotée parmi ses sœurs du même échelon (« 2e section ») ; sinon nommée par son
    /// modèle (« Section de commandement »).
    pub numerotee: bool,
    /// Comment on l'instruit dans un camp (G-06) ; `None` : pas en cours de partie. Une formation à pied
    /// seulement, ses subordonnées comprises : on instruit des hommes, pas des véhicules.
    pub instruction: Option<Instruction>,
}

/// Entrées de subordonnées d'un modèle de formation au plus.
pub const MAX_ELEMENTS_FORMATION: usize = 16;

/// Unités d'une formation au plus, subordonnées comprises (un régiment en compte 1 500).
pub const MAX_EFFECTIF_FORMATION: u32 = 8192;

/// Écart entre subordonnées d'une formation au plus (m).
pub const ECART_FORMATION_MAX: f32 = 5000.0;

/// Effectif de chaque modèle de formation, subordonnées comprises ; `None` si une subordonnée
/// n'est pas d'un échelon plus petit ou si un effectif dépasse [`MAX_EFFECTIF_FORMATION`].
/// Les échelons du plus petit au plus grand : chaque modèle ne compte que des effectifs déjà
/// connus.
pub(super) fn effectifs(formations: &[TypeFormation]) -> Option<Vec<u32>> {
    let mut v = vec![0u32; formations.len()];
    for echelon in Echelon::TOUS {
        for (k, f) in formations.iter().enumerate().filter(|(_, f)| f.echelon == echelon) {
            let mut n = f.membres.len() as u32;
            for e in &f.elements {
                let s = formations.get(e.modele.0 as usize)?;
                if s.echelon >= f.echelon {
                    return None;
                }
                n = n.checked_add(v[e.modele.0 as usize].checked_mul(u32::from(e.nombre))?)?;
            }
            if n > MAX_EFFECTIF_FORMATION {
                return None;
            }
            v[k] = n;
        }
    }
    Some(v)
}

/// Tous les membres de la formation `id`, ceux de ses subordonnées compris, passent `test`. Les échelons
/// décroissent ([`effectifs`]) : pas de cycle.
pub(super) fn tous(c: &Contenu, id: IdFormation, test: fn(&TypeUnite) -> bool) -> bool {
    c.formations.get(usize::from(id.0)).is_some_and(|f| {
        f.membres.iter().all(|u| c.unites.get(usize::from(u.0)).is_some_and(test))
            && f.elements.iter().all(|e| tous(c, e.modele, test))
    })
}

impl Catalogue {
    /// Commandements, triés par identifiant.
    pub fn commandements(&self) -> &[Commandement] {
        &self.contenu.commandements
    }

    /// Commandement ; l'indice vient du catalogue lui-même.
    pub fn commandement(&self, id: IdCommandement) -> Option<&Commandement> {
        self.contenu.commandements.get(usize::from(id.0))
    }

    /// La formation `id` se lève parmi les colons (A-18) : ses membres sont tous des civils, ceux de ses
    /// subordonnées compris.
    pub fn civile(&self, id: IdFormation) -> bool {
        tous(&self.contenu, id, |t| t.civil)
    }
}

/// Lit les commandements, dont les chaînes sont finies.
pub(super) fn lire_commandements(r: &mut Reader<'_>) -> Result<Vec<Commandement>> {
    let v = liste(r, usize::from(u16::MAX), |x: &Commandement| &x.id, Commandement::lire)?;
    if chaines_finies(&v) { Ok(v) } else { Err(Invalid) }
}

/// Les commandements forment des arbres : chaque chaîne finit, en [`MAX_CHAINE_COMMANDEMENT`] échelons au plus.
fn chaines_finies(v: &[Commandement]) -> bool {
    let parent = |k: usize| v.get(k).map(|x| x.parent.map(|p| usize::from(p.0)));
    (0..v.len()).all(|k| {
        let mut ici = Some(k);
        for _ in 0..MAX_CHAINE_COMMANDEMENT {
            let Some(x) = ici else { break };
            let Some(p) = parent(x) else { return false };
            ici = p;
        }
        ici.is_none()
    })
}

impl Commandement {
    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer) {
        ecrire_option(w, self.parent.as_ref(), |p, w| w.u16(p.0));
        w.u16(self.rang);
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; son parent peut venir après lui ([`chaines_finies`]).
    pub(super) fn lire(r: &mut Reader<'_>, _: &[Commandement], id: String) -> Result<Commandement> {
        let parent = lire_option(r, |r| r.u16().map(IdCommandement))?;
        Ok(Commandement { id, parent, rang: r.u16()? })
    }
}

impl Regiment {
    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer, _: &Contenu) {
        w.f32(self.moral);
        w.f32(self.debandade);
        ecrire_option(w, self.commandement.as_ref(), |x, w| w.u16(x.0));
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; il désigne des objets déjà lus.
    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu, id: String) -> Result<Regiment> {
        let (moral, debandade) = (fini(r)?, fini(r)?);
        if !(0.0..=1.0).contains(&moral) || !(0.0..=1.0).contains(&debandade) {
            return Err(Invalid);
        }
        let commandement = lire_option(r, |r| r.u16().map(IdCommandement))?;
        if commandement.is_some_and(|x| usize::from(x.0) >= c.commandements.len()) {
            return Err(Invalid);
        }
        Ok(Regiment { id, moral, debandade, commandement })
    }
}

impl TypeFormation {
    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer, _: &Contenu) {
        w.u8(self.echelon as u8);
        w.varint(self.membres.len() as u64);
        for m in &self.membres {
            w.u16(m.0);
        }
        w.varint(self.elements.len() as u64);
        for e in &self.elements {
            w.u16(e.modele.0);
            w.u8(e.nombre);
        }
        w.f32(self.ecart);
        w.u8(u8::from(self.numerotee));
        ecrire_option(w, self.instruction.as_ref(), Instruction::ecrire);
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; il désigne des objets déjà lus.
    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu, id: String) -> Result<TypeFormation> {
        let echelon = Echelon::depuis(r.u8()?).filter(|e| e.a_terre()).ok_or(Invalid)?;
        let k = r.count()?;
        if k > MAX_EFFECTIF_FORMATION as usize {
            return Err(Invalid);
        }
        let mut membres = Vec::with_capacity(k.min(64));
        for _ in 0..k {
            let m = IdUnite(r.u16()?);
            if m.0 as usize >= c.unites.len() {
                return Err(Invalid);
            }
            membres.push(m);
        }
        let k = r.count()?;
        if k > MAX_ELEMENTS_FORMATION {
            return Err(Invalid);
        }
        let mut elements = Vec::with_capacity(k);
        for _ in 0..k {
            let e = ElementFormation { modele: IdFormation(r.u16()?), nombre: r.u8()? };
            // Le modèle (qu'il existe, d'un échelon plus petit) se vérifie quand toutes les
            // formations sont lues ([`effectifs`]).
            if e.nombre == 0 {
                return Err(Invalid);
            }
            elements.push(e);
        }
        let ecart = fini(r)?;
        let numerotee = match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err(Invalid),
        };
        if !(ecart > 0.0 && ecart <= ECART_FORMATION_MAX) || (membres.is_empty() && elements.is_empty()) {
            return Err(Invalid);
        }
        let instruction = lire_option(r, |r| Instruction::lire(r, c))?;
        Ok(TypeFormation { id, echelon, membres, elements, ecart, numerotee, instruction })
    }
}
