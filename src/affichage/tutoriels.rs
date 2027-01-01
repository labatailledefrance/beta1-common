//! Tutoriels : ce que le menu du même nom montre au joueur. Le mod les écrit, le serveur les envoie, le client les joue.
//!
//! Un tutoriel est une suite d'étapes. Une étape a un texte et une scène qui boucle : des acteurs posés sur un fond,
//! animés par des clés, un curseur qui clique, des touches qu'on appuie, des traits et des bulles. Le client
//! interpole entre deux clés, il ne calcule rien d'autre.
//!
//! Analogie : un storyboard en données. Le mod décrit les images clés, le client fait celles d'entre deux.
//!
//! Unités : temps en centièmes de seconde, positions et tailles en millièmes de la scène, angles en degrés, échelle,
//! opacité et niveau en pourcentage.

use std::collections::BTreeSet;

use super::GenreModele;
use crate::codec::format::{Booleen, Chaine, Cle as Ordonne, Croissants, I16, Liste, Lui, U8, U16};
use crate::codec::{Codec, Format, Invalid, Reader, Result, Writer, codec_enum, codec_struct};
use crate::identifiant::identifiant_valide;

/// Tutoriels au plus.
pub const TUTORIELS_MAX: usize = 128;
/// Étapes au plus dans un tutoriel.
pub const ETAPES_MAX: usize = 8;
/// Acteurs au plus dans une scène.
pub const ACTEURS_MAX: usize = 48;
/// Clés au plus pour un acteur, gestes au plus pour le curseur.
pub const CLES_MAX: usize = 16;
/// Traits, touches ou bulles au plus dans une scène.
pub const SIGNES_MAX: usize = 12;
/// Durée d'une boucle (centièmes de seconde).
pub const DUREES: [u16; 2] = [200, 3000];
/// Temps entre deux clés d'un acteur, au moins (centièmes) : rien ne peut clignoter plus de trois fois par seconde
/// (WCAG 2.3.1).
pub const ECART_MIN: u16 = 20;
/// Où un acteur peut être (millièmes de la scène) : un peu dehors, pour entrer et sortir.
pub const PLACES: [i16; 2] = [-500, 1500];
/// Taille d'un acteur (millièmes de la scène).
pub const TAILLE_MAX: u16 = 1500;
/// Échelle la plus grande (%).
pub const ECHELLE_MAX: u16 = 400;
/// Rotation la plus grande, dans un sens ou dans l'autre (degrés).
pub const ROTATION_MAX: i16 = 720;
/// Longueur du texte d'une étape, d'une bulle, d'un titre et d'une étiquette (caractères).
pub const TEXTE_MAX: usize = 220;
/// Voir [`TEXTE_MAX`].
pub const BULLE_MAX: usize = 90;
/// Voir [`TEXTE_MAX`].
pub const TITRE_MAX: usize = 44;
/// Voir [`TEXTE_MAX`].
pub const ETIQUETTE_MAX: usize = 32;

/// Fonds d'une scène, dans l'ordre des codes.
pub const FONDS: [&str; 8] = ["herbe", "ville", "mer", "cote", "nuit", "carte", "ciel", "ecran"];
/// Couleurs d'un acteur ou d'un trait, dans l'ordre des codes : le client a la teinte de chacune.
pub const COULEURS: [&str; 11] =
    ["papier", "ami", "zombie", "alerte", "doux", "vegetal", "eau", "feu", "encre", "cuivre", "jaune"];
