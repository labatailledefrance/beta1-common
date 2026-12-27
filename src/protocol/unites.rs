//! Unités, aéronefs, navires, munitions en vol et tirs vus par le client ([`ServerMessage::Unites`]).

#[allow(unused_imports)]
use super::*;

/// Drapeau d'une [`UniteVue`] : mordue, elle deviendra zombie.
pub const U_MORDUE: u8 = 1;

/// Drapeau d'une [`UniteVue`] : elle se déplace.
pub const U_EN_MARCHE: u8 = 2;

/// Drapeau d'une [`UniteVue`] : elle a tiré depuis le dernier état.
pub const U_TIRE: u8 = 4;

pub(super) const U_TOUS: u8 = U_MORDUE | U_EN_MARCHE | U_TIRE;

/// Bit de l'encodage : l'unité est une personne, avec son état de santé ([`SanteVue`]).
pub(super) const U_SANTE: u8 = 0x08;

/// Bit de l'encodage : l'unité porte ses munitions.
pub(super) const U_MUNITIONS: u8 = 0x20;

/// Bit de l'encodage : l'unité a une tourelle.
pub(super) const U_TOURELLE: u8 = 0x10;

/// Bit du compte des armes, dans l'encodage : [`UniteVue::secondee`].
const U_SECONDEE: u8 = 0x80;

/// Armes d'une unité au plus (celles de son type, [`crate::catalogue::MAX_ARMES_UNITE`]).
pub const ARMES_VUES: usize = crate::catalogue::MAX_ARMES_UNITE;

/// Phase du vol d'un aéronef.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseVol {
    /// Posé, rotor arrêté.
    Pose = 0,
    /// Monte à sa hauteur de croisière.
    Montee = 1,
    /// Vole à sa hauteur de croisière, ou se tient en vol stationnaire.
    Croisiere = 2,
    /// Descend se poser.
    Descente = 3,
    /// Panne sèche, ou détruit en vol : il descend là où il est, sans moteur.
    Panne = 4,
    /// Avion au sol qui roule sur la piste : décollage ou atterrissage.
    Roulage = 5,
    /// Avion au sol qui roule entre son emplacement et la piste, lentement.
    Taxi = 6,
    /// Hélicoptère en vol stationnaire bas : on y monte et on en descend au treuil, il y dépose sa charge suspendue.
    Treuil = 7,
}

impl PhaseVol {
    pub(super) fn decode(v: u8) -> Result<PhaseVol> {
        Ok(match v {
            0 => PhaseVol::Pose,
            1 => PhaseVol::Montee,
            2 => PhaseVol::Croisiere,
            3 => PhaseVol::Descente,
            4 => PhaseVol::Panne,
            5 => PhaseVol::Roulage,
            6 => PhaseVol::Taxi,
            7 => PhaseVol::Treuil,
            _ => return Err(Invalid),
        })
    }
}

/// Un aéronef vu par le client.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AeronefVue {
    /// Numéro (celui des ordres ; même suite que les unités).
    pub numero: u32,
    /// Type (indice dans les aéronefs du catalogue).
    pub genre: u16,
    /// Position au sol, sous l'aéronef.
    pub pos: Pos,
    /// Hauteur au-dessus du sol (dm).
    pub hauteur: u16,
    /// Cap, en 1/256 de tour.
    pub cap: u8,
    /// Phase du vol.
    pub phase: PhaseVol,
    /// Remplissage du réservoir, en 1/255.
    pub carburant: u8,
    /// Passagers à bord.
    pub passagers: u8,
    /// Point où il va se poser, s'il en a un.
    pub but: Option<Pos>,
    /// Circuit qu'il patrouille, s'il en a un.
    pub patrouille: Option<Patrouille>,
    /// Bombes à bord.
    pub emport: u8,
    /// Chargement choisi (indice dans ceux de son type) : celui qu'il porte, ou qu'il attend
    /// d'un dépôt (ordre [`Consigne::Armer`]).
    pub chargement: u8,
    /// Axe de frappe qu'il suit, s'il en a un : (début, fin).
    pub frappe: Option<(Pos, Pos)>,
    /// Avion : numéro de l'emplacement où il stationne ou vers lequel il roule ; posé
    /// sans emplacement, il bloque la piste (bases aériennes).
    pub emplacement: Option<u32>,
    /// Navire sur le pont duquel il est posé, ou va se poser (son numéro) : posé, sa hauteur
    /// est celle du pont au-dessus de la flottaison.
    pub pont: Option<u32>,
    /// Coups qui restent à ses armes de bord, en 1/255 de leur dotation (0 : sans arme).
    pub munitions: u8,
    /// Mission de fret ou héliportage en cours (ordres `Charger`, `NavetteLargage` et `Transborder`).
    pub fret: Option<FretVue>,
    /// Véhicule suspendu sous lui : son type (indice dans les unités du catalogue).
    pub charge: Option<u16>,
    /// Temps de vol qui lui reste avant son entretien, en 1/255 de l'intervalle ; 255 s'il s'en passe.
    pub potentiel: u8,
    /// Barre de vie perdue (G-05), sur 255 : avarié à partir de [`crate::catalogue::IMMOBILISE`] ; à 255, détruit, il tombe
    /// ou se vide, puis il n'en reste qu'une épave ([`EpaveVue`]).
    pub perte: u8,
}

