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
//! (teintes des murs et des toits selon le matériau de la BD TOPO, façades, familles
//! d'habitat), le
//! **modèle 3D** de chaque type d'unité, d'aéronef, de navire ou d'arme (`modeles/vehicules.p24v`
//! de beta1-assets), de chaque construction (`modeles/constructions.p24v`) et de chaque
//! ressource (`modeles/objets-projet.p24v`), le **marquage** des routes (nombres de l'IISR,
//! profil en long, ponts générés, têtes de tunnel et voies ferrées, C-09), les **grands
//! ouvrages** célèbres ([`grands_ouvrages`]), le **mobilier** des rues ([`mobilier`]) et l'identité des
//! **civils** ([`civils`]), les **catégories de lieux** de la carte ([`lieux`]), les
//! **places visibles** des véhicules ouverts ([`sieges`]), les **bruits** des armes, des munitions et des moteurs
//! ([`bruits`]), les **saisons** des arbres ([`saisons`]), les **signes** de la carte ([`signes`]), les **monuments**
//! ([`monuments`]), les **tutoriels** ([`tutoriels`]). Format propre ([`FORMAT`]), dans le fingerprint du protocole
//! (`build.rs`). Décodage strict, une seule écriture possible, fuzzé.

pub mod bruits;
pub mod civils;
pub mod grands_ouvrages;
pub mod lieux;
pub mod mobilier;
pub mod monuments;
pub mod saisons;
pub mod sieges;
pub mod signes;
pub mod tutoriels;

use std::collections::BTreeSet;

use crate::asset::{Place, modele_valide};
use crate::codec::{Invalid, Reader, Result, Writer};
use crate::identifiant::identifiant_valide;
use bruits::{Bruit, Occasion};
use civils::Civils;
use grands_ouvrages::GrandOuvrage;
use lieux::CategorieLieux;
use monuments::Monument;
use saisons::Saison;
use sieges::{Siege, Sieges};
use signes::{Signe, SigneDeType};
use tutoriels::Tutoriel;

/// Version de l'encodage binaire de l'affichage (5 : marquage des routes ; 6 : ouvrages ;
/// 7 : familles d'habitat des styles ; 8 : modèles des ressources, grands ouvrages ;
/// 9 : modèles des armes ; 10 : mobilier des rues ; 12 : civils ; 13 : catégories de lieux ;
/// 14 : places visibles ; 15 : bruits, saisons, signes ; 16 : monuments ; 17 : tutoriels ;
/// 18 : leurs films).
pub const FORMAT: u8 = 18;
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

/// Familles d'habitat que le client sait bâtir (B-02), dans l'ordre des codes : maison de
/// pierre, maison de rangée en brique, immeuble de rapport, pavillon en meulière, pavillon de
/// lotissement, mas, maison à colombages, maison de ville en brique, chalet, case créole, maison
/// de bois de l'Atlantique nord, barre de logements. Une nouvelle famille s'ajoute à la fin.
pub const HABITATS: [&str; 12] = [
    "pierre",
    "rangee",
    "rapport",
    "meuliere",
    "pavillon",
    "mas",
    "colombages",
    "toulousaine",
    "chalet",
    "creole",
    "atlantique",
    "barre",
];

/// Rang d'une famille d'habitat dans [`HABITATS`].
pub fn habitat(id: &str) -> Option<u8> {
    HABITATS.iter().position(|h| *h == id).map(|k| k as u8)
}

/// Familles d'habitat d'un style (B-02), en rangs dans [`HABITATS`] : le client en choisit une
/// par bâtiment, d'après ses murs, ses étages et ses voisins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Habitat {
    /// Maison ancienne : murs de pierre, de brique ou de bois, ou inconnus.
    pub ancienne: u8,
    /// Maison récente : murs de béton ou d'aggloméré.
    pub recente: u8,
    /// Maison de ville, étroite, prise entre deux voisines.
    pub ville: u8,
    /// Immeuble ancien.
    pub immeuble: u8,
    /// Immeuble récent : béton, toit-terrasse, ou beaucoup d'étages.
    pub ensemble: u8,
}

impl Default for Habitat {
    /// Valeurs de départ : celles du style par défaut.
    fn default() -> Habitat {
        Habitat { ancienne: 0, recente: 4, ville: 0, immeuble: 2, ensemble: 11 }
    }
}