/// Formes simples, dans l'ordre des codes. `bouton` porte son étiquette en son milieu, comme un bouton du jeu.
pub const FORMES: [&str; 6] = ["disque", "cercle", "carre", "cadre", "bouton", "barre"];
/// Dessins que le client sait faire, dans l'ordre des codes. Un nouveau s'ajoute à la fin.
pub const DESSINS: [&str; 32] = [
    "arbre",
    "maison",
    "immeuble",
    "mairie",
    "hopital",
    "gare",
    "grue",
    "usine",
    "centrale",
    "pylone",
    "soldat",
    "zombie",
    "colon",
    "corps",
    "flamme",
    "fumee",
    "goutte",
    "soleil",
    "lune",
    "nuage",
    "caisse",
    "jerrican",
    "obus",
    "globe",
    "croix",
    "bruit",
    "cible",
    "eclair",
    "mur",
    "explosion",
    "ile",
    "coche",
];
/// Symboles de la carte d'état-major, dans l'ordre des codes.
pub const SYMBOLES: [&str; 11] = [
    "infanterie",
    "chef",
    "mitrailleur",
    "chenilles",
    "roues",
    "helicoptere",
    "avion",
    "drone",
    "munition",
    "navire",
    "train",
];
/// Ce que fait le curseur en arrivant, dans l'ordre des codes. `glisser` : le bouton reste appuyé jusqu'au geste suivant.
pub const GESTES: [&str; 7] = ["aucun", "clic", "clic-droit", "double-clic", "glisser", "glisser-milieu", "molette"];
/// Côté d'une bulle, vu de son acteur, dans l'ordre des codes.
pub const COTES: [&str; 4] = ["haut", "bas", "gauche", "droite"];
/// Touches qu'un tutoriel peut nommer : une action du client, dont le joueur choisit la touche, puis les touches
/// fixes. Un texte écrit `{touche:monter}`, le client met à la place la touche du joueur.
pub const TOUCHES: [&str; 48] = [
    "camera-gauche",
    "camera-droite",
    "camera-avant",
    "camera-arriere",
    "territoire-1",
    "territoire-2",
    "territoire-3",
    "territoire-4",
    "territoire-5",
    "territoire-6",
    "affichage-commandement",
    "affichage-construction",
    "affichage-logistique",
    "affichage-dissuasion",
    "tenir",
    "monter",
    "debarquer",
    "patrouiller",
    "frapper",
    "mission-de-feu",
    "larguer",
    "charger",
    "decharger",
    "ravitailler",
    "decontaminer",
    "securiser",
    "tourner",
    "journal-alertes",
    "filtres-affichage",
    "encyclopedie",
    "previsions",
    "organigramme",
    "territoires",
    "cinema",
    "capture",
    "suivre-unite",
    "point-cle",
    "trajectoire",
    "effacer-trajectoire",
    "echelon-superieur",
    "signaler",
    "camera-de-combat",
    "tutoriels",
    "echap",
    "entree",
    "maj",
    "alt",
    "ctrl",
];

/// Rang d'un nom dans une des listes de ce module.
pub fn rang(liste: &[&str], nom: &str) -> Option<u8> {
    liste.iter().position(|x| *x == nom).and_then(|k| u8::try_from(k).ok())
}

/// Un tutoriel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tutoriel {
    /// Identifiant (nom du fichier du mod).
    pub id: String,
    /// Scénario auquel il appartient.
    pub scenario: String,
    /// Chapitre du menu ; ceux d'un même chapitre se suivent.
    pub chapitre: String,
    /// Place dans le menu, unique dans son scénario.
    pub ordre: u16,
    /// Titre.
    pub titre: String,
    /// Étapes, dans l'ordre.
    pub etapes: Vec<Etape>,
}

/// Une étape : un texte et sa scène.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Etape {
    /// Une ou deux phrases ; `{touche:…}` y nomme une touche.
    pub texte: String,
    /// Rang du fond dans [`FONDS`].
    pub fond: u8,
    /// Durée de la boucle.
    pub duree: u16,
    /// Acteurs, du plus loin au plus proche.
    pub acteurs: Vec<Acteur>,
    /// Traits, sous les acteurs.
    pub traits: Vec<Trait>,
    /// Trajet du curseur ; vide : pas de curseur.
    pub curseur: Vec<Geste>,
    /// Touches montrées en bas de la scène.
    pub touches: Vec<Appui>,
    /// Bulles.
    pub bulles: Vec<Bulle>,
}