/// Épaves d'aéronefs au plus dans un [`ServerMessage::Epaves`].
pub const MAX_EPAVES: usize = 256;

/// Épave d'un aéronef détruit (G-05) : un décor, qui ne barre rien et que rien ne commande.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EpaveVue {
    /// Le numéro qu'avait l'aéronef.
    pub numero: u32,
    /// Son type (indice dans les aéronefs du catalogue).
    pub genre: u16,
    /// Où il est.
    pub pos: Pos,
    /// Cap, en 1/256 de tour.
    pub cap: u8,
}

impl Numerote for EpaveVue {
    fn numero(&self) -> u32 {
        self.numero
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        w.u16(self.genre);
        w.pos(self.pos);
        w.u8(self.cap);
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<EpaveVue> {
        Ok(EpaveVue { numero, genre: r.u16()?, pos: r.pos()?, cap: r.u8()? })
    }
}

/// Ce qu'un aéronef transporte, étape par étape, vu par le client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FretVue {
    /// Ce qu'il fait.
    pub etape: EtapeFret,
    /// Une fois, ou jusqu'à épuisement.
    pub tournee: Tournee,
}

/// Comment un aéronef enchaîne ses trajets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tournee {
    /// Un seul trajet ([`Consigne::Charger`]).
    Simple = 0,
    /// Navette de largage ([`Consigne::NavetteLargage`]) : jusqu'à épuisement du dépôt.
    Largage = 1,
    /// Héliportage ([`Consigne::Transborder`]) : jusqu'à ce que le navire n'ait plus personne à mettre à terre.
    Heliportage = 2,
    /// Héliportage dans l'autre sens ([`Consigne::Rembarquer`]) : jusqu'à ce que plus personne n'attende à terre. Il
    /// charge à la zone, sa « destination » est le navire.
    Rembarquement = 3,
}

impl Tournee {
    fn decode(v: u8) -> Result<Tournee> {
        const TOUTES: [Tournee; 4] = [Tournee::Simple, Tournee::Largage, Tournee::Heliportage, Tournee::Rembarquement];
        TOUTES.get(usize::from(v)).copied().ok_or(Invalid)
    }
}

/// Étape d'une mission de fret ou d'un héliportage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EtapeFret {
    /// Il va au dépôt, ou au navire.
    VersDepot = 0,
    /// Il charge.
    Chargement = 1,
    /// Il va à destination, ou sur l'axe de largage.
    VersDestination = 2,
    /// Il décharge.
    Dechargement = 3,
}

impl EtapeFret {
    pub(super) fn decode(v: u8) -> Result<EtapeFret> {
        Ok(match v {
            0 => EtapeFret::VersDepot,
            1 => EtapeFret::Chargement,
            2 => EtapeFret::VersDestination,
            3 => EtapeFret::Dechargement,
            _ => return Err(Invalid),
        })
    }
}

/// Un navire à flot ou échoué vu par le client (un navire à bord d'un autre n'est pas vu).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NavireVue {
    /// Numéro (celui des ordres ; même suite que les unités).
    pub numero: u32,
    /// Type (indice dans les navires du catalogue).
    pub genre: u16,
    /// Position (milieu du navire, à la flottaison).
    pub pos: Pos,
    /// Cap, en 1/256 de tour.
    pub cap: u8,
    /// Échoué : son étrave touche le fond ou la grève (il débarque, s'il est une embarcation).
    pub echoue: bool,
    /// Point qu'il rejoint, s'il en a un.
    pub but: Option<Pos>,
    /// Circuit qu'il patrouille, s'il en a un.
    pub patrouille: Option<Patrouille>,
    /// Unités à bord.
    pub unites: u16,
    /// Embarcations à bord.
    pub embarcations: u8,
    /// Stocks en cale (t, arrondi au-dessus).
    pub tonnes: u32,
    /// Rang dans les navires du scénario : son nom y est, s'il en a un.
    pub rang: u16,
    /// Navette en cours entre un navire et une grève.
    pub navette: Option<NavetteVue>,
    /// Colons à bord ([`Consigne::Installer`]).
    pub colons: u32,
    /// Où en est l'ordre d'installer des colons, ou d'en chercher.
    pub convoi: Option<EtapeConvoi>,
    /// Barre de vie perdue (G-05), sur 255 : avarié à partir de [`crate::catalogue::IMMOBILISE`], hors de combat à 255.
    pub perte: u8,
}