impl Habitat {
    /// Rangs, dans l'ordre de l'encodage.
    pub fn rangs(&self) -> [u8; 5] {
        [self.ancienne, self.recente, self.ville, self.immeuble, self.ensemble]
    }

    /// Toutes les familles sont connues.
    pub fn valide(&self) -> bool {
        self.rangs().iter().all(|k| usize::from(*k) < HABITATS.len())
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
    /// Familles d'habitat.
    pub habitat: Habitat,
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
    /// Ressource : famille de ses piles dans un dépôt (`palette-<modèle>`, `tas-<modèle>`).
    Ressource = 4,
    /// Arme portée ou de bord, vue seule (encyclopédie).
    Arme = 5,
}

impl GenreModele {
    /// Le genre de ce code sur le fil.
    pub(crate) fn de_code(code: u8) -> Option<GenreModele> {
        use GenreModele::{Aeronef, Arme, Construction, Navire, Ressource, Unite};
        [Unite, Aeronef, Construction, Navire, Ressource, Arme].into_iter().find(|g| *g as u8 == code)
    }

    /// Où sont les modèles de ce genre dans la publication d'assets ; une unité à pied a, elle, un
    /// [personnage](Place::Personnage).
    pub fn place(self) -> Place {
        match self {
            GenreModele::Unite | GenreModele::Aeronef | GenreModele::Navire | GenreModele::Arme => Place::Vehicule,
            GenreModele::Construction | GenreModele::Ressource => Place::Construction,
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
    /// Son modèle ([`IdAsset`](crate::asset::IdAsset)), à la place de son genre ([`GenreModele::place`]) ;
    /// pour une ressource, une famille de tas (`tas-<famille>`) ou une construction.
    pub modele: String,
}

/// Modulations des lignes (trait, vide), IISR 7e partie, art. 113-1 B, dans l'ordre de
/// [`Marquage::modulations`] : T1, T'1, T2, T3, T'3, T4, T'2.
pub const MODULATIONS: [&str; 7] = ["t1", "t1p", "t2", "t3", "t3p", "t4", "t2p"];
/// Catégories de l'unité u, dans l'ordre de [`Marquage::unites`].
pub const UNITES: [&str; 4] = ["autoroute", "importante", "autre", "cyclable"];
/// Plus grande longueur d'un nombre du marquage (mm) : 100 m.
pub const MARQUAGE_MAX: u32 = 100_000;

/// Marquage des routes (C-09) : les nombres de l'Instruction interministérielle sur la
/// signalisation routière, 7e partie (« Marques sur chaussées »), en **millimètres** ; les
/// règles sont dans le client, comme celles des façades. Un seul par affichage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marquage {
    /// Unité u des lignes (art. 113-1 C), dans l'ordre de [`UNITES`] : autoroutes et
    /// chaussées séparées, routes importantes, autres routes, pistes cyclables.
    pub unites: [u32; 4],
    /// Modulations (trait, vide), dans l'ordre de [`MODULATIONS`].
    pub modulations: [[u32; 2]; 7],
    /// Largeur de chaussée par nature de route ([`ROAD_NATURES`](crate::tile::codes::ROAD_NATURES))
    /// quand la BD TOPO ne la donne pas.
    pub largeurs: [u32; 12],
    /// Largeur de chaussée minimale, quand la BD TOPO la donne.
    pub largeur_min: u32,
    /// Accotement de part et d'autre de la chaussée.
    pub accotement: u32,
    /// Pas de ligne axiale sous cette largeur de chaussée (art. 114).
    pub axe_min: u32,
    /// Largeur d'une voie, pour compter celles d'une chaussée séparée.
    pub voie: u32,
    /// Retrait d'une ligne de rive depuis le bord de la chaussée (le texte ne le fixe pas).
    pub retrait_rive: u32,
    /// Largeur des lignes de STOP, de cédez-le-passage et d'effet des feux (art. 117).
    pub transversales: [u32; 3],
    /// Passage piéton (art. 118) : longueur le long de la route, largeur d'une bande, vide.
    pub passage: [u32; 3],
    /// Ligne axiale continue en amont d'un STOP ou d'un cédez-le-passage (art. 117-4).
    pub amont: u32,
    /// Profil en long, ponts, têtes de tunnel et voies ferrées.
    pub ouvrages: Ouvrages,
}

/// Dessin des routes hors de leurs lignes (C-09) : profil en long, ponts générés, têtes de
/// tunnel, voies ferrées ; en **millimètres**, sauf [`Ouvrages::pile_part`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ouvrages {
    /// Demi-fenêtre du lissage du profil en long d'une route au sol.
    pub lissage: u32,
    /// Longueur du raccord d'une route au sol à un tablier.
    pub rampe: u32,
    /// Épaisseur d'un tablier.
    pub tablier: u32,
    /// Garde-corps : hauteur au-dessus du tablier, épaisseur.
    pub garde_corps: [u32; 2],
    /// Portée visée entre deux piles.
    pub portee: u32,
    /// Épaisseur d'une pile, le long du pont.
    pub pile: u32,
    /// Largeur d'une pile, en millièmes de celle du tablier.
    pub pile_part: u32,
    /// Bornes de la largeur d'une pile.
    pub pile_bornes: [u32; 2],
    /// Tête de tunnel : hauteur au-dessus de la chaussée, épaisseur le long de la route, débord
    /// de part et d'autre de la chaussée, hauteur du linteau.
    pub tunnel: [u32; 4],
    /// Voies ferrées : largeur du ballast d'une voie seule, entraxe de deux voies.
    pub rails: [u32; 2],
}

impl Default for Ouvrages {
    /// Valeurs de P-28.
    fn default() -> Ouvrages {
        Ouvrages {
            lissage: 14_000,
            rampe: 40_000,
            tablier: 1_400,
            garde_corps: [1_000, 250],
            portee: 32_000,
            pile: 1_600,
            pile_part: 600,
            pile_bornes: [1_500, 12_000],
            tunnel: [6_500, 1_200, 1_500, 1_500],
            rails: [3_200, 4_500],
        }
    }
}

impl Ouvrages {
    /// Chaque nombre, dans l'ordre de l'encodage.
    fn nombres(&self) -> impl Iterator<Item = u32> + '_ {
        [self.lissage, self.rampe, self.tablier]
            .into_iter()
            .chain(self.garde_corps)
            .chain([self.portee, self.pile, self.pile_part])
            .chain(self.pile_bornes)
            .chain(self.tunnel)
            .chain(self.rails)
    }

