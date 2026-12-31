//! Logistique (G-03) : dépôts, cargaisons, passagers, actions en cours et alertes (D-04).

#[allow(unused_imports)]
use super::*;

/// Dépôts au plus dans un [`ServerMessage::Depots`].
pub const MAX_DEPOTS_VUS: usize = 64;

/// Ressources au plus d'un dépôt vu.
pub const MAX_STOCKS_DEPOT: usize = 64;

/// Part emballée d'un stock ou d'une cargaison (D-05), comprise dans sa quantité totale ; le
/// reste est en vrac.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmballeVue {
    /// Ressource (indice dans celles du catalogue).
    pub ressource: u16,
    /// Quantité en caisses.
    pub caisses: f32,
    /// Quantité sur palettes : à déballer avant de la distribuer.
    pub palettes: f32,
}

/// Ressources au plus dans un conteneur.
pub const MAX_LOTS_CONTENEUR: usize = 32;

/// Sortes de conteneurs ([`ConteneurVue`]) au plus d'un dépôt, d'une cargaison ou des cales d'un navire vus.
pub const MAX_CONTENEURS_VUS: usize = 64;

/// Des conteneurs pleins qui contiennent la même chose (D-05) : les palettes de chacun. Un conteneur se charge et se
/// pose entier. Un navire en porte des centaines : pareils, ils ne sont décrits qu'une fois.
#[derive(Debug, Clone, PartialEq)]
pub struct ConteneurVue {
    /// Combien, au moins 1.
    pub nombre: u32,
    /// Dans chacun : (ressource, quantité), ressources strictement croissantes (indices dans les ressources du
    /// catalogue) ; jamais vide.
    pub contenu: Vec<(u16, f32)>,
}

/// Un dépôt vu par le client (SYSTEMES, logistique) : ce qu'on y prend dans son rayon.
#[derive(Debug, Clone, PartialEq)]
pub struct DepotVue {
    /// Numéro.
    pub numero: u32,
    /// Position.
    pub pos: Pos,
    /// Rayon où l'on y puise (m).
    pub rayon: f32,
    /// (ressource, quantité), ressources strictement croissantes (indices dans les ressources
    /// du catalogue).
    pub stocks: Vec<(u16, f32)>,
    /// Part emballée de ces stocks, ressources strictement croissantes.
    pub emballes: Vec<EmballeVue>,
    /// Conteneurs pleins, en plus de ces stocks.
    pub conteneurs: Vec<ConteneurVue>,
    /// Dépôt d'une mairie (LOCATIONS.md) : utilisable une fois la mairie reprise.
    pub mairie: bool,
    /// Fermé : mairie pas reprise, ou lieu sans sa garnison. Rien n'y entre et rien n'en sort.
    pub ferme: bool,
    /// Cette mairie a brûlé ou s'est effondrée : où poser le chantier de sa reconstruction. Rien n'y
    /// entre et rien n'en sort d'ici là.
    pub ruine: Option<Pos>,
    /// Soute d'aviation de ce navire (son numéro) : elle ne sert que ce qui est sur son pont.
    pub navire: Option<u32>,
    /// Dépôt d'une fosse commune (A-16) : ce qu'elle a déjà reçu.
    pub fosse: Option<FosseVue>,
}

/// Remplissage d'une fosse commune (A-16).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FosseVue {
    /// Corps mis en terre.
    pub corps: u32,
    /// Corps qu'elle reçoit au plus.
    pub capacite: u32,
}

/// Actions au plus dans un [`ServerMessage::Actions`], unités et zones chacune.
pub const MAX_ACTIONS: usize = 256;