/// Où en est un navire qui va chercher des colons ([`Consigne::ChercherColons`]) ou en installer
/// ([`Consigne::Installer`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EtapeConvoi {
    /// Aucun port ne convient : plus un réfugié, ou pas de port repris.
    Attend = 0,
    /// Il va en chercher outre-mer.
    VersRefuge = 1,
    /// Au port, il les embarque.
    Embarque = 2,
    /// Il va au port où les débarquer.
    VersPort = 3,
    /// Au port, il les débarque.
    Debarque = 4,
    /// Au port, il n'y a plus de logement libre où les installer.
    SansLogement = 5,
}

impl EtapeConvoi {
    /// Toutes les étapes, dans l'ordre de leur code.
    pub const TOUTES: [EtapeConvoi; 6] = [
        EtapeConvoi::Attend,
        EtapeConvoi::VersRefuge,
        EtapeConvoi::Embarque,
        EtapeConvoi::VersPort,
        EtapeConvoi::Debarque,
        EtapeConvoi::SansLogement,
    ];
}

impl Codec for EtapeConvoi {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }
    fn lire(r: &mut Reader<'_>) -> Result<EtapeConvoi> {
        EtapeConvoi::TOUTES.get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}

/// Navette d'un engin de débarquement vue par le client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavetteVue {
    /// Numéro du navire qu'il vide, ou qu'il remplit.
    pub navire: u32,
    /// Où il en est.
    pub etape: EtapeNavette,
    /// Ce qu'il fait.
    pub sens: SensNavette,
}

/// Ce que fait une navette entre un navire et une grève.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum SensNavette {
    /// Elle met à terre les unités du navire, puis ses stocks ([`Consigne::Transborder`]).
    #[default]
    Debarque = 0,
    /// Elle prend à terre des unités qui attendent ([`Consigne::Rembarquer`]).
    Rembarque = 1,
    /// Elle prend à terre les stocks d'un dépôt ([`Consigne::Reprendre`]).
    Reprend = 2,
}

impl SensNavette {
    /// Tous les sens, dans l'ordre de leur code.
    pub const TOUS: [SensNavette; 3] = [SensNavette::Debarque, SensNavette::Rembarque, SensNavette::Reprend];

    /// Elle porte de la terre au navire.
    pub fn retour(self) -> bool {
        self != SensNavette::Debarque
    }
}

/// Étape d'une navette entre un navire et la terre : où est l'engin, quel que soit le sens où il porte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum EtapeNavette {
    /// Il va au navire.
    #[default]
    VersNavire = 0,
    /// Bord à bord du navire, ou sur son pont : il y prend ce qu'il porte, ou l'y laisse.
    AuNavire = 1,
    /// Il va à la grève.
    VersPlage = 2,
    /// À la grève : il débarque, et attend une place découverte s'il n'y en a plus ; ou il embarque ceux qui l'attendent.
    ATerre = 3,
}

impl EtapeNavette {
    /// Toutes les étapes, dans l'ordre de leur code.
    pub const TOUTES: [EtapeNavette; 4] =
        [EtapeNavette::VersNavire, EtapeNavette::AuNavire, EtapeNavette::VersPlage, EtapeNavette::ATerre];

    /// Étape d'un code.
    pub fn depuis(code: u8) -> Option<EtapeNavette> {
        EtapeNavette::TOUTES.get(usize::from(code)).copied()
    }
}

/// Une munition en vol vue par le client (bombe larguée, obus d'artillerie, plus tard
/// missile) : elle a son numéro, dans la suite de ceux des unités, et se suit comme un
/// véhicule ; elle ne reçoit pas d'ordre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MunitionVue {
    /// Numéro (même suite que les unités et les aéronefs).
    pub numero: u32,
    /// Bombe ou obus (indice dans les bombes du catalogue).
    pub bombe: u16,
    /// Position au sol, sous la munition.
    pub pos: Pos,
    /// Hauteur au-dessus du sol (dm).
    pub hauteur: u16,
    /// Cap, en 1/256 de tour.
    pub cap: u8,
    /// Numéro de l'aéronef qui l'a larguée, ou de l'unité qui a tiré l'obus.
    pub tireur: u32,
    /// Point d'impact ; d'une fusée éclairante, celui qu'elle éclaire.
    pub but: Pos,
    /// Ticks avant l'impact ; 0 : une fusée éclairante ouverte, qui descend en brûlant
    /// ([`crate::catalogue::TypeBombe::fusee`]).
    pub reste: u16,
}

/// Ce qui descend sous voile ([`PlateformeVue`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SousVoile {
    /// Une plateforme de largage, qui porte cette ressource (indice dans celles du catalogue) : au sol, elle devient un
    /// dépôt (sa cargaison) et une construction.
    Fret(u16),
    /// Un parachutiste : cette unité (son numéro), à bord de son parachute jusqu'au sol.
    Parachutiste(u32),
    /// Un membre de l'équipage d'un avion perdu, de ce type d'unité (indice dans le catalogue) : au sol, il en devient une.
    Ejecte(u16),
}