    /// Une pile pas plus large que son tablier, de bornes ordonnées ; un linteau pas plus haut
    /// que sa tête de tunnel.
    fn valide(&self) -> bool {
        self.pile_part <= 1_000 && self.pile_bornes[0] <= self.pile_bornes[1] && self.tunnel[3] <= self.tunnel[0]
    }
}

impl Default for Marquage {
    /// Valeurs de P-28 (IISR 7e partie, VC20250404).
    fn default() -> Marquage {
        Marquage {
            unites: [75, 60, 50, 30],
            modulations: [
                [3_000, 10_000],
                [1_500, 5_000],
                [3_000, 3_500],
                [3_000, 1_330],
                [20_000, 6_000],
                [39_000, 13_000],
                [500, 500],
            ],
            largeurs: [7_000, 7_000, 5_000, 4_000, 5_000, 3_000, 3_000, 1_500, 2_000, 5_000, 2_500, 5_000],
            largeur_min: 2_500,
            accotement: 800,
            axe_min: 5_200,
            voie: 3_500,
            retrait_rive: 200,
            transversales: [500, 500, 150],
            passage: [2_500, 500, 600],
            amont: 15_000,
            ouvrages: Ouvrages::default(),
        }
    }
}

impl Marquage {
    fn nombres(&self) -> impl Iterator<Item = u32> + '_ {
        self.unites
            .iter()
            .chain(self.modulations.iter().flatten())
            .chain(&self.largeurs)
            .chain([&self.largeur_min, &self.accotement, &self.axe_min, &self.voie, &self.retrait_rive])
            .chain(&self.transversales)
            .chain(&self.passage)
            .chain([&self.amont])
            .copied()
            .chain(self.ouvrages.nombres())
    }

    /// Bornes : chaque nombre de 1 mm à [`MARQUAGE_MAX`] ; le retrait des rives peut être nul ;
    /// ouvrages cohérents.
    pub fn valide(&self) -> bool {
        let sans_retrait = Marquage { retrait_rive: 1, ..self.clone() };
        sans_retrait.nombres().all(|v| (1..=MARQUAGE_MAX).contains(&v))
            && self.retrait_rive <= MARQUAGE_MAX
            && self.ouvrages.valide()
    }
}