/// Image d'un acteur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Image {
    /// Aucune : l'étiquette seule, ou un point où attacher une bulle.
    Rien,
    /// Rang dans [`DESSINS`].
    Dessin(u8),
    /// Rang dans [`SYMBOLES`].
    Symbole(u8),
    /// Rang dans [`FORMES`].
    Forme(u8),
    /// Modèle 3D d'un type du catalogue, en vignette.
    Modele {
        /// Son genre.
        genre: GenreModele,
        /// Son identifiant.
        id: String,
    },
    /// Icône de la publication d'assets ; le client ne montre rien s'il ne l'a pas.
    Icone {
        /// Catégorie.
        categorie: String,
        /// Identifiant.
        id: String,
    },
}

/// Un acteur de la scène.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acteur {
    /// Son image.
    pub image: Image,
    /// Rang de sa couleur dans [`COULEURS`].
    pub couleur: u8,
    /// Étiquette ; vide : sans.
    pub etiquette: String,
    /// Largeur (millièmes de celle de la scène).
    pub taille: u16,
    /// Hauteur (millièmes de celle de la scène) ; 0 : celle que donne son image.
    pub hauteur: u16,
    /// Retourné, gauche et droite échangées.
    pub miroir: bool,
    /// Où il est, au fil du temps. Avant la première clé, il est comme à la première ; après la dernière, comme à la
    /// dernière.
    pub cles: Vec<Cle>,
}

/// État d'un acteur à un instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cle {
    /// Instant.
    pub t: u16,
    /// Milieu de l'acteur, de gauche à droite puis de haut en bas.
    pub place: [i16; 2],
    /// Rotation, dans le sens horaire.
    pub rotation: i16,
    /// Échelle.
    pub echelle: u16,
    /// Opacité.
    pub opacite: u8,
    /// Remplissage, pour une barre.
    pub niveau: u8,
}

/// Un trait droit, qui se trace de `de` à `a`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trait {
    /// Départ.
    pub de: [i16; 2],
    /// Arrivée.
    pub a: [i16; 2],
    /// Rang de sa couleur dans [`COULEURS`].
    pub couleur: u8,
    /// Une pointe à l'arrivée.
    pub fleche: bool,
    /// Il commence à se tracer.
    pub debut: u16,
    /// Il est entier.
    pub trace: u16,
    /// Il disparaît.
    pub fin: u16,
}

/// Le curseur à un instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geste {
    /// Instant.
    pub t: u16,
    /// Où il est.
    pub place: [i16; 2],
    /// Ce qu'il fait en arrivant : rang dans [`GESTES`].
    pub geste: u8,
}

/// Une touche appuyée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Appui {
    /// Rang dans [`TOUCHES`].
    pub touche: u8,
    /// Elle s'enfonce.
    pub debut: u16,
    /// Elle se relève.
    pub fin: u16,
}

/// Une bulle attachée à un acteur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bulle {
    /// Rang de l'acteur dans la scène.
    pub acteur: u8,
    /// Rang du côté dans [`COTES`].
    pub cote: u8,
    /// Elle apparaît.
    pub debut: u16,
    /// Elle disparaît.
    pub fin: u16,
    /// Ce qu'elle dit ; `{touche:…}` y nomme une touche.
    pub texte: String,
}

/// Un morceau d'un texte : des mots, ou une touche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Morceau<'a> {
    /// Des mots.
    Mots(&'a str),
    /// Rang d'une touche dans [`TOUCHES`].
    Touche(u8),
}

