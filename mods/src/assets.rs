//! `assets.toml` : les modèles, icônes, sons, films et textures d'un mod (F-03).
//!
//! Un asset est un fichier du dossier du mod (sous `assets/`), ou une source externe que l'outil
//! d'assets télécharge. Il a une licence déclarée. Les données le citent `mod:nom` ; il peut aussi
//! prendre la place d'un asset d'un autre mod (`remplace`) : un paquet de textures est un mod.
//!
//! Le mod `base` déclare d'un bloc ce que l'image de beta1-assets produit (`[image]`).

use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use beta1_common::asset::{BASE, IdAsset, Place};
use beta1_common::identifiant::identifiant_valide;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::Faute;

/// Nom du fichier.
pub const FICHIER: &str = "assets.toml";
/// Dossier des fichiers d'assets, dans celui du mod.
pub const DOSSIER: &str = "assets";
/// Taille d'un asset au plus (octets) ; l'ensemble d'un mod n'a pas de limite.
pub const OCTETS_MAX: u64 = 10 << 20;
/// Licences permises au mod `base`, dont le projet sert les assets ; un autre mod déclare la sienne.
pub const LICENCES: [&str; 5] = ["CC0-1.0", "CC-BY-3.0", "CC-BY-4.0", "CC-BY-NC-4.0", "OFL-1.1"];

/// Contenu d'`assets.toml`.
#[derive(Deserialize, JsonSchema, Debug, Clone, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Assets {
    /// Les assets du mod.
    #[serde(default)]
    pub asset: Vec<Asset>,
    /// Réservé au mod `base` : ce que produit l'image de beta1-assets (`assets liste`).
    #[serde(default)]
    pub image: Option<Image>,
}

/// Ce que produit l'image de beta1-assets, par nature.
#[derive(Deserialize, JsonSchema, Debug, Clone, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Image {
    /// Véhicules, aéronefs, navires, armes et munitions.
    pub vehicules: Vec<String>,
    /// Constructions, cargaison, mobilier et épaves.
    pub constructions: Vec<String>,
    /// Personnages animés.
    pub personnages: Vec<String>,
    /// Icônes : `<categorie>/<objet>`.
    pub icones: Vec<String>,
    /// Sons.
    pub sons: Vec<String>,
    /// Films des tutoriels.
    #[serde(default)]
    pub films: Vec<String>,
    /// Photos dont sont faites les textures : `<asset>/<fichier>`, à remplacer par un JPEG.
    pub textures: Vec<String>,
}

/// Nature d'un asset.
#[derive(Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Genre {
    /// Modèle glTF binaire (.glb) d'un véhicule terrestre, d'une arme ou d'une munition ; origine au sol.
    Terrestre,
    /// Modèle glTF binaire d'un hélicoptère ; origine au sol.
    Helicoptere,
    /// Modèle glTF binaire d'un avion ; origine en son centre.
    Avion,
    /// Modèle glTF binaire d'un drone ; origine en son centre.
    Drone,
    /// Modèle glTF binaire d'un navire ; origine à la flottaison.
    Navire,
    /// Modèle glTF binaire d'une construction, d'un tas (`tas-<famille>`) ou d'une palette
    /// (`palette-<famille>`) ; origine au sol.
    Construction,
    /// Personnage animé, au format `.vat` des scripts de beta1-assets.
    Personnage,
    /// Icône PNG de 256 pixels de côté au plus ; `id` est `<categorie>/<objet>`.
    Icone,
    /// Son WAV ; `id` est le nom du son que le client demande.
    Son,
    /// Film d'un tutoriel : AV1 8 bits 4:2:0 de 1280 × 720 au plus, en conteneur IVF.
    Film,
    /// Photo JPEG qui remplace celle d'une texture de `base`.
    Texture,
}

/// Un asset.
#[derive(Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    /// Nom, en minuscules ASCII, chiffres et tirets : cité `<mod>:<id>`, sauf une icône ou un son.
    pub id: String,
    /// Ce qu'il est.
    pub genre: Genre,
    /// Fichier du mod, sous `assets/`.
    #[serde(default)]
    pub fichier: Option<String>,
    /// Ou source externe, téléchargée avant la conversion.
    #[serde(default)]
    pub source: Option<Source>,
    /// Asset d'un mod dont celui-ci dépend, dont il prend la place : `base:leclerc`.
    #[serde(default)]
    pub remplace: Option<String>,
    /// Titre de l'œuvre, pour les crédits.
    pub titre: String,
    /// Son auteur.
    pub auteur: String,
    /// Sa licence : identifiant SPDX, ou texte court.
    pub licence: String,
    /// Page de l'œuvre (HTTPS).
    #[serde(default)]
    pub page: Option<String>,
    /// Ce que le mod y a changé.
    #[serde(default)]
    pub modifications: Option<String>,
}