/// Contenu de l'affichage, avant son hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contenu {
    /// Styles, triés par identifiant ; `defaut` obligatoire.
    pub styles: Vec<Style>,
    /// Modèles, triés par (genre, identifiant), sans doublon.
    pub modeles: Vec<Modele>,
    /// Marquage des routes.
    pub marquage: Marquage,
    /// Grands ouvrages, triés par identifiant ; un pont de la BD TOPO dans un seul.
    pub grands_ouvrages: Vec<GrandOuvrage>,
    /// Mobilier et signalisation des rues, triés par identifiant.
    pub mobilier: Vec<mobilier::Element>,
    /// Identité et allure des civils ; `None` : on ne les voit pas dans les rues.
    pub civils: Option<Civils>,
    /// Catégories de lieux, triées par identifiant.
    pub lieux: Vec<CategorieLieux>,
    /// Places visibles, triées par (genre, identifiant), sans doublon.
    pub sieges: Vec<Sieges>,
    /// Bruits, triés par (occasion, identifiant), sans doublon.
    pub bruits: Vec<Bruit>,
    /// Saisons des arbres à feuilles caduques, triées par arbre, sans doublon.
    pub saisons: Vec<Saison>,
    /// Signes particuliers de la carte, triés par (genre, identifiant), sans doublon.
    pub signes: Vec<SigneDeType>,
    /// Monuments, triés par identifiant ; un bâtiment de la BD TOPO dans un seul.
    pub monuments: Vec<Monument>,
    /// Tutoriels, triés par identifiant ; une place du menu à un seul.
    pub tutoriels: Vec<Tutoriel>,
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
    /// Marquage des routes.
    pub fn marquage(&self) -> &Marquage {
        &self.contenu.marquage
    }
    /// Grands ouvrages célèbres.
    pub fn grands_ouvrages(&self) -> &[GrandOuvrage] {
        &self.contenu.grands_ouvrages
    }
    /// Mobilier et signalisation des rues.
    pub fn mobilier(&self) -> &[mobilier::Element] {
        &self.contenu.mobilier
    }
    /// Identité et allure des civils.
    pub fn civils(&self) -> Option<&Civils> {
        self.contenu.civils.as_ref()
    }
    /// La catégorie de lieux `id`, telle qu'on la montre.
    pub fn categorie_lieux(&self, id: &str) -> Option<&CategorieLieux> {
        let l = &self.contenu.lieux;
        l.binary_search_by(|x| x.id.as_str().cmp(id)).ok().map(|k| &l[k])
    }
    /// Places où l'on voit quelqu'un à bord d'un type d'unité ou de navire.
    pub fn sieges(&self, genre: GenreModele, id: &str) -> &[Siege] {
        let s = &self.contenu.sieges;
        s.binary_search_by(|x| (x.genre, x.id.as_str()).cmp(&(genre, id))).map_or(&[], |k| &s[k].places)
    }
    /// Son de l'objet `id` à cette occasion ; `None` : celui de sa famille.
    pub fn bruit(&self, occasion: Occasion, id: &str) -> Option<&str> {
        bruits::chercher(&self.contenu.bruits, occasion, id)
    }
    /// Saisons des arbres à feuilles caduques ; les autres gardent leurs feuilles.
    pub fn saisons(&self) -> &[Saison] {
        &self.contenu.saisons
    }
    /// Signe particulier d'un type sur la carte ; `None` : celui que son type au catalogue lui donne.
    pub fn signe(&self, genre: GenreModele, id: &str) -> Option<Signe> {
        signes::chercher(&self.contenu.signes, genre, id)
    }
    /// Monuments : les bâtiments qu'ils habillent ont leur modèle.
    pub fn monuments(&self) -> &[Monument] {
        &self.contenu.monuments
    }
    /// Tutoriels.
    pub fn tutoriels(&self) -> &[Tutoriel] {
        &self.contenu.tutoriels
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
        ]
        .into_iter()
        .chain(s.habitat.rangs())
        {
            w.u8(v);
        }
    }
    w.varint(c.modeles.len() as u64);
    for m in &c.modeles {
        w.u8(m.genre as u8);
        w.string(&m.id);
        w.string(&m.modele);
    }
    for v in c.marquage.nombres() {
        w.varint(u64::from(v));
    }
    w.varint(c.grands_ouvrages.len() as u64);
    for o in &c.grands_ouvrages {
        o.ecrire(&mut w);
    }
    mobilier::ecrire(&c.mobilier, &mut w);
    civils::ecrire(c.civils.as_ref(), &mut w);
    lieux::ecrire(&c.lieux, &mut w);
    sieges::ecrire(&c.sieges, &mut w);
    bruits::ecrire(&c.bruits, &mut w);
    saisons::ecrire(&c.saisons, &mut w);
    signes::ecrire(&c.signes, &mut w);
    monuments::ecrire(&c.monuments, &mut w);
    tutoriels::ecrire(&c.tutoriels, &mut w);
    w.buf
}