/// Une plateforme de largage ou un parachutiste vus par le client : ils descendent à la verticale, dérivés par le vent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlateformeVue {
    /// Numéro (même suite que les unités et les aéronefs).
    pub numero: u32,
    /// Position au sol, sous elle.
    pub pos: Pos,
    /// Hauteur au-dessus du sol (dm).
    pub hauteur: u16,
    /// Ce qui descend.
    pub charge: SousVoile,
    /// Cap de son axe (1/256 de tour depuis l'est, sens direct) : celui de la construction au sol.
    pub cap: u8,
}

/// Un bâtiment occupé vu par le client (B-02) : ses humains, par leur numéro, et le
/// nombre de zombies entrés. Ses occupants sont à sa porte, dans la liste des unités.
#[derive(Debug, Clone, PartialEq)]
pub struct BatimentVue {
    /// Tile qui possède le bâtiment.
    pub tile: TileId,
    /// Identifiant du bâtiment (BD TOPO, celui de la tile).
    pub batiment: u64,
    /// Numéros des unités entrées, croissants.
    pub occupants: Vec<u32>,
    /// Zombies entrés.
    pub zombies: u32,
}

/// Une explosion vue par le client (bombe) : où, sa taille, et si elle allume un feu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExplosionVue {
    /// Point d'impact.
    pub pos: Pos,
    /// Rayon du souffle (m).
    pub rayon: u16,
    /// Elle allume la végétation.
    pub incendiaire: bool,
}

/// Remorquage d'un véhicule terrestre (SYSTEMES, véhicules).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Attelage {
    /// Ni remorqué ni remorquant.
    #[default]
    Libre = 0,
    /// Il remorque un véhicule.
    Tracteur = 1,
    /// Un dépanneur le remorque : il ne roule pas de lui-même.
    Remorque = 2,
}

/// État d'un véhicule terrestre vu par le client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EtatVehicule {
    /// Remplissage du réservoir, en 1/255.
    pub carburant: u8,
    /// Passagers à bord.
    pub passagers: u8,
    /// Barre de vie perdue, sur 255 (G-05) : immobilisé dès [`crate::catalogue::IMMOBILISE`], détruit à 255.
    pub perte: u8,
    /// Remorquage.
    pub attelage: Attelage,
    /// Personne à bord ne peut le conduire ([`Motorisation::conducteur`](crate::catalogue::Motorisation::conducteur)) :
    /// il ne roule pas.
    pub sans_conducteur: bool,
}

/// Ce que fait une unité (D-01) : l'ordre qu'elle suit, à l'étape où elle en est.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tache {
    /// Tient sa position.
    #[default]
    Tenir = 0,
    /// Rejoint un point.
    Rejoindre = 1,
    /// Va embarquer.
    Embarquer = 2,
    /// Va entrer dans un bâtiment.
    Entrer = 3,
    /// Bâtit une zone.
    Batir = 4,
    /// Va charger au dépôt, ou y charge.
    Charger = 5,
    /// Chargée, va livrer, ou décharge.
    Livrer = 6,
    /// Va se décontaminer.
    Decontaminer = 7,
    /// Mission de feu.
    MissionDeFeu = 8,
    /// Traite les corps : va en chercher un, ou conduit le camion qui les emporte.
    TraiterCorps = 9,
    /// Approvisionne les chantiers d'une zone.
    Approvisionner = 10,
    /// Tient un groupe ravitaillé.
    Ravitailler = 11,
    /// Emballe ou déballe.
    Emballer = 12,
    /// Transvase d'un dépôt à un autre.
    Transvaser = 13,
    /// Dépanne un véhicule.
    Depanner = 14,
    /// Éteint un feu.
    Eteindre = 15,
    /// S'instruit dans un camp.
    Instruire = 16,
    /// Remet en route un véhicule abandonné.
    RemettreEnRoute = 17,
    /// Monte à une tour de guet, ou y est postée.
    Poster = 18,
    /// Attend ceux qui montent à son bord, ou qui en descendent (D-01).
    AttendrePassagers = 19,
    /// Va à la grève où un engin de débarquement la prendra, ou l'y attend (G-06).
    Rembarquer = 20,
    /// À court de munitions ou de carburant, va seule se refaire à un dépôt, puis reviendra à sa place (D-02).
    SeRavitailler = 21,
    /// Un corps sur l'épaule, le porte au camion ou au site (A-16).
    PorterCorps = 22,
    /// Mécanicien, répare ou entretient un véhicule ou un aéronef tout près, sans ordre.
    Reparer = 23,
}

impl Tache {
    /// Toutes, dans l'ordre de leur octet.
    pub const TOUTES: [Tache; 24] = [
        Tache::Tenir,
        Tache::Rejoindre,
        Tache::Embarquer,
        Tache::Entrer,
        Tache::Batir,
        Tache::Charger,
        Tache::Livrer,
        Tache::Decontaminer,
        Tache::MissionDeFeu,
        Tache::TraiterCorps,
        Tache::Approvisionner,
        Tache::Ravitailler,
        Tache::Emballer,
        Tache::Transvaser,
        Tache::Depanner,
        Tache::Eteindre,
        Tache::Instruire,
        Tache::RemettreEnRoute,
        Tache::Poster,
        Tache::AttendrePassagers,
        Tache::Rembarquer,
        Tache::SeRavitailler,
        Tache::PorterCorps,
        Tache::Reparer,
    ];
}