/// Ce que fait une unité, une action qui a un début et une fin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GenreAction {
    /// Elle charge du fret, ou des unités (un engin de débarquement).
    Chargement = 0,
    /// Elle décharge, ou débarque.
    Dechargement = 1,
    /// Elle fait le plein de carburant.
    Carburant = 2,
    /// Elle refait ses munitions.
    Munitions = 3,
    /// Elle se met en batterie.
    MiseEnBatterie = 4,
    /// Elle tire sa mission de feu.
    MissionDeFeu = 5,
    /// Elle est opérée à l'hôpital.
    Soins = 6,
    /// Les corps de la zone sont ramassés.
    Decontamination = 7,
    /// L'incinérateur brûle un corps.
    Incineration = 8,
    /// L'avion largue sa cargaison.
    Largage = 9,
    /// Elle emballe des stocks en caisses, sur palettes ou en conteneurs.
    Emballage = 10,
    /// Elle les déballe.
    Deballage = 11,
    /// La fosse commune reçoit un corps.
    Inhumation = 12,
    /// Le dépanneur attelle un véhicule.
    Attelage = 13,
    /// Le véhicule est réparé en atelier.
    Reparation = 14,
    /// Elle s'instruit dans un camp d'entraînement.
    Instruction = 15,
    /// Elle remet en route un véhicule abandonné.
    RemiseEnRoute = 16,
}

impl GenreAction {
    /// Toutes, dans l'ordre de leur code.
    pub const TOUTES: [GenreAction; 17] = [
        GenreAction::Chargement,
        GenreAction::Dechargement,
        GenreAction::Carburant,
        GenreAction::Munitions,
        GenreAction::MiseEnBatterie,
        GenreAction::MissionDeFeu,
        GenreAction::Soins,
        GenreAction::Decontamination,
        GenreAction::Incineration,
        GenreAction::Largage,
        GenreAction::Emballage,
        GenreAction::Deballage,
        GenreAction::Inhumation,
        GenreAction::Attelage,
        GenreAction::Reparation,
        GenreAction::Instruction,
        GenreAction::RemiseEnRoute,
    ];
}

/// Action en cours d'une unité, d'un aéronef ou d'un navire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionVue {
    /// Son numéro.
    pub numero: u32,
    /// Ce qu'elle fait.
    pub genre: GenreAction,
    /// Avancement, en pour cent (0 à 100).
    pub part: u8,
}

/// Action en cours sur une zone, ou sur une construction : elle n'appartient à aucune unité.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoneActive {
    /// Où.
    pub pos: Pos,
    /// Ce qu'on y fait.
    pub genre: GenreAction,
    /// Avancement, en pour cent (0 à 100).
    pub part: u8,
}

/// Lots au plus d'une [`CargaisonVue`].
pub const MAX_LOTS: usize = 64;

/// Alertes au plus dans un [`ServerMessage::Alertes`].
pub const MAX_ALERTES: usize = 256;

/// Cargaison d'un véhicule suivi : ses lots, sur son plateau ou dans sa citerne.
#[derive(Debug, Clone, PartialEq)]
pub struct CargaisonVue {
    /// Numéro du véhicule.
    pub numero: u32,
    /// (ressource, quantité dans son unité de compte), ressources strictement croissantes
    /// (indices dans les ressources du catalogue) ; vide : il ne porte rien.
    pub lots: Vec<(u16, f32)>,
    /// Part emballée de ces lots, ressources strictement croissantes.
    pub emballes: Vec<EmballeVue>,
    /// Conteneurs pleins, en plus de ces lots.
    pub conteneurs: Vec<ConteneurVue>,
}

/// Passagers au plus d'un [`PassagersVue`] : le plus grand navire porte quelques milliers de personnes.
pub const MAX_PASSAGERS_VUS: usize = 5000;

/// Passagers d'un véhicule, d'un aéronef ou d'un navire suivi : ils ne sont pas dans la liste des unités. Pour un navire,
/// ceux des véhicules qu'il porte y sont aussi.
#[derive(Debug, Clone, PartialEq)]
pub struct PassagersVue {
    /// Numéro du véhicule, de l'aéronef ou du navire.
    pub numero: u32,
    /// Unités à bord, numéros strictement croissants, [`MAX_PASSAGERS_VUS`] au plus ; vide :
    /// personne à bord.
    pub unites: Vec<PassagerVue>,
}

/// Une unité à bord d'un véhicule, d'un aéronef ou d'un navire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PassagerVue {
    /// Numéro (celui des ordres : [`Consigne::Debarquer`] la fait descendre seule).
    pub numero: u32,
    /// Type (indice dans le catalogue).
    pub genre: u16,
    /// États de santé `S_*`.
    pub etat: u8,
}

