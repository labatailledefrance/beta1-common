//! Assets des mods (F-03) : leur identifiant, et leur place dans la publication d'assets, que
//! beta1-assets écrit et que le client lit.
//!
//! `leclerc` est un asset du mod `base` ; `bunker-cotentin:bunker`, un asset du mod
//! `bunker-cotentin`. Comme une image de conteneur : sans préfixe, le registre par défaut.

use std::fmt;

use crate::identifiant::identifiant_valide;

/// Mod dont les assets se citent sans préfixe.
pub const BASE: &str = "base";
/// Longueur d'un nom d'asset au plus.
const NOM_MAX: usize = 64;

/// Nature d'un asset publié : le dossier et le format de son fichier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Place {
    /// Véhicule, aéronef, navire, arme ou munition : un fichier par modèle.
    Vehicule,
    /// Construction, tas ou palette d'un dépôt, mobilier, épave. Ceux de `base` sont groupés dans
    /// quelques fichiers ; ceux des mods, et ceux qui remplacent un modèle de `base`, ont chacun le leur.
    Construction,
    /// Personnage animé.
    Personnage,
    /// Icône de l'interface : `<categorie>/<objet>`.
    Icone,
    /// Son.
    Son,
    /// Film d'un tutoriel : AV1, en conteneur IVF.
    Film,
}

impl Place {
    /// Dossier et extension, dans la publication.
    fn dossier(self) -> (&'static str, &'static str) {
        match self {
            Place::Vehicule => ("modeles/vehicules", "p24v"),
            Place::Construction => ("modeles/constructions", "p24v"),
            Place::Personnage => ("modeles", "vat"),
            Place::Icone => ("icones", "png"),
            Place::Son => ("sons", "wav"),
            Place::Film => ("tutoriels", "ivf"),
        }
    }

    /// Les données citent cet asset par son nom, que préfixe son mod. Une icône porte le nom de l'objet
    /// qu'elle sert, commun à tous les mods comme cet objet ; un son, un nom commun à tous aussi.
    pub fn par_mod(self) -> bool {
        !matches!(self, Place::Icone | Place::Son)
    }
}

/// Identifiant d'un asset : `nom` pour `base`, `mod:nom` pour les autres mods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IdAsset<'a> {
    /// Le mod, s'il n'est pas `base`.
    pub module: Option<&'a str>,
    /// Le nom.
    pub nom: &'a str,
}

/// Nom d'asset : minuscules ASCII, chiffres, tirets et tirets bas, en une partie ou deux (`<categorie>/<objet>`).
fn nom_valide(nom: &str) -> bool {
    let partie = |p: &str| {
        p.bytes().next().is_some_and(|o| o.is_ascii_lowercase() || o.is_ascii_digit())
            && p.bytes().all(|o| o.is_ascii_lowercase() || o.is_ascii_digit() || matches!(o, b'-' | b'_'))
    };
    nom.len() <= NOM_MAX && nom.split('/').count() <= 2 && nom.split('/').all(partie)
}

impl<'a> IdAsset<'a> {
    /// Lit un identifiant ; `base:leclerc` et `leclerc` sont le même.
    pub fn lire(id: &'a str) -> Option<IdAsset<'a>> {
        let (module, nom) = match id.split_once(':') {
            Some((m, nom)) => (Some(m), nom),
            None => (None, id),
        };
        let ok = module.is_none_or(identifiant_valide) && nom_valide(nom);
        ok.then_some(IdAsset { module: module.filter(|m| *m != BASE), nom })
    }

    /// Chemin de son fichier dans la publication d'assets.
    pub fn chemin(&self, place: Place) -> String {
        let (dossier, extension) = place.dossier();
        match self.module.filter(|_| place.par_mod()) {
            Some(m) => format!("{dossier}/{m}/{}.{extension}", self.nom),
            None => format!("{dossier}/{}.{extension}", self.nom),
        }
    }
}

impl fmt::Display for IdAsset<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.module {
            Some(m) => write!(f, "{m}:{}", self.nom),
            None => f.write_str(self.nom),
        }
    }
}

