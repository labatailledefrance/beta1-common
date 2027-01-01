//! Contrôle exclusif d'un régiment (H-03) : un joueur le demande, et lui seul en commande alors les formations et les unités.
//! Il dure [`DUREE_VERROU`], se renouvelle à la demande, et tombe quand le joueur s'en va.
//!
//! Il tient à la connexion, pas au pseudo, que personne ne réserve : un autre joueur du même pseudo ne commande pas à sa
//! place. Le pseudo ne sert qu'à dire aux autres qui commande.

use crate::codec::format::Numerote;
use crate::codec::{Invalid, Reader, Result, Writer};

use super::paroles::{MAX_PSEUDO, propre};

/// Durée d'un contrôle, demandé ou renouvelé (s).
pub const DUREE_VERROU: u16 = 5 * 60;
/// Régiments sous contrôle au plus dans un [`ServerMessage::Verrous`](super::ServerMessage::Verrous).
pub const MAX_VERROUS: usize = 256;

/// Un régiment sous contrôle exclusif.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerrouVue {
    /// Numéro de sa formation dans l'organigramme.
    pub regiment: u32,
    /// Pseudo de qui le commande.
    pub auteur: String,
    /// Sa couleur : son rang, de 1 au nombre de joueurs, à lui seul tant qu'il est connecté.
    pub couleur: u16,
    /// Ce qu'il lui reste (s), [`DUREE_VERROU`] au plus.
    pub reste: u16,
    /// Il est à celui qui reçoit ce message.
    pub a_moi: bool,
}

impl Numerote for VerrouVue {
    fn numero(&self) -> u32 {
        self.regiment
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        w.string(&self.auteur);
        w.u16(self.couleur);
        w.u16(self.reste);
        w.u8(u8::from(self.a_moi));
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<VerrouVue> {
        let (auteur, couleur, reste) = (r.string()?, r.u16()?, r.u16()?);
        let a_moi = match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err(Invalid),
        };
        if !pseudo_valide(&auteur) || couleur == 0 || reste > DUREE_VERROU {
            return Err(Invalid);
        }
        Ok(VerrouVue { regiment: numero, auteur, couleur, reste, a_moi })
    }
}

/// Un pseudo qui peut se montrer aux autres ([`propre`]).
pub fn pseudo_valide(auteur: &str) -> bool {
    !auteur.is_empty() && propre(auteur, MAX_PSEUDO) == auteur
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{ClientMessage, RaisonPerdu, RejectReason, ServerMessage};

    fn verrou(regiment: u32, auteur: &str, reste: u16) -> VerrouVue {
        VerrouVue { regiment, auteur: auteur.into(), couleur: 7, reste, a_moi: regiment == 3 }
    }

    #[test]
    fn aller_retour() {
        for verrous in [vec![], vec![verrou(3, "Marin", DUREE_VERROU), verrou(12, "Été 40", 0)]] {
            let m = ServerMessage::Verrous { verrous };
            assert_eq!(ServerMessage::decode(&m.encode()), Ok(m));
        }
        for m in
            [ClientMessage::Verrouiller { regiment: 3, auteur: "Marin".into() }, ClientMessage::Liberer { regiment: 3 }]
        {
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
        let sans_nom = ClientMessage::Verrouiller { regiment: 3, auteur: String::new() };
        assert!(ClientMessage::decode(&sans_nom.encode()).is_err());
    }
}
