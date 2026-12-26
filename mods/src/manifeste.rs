//! `mod.toml` et ordre de chargement (F-03).
//!
//! L'ordre suit les dépendances, puis l'ordre déclaré : comme un `kustomize`
//! dont chaque overlay déclare sur quoi il s'appuie. Une dépendance absente
//! de la liste ou un cycle empêchent le démarrage.

use std::path::{Path, PathBuf};

use beta1_common::identifiant::identifiant_valide;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::Faute;

/// Nom du fichier.
pub const FICHIER: &str = "mod.toml";

/// Contenu de `mod.toml`.
#[derive(Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Manifeste {
    /// Identifiant du mod : nom de son dossier, en minuscules ASCII et tirets.
    pub id: String,
    /// Version, sous la forme `x.y.z`.
    pub version: String,
    /// Identifiants des mods à charger avant celui-ci.
    #[serde(default)]
    pub dependances: Vec<String>,
}

/// Un mod trouvé sur le disque.
#[derive(Debug, Clone)]
pub struct Mod {
    /// Son `mod.toml`.
    pub manifeste: Manifeste,
    /// Son dossier.
    pub dossier: PathBuf,
}

/// Lit le `mod.toml` du mod `id`, dans `racine` ; `None`, refus rapporté, s'il est illisible ou d'un autre mod.
/// `charge` : le mod de ce nom est chargé, donc on peut en dépendre.
fn lire(racine: &Path, id: &str, charge: impl Fn(&str) -> bool, fautes: &mut Vec<Faute>) -> Option<Mod> {
    let dossier = racine.join(id);
    let chemin = dossier.join(FICHIER);
    let mut refuser = |m: String| fautes.push((chemin.clone(), m));
    let texte = std::fs::read_to_string(&chemin).map_err(|e| refuser(format!("lecture impossible : {e}"))).ok()?;
    let manifeste: Manifeste = toml::from_str(&texte).map_err(|e| refuser(e.to_string().trim_end().to_owned())).ok()?;
    if manifeste.id != id {
        refuser(format!("id « {} » différent du dossier « {id} »", manifeste.id));
        return None;
    }
    if !identifiant_valide(id) {
        refuser(format!("id « {id} » invalide (minuscules ASCII, chiffres et tirets)"));
    }
    if !version_valide(&manifeste.version) {
        refuser(format!("version « {} » invalide (attendu : x.y.z)", manifeste.version));
    }
    for d in manifeste.dependances.iter().filter(|d| !charge(d)) {
        refuser(format!("dépendance « {d} » absente de la liste des mods"));
    }
    Some(Mod { manifeste, dossier })
}

/// Lit les mods de `liste` dans `racine` et les rend dans l'ordre de chargement ; aucun s'il y a une faute.
/// `fournis` : des mods chargés avant ceux-ci, dont le dossier n'est pas là (l'outil d'assets n'a pas `base`).
pub fn ordonner(racine: &Path, liste: &[String], fournis: &[&str], fautes: &mut Vec<Faute>) -> Vec<Mod> {
    let avant = fautes.len();
    let charge = |d: &str| fournis.contains(&d) || liste.iter().any(|x| x == d);
    let mut lus = Vec::new();
    for (rang, id) in liste.iter().enumerate() {
        if liste[..rang].contains(id) {
            fautes.push((racine.to_owned(), format!("mod « {id} » listé deux fois")));
        } else {
            lus.extend(lire(racine, id, charge, fautes));
        }
    }
    if fautes.len() > avant {
        return Vec::new();
    }
    // Tri topologique stable : à chaque pas, le premier mod déclaré dont
    // toutes les dépendances sont déjà placées.
    let mut ordre: Vec<Mod> = Vec::with_capacity(lus.len());
    while !lus.is_empty() {
        let place = |d: &String| fournis.contains(&d.as_str()) || ordre.iter().any(|o| &o.manifeste.id == d);
        match lus.iter().position(|m| m.manifeste.dependances.iter().all(place)) {
            Some(i) => ordre.push(lus.remove(i)),
            None => {
                let restants: Vec<&str> = lus.iter().map(|m| m.manifeste.id.as_str()).collect();
                fautes.push((racine.to_owned(), format!("cycle de dépendances entre : {}", restants.join(", "))));
                return Vec::new();
            }
        }
    }
    ordre
}

fn version_valide(v: &str) -> bool {
    let parties: Vec<&str> = v.split('.').collect();
    parties.len() == 3 && parties.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::tests::dossier;

    #[test]
    fn versions() {
        assert!(version_valide("0.1.0"));
        assert!(version_valide("12.0.3"));
        assert!(!version_valide("1.0"));
        assert!(!version_valide("1.0.x"));
        assert!(!version_valide("1..0"));
    }

    /// Dépendances d'abord, puis l'ordre déclaré ; dépendance absente, cycle ou doublon : aucun mod.
    #[test]
    fn ordre_de_chargement() {
        let r = dossier("ordre");
        let ecrire = |id: &str, dependances: &str| {
            std::fs::create_dir_all(r.join(id)).unwrap();
            let t = format!("id = \"{id}\"\nversion = \"1.0.0\"\ndependances = [{dependances}]\n");
            std::fs::write(r.join(id).join(FICHIER), t).unwrap();
        };
        ecrire("base", "");
        ecrire("pack", "\"base\", \"bunker\"");
        ecrire("bunker", "\"base\"");
        ecrire("a", "\"b\"");
        ecrire("b", "\"a\"");
        let essai = |ids: &[&str], fournis: &[&str]| {
            let mut fautes = Vec::new();
            let liste: Vec<String> = ids.iter().map(|s| (*s).to_owned()).collect();
            let ordre = ordonner(&r, &liste, fournis, &mut fautes);
            (ordre.into_iter().map(|m| m.manifeste.id).collect::<Vec<_>>(), fautes.len())
        };
        assert_eq!(
            essai(&["pack", "bunker", "base"], &[]),
            (vec!["base".to_owned(), "bunker".to_owned(), "pack".to_owned()], 0)
        );
        // `base` est ailleurs : les autres s'ordonnent de même.
        assert_eq!(essai(&["pack", "bunker"], &["base"]), (vec!["bunker".to_owned(), "pack".to_owned()], 0));
        for refus in [&["pack", "base"][..], &["a", "b"], &["base", "base"], &["absent"]] {
            let (ordre, fautes) = essai(refus, &[]);
            assert!(ordre.is_empty() && fautes == 1, "{refus:?} : {fautes}");
        }
    }
}
