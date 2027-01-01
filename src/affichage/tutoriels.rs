//! Tutoriels : ce que le menu du même nom montre au joueur. Le mod les écrit, le serveur les envoie, le client les joue.
//!
//! Un tutoriel est une suite d'étapes. Une étape a un texte et un film du jeu qui boucle, publié avec les assets
//! ([`Place::Film`](crate::asset::Place::Film)) ; par-dessus, calés sur lui, ce que fait la souris, les touches qu'on
//! appuie et des bulles.
//!
//! Unités : temps en centièmes de seconde, positions en millièmes de l'image.

use std::collections::BTreeSet;

use crate::asset::modele_valide;
use crate::codec::format::{Chaine, Cle as Ordonne, Croissants, Liste, Lui, U8, U16};
use crate::codec::{Codec, Format, Invalid, Reader, Result, Writer, codec_struct};
use crate::identifiant::identifiant_valide;

/// Tutoriels au plus.
pub const TUTORIELS_MAX: usize = 128;
/// Étapes au plus dans un tutoriel.
pub const ETAPES_MAX: usize = 8;
/// Gestes, touches ou bulles au plus dans une étape.
pub const SIGNES_MAX: usize = 16;
/// Durée d'une boucle (centièmes de seconde).
pub const DUREES: [u16; 2] = [200, 3000];
/// Temps entre deux gestes, et durée d'une touche ou d'une bulle, au moins (centièmes) : rien ne peut clignoter plus de
/// trois fois par seconde (WCAG 2.3.1).
pub const ECART_MIN: u16 = 20;
/// Où un geste ou une bulle peut être (millièmes de l'image).
pub const PLACES: [i16; 2] = [0, 1000];
/// Longueur du texte d'une étape, d'une bulle et d'un titre (caractères).
pub const TEXTE_MAX: usize = 220;
/// Voir [`TEXTE_MAX`].
pub const BULLE_MAX: usize = 90;
/// Voir [`TEXTE_MAX`].
pub const TITRE_MAX: usize = 44;

/// Ce que fait la souris, dans l'ordre des codes. `glisser` : le bouton reste appuyé jusqu'au geste suivant.
pub const GESTES: [&str; 7] = ["aucun", "clic", "clic-droit", "double-clic", "glisser", "glisser-milieu", "molette"];
/// Côté d'une bulle, vu de ce qu'elle montre, dans l'ordre des codes.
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
    /// Chapitre du menu ; ceux d'un même chapitre se suivent.
    pub chapitre: String,
    /// Place dans le menu, unique.
    pub ordre: u16,
    /// Titre.
    pub titre: String,
    /// Étapes, dans l'ordre.
    pub etapes: Vec<Etape>,
}

/// Une étape : un texte et son film.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Etape {
    /// Une ou deux phrases ; `{touche:…}` y nomme une touche.
    pub texte: String,
    /// Film du jeu : un asset de la publication.
    pub film: String,
    /// Durée de la boucle : celle du film.
    pub duree: u16,
    /// Ce que fait la souris, qu'on voit dans le film.
    pub gestes: Vec<Geste>,
    /// Touches montrées en bas de l'image.
    pub touches: Vec<Appui>,
    /// Bulles.
    pub bulles: Vec<Bulle>,
}

/// Un geste de la souris.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geste {
    /// Instant.
    pub t: u16,
    /// Où, de gauche à droite puis de haut en bas.
    pub place: [i16; 2],
    /// Rang dans [`GESTES`].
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

/// Une bulle, dont la pointe montre un endroit de l'image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bulle {
    /// Ce qu'elle montre.
    pub place: [i16; 2],
    /// Rang de son côté dans [`COTES`].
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

/// Un point de l'image.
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

impl Bulle {
    fn valide(&self, duree: u16) -> bool {
        place_valide(self.place)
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
            && modele_valide(&self.film)
            && (DUREES[0]..=DUREES[1]).contains(&d)
            && self.gestes.iter().all(|g| place_valide(g.place) && connu(&GESTES, g.geste))
            && espaces(self.gestes.iter().map(|g| g.t), d)
            && self.touches.iter().all(|a| connu(&TOUCHES, a.touche) && dans_la_boucle(a.debut, a.fin, d))
            && self.bulles.iter().all(|b| b.valide(d))
    }
}