/// Fichier téléchargé, figé par sa taille et son empreinte.
#[derive(Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// Adresse (HTTPS).
    pub url: String,
    /// Taille (octets).
    pub octets: u64,
    /// SHA-256, en hexadécimal.
    pub sha256: String,
}

impl Genre {
    /// Sa place dans la publication ; une texture n'en a pas : elle entre dans un tableau de textures.
    pub fn place(self) -> Option<Place> {
        match self {
            Genre::Terrestre | Genre::Helicoptere | Genre::Avion | Genre::Drone | Genre::Navire => {
                Some(Place::Vehicule)
            }
            Genre::Construction => Some(Place::Construction),
            Genre::Personnage => Some(Place::Personnage),
            Genre::Icone => Some(Place::Icone),
            Genre::Son => Some(Place::Son),
            Genre::Film => Some(Place::Film),
            Genre::Texture => None,
        }
    }

    /// Le modèle est converti par Blender.
    pub fn maillage(self) -> bool {
        matches!(self.place(), Some(Place::Vehicule | Place::Construction))
    }

    /// Extension du fichier attendu.
    pub fn extension(self) -> &'static str {
        match self {
            Genre::Personnage => "vat",
            Genre::Icone => "png",
            Genre::Son => "wav",
            Genre::Film => "ivf",
            Genre::Texture => "jpg",
            _ => "glb",
        }
    }

    /// Les premiers octets sont ceux du format attendu.
    fn reconnait(self, debut: &[u8]) -> bool {
        match self {
            Genre::Personnage => debut.starts_with(b"P24V"),
            Genre::Icone => debut.starts_with(b"\x89PNG\r\n\x1a\n"),
            Genre::Son => debut.starts_with(b"RIFF") && debut.get(8..12) == Some(b"WAVE"),
            Genre::Film => debut.starts_with(b"DKIF") && debut.get(8..12) == Some(b"AV01"),
            Genre::Texture => debut.starts_with(&[0xFF, 0xD8, 0xFF]),
            _ => debut.starts_with(b"glTF\x02\0\0\0"),
        }
    }
}

impl Asset {
    /// Identifiant de cet asset du mod `module`, tel que les données le citent.
    pub fn identifiant(&self, module: &str) -> String {
        let prefixe = module != BASE && self.genre.place().is_none_or(Place::par_mod);
        if prefixe { format!("{module}:{}", self.id) } else { self.id.clone() }
    }

    /// Refus de sa déclaration, sans regarder le disque.
    fn verifier(&self, module: &str) -> Vec<String> {
        let mut e = Vec::new();
        let id_valide = match (self.genre, self.id.split_once('/')) {
            (Genre::Icone, Some((c, o))) => identifiant_valide(c) && identifiant_valide(o),
            (Genre::Icone, None) | (_, Some(_)) => false,
            (Genre::Son, None) => IdAsset::lire(&self.id).is_some_and(|a| a.module.is_none()),
            (_, None) => identifiant_valide(&self.id),
        };
        if !id_valide {
            e.push("id invalide (minuscules ASCII, chiffres et tirets ; `<categorie>/<objet>` pour une icône)".into());
        }
        match (&self.fichier, &self.source) {
            (Some(f), None) => {
                if !chemin_valide(f, self.genre.extension()) {
                    e.push(format!("fichier « {f} » : un .{} sous {DOSSIER}/", self.genre.extension()));
                }
            }
            (None, Some(s)) => e.extend(s.verifier()),
            _ => e.push("il faut `fichier` ou `source`, pas les deux".into()),
        }
        if self.genre == Genre::Texture && self.remplace.is_none() {
            e.push("une texture remplace celle d'un autre mod : `remplace` obligatoire".into());
        }
        if self.remplace.as_deref().is_some_and(|r| IdAsset::lire(r).is_none() && self.genre != Genre::Texture) {
            e.push("remplace : identifiant invalide (`mod:nom`)".into());
        }
        let vide = String::new();
        let textes = [("titre", &self.titre), ("auteur", &self.auteur), ("licence", &self.licence)];
        for (champ, t) in textes.into_iter().chain([("modifications", self.modifications.as_ref().unwrap_or(&vide))]) {
            let obligatoire = champ != "modifications";
            if (obligatoire && t.trim().is_empty()) || t.chars().any(char::is_control) || t.len() > 300 {
                e.push(format!("{champ} : une ligne de 300 octets au plus"));
            }
        }
        if self.page.as_deref().is_some_and(|p| !url_valide(p)) {
            e.push("page : une adresse HTTPS".into());
        }
        if module == BASE && !LICENCES.contains(&self.licence.as_str()) {
            e.push(format!("licence « {} » refusée à `{BASE}` (acceptées : {})", self.licence, LICENCES.join(", ")));
        }
        e
    }
}

