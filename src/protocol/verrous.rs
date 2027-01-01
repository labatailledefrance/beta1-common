//! Contrôle exclusif d'un régiment ou d'un groupement tactique (H-03) : un joueur le demande, et lui seul en commande alors
//! les unités. Il dure [`DUREE_VERROU`], se renouvelle à la demande, et tombe quand le joueur s'en va.
//!
//! Il tient à la connexion, pas au pseudo, que personne ne réserve : un autre joueur du même pseudo ne commande pas à sa
//! place. Le pseudo ne sert qu'à dire aux autres qui commande.

use crate::codec::format::{Booleen, Chaine, Cle, Lui, U16, Varint};
use crate::codec::{Codec, Format, Invalid, Reader, Result, Writer, codec_struct};

use super::paroles::{MAX_PSEUDO, propre};

/// Durée d'un contrôle, demandé ou renouvelé (s).
pub const DUREE_VERROU: u16 = 5 * 60;
/// Contrôles au plus dans un [`ServerMessage::Verrous`](super::ServerMessage::Verrous).
pub const MAX_VERROUS: usize = 256;

/// Ce dont un joueur prend le contrôle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CibleVerrou {
    /// Un régiment, par le numéro de sa formation dans l'organigramme.
    Regiment(u32),
    /// Un groupement tactique, par son numéro ([`GroupementVue`](super::GroupementVue)).
    Groupement(u32),
}

const REGIMENT: u8 = 0;
const GROUPEMENT: u8 = 1;

impl Codec for CibleVerrou {
    fn ecrire(&self, w: &mut Writer) {
        let (genre, n) = match self {
            CibleVerrou::Regiment(n) => (REGIMENT, n),
            CibleVerrou::Groupement(n) => (GROUPEMENT, n),
        };
        w.u8(genre);
        w.varint(u64::from(*n));
    }
    fn lire(r: &mut Reader<'_>) -> Result<CibleVerrou> {
        let genre = r.u8()?;
        let n = <Varint as Format<u32>>::lire(r)?;
        match genre {
            REGIMENT => Ok(CibleVerrou::Regiment(n)),
            GROUPEMENT => Ok(CibleVerrou::Groupement(n)),
            _ => Err(Invalid),
        }
    }
}

/// Un contrôle exclusif.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerrouVue {
    /// Ce qu'il tient.
    pub cible: CibleVerrou,
    /// Pseudo de qui le commande.
    pub auteur: String,
    /// Sa couleur : son rang, de 1 au nombre de joueurs, à lui seul tant qu'il est connecté.
    pub couleur: u16,
    /// Ce qu'il lui reste (s), [`DUREE_VERROU`] au plus.
    pub reste: u16,
    /// Il est à celui qui reçoit ce message.
    pub a_moi: bool,
}

impl Cle for VerrouVue {
    type Cle = CibleVerrou;
    fn cle(&self) -> CibleVerrou {
        self.cible
    }
}

codec_struct!(VerrouVue { cible: Lui, auteur: Chaine, couleur: U16, reste: U16, a_moi: Booleen }
    si pseudo_valide(&auteur) && couleur != 0 && reste <= DUREE_VERROU);

/// Un pseudo qui peut se montrer aux autres ([`propre`]).
pub fn pseudo_valide(auteur: &str) -> bool {
    !auteur.is_empty() && propre(auteur, MAX_PSEUDO) == auteur
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{ClientMessage, RaisonPerdu, RejectReason, ServerMessage};

    fn verrou(regiment: u32, auteur: &str, reste: u16) -> VerrouVue {
        VerrouVue {
            cible: CibleVerrou::Regiment(regiment),
            auteur: auteur.into(),
            couleur: 7,
            reste,
            a_moi: regiment == 3,
        }
    }

    #[test]
    fn aller_retour() {
        let groupement = VerrouVue { cible: CibleVerrou::Groupement(1), ..verrou(1, "Marin", 9) };
        for verrous in [vec![], vec![verrou(3, "Marin", DUREE_VERROU), verrou(12, "Été 40", 0), groupement]] {
            let m = ServerMessage::Verrous { verrous };
            assert_eq!(ServerMessage::decode(&m.encode()), Ok(m));
        }
        for m in [
            ClientMessage::Verrouiller { cible: CibleVerrou::Groupement(3), auteur: "Marin".into() },
            ClientMessage::Liberer { cible: CibleVerrou::Regiment(3) },
        ] {
            assert_eq!(ClientMessage::decode(&m.encode()), Ok(m));
        }
        for m in [
            ServerMessage::OrdrePerdu { raison: RaisonPerdu::Verrou },
            ServerMessage::Rejected { reason: RejectReason::Exclu },
        ] {
            assert_eq!(ServerMessage::decode(&m.encode()), Ok(m));
        }
    }

    #[test]
    fn mal_formes_refuses() {
        for verrous in [
            vec![verrou(3, "", 10)],
            vec![verrou(3, " Marin", 10)],
            vec![verrou(3, "Marin", DUREE_VERROU + 1)],
            vec![VerrouVue { couleur: 0, ..verrou(3, "Marin", 10) }],
        ] {
            assert!(ServerMessage::decode(&ServerMessage::Verrous { verrous }.encode()).is_err());
        }
        let sans_nom = ClientMessage::Verrouiller { cible: CibleVerrou::Regiment(3), auteur: String::new() };
        assert!(ClientMessage::decode(&sans_nom.encode()).is_err());
    }
}