/// Genre d'une alerte commune (D-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GenreAlerte {
    /// Une arme de l'unité est sous son seuil d'alerte (catalogue).
    MunitionsBasses = 0,
    /// Le réservoir du véhicule est sous son seuil d'alerte (catalogue).
    CarburantBas = 1,
    /// L'avion attend une piste bloquée par un avion posé sans emplacement (bases aériennes).
    PisteBloquee = 2,
    /// Blessé grave : il meurt s'il n'est pas opéré à temps (A-18).
    BlesseGrave = 3,
    /// Blessé psychique : inapte, à évacuer vers une tile sûre (A-18).
    BlessePsychique = 4,
    /// En débandade (SYSTEMES, soldats).
    Debandade = 5,
    /// Usure au seuil de la relève (A-18).
    Releve = 6,
    /// Malade (A-17).
    Malade = 7,
    /// Faim ou soif pressante : pas de vivres à portée.
    Vivres = 8,
    /// Le groupe est au combat : un de ses membres a tiré ou a été mordu récemment ; une
    /// alerte par groupe, sur son membre de plus petit rang (D-04).
    Attaquee = 9,
    /// Un chantier n'avance plus depuis [`ATTENTE_BLOQUE`], des bâtisseurs à pied d'œuvre
    /// (matériaux, bâtisseurs en nombre, emprise occupée) ; `unite` est le numéro du chantier.
    ChantierBloque = 10,
    /// Une construction bâtie vient d'être endommagée (zombies, souffle) ; `unite` est son numéro.
    ConstructionAttaquee = 11,
    /// Une construction vient d'être détruite ; `unite` est le numéro qu'elle avait.
    ConstructionDetruite = 12,
    /// Le souffle a immobilisé le véhicule, sans le détruire (G-05).
    VehiculeImmobilise = 13,
    /// Un pont vient d'être détruit (B-05) ; `unite` est le numéro de la traversée.
    PontDetruit = 14,
    /// Un vote est ouvert (H-04) ; `unite` est son numéro, la position sa première cible.
    Vote = 15,
    /// Une arme nucléaire vient d'exploser (G-05) ; `unite` est son rang dans la partie, la position
    /// le point zéro.
    ExplosionNucleaire = 16,
    /// Une fosse commune est pleine (A-16) : ses équipes n'ont plus où porter les corps ; `unite` est
    /// le numéro de la construction.
    FossePleine = 17,
    /// La mer a rattrapé l'unité sur l'estran (A-11) : à pied elle finit par se noyer, un véhicule noie
    /// son moteur.
    Maree = 18,
    /// Le feu a rattrapé l'unité, ou la cerne (A-06) : une personne y est brûlée.
    Incendie = 19,
    /// Des zombies approchent des logements de colons, ou y sont entrés (A-15) ; `unite` est le code de
    /// la commune, la position le logement le plus menacé.
    ColonieMenacee = 20,
    /// Des colons ont faim ou soif : la mairie de leur commune n'a plus de quoi (A-15) ; `unite` est le
    /// code de la commune, la position sa mairie.
    ColonieAffamee = 21,
    /// Une poche de survivants (A-10) arrive au bout de son stock : ils vont tenter une sortie ; `unite` est
    /// son rang dans le scénario, la position son bâtiment.
    PocheABout = 22,
    /// Une formation a fini son instruction (G-06) ; `unite` est le premier de ses membres.
    InstructionFinie = 23,
    /// Une centrale vient de redémarrer (G-04) : sa région a le courant ; `unite` est son rang, la position
    /// son site.
    CentraleEnMarche = 24,
    /// Un lieu tenu n'a plus de courant (G-04) : sa région est éteinte et ses groupes n'ont plus de
    /// carburant ; `unite` est son indice dans les lieux du serveur.
    LieuSansCourant = 25,
    /// Une usine tenue s'arrête (A-09), faute de courant ou de matières ; `unite` est son indice dans les lieux
    /// du serveur.
    UsineArretee = 26,
    /// Un arrivage dans un port d'outre-mer (G-03) ; `unite` est son indice dans les lieux du serveur.
    Arrivage = 27,
    /// Un navire a fini sa traversée (G-01) : il est au large du territoire où il va.
    FinDeTraversee = 28,
    /// Un navire n'a pas assez de carburant pour la traversée qu'on lui demande (G-01) : il attend un plein.
    TraverseeSansCarburant = 29,
    /// Des blessés de guerre sont rapatriés en outre-mer (A-18) ; `unite` est le navire qui les y a menés.
    Rapatriement = 30,
    /// Un train attend, faute de courant, de voie ou de conducteur (D-03), ou un souffle l'a immobilisé ;
    /// [`TrainVue::etat`] dit pourquoi.
    TrainArrete = 31,
    /// Un groupe électrogène de base n'a plus de carburant (G-04), et des installations comptent sur lui ; `unite` est le
    /// numéro de la construction.
    GroupeASec = 32,
    /// Les nuages sont trop bas (A-11) : l'aéronef attend qu'ils se lèvent pour frapper, larguer ou arroser.
    PlafondBas = 33,
    /// La mer est trop forte (A-11) : l'engin de débarquement attend pour s'échouer, l'aéronef pour apponter.
    MerForte = 34,
    /// L'équipage d'un avion perdu s'est éjecté : il descend en parachute, il sera à récupérer ; `unite` est le numéro de
    /// l'avion, la position l'endroit où il touchera le sol.
    EquipageEjecte = 35,
    /// L'aéronef a volé jusqu'au bout de son potentiel : il ne redécolle plus que pour rejoindre une base, où
    /// l'entretenir.
    EntretienDu = 36,
    /// La commune qu'une formation sécurise n'a plus un zombie (G-06) ; `unite` est son code, la position sa mairie.
    CommuneSure = 37,
    /// Il ne reste dans la commune qu'on sécurise que des hordes trop nombreuses pour les groupes qui y sont (G-06) :
    /// ils attendent du renfort ; `unite` est son code, la position la horde la plus proche.
    HordeTropForte = 38,
    /// Un véhicule, un aéronef ou un navire neuf sort d'une usine (A-09) ; `unite` est son indice dans les lieux du
    /// serveur.
    EnginNeuf = 39,
    /// L'engin qu'une usine a fini attend un équipage, ou une place où être mis en service (A-09) ; `unite` est son
    /// indice dans les lieux du serveur.
    EnginEnAttente = 40,
    /// Trop de colons d'une commune sont malades (A-17) : des remèdes, et de l'eau potable, à y porter ; `unite` est son
    /// code.
    ColonieMalade = 41,
    /// Des personnes à pied respirent une fumée d'incendie trop épaisse (A-06) : elles s'y intoxiquent.
    Fumee = 42,
    /// Une construction brûle (A-06) ; `unite` est son numéro.
    ConstructionEnFeu = 43,
    /// Un dépôt brûle (A-06) : ses carburants, son bois, ses tissus ; `unite` est son numéro.
    DepotEnFeu = 44,
    /// Le navire n'a plus de place pour ceux qui attendent à la grève d'y monter (G-06).
    NavirePlein = 45,
    /// Un navire parti installer des colons, ou en chercher, attend un port ou un logement (A-15) : ni l'un ni l'autre
    /// ne viendra tout seul.
    ColonsEnAttente = 46,
    /// Un souffle a avarié le navire (G-05) : il va à petite allure, jusqu'à un port où le réparer ; ou il est hors de
    /// combat, et ses passagers sont à en tirer.
    NavireAvarie = 47,
    /// Un souffle ou le feu a avarié l'aéronef (G-05) : une fois posé, il ne redécolle que pour rejoindre une base, où on
    /// le répare ; ou il est détruit, et il n'en reste qu'une épave.
    AeronefAvarie = 48,
    /// Le groupe est au combat ([`GenreAlerte::Attaquee`]) alors que son chef a pour consigne de ne pas tirer (D-02) : il ne
    /// se défend qu'au contact.
    FeuRetenu = 49,
}