impl Tutoriel {
    /// Bornes de chaque champ.
    pub fn valide(&self) -> bool {
        identifiant_valide(&self.id)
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

codec_struct!(Geste { t: U16, place: Point, geste: U8 });
codec_struct!(Appui { touche: U8, debut: U16, fin: U16 });
codec_struct!(Bulle { place: Point, cote: U8, debut: U16, fin: U16, texte: Chaine });
codec_struct!(Etape {
    texte: Chaine,
    film: Chaine,
    duree: U16,
    gestes: Liste<Lui, SIGNES_MAX>,
    touches: Liste<Lui, SIGNES_MAX>,
    bulles: Liste<Lui, SIGNES_MAX>,
});
codec_struct!(Tutoriel {
    id: Chaine,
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

/// Lit les tutoriels : triés par identifiant, chacun à sa place dans le menu.
pub(super) fn lire(r: &mut Reader<'_>) -> Result<Vec<Tutoriel>> {
    let v: Vec<Tutoriel> = Croissants::<Lui, TUTORIELS_MAX>::lire(r)?;
    let mut places = BTreeSet::new();
    let bons = v.iter().all(|t| t.valide() && places.insert(t.ordre));
    if bons { Ok(v) } else { Err(Invalid) }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn etape() -> Etape {
        Etape {
            texte: "Appuyez sur {touche:monter}, puis cliquez.".into(),
            film: "monter-1".into(),
            duree: 600,
            gestes: vec![Geste { t: 0, place: [0, 0], geste: 0 }, Geste { t: 100, place: [500, 1000], geste: 6 }],
            touches: vec![Appui { touche: 15, debut: 50, fin: 80 }],
            bulles: vec![Bulle { place: [300, 400], cote: 3, debut: 0, fin: 600, texte: "Il monte.".into() }],
        }
    }

    pub(in crate::affichage) fn tutoriel(id: &str, ordre: u16) -> Tutoriel {
        Tutoriel {
            id: id.into(),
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
    }

    #[test]
    fn listes_sans_doublon() {
        for l in [&GESTES[..], &COTES, &TOUCHES] {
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
        refuse("titre", |t| t.titre = "a".repeat(TITRE_MAX + 1));
        refuse("chapitre", |t| t.chapitre = " ".into());
        refuse("sans étape", |t| t.etapes.clear());
        refuse("trop d'étapes", |t| t.etapes = vec![etape(); ETAPES_MAX + 1]);
    }

    #[test]
    fn refus_d_une_etape() {
        let e = |quoi: &str, f: fn(&mut Etape)| refuse(quoi, |t| f(&mut t.etapes[0]));
        e("texte", |e| e.texte = "{touche:vol}".into());
        e("sans film", |e| e.film.clear());
        e("film", |e| e.film = "../x".into());
        e("trop court", |e| e.duree = DUREES[0] - 1);
        e("trop long", |e| e.duree = DUREES[1] + 1);
        e("geste", |e| e.gestes[0].geste = GESTES.len() as u8);
        e("geste hors de l'image", |e| e.gestes[0].place[0] = PLACES[1] + 1);
        e("gestes serrés", |e| e.gestes[1].t = ECART_MIN - 1);
        e("gestes à rebours", |e| e.gestes[0].t = 200);
        e("geste hors de la boucle", |e| e.gestes[1].t = 601);
        e("touche", |e| e.touches[0].touche = TOUCHES.len() as u8);
        e("touche à rebours", |e| e.touches[0].fin = 10);
        e("bulle hors de l'image", |e| e.bulles[0].place[1] = PLACES[0] - 1);
        e("côté", |e| e.bulles[0].cote = COTES.len() as u8);
        e("bulle muette", |e| e.bulles[0].texte.clear());
    }
}