impl Source {
    fn verifier(&self) -> Vec<String> {
        let mut e = Vec::new();
        if !url_valide(&self.url) {
            e.push(format!("source « {} » : une adresse HTTPS", self.url));
        }
        if !(1..=OCTETS_MAX).contains(&self.octets) {
            e.push(format!("source de {} octets : {OCTETS_MAX} au plus", self.octets));
        }
        if self.sha256.len() != 64 || !self.sha256.bytes().all(|o| matches!(o, b'0'..=b'9' | b'a'..=b'f')) {
            e.push("source : sha256 invalide".into());
        }
        e
    }
}

/// Adresse HTTPS d'un seul tenant, sans identifiants de connexion.
fn url_valide(u: &str) -> bool {
    let Some(reste) = u.strip_prefix("https://") else { return false };
    let hote = reste.split('/').next().unwrap_or_default();
    !hote.is_empty()
        && !hote.contains('@')
        && u.len() <= 300
        && !u.chars().any(|c| c.is_control() || c.is_whitespace() || matches!(c, '"' | '<' | '>' | '\\'))
}

/// Chemin relatif sous [`DOSSIER`], sans détour, de cette extension.
fn chemin_valide(f: &str, extension: &str) -> bool {
    let p = Path::new(f);
    p.starts_with(DOSSIER)
        && p.components().all(|c| matches!(c, Component::Normal(_)))
        && !f.contains('\\')
        && p.extension().is_some_and(|e| e == extension)
}

/// Tous les assets des mods chargés, dans leur ordre : ce que les données peuvent citer.
#[derive(Debug, Clone, Default)]
pub struct Repertoire {
    connus: BTreeSet<(Place, String)>,
    textures: BTreeSet<String>,
}

impl Repertoire {
    /// Un asset de cette place porte ce nom (`leclerc`, `base:leclerc`, `mod:bunker`).
    pub fn connait(&self, place: Place, id: &str) -> bool {
        IdAsset::lire(id).is_some_and(|a| self.connus.contains(&(place, a.to_string())))
    }

    /// Ajoute les assets d'un mod, chargé après ceux dont il dépend ; rend ce qu'il faut refuser.
    pub fn ajouter(&mut self, module: &str, dependances: &[String], assets: &Assets) -> Vec<String> {
        let mut refus = Vec::new();
        if let Some(i) = &assets.image {
            if module == BASE {
                refus.extend(self.ajouter_image(i));
            } else {
                refus.push(format!("[image] : réservé au mod `{BASE}`"));
            }
        }
        for a in &assets.asset {
            let id = a.identifiant(module);
            let mut refuser = |m: String| refus.push(format!("asset « {} » : {m}", a.id));
            let remplace = a.remplace.as_deref().map(|r| self.remplace(a.genre, r, dependances));
            let cible = match remplace {
                Some(Ok(cible)) => Some(cible),
                Some(Err(m)) => {
                    refuser(m);
                    continue;
                }
                None => None,
            };
            let Some(place) = a.genre.place() else { continue };
            // Un nom commun à tous les mods, déjà pris : il faut dire qu'on le remplace.
            if !self.connus.insert((place, id.clone())) && cible.as_deref() != Some(id.as_str()) {
                refuser("ce nom est déjà pris : le déclarer dans `remplace` pour prendre sa place".into());
            }
        }
        refus
    }

    fn ajouter_image(&mut self, i: &Image) -> Vec<String> {
        let mut refus = Vec::new();
        for (place, noms) in [
            (Place::Vehicule, &i.vehicules),
            (Place::Construction, &i.constructions),
            (Place::Personnage, &i.personnages),
            (Place::Icone, &i.icones),
            (Place::Son, &i.sons),
            (Place::Film, &i.films),
        ] {
            for n in noms {
                if IdAsset::lire(n).is_none_or(|a| a.module.is_some()) || !self.connus.insert((place, n.clone())) {
                    refus.push(format!("[image] : « {n} » invalide ou en double"));
                }
            }
        }
        self.textures.extend(i.textures.iter().cloned());
        refus
    }