/// Priorité d'une alerte (D-04) : la plus haute se montre d'abord, et s'envoie quand elles sont trop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Priorite {
    /// À traiter quand on peut.
    Normale,
    /// À traiter bientôt : l'unité ou l'ouvrage cessera de servir.
    Haute,
    /// Tout de suite : des vies, ou une décision, se jouent en quelques minutes.
    Critique,
}

impl GenreAlerte {
    /// Tous les genres, dans l'ordre de leur code.
    pub const TOUS: [GenreAlerte; 50] = [
        GenreAlerte::MunitionsBasses,
        GenreAlerte::CarburantBas,
        GenreAlerte::PisteBloquee,
        GenreAlerte::BlesseGrave,
        GenreAlerte::BlessePsychique,
        GenreAlerte::Debandade,
        GenreAlerte::Releve,
        GenreAlerte::Malade,
        GenreAlerte::Vivres,
        GenreAlerte::Attaquee,
        GenreAlerte::ChantierBloque,
        GenreAlerte::ConstructionAttaquee,
        GenreAlerte::ConstructionDetruite,
        GenreAlerte::VehiculeImmobilise,
        GenreAlerte::PontDetruit,
        GenreAlerte::Vote,
        GenreAlerte::ExplosionNucleaire,
        GenreAlerte::FossePleine,
        GenreAlerte::Maree,
        GenreAlerte::Incendie,
        GenreAlerte::ColonieMenacee,
        GenreAlerte::ColonieAffamee,
        GenreAlerte::PocheABout,
        GenreAlerte::InstructionFinie,
        GenreAlerte::CentraleEnMarche,
        GenreAlerte::LieuSansCourant,
        GenreAlerte::UsineArretee,
        GenreAlerte::Arrivage,
        GenreAlerte::FinDeTraversee,
        GenreAlerte::TraverseeSansCarburant,
        GenreAlerte::Rapatriement,
        GenreAlerte::TrainArrete,
        GenreAlerte::GroupeASec,
        GenreAlerte::PlafondBas,
        GenreAlerte::MerForte,
        GenreAlerte::EquipageEjecte,
        GenreAlerte::EntretienDu,
        GenreAlerte::CommuneSure,
        GenreAlerte::HordeTropForte,
        GenreAlerte::EnginNeuf,
        GenreAlerte::EnginEnAttente,
        GenreAlerte::ColonieMalade,
        GenreAlerte::Fumee,
        GenreAlerte::ConstructionEnFeu,
        GenreAlerte::DepotEnFeu,
        GenreAlerte::NavirePlein,
        GenreAlerte::ColonsEnAttente,
        GenreAlerte::NavireAvarie,
        GenreAlerte::AeronefAvarie,
        GenreAlerte::FeuRetenu,
    ];

