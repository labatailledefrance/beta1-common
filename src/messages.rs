//! Noms des messages du protocole, pour qui les compte sans les décoder : la télémétrie du serveur, les bots de
//! charge (H-05, H-08). Hors du fingerprint : un nom change sans changer le protocole.

/// Messages du serveur, au rang de leur octet de tête ; le rang 0 est celui d'un message inconnu.
pub const SERVEUR: [&str; 51] = [
    "autre",
    "welcome",
    "rejected",
    "state",
    "zombies",
    "densites",
    "comptes",
    "unites",
    "meteo",
    "feux",
    "constructions",
    "depots",
    "itineraires",
    "corps",
    "cargaisons",
    "alertes",
    "positions",
    "controle",
    "accuse_pose",
    "organigramme",
    "actions",
    "passagers",
    "nucleaire",
    "degats",
    "votes",
    "accuse_demande",
    "dissuasion",
    "coupures",
    "ordre_perdu",
    "actives",
    "prevision",
    "habitants",
    "poches",
    "garnisons",
    "energie",
    "production",
    "traversees",
    "cales",
    "carte_meteo",
    "installations",
    "trouvailles",
    "passants",
    "liaison",
    "transports",
    "epaves",
    "consignes_tir",
    "paroles",
    "pistes",
    "vol_refuse",
    "verrous",
    "groupements",
];

/// Messages des clients, au rang de leur octet de tête ; le rang 0 est celui d'un message inconnu.
pub const CLIENT: [&str; 13] = [
    "autre",
    "hello",
    "vue",
    "ordre",
    "suivre",
    "ordre_formation",
    "demander",
    "voter",
    "chercher",
    "voir_transports",
    "parler",
    "verrouiller",
    "liberer",
];

/// Rang du message encodé `m` dans la table `noms` : son octet de tête, ou 0 s'il est inconnu.
pub fn rang(m: &[u8], noms: &[&str]) -> usize {
    m.first().map(|&t| usize::from(t)).filter(|&k| k < noms.len()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{Codec, Reader};
    use crate::protocol::{ClientMessage, ServerMessage};

    /// Octets de tête que `T` connaît : il lit au moins un octet de plus que celui-là.
    fn connus<T: Codec>() -> Vec<usize> {
        let connu = |tete: &u8| {
            let mut m = [0; 65];
            m[0] = *tete;
            let mut r = Reader::new(&m);
            let _ = T::lire(&mut r);
            r.remaining() < 64
        };
        (0..=u8::MAX).filter(connu).map(usize::from).collect()
    }

    /// Un message ajouté au protocole sans son nom, ou un nom de trop, échoue ici.
    #[test]
    fn un_nom_par_message() {
        assert_eq!(connus::<ServerMessage>(), (1..SERVEUR.len()).collect::<Vec<_>>());
        assert_eq!(connus::<ClientMessage>(), (1..CLIENT.len()).collect::<Vec<_>>());
    }

    #[test]
    fn rang_d_un_message() {
        let etat = ServerMessage::State { tick: 1, joueurs: 0, cadence: 100 }.encode();
        assert_eq!(SERVEUR[rang(&etat, &SERVEUR)], "state");
        let recherche = ClientMessage::Chercher { ressource: None }.encode();
        assert_eq!(CLIENT[rang(&recherche, &CLIENT)], "chercher");
        assert_eq!((rang(&[200], &SERVEUR), rang(&[], &SERVEUR)), (0, 0));
    }
}
