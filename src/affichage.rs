//! Affichage compilé : ce qui ne fait qu'afficher (B-02, E-02, F-03), à part
//! du catalogue : **hors du hash d'état**, avec son propre hash (hash
//! d'affichage). Changer un style ne remet pas le monde à zéro.
//!
//! Le serveur le compile depuis les objets `style` des mods (beta1-server,
//! module `catalogue`) et l'envoie tel quel au client au handshake
//! ([`ServerMessage::Welcome`](crate::protocol::ServerMessage::Welcome)).
//! Analogie : le catalogue est la configuration du service, l'affichage est
//! son thème ; ils ne se déploient pas au même rythme.
//!
//! Pour l'instant : les **styles régionaux** des bâtiments, par département
//! (teintes des murs et des toits selon le matériau de la BD TOPO, façades), et
//! le **modèle 3D** de chaque type d'unité ou d'aéronef (`modeles/vehicules.p24v`
//! de beta1-assets) et de chaque construction (`modeles/constructions.p24v`). Hors du
//! fingerprint du protocole : format propre ([`FORMAT`]). Décodage strict,
//! une seule écriture possible, fuzzé.

use crate::catalogue::identifiant_valide;
use crate::codec::{Invalid, Reader, Result, Writer};

/// Version de l'encodage binaire de l'affichage.
pub const FORMAT: u8 = 4;
const MAGIC: &[u8; 4] = b"AFFI";

/// Matériaux des murs, dans l'ordre des codes (premier chiffre du code des
/// fichiers fonciers repris par la BD TOPO) ; 0 : inconnu (0, 7, 8, 9, absent).
pub const MURS: [&str; 7] = ["inconnu", "pierre", "meuliere", "beton", "briques", "agglomere", "bois"];
/// Matériaux des toits, dans l'ordre des codes ; 0 : inconnu.
pub const TOITS: [&str; 5] = ["inconnu", "tuiles", "ardoises", "zinc", "beton"];
/// Teintes au plus par matériau.
pub const TEINTES_MAX: usize = 16;
/// Identifiant du style des départements qu'aucun autre ne cite (obligatoire).
pub const DEFAUT: &str = "defaut";

/// Teinte sRGB.
pub type Teinte = [u8; 3];
/// Couleurs de volets au plus par style.
pub const VOLETS_MAX: usize = 4;

/// Façades d'un style (B-02), en petits entiers : décimètres et pourcentages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facade {
    /// Largeur visée d'une travée (dm, 20 à 60) : chaque mur en compte un nombre entier.
    pub travee_dm: u8,
    /// Largeur moyenne d'une fenêtre, en % de la travée (15 à 80).
    pub fenetre_largeur: u8,
    /// Hauteur moyenne d'une fenêtre, en % du niveau (20 à 80).
    pub fenetre_hauteur: u8,
    /// Couleurs des volets (1 à 4) ; une tirée par bâtiment.
    pub volets: Vec<Teinte>,
    /// Fenêtres aux volets fermés (%).
    pub volets_fermes: u8,
    /// Vitres brisées (%).
    pub vitres_brisees: u8,
    /// Fenêtres murées (%) ; les trois parts font 100 au plus.
    pub fenetres_murees: u8,
    /// Bâtiments à balcons filants, au deuxième et au dernier étage (%).
    pub balcons: u8,
}

impl Default for Facade {
    /// Valeurs de départ : travées de 3 m, un volet fermé sur cinq.
    fn default() -> Facade {
        Facade {
            travee_dm: 30,
            fenetre_largeur: 40,
            fenetre_hauteur: 55,
            volets: vec![[74, 90, 72], [106, 106, 98], [226, 222, 212]],
            volets_fermes: 20,
            vitres_brisees: 6,
            fenetres_murees: 4,
            balcons: 0,
        }
    }
}

impl Facade {
    /// Bornes de chaque paramètre (celles que vérifie le décodage).
    pub fn valide(&self) -> bool {
        (20..=60).contains(&self.travee_dm)
            && (15..=80).contains(&self.fenetre_largeur)
            && (20..=80).contains(&self.fenetre_hauteur)
            && (1..=VOLETS_MAX).contains(&self.volets.len())
            && u16::from(self.volets_fermes) + u16::from(self.vitres_brisees) + u16::from(self.fenetres_murees) <= 100
            && self.balcons <= 100
    }
}