fn marquage(r: &mut Reader<'_>) -> Result<Marquage> {
    let mut v = || r.varint().and_then(|x| u32::try_from(x).map_err(|_| Invalid));
    let mut m = Marquage::default();
    for x in &mut m.unites {
        *x = v()?;
    }
    for x in m.modulations.iter_mut().flatten() {
        *x = v()?;
    }
    for x in &mut m.largeurs {
        *x = v()?;
    }
    for x in [&mut m.largeur_min, &mut m.accotement, &mut m.axe_min, &mut m.voie, &mut m.retrait_rive] {
        *x = v()?;
    }
    for x in m.transversales.iter_mut().chain(&mut m.passage) {
        *x = v()?;
    }
    m.amont = v()?;
    let o = &mut m.ouvrages;
    for x in [&mut o.lissage, &mut o.rampe, &mut o.tablier]
        .into_iter()
        .chain(&mut o.garde_corps)
        .chain([&mut o.portee, &mut o.pile, &mut o.pile_part])
        .chain(&mut o.pile_bornes)
        .chain(&mut o.tunnel)
        .chain(&mut o.rails)
    {
        *x = v()?;
    }
    if !m.valide() {
        return Err(Invalid);
    }
    Ok(m)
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
    let mut c = Contenu {
        styles: Vec::new(),
        modeles: Vec::new(),
        marquage: Marquage::default(),
        grands_ouvrages: Vec::new(),
        mobilier: Vec::new(),
        civils: None,
        lieux: Vec::new(),
        sieges: Vec::new(),
        bruits: Vec::new(),
        saisons: Vec::new(),
        signes: Vec::new(),
        monuments: Vec::new(),
        tutoriels: Vec::new(),
    };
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
        let [ancienne, recente, ville, immeuble, ensemble] = r.bytes::<5>()?;
        let habitat = Habitat { ancienne, recente, ville, immeuble, ensemble };
        if !facade.valide() || !habitat.valide() {
            return Err(Invalid);
        }
        c.styles.push(Style {
            id,
            departements,
            murs: murs.try_into().map_err(|_| Invalid)?,
            toits: toits.try_into().map_err(|_| Invalid)?,
            facade,
            habitat,
        });
    }
    for _ in 0..r.count()? {
        let genre = GenreModele::de_code(r.u8()?).ok_or(Invalid)?;
        let (id, modele) = (r.string()?, r.string()?);
        let apres = c.modeles.last().is_none_or(|p| (p.genre, p.id.as_str()) < (genre, id.as_str()));
        if !identifiant_valide(&id) || !modele_valide(&modele) || !apres {
            return Err(Invalid);
        }
        c.modeles.push(Modele { genre, id, modele });
    }
    c.marquage = marquage(&mut r)?;
    let mut ponts: BTreeSet<u64> = BTreeSet::new();
    for _ in 0..r.count()? {
        let o = GrandOuvrage::lire(&mut r)?;
        let apres = c.grands_ouvrages.last().is_none_or(|p| p.id < o.id);
        if !apres || !o.ponts.iter().all(|p| ponts.insert(*p)) {
            return Err(Invalid);
        }
        c.grands_ouvrages.push(o);
    }
    c.mobilier = mobilier::lire(&mut r)?;
    c.civils = civils::lire(&mut r)?;
    c.lieux = lieux::lire(&mut r)?;
    c.sieges = sieges::lire(&mut r)?;
    c.bruits = bruits::lire(&mut r)?;
    c.saisons = saisons::lire(&mut r)?;
    c.signes = signes::lire(&mut r)?;
    c.monuments = monuments::lire(&mut r)?;
    c.tutoriels = tutoriels::lire(&mut r)?;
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
            habitat: Habitat { ancienne: t % 12, recente: 1, ville: 2, immeuble: 3, ensemble: 11 },
        }
    }

    fn contenu(styles: Vec<Style>) -> Contenu {
        Contenu {
            styles,
            modeles: Vec::new(),
            marquage: Marquage::default(),
            grands_ouvrages: Vec::new(),
            mobilier: Vec::new(),
            civils: None,
            lieux: Vec::new(),
            sieges: Vec::new(),
            bruits: Vec::new(),
            saisons: Vec::new(),
            signes: Vec::new(),
            monuments: Vec::new(),
            tutoriels: Vec::new(),
        }
    }

    #[test]
    fn grands_ouvrages_tries_et_ponts_distincts() {
        use super::grands_ouvrages::tests::complet;
        let avec = |grands_ouvrages| Contenu { grands_ouvrages, ..contenu(vec![style(DEFAUT, &[], 1)]) };
        let liste = vec![complet("iroise", &[3]), complet("normandie", &[1, 2])];
        let a = Affichage::new(avec(liste.clone())).unwrap_or_else(|_| panic!());
        assert_eq!(a.grands_ouvrages(), liste);
        assert_eq!(Affichage::decode(a.octets()), Ok(a));
        for faux in [
            vec![complet("normandie", &[1]), complet("iroise", &[3])],
            vec![complet("iroise", &[3]), complet("iroise", &[4])],
            vec![complet("iroise", &[3]), complet("normandie", &[2, 3])],
        ] {
            assert_eq!(Affichage::new(avec(faux)), Err(Invalid));
        }
    }

    #[test]
    fn marquage() {
        let mut m = Marquage { retrait_rive: 0, ..Marquage::default() };
        m.modulations[3] = [3_000, 1_333];
        // Des nombres tous différents : l'encodage et le décodage suivent le même ordre.
        m.ouvrages = Ouvrages {
            lissage: 101,
            rampe: 102,
            tablier: 103,
            garde_corps: [104, 105],
            portee: 106,
            pile: 107,
            pile_part: 108,
            pile_bornes: [109, 110],
            tunnel: [114, 111, 112, 113],
            rails: [115, 116],
        };
        let a = Affichage::new(Contenu { marquage: m.clone(), ..contenu(vec![style(DEFAUT, &[], 1)]) })
            .unwrap_or_else(|_| panic!());
        assert_eq!(a.marquage(), &m);
        assert_eq!(Affichage::decode(a.octets()).map(|x| x.marquage().clone()), Ok(m));
        // Nul, trop grand, incohérent.
        for faux in [
            Marquage { axe_min: 0, ..Marquage::default() },
            Marquage { amont: MARQUAGE_MAX + 1, ..Marquage::default() },
            Marquage { retrait_rive: MARQUAGE_MAX + 1, ..Marquage::default() },
            Marquage { ouvrages: Ouvrages { portee: 0, ..Ouvrages::default() }, ..Marquage::default() },
            Marquage { ouvrages: Ouvrages { pile_part: 1_001, ..Ouvrages::default() }, ..Marquage::default() },
            Marquage { ouvrages: Ouvrages { pile_bornes: [2, 1], ..Ouvrages::default() }, ..Marquage::default() },
            Marquage { ouvrages: Ouvrages { tunnel: [1, 1, 1, 2], ..Ouvrages::default() }, ..Marquage::default() },
        ] {
            assert_eq!(
                Affichage::new(Contenu { marquage: faux, ..contenu(vec![style(DEFAUT, &[], 1)]) }),
                Err(Invalid)
            );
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
                m(GenreModele::Ressource, "cartouche-5-56x45", "cartouches"),
                m(GenreModele::Arme, "mitrailleuse-7-62", "mag-58"),
            ],
            marquage: Marquage::default(),
            grands_ouvrages: Vec::new(),
            mobilier: vec![mobilier::Element {
                id: "banc".into(),
                modele: "banc".into(),
                face: 270,
                recul: 1_500,
                part: 40,
                place: mobilier::Place::Rue { ecart: 80_000, largeur_min: 0, deux_cotes: 0, importance: 6 },
                lumiere: None,
            }],
            civils: Some(civils::tests::complet()),
            lieux: vec![lieux::tests::categorie("ports", (2, 3))],
            sieges: vec![sieges::tests::sieges(GenreModele::Unite, "quad")],
            bruits: vec![bruits::tests::bruit(Occasion::Tir, "minimi", "tir-minimi")],
            saisons: vec![saisons::tests::saison("chene")],
            signes: vec![signes::tests::signe(GenreModele::Aeronef, "spyranger", Signe::Drone)],
            monuments: vec![monuments::tests::monument("eiffel", &[2, 5])],
            tutoriels: vec![tutoriels::tests::tutoriel("camera", 1), tutoriels::tests::tutoriel("carte", 2)],
        };
        let a = Affichage::new(c.clone()).unwrap_or_else(|_| panic!());
        assert_eq!(a.contenu(), &c);
        assert_eq!(Affichage::decode(a.octets()), Ok(a.clone()));
        assert_eq!(a.civils().map(|c| c.identite(3)), c.civils.as_ref().map(|c| c.identite(3)));
        assert_eq!(a.categorie_lieux("ports"), c.lieux.first());
        assert_eq!(a.categorie_lieux("gares"), None);
        assert_eq!(a.sieges(GenreModele::Unite, "quad"), c.sieges[0].places);
        assert!(a.sieges(GenreModele::Navire, "quad").is_empty());
        assert_eq!(a.bruit(Occasion::Tir, "minimi"), Some("tir-minimi"));
        assert_eq!(a.bruit(Occasion::TirLointain, "minimi"), None);
        assert_eq!(a.saisons(), c.saisons);
        assert_eq!(a.signe(GenreModele::Aeronef, "spyranger"), Some(Signe::Drone));
        assert_eq!(a.signe(GenreModele::Aeronef, "a400m"), None);
        assert_eq!(a.style("D029").id, "bretagne");
        assert_eq!(a.style("D075").id, DEFAUT);
        assert_ne!(a.hash(), [0; 32]);
        assert!(departement_valide("D02A") && departement_valide("D974") && !departement_valide("29"));
        assert_eq!(a.modele(GenreModele::Unite, "leclerc"), Some("leclerc-xlr"));
        assert_eq!(a.modele(GenreModele::Aeronef, "nh90-caiman-tth"), Some("nh90-caiman"));
        assert_eq!(a.modele(GenreModele::Unite, "nh90-caiman-tth"), None);
        assert_eq!(a.modele(GenreModele::Construction, "hesco"), Some("hesco"));
        assert_eq!(GenreModele::Construction.place(), Place::Construction);
        assert_eq!(a.modele(GenreModele::Ressource, "cartouche-5-56x45"), Some("cartouches"));
        assert_eq!(GenreModele::Arme.place(), Place::Vehicule);
        assert_eq!(a.modele(GenreModele::Arme, "mitrailleuse-7-62"), Some("mag-58"));
        // Modèles non triés, en double, ou nom invalide.
        for modeles in [
            vec![m(GenreModele::Aeronef, "a", "a"), m(GenreModele::Unite, "b", "b")],
            vec![m(GenreModele::Unite, "a", "a"), m(GenreModele::Unite, "a", "b")],
            vec![m(GenreModele::Unite, "a", "")],
        ] {
            assert_eq!(Affichage::new(Contenu { modeles, ..contenu(vec![style(DEFAUT, &[], 1)]) }), Err(Invalid));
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
            assert_eq!(Affichage::new(contenu(c)), Err(Invalid));
        }
        // Façade hors bornes ; trop de volets.
        for f in [
            Facade { travee_dm: 10, ..Facade::default() },
            Facade { volets_fermes: 60, vitres_brisees: 30, fenetres_murees: 20, ..Facade::default() },
            Facade { volets: vec![[0; 3]; 5], ..Facade::default() },
        ] {
            let mut s = style(DEFAUT, &[], 1);
            s.facade = f;
            assert_eq!(Affichage::new(contenu(vec![s])), Err(Invalid));
        }
        // Famille d'habitat inconnue.
        assert_eq!((habitat("pierre"), habitat("barre"), habitat("igloo")), (Some(0), Some(11), None));
        let mut s = style(DEFAUT, &[], 1);
        s.habitat.ville = HABITATS.len() as u8;
        assert_eq!(Affichage::new(contenu(vec![s])), Err(Invalid));
        // Liste de teintes vide.
        let mut s = style(DEFAUT, &[], 1);
        s.murs[3].clear();
        assert_eq!(Affichage::new(contenu(vec![s])), Err(Invalid));
        // Octet de trop.
        let a = Affichage::new(contenu(vec![style(DEFAUT, &[], 1)])).unwrap_or_else(|_| panic!());
        let mut b = a.octets().to_vec();
        b.push(0);
        assert_eq!(Affichage::decode(&b), Err(Invalid));
    }
}