impl Codec for Tache {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }
    fn lire(r: &mut Reader<'_>) -> Result<Tache> {
        Tache::TOUTES.get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}

/// Une unité vue par le client.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UniteVue {
    /// Numéro (celui des ordres).
    pub numero: u32,
    /// Type (indice dans le catalogue).
    pub genre: u16,
    /// Position.
    pub pos: Pos,
    /// Cap, en 1/256 de tour.
    pub cap: u8,
    /// Drapeaux `U_*`.
    pub drapeaux: u8,
    /// Ce qu'elle fait.
    pub tache: Tache,
    /// But de son ordre, si elle en a un.
    pub but: Option<Pos>,
    /// Carburant et passagers, si c'est un véhicule.
    pub vehicule: Option<EtatVehicule>,
    /// Munitions de chaque arme de son type (dans l'ordre du catalogue), en 1/255 de
    /// sa dotation ; `None` au-delà de ses armes.
    pub munitions: [Option<u8>; ARMES_VUES],
    /// Tireur d'une arme servie à deux ([`crate::catalogue::TypeArme::servie`]) : son second est à
    /// côté de lui. Ne s'envoie qu'avec ses munitions.
    pub secondee: bool,
    /// Cap de sa tourelle, en 1/256 de tour, si elle en a une.
    pub tourelle: Option<u8>,
    /// État de santé, si c'est une personne (pas un véhicule).
    pub sante: Option<SanteVue>,
}

/// État `S_*` d'une [`SanteVue`] : blessé léger.
pub const S_BLESSE: u8 = 1;

/// État d'une [`SanteVue`] : blessé grave, il meurt s'il n'est pas opéré à temps.
pub const S_GRAVE: u8 = 2;

/// État d'une [`SanteVue`] : blessé psychique, inapte.
pub const S_PSYCHIQUE: u8 = 4;

/// État d'une [`SanteVue`] : malade.
pub const S_MALADE: u8 = 8;

/// État d'une [`SanteVue`] : en débandade, il fuit et n'obéit plus.
pub const S_DEBANDADE: u8 = 16;

/// État d'une [`SanteVue`] : inapte (convalescent, blessé psychique, blessé grave), il ne combat pas.
pub const S_INAPTE: u8 = 32;

/// État d'une [`SanteVue`] : blessé de guerre, amputé sans poste à l'arrière, une charge.
pub const S_BLESSE_GUERRE: u8 = 64;

/// État d'une [`SanteVue`] : à l'hôpital, en cours d'opération.
pub const S_OPERE: u8 = 128;

/// État de santé d'une personne vu par le client (A-17, A-18) et ce qui reste de ses provisions
/// (D-05) : en 1/255.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SanteVue {
    /// Fatigue.
    pub fatigue: u8,
    /// Moral.
    pub moral: u8,
    /// Faim.
    pub faim: u8,
    /// Soif.
    pub soif: u8,
    /// Usure psychologique.
    pub usure: u8,
    /// Expérience.
    pub experience: u8,
    /// États `S_*`.
    pub etat: u8,
    /// Rations, eau, médicaments, matériel médical, piles et sacs mortuaires qui restent dans son inventaire, en 1/255
    /// de ce qu'il emporte au plein ([`crate::catalogue::Provisions`]) ; 255 : au complet, ou
    /// il n'en emporte pas.
    pub provisions: [u8; PROVISIONS_VUES],
}

/// Provisions d'une [`SanteVue`].
pub const PROVISIONS_VUES: usize = 6;

/// Provisions d'une [`SanteVue`] au complet : elles ne coûtent alors qu'un octet.
pub const PROVISIONS_PLEINES: [u8; PROVISIONS_VUES] = [u8::MAX; PROVISIONS_VUES];

impl SanteVue {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.bytes(&[self.fatigue, self.moral, self.faim, self.soif, self.usure, self.experience, self.etat]);
        // Un bit par provision entamée, puis ce qui en reste.
        let entamees = self.provisions.iter().enumerate().filter(|(_, p)| **p < u8::MAX);
        w.u8(entamees.clone().fold(0, |m, (k, _)| m | 1 << k));
        for (_, p) in entamees {
            w.u8(*p);
        }
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<SanteVue> {
        let [fatigue, moral, faim, soif, usure, experience, etat] = r.bytes::<7>()?;
        let entamees = r.u8()?;
        if entamees >> PROVISIONS_VUES != 0 {
            return Err(Invalid);
        }
        let mut provisions = PROVISIONS_PLEINES;
        for (k, p) in provisions.iter_mut().enumerate() {
            if entamees & 1 << k != 0 {
                *p = r.u8()?;
                if *p == u8::MAX {
                    return Err(Invalid);
                }
            }
        }
        Ok(SanteVue { fatigue, moral, faim, soif, usure, experience, etat, provisions })
    }
}