/// Style régional : départements et teintes par matériau ; une teinte est
/// tirée par bâtiment, toujours la même.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Style {
    /// Identifiant (nom du fichier du mod).
    pub id: String,
    /// Départements (`D029`, `D02A`, `D974`), triés ; vide pour le style par défaut.
    pub departements: Vec<String>,
    /// Teintes des murs, par matériau ([`MURS`]).
    pub murs: [Vec<Teinte>; MURS.len()],
    /// Teintes des toits, par matériau ([`TOITS`]).
    pub toits: [Vec<Teinte>; TOITS.len()],
    /// Façades.
    pub facade: Facade,
}

/// Genre d'objet du catalogue qui a un modèle 3D.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GenreModele {
    /// Type d'unité (véhicule terrestre).
    Unite = 0,
    /// Type d'aéronef.
    Aeronef = 1,
    /// Type de construction.
    Construction = 2,
    /// Type de navire.
    Navire = 3,
}

impl GenreModele {
    /// Fichier de la publication d'assets où sont les modèles de ce genre.
    pub fn fichier(self) -> &'static str {
        match self {
            GenreModele::Unite | GenreModele::Aeronef | GenreModele::Navire => "modeles/vehicules.p24v",
            GenreModele::Construction => "modeles/constructions.p24v",
        }
    }
}

/// Modèle 3D d'un type du catalogue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Modele {
    /// Genre de l'objet.
    pub genre: GenreModele,
    /// Identifiant de l'objet dans le catalogue.
    pub id: String,
    /// Nom du modèle dans le fichier de son genre ([`GenreModele::fichier`]) : identifiant du
    /// manifeste de beta1-assets, sans l'auteur.
    pub modele: String,
}

/// Contenu de l'affichage, avant son hash.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Contenu {
    /// Styles, triés par identifiant ; `defaut` obligatoire.
    pub styles: Vec<Style>,
    /// Modèles, triés par (genre, identifiant), sans doublon.
    pub modeles: Vec<Modele>,
}

/// Affichage compilé, en lecture seule ; son hash est celui de son encodage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Affichage {
    contenu: Contenu,
    octets: Vec<u8>,
    hash: [u8; 32],
    defaut: usize,
}

/// Code de département valide : `D` puis trois chiffres ou lettres majuscules.
pub fn departement_valide(d: &str) -> bool {
    d.len() == 4 && d.starts_with('D') && d.bytes().skip(1).all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
}

impl Affichage {
    /// Affichage d'un contenu ; refuse ce que [`Affichage::decode`] refuserait.
    pub fn new(contenu: Contenu) -> Result<Affichage> {
        Affichage::decode(&encode(&contenu))
    }

    /// Décode un affichage reçu du serveur.
    pub fn decode(b: &[u8]) -> Result<Affichage> {
        let contenu = decode(b)?;
        let defaut = contenu.styles.iter().position(|s| s.id == DEFAUT).ok_or(Invalid)?;
        Ok(Affichage { contenu, octets: b.to_vec(), hash: *blake3::hash(b).as_bytes(), defaut })
    }

    /// Contenu.
    pub fn contenu(&self) -> &Contenu {
        &self.contenu
    }
    /// Encodage binaire, celui qu'on envoie au client.
    pub fn octets(&self) -> &[u8] {
        &self.octets
    }
    /// Hash d'affichage : BLAKE3 de l'encodage.
    pub fn hash(&self) -> [u8; 32] {
        self.hash
    }
    /// Modèle 3D d'un type du catalogue, s'il en a un.
    pub fn modele(&self, genre: GenreModele, id: &str) -> Option<&str> {
        let m = &self.contenu.modeles;
        m.binary_search_by(|x| (x.genre, x.id.as_str()).cmp(&(genre, id))).ok().map(|k| m[k].modele.as_str())
    }
    /// Style d'un département : celui qui le cite, sinon `defaut`.
    pub fn style(&self, departement: &str) -> &Style {
        let s = &self.contenu.styles;
        s.iter()
            .find(|s| s.departements.binary_search_by(|d| d.as_str().cmp(departement)).is_ok())
            .unwrap_or(&s[self.defaut])
    }
}