/// Nom de modèle tel que le catalogue et l'affichage l'envoient : `base` y est toujours sans préfixe.
pub fn modele_valide(id: &str) -> bool {
    match id.split_once(':') {
        Some((m, nom)) => m != BASE && identifiant_valide(m) && identifiant_valide(nom),
        None => identifiant_valide(id),
    }
}

/// Variante d'un modèle du même mod : `tas-`, `mod:ciment` et rien donnent `mod:tas-ciment`.
pub fn variante(prefixe: &str, id: &str, suffixe: &str) -> String {
    match id.split_once(':') {
        Some((m, nom)) => format!("{m}:{prefixe}{nom}{suffixe}"),
        None => format!("{prefixe}{id}{suffixe}"),
    }
}

/// Le modèle rangé à ce chemin de la publication, si c'en est un de cette place : l'inverse
/// d'[`IdAsset::chemin`], pour qui parcourt la liste des fichiers.
pub fn modele_du_chemin(chemin: &str, place: Place) -> Option<String> {
    let (dossier, extension) = place.dossier();
    let nom = chemin.strip_prefix(dossier)?.strip_prefix('/')?.strip_suffix(extension)?.strip_suffix('.')?;
    let id = nom.replacen('/', ":", 1);
    modele_valide(&id).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiants() {
        let id = |t| IdAsset::lire(t);
        assert_eq!(id("leclerc"), Some(IdAsset { module: None, nom: "leclerc" }));
        assert_eq!(id("base:leclerc"), id("leclerc"), "base : le préfixe par défaut");
        assert_eq!(id("bunker-cotentin:bunker").map(|a| a.to_string()).as_deref(), Some("bunker-cotentin:bunker"));
        assert_eq!(id("ressources/acier").map(|a| a.nom), Some("ressources/acier"));
        assert_eq!(id("zombie_casual").map(|a| a.nom), Some("zombie_casual"));
        for refus in ["", ":x", "x:", "a:b:c", "../x", "a/../b", "a/b/c", "a//b", "/a", "Leclerc", "-x", "é", "a b"] {
            assert_eq!(id(refus), None, "{refus:?}");
        }
        assert_eq!(id(&"a".repeat(65)), None);
    }

    #[test]
    fn chemins() {
        let de = |t: &str, place| IdAsset::lire(t).map(|a| a.chemin(place)).unwrap_or_default();
        assert_eq!(de("leclerc", Place::Vehicule), "modeles/vehicules/leclerc.p24v");
        assert_eq!(de("m:leclerc", Place::Vehicule), "modeles/vehicules/m/leclerc.p24v");
        assert_eq!(de("m:bunker", Place::Construction), "modeles/constructions/m/bunker.p24v");
        assert_eq!(de("m:soldat", Place::Personnage), "modeles/m/soldat.vat");
        // Une icône et un son n'ont pas de préfixe.
        assert_eq!(de("m:ressources/ciment", Place::Icone), "icones/ressources/ciment.png");
        assert_eq!(de("tir-canon", Place::Son), "sons/tir-canon.wav");
        assert_eq!(de("monter-1", Place::Film), "tutoriels/monter-1.ivf");
        assert_eq!(de("m:monter-1", Place::Film), "tutoriels/m/monter-1.ivf");
        for t in ["leclerc", "m:leclerc"] {
            for place in [Place::Vehicule, Place::Construction, Place::Personnage] {
                assert_eq!(modele_du_chemin(&de(t, place), place).as_deref(), Some(t));
            }
        }
        for autre in ["modeles/constructions.p24v", "modeles/constructions/a/b/c.p24v", "modeles/constructions/a.glb"] {
            assert_eq!(modele_du_chemin(autre, Place::Construction), None, "{autre}");
        }
    }

    #[test]
    fn modeles_envoyes() {
        assert!(modele_valide("leclerc") && modele_valide("m:leclerc"));
        for refus in ["base:leclerc", "m:", ":m", "m:n:o", "m:../x", "zombie_casual", ""] {
            assert!(!modele_valide(refus), "{refus:?}");
        }
        assert_eq!(variante("tas-", "ciment", ""), "tas-ciment");
        assert_eq!(variante("tas-", "m:ciment", ""), "m:tas-ciment");
        assert_eq!(variante("", "m:plateforme", "-vide"), "m:plateforme-vide");
    }
}