/// Un tir vu par le client : du tireur au point visé, au 1/10 m.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TirVue {
    /// Tireur.
    pub de: Pos,
    /// Écart du point visé au tireur (dm), à 3,2 km au plus.
    pub vers: [i16; 2],
    /// Le coup a abattu un zombie.
    pub abat: bool,
    /// Arme du tireur (indice dans les armes du catalogue) : son, traceur.
    pub arme: u16,
    /// Munition tirée (indice dans les munitions de l'arme) : éclatement ou non.
    pub munition: u8,
    /// Hauteur du tireur au-dessus du sol (m) : un aéronef en vol ; 0 au sol.
    pub hauteur: u8,
}

impl TirVue {
    /// Tir de `de`, à `hauteur` m du sol, vers `vers` avec la munition `munition` de l'arme
    /// `arme` ; `None` au-delà de 3,2 km.
    pub fn new(de: Pos, hauteur: f32, vers: Pos, abat: bool, arme: u16, munition: u8) -> Option<TirVue> {
        let v = de.vector_to(vers);
        let q = |x: f32| {
            let d = (x * 10.0).round();
            (-32_000.0..=32_000.0).contains(&d).then_some(d as i16)
        };
        let hauteur = hauteur.round().clamp(0.0, 255.0) as u8;
        Some(TirVue { de, vers: [q(v[0])?, q(v[1])?], abat, arme, munition, hauteur })
    }
    /// Point visé.
    pub fn vers(&self) -> Pos {
        self.de.offset([f32::from(self.vers[0]) / 10.0, f32::from(self.vers[1]) / 10.0])
    }
}

/// Bit des drapeaux d'un aéronef : il suit un axe de frappe.
pub(super) const A_FRAPPE: u8 = 0x20;

/// Bit des drapeaux d'un aéronef : il a un emplacement.
pub(super) const A_EMPLACEMENT: u8 = 0x10;

/// Bits de la phase dans les drapeaux d'un aéronef.
pub(super) const A_PHASE: u8 = 0x0F;

impl EtatVehicule {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        let etat = self.attelage as u8 | u8::from(self.sans_conducteur) << 2;
        w.bytes(&[self.carburant, self.passagers, self.perte, etat]);
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<EtatVehicule> {
        let [carburant, passagers, perte, etat] = r.bytes::<4>()?;
        let attelage = match etat & !4 {
            0 => Attelage::Libre,
            1 => Attelage::Tracteur,
            2 => Attelage::Remorque,
            _ => return Err(Invalid),
        };
        Ok(EtatVehicule { carburant, passagers, perte, attelage, sans_conducteur: etat & 4 != 0 })
    }
}

/// Munitions d'une unité qui a une arme au moins : les armes du type, dans l'ordre ; seules les premières, sans trou.
pub(super) fn ecrire_munitions(w: &mut Writer, munitions: &[Option<u8>; ARMES_VUES], secondee: bool) {
    let n = munitions.iter().take_while(|m| m.is_some()).count();
    w.u8(n as u8 | if secondee { U_SECONDEE } else { 0 });
    for m in munitions.iter().map_while(|m| *m) {
        w.u8(m);
    }
}

pub(super) fn lire_munitions(r: &mut Reader<'_>) -> Result<([Option<u8>; ARMES_VUES], bool)> {
    let compte = r.u8()?;
    let n = usize::from(compte & !U_SECONDEE);
    if !(1..=ARMES_VUES).contains(&n) {
        return Err(Invalid);
    }
    let mut munitions = [None; ARMES_VUES];
    for m in munitions.iter_mut().take(n) {
        *m = Some(r.u8()?);
    }
    Ok((munitions, compte & U_SECONDEE != 0))
}