fn encode(c: &Contenu) -> Vec<u8> {
    let mut w = Writer::default();
    w.bytes(MAGIC);
    w.u8(FORMAT);
    w.varint(c.styles.len() as u64);
    for s in &c.styles {
        w.string(&s.id);
        w.varint(s.departements.len() as u64);
        for d in &s.departements {
            w.string(d);
        }
        for l in s.murs.iter().chain(s.toits.iter()).chain(std::iter::once(&s.facade.volets)) {
            w.varint(l.len() as u64);
            for t in l {
                w.bytes(t);
            }
        }
        let f = &s.facade;
        for v in [
            f.travee_dm,
            f.fenetre_largeur,
            f.fenetre_hauteur,
            f.volets_fermes,
            f.vitres_brisees,
            f.fenetres_murees,
            f.balcons,
        ] {
            w.u8(v);
        }
    }
    w.varint(c.modeles.len() as u64);
    for m in &c.modeles {
        w.u8(m.genre as u8);
        w.string(&m.id);
        w.string(&m.modele);
    }
    w.buf
}

fn teintes(r: &mut Reader<'_>) -> Result<Vec<Teinte>> {
    let n = r.count()?;
    if n == 0 || n > TEINTES_MAX {
        return Err(Invalid);
    }
    (0..n).map(|_| r.bytes::<3>()).collect()
}