    /// Elle concerne une construction : [`AlerteVue::unite`] en est le numéro.
    pub fn de_construction(self) -> bool {
        matches!(
            self,
            GenreAlerte::ChantierBloque
                | GenreAlerte::ConstructionAttaquee
                | GenreAlerte::ConstructionDetruite
                | GenreAlerte::ConstructionEnFeu
                | GenreAlerte::FossePleine
                | GenreAlerte::GroupeASec
        )
    }

    /// Elle concerne une unité : [`AlerteVue::unite`] en est le numéro, et elle a pu bouger depuis.
    pub fn d_unite(self) -> bool {
        let lieu = matches!(
            self,
            GenreAlerte::PontDetruit
                | GenreAlerte::Vote
                | GenreAlerte::ExplosionNucleaire
                | GenreAlerte::ColonieMenacee
                | GenreAlerte::ColonieAffamee
                | GenreAlerte::ColonieMalade
                | GenreAlerte::PocheABout
                | GenreAlerte::CentraleEnMarche
                | GenreAlerte::LieuSansCourant
                | GenreAlerte::UsineArretee
                | GenreAlerte::Arrivage
                | GenreAlerte::EquipageEjecte
                | GenreAlerte::CommuneSure
                | GenreAlerte::HordeTropForte
                | GenreAlerte::EnginNeuf
                | GenreAlerte::DepotEnFeu
                | GenreAlerte::EnginEnAttente
        );
        !lieu && !self.de_construction()
    }