impl Numerote for UniteVue {
    fn numero(&self) -> u32 {
        self.numero
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        w.u16(self.genre);
        w.pos(self.pos);
        w.u8(self.cap);
        let but = if self.but.is_some() { 0x80 } else { 0 };
        let vehicule = if self.vehicule.is_some() { 0x40 } else { 0 };
        let munitions = if self.munitions[0].is_some() { U_MUNITIONS } else { 0 };
        let tourelle = if self.tourelle.is_some() { U_TOURELLE } else { 0 };
        let sante = if self.sante.is_some() { U_SANTE } else { 0 };
        w.u8(self.drapeaux | but | vehicule | munitions | tourelle | sante);
        self.tache.ecrire(w);
        if let Some(b) = self.but {
            w.pos(b);
        }
        if let Some(v) = self.vehicule {
            v.ecrire(w);
        }
        if munitions != 0 {
            ecrire_munitions(w, &self.munitions, self.secondee);
        }
        if let Some(t) = self.tourelle {
            w.u8(t);
        }
        if let Some(x) = self.sante {
            x.ecrire(w);
        }
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<UniteVue> {
        let (genre, pos, cap, d) = (r.u16()?, r.pos()?, r.u8()?, r.u8()?);
        if d & 0x3F & !(U_TOUS | U_MUNITIONS | U_TOURELLE | U_SANTE) != 0 {
            return Err(Invalid);
        }
        let tache = Tache::lire(r)?;
        let but = if d & 0x80 != 0 { Some(r.pos()?) } else { None };
        let vehicule = if d & 0x40 != 0 { Some(EtatVehicule::lire(r)?) } else { None };
        let (munitions, secondee) = if d & U_MUNITIONS != 0 { lire_munitions(r)? } else { ([None; ARMES_VUES], false) };
        let tourelle = if d & U_TOURELLE != 0 { Some(r.u8()?) } else { None };
        let sante = if d & U_SANTE != 0 { Some(SanteVue::lire(r)?) } else { None };
        let drapeaux = d & U_TOUS;
        Ok(UniteVue { numero, genre, pos, cap, drapeaux, tache, but, vehicule, munitions, secondee, tourelle, sante })
    }
}

impl Numerote for AeronefVue {
    fn numero(&self) -> u32 {
        self.numero
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        w.u16(self.genre);
        w.pos(self.pos);
        w.u16(self.hauteur);
        w.u8(self.cap);
        let but = if self.but.is_some() { 0x80 } else { 0 };
        let patrouille = if self.patrouille.is_some() { 0x40 } else { 0 };
        let frappe = if self.frappe.is_some() { A_FRAPPE } else { 0 };
        let emplacement = if self.emplacement.is_some() { A_EMPLACEMENT } else { 0 };
        w.u8(self.phase as u8 | but | patrouille | frappe | emplacement);
        w.bytes(&[self.carburant, self.passagers, self.emport, self.chargement, self.munitions]);
        w.bytes(&[self.potentiel, self.perte]);
        let fret = self.fret.map_or(0, |f| 0x20 | f.etape as u8 | (f.tournee as u8) << 3);
        let charge = if self.charge.is_some() { 0x40 } else { 0 };
        w.u8(fret | charge | if self.pont.is_some() { 0x80 } else { 0 });
        if let Some(b) = self.but {
            w.pos(b);
        }
        if let Some(p) = &self.patrouille {
            p.ecrire(w);
        }
        if let Some((de, vers)) = self.frappe {
            w.pos(de);
            w.pos(vers);
        }
        if let Some(e) = self.emplacement {
            w.varint(u64::from(e));
        }
        if let Some(n) = self.pont {
            w.varint(u64::from(n));
        }
        if let Some(genre) = self.charge {
            w.u16(genre);
        }
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<AeronefVue> {
        let (genre, pos, hauteur, cap, d) = (r.u16()?, r.pos()?, r.u16()?, r.u8()?, r.u8()?);
        let phase = PhaseVol::decode(d & A_PHASE)?;
        let [carburant, passagers, emport, chargement, munitions, potentiel, perte] = r.bytes::<7>()?;
        if usize::from(chargement) >= crate::catalogue::MAX_CHARGEMENTS {
            return Err(Invalid);
        }
        let f = r.u8()?;
        let fret = match f & 0x3f {
            0 => None,
            x if x & 0x20 != 0 => {
                Some(FretVue { etape: EtapeFret::decode(x & 0x07)?, tournee: Tournee::decode((x >> 3) & 0x03)? })
            }
            _ => return Err(Invalid),
        };
        let numero_suivant = |r: &mut Reader<'_>| Varint::lire(r);
        let but = if d & 0x80 != 0 { Some(r.pos()?) } else { None };
        let patrouille = if d & 0x40 != 0 { Some(Patrouille::lire(r)?) } else { None };
        let frappe = if d & A_FRAPPE != 0 { Some((r.pos()?, r.pos()?)) } else { None };
        let emplacement = if d & A_EMPLACEMENT != 0 { Some(numero_suivant(r)?) } else { None };
        let pont = if f & 0x80 != 0 { Some(numero_suivant(r)?) } else { None };
        let charge = if f & 0x40 != 0 { Some(r.u16()?) } else { None };
        Ok(AeronefVue {
            numero,
            genre,
            pos,
            hauteur,
            cap,
            phase,
            carburant,
            passagers,
            but,
            patrouille,
            emport,
            chargement,
            frappe,
            emplacement,
            pont,
            munitions,
            fret,
            charge,
            potentiel,
            perte,
        })
    }
}

impl Numerote for NavireVue {
    fn numero(&self) -> u32 {
        self.numero
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        w.u16(self.genre);
        w.pos(self.pos);
        w.u8(self.cap);
        let but = if self.but.is_some() { 0x80 } else { 0 };
        let patrouille = if self.patrouille.is_some() { 0x40 } else { 0 };
        let navette = if self.navette.is_some() { 0x20 } else { 0 };
        let colons = if self.colons > 0 { 0x10 } else { 0 };
        let convoi = if self.convoi.is_some() { 0x08 } else { 0 };
        let perte = if self.perte > 0 { 0x04 } else { 0 };
        w.u8(u8::from(self.echoue) | but | patrouille | navette | colons | convoi | perte);
        w.varint(u64::from(self.unites));
        w.u8(self.embarcations);
        w.varint(u64::from(self.tonnes));
        w.varint(u64::from(self.rang));
        if let Some(b) = self.but {
            w.pos(b);
        }
        if let Some(p) = &self.patrouille {
            p.ecrire(w);
        }
        if let Some(x) = &self.navette {
            w.varint(u64::from(x.navire));
            w.u8((x.sens as u8) << 6 | x.etape as u8);
        }
        if self.colons > 0 {
            w.varint(u64::from(self.colons));
        }
        if let Some(x) = &self.convoi {
            x.ecrire(w);
        }
        if self.perte > 0 {
            w.u8(self.perte);
        }
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<NavireVue> {
        let (genre, pos, cap, d) = (r.u16()?, r.pos()?, r.u8()?, r.u8()?);
        if d & 0x02 != 0 {
            return Err(Invalid);
        }
        let unites = Varint::lire(r)?;
        let embarcations = r.u8()?;
        let (tonnes, rang) = (Varint::lire(r)?, Varint::lire(r)?);
        let but = if d & 0x80 != 0 { Some(r.pos()?) } else { None };
        let patrouille = if d & 0x40 != 0 { Some(Patrouille::lire(r)?) } else { None };
        let navette = if d & 0x20 != 0 {
            let (navire, x) = (Varint::lire(r)?, r.u8()?);
            let sens = SensNavette::TOUS.get(usize::from(x >> 6)).copied().ok_or(Invalid)?;
            Some(NavetteVue { navire, etape: EtapeNavette::depuis(x & 0x3f).ok_or(Invalid)?, sens })
        } else {
            None
        };
        let colons = if d & 0x10 != 0 { Varint::lire(r)? } else { 0 };
        if d & 0x10 != 0 && colons == 0 {
            return Err(Invalid);
        }
        let convoi = if d & 0x08 != 0 { Some(EtapeConvoi::lire(r)?) } else { None };
        let perte = if d & 0x04 != 0 { r.u8()? } else { 0 };
        if d & 0x04 != 0 && perte == 0 {
            return Err(Invalid);
        }
        Ok(NavireVue {
            numero,
            genre,
            pos,
            cap,
            echoue: d & 1 != 0,
            but,
            patrouille,
            unites,
            embarcations,
            tonnes,
            rang,
            navette,
            colons,
            convoi,
            perte,
        })
    }
}

codec_struct!(TirVue { de: Position, vers: Tableau<I16>, abat: Booleen, arme: U16, munition: U8, hauteur: U8 }
    si vers.iter().all(|v| (-32_000..=32_000).contains(v))
        && usize::from(munition) < crate::catalogue::MAX_MUNITIONS_ARME);

codec_struct!(ExplosionVue { pos: Position, rayon: U16, incendiaire: Booleen });

impl Numerote for MunitionVue {
    fn numero(&self) -> u32 {
        self.numero
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        w.u16(self.bombe);
        w.pos(self.pos);
        w.u16(self.hauteur);
        w.u8(self.cap);
        w.varint(u64::from(self.tireur));
        w.pos(self.but);
        w.u16(self.reste);
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<MunitionVue> {
        let (bombe, pos, hauteur, cap) = (r.u16()?, r.pos()?, r.u16()?, r.u8()?);
        let tireur = Varint::lire(r)?;
        let (but, reste) = (r.pos()?, r.u16()?);
        Ok(MunitionVue { numero, bombe, pos, hauteur, cap, tireur, but, reste })
    }
}

impl Numerote for PlateformeVue {
    fn numero(&self) -> u32 {
        self.numero
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        w.pos(self.pos);
        w.u16(self.hauteur);
        match self.charge {
            SousVoile::Fret(ressource) => {
                w.u8(0);
                w.u16(ressource);
            }
            SousVoile::Parachutiste(unite) => {
                w.u8(1);
                w.varint(u64::from(unite));
            }
            SousVoile::Ejecte(genre) => {
                w.u8(2);
                w.u16(genre);
            }
        }
        w.u8(self.cap);
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<PlateformeVue> {
        let (pos, hauteur) = (r.pos()?, r.u16()?);
        let charge = match r.u8()? {
            0 => SousVoile::Fret(r.u16()?),
            1 => SousVoile::Parachutiste(Varint::lire(r)?),
            2 => SousVoile::Ejecte(r.u16()?),
            _ => return Err(Invalid),
        };
        Ok(PlateformeVue { numero, pos, hauteur, charge, cap: r.u8()? })
    }
}

codec_struct!(BatimentVue { tile: Tuile, batiment: Varint, occupants: Suite<MAX_OCCUPANTS_VUS>, zombies: Varint });

impl Cle for BatimentVue {
    type Cle = (TileId, u64);
    fn cle(&self) -> (TileId, u64) {
        (self.tile, self.batiment)
    }
}