fn decode(b: &[u8]) -> Result<Contenu> {
    let mut r = Reader::new(b);
    if &r.bytes::<4>()? != MAGIC || r.u8()? != FORMAT {
        return Err(Invalid);
    }
    let mut c = Contenu::default();
    let mut tous: Vec<String> = Vec::new();
    for _ in 0..r.count()? {
        let id = r.string()?;
        if !identifiant_valide(&id) || c.styles.last().is_some_and(|p| p.id >= id) {
            return Err(Invalid);
        }
        let mut departements: Vec<String> = Vec::new();
        for _ in 0..r.count()? {
            let d = r.string()?;
            if !departement_valide(&d) || departements.last().is_some_and(|p| *p >= d) {
                return Err(Invalid);
            }
            departements.push(d);
        }
        // Le style par défaut ne cite aucun département ; les autres en citent au moins un.
        if (id == DEFAUT) != departements.is_empty() {
            return Err(Invalid);
        }
        tous.extend(departements.iter().cloned());
        let murs = [(); MURS.len()].map(|()| teintes(&mut r));
        let toits = [(); TOITS.len()].map(|()| teintes(&mut r));
        let (murs, toits) =
            (murs.into_iter().collect::<Result<Vec<_>>>()?, toits.into_iter().collect::<Result<Vec<_>>>()?);
        let volets = teintes(&mut r)?;
        let mut v = [0u8; 7];
        for x in &mut v {
            *x = r.u8()?;
        }
        let facade = Facade {
            travee_dm: v[0],
            fenetre_largeur: v[1],
            fenetre_hauteur: v[2],
            volets,
            volets_fermes: v[3],
            vitres_brisees: v[4],
            fenetres_murees: v[5],
            balcons: v[6],
        };
        if !facade.valide() {
            return Err(Invalid);
        }
        c.styles.push(Style {
            id,
            departements,
            murs: murs.try_into().map_err(|_| Invalid)?,
            toits: toits.try_into().map_err(|_| Invalid)?,
            facade,
        });
    }
    for _ in 0..r.count()? {
        let genre = match r.u8()? {
            0 => GenreModele::Unite,
            1 => GenreModele::Aeronef,
            2 => GenreModele::Construction,
            3 => GenreModele::Navire,
            _ => return Err(Invalid),
        };
        let (id, modele) = (r.string()?, r.string()?);
        let apres = c.modeles.last().is_none_or(|p| (p.genre, p.id.as_str()) < (genre, id.as_str()));
        if !identifiant_valide(&id) || !identifiant_valide(&modele) || !apres {
            return Err(Invalid);
        }
        c.modeles.push(Modele { genre, id, modele });
    }
    r.finish()?;
    // Un département dans un seul style.
    tous.sort();
    if tous.windows(2).any(|w| w[0] == w[1]) {
        return Err(Invalid);
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(id: &str, deps: &[&str], t: u8) -> Style {
        Style {
            id: id.into(),
            departements: deps.iter().map(|d| (*d).to_owned()).collect(),
            murs: [(); 7].map(|()| vec![[t, t, t]]),
            toits: [(); 5].map(|()| vec![[t, 0, 0], [0, t, 0]]),
            facade: Facade::default(),
        }
    }

    #[test]
    fn aller_retour_et_recherche() {
        let m = |genre, id: &str, modele: &str| Modele { genre, id: id.into(), modele: modele.into() };
        let c = Contenu {
            styles: vec![style("bretagne", &["D022", "D029"], 9), style(DEFAUT, &[], 1)],
            modeles: vec![
                m(GenreModele::Unite, "leclerc", "leclerc-xlr"),
                m(GenreModele::Unite, "vbci", "vbci"),
                m(GenreModele::Aeronef, "nh90-caiman-tth", "nh90-caiman"),
                m(GenreModele::Construction, "hesco", "hesco"),
            ],
        };
        let a = Affichage::new(c.clone()).unwrap_or_else(|_| panic!());
        assert_eq!(a.contenu(), &c);
        assert_eq!(Affichage::decode(a.octets()), Ok(a.clone()));
        assert_eq!(a.style("D029").id, "bretagne");
        assert_eq!(a.style("D075").id, DEFAUT);
        assert_ne!(a.hash(), [0; 32]);
        assert!(departement_valide("D02A") && departement_valide("D974") && !departement_valide("29"));
        assert_eq!(a.modele(GenreModele::Unite, "leclerc"), Some("leclerc-xlr"));
        assert_eq!(a.modele(GenreModele::Aeronef, "nh90-caiman-tth"), Some("nh90-caiman"));
        assert_eq!(a.modele(GenreModele::Unite, "nh90-caiman-tth"), None);
        assert_eq!(a.modele(GenreModele::Construction, "hesco"), Some("hesco"));
        assert_eq!(GenreModele::Construction.fichier(), "modeles/constructions.p24v");
        // Modèles non triés, en double, ou nom invalide.
        for modeles in [
            vec![m(GenreModele::Aeronef, "a", "a"), m(GenreModele::Unite, "b", "b")],
            vec![m(GenreModele::Unite, "a", "a"), m(GenreModele::Unite, "a", "b")],
            vec![m(GenreModele::Unite, "a", "")],
        ] {
            assert_eq!(Affichage::new(Contenu { styles: vec![style(DEFAUT, &[], 1)], modeles }), Err(Invalid));
        }
    }

    #[test]
    fn refus() {
        // Sans style par défaut ; départements en double ; styles non triés ; défaut avec départements.
        for c in [
            vec![style("bretagne", &["D029"], 9)],
            vec![style("bretagne", &["D029"], 9), style(DEFAUT, &[], 1), style("finistere", &["D029"], 2)],
            vec![style(DEFAUT, &[], 1), style("bretagne", &["D029"], 9)],
            vec![style(DEFAUT, &["D029"], 1)],
        ] {
            assert_eq!(Affichage::new(Contenu { styles: c, modeles: Vec::new() }), Err(Invalid));
        }
        // Façade hors bornes ; trop de volets.
        for f in [
            Facade { travee_dm: 10, ..Facade::default() },
            Facade { volets_fermes: 60, vitres_brisees: 30, fenetres_murees: 20, ..Facade::default() },
            Facade { volets: vec![[0; 3]; 5], ..Facade::default() },
        ] {
            let mut s = style(DEFAUT, &[], 1);
            s.facade = f;
            assert_eq!(Affichage::new(Contenu { styles: vec![s], modeles: Vec::new() }), Err(Invalid));
        }
        // Liste de teintes vide.
        let mut s = style(DEFAUT, &[], 1);
        s.murs[3].clear();
        assert_eq!(Affichage::new(Contenu { styles: vec![s], modeles: Vec::new() }), Err(Invalid));
        // Octet de trop.
        let a = Affichage::new(Contenu { styles: vec![style(DEFAUT, &[], 1)], modeles: Vec::new() })
            .unwrap_or_else(|_| panic!());
        let mut b = a.octets().to_vec();
        b.push(0);
        assert_eq!(Affichage::decode(&b), Err(Invalid));
    }
}
