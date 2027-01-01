//! Groupements tactiques (D-01) : des unités de toute provenance réunies par les joueurs sous un nom, à côté de
//! l'organigramme, qu'un groupement ne change pas. Une unité, un aéronef ou un navire est d'un seul groupement à la fois.

use crate::codec::format::Numerote;

use super::*;

/// Longueur au plus du nom d'un groupement (caractères).
pub const MAX_NOM_GROUPEMENT: usize = 32;
/// Groupements au plus.
pub const MAX_GROUPEMENTS: usize = 256;
/// Unités, aéronefs et navires au plus dans un groupement.
pub const MAX_UNITES_GROUPEMENT: usize = 500;

/// Ce qu'un joueur change aux groupements ([`Consigne::Grouper`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Regroupement {
    /// Celles qui le reçoivent rejoignent le groupement de ce nom, créé s'il n'existe pas, et quittent le leur. Au-delà de
    /// [`MAX_UNITES_GROUPEMENT`], les suivantes restent où elles sont.
    Rejoindre {
        /// Son nom ([`nom_valide`]).
        nom: String,
    },
    /// Celles qui le reçoivent quittent leur groupement ; vide, il disparaît.
    Quitter,
    /// Ce groupement disparaît, ses unités restent. Ne s'adresse à aucune unité.
    Dissoudre {
        /// Son numéro.
        groupement: u32,
    },
    /// Ce groupement change de nom ; déjà pris, rien ne change. Ne s'adresse à aucune unité.
    Renommer {
        /// Son numéro.
        groupement: u32,
        /// Son nouveau nom ([`nom_valide`]).
        nom: String,
    },
}

const REJOINDRE: u8 = 0;
const QUITTER: u8 = 1;
const DISSOUDRE: u8 = 2;
const RENOMMER: u8 = 3;

impl Regroupement {
    /// Il porte sur un groupement, pas sur les unités qui le reçoivent.
    pub fn sans_unite(&self) -> bool {
        matches!(self, Regroupement::Dissoudre { .. } | Regroupement::Renommer { .. })
    }
}

/// Un nom de groupement qui peut se montrer aux autres ([`propre`]).
pub fn nom_valide(nom: &str) -> bool {
    !nom.is_empty() && propre(nom, MAX_NOM_GROUPEMENT) == nom
}

fn lire_nom(r: &mut Reader<'_>) -> Result<String> {
    let nom = r.string()?;
    if nom_valide(&nom) { Ok(nom) } else { Err(Invalid) }
}

impl Codec for Regroupement {
    fn ecrire(&self, w: &mut Writer) {
        match self {
            Regroupement::Rejoindre { nom } => {
                w.u8(REJOINDRE);
                w.string(nom);
            }
            Regroupement::Quitter => w.u8(QUITTER),
            Regroupement::Dissoudre { groupement } => {
                w.u8(DISSOUDRE);
                w.varint(u64::from(*groupement));
            }
            Regroupement::Renommer { groupement, nom } => {
                w.u8(RENOMMER);
                w.varint(u64::from(*groupement));
                w.string(nom);
            }
        }
    }

    fn lire(r: &mut Reader<'_>) -> Result<Regroupement> {
        Ok(match r.u8()? {
            REJOINDRE => Regroupement::Rejoindre { nom: lire_nom(r)? },
            QUITTER => Regroupement::Quitter,
            DISSOUDRE => Regroupement::Dissoudre { groupement: Varint::lire(r)? },
            RENOMMER => Regroupement::Renommer { groupement: Varint::lire(r)?, nom: lire_nom(r)? },
            _ => return Err(Invalid),
        })
    }
}

/// Un groupement tactique.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupementVue {
    /// Son numéro (une suite à part).
    pub numero: u32,
    /// Son nom, à lui seul.
    pub nom: String,
    /// Ses unités, ses aéronefs et ses navires : de 1 à [`MAX_UNITES_GROUPEMENT`].
    pub unites: Plages,
}

impl Numerote for GroupementVue {
    fn numero(&self) -> u32 {
        self.numero
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        w.string(&self.nom);
        PlagesGroupement::ecrire(w, &self.unites);
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<GroupementVue> {
        let (nom, unites) = (lire_nom(r)?, PlagesGroupement::lire(r)?);
        let n = unites.len() as usize;
        if n == 0 || n > MAX_UNITES_GROUPEMENT { Err(Invalid) } else { Ok(GroupementVue { numero, nom, unites }) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn groupement(numero: u32, nom: &str, unites: &[u32]) -> GroupementVue {
        GroupementVue { numero, nom: nom.into(), unites: Plages::depuis(unites.iter().copied()) }
    }

    #[test]
    fn aller_retour() {
        for groupements in [vec![], vec![groupement(1, "GTIA Ouessant", &[3, 4, 5, 900]), groupement(8, "Été", &[7])]]
        {
            let m = ServerMessage::Groupements { groupements };
            assert_eq!(ServerMessage::decode(&m.encode()), Ok(m));
        }
        let ordres = [
            (vec![3, 900], Regroupement::Rejoindre { nom: "GTIA Ouessant".into() }),
            (vec![3], Regroupement::Quitter),
            (vec![], Regroupement::Dissoudre { groupement: 70_000 }),
            (vec![], Regroupement::Renommer { groupement: 4, nom: "Armada".into() }),
        ];
        for (unites, r) in ordres {
            let m = ClientMessage::Ordre { unites, consigne: Consigne::Grouper(r) };
            assert_eq!(ClientMessage::decode(&m.encode()), Ok(m));
        }
    }

    #[test]
    fn mal_formes_refuses() {
        let trop: Vec<u32> = (0..=MAX_UNITES_GROUPEMENT as u32).collect();
        for g in [
            groupement(1, "", &[3]),
            groupement(1, " bord", &[3]),
            groupement(1, "vide", &[]),
            groupement(1, "trop", &trop),
        ] {
            assert!(ServerMessage::decode(&ServerMessage::Groupements { groupements: vec![g] }.encode()).is_err());
        }
        let ordre = |unites: Vec<u32>, r| ClientMessage::Ordre { unites, consigne: Consigne::Grouper(r) }.encode();
        let long = "x".repeat(MAX_NOM_GROUPEMENT + 1);
        assert!(ClientMessage::decode(&ordre(vec![3], Regroupement::Rejoindre { nom: long })).is_err());
        assert!(ClientMessage::decode(&ordre(vec![], Regroupement::Quitter)).is_err(), "personne ne quitte rien");
    }
}
