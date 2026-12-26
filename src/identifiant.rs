//! Identifiants des objets et des mods : une seule règle, pour les données, les assets et les textes.

/// Identifiant d'objet ou de mod : minuscules ASCII, chiffres, tirets, commence par une lettre.
/// C'est aussi un identifiant Fluent valide et un nom de fichier du projet.
pub fn identifiant_valide(id: &str) -> bool {
    let mut o = id.bytes();
    matches!(o.next(), Some(b'a'..=b'z'))
        && id.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'))
        && !id.ends_with('-')
        && !id.contains("--")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiants() {
        for ok in ["base", "ordinaire", "vab-ultima", "p4"] {
            assert!(identifiant_valide(ok), "{ok}");
        }
        for ko in ["", "Base", "4x4", "a_b", "fin-", "a--b", "é"] {
            assert!(!identifiant_valide(ko), "{ko}");
        }
    }
}