/// Découpe un texte autour de ses touches ; `None` : une touche inconnue, une accolade perdue.
pub fn decouper(texte: &str) -> Option<Vec<Morceau<'_>>> {
    let mut v = Vec::new();
    let mut reste = texte;
    while let Some((avant, suite)) = reste.split_once('{') {
        let (repere, apres) = suite.split_once('}')?;
        if avant.contains('}') {
            return None;
        }
        if !avant.is_empty() {
            v.push(Morceau::Mots(avant));
        }
        v.push(Morceau::Touche(rang(&TOUCHES, repere.strip_prefix("touche:")?)?));
        reste = apres;
    }
    if reste.contains('}') {
        return None;
    }
    if !reste.is_empty() {
        v.push(Morceau::Mots(reste));
    }
    Some(v)
}

/// Un texte à montrer : de 1 à `max` caractères, sans blanc au bord ni caractère de contrôle, touches connues.
pub fn texte_valide(texte: &str, max: usize) -> bool {
    !texte.is_empty()
        && texte.chars().count() <= max
        && texte.trim() == texte
        && !texte.chars().any(char::is_control)
        && decouper(texte).is_some()
}

/// Le rang `k` est dans la liste.
fn connu(liste: &[&str], k: u8) -> bool {
    usize::from(k) < liste.len()
}

/// Un point de la scène ou de ses abords.
fn place_valide(p: [i16; 2]) -> bool {
    p.iter().all(|x| (PLACES[0]..=PLACES[1]).contains(x))
}

/// Un intervalle assez long pour se voir, dans la boucle.
fn dans_la_boucle(debut: u16, fin: u16, duree: u16) -> bool {
    fin <= duree && fin.checked_sub(debut).is_some_and(|d| d >= ECART_MIN)
}

/// Des instants espacés d'au moins [`ECART_MIN`], dans la boucle.
fn espaces(instants: impl Iterator<Item = u16>, duree: u16) -> bool {
    let v: Vec<u16> = instants.collect();
    v.windows(2).all(|w| w[1].checked_sub(w[0]).is_some_and(|d| d >= ECART_MIN)) && v.iter().all(|t| *t <= duree)
}

impl Image {
    /// L'image existe chez le client, ou dans le catalogue pour un modèle.
    fn valide(&self) -> bool {
        match self {
            Image::Rien => true,
            Image::Dessin(k) => connu(&DESSINS, *k),
            Image::Symbole(k) => connu(&SYMBOLES, *k),
            Image::Forme(k) => connu(&FORMES, *k),
            Image::Modele { id, .. } => identifiant_valide(id),
            Image::Icone { categorie, id } => identifiant_valide(categorie) && identifiant_valide(id),
        }
    }
}

impl Cle {
    /// Bornes de chaque champ, sauf l'instant.
    fn valide(&self) -> bool {
        place_valide(self.place)
            && self.rotation.unsigned_abs() <= ROTATION_MAX.unsigned_abs()
            && self.echelle <= ECHELLE_MAX
            && self.opacite <= 100
            && self.niveau <= 100
    }
}

impl Acteur {
    /// Bornes de chaque champ, dans une boucle de `duree`.
    fn valide(&self, duree: u16) -> bool {
        self.image.valide()
            && connu(&COULEURS, self.couleur)
            && (self.etiquette.is_empty() || texte_valide(&self.etiquette, ETIQUETTE_MAX))
            && (1..=TAILLE_MAX).contains(&self.taille)
            && self.hauteur <= TAILLE_MAX
            && !self.cles.is_empty()
            && self.cles.iter().all(Cle::valide)
            && espaces(self.cles.iter().map(|c| c.t), duree)
    }
}

impl Trait {
    fn valide(&self, duree: u16) -> bool {
        place_valide(self.de)
            && place_valide(self.a)
            && self.de != self.a
            && connu(&COULEURS, self.couleur)
            && (self.debut..=self.fin).contains(&self.trace)
            && dans_la_boucle(self.debut, self.fin, duree)
    }
}

impl Bulle {
    fn valide(&self, acteurs: usize, duree: u16) -> bool {
        usize::from(self.acteur) < acteurs
            && connu(&COTES, self.cote)
            && dans_la_boucle(self.debut, self.fin, duree)
            && texte_valide(&self.texte, BULLE_MAX)
    }
}