    /// Sa priorité.
    pub fn priorite(self) -> Priorite {
        match self {
            GenreAlerte::Vote
            | GenreAlerte::ExplosionNucleaire
            | GenreAlerte::Attaquee
            | GenreAlerte::FeuRetenu
            | GenreAlerte::BlesseGrave
            | GenreAlerte::Debandade
            | GenreAlerte::Maree
            | GenreAlerte::Incendie
            | GenreAlerte::ColonieMenacee => Priorite::Critique,
            GenreAlerte::MunitionsBasses
            | GenreAlerte::CarburantBas
            | GenreAlerte::TraverseeSansCarburant
            | GenreAlerte::PisteBloquee
            | GenreAlerte::Vivres
            | GenreAlerte::ColonieAffamee
            | GenreAlerte::ColonieMalade
            | GenreAlerte::PocheABout
            | GenreAlerte::LieuSansCourant
            | GenreAlerte::GroupeASec
            | GenreAlerte::UsineArretee
            | GenreAlerte::ConstructionAttaquee
            | GenreAlerte::ConstructionDetruite
            | GenreAlerte::PontDetruit
            | GenreAlerte::HordeTropForte
            | GenreAlerte::EnginEnAttente
            | GenreAlerte::EquipageEjecte
            | GenreAlerte::ConstructionEnFeu
            | GenreAlerte::DepotEnFeu
            | GenreAlerte::NavireAvarie
            | GenreAlerte::AeronefAvarie
            | GenreAlerte::Fumee => Priorite::Haute,
            GenreAlerte::BlessePsychique
            | GenreAlerte::Releve
            | GenreAlerte::Malade
            | GenreAlerte::ChantierBloque
            | GenreAlerte::VehiculeImmobilise
            | GenreAlerte::FossePleine
            | GenreAlerte::InstructionFinie
            | GenreAlerte::PlafondBas
            | GenreAlerte::MerForte
            | GenreAlerte::NavirePlein
            | GenreAlerte::ColonsEnAttente
            | GenreAlerte::EntretienDu
            | GenreAlerte::CommuneSure
            | GenreAlerte::EnginNeuf
            | GenreAlerte::CentraleEnMarche
            | GenreAlerte::Arrivage
            | GenreAlerte::FinDeTraversee
            | GenreAlerte::Rapatriement
            | GenreAlerte::TrainArrete => Priorite::Normale,
        }
    }
}

/// Une alerte commune : la même pour tous les joueurs (D-04).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlerteVue {
    /// Unité concernée, ou construction ([`GenreAlerte::de_construction`]) : même suite de
    /// numéros. Pour un pont, un vote ou une explosion nucléaire, le numéro que dit son genre.
    pub unite: u32,
    /// Genre.
    pub genre: GenreAlerte,
    /// Position de ce qu'elle concerne quand elle est apparue.
    pub pos: Pos,
    /// Tick où elle est apparue.
    pub depuis: u64,
}

/// Lots d'une cargaison ou stocks d'un dépôt : (ressource, quantité), ressources strictement
/// croissantes, `MAX` au plus.
pub(super) type Lots<const MAX: usize> = Croissants<Couple<U16, Quantite>, MAX>;

impl Cle for (u16, f32) {
    type Cle = u16;
    fn cle(&self) -> u16 {
        self.0
    }
}

codec_struct!(EmballeVue { ressource: U16, caisses: Quantite, palettes: Quantite }
    si caisses + palettes > 0.0);

impl Cle for EmballeVue {
    type Cle = u16;
    fn cle(&self) -> u16 {
        self.ressource
    }
}

codec_struct!(ConteneurVue { nombre: Varint, contenu: Lots<MAX_LOTS_CONTENEUR> }
    si nombre > 0 && !contenu.is_empty());

/// Conteneurs d'un dépôt, d'une cargaison ou des cales d'un navire.
pub(super) type Conteneurs = Liste<Lui, MAX_CONTENEURS_VUS>;

codec_struct!(FosseVue { corps: Varint, capacite: Varint } si capacite > 0);

/// Bit d'un dépôt fermé ([`DepotVue::ferme`]), dans l'octet de son genre.
const FERME: u8 = 0x80;

