//! Ce que les joueurs se disent (H-03) : la discussion, et les signaux posés sur la carte avec un mot. C'est une seule chose,
//! une [`Parole`], avec ou sans lieu : un signal se lit aussi dans la discussion, et mène à son lieu.
//!
//! Un pseudo se choisit en rejoignant la partie. Le serveur ne le réserve ni ne le vérifie : deux joueurs peuvent avoir le
//! même. Il voyage avec chaque parole, sans que le serveur ait à s'en souvenir.
//!
//! Le texte d'un inconnu s'affiche chez tous : il n'a qu'une ligne, bornée, sans caractère invisible ni qui retourne le sens
//! d'écriture ([`propre`]). Un autre est refusé à la lecture, des deux côtés.

use crate::codec::format::{Numerote, Peut, Position};
use crate::codec::{Format, Invalid, Reader, Result, Writer};
use crate::geo::Pos;

/// Caractères d'un pseudo au plus.
pub const MAX_PSEUDO: usize = 24;
/// Caractères d'un texte au plus.
pub const MAX_TEXTE: usize = 200;
/// Paroles au plus dans un [`ServerMessage::Paroles`](super::ServerMessage::Paroles) : ce que lit celui qui arrive.
pub const MAX_PAROLES: usize = 64;

/// Ce qu'un joueur a dit à tous.
#[derive(Debug, Clone, PartialEq)]
pub struct Parole {
    /// Numéro, dans l'ordre où elles ont été dites.
    pub numero: u32,
    /// Tick où elle a été dite.
    pub tick: u64,
    /// Pseudo de qui l'a dite.
    pub auteur: String,
    /// Sa couleur, comme celle de ses régiments ([`VerrouVue::couleur`](super::VerrouVue::couleur)) ; 0 : l'administrateur.
    pub couleur: u16,
    /// Texte ; vide : un signal sans un mot.
    pub texte: String,
    /// Où elle attire l'attention ; `None` : une simple parole.
    pub lieu: Option<Pos>,
}

impl Numerote for Parole {
    fn numero(&self) -> u32 {
        self.numero
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        w.u64(self.tick);
        w.string(&self.auteur);
        w.u16(self.couleur);
        w.string(&self.texte);
        Peut::<Position>::ecrire(w, &self.lieu);
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<Parole> {
        let p = Parole {
            numero,
            tick: r.u64()?,
            auteur: r.string()?,
            couleur: r.u16()?,
            texte: r.string()?,
            lieu: Peut::<Position>::lire(r)?,
        };
        if recevable(&p.auteur, &p.texte, p.lieu.is_some()) { Ok(p) } else { Err(Invalid) }
    }
}

/// `texte` tel qu'il peut se montrer : une ligne de `max` caractères au plus, sans blanc au bord ni deux de suite, sans
/// caractère de commande, invisible, ou qui retourne le sens d'écriture.
pub fn propre(texte: &str, max: usize) -> String {
    let cache = |c: char| {
        matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
    };
    // Une commande sépare deux mots, comme un blanc.
    let visible = texte.chars().filter(|c| !cache(*c)).map(|c| if c.is_control() { ' ' } else { c });
    let ligne = visible.collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    ligne.chars().take(max).collect::<String>().trim_end().to_owned()
}

/// Une parole qui peut se dire : un pseudo et un texte propres ([`propre`]) ; seul un signal se passe de texte.
pub fn recevable(auteur: &str, texte: &str, signal: bool) -> bool {
    !auteur.is_empty()
        && propre(auteur, MAX_PSEUDO) == auteur
        && (signal || !texte.is_empty())
        && propre(texte, MAX_TEXTE) == texte
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_texte_se_nettoie_une_fois_pour_toutes() {
        for (brut, net) in [
            ("  Besoin de  gazole\nà Brest\t! ", "Besoin de gazole à Brest !"),
            ("a\u{202e}b\u{200b}c\u{feff}", "abc"),
            ("\u{0}\u{7}\r\n", ""),
            ("été, œuf, ça : 100 %", "été, œuf, ça : 100 %"),
        ] {
            assert_eq!(propre(brut, MAX_TEXTE), net);
            assert_eq!(propre(net, MAX_TEXTE), net);
        }
        // Coupé après un blanc : il n'en garde pas au bout.
        assert_eq!(propre("deux mots", 5), "deux");
        assert_eq!(propre(&"é".repeat(300), MAX_TEXTE).chars().count(), MAX_TEXTE);
    }

    #[test]
    fn seul_un_signal_se_passe_de_texte() {
        assert!(recevable("Marin", "bonjour", false) && recevable("Marin", "", true));
        assert!(!recevable("Marin", "", false) && !recevable("", "bonjour", false));
        assert!(!recevable("un pseudo bien trop long pour cela", "bonjour", false));
        assert!(!recevable("Marin", " bonjour", false));
    }
}