impl Etape {
    /// Bornes de chaque champ.
    pub fn valide(&self) -> bool {
        let d = self.duree;
        texte_valide(&self.texte, TEXTE_MAX)
            && connu(&FONDS, self.fond)
            && (DUREES[0]..=DUREES[1]).contains(&d)
            && self.acteurs.iter().all(|a| a.valide(d))
            && self.traits.iter().all(|t| t.valide(d))
            && self.curseur.iter().all(|g| place_valide(g.place) && connu(&GESTES, g.geste))
            && espaces(self.curseur.iter().map(|g| g.t), d)
            && self.touches.iter().all(|a| connu(&TOUCHES, a.touche) && dans_la_boucle(a.debut, a.fin, d))
            && self.bulles.iter().all(|b| b.valide(self.acteurs.len(), d))
    }
}

impl Tutoriel {
    /// Bornes de chaque champ.
    pub fn valide(&self) -> bool {
        identifiant_valide(&self.id)
            && identifiant_valide(&self.scenario)
            && texte_valide(&self.chapitre, TITRE_MAX)
            && texte_valide(&self.titre, TITRE_MAX)
            && !self.etapes.is_empty()
            && self.etapes.iter().all(Etape::valide)
    }
}

impl Ordonne for Tutoriel {
    type Cle = String;
    fn cle(&self) -> String {
        self.id.clone()
    }
}

/// Genre d'un modèle : un octet.
struct Genre;
impl Format<GenreModele> for Genre {
    fn ecrire(w: &mut Writer, v: &GenreModele) {
        w.u8(*v as u8);
    }
    fn lire(r: &mut Reader<'_>) -> Result<GenreModele> {
        GenreModele::de_code(r.u8()?).ok_or(Invalid)
    }
}

/// Un point : deux entiers.
struct Point;
impl Format<[i16; 2]> for Point {
    fn ecrire(w: &mut Writer, v: &[i16; 2]) {
        v.iter().for_each(|x| w.i16(*x));
    }
    fn lire(r: &mut Reader<'_>) -> Result<[i16; 2]> {
        Ok([r.i16()?, r.i16()?])
    }
}

codec_enum!(Image {
    0 => Rien(),
    1 => Dessin(rang: U8),
    2 => Symbole(rang: U8),
    3 => Forme(rang: U8),
    4 => Modele { genre: Genre, id: Chaine },
    5 => Icone { categorie: Chaine, id: Chaine },
});
codec_struct!(Cle { t: U16, place: Point, rotation: I16, echelle: U16, opacite: U8, niveau: U8 });
codec_struct!(Trait { de: Point, a: Point, couleur: U8, fleche: Booleen, debut: U16, trace: U16, fin: U16 });
codec_struct!(Geste { t: U16, place: Point, geste: U8 });
codec_struct!(Appui { touche: U8, debut: U16, fin: U16 });
codec_struct!(Bulle { acteur: U8, cote: U8, debut: U16, fin: U16, texte: Chaine });
codec_struct!(Acteur {
    image: Lui,
    couleur: U8,
    etiquette: Chaine,
    taille: U16,
    hauteur: U16,
    miroir: Booleen,
    cles: Liste<Lui, CLES_MAX>,
});
codec_struct!(Etape {
    texte: Chaine,
    fond: U8,
    duree: U16,
    acteurs: Liste<Lui, ACTEURS_MAX>,
    traits: Liste<Lui, SIGNES_MAX>,
    curseur: Liste<Lui, CLES_MAX>,
    touches: Liste<Lui, SIGNES_MAX>,
    bulles: Liste<Lui, SIGNES_MAX>,
});
codec_struct!(Tutoriel {
    id: Chaine,
    scenario: Chaine,
    chapitre: Chaine,
    ordre: U16,
    titre: Chaine,
    etapes: Liste<Lui, ETAPES_MAX>,
});