    /// Identifiant de l'asset que `remplace` désigne, s'il existe dans un mod dont celui-ci dépend.
    fn remplace(&self, genre: Genre, remplace: &str, dependances: &[String]) -> Result<String, String> {
        let module = remplace.split_once(':').map_or(BASE, |(m, _)| m);
        if !dependances.iter().any(|d| d == module) {
            return Err(format!("remplace « {remplace} » : le mod ne dépend pas de `{module}`"));
        }
        let inconnu = || format!("remplace « {remplace} » : aucun asset de cette nature");
        match genre.place() {
            Some(place) => {
                let id = IdAsset::lire(remplace).ok_or_else(inconnu)?.to_string();
                if self.connus.contains(&(place, id.clone())) { Ok(id) } else { Err(inconnu()) }
            }
            None => {
                let nom = remplace.strip_prefix(BASE).and_then(|r| r.strip_prefix(':')).unwrap_or(remplace);
                if self.textures.contains(nom) { Ok(nom.to_owned()) } else { Err(inconnu()) }
            }
        }
    }
}

/// Lit l'`assets.toml` du mod `module` (absent : aucun asset) et vérifie ses fichiers : présents,
/// lisibles, déclarés. Une source externe n'est pas lue ici : l'outil d'assets la télécharge.
pub fn lire(dossier: &Path, module: &str, fautes: &mut Vec<Faute>) -> Assets {
    let chemin = dossier.join(FICHIER);
    let assets: Assets = match std::fs::read_to_string(&chemin) {
        Ok(t) => match toml::from_str(&t) {
            Ok(a) => a,
            Err(e) => {
                fautes.push((chemin, e.to_string().trim_end().to_owned()));
                return Assets::default();
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Assets::default(),
        Err(e) => {
            fautes.push((chemin, format!("lecture impossible : {e}")));
            return Assets::default();
        }
    };
    let mut declares = BTreeSet::new();
    for a in &assets.asset {
        let refus = a.verifier(module);
        let lisible = refus.is_empty();
        fautes.extend(refus.into_iter().map(|m| (chemin.clone(), format!("asset « {} » : {m}", a.id))));
        let Some(f) = a.fichier.as_ref().map(|f| dossier.join(f)) else { continue };
        if lisible && let Err(m) = verifier_fichier(&f, a.genre) {
            fautes.push((f.clone(), m));
        }
        declares.insert(f);
    }
    // Un fichier qu'aucun asset ne déclare n'a pas de licence : refusé.
    let mut presents = Vec::new();
    parcourir(&dossier.join(DOSSIER), &mut presents);
    for p in presents.into_iter().filter(|p| !declares.contains(p) && p.extension().is_none_or(|e| e != "md")) {
        fautes.push((p, format!("fichier qu'{FICHIER} ne déclare pas")));
    }
    assets
}

/// Vérifie un fichier d'asset : un fichier ordinaire, de taille permise, du format de son genre.
pub fn verifier_fichier(chemin: &Path, genre: Genre) -> Result<(), String> {
    let m = std::fs::symlink_metadata(chemin).map_err(|e| format!("lecture impossible : {e}"))?;
    if !m.is_file() {
        return Err("pas un fichier ordinaire".into());
    }
    if !(1..=OCTETS_MAX).contains(&m.len()) {
        return Err(format!("{} octets : {OCTETS_MAX} au plus", m.len()));
    }
    let mut debut = Vec::new();
    let f = std::fs::File::open(chemin).map_err(|e| format!("lecture impossible : {e}"))?;
    f.take(16).read_to_end(&mut debut).map_err(|e| format!("lecture impossible : {e}"))?;
    if genre.reconnait(&debut) { Ok(()) } else { Err(format!("pas un fichier .{} lisible", genre.extension())) }
}

/// Tous les fichiers d'un dossier, triés ; rien s'il n'existe pas.
fn parcourir(dossier: &Path, sortie: &mut Vec<PathBuf>) {
    let Ok(entrees) = std::fs::read_dir(dossier) else { return };
    let mut chemins: Vec<PathBuf> = entrees.flatten().map(|e| e.path()).collect();
    chemins.sort();
    for c in chemins {
        if c.is_dir() && !c.is_symlink() {
            parcourir(&c, sortie);
        } else {
            sortie.push(c);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Dossier vide, propre à un essai.
    pub(crate) fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("beta1-mods-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const GLB: &[u8] = b"glTF\x02\0\0\0\x20\0\0\0";
    const BUNKER: &str = r#"
[[asset]]
id = "bunker"
genre = "construction"
fichier = "assets/bunker.glb"
titre = "Bunker"
auteur = "Quelqu'un"
licence = "CC-BY-SA-4.0"
"#;

    /// Un mod d'un seul asset, son fichier compris ; rend ses assets et les refus.
    fn essai(nom: &str, texte: &str, fichiers: &[(&str, &[u8])]) -> (Assets, Vec<String>) {
        let d = dossier(nom);
        std::fs::write(d.join(FICHIER), texte).unwrap();
        for (f, octets) in fichiers {
            let f = d.join(f);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, octets).unwrap();
        }
        let mut fautes = Vec::new();
        let a = lire(&d, "cotentin", &mut fautes);
        (a, fautes.into_iter().map(|(_, m)| m).collect())
    }

    fn base() -> Repertoire {
        let l = |t: &[&str]| t.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let image = Image {
            vehicules: l(&["leclerc"]),
            constructions: l(&["hesco", "tas-sacs"]),
            personnages: l(&["soldat", "zombie_casual"]),
            icones: l(&["ressources/acier"]),
            sons: l(&["tir-canon"]),
            films: l(&["monter-1"]),
            textures: l(&["polyhaven-brick-wall-001/brick_wall_001.jpg"]),
        };
        let mut r = Repertoire::default();
        assert!(r.ajouter(BASE, &[], &Assets { asset: Vec::new(), image: Some(image) }).is_empty());
        r
    }

    #[test]
    fn un_mod_et_son_fichier() {
        let (a, refus) = essai("bon", BUNKER, &[("assets/bunker.glb", GLB), ("assets/LISEZMOI.md", b"x")]);
        assert_eq!(refus, Vec::<String>::new());
        assert_eq!(a.asset[0].identifiant("cotentin"), "cotentin:bunker");
        let mut r = base();
        assert!(r.ajouter("cotentin", &["base".into()], &a).is_empty());
        assert!(r.connait(Place::Construction, "cotentin:bunker"));
        assert!(r.connait(Place::Construction, "hesco") && r.connait(Place::Construction, "base:hesco"));
        assert!(!r.connait(Place::Construction, "bunker"), "sans son préfixe : un asset de base");
        assert!(!r.connait(Place::Vehicule, "cotentin:bunker"), "pas un véhicule");
    }

    #[test]
    fn un_film() {
        let texte = BUNKER.replace("\"construction\"", "\"film\"").replace("bunker.glb", "bunker.ivf");
        let ivf = |codec: &[u8; 4]| [b"DKIF\0\0\x20\0", &codec[..], &[0; 20]].concat();
        let (a, refus) = essai("film", &texte, &[("assets/bunker.ivf", &ivf(b"AV01"))]);
        assert_eq!(refus, Vec::<String>::new());
        let mut r = base();
        assert!(r.ajouter("cotentin", &["base".into()], &a).is_empty());
        assert!(r.connait(Place::Film, "cotentin:bunker") && r.connait(Place::Film, "monter-1"));
        assert_eq!(essai("film-vp9", &texte, &[("assets/bunker.ivf", &ivf(b"VP90"))]).1.len(), 1);
    }

    #[test]
    fn fichiers_refuses() {
        let bon = [("assets/bunker.glb", GLB)];
        // Absent, d'un autre format, vide, ou qu'aucun asset ne déclare.
        assert_eq!(essai("absent", BUNKER, &[]).1.len(), 1);
        assert_eq!(essai("format", BUNKER, &[("assets/bunker.glb", b"<svg/>")]).1.len(), 1);
        assert_eq!(essai("vide", BUNKER, &[("assets/bunker.glb", b"")]).1.len(), 1);
        assert_eq!(essai("inconnu", BUNKER, &[bon[0], ("assets/autre.glb", GLB)]).1.len(), 1);
        for (a, b) in [
            ("assets/bunker.glb\"", "assets/../bunker.glb\""),
            ("assets/bunker.glb\"", "/assets/bunker.glb\""),
            ("assets/bunker.glb\"", "bunker.glb\""),
            ("assets/bunker.glb\"", "assets/bunker.png\""),
            ("id = \"bunker\"", "id = \"Bunker\""),
            ("id = \"bunker\"", "id = \"a/bunker\""),
            ("titre = \"Bunker\"", "titre = \"\""),
            ("licence = \"CC-BY-SA-4.0\"", "licence = \"\""),
            ("licence = \"CC-BY-SA-4.0\"", "licence = \"x\"\npage = \"http://exemple.fr\""),
            ("titre = \"Bunker\"", "titre = \"Bunker\"\ninconnu = 1"),
            ("fichier = \"assets/bunker.glb\"\n", ""),
        ] {
            assert!(BUNKER.contains(a), "{a}");
            let refus = essai("declaration", &BUNKER.replacen(a, b, 1), &bon).1;
            assert!(!refus.is_empty(), "accepté : {a} → {b}");
        }
    }

    #[test]
    fn source_externe() {
        let source = |url: &str, octets: u64, sha: &str| {
            let s = format!("source = {{ url = \"{url}\", octets = {octets}, sha256 = \"{sha}\" }}");
            essai("source", &BUNKER.replacen("fichier = \"assets/bunker.glb\"", &s, 1), &[]).1
        };
        let sha = "0".repeat(64);
        assert_eq!(source("https://exemple.fr/bunker.glb", 1000, &sha), Vec::<String>::new());
        for (url, octets, sha) in [
            ("http://exemple.fr/bunker.glb", 1000, sha.as_str()),
            ("https://a:b@exemple.fr/bunker.glb", 1000, &sha),
            ("https://exemple.fr/bunker.glb", 0, &sha),
            ("https://exemple.fr/bunker.glb", OCTETS_MAX + 1, &sha),
            ("https://exemple.fr/bunker.glb", 1000, "abc"),
        ] {
            assert_eq!(source(url, octets, sha).len(), 1, "{url} {octets} {sha}");
        }
    }

    /// Un asset ne prend la place d'un autre qu'en le disant, d'un mod dont il dépend, de même nature.
    #[test]
    fn remplacements() {
        let un = |genre: &str, id: &str, remplace: Option<&str>| {
            let r = remplace.map(|r| format!("remplace = \"{r}\"\n")).unwrap_or_default();
            let t = format!(
                "[[asset]]\nid = \"{id}\"\ngenre = \"{genre}\"\nfichier = \"assets/x\"\n{r}titre = \"x\"\nauteur = \"x\"\nlicence = \"x\"\n"
            );
            toml::from_str::<Assets>(&t).unwrap()
        };
        let refus = |a: &Assets, dep: &[&str]| {
            base().ajouter("pack", &dep.iter().map(|d| (*d).to_owned()).collect::<Vec<_>>(), a).len()
        };
        let bon = un("terrestre", "leclerc-hd", Some("base:leclerc"));
        assert_eq!(refus(&bon, &["base"]), 0);
        assert_eq!(refus(&bon, &[]), 1, "sans dépendre de base");
        assert_eq!(refus(&un("construction", "x", Some("base:leclerc")), &["base"]), 1, "autre nature");
        assert_eq!(refus(&un("terrestre", "x", Some("base:absent")), &["base"]), 1);
        assert_eq!(refus(&un("personnage", "x", Some("base:zombie_casual")), &["base"]), 0);
        // Une icône et un son portent le nom de leur objet : déjà pris, il faut le dire.
        assert_eq!(refus(&un("icone", "ressources/ciment", None), &["base"]), 0);
        assert_eq!(refus(&un("icone", "ressources/acier", None), &["base"]), 1);
        assert_eq!(refus(&un("icone", "ressources/acier", Some("base:ressources/acier")), &["base"]), 0);
        // Une texture désigne la photo qu'elle remplace.
        let brique = "base:polyhaven-brick-wall-001/brick_wall_001.jpg";
        assert_eq!(refus(&un("texture", "brique", Some(brique)), &["base"]), 0);
        assert_eq!(refus(&un("texture", "brique", Some("base:absente/x.jpg")), &["base"]), 1);
        // Le même nom deux fois dans un mod ; `[image]` hors de `base`.
        let mut deux = un("terrestre", "a", None);
        deux.asset.push(deux.asset[0].clone());
        assert_eq!(refus(&deux, &["base"]), 1);
        assert_eq!(refus(&Assets { asset: Vec::new(), image: Some(Image::default()) }, &["base"]), 1);
    }

    #[test]
    fn sans_assets_toml() {
        let d = dossier("aucun");
        let mut fautes = Vec::new();
        assert_eq!(lire(&d, "x", &mut fautes), Assets::default());
        assert!(fautes.is_empty());
    }
}