impl Numerote for DepotVue {
    fn numero(&self) -> u32 {
        self.numero
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        w.pos(self.pos);
        w.f32(self.rayon);
        // Soute d'aviation d'un navire, fosse commune, ou mairie, en ruine ou non : jamais deux à la fois.
        let ferme = if self.ferme { FERME } else { 0 };
        match (self.navire, self.fosse, self.ruine) {
            (Some(n), ..) => {
                w.u8(2 | ferme);
                w.varint(u64::from(n));
            }
            (None, Some(f), _) => {
                w.u8(3 | ferme);
                f.ecrire(w);
            }
            (None, None, Some(p)) => {
                w.u8(4 | ferme);
                w.pos(p);
            }
            (None, None, None) => w.u8(u8::from(self.mairie) | ferme),
        }
        Lots::<MAX_STOCKS_DEPOT>::ecrire(w, &self.stocks);
        Croissants::<Lui, MAX_STOCKS_DEPOT>::ecrire(w, &self.emballes);
        Conteneurs::ecrire(w, &self.conteneurs);
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<DepotVue> {
        let (pos, rayon) = (r.pos()?, Quantite::lire(r)?);
        let (mut mairie, mut ruine, mut navire, mut fosse) = (false, None, None, None);
        let genre = r.u8()?;
        match genre & !FERME {
            0 => {}
            1 => mairie = true,
            2 => navire = Some(Varint::lire(r)?),
            3 => fosse = Some(FosseVue::lire(r)?),
            4 => (mairie, ruine) = (true, Some(r.pos()?)),
            _ => return Err(Invalid),
        }
        Ok(DepotVue {
            numero,
            pos,
            rayon,
            stocks: Lots::<MAX_STOCKS_DEPOT>::lire(r)?,
            emballes: Croissants::<Lui, MAX_STOCKS_DEPOT>::lire(r)?,
            conteneurs: Conteneurs::lire(r)?,
            mairie,
            ferme: genre & FERME != 0,
            ruine,
            navire,
            fosse,
        })
    }
}

/// Avancement d'une action, en pour cent.
type Part = OctetDans<0, 100>;

impl Codec for GenreAction {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }
    fn lire(r: &mut Reader<'_>) -> Result<GenreAction> {
        GenreAction::TOUTES.get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}

impl Numerote for ActionVue {
    fn numero(&self) -> u32 {
        self.numero
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        self.genre.ecrire(w);
        w.u8(self.part);
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<ActionVue> {
        Ok(ActionVue { numero, genre: GenreAction::lire(r)?, part: Part::lire(r)? })
    }
}

codec_struct!(ZoneActive { pos: Position, genre: Lui, part: Part });

impl Numerote for CargaisonVue {
    fn numero(&self) -> u32 {
        self.numero
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        Lots::<MAX_LOTS>::ecrire(w, &self.lots);
        Croissants::<Lui, MAX_LOTS>::ecrire(w, &self.emballes);
        Conteneurs::ecrire(w, &self.conteneurs);
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<CargaisonVue> {
        Ok(CargaisonVue {
            numero,
            lots: Lots::<MAX_LOTS>::lire(r)?,
            emballes: Croissants::<Lui, MAX_LOTS>::lire(r)?,
            conteneurs: Conteneurs::lire(r)?,
        })
    }
}

impl Numerote for PassagerVue {
    fn numero(&self) -> u32 {
        self.numero
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        w.u16(self.genre);
        w.u8(self.etat);
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<PassagerVue> {
        Ok(PassagerVue { numero, genre: r.u16()?, etat: r.u8()? })
    }
}

impl Numerote for PassagersVue {
    fn numero(&self) -> u32 {
        self.numero
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        Numerotes::<MAX_PASSAGERS_VUS>::ecrire(w, &self.unites);
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<PassagersVue> {
        Ok(PassagersVue { numero, unites: Numerotes::<MAX_PASSAGERS_VUS>::lire(r)? })
    }
}

impl Codec for GenreAlerte {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }
    fn lire(r: &mut Reader<'_>) -> Result<GenreAlerte> {
        GenreAlerte::TOUS.get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}

codec_struct!(AlerteVue { unite: Varint, genre: Lui, pos: Position, depuis: U64 });

impl Cle for AlerteVue {
    type Cle = (u32, GenreAlerte);
    fn cle(&self) -> (u32, GenreAlerte) {
        (self.unite, self.genre)
    }
}