/// Écrit les tutoriels.
pub(super) fn ecrire(v: &[Tutoriel], w: &mut Writer) {
    w.varint(v.len() as u64);
    for t in v {
        t.ecrire(w);
    }
}

/// Lit les tutoriels : triés par identifiant, chacun à sa place dans le menu de son scénario.
pub(super) fn lire(r: &mut Reader<'_>) -> Result<Vec<Tutoriel>> {
    let v: Vec<Tutoriel> = Croissants::<Lui, TUTORIELS_MAX>::lire(r)?;
    let mut places = BTreeSet::new();
    let bons = v.iter().all(|t| t.valide() && places.insert((t.scenario.as_str(), t.ordre)));
    if bons { Ok(v) } else { Err(Invalid) }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn cle(t: u16, x: i16) -> Cle {
        Cle { t, place: [x, 500], rotation: -90, echelle: 100, opacite: 100, niveau: 0 }
    }

    fn acteur(image: Image) -> Acteur {
        Acteur {
            image,
            couleur: 1,
            etiquette: "Griffon".into(),
            taille: 120,
            hauteur: 0,
            miroir: true,
            cles: vec![cle(0, -200), cle(300, 700)],
        }
    }

    fn etape() -> Etape {
        let images = [
            Image::Rien,
            Image::Dessin(31),
            Image::Symbole(10),
            Image::Forme(5),
            Image::Modele { genre: GenreModele::Unite, id: "griffon".into() },
            Image::Icone { categorie: "alertes".into(), id: "contact".into() },
        ];
        Etape {
            texte: "Appuyez sur {touche:monter}, puis cliquez.".into(),
            fond: 0,
            duree: 600,
            acteurs: images.map(acteur).to_vec(),
            traits: vec![Trait {
                de: [100, 100],
                a: [900, 100],
                couleur: 9,
                fleche: true,
                debut: 10,
                trace: 50,
                fin: 600,
            }],
            curseur: vec![Geste { t: 0, place: [0, 0], geste: 0 }, Geste { t: 100, place: [500, 500], geste: 6 }],
            touches: vec![Appui { touche: 15, debut: 50, fin: 80 }],
            bulles: vec![Bulle { acteur: 5, cote: 3, debut: 0, fin: 600, texte: "Il monte.".into() }],
        }
    }

    pub(in crate::affichage) fn tutoriel(id: &str, ordre: u16) -> Tutoriel {
        Tutoriel {
            id: id.into(),
            scenario: "officiel".into(),
            chapitre: "Premiers pas".into(),
            ordre,
            titre: "La caméra".into(),
            etapes: vec![etape()],
        }
    }

    fn relire(v: &[Tutoriel]) -> Result<Vec<Tutoriel>> {
        let mut w = Writer::default();
        ecrire(v, &mut w);
        let mut r = Reader::new(&w.buf);
        let lus = lire(&mut r)?;
        r.finish()?;
        Ok(lus)
    }

    #[test]
    fn aller_retour() {
        let v = [tutoriel("camera", 2), tutoriel("carte", 1)];
        assert_eq!(relire(&v).as_deref(), Ok(&v[..]));
        assert_eq!(relire(&[]), Ok(Vec::new()));
        let ailleurs = Tutoriel { scenario: "autre".into(), ..tutoriel("carte", 2) };
        assert!(relire(&[tutoriel("camera", 2), ailleurs]).is_ok(), "même place, autre scénario");
    }

    #[test]
    fn listes_sans_doublon() {
        for l in [&FONDS[..], &COULEURS, &FORMES, &DESSINS, &SYMBOLES, &GESTES, &COTES, &TOUCHES] {
            let uniques: BTreeSet<&str> = l.iter().copied().collect();
            assert_eq!(uniques.len(), l.len(), "{l:?}");
            assert!(l.iter().copied().all(identifiant_valide), "{l:?}");
        }
        assert_eq!(rang(&GESTES, "clic-droit"), Some(2));
        assert_eq!(rang(&GESTES, "clac"), None);
    }

    #[test]
    fn textes_decoupes() {
        use Morceau::{Mots, Touche};
        assert_eq!(
            decouper("Appuyez sur {touche:monter}{touche:echap}."),
            Some(vec![Mots("Appuyez sur "), Touche(15), Touche(43), Mots(".")])
        );
        assert_eq!(decouper("Sans touche"), Some(vec![Mots("Sans touche")]));
        for faux in ["{touche:monte}", "{monter}", "{touche:monter", "touche:monter}", "a } b {touche:monter}"] {
            assert_eq!(decouper(faux), None, "{faux}");
        }
        assert!(texte_valide("Été", 3));
        for faux in ["", " a", "a ", "a\nb", "abcd"] {
            assert!(!texte_valide(faux, 3), "{faux:?}");
        }
    }

    /// Refusé une fois `f` appliqué au tutoriel d'essai.
    fn refuse(quoi: &str, f: impl Fn(&mut Tutoriel)) {
        let mut t = tutoriel("camera", 1);
        assert!(relire(std::slice::from_ref(&t)).is_ok());
        f(&mut t);
        assert_eq!(relire(&[t]), Err(Invalid), "{quoi}");
    }

    #[test]
    fn refus_du_menu() {
        assert_eq!(relire(&[tutoriel("carte", 1), tutoriel("camera", 2)]), Err(Invalid), "désordre");
        assert_eq!(relire(&[tutoriel("camera", 1), tutoriel("carte", 1)]), Err(Invalid), "même place");
        refuse("identifiant", |t| t.id = "Caméra".into());
        refuse("scénario", |t| t.scenario = String::new());
        refuse("titre", |t| t.titre = "a".repeat(TITRE_MAX + 1));
        refuse("chapitre", |t| t.chapitre = " ".into());
        refuse("sans étape", |t| t.etapes.clear());
        refuse("trop d'étapes", |t| t.etapes = vec![etape(); ETAPES_MAX + 1]);
    }

    #[test]
    fn refus_de_la_scene() {
        let e = |quoi: &str, f: fn(&mut Etape)| refuse(quoi, |t| f(&mut t.etapes[0]));
        e("texte", |e| e.texte = "{touche:vol}".into());
        e("fond", |e| e.fond = FONDS.len() as u8);
        e("trop court", |e| e.duree = DUREES[0] - 1);
        e("trop long", |e| e.duree = DUREES[1] + 1);
        e("dessin", |e| e.acteurs[1].image = Image::Dessin(DESSINS.len() as u8));
        e("modèle", |e| e.acteurs[4].image = Image::Modele { genre: GenreModele::Arme, id: "../x".into() });
        e("couleur", |e| e.acteurs[0].couleur = COULEURS.len() as u8);
        e("taille", |e| e.acteurs[0].taille = 0);
        e("sans clé", |e| e.acteurs[0].cles.clear());
        e("clés serrées", |e| e.acteurs[0].cles[1].t = ECART_MIN - 1);
        e("clé hors de la boucle", |e| e.acteurs[0].cles[1].t = 601);
        e("place", |e| e.acteurs[0].cles[0].place[0] = PLACES[0] - 1);
        e("opacité", |e| e.acteurs[0].cles[0].opacite = 101);
        e("rotation", |e| e.acteurs[0].cles[0].rotation = i16::MIN);
        e("trait nul", |e| e.traits[0].a = e.traits[0].de);
        e("trait entier avant de commencer", |e| e.traits[0].trace = 5);
        e("geste", |e| e.curseur[0].geste = GESTES.len() as u8);
        e("curseur à rebours", |e| e.curseur[0].t = 200);
        e("touche", |e| e.touches[0].touche = TOUCHES.len() as u8);
        e("touche à rebours", |e| e.touches[0].fin = 10);
        e("bulle sans acteur", |e| e.bulles[0].acteur = 6);
        e("bulle muette", |e| e.bulles[0].texte.clear());
    }
}
