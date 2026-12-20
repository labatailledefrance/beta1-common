//! Protocole entre le serveur (qui fait autorité) et les clients : messages
//! binaires sur WebSocket, écrits à la main (P-24).
//!
//! Handshake : le client envoie [`ClientMessage::Hello`] avec son
//! [`FINGERPRINT`] ; le serveur répond [`ServerMessage::Welcome`], qui porte le
//! catalogue compilé ([`crate::catalogue`]), ou [`ServerMessage::Rejected`] et ferme. Client et serveur ont toujours la même
//! version (H-01) : un fingerprint différent veut dire « rechargez le client ».
//!
//! Ensuite, le client dit ce qu'il regarde ([`ClientMessage::Vue`]) et donne
//! des ordres à des unités ([`ClientMessage::Ordre`], D-02) ou à une formation
//! ([`ClientMessage::OrdreFormation`], D-01 : le serveur le décompose) ; le
//! serveur lui envoie, à 10 Hz, l'état ([`ServerMessage::State`]) et les
//! zombies proches de sa vue ([`ServerMessage::Zombies`]), les plus proches
//! d'abord, dans un budget fixe (60 ko/s par client, H-05). Toutes les 2 s,
//! la densité des zombies par case de 50 m autour de la vue
//! ([`ServerMessage::Densites`]) : la foule au-delà des zombies individuels.
//!
//! Avec l'état, les unités proches de la vue, les aéronefs et les tirs récents
//! ([`ServerMessage::Unites`]) : ils sont peu nombreux, on les envoie
//! entiers. Une unité à bord d'un aéronef n'est pas envoyée : l'aéronef
//! compte ses passagers.
//!
//! Au-delà, la population de **chaque tile** de la France : le client la
//! calcule au départ depuis l'index national de la publication (habitants ×
//! densité du [`Depart`], donné au `Welcome`), et le serveur ne lui envoie que
//! les niveaux qui ont changé depuis ce qu'il croit
//! ([`ServerMessage::Comptes`], P-26). Comme un `rsync` : l'état de départ est
//! connu des deux côtés, seules les différences voyagent.
//!
//! Le temps du jeu est le temps réel (A-02) : le `Welcome` donne l'heure UTC
//! de son tick, le client en déduit celle de chaque tick (50 ms par tick) pour
//! le soleil et la lune ([`crate::astres`]). La météo réelle (A-11) arrive au
//! point visé par la vue ([`ServerMessage::Meteo`]), quand elle change.
//!
//! Le feu (A-06) : toutes les 2 s, l'état des tiles où il y a du feu, proches de
//! la vue, si elles ont changé depuis le dernier envoi ([`ServerMessage::Feux`]) :
//! cases en feu et cases brûlées, en plages de cases consécutives.
//!
//! Les constructions (CONSTRUCTIONS.md) : un joueur pose des chantiers par l'ordre
//! [`Consigne::Construire`], même sans unité : un élément, une ligne ou une part d'un
//! plan, en un seul ordre ; le serveur juge chaque élément et répond à son seul auteur
//! ([`ServerMessage::AccusePose`]). Des bâtisseurs les bâtissent ([`Consigne::Batir`]),
//! un véhicule logistique les approvisionne ([`Consigne::Approvisionner`]). Toutes les
//! 0,5 s, chaque client reçoit les constructions (chantiers compris, avec ce qui leur
//! manque) des tiles proches de sa vue qui ont changé ([`ServerMessage::Constructions`]),
//! et les dépôts proches quand leurs stocks changent ([`ServerMessage::Depots`]).
//!
//! Les corps (A-16) : comptés par case de 10 m, pas des entités. Toutes les 2 s,
//! chaque client reçoit le compte des tiles proches de sa vue qui ont changé
//! ([`ServerMessage::Corps`]) ; il dessine les tas lui-même, avec une graine,
//! comme les bâtiments.
//!
//! La logistique (G-03, D-03, D-05) : un véhicule qui a du fret reçoit l'ordre
//! [`Consigne::Charger`] (charger à un dépôt, décharger à un dépôt, en un point
//! ou auprès d'une unité). Le client reçoit la cargaison des unités qu'il suit
//! quand elle change ([`ServerMessage::Cargaisons`]) et, comme tous les autres,
//! les alertes communes ([`ServerMessage::Alertes`], D-04).
//!
//! Les actions en cours (C-03) : ce que font les unités proches de la vue, avec leur
//! avancement ([`ServerMessage::Actions`]) ; celui d'un chantier est déjà dans sa
//! construction.
//!
//! L'organigramme (D-01) : formations (groupe, section, compagnie, régiment), leur place,
//! leurs membres directs et leur consigne. Chaque client reçoit, toutes les secondes, celles
//! qui ont changé depuis son dernier envoi ([`ServerMessage::Organigramme`]) : toutes à la
//! connexion, en plusieurs messages.
//!
//! La carte et le globe (C-02) montrent toutes les unités, en permanence : toutes
//! les 2 s, chaque client reçoit la position de toutes les unités et de tous les
//! aéronefs du monde, à la case de 3,9 m près ([`ServerMessage::Positions`]). Le
//! message est le même pour tous : le serveur l'encode une fois.

use crate::codec::{Invalid, Reader, Result, Writer};
use crate::geo::{Pos, TileId};

include!(concat!(env!("OUT_DIR"), "/fingerprint.rs"));

/// Fréquence de la simulation (ticks par seconde).
pub const TICKS_PER_SECOND: u32 = 20;
/// Taille maximale d'un message reçu par le serveur, en octets.
pub const MAX_CLIENT_MESSAGE: usize = 4096;
/// Rayon maximal de la vue des zombies individuels (m) ; au-delà, carte de densité (F-01).
pub const RAYON_MAX: f32 = 1000.0;
/// Octets visés par message [`ServerMessage::Zombies`] : 6 ko par état, 60 ko/s à 10 Hz.
pub const BUDGET_ZOMBIES: usize = 6000;
/// Durée maximale d'une estime (ticks) : au-delà, le zombie est supposé arrêté.
pub const ESTIME_MAX: f32 = 2.0 * TICKS_PER_SECOND as f32;

/// Côté d'une case de densité (m).
pub const CASE_DENSITE: f32 = 50.0;
/// Cases de densité par côté de tile (20 × 20 = 400).
pub const CASES_DENSITE: usize = 20;
/// Octets au plus d'un message [`ServerMessage::Densites`] (12 ko toutes les 2 s : 6 ko/s).
pub const BUDGET_DENSITES: usize = 12_000;

/// Octets au plus d'un message [`ServerMessage::Comptes`] (4 ko toutes les 2 s : 2 ko/s).
pub const BUDGET_COMPTES: usize = 4000;

/// Portée de la vue des unités autour de la vue du client (m).
pub const RAYON_UNITES: f32 = 5000.0;
/// Unités au plus dans un [`ServerMessage::Unites`].
pub const MAX_UNITES_VUES: usize = 1024;
/// Tirs au plus dans un [`ServerMessage::Unites`].
pub const MAX_TIRS_VUS: usize = 256;
/// Portée des tirs envoyés autour de la vue du client (m).
pub const RAYON_TIRS: f32 = 1500.0;

/// Drapeau d'une [`UniteVue`] : mordue, elle deviendra zombie.
pub const U_MORDUE: u8 = 1;
/// Drapeau d'une [`UniteVue`] : elle se déplace.
pub const U_EN_MARCHE: u8 = 2;
/// Drapeau d'une [`UniteVue`] : elle a tiré depuis le dernier état.
pub const U_TIRE: u8 = 4;
const U_TOUS: u8 = U_MORDUE | U_EN_MARCHE | U_TIRE;
/// Bit de l'encodage : l'unité est une personne, avec son état de santé ([`SanteVue`]).
const U_SANTE: u8 = 0x08;
/// Bit de l'encodage : l'unité porte ses munitions.
const U_MUNITIONS: u8 = 0x20;
/// Bit de l'encodage : l'unité a une tourelle.
const U_TOURELLE: u8 = 0x10;
/// Armes d'une unité au plus (celles de son type, [`crate::catalogue::MAX_ARMES_UNITE`]).
pub const ARMES_VUES: usize = crate::catalogue::MAX_ARMES_UNITE;

/// Aéronefs au plus dans un [`ServerMessage::Unites`].
pub const MAX_AERONEFS_VUS: usize = 256;
/// Navires au plus dans un [`ServerMessage::Unites`].
pub const MAX_NAVIRES_VUS: usize = 256;
/// Explosions au plus dans un [`ServerMessage::Unites`].
pub const MAX_EXPLOSIONS_VUES: usize = 64;
/// Munitions en vol au plus dans un [`ServerMessage::Unites`].
pub const MAX_MUNITIONS_VUES: usize = 64;
/// Plateformes de largage sous voile au plus dans un [`ServerMessage::Unites`].
pub const MAX_PLATEFORMES_VUES: usize = 64;
/// Vitesse du temps au plus ([`ServerMessage::Welcome`]).
pub const VITESSE_MAX: u8 = 16;
/// Cadence du temps quand le serveur suit (A-02) : 100 % du temps réel.
pub const CADENCE_PLEINE: u8 = 100;
/// Rayon au plus d'une mission de feu (m).
pub const RAYON_MISSION_MAX: u16 = 2000;
/// Bâtiments occupés au plus dans un [`ServerMessage::Unites`].
pub const MAX_BATIMENTS_VUS: usize = 4096;
/// Occupants au plus d'un [`BatimentVue`].
pub const MAX_OCCUPANTS_VUS: usize = 1024;

/// Cases de 2 m d'une tile (500 × 500), indice `j * 500 + i`, j = 0 au sud.
pub const CASES_TILE: u32 = 250_000;
/// Portée de l'état du feu envoyé autour de la vue du client (m).
pub const RAYON_FEUX: f32 = 5000.0;
/// Tiles au plus dans un [`ServerMessage::Feux`].
pub const MAX_TILES_FEUX: usize = 128;
/// Octets visés par message [`ServerMessage::Feux`] (16 ko toutes les 2 s : 8 ko/s).
pub const BUDGET_FEUX: usize = 16_000;

/// Côté d'une case de corps (m, A-16).
pub const CASE_CORPS: f32 = 10.0;
/// Cases de corps par côté de tile (100 × 100 = 10 000), indice `j * 100 + i`, j = 0 au sud.
pub const CASES_CORPS: usize = 100;
/// Portée des corps envoyés autour de la vue du client (m) : ils ne se voient que de près.
pub const RAYON_CORPS: f32 = 2000.0;
/// Tiles au plus dans un [`ServerMessage::Corps`].
pub const MAX_TILES_CORPS: usize = 64;
/// Octets visés par message [`ServerMessage::Corps`] (16 ko toutes les 2 s, seulement
/// quand des corps tombent ou sont enlevés près de la vue).
pub const BUDGET_CORPS: usize = 16_000;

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
    /// Panne sèche : descend se poser où il est.
    Panne = 4,
    /// Avion au sol qui roule sur la piste : décollage ou atterrissage.
    Roulage = 5,
    /// Avion au sol qui roule entre son emplacement et la piste, lentement.
    Taxi = 6,
}

impl PhaseVol {
    fn decode(v: u8) -> Result<PhaseVol> {
        Ok(match v {
            0 => PhaseVol::Pose,
            1 => PhaseVol::Montee,
            2 => PhaseVol::Croisiere,
            3 => PhaseVol::Descente,
            4 => PhaseVol::Panne,
            5 => PhaseVol::Roulage,
            6 => PhaseVol::Taxi,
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
    /// Mission de fret en cours (ordres `Charger` et `NavetteLargage`).
    pub fret: Option<FretVue>,
}

/// Mission de fret d'un avion de transport vue par le client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FretVue {
    /// Ce qu'il fait.
    pub etape: EtapeFret,
    /// Navette de largage ([`Consigne::NavetteLargage`]) : il recommence jusqu'à épuisement.
    pub navette: bool,
}

/// Étape d'une mission de fret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EtapeFret {
    /// Il va au dépôt.
    VersDepot = 0,
    /// Il charge.
    Chargement = 1,
    /// Il va à destination, ou sur l'axe de largage.
    VersDestination = 2,
    /// Il décharge.
    Dechargement = 3,
}

impl EtapeFret {
    fn decode(v: u8) -> Result<EtapeFret> {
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
    /// Navette de débarquement en cours ([`Consigne::Transborder`]).
    pub navette: Option<NavetteVue>,
}

/// Navette d'un engin de débarquement vue par le client ([`Consigne::Transborder`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavetteVue {
    /// Numéro du navire qu'il vide.
    pub navire: u32,
    /// Ce qu'il fait.
    pub etape: EtapeNavette,
}

/// Étape d'une navette de débarquement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum EtapeNavette {
    /// Il va au navire.
    #[default]
    VersNavire = 0,
    /// Bord à bord, il charge.
    Chargement = 1,
    /// Il va à la grève.
    VersPlage = 2,
    /// À la grève, il débarque ; il attend une place découverte s'il n'y en a plus.
    Dechargement = 3,
}

impl EtapeNavette {
    /// Toutes les étapes, dans l'ordre de leur code.
    pub const TOUTES: [EtapeNavette; 4] =
        [EtapeNavette::VersNavire, EtapeNavette::Chargement, EtapeNavette::VersPlage, EtapeNavette::Dechargement];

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
    /// Point d'impact.
    pub but: Pos,
    /// Ticks avant l'impact.
    pub reste: u16,
}

/// Une plateforme de largage sous voile vue par le client : elle descend à la verticale,
/// dérivée par le vent ; au sol, elle devient un dépôt (sa cargaison) et une construction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlateformeVue {
    /// Numéro (même suite que les unités et les aéronefs).
    pub numero: u32,
    /// Position au sol, sous elle.
    pub pos: Pos,
    /// Hauteur au-dessus du sol (dm).
    pub hauteur: u16,
    /// Ressource qu'elle porte (indice dans les ressources du catalogue).
    pub ressource: u16,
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

/// P-27 : une explosion nucléaire (G-05), gardée toute la partie : le client en tire tout le
/// rendu (`crate::nucleaire`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExplosionNucleaire {
    /// Point zéro au sol.
    pub pos: Pos,
    /// Rendement (kt).
    pub kt: f32,
    /// Hauteur de l'explosion au-dessus du sol (m).
    pub hauteur: f32,
    /// Tick de l'explosion.
    pub tick: u64,
    /// Allumage par l'éclair, que le client refait à l'identique ([`crate::allumage`]) : graine
    /// des tirages.
    pub graine: u64,
    /// Facteur d'humidité sur les seuils ([`crate::allumage::humide`]).
    pub humide: f32,
    /// Visibilité (m).
    pub visibilite: f32,
    /// Altitude de l'explosion (m) : relief grossier au point zéro et hauteur.
    pub z: f32,
}

/// Explosions nucléaires au plus dans un [`ServerMessage::Nucleaire`] : toutes celles d'une partie.
pub const NUCLEAIRES_MAX: usize = 2048;

/// Demande d'une action irréversible (H-04) : un vote des joueurs connectés la décide ; acquise,
/// le serveur donne l'ordre.
#[derive(Debug, Clone, PartialEq)]
pub enum Demande {
    /// Frappe nucléaire de l'avion `avion`, qui emporte une arme nucléaire (ASMP-A), sur `cible` :
    /// acquise, il décolle s'il est posé, tire à portée et rentre se poser d'où il est parti.
    FrappeNucleaire {
        /// Numéro de l'avion.
        avion: u32,
        /// Point visé (point zéro).
        cible: Pos,
    },
    /// Tir d'un missile balistique (M51) du SNLE `snle` : une cible par tête, dans l'ordre des
    /// têtes. Acquis, l'ordre est transmis par le CTM, puis le missile vole.
    TirBalistique {
        /// Indice du SNLE dans ceux du scénario.
        snle: u8,
        /// Cibles, une par tête, de 1 à [`crate::catalogue::MAX_TETES`].
        cibles: Vec<Pos>,
    },
}

/// Écrit une [`Demande`].
fn ecrire_demande(w: &mut Writer, d: &Demande) {
    match d {
        Demande::FrappeNucleaire { avion, cible } => {
            w.u8(0);
            w.varint(u64::from(*avion));
            w.pos(*cible);
        }
        Demande::TirBalistique { snle, cibles } => {
            w.u8(1);
            w.u8(*snle);
            w.u8(cibles.len() as u8);
            for c in cibles {
                w.pos(*c);
            }
        }
    }
}

/// Lit ce qu'écrit [`ecrire_demande`] (strict).
fn lire_demande(r: &mut Reader) -> Result<Demande> {
    Ok(match r.u8()? {
        0 => Demande::FrappeNucleaire { avion: u32::try_from(r.varint()?).map_err(|_| Invalid)?, cible: r.pos()? },
        1 => {
            let snle = r.u8()?;
            let k = usize::from(r.u8()?);
            if k == 0 || k > crate::catalogue::MAX_TETES {
                return Err(Invalid);
            }
            let cibles = (0..k).map(|_| r.pos()).collect::<Result<Vec<_>>>()?;
            Demande::TirBalistique { snle, cibles }
        }
        _ => return Err(Invalid),
    })
}

/// Votes au plus dans un [`ServerMessage::Votes`] : en cours et récents.
pub const MAX_VOTES: usize = 32;

/// Où en est un vote (H-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EtatVote {
    /// Ouvert : on peut voter.
    EnCours = 0,
    /// Acquis : la majorité des voix exprimées pour (au moins une) ; l'ordre est donné.
    Acquis = 1,
    /// Refusé : pas de majorité pour (égalité comprise).
    Refuse = 2,
    /// Acquis mais sans suite : ce qu'il fallait a disparu entre-temps (avion abattu ou
    /// désarmé, CTM perdu, missiles épuisés).
    Annule = 3,
}

impl EtatVote {
    /// Tous, dans l'ordre de leur octet.
    pub const TOUS: [EtatVote; 4] = [EtatVote::EnCours, EtatVote::Acquis, EtatVote::Refuse, EtatVote::Annule];
}

/// Un vote vu par un client.
#[derive(Debug, Clone, PartialEq)]
pub struct VoteVue {
    /// Numéro.
    pub numero: u32,
    /// Ce qu'il décide.
    pub demande: Demande,
    /// Tick de sa fin (en cours) ou de sa clôture.
    pub fin: u64,
    /// Voix pour.
    pub pour: u16,
    /// Voix contre.
    pub contre: u16,
    /// Votants possibles : les adresses des joueurs connectés.
    pub votants: u16,
    /// Où il en est.
    pub etat: EtatVote,
    /// Voix de ce client (de son adresse), s'il a voté.
    pub voix: Option<bool>,
}

/// Pourquoi une [`Demande`] est refusée sans vote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusDemande {
    /// Avion inconnu, ou sans arme nucléaire chargée.
    SansArme = 0,
    /// Cible hors du monde du jeu.
    HorsMonde = 1,
    /// Un vote est déjà ouvert pour cet avion ou ce SNLE.
    DejaEnVote = 2,
    /// Trop de votes ouverts à la fois.
    TropDeVotes = 3,
    /// SNLE inconnu, ou sans missile.
    SansMissile = 4,
    /// Pas autant de cibles que de têtes.
    Cibles = 5,
    /// Pas de CTM dans les données du serveur.
    SansCtm = 6,
    /// CTM sans garnison du génie suffisante dans son emprise.
    CtmSansGarnison = 7,
    /// CTM sans carburant pour ses groupes électrogènes.
    CtmSansCarburant = 8,
}

impl RefusDemande {
    /// Tous, dans l'ordre de leur octet.
    pub const TOUS: [RefusDemande; 9] = [
        RefusDemande::SansArme,
        RefusDemande::HorsMonde,
        RefusDemande::DejaEnVote,
        RefusDemande::TropDeVotes,
        RefusDemande::SansMissile,
        RefusDemande::Cibles,
        RefusDemande::SansCtm,
        RefusDemande::CtmSansGarnison,
        RefusDemande::CtmSansCarburant,
    ];
}

/// Tirs balistiques en cours au plus dans un [`EtatDissuasion`].
pub const MAX_TIRS: usize = 64;

/// Un tir balistique en cours : l'ordre transmis par le CTM jusqu'à `depart`, puis le vol.
#[derive(Debug, Clone, PartialEq)]
pub struct TirBalistiqueVue {
    /// SNLE qui tire (indice dans ceux du scénario).
    pub snle: u8,
    /// Cibles, une par tête.
    pub cibles: Vec<Pos>,
    /// Tick du lancement (fin de la transmission).
    pub depart: u64,
    /// Tick de l'explosion de la première tête ; les suivantes à l'écart du catalogue.
    pub arrivee: u64,
}

/// État de la dissuasion (G-05) : le CTM, les missiles des SNLE, les tirs en cours.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EtatDissuasion {
    /// Position du CTM, s'il est dans les données.
    pub ctm: Option<Pos>,
    /// Unités de la garnison dans son emprise.
    pub garnison: u16,
    /// Carburant de ses groupes électrogènes, aux dépôts de son emprise.
    pub carburant: f32,
    /// Missiles à bord de chaque SNLE du scénario, dans leur ordre ([`crate::catalogue::MAX_SNLE`] au plus).
    pub missiles: Vec<u16>,
    /// Tirs en cours, [`MAX_TIRS`] au plus.
    pub tirs: Vec<TirBalistiqueVue>,
}

/// État d'un bâtiment après le souffle (B-02, G-05) : intact.
pub const BATIMENT_INTACT: u8 = 0;
/// Vitres soufflées.
pub const BATIMENT_VITRES: u8 = 1;
/// Toit arraché, façade éventrée.
pub const BATIMENT_EVENTRE: u8 = 2;
/// Effondré : des gravats.
pub const BATIMENT_EFFONDRE: u8 = 3;
/// Bâtiments au plus d'une tile dans un [`DegatsTile`].
pub const MAX_BATIMENTS_TILE: usize = 65_536;
/// Portée des dégâts envoyés autour de la vue du client (m) : les bâtiments se voient de loin.
pub const RAYON_DEGATS: f32 = 12_000.0;
/// Tiles au plus dans un [`ServerMessage::Degats`].
pub const MAX_TILES_DEGATS: usize = 128;
/// Octets visés par message [`ServerMessage::Degats`].
pub const BUDGET_DEGATS: usize = 32_000;

/// Feu d'un bâtiment : intact.
pub const BATIMENT_SANS_FEU: u8 = 0;
/// En feu.
pub const BATIMENT_EN_FEU: u8 = 1;
/// Brûlé.
pub const BATIMENT_BRULE: u8 = 2;

/// Dégâts et feu des bâtiments d'une tile (P-27) : l'état de chacun (0 à 3) et son feu (0 à 2),
/// dans l'ordre de la section des bâtiments de la tile, que le serveur et le client lisent de
/// la même façon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DegatsTile {
    /// Tile.
    pub tile: TileId,
    /// État de chaque bâtiment ([`BATIMENT_INTACT`] à [`BATIMENT_EFFONDRE`]).
    pub etats: Vec<u8>,
    /// Feu de chaque bâtiment ([`BATIMENT_SANS_FEU`] à [`BATIMENT_BRULE`]), même longueur.
    pub feux: Vec<u8>,
}

impl DegatsTile {
    /// Taille encodée (octets) : tile, nombre, 2 bits par bâtiment et par champ.
    pub fn taille(&self) -> usize {
        8 + varint_len(self.etats.len() as u64) + 2 * self.etats.len().div_ceil(4)
    }
}

/// Écrit des valeurs de 2 bits, quatre par octet.
fn ecrire_2bits(w: &mut Writer, v: &[u8]) {
    for q in v.chunks(4) {
        w.u8(q.iter().enumerate().fold(0u8, |o, (k, e)| o | ((e & 3) << (2 * k))));
    }
}

/// Lit `k` valeurs de 2 bits ; strict : les bits au-delà de la dernière sont nuls.
fn lire_2bits(r: &mut Reader, k: usize) -> Result<Vec<u8>> {
    let mut v = Vec::with_capacity(k);
    for o in 0..k.div_ceil(4) {
        let b = r.u8()?;
        let dans = (k - 4 * o).min(4);
        if dans < 4 && b >> (2 * dans) != 0 {
            return Err(Invalid);
        }
        v.extend((0..dans).map(|j| (b >> (2 * j)) & 3));
    }
    Ok(v)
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

/// Ensemble d'entiers (cases d'une tile, numéros d'unités), en plages d'entiers consécutifs
/// [début, fin[ : croissantes, disjointes et jamais contiguës (deux plages qui se touchent
/// n'en font qu'une) ; des cases, dans [0, [`CASES_TILE`]]. Un front de feu ou une zone
/// brûlée tient en quelques plages par ligne de la tile ; les membres d'une formation, créés
/// à la suite, en une seule.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plages(pub Vec<(u32, u32)>);

impl Plages {
    /// Plages de cases données dans l'ordre croissant (doublons ignorés).
    pub fn depuis(cases: impl IntoIterator<Item = u32>) -> Plages {
        let mut v: Vec<(u32, u32)> = Vec::new();
        for c in cases {
            match v.last_mut() {
                Some((_, fin)) if c < *fin => {}
                Some((_, fin)) if c == *fin => *fin = c + 1,
                _ => v.push((c, c + 1)),
            }
        }
        Plages(v)
    }
    /// Nombre de cases.
    pub fn len(&self) -> u32 {
        self.0.iter().map(|(a, b)| b - a).sum()
    }
    /// Aucune case.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// La case `k` en fait partie.
    pub fn contient(&self, k: u32) -> bool {
        let i = self.0.partition_point(|&(_, fin)| fin <= k);
        self.0.get(i).is_some_and(|&(debut, _)| debut <= k)
    }
    /// Cases, dans l'ordre.
    pub fn cases(&self) -> impl Iterator<Item = u32> + '_ {
        self.0.iter().flat_map(|&(a, b)| a..b)
    }
    /// Taille encodée (octets).
    pub fn taille(&self) -> usize {
        let mut fin = 0;
        let mut n = varint_len(self.0.len() as u64);
        for (k, &(a, b)) in self.0.iter().enumerate() {
            n += varint_len(u64::from(if k == 0 { a } else { a - fin - 1 })) + varint_len(u64::from(b - a - 1));
            fin = b;
        }
        n
    }
}

/// État du feu d'une tile (A-06) : ce qui brûle et ce qui a brûlé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeuTile {
    /// Tile.
    pub tile: TileId,
    /// Cases en feu.
    pub en_feu: Plages,
    /// Cases brûlées (le feu y est passé, éteint).
    pub brulees: Plages,
}

impl FeuTile {
    /// Taille encodée (octets).
    pub fn taille(&self) -> usize {
        8 + self.en_feu.taille() + self.brulees.taille()
    }
}

/// Corps d'une tile (A-16) : nombre de corps des cases de 10 m qui en ont.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpsTile {
    /// Tile.
    pub tile: TileId,
    /// (case, nombre) : cases strictement croissantes (indice `j * 100 + i`), nombres d'au
    /// moins 1 ; une liste vide : la tile n'a plus de corps.
    pub cases: Vec<(u16, u16)>,
}

impl CorpsTile {
    /// Taille encodée (octets).
    pub fn taille(&self) -> usize {
        let mut n = 8 + varint_len(self.cases.len() as u64);
        let mut suivant = 0u64;
        for &(k, c) in &self.cases {
            n += varint_len(u64::from(k).saturating_sub(suivant)) + varint_len(u64::from(c).saturating_sub(1));
            suivant = u64::from(k) + 1;
        }
        n
    }
}

/// Tiles au plus dans un [`ServerMessage::Constructions`].
pub const MAX_TILES_CONSTRUCTIONS: usize = 64;
/// Octets visés par message [`ServerMessage::Constructions`] (24 ko au plus deux fois par seconde,
/// seulement quand des constructions changent près de la vue).
pub const BUDGET_CONSTRUCTIONS: usize = 24_000;
/// Rayon autour de la vue où le client reçoit les constructions (m).
pub const RAYON_CONSTRUCTIONS: f32 = 5000.0;
/// Avancement d'une construction bâtie.
pub const BATIE: u8 = 255;
/// Drapeau d'un chantier : il attend des matériaux qu'aucun dépôt à portée n'a.
pub const C_MATERIAUX: u8 = 1;
/// Drapeau d'un chantier : il attend des bâtisseurs (moins que le minimum sur place).
pub const C_BATISSEURS: u8 = 2;
/// Drapeau d'un chantier : son emprise est occupée (zombies, unités, corps), le travail attend.
pub const C_OCCUPEE: u8 = 4;
/// Drapeau d'un chantier : bloqué, il n'avance plus depuis [`ATTENTE_BLOQUE`] avec des bâtisseurs
/// à pied d'œuvre ; une alerte [`GenreAlerte::ChantierBloque`] le signale (D-04).
pub const C_BLOQUE: u8 = 8;
/// Ticks sans avancer, des bâtisseurs à pied d'œuvre, après lesquels un chantier est bloqué : 2 min.
pub const ATTENTE_BLOQUE: u32 = 120 * TICKS_PER_SECOND;
/// Éléments au plus d'une pose ([`Consigne::Construire`]) : une ligne, ou une part d'un plan.
pub const MAX_ELEMENTS_POSE: usize = 128;
/// Matériaux manquants au plus d'une tile dans un [`ServerMessage::Constructions`].
pub const MAX_MANQUES_TILE: usize = 1024;
/// Dépôts au plus dans un [`ServerMessage::Depots`].
pub const MAX_DEPOTS_VUS: usize = 64;
/// Ressources au plus d'un dépôt vu.
pub const MAX_STOCKS_DEPOT: usize = 64;

/// Une construction vue par le client, bâtie ou en chantier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConstructionVue {
    /// Numéro (celui de [`Consigne::Batir`] ne sert pas : on bâtit une zone).
    pub numero: u32,
    /// Type (indice dans les constructions du catalogue).
    pub genre: u16,
    /// Centre de l'emprise au sol, dans le repère de sa tile (m, au 1/64 m, dans [-500, 500[,
    /// comme une [`Pos`]).
    pub local: [f32; 2],
    /// Cap de son axe (longueur), en 1/256 de tour depuis l'est.
    pub cap: u8,
    /// Niveau : 0 au sol, 1 posé sur un élément du même type, etc.
    pub niveau: u8,
    /// Avancement du travail, en 1/255 ; [`BATIE`] : bâtie.
    pub avancement: u8,
    /// Drapeaux `C_*` d'un chantier (0 pour une construction bâtie).
    pub drapeaux: u8,
}

/// Ce qui manque encore à un chantier : une ressource, une quantité dans son unité de compte.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ManqueChantier {
    /// Numéro du chantier.
    pub numero: u32,
    /// Ressource (indice dans les ressources du catalogue).
    pub ressource: u16,
    /// Quantité qui manque, plus de zéro.
    pub quantite: f32,
}

/// Constructions d'une tile, numéros strictement croissants ; une liste vide : il n'y en a plus.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstructionsTile {
    /// Tile.
    pub tile: TileId,
    /// Constructions.
    pub liste: Vec<ConstructionVue>,
    /// Matériaux qui manquent aux chantiers de la liste, (numéro, ressource) strictement croissants.
    pub manques: Vec<ManqueChantier>,
}

impl ConstructionsTile {
    /// Taille encodée (octets), au plus.
    pub fn taille(&self) -> usize {
        8 + 6 + self.liste.len() * 15 + self.manques.len() * 11
    }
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
    /// Dépôt d'une mairie (LOCATIONS.md) : utilisable une fois la mairie reprise.
    pub mairie: bool,
    /// Soute d'aviation de ce navire (son numéro) : elle ne sert que ce qui est sur son pont.
    pub navire: Option<u32>,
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
}

impl GenreAction {
    /// Toutes, dans l'ordre de leur code.
    pub const TOUTES: [GenreAction; 10] = [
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

/// Genre et avancement d'une action.
fn action(r: &mut Reader) -> Result<(GenreAction, u8)> {
    let genre = *GenreAction::TOUTES.get(usize::from(r.u8()?)).ok_or(Invalid)?;
    let part = r.u8()?;
    if part > 100 { Err(Invalid) } else { Ok((genre, part)) }
}

/// Lots au plus d'une [`CargaisonVue`].
pub const MAX_LOTS: usize = 64;
/// Alertes au plus dans un [`ServerMessage::Alertes`].
pub const MAX_ALERTES: usize = 256;

/// Cargaison d'un véhicule suivi : ses lots, en vrac sur son plateau ou dans sa citerne.
#[derive(Debug, Clone, PartialEq)]
pub struct CargaisonVue {
    /// Numéro du véhicule.
    pub numero: u32,
    /// (ressource, quantité dans son unité de compte), ressources strictement croissantes
    /// (indices dans les ressources du catalogue) ; vide : il ne porte rien.
    pub lots: Vec<(u16, f32)>,
}

/// Passagers au plus d'un [`PassagersVue`] (un aéronef en compte 255 au plus).
pub const MAX_PASSAGERS_VUS: usize = 255;

/// Passagers d'un véhicule ou d'un aéronef suivi : ils ne sont pas dans la liste des unités.
#[derive(Debug, Clone, PartialEq)]
pub struct PassagersVue {
    /// Numéro du véhicule ou de l'aéronef.
    pub numero: u32,
    /// Unités à bord, numéros strictement croissants, [`MAX_PASSAGERS_VUS`] au plus ; vide :
    /// personne à bord.
    pub unites: Vec<PassagerVue>,
}

/// Une unité à bord d'un véhicule ou d'un aéronef.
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
}

impl GenreAlerte {
    /// Tous les genres, dans l'ordre de leur code.
    pub const TOUS: [GenreAlerte; 11] = [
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
    ];
}

/// Une alerte commune : la même pour tous les joueurs (D-04).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlerteVue {
    /// Unité concernée (le chantier, pour [`GenreAlerte::ChantierBloque`] : même suite de numéros).
    pub unite: u32,
    /// Genre.
    pub genre: GenreAlerte,
    /// Position de l'unité quand l'alerte est apparue.
    pub pos: Pos,
    /// Tick où elle est apparue.
    pub depuis: u64,
}

/// Totaux de la partie, au bandeau (D-04), les mêmes pour tous les joueurs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Bilan {
    /// Zombies éliminés depuis le début (tirs, souffle, feu).
    pub elimines: u64,
    /// Corps de zombies brûlés dans un incinérateur.
    pub incineres: u64,
    /// Zombies encore en vie dans la partie.
    pub restants: u64,
}

/// État d'une commune dans la vue contrôle (C-02, A-19) : sa couleur s'en déduit
/// (rouge : zombies ; sinon jaune : cadavres ; sinon vert si la mairie est reprise).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EtatCommune {
    /// Code numérique de la commune ([`commune_code`](crate::tile::codes::commune_code)).
    pub code: u32,
    /// Zombies en vie sur sa surface.
    pub zombies: u32,
    /// Cadavres restants sur sa surface (au sol et en tas).
    pub corps: u32,
    /// Sa mairie est reprise.
    pub mairie: bool,
    /// Un incinérateur y est posé, en chantier ou bâti : on n'en pose pas un second (A-16).
    pub incinerateur: bool,
}

/// Communes au plus dans un [`ServerMessage::Controle`] : environ 7 octets chacune.
pub const MAX_COMMUNES_CONTROLE: usize = 4096;

/// Unités, aéronefs et navires au plus dans un [`ServerMessage::Positions`] : environ 6 octets
/// chacun, soit 100 ko toutes les 2 s au plus ; au-delà de quelques milliers
/// d'unités, n'envoyer que ce qui a bougé (H-05).
pub const MAX_POSITIONS: usize = 16_384;
/// Cases d'une [`PositionVue`] par côté de tile : 256 cases de 3,9 m.
pub const CASES_POSITION: usize = 256;

/// Ce qu'est une [`PositionVue`] : son `genre` est un indice dans la liste du catalogue
/// de cette sorte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sorte {
    /// Une unité (soldat ou véhicule terrestre).
    Unite = 0,
    /// Un aéronef.
    Aeronef = 1,
    /// Un navire.
    Navire = 2,
}

/// Une unité, un aéronef ou un navire, où qu'il soit : de quoi le montrer sur la carte
/// et le globe (C-02), à la case de 3,9 m près.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionVue {
    /// Numéro (même suite que les unités, les aéronefs et les navires).
    pub numero: u32,
    /// Type : indice dans les unités, les aéronefs ou les navires du catalogue, selon `sorte`.
    pub genre: u16,
    /// Unité, aéronef ou navire.
    pub sorte: Sorte,
    /// Tile.
    pub tile: TileId,
    /// Case dans la tile, sur chaque axe (de -500 m à +500 m).
    pub case: [u8; 2],
}

impl PositionVue {
    /// Position `pos` ramenée à sa case.
    pub fn new(numero: u32, genre: u16, sorte: Sorte, pos: Pos) -> PositionVue {
        let p = pos.normalized();
        let n = CASES_POSITION as f32;
        let case = |x: f32| ((x + 500.0) / 1000.0 * n).floor().clamp(0.0, n - 1.0) as u8;
        PositionVue { numero, genre, sorte, tile: p.tile, case: [case(p.local[0]), case(p.local[1])] }
    }

    /// Centre de sa case.
    pub fn pos(&self) -> Pos {
        let cote = 1000.0 / CASES_POSITION as f32;
        let x = |c: u8| (f32::from(c) + 0.5) * cote - 500.0;
        Pos { tile: self.tile, local: [x(self.case[0]), x(self.case[1])] }
    }
}

/// Où décharger, dans un [`Consigne::Charger`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Destination {
    /// Dans un dépôt (son numéro).
    Depot(u32),
    /// Au sol en ce point : un dépôt au sol y naît, commun à tous, et disparaît une fois vide.
    Point(Pos),
    /// Auprès d'une unité (son numéro) : le véhicule s'arrête près d'elle et la ravitaille,
    /// en dépôt mobile, elle et celles qui l'entourent.
    Unite(u32),
}

/// Unités suivies au plus dans un [`ClientMessage::Suivre`].
pub const MAX_SUIVIES: usize = 32;
/// Points au plus d'un [`ItineraireVue`] : au-delà, le serveur simplifie davantage.
pub const MAX_POINTS_ITINERAIRE: usize = 2048;
/// Écart au plus entre deux points d'un itinéraire, sur chaque axe (dm) : 100 km.
pub const MAX_ECART_ITINERAIRE: i64 = 1_000_000;
/// Octets visés par message [`ServerMessage::Itineraires`] ; le reste part avec l'état suivant.
pub const BUDGET_ITINERAIRES: usize = 16_000;

/// Où en est l'itinéraire d'une unité suivie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EtatItineraire {
    /// Pas de but : elle tient sa position.
    Aucun = 0,
    /// But reçu, itinéraire en calcul.
    Calcul = 1,
    /// Itinéraire prêt : ses points.
    Pret = 2,
    /// Aucun chemin vers ce but : elle attend un autre ordre.
    Echec = 3,
}

/// Un point d'un itinéraire, au 1/10 m.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointItineraire {
    /// Point, sur la grille du décimètre ([`au_decimetre`]).
    pub pos: Pos,
    /// Vitesse sur le segment qui mène à ce point (depuis la position de l'unité pour le
    /// premier), en 1/4 m/s.
    pub vitesse: u8,
}

impl PointItineraire {
    /// Point `pos` ramené au décimètre, vitesse en m/s ramenée au 1/4 m/s (63,75 m/s au plus).
    pub fn new(pos: Pos, vitesse: f32) -> PointItineraire {
        let v = if vitesse.is_finite() { (vitesse * 4.0).round().clamp(0.0, 255.0) as u8 } else { 0 };
        PointItineraire { pos: au_decimetre(pos), vitesse: v }
    }
    /// Vitesse (m/s).
    pub fn vitesse_ms(&self) -> f32 {
        f32::from(self.vitesse) / 4.0
    }
}

/// Itinéraire d'une unité suivie ([`ClientMessage::Suivre`]) : ses pas restants, le
/// prochain en tête, le point d'arrivée en dernier.
#[derive(Debug, Clone, PartialEq)]
pub struct ItineraireVue {
    /// Numéro de l'unité.
    pub numero: u32,
    /// État.
    pub etat: EtatItineraire,
    /// Points, de 1 à [`MAX_POINTS_ITINERAIRE`] si [`EtatItineraire::Pret`], aucun sinon.
    pub points: Vec<PointItineraire>,
}

/// Coordonnées au décimètre de `p` dans le quadrillage de sa zone.
fn decimetres(p: Pos) -> [i64; 2] {
    let p = p.normalized();
    let q = |t: i32, l: f32| i64::from(t) * 10_000 + (l * 10.0).round() as i64;
    [q(p.tile.ix, p.local[0]), q(p.tile.iy, p.local[1])]
}

/// Position aux coordonnées au décimètre `d` ; `None` hors des tiles.
fn depuis_decimetres(d: [i64; 2]) -> Option<Pos> {
    let axe = |x: i64| -> Option<(i32, f32)> {
        let t = (x.checked_add(5_000)?).div_euclid(10_000);
        Some((i32::try_from(t).ok()?, (x - t * 10_000) as f32 / 10.0))
    };
    let ((ix, x), (iy, y)) = (axe(d[0])?, axe(d[1])?);
    Some(Pos { tile: TileId { ix, iy }, local: [x, y] })
}

/// `p` ramenée sur la grille du décimètre (celle des [`PointItineraire`]).
pub fn au_decimetre(p: Pos) -> Pos {
    depuis_decimetres(decimetres(p)).unwrap_or(p)
}

/// Forme d'un circuit de patrouille.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forme {
    /// Un cercle autour du centre.
    Cercle,
    /// Un huit : deux boucles de même rayon, de part et d'autre du centre, le long de l'axe.
    Huit,
}

/// Rayon d'un circuit de patrouille (m) : bornes.
pub const RAYON_PATROUILLE: std::ops::RangeInclusive<u16> = 200..=20_000;

/// Circuit de patrouille d'un aéronef. Le paramètre d'un point va de 0 à 1 sur le
/// circuit, à vitesse constante ; il part du centre pour un huit, de l'est du cercle
/// sinon, dans le sens trigonométrique.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patrouille {
    /// Centre du circuit (le croisement, pour un huit).
    pub centre: Pos,
    /// Rayon du cercle, ou de chaque boucle du huit (m), dans [`RAYON_PATROUILLE`].
    pub rayon: u16,
    /// Axe du huit, en 1/256 de tour depuis l'est (toujours 0 pour un cercle).
    pub axe: u8,
    /// Cercle ou huit.
    pub forme: Forme,
}

impl Patrouille {
    /// Longueur du circuit (m).
    pub fn longueur(&self) -> f32 {
        let tour = std::f32::consts::TAU * f32::from(self.rayon);
        match self.forme {
            Forme::Cercle => tour,
            Forme::Huit => 2.0 * tour,
        }
    }

    /// Point du circuit au paramètre `s` (ramené dans [0, 1[).
    pub fn point(&self, s: f32) -> Pos {
        let s = s.rem_euclid(1.0);
        let r = f32::from(self.rayon);
        let tau = std::f32::consts::TAU;
        match self.forme {
            Forme::Cercle => {
                let a = tau * s;
                self.centre.offset([r * a.cos(), r * a.sin()])
            }
            Forme::Huit => {
                let axe = f32::from(self.axe) / 256.0 * tau;
                let (ux, uy) = (axe.cos(), axe.sin());
                // Repère du huit : x le long de l'axe, y à sa gauche.
                let (x, y) = if s < 0.5 {
                    // Boucle de devant, centre en +r, partie du croisement (angle π), sens direct.
                    let a = std::f32::consts::PI + tau * 2.0 * s;
                    (r + r * a.cos(), r * a.sin())
                } else {
                    // Boucle de derrière, centre en −r, partie du croisement (angle 0), sens indirect.
                    let a = -tau * 2.0 * (s - 0.5);
                    (-r + r * a.cos(), r * a.sin())
                };
                self.centre.offset([x * ux - y * uy, x * uy + y * ux])
            }
        }
    }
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
    /// But de son ordre, si elle en a un.
    pub but: Option<Pos>,
    /// Carburant et passagers, si c'est un véhicule.
    pub vehicule: Option<EtatVehicule>,
    /// Munitions de chaque arme de son type (dans l'ordre du catalogue), en 1/255 de
    /// sa dotation ; `None` au-delà de ses armes.
    pub munitions: [Option<u8>; ARMES_VUES],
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

/// État de santé d'une personne vu par le client (A-17, A-18) : jauges en 1/255.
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

/// Unités au plus dans un [`ClientMessage::Ordre`].
pub const MAX_UNITES_ORDRE: usize = 256;

/// Échelon d'une formation (D-01), du plus petit au plus grand. La brigade et au-dessus ne
/// sont pas commandables : l'organigramme du jeu s'arrête au régiment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Echelon {
    /// Équipe (une demi-groupe : binôme, équipe de pièce).
    Equipe = 0,
    /// Groupe (groupe de combat, équipage d'un char isolé).
    Groupe = 1,
    /// Section (ou peloton).
    Section = 2,
    /// Compagnie (ou escadron, batterie).
    Compagnie = 3,
    /// Régiment.
    Regiment = 4,
}

impl Echelon {
    /// Tous les échelons, du plus petit au plus grand.
    pub const TOUS: [Echelon; 5] =
        [Echelon::Equipe, Echelon::Groupe, Echelon::Section, Echelon::Compagnie, Echelon::Regiment];

    /// Échelon d'un octet de l'encodage (`echelon as u8`).
    pub fn depuis(o: u8) -> Option<Echelon> {
        Echelon::TOUS.get(usize::from(o)).copied()
    }
}

/// Formations au plus dans un [`ServerMessage::Organigramme`].
pub const MAX_FORMATIONS_VUES: usize = 1024;
/// Plages de membres directs d'une [`FormationVue`] au plus.
pub const MAX_PLAGES_MEMBRES: usize = 256;

/// Une formation (D-01) vue par le client : sa place dans l'organigramme, ses membres directs
/// et sa consigne. Ses subordonnées sont les formations dont elle est le `parent`.
#[derive(Debug, Clone, PartialEq)]
pub struct FormationVue {
    /// Numéro (une suite à part de celle des unités).
    pub numero: u32,
    /// Modèle (indice dans les formations du catalogue) ; `None` : groupe ad hoc (posé tel
    /// quel par le scénario, ou formé en détachant des unités).
    pub modele: Option<u16>,
    /// Échelon.
    pub echelon: Echelon,
    /// Formation supérieure ; `None` : au sommet (un régiment, une formation détachée).
    pub parent: Option<u32>,
    /// Rang parmi ses sœurs numérotées du même échelon, fixé à sa création (2 : « 2e
    /// section ») ; 0 : sans numéro (nommée par son modèle).
    pub ordinal: u8,
    /// Régiment (indice dans les régiments du catalogue).
    pub regiment: Option<u16>,
    /// Membres directs (numéros d'unités), [`MAX_PLAGES_MEMBRES`] plages au plus.
    pub membres: Plages,
    /// Genre de sa consigne ([`Consigne::genre`]).
    pub consigne: u8,
    /// But de sa consigne, si elle en a un.
    pub but: Option<Pos>,
    /// Sa consigne lui a été donnée à elle (par un joueur) : son chef ne la remplace pas.
    pub propre: bool,
    /// Dissoute (plus aucune unité) : le client l'oublie. Sans membres, consigne `Tenir`.
    pub dissoute: bool,
    /// Navire à bord duquel elle a encore des unités, subordonnées comprises (celui de la
    /// première qui n'a pas débarqué, dans l'ordre de l'organigramme).
    pub navire: Option<u32>,
}

/// Un élément à poser en chantier ([`Consigne::Construire`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementPose {
    /// Type (indice dans les constructions du catalogue).
    pub construction: u16,
    /// Centre de l'emprise au sol.
    pub pos: Pos,
    /// Cap de son axe, en 1/256 de tour depuis l'est.
    pub cap: u8,
    /// Niveau : 0 au sol, 1 sur un élément du même type, etc.
    pub niveau: u8,
}

/// Pourquoi le serveur refuse un élément d'une pose ([`ServerMessage::AccusePose`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RefusChantier {
    /// Type inconnu, ou niveau au-delà de ceux du type.
    Inconnu = 0,
    /// Terrain : eau, bâtiment, hors des terres où l'on marche, hors des tiles actives.
    Terrain = 1,
    /// Emprise prise par une autre construction du même niveau.
    Occupee = 2,
    /// Empilé sans l'élément du dessous (même type, même cap, même centre, un niveau plus bas).
    Dessous = 3,
    /// Emplacement d'avion sans piste en dur à portée.
    Piste = 4,
    /// Incinérateur dans une commune qui en a déjà un.
    Incinerateur = 5,
}

impl RefusChantier {
    /// Tous les refus, dans l'ordre de leur code.
    pub const TOUS: [RefusChantier; 6] = [
        RefusChantier::Inconnu,
        RefusChantier::Terrain,
        RefusChantier::Occupee,
        RefusChantier::Dessous,
        RefusChantier::Piste,
        RefusChantier::Incinerateur,
    ];
}

/// Ce qu'un ordre demande (D-02) : l'état désiré des unités.
#[derive(Debug, Clone, PartialEq)]
pub enum Consigne {
    /// Tenir sa position et se défendre.
    Tenir,
    /// Rejoindre un point et y rester ; plusieurs unités s'y placent en formation.
    /// Un aéronef y vole et se pose sur la case libre la plus proche. Un navire y va
    /// en ligne droite et s'arrête où la mer devient trop peu profonde ; une embarcation
    /// envoyée sur la grève s'y échoue.
    Rejoindre {
        /// Point à rejoindre.
        but: Pos,
    },
    /// Monter à bord d'un aéronef posé ou d'un véhicule terrestre (son numéro) ; les véhicules
    /// l'ignorent. Un hélicoptère va se poser sur le pont d'envol de ce **navire**, sur un spot
    /// libre, l'y suit et s'y ravitaille ; il ignore le reste.
    Embarquer {
        /// Numéro de l'aéronef, du véhicule ou du navire.
        vehicule: u32,
    },
    /// Un aéronef posé, ou un véhicule, fait descendre tous ses passagers autour de lui ;
    /// donné à un passager, il descend seul (le véhicule à l'arrêt, l'aéronef posé). Une embarcation échouée débarque ses unités devant elle, sur les cases découvertes
    /// seulement ; un navire à radier met ses embarcations à l'eau derrière lui.
    Debarquer,
    /// Entrer dans un bâtiment par sa porte, et y rester (B-02) : les unités à pied seulement,
    /// jusqu'à sa capacité ; les autres attendent devant. Un autre ordre que `Tenir` les en fait
    /// sortir.
    Entrer {
        /// Tile qui possède le bâtiment.
        tile: TileId,
        /// Identifiant du bâtiment (BD TOPO, celui de la tile).
        batiment: u64,
    },
    /// Un aéronef patrouille ce circuit à sa hauteur de croisière, jusqu'à sa réserve de
    /// carburant ; plusieurs aéronefs s'y espacent. Un navire le parcourt sans fin, là où
    /// la mer le porte. Les unités au sol l'ignorent.
    Patrouiller(Patrouille),
    /// Axe de frappe (D-02, ordonné par le joueur) : un aéronef qui emporte des bombes
    /// vole le long de la droite de `de` à `a` et les y largue toutes, réparties
    /// régulièrement, puis rentre se poser d'où il est parti. Les autres l'ignorent.
    Frapper {
        /// Premier point visé.
        de: Pos,
        /// Dernier point visé (le même que `de` : toutes les bombes sur un point).
        a: Pos,
    },
    /// Poser des chantiers (CONSTRUCTIONS.md) : un élément, une ligne d'un glisser ou une part
    /// d'un plan, de 1 à [`MAX_ELEMENTS_POSE`] éléments, posés dans l'ordre (un élément empilé
    /// après celui du dessous). Le serveur juge chaque élément seul et répond à l'auteur de
    /// l'ordre par un [`ServerMessage::AccusePose`] de même `jeton`. Les unités qui savent
    /// bâtir l'un d'eux (le catalogue le dit) vont **bâtir** la zone ([`Consigne::Batir`]), les
    /// autres l'ignorent. Le seul ordre qu'on peut donner sans unité.
    Construire {
        /// Éléments.
        elements: Vec<ElementPose>,
        /// Choisi par le client, rendu dans l'accusé.
        jeton: u16,
    },
    /// Bâtir les chantiers ouverts autour de `zone`, le plus proche d'abord, et ceux qu'on y
    /// posera ensuite. Seules les unités qui savent bâtir y vont.
    Batir {
        /// Centre de la zone.
        zone: Pos,
    },
    /// Ordre d'un véhicule qui a du fret (D-03) : aller au dépôt `depot`, y charger
    /// `quantite` de la ressource `ressource` (0 : autant qu'il en tient), la porter à
    /// `vers` et l'y décharger, puis tenir sur place ; en **navette** (ordre permanent),
    /// recommencer sans fin, en attendant au dépôt qu'il y en ait. Les autres l'ignorent.
    Charger {
        /// Dépôt où charger (son numéro).
        depot: u32,
        /// Ressource (indice dans les ressources du catalogue).
        ressource: u16,
        /// Quantité dans son unité de compte ; 0 : le plein.
        quantite: f32,
        /// Où décharger.
        vers: Destination,
        /// Navette : recommencer sans fin.
        navette: bool,
    },
    /// Ordre permanent d'un véhicule qui a du fret (D-03) : **tenir ravitaillé** le groupe de
    /// l'unité `unite` depuis le dépôt `depot`. Il charge au dépôt les munitions des armes et
    /// le carburant des véhicules du groupe, le suit à distance, s'arrête près de lui quand il
    /// en a besoin (dépôt mobile) et retourne au dépôt une fois vide. Les autres l'ignorent.
    Ravitailler {
        /// Une unité du groupe à tenir ravitaillé.
        unite: u32,
        /// Dépôt où charger.
        depot: u32,
    },
    /// Mission de feu sur zone (D-02, ordonnée par le joueur) : les unités qui ont une arme à
    /// tir indirect (artillerie) se mettent en batterie là où elles sont et tirent `coups`
    /// coups chacune, répartis au hasard dans le disque de centre `centre` et de rayon
    /// `rayon`, puis tiennent. Une unité dont la portée ne couvre pas le centre l'ignore,
    /// comme les autres.
    MissionDeFeu {
        /// Centre de la zone.
        centre: Pos,
        /// Rayon de la zone (m), au plus [`RAYON_MISSION_MAX`].
        rayon: u16,
        /// Coups par pièce, au moins 1.
        coups: u16,
    },
    /// Largage de fret (D-05) : un aéronef qui en est capable vole le long de la droite de
    /// `de` à `a` à sa hauteur de largage et y largue toute sa cargaison en plateformes sous
    /// voile, réparties régulièrement, puis rentre se poser d'où il est parti. Les autres
    /// l'ignorent.
    Larguer {
        /// Début de l'axe.
        de: Pos,
        /// Fin de l'axe.
        a: Pos,
    },
    /// Décontaminer la zone autour de `zone` (A-16) : les fantassins y ramassent les corps et
    /// les rassemblent en un tas au centre (un dépôt au sol de corps), à charger ensuite. Les
    /// véhicules l'ignorent.
    Decontaminer {
        /// Centre de la zone.
        zone: Pos,
    },
    /// Ordre permanent d'un véhicule qui a du fret (D-03, 2026-12-13) : **approvisionner les
    /// chantiers** autour de `zone` (même rayon que [`Consigne::Batir`]). Il charge ce qui leur
    /// manque au dépôt le plus proche qui l'a, le décharge dans la zone (où les chantiers puisent),
    /// et recommence ; il s'arrête quand plus aucun chantier de la zone n'attend de matériaux.
    /// Les autres l'ignorent.
    Approvisionner {
        /// Centre de la zone.
        zone: Pos,
    },
    /// Affectation à un incinérateur (A-16) : les personnes sanitaires (le catalogue le dit)
    /// vont seules chercher les corps de sa commune, le plus proche d'abord, et les y portent ;
    /// un véhicule qui a du fret y devient leur camion : il s'arrête près des corps, elles le
    /// chargent au maximum, il les ramène à l'incinérateur. Les autres l'ignorent.
    Incinerer {
        /// Numéro de l'incinérateur (une construction).
        site: u32,
    },
    /// Détacher (D-01) : les unités quittent leur formation et forment ensemble un groupe ad
    /// hoc, sans formation supérieure ; elles gardent leur ordre en cours. Donné à une
    /// formation, elle quitte sa formation supérieure.
    Detacher,
    /// Rattacher à la formation `formation` (D-01) : les unités en deviennent membres directs,
    /// après les siens ; une formation, d'un échelon plus petit, en devient la dernière
    /// subordonnée. Ils prennent sa consigne en cours.
    Rattacher {
        /// Numéro de la formation.
        formation: u32,
    },
    /// Ordre permanent d'un engin de débarquement : **navette** entre le navire `navire` et la
    /// grève `plage` (G-06). Bord à bord, il y charge des formations entières, dans l'ordre de
    /// l'organigramme, puis, quand plus aucune unité n'y est, ses stocks ; il s'échoue devant
    /// `plage`, les débarque et revient, jusqu'à avoir vidé le navire. Déjà chargé, il commence
    /// par la grève. Donné au navire `navire` lui-même, il met à l'eau les engins qu'il porte, et
    /// chacun reçoit cette navette. Les autres l'ignorent.
    Transborder {
        /// Numéro du navire à vider.
        navire: u32,
        /// Point de débarquement.
        plage: Pos,
    },
    /// Ordre permanent d'un avion qui largue du fret (D-05) : **navette de largage**. Il se pose
    /// au dépôt `depot`, y charge des plateformes pleines, une ressource chacune et chacune son
    /// tour, les largue le long de l'axe de `de` à `a`, rentre et recommence, jusqu'à ce que le
    /// dépôt n'ait plus rien de demandé ou qu'un autre ordre arrive. Déjà chargé, il commence
    /// par larguer. Les autres l'ignorent.
    NavetteLargage {
        /// Dépôt où charger (son numéro).
        depot: u32,
        /// Ressources à livrer (indices dans celles du catalogue), strictement croissantes,
        /// [`MAX_LOTS`] au plus ; vide : tout le dépôt.
        ressources: Vec<u16>,
        /// Début de l'axe.
        de: Pos,
        /// Fin de l'axe.
        a: Pos,
    },
    /// Changer d'armement (D-02) : un aéronef posé prend le chargement `chargement` de son
    /// type ; il rend au dépôt à portée (ou à la soute du navire qui le porte) les bombes d'un
    /// autre et en demande de celui-ci, une à la fois, comme pour se réarmer. En vol, il le
    /// prendra à son prochain poser. Une arme nucléaire ne se décharge pas : on la tire. Les
    /// autres l'ignorent.
    Armer {
        /// Indice dans les chargements de son type.
        chargement: u8,
    },
}

impl Consigne {
    /// Genre de la consigne : l'octet `CONSIGNE_*` qui l'ouvre dans l'encodage.
    pub fn genre(&self) -> u8 {
        match self {
            Consigne::Tenir => CONSIGNE_TENIR,
            Consigne::Rejoindre { .. } => CONSIGNE_REJOINDRE,
            Consigne::Embarquer { .. } => CONSIGNE_EMBARQUER,
            Consigne::Debarquer => CONSIGNE_DEBARQUER,
            Consigne::Entrer { .. } => CONSIGNE_ENTRER,
            Consigne::Patrouiller(_) => CONSIGNE_PATROUILLER,
            Consigne::Frapper { .. } => CONSIGNE_FRAPPER,
            Consigne::Construire { .. } => CONSIGNE_CONSTRUIRE,
            Consigne::Batir { .. } => CONSIGNE_BATIR,
            Consigne::Charger { navette: false, .. } => CONSIGNE_CHARGER,
            Consigne::Charger { navette: true, .. } => CONSIGNE_NAVETTE,
            Consigne::Ravitailler { .. } => CONSIGNE_RAVITAILLER,
            Consigne::MissionDeFeu { .. } => CONSIGNE_MISSION_DE_FEU,
            Consigne::Larguer { .. } => CONSIGNE_LARGUER,
            Consigne::Decontaminer { .. } => CONSIGNE_DECONTAMINER,
            Consigne::Approvisionner { .. } => CONSIGNE_APPROVISIONNER,
            Consigne::Incinerer { .. } => CONSIGNE_INCINERER,
            Consigne::Detacher => CONSIGNE_DETACHER,
            Consigne::Rattacher { .. } => CONSIGNE_RATTACHER,
            Consigne::Transborder { .. } => CONSIGNE_TRANSBORDER,
            Consigne::NavetteLargage { .. } => CONSIGNE_NAVETTE_LARGAGE,
            Consigne::Armer { .. } => CONSIGNE_ARMER,
        }
    }

    /// But de la consigne, s'il y a un point où aller.
    pub fn but(&self) -> Option<Pos> {
        match self {
            Consigne::Rejoindre { but } => Some(*but),
            Consigne::Batir { zone } | Consigne::Decontaminer { zone } | Consigne::Approvisionner { zone } => {
                Some(*zone)
            }
            Consigne::Patrouiller(p) => Some(p.centre),
            Consigne::MissionDeFeu { centre, .. } => Some(*centre),
            Consigne::Transborder { plage, .. } => Some(*plage),
            _ => None,
        }
    }
}

/// Météo en un point (A-11), quantifiée : 8 octets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeteoLocale {
    /// Vent à 10 m, vers l'est et vers le nord géographiques, en 1/2 m/s :
    /// le sens où va l'air (un vent d'ouest a une composante est positive).
    pub vent: [i8; 2],
    /// Rafales, en 1/2 m/s.
    pub rafales: u8,
    /// Température à 2 m (°C).
    pub temperature: i8,
    /// Humidité relative à 2 m (%), de 0 à 100.
    pub humidite: u8,
    /// Nébulosité totale (%), de 0 à 100.
    pub nuages: u8,
    /// Pluie, en 1/10 mm/h.
    pub pluie: u8,
    /// Neige, en 1/10 mm/h d'eau.
    pub neige: u8,
}

impl MeteoLocale {
    /// Météo calme, sans données (partie sans météo réelle, A-11) : ciel peu nuageux, vent faible.
    pub const CALME: MeteoLocale =
        MeteoLocale { vent: [2, 1], rafales: 4, temperature: 14, humidite: 70, nuages: 20, pluie: 0, neige: 0 };

    /// Vent (m/s), vers l'est et vers le nord.
    pub fn vent_ms(&self) -> [f32; 2] {
        [f32::from(self.vent[0]) / 2.0, f32::from(self.vent[1]) / 2.0]
    }
    /// Rafales (m/s).
    pub fn rafales_ms(&self) -> f32 {
        f32::from(self.rafales) / 2.0
    }
    /// Pluie (mm/h).
    pub fn pluie_mmh(&self) -> f32 {
        f32::from(self.pluie) / 10.0
    }
    /// Neige (mm/h d'eau).
    pub fn neige_mmh(&self) -> f32 {
        f32::from(self.neige) / 10.0
    }
    /// Visibilité estimée (m), de 200 m à 30 km : brume et brouillard par
    /// l'humidité, puis pluie et neige. Le modèle ne la donne pas : le serveur
    /// (vue des humains et des zombies) et le client (brouillard) l'estiment de
    /// la même façon.
    pub fn visibilite(&self) -> f32 {
        let h = f32::from(self.humidite.min(100));
        // Brume à partir de 90 %, brouillard vers 100 % (200 m).
        let brume = if h < 90.0 { 30_000.0 } else { 30_000.0 * (200.0f32 / 30_000.0).powf((h - 90.0) / 10.0) };
        let pluie = 30_000.0 / (1.0 + 0.5 * self.pluie_mmh());
        let neige = 30_000.0 / (1.0 + 4.0 * self.neige_mmh());
        brume.min(pluie).min(neige).clamp(200.0, 30_000.0)
    }
}

/// Population de départ des tiles, que le client calcule lui-même depuis
/// l'index national (A-10 : zombies dans les zones peuplées seulement).
#[derive(Debug, Clone, PartialEq)]
pub struct Depart {
    /// Publication de tiles du serveur (identifiant hexadécimal, 64 caractères
    /// au plus) : le client doit lire son index.
    pub publication: String,
    /// Zombies par habitant, positif ou nul.
    pub densite: f32,
    /// Zones peuplées : bit `z` pour la zone `z` de [`ZONES`](crate::geo::ZONES).
    pub zones: u8,
    /// Tiles sans zombie au départ (FOB Ouessant), triées, sans doublon.
    pub sans_zombie: Vec<TileId>,
}

impl Depart {
    /// Zombies au départ de la tile `tile`, qui a `habitants` habitants ; le
    /// serveur et le client font le même calcul.
    pub fn zombies(&self, tile: TileId, habitants: u32) -> u32 {
        let zone = tile.zone();
        if zone >= 8 || self.zones & (1 << zone) == 0 || self.sans_zombie.binary_search(&tile).is_ok() {
            return 0;
        }
        (habitants as f32 * self.densite).round() as u32
    }
}

/// Niveau de densité d'un compte : 8 niveaux par doublement, 0 pour aucun (P-26).
pub fn niveau(n: u32) -> u8 {
    if n == 0 { 0 } else { ((1.0 + n as f32).log2() * 8.0).round().clamp(1.0, 255.0) as u8 }
}

/// Compte approché d'un niveau.
pub fn de_niveau(v: u8) -> f32 {
    if v == 0 { 0.0 } else { (f32::from(v) / 8.0).exp2() - 1.0 }
}

/// Densité d'une tile : niveau de chaque case de 50 m, indice `j * 20 + i`, j = 0 au sud.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DensiteTile {
    /// Tile.
    pub tile: TileId,
    /// [`CASES_DENSITE`]² niveaux.
    pub niveaux: Vec<u8>,
}

/// Mode d'encodage d'une tile de densité : creux (cases non vides seulement).
const MODE_CREUX: u8 = 0;
/// Mode plein : les 400 niveaux, un octet chacun.
const MODE_PLEIN: u8 = 1;

impl DensiteTile {
    /// Octets de l'encodage creux : nombre de cases non vides, puis (écart, niveau) par case.
    fn taille_creuse(&self) -> usize {
        let mut n = 0;
        let mut octets = 0;
        let mut suivante = 0;
        for (k, v) in self.niveaux.iter().enumerate() {
            if *v != 0 {
                n += 1;
                octets += varint_len((k - suivante) as u64) + 1;
                suivante = k + 1;
            }
        }
        varint_len(n) + octets
    }

    /// L'encodage plein est le plus court (en ville) ; à égalité, le creux.
    pub fn plein(&self) -> bool {
        self.taille_creuse() > CASES_DENSITE * CASES_DENSITE
    }

    /// Taille encodée exacte (octets) : tile, mode, puis le plus court des deux encodages.
    pub fn taille(&self) -> usize {
        8 + 1 + if self.plein() { CASES_DENSITE * CASES_DENSITE } else { self.taille_creuse() }
    }
}

fn varint_len(mut v: u64) -> usize {
    let mut n = 1;
    while v >= 0x80 {
        v >>= 7;
        n += 1;
    }
    n
}

/// Cap en 1/256 de tour.
pub fn cap_octet(radians: f32) -> u8 {
    let tour = radians.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
    (tour * 256.0).round() as u32 as u8
}

/// État d'un zombie dans [`vitesse_etat`] : il erre.
pub const ETAT_ERRANCE: u8 = 0;
/// État d'un zombie dans [`vitesse_etat`] : il chasse.
pub const ETAT_CHASSE: u8 = 1;

/// Vitesse (1/10 m/s sur 6 bits, 6,3 m/s au plus) et état (2 bits) dans un octet.
pub fn vitesse_etat(vitesse: f32, etat: u8) -> u8 {
    (((vitesse * 10.0).round().clamp(0.0, 63.0) as u8) << 2) | (etat & 3)
}

/// Estime d'un zombie (navigation à l'estime) : le serveur et le client
/// calculent la même position à partir de la dernière connue, du cap et de la
/// vitesse ; le serveur n'envoie que ce qui s'en écarte trop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estime {
    /// Position au tick `tick`.
    pub pos: Pos,
    /// Tick de cette position.
    pub tick: u64,
    /// Cap, en 1/256 de tour.
    pub cap: u8,
    /// Vitesse et état ([`vitesse_etat`]).
    pub ve: u8,
}

impl Estime {
    /// Vitesse (m/s).
    pub fn vitesse(&self) -> f32 {
        f32::from(self.ve >> 2) / 10.0
    }
    /// État : [`ETAT_ERRANCE`] ou [`ETAT_CHASSE`].
    pub fn etat(&self) -> u8 {
        self.ve & 3
    }
    /// Position estimée `dt` ticks après la sienne (bornée à [`ESTIME_MAX`]).
    pub fn apres(&self, dt: f32) -> Pos {
        let dt = dt.clamp(0.0, ESTIME_MAX) / TICKS_PER_SECOND as f32;
        let a = f32::from(self.cap) / 256.0 * std::f32::consts::TAU;
        let d = self.vitesse() * dt;
        self.pos.offset([a.cos() * d, a.sin() * d])
    }
    /// Position estimée au tick `tick`.
    pub fn a(&self, tick: u64) -> Pos {
        self.apres(tick.saturating_sub(self.tick) as f32)
    }
}

/// Nouveau zombie suivi (ou recalé de loin) : numéro court, position au 1/10 m
/// depuis le centre de la tile d'ancrage, cap, vitesse et état.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pose {
    /// Numéro court, propre au client.
    pub n: u16,
    /// Écart au centre de la tile d'ancrage (dm).
    pub d: [i16; 2],
    /// Cap.
    pub cap: u8,
    /// Vitesse et état.
    pub ve: u8,
}

impl Pose {
    /// Pose de `pos` depuis `ancre` ; `None` au-delà de 3,2 km.
    pub fn new(n: u16, ancre: TileId, pos: Pos, cap: u8, ve: u8) -> Option<Pose> {
        let v = Pos { tile: ancre, local: [0.0, 0.0] }.vector_to(pos);
        let q = |x: f32| {
            let d = (x * 10.0).round();
            (d.abs() <= i16::MAX as f32).then_some(d as i16)
        };
        Some(Pose { n, d: [q(v[0])?, q(v[1])?], cap, ve })
    }
    /// Position telle que le client la lit.
    pub fn pos(&self, ancre: TileId) -> Pos {
        Pos { tile: ancre, local: [f32::from(self.d[0]) / 10.0, f32::from(self.d[1]) / 10.0] }.normalized()
    }
}

/// Correction d'une estime : écart au 1/10 m (12,7 m au plus), nouveaux cap et vitesse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Correction {
    /// Numéro court.
    pub n: u16,
    /// Écart à la position estimée (dm).
    pub d: [i8; 2],
    /// Cap.
    pub cap: u8,
    /// Vitesse et état.
    pub ve: u8,
}

impl Correction {
    /// Position corrigée, depuis la position estimée.
    pub fn pos(&self, estimee: Pos) -> Pos {
        estimee.offset([f32::from(self.d[0]) / 10.0, f32::from(self.d[1]) / 10.0])
    }
}

/// Raison d'un rejet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RejectReason {
    /// Fingerprint du protocole différent : le client doit se recharger.
    Version = 1,
    /// Serveur plein.
    Full = 2,
    /// Message invalide.
    Invalid = 3,
}

impl RejectReason {
    fn from_u8(v: u8) -> Result<RejectReason> {
        match v {
            1 => Ok(RejectReason::Version),
            2 => Ok(RejectReason::Full),
            3 => Ok(RejectReason::Invalid),
            _ => Err(Invalid),
        }
    }
}

/// Message du client.
#[derive(Debug, Clone, PartialEq)]
pub enum ClientMessage {
    /// Premier message : fingerprint du protocole du client.
    Hello {
        /// [`FINGERPRINT`] du client.
        fingerprint: [u8; 32],
    },
    /// Ce que le client regarde : zombies individuels à moins de `rayon` du centre.
    Vue {
        /// Centre de la vue.
        centre: Pos,
        /// Rayon (m), dans [0, [`RAYON_MAX`]] ; [`ClientMessage::vue`] le borne.
        rayon: f32,
    },
    /// Ordre à des unités (D-02) : il remplace leur ordre en cours, le dernier l'emporte.
    Ordre {
        /// Numéros des unités, strictement croissants, de 1 à [`MAX_UNITES_ORDRE`].
        unites: Vec<u32>,
        /// Consigne.
        consigne: Consigne,
    },
    /// Ordre à une formation (D-01) : son chef le décompose en ordres à ses subordonnées et à
    /// ses membres, qui remplacent leur ordre en cours, même donné plus bas.
    OrdreFormation {
        /// Numéro de la formation.
        formation: u32,
        /// Consigne.
        consigne: Consigne,
    },
    /// Unités, aéronefs et navires dont le client veut l'itinéraire ([`ServerMessage::Itineraires`]),
    /// la cargaison ([`ServerMessage::Cargaisons`]) et les passagers ([`ServerMessage::Passagers`]) :
    /// la liste remplace la précédente.
    Suivre {
        /// Numéros, strictement croissants, de 0 à [`MAX_SUIVIES`] (vide : aucune).
        unites: Vec<u32>,
    },
    /// Demande d'une action irréversible (H-04) : elle ouvre un vote des joueurs connectés ;
    /// le serveur répond à son auteur par un [`ServerMessage::AccuseDemande`].
    Demander(Demande),
    /// Voix de ce joueur (son adresse) au vote `vote` : une voix par adresse, la dernière compte.
    Voter {
        /// Numéro du vote.
        vote: u32,
        /// Pour (`true`) ou contre.
        pour: bool,
    },
}

/// Message du serveur.
#[derive(Debug, Clone, PartialEq)]
pub enum ServerMessage {
    /// Handshake accepté.
    Welcome {
        /// Tick courant de la simulation.
        tick: u64,
        /// Heure UTC de ce tick (millisecondes depuis 1970) ; un tick dure 50 ms.
        heure: i64,
        /// Vitesse du temps : ticks par tick de 50 ms réelles, de 1 à [`VITESSE_MAX`] ; 1 en
        /// partie officielle (A-02), plus seulement en essai local (tournage).
        vitesse: u8,
        /// Où placer la caméra au départ.
        camera: Pos,
        /// Population de départ des tiles.
        depart: Depart,
        /// Catalogue compilé du serveur, tel quel : le client le décode avec
        /// [`Catalogue::decode`](crate::catalogue::Catalogue::decode) (format propre, hors fingerprint).
        catalogue: Vec<u8>,
        /// Affichage compilé (styles régionaux), hors du hash d'état : le client le
        /// décode avec [`Affichage::decode`](crate::affichage::Affichage::decode) (format propre).
        affichage: Vec<u8>,
    },
    /// Handshake rejeté ; le serveur ferme la connexion.
    Rejected {
        /// Pourquoi.
        reason: RejectReason,
    },
    /// État de la simulation : le tick, les joueurs connectés et la cadence du temps.
    State {
        /// Tick de cet état.
        tick: u64,
        /// Joueurs connectés.
        joueurs: u16,
        /// Cadence du temps, en pour cent du temps réel, de 1 à [`CADENCE_PLEINE`] : sous 100, le
        /// serveur ne suit plus et le temps ralentit pour tous (A-02). Elle se multiplie à la
        /// vitesse du `Welcome`.
        cadence: u8,
    },
    /// Zombies proches de la vue : ce qui change dans les estimes du client.
    /// Le client applique les retraits, puis les poses, puis les corrections.
    Zombies {
        /// Tick de ces positions.
        tick: u64,
        /// Tile d'ancrage des poses.
        ancre: TileId,
        /// Zombies dans le rayon de la vue, suivis ou non.
        total: u32,
        /// Numéros qui ne sont plus suivis, croissants.
        retraits: Vec<u16>,
        /// Nouveaux zombies suivis, numéros croissants.
        poses: Vec<Pose>,
        /// Estimes corrigées, numéros croissants.
        corrections: Vec<Correction>,
    },
    /// Densité des zombies autour de la vue, les tiles les plus proches d'abord.
    Densites {
        /// Tick de ces comptes.
        tick: u64,
        /// Tiles ; une tile absente n'a pas été envoyée (hors portée ou hors budget).
        tiles: Vec<DensiteTile>,
    },
    /// Unités et aéronefs à moins de [`RAYON_UNITES`] de la vue, et tirs récents à moins de [`RAYON_TIRS`].
    Unites {
        /// Tick de ces positions.
        tick: u64,
        /// Unités, numéros strictement croissants.
        unites: Vec<UniteVue>,
        /// Aéronefs, numéros strictement croissants.
        aeronefs: Vec<AeronefVue>,
        /// Navires, numéros strictement croissants.
        navires: Vec<NavireVue>,
        /// Tirs depuis l'état précédent.
        tirs: Vec<TirVue>,
        /// Explosions depuis l'état précédent, à moins de [`RAYON_UNITES`].
        explosions: Vec<ExplosionVue>,
        /// Munitions en vol, numéros strictement croissants.
        munitions: Vec<MunitionVue>,
        /// Plateformes de largage sous voile, numéros strictement croissants.
        plateformes: Vec<PlateformeVue>,
        /// Bâtiments occupés à moins de [`RAYON_UNITES`] de la vue, (tile, identifiant)
        /// strictement croissants.
        batiments: Vec<BatimentVue>,
    },
    /// Population des tiles : le niveau ([`niveau`]) de celles qui ne sont plus
    /// à ce que le client croit (départ, ou dernier compte reçu).
    Comptes {
        /// Tick de ces comptes.
        tick: u64,
        /// (tile, niveau), tiles strictement croissantes.
        tiles: Vec<(TileId, u8)>,
    },
    /// P-27 : toutes les explosions nucléaires de la partie, envoyées à l'arrivée du client et à
    /// chaque nouvelle explosion.
    Nucleaire {
        /// Explosions, dans l'ordre.
        explosions: Vec<ExplosionNucleaire>,
    },
    /// P-27 : dégâts des bâtiments des tiles proches de la vue qui ont changé.
    Degats {
        /// Tick.
        tick: u64,
        /// Tiles, de 1 à [`MAX_TILES_DEGATS`].
        tiles: Vec<DegatsTile>,
    },
    /// Votes en cours et récents (H-04), à chaque client quand ils changent : la liste remplace
    /// la précédente.
    Votes {
        /// Tick de cet état.
        tick: u64,
        /// Votes, numéros strictement croissants, [`MAX_VOTES`] au plus.
        votes: Vec<VoteVue>,
    },
    /// Accusé d'une [`ClientMessage::Demander`], à son seul auteur : le vote ouvert, ou le refus.
    AccuseDemande {
        /// Numéro du vote ouvert, ou raison du refus.
        reponse: std::result::Result<u32, RefusDemande>,
    },
    /// Dissuasion (G-05) : le CTM, les missiles des SNLE, les tirs en cours ; envoyé quand il
    /// change.
    Dissuasion(EtatDissuasion),
    /// Météo au centre de la vue, envoyée quand elle change (et après chaque
    /// nouvelle vue lointaine) ; à défaut, le client garde [`MeteoLocale::CALME`].
    Meteo {
        /// Tick de cette météo.
        tick: u64,
        /// Météo.
        meteo: MeteoLocale,
    },
    /// État du feu des tiles proches de la vue qui ont changé depuis le dernier envoi
    /// (ou qu'il n'a jamais reçues) ; une tile absente est inchangée.
    Feux {
        /// Tick de cet état.
        tick: u64,
        /// Tiles, strictement croissantes.
        tiles: Vec<FeuTile>,
    },
    /// Constructions des tiles proches de la vue qui ont changé depuis le dernier envoi
    /// (ou qu'il n'a jamais reçues) ; une tile absente est inchangée.
    Constructions {
        /// Tick de cet état.
        tick: u64,
        /// Tiles, strictement croissantes.
        tiles: Vec<ConstructionsTile>,
    },
    /// Dépôts à moins de [`RAYON_UNITES`] de la vue, tous, quand l'un d'eux a changé :
    /// la liste remplace la précédente.
    Depots {
        /// Tick de cet état.
        tick: u64,
        /// Dépôts, numéros strictement croissants.
        depots: Vec<DepotVue>,
    },
    /// Corps des tiles proches de la vue qui ont changé depuis le dernier envoi (ou qu'il
    /// n'a jamais reçues) ; une tile absente est inchangée.
    Corps {
        /// Tick de cet état.
        tick: u64,
        /// Tiles, strictement croissantes.
        tiles: Vec<CorpsTile>,
    },
    /// Itinéraires des unités suivies qui ont changé depuis le dernier envoi (nouveau
    /// trajet, détour, échec, arrivée) ou qui viennent d'être suivies ; une unité absente
    /// est inchangée. Le client retire lui-même les pas franchis.
    Itineraires {
        /// Tick de cet état.
        tick: u64,
        /// Itinéraires, numéros strictement croissants, [`MAX_SUIVIES`] au plus.
        itineraires: Vec<ItineraireVue>,
    },
    /// Cargaisons des véhicules suivis qui ont changé depuis le dernier envoi, ou qui viennent
    /// d'être suivis ; un véhicule absent est inchangé.
    Cargaisons {
        /// Tick de cet état.
        tick: u64,
        /// Cargaisons, numéros strictement croissants, [`MAX_SUIVIES`] au plus.
        cargaisons: Vec<CargaisonVue>,
    },
    /// Alertes communes (D-04), toutes, quand la liste change (et à la connexion) : elle
    /// remplace la précédente.
    Alertes {
        /// Tick de cet état.
        tick: u64,
        /// Alertes, (unité, genre) strictement croissants, [`MAX_ALERTES`] au plus.
        alertes: Vec<AlerteVue>,
    },
    /// Toutes les unités, tous les aéronefs et tous les navires à flot du monde, toutes les 2 s, le même message
    /// pour tous les clients : la carte et le globe les montrent en permanence (C-02),
    /// au-delà des unités proches de la vue ([`ServerMessage::Unites`]).
    Positions {
        /// Tick de cet état.
        tick: u64,
        /// Positions, (tile, numéro) strictement croissants, [`MAX_POSITIONS`] au plus.
        positions: Vec<PositionVue>,
    },
    /// Vue contrôle (C-02) et bandeau (D-04) : les totaux de la partie, et l'état des
    /// communes qui ont changé depuis le dernier envoi à ce client (à la connexion, toutes,
    /// en plusieurs messages, les plus proches de la vue d'abord).
    Controle {
        /// Tick de cet état.
        tick: u64,
        /// Totaux de la partie.
        bilan: Bilan,
        /// Communes, codes strictement croissants, [`MAX_COMMUNES_CONTROLE`] au plus.
        communes: Vec<EtatCommune>,
    },
    /// Accusé d'une pose ([`Consigne::Construire`]), à son seul auteur : les éléments refusés.
    AccusePose {
        /// Jeton de l'ordre.
        jeton: u16,
        /// Éléments de la pose (de 1 à [`MAX_ELEMENTS_POSE`]).
        elements: u16,
        /// (rang dans la pose, raison), rangs strictement croissants ; vide : tout est posé.
        refus: Vec<(u16, RefusChantier)>,
    },
    /// Organigramme (D-01) : les formations qui ont changé depuis le dernier envoi à ce client
    /// (à la connexion, toutes, en plusieurs messages) ; une formation absente est inchangée.
    Organigramme {
        /// Tick de cet état.
        tick: u64,
        /// Formations, numéros strictement croissants, [`MAX_FORMATIONS_VUES`] au plus.
        formations: Vec<FormationVue>,
    },
    /// Actions en cours à moins de [`RAYON_UNITES`] de la vue, toutes, quand l'une d'elles a
    /// avancé : elles remplacent les précédentes.
    Actions {
        /// Tick de cet état.
        tick: u64,
        /// Actions des unités, numéros strictement croissants, [`MAX_ACTIONS`] au plus.
        unites: Vec<ActionVue>,
        /// Actions des zones, [`MAX_ACTIONS`] au plus.
        zones: Vec<ZoneActive>,
    },
    /// Passagers des véhicules et des aéronefs suivis qui ont changé depuis le dernier envoi, ou
    /// qui viennent d'être suivis ; un véhicule absent est inchangé.
    Passagers {
        /// Tick de cet état.
        tick: u64,
        /// Véhicules et aéronefs, numéros strictement croissants, [`MAX_SUIVIES`] au plus.
        vehicules: Vec<PassagersVue>,
    },
}

const C_HELLO: u8 = 1;
const C_VUE: u8 = 2;
const C_ORDRE: u8 = 3;
const C_SUIVRE: u8 = 4;
const C_ORDRE_FORMATION: u8 = 5;
const C_DEMANDER: u8 = 6;
const C_VOTER: u8 = 7;
/// Genre de [`Consigne::Tenir`].
pub const CONSIGNE_TENIR: u8 = 0;
/// Genre de [`Consigne::Rejoindre`].
pub const CONSIGNE_REJOINDRE: u8 = 1;
/// Genre de [`Consigne::Embarquer`].
pub const CONSIGNE_EMBARQUER: u8 = 2;
/// Genre de [`Consigne::Debarquer`].
pub const CONSIGNE_DEBARQUER: u8 = 3;
/// Genre de [`Consigne::Patrouiller`].
pub const CONSIGNE_PATROUILLER: u8 = 4;
/// Genre de [`Consigne::Frapper`].
pub const CONSIGNE_FRAPPER: u8 = 5;
/// Genre de [`Consigne::Construire`].
pub const CONSIGNE_CONSTRUIRE: u8 = 6;
/// Genre de [`Consigne::Batir`].
pub const CONSIGNE_BATIR: u8 = 7;
/// Genre de [`Consigne::Charger`] sans navette.
pub const CONSIGNE_CHARGER: u8 = 8;
/// Genre de [`Consigne::Charger`] en navette.
pub const CONSIGNE_NAVETTE: u8 = 9;
/// Genre de [`Consigne::Ravitailler`].
pub const CONSIGNE_RAVITAILLER: u8 = 10;
/// Genre de [`Consigne::Decontaminer`].
pub const CONSIGNE_DECONTAMINER: u8 = 11;
/// Genre de [`Consigne::Entrer`].
pub const CONSIGNE_ENTRER: u8 = 12;
/// Genre de [`Consigne::MissionDeFeu`].
pub const CONSIGNE_MISSION_DE_FEU: u8 = 13;
/// Genre de [`Consigne::Larguer`].
pub const CONSIGNE_LARGUER: u8 = 14;
/// Genre de [`Consigne::Incinerer`].
pub const CONSIGNE_INCINERER: u8 = 15;
/// Genre de [`Consigne::Approvisionner`].
pub const CONSIGNE_APPROVISIONNER: u8 = 16;
/// Genre de [`Consigne::Detacher`].
pub const CONSIGNE_DETACHER: u8 = 17;
/// Genre de [`Consigne::Rattacher`].
pub const CONSIGNE_RATTACHER: u8 = 18;
/// Genre de [`Consigne::Transborder`].
pub const CONSIGNE_TRANSBORDER: u8 = 19;
/// Genre de [`Consigne::NavetteLargage`].
pub const CONSIGNE_NAVETTE_LARGAGE: u8 = 20;
/// Genre de [`Consigne::Armer`] (le plus grand).
pub const CONSIGNE_ARMER: u8 = 21;
const VERS_DEPOT: u8 = 0;
const VERS_POINT: u8 = 1;
const VERS_UNITE: u8 = 2;
const S_WELCOME: u8 = 1;
const S_REJECTED: u8 = 2;
const S_STATE: u8 = 3;
const S_ZOMBIES: u8 = 4;
const S_DENSITES: u8 = 5;
const S_COMPTES: u8 = 6;
const S_UNITES: u8 = 7;
const S_METEO: u8 = 8;
const S_FEUX: u8 = 9;
const S_CONSTRUCTIONS: u8 = 10;
const S_DEPOTS: u8 = 11;
const S_ITINERAIRES: u8 = 12;
const S_CORPS: u8 = 13;
const S_CARGAISONS: u8 = 14;
const S_ALERTES: u8 = 15;
const S_POSITIONS: u8 = 16;
const S_CONTROLE: u8 = 17;
const S_ACCUSE_POSE: u8 = 18;
const S_ORGANIGRAMME: u8 = 19;
const S_ACTIONS: u8 = 20;
const S_PASSAGERS: u8 = 21;
const S_NUCLEAIRE: u8 = 22;
const S_DEGATS: u8 = 23;
const S_VOTES: u8 = 24;
const S_ACCUSE_DEMANDE: u8 = 25;
const S_DISSUASION: u8 = 26;
/// Bit des drapeaux d'un aéronef : il suit un axe de frappe.
const A_FRAPPE: u8 = 0x20;
/// Bit des drapeaux d'un aéronef : il a un emplacement.
const A_EMPLACEMENT: u8 = 0x10;
/// Bits de la phase dans les drapeaux d'un aéronef.
const A_PHASE: u8 = 0x0F;
/// Zones de projection valides (bits de [`Depart::zones`]).
const ZONES_VALIDES: u8 = (1 << crate::geo::ZONES.len()) - 1;

impl ClientMessage {
    /// Vue de rayon ramené dans [0, [`RAYON_MAX`]] (un rayon hors bornes est refusé au décodage).
    pub fn vue(centre: Pos, rayon: f32) -> ClientMessage {
        let rayon = if rayon.is_finite() { rayon.clamp(0.0, RAYON_MAX) } else { RAYON_MAX };
        ClientMessage::Vue { centre: centre.normalized(), rayon }
    }

    /// Encode le message.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::default();
        match self {
            ClientMessage::Hello { fingerprint } => {
                w.u8(C_HELLO);
                w.bytes(fingerprint);
            }
            ClientMessage::Vue { centre, rayon } => {
                w.u8(C_VUE);
                w.pos(*centre);
                w.f32(*rayon);
            }
            ClientMessage::Ordre { unites, consigne } => {
                w.u8(C_ORDRE);
                // Écart au numéro suivant le précédent : une seule écriture possible.
                w.varint(unites.len() as u64);
                let mut suivant = 0u64;
                for &n in unites {
                    w.varint(u64::from(n).saturating_sub(suivant));
                    suivant = u64::from(n) + 1;
                }
                ecrire_consigne(&mut w, consigne);
            }
            ClientMessage::OrdreFormation { formation, consigne } => {
                w.u8(C_ORDRE_FORMATION);
                w.varint(u64::from(*formation));
                ecrire_consigne(&mut w, consigne);
            }
            ClientMessage::Suivre { unites } => {
                w.u8(C_SUIVRE);
                ecrire_suite(&mut w, unites.iter().copied());
            }
            ClientMessage::Demander(d) => {
                w.u8(C_DEMANDER);
                ecrire_demande(&mut w, d);
            }
            ClientMessage::Voter { vote, pour } => {
                w.u8(C_VOTER);
                w.varint(u64::from(*vote));
                w.u8(u8::from(*pour));
            }
        }
        w.buf
    }
    /// Décode un message entier ; refuse les octets en trop.
    pub fn decode(b: &[u8]) -> Result<ClientMessage> {
        if b.len() > MAX_CLIENT_MESSAGE {
            return Err(Invalid);
        }
        let mut r = Reader::new(b);
        let m = match r.u8()? {
            C_HELLO => ClientMessage::Hello { fingerprint: r.bytes()? },
            C_VUE => {
                let centre = r.pos()?;
                let rayon = r.f32()?;
                // Strict : une seule écriture possible pour chaque message.
                if !(0.0..=RAYON_MAX).contains(&rayon) || rayon.to_bits() == (-0.0f32).to_bits() {
                    return Err(Invalid);
                }
                ClientMessage::Vue { centre, rayon }
            }
            C_ORDRE => {
                let k = r.count()?;
                if k > MAX_UNITES_ORDRE {
                    return Err(Invalid);
                }
                let mut unites = Vec::with_capacity(k);
                let mut suivant = 0u64;
                for _ in 0..k {
                    let n = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                    unites.push(u32::try_from(n).map_err(|_| Invalid)?);
                    suivant = n + 1;
                }
                let consigne = lire_consigne(&mut r)?;
                // Sans unité : seulement pour poser un chantier.
                if unites.is_empty() && !matches!(consigne, Consigne::Construire { .. }) {
                    return Err(Invalid);
                }
                ClientMessage::Ordre { unites, consigne }
            }
            C_ORDRE_FORMATION => {
                let formation = u32::try_from(r.varint()?).map_err(|_| Invalid)?;
                ClientMessage::OrdreFormation { formation, consigne: lire_consigne(&mut r)? }
            }
            C_SUIVRE => {
                let k = r.count()?;
                if k > MAX_SUIVIES {
                    return Err(Invalid);
                }
                ClientMessage::Suivre { unites: lire_suite(&mut r, k)? }
            }
            C_DEMANDER => ClientMessage::Demander(lire_demande(&mut r)?),
            C_VOTER => {
                let vote = u32::try_from(r.varint()?).map_err(|_| Invalid)?;
                let pour = match r.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(Invalid),
                };
                ClientMessage::Voter { vote, pour }
            }
            _ => return Err(Invalid),
        };
        r.finish()?;
        Ok(m)
    }
}

impl ServerMessage {
    /// Encode le message.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::default();
        match self {
            ServerMessage::Welcome { tick, heure, vitesse, camera, depart, catalogue, affichage } => {
                w.u8(S_WELCOME);
                w.u64(*tick);
                w.i64(*heure);
                w.u8(*vitesse);
                w.pos(*camera);
                w.string(&depart.publication);
                w.f32(depart.densite);
                w.u8(depart.zones);
                w.varint(depart.sans_zombie.len() as u64);
                for t in &depart.sans_zombie {
                    w.tile(*t);
                }
                w.varint(catalogue.len() as u64);
                w.bytes(catalogue);
                w.varint(affichage.len() as u64);
                w.bytes(affichage);
            }
            ServerMessage::Rejected { reason } => {
                w.u8(S_REJECTED);
                w.u8(*reason as u8);
            }
            ServerMessage::State { tick, joueurs, cadence } => {
                w.u8(S_STATE);
                w.u64(*tick);
                w.u16(*joueurs);
                w.u8(*cadence);
            }
            ServerMessage::Zombies { tick, ancre, total, retraits, poses, corrections } => {
                w.u8(S_ZOMBIES);
                w.u64(*tick);
                w.tile(*ancre);
                w.u32(*total);
                ecrire_numeros(&mut w, retraits.iter().map(|n| (*n, ())), |_, _| {});
                ecrire_numeros(&mut w, poses.iter().map(|p| (p.n, p)), |w, p| {
                    w.i16(p.d[0]);
                    w.i16(p.d[1]);
                    w.u8(p.cap);
                    w.u8(p.ve);
                });
                ecrire_numeros(&mut w, corrections.iter().map(|c| (c.n, c)), |w, c| {
                    w.bytes(&[c.d[0] as u8, c.d[1] as u8, c.cap, c.ve]);
                });
            }
            ServerMessage::Densites { tick, tiles } => {
                w.u8(S_DENSITES);
                w.u64(*tick);
                w.varint(tiles.len() as u64);
                for t in tiles {
                    w.tile(t.tile);
                    if t.plein() {
                        w.u8(MODE_PLEIN);
                        for k in 0..CASES_DENSITE * CASES_DENSITE {
                            w.u8(t.niveaux.get(k).copied().unwrap_or(0));
                        }
                        continue;
                    }
                    w.u8(MODE_CREUX);
                    let cases: Vec<(usize, u8)> =
                        t.niveaux.iter().copied().enumerate().filter(|(_, v)| *v != 0).collect();
                    w.varint(cases.len() as u64);
                    // Écart à la case précédente, moins un : une seule écriture possible.
                    let mut suivante = 0;
                    for (k, v) in cases {
                        w.varint((k - suivante) as u64);
                        w.u8(v);
                        suivante = k + 1;
                    }
                }
            }
            ServerMessage::Unites {
                tick,
                unites,
                aeronefs,
                navires,
                tirs,
                explosions,
                munitions,
                plateformes,
                batiments,
            } => {
                w.u8(S_UNITES);
                w.u64(*tick);
                w.varint(unites.len() as u64);
                let mut suivant = 0u64;
                for u in unites {
                    w.varint(u64::from(u.numero).saturating_sub(suivant));
                    suivant = u64::from(u.numero) + 1;
                    w.u16(u.genre);
                    w.pos(u.pos);
                    w.u8(u.cap);
                    let but = if u.but.is_some() { 0x80 } else { 0 };
                    let vehicule = if u.vehicule.is_some() { 0x40 } else { 0 };
                    // Munitions : les armes du type, dans l'ordre ; seules les premières, sans trou.
                    let n_mun = u.munitions.iter().take_while(|m| m.is_some()).count();
                    let munitions = if n_mun > 0 { U_MUNITIONS } else { 0 };
                    let tourelle = if u.tourelle.is_some() { U_TOURELLE } else { 0 };
                    let sante = if u.sante.is_some() { U_SANTE } else { 0 };
                    w.u8(u.drapeaux | but | vehicule | munitions | tourelle | sante);
                    if let Some(b) = u.but {
                        w.pos(b);
                    }
                    if let Some(v) = u.vehicule {
                        w.bytes(&[v.carburant, v.passagers, v.perte]);
                    }
                    if n_mun > 0 {
                        w.u8(n_mun as u8);
                        for m in u.munitions.iter().map_while(|m| *m) {
                            w.u8(m);
                        }
                    }
                    if let Some(t) = u.tourelle {
                        w.u8(t);
                    }
                    if let Some(x) = u.sante {
                        w.bytes(&[x.fatigue, x.moral, x.faim, x.soif, x.usure, x.experience, x.etat]);
                    }
                }
                w.varint(aeronefs.len() as u64);
                let mut suivant = 0u64;
                for a in aeronefs {
                    w.varint(u64::from(a.numero).saturating_sub(suivant));
                    suivant = u64::from(a.numero) + 1;
                    w.u16(a.genre);
                    w.pos(a.pos);
                    w.u16(a.hauteur);
                    w.u8(a.cap);
                    let patrouille = if a.patrouille.is_some() { 0x40 } else { 0 };
                    let frappe = if a.frappe.is_some() { A_FRAPPE } else { 0 };
                    let emplacement = if a.emplacement.is_some() { A_EMPLACEMENT } else { 0 };
                    w.u8(a.phase as u8 | if a.but.is_some() { 0x80 } else { 0 } | patrouille | frappe | emplacement);
                    w.bytes(&[a.carburant, a.passagers]);
                    w.u8(a.emport);
                    w.u8(a.chargement);
                    w.u8(a.munitions);
                    let fret = a.fret.map_or(0, |f| 0x10 | f.etape as u8 | if f.navette { 0x20 } else { 0 });
                    w.u8(fret | if a.pont.is_some() { 0x80 } else { 0 });
                    if let Some(b) = a.but {
                        w.pos(b);
                    }
                    if let Some(p) = &a.patrouille {
                        ecrire_patrouille(&mut w, p);
                    }
                    if let Some((de, vers)) = a.frappe {
                        w.pos(de);
                        w.pos(vers);
                    }
                    if let Some(e) = a.emplacement {
                        w.varint(u64::from(e));
                    }
                    if let Some(n) = a.pont {
                        w.varint(u64::from(n));
                    }
                }
                w.varint(navires.len() as u64);
                let mut suivant = 0u64;
                for n in navires {
                    w.varint(u64::from(n.numero).saturating_sub(suivant));
                    suivant = u64::from(n.numero) + 1;
                    w.u16(n.genre);
                    w.pos(n.pos);
                    w.u8(n.cap);
                    let but = if n.but.is_some() { 0x80 } else { 0 };
                    let patrouille = if n.patrouille.is_some() { 0x40 } else { 0 };
                    let navette = if n.navette.is_some() { 0x20 } else { 0 };
                    w.u8(u8::from(n.echoue) | but | patrouille | navette);
                    w.varint(u64::from(n.unites));
                    w.u8(n.embarcations);
                    w.varint(u64::from(n.tonnes));
                    w.varint(u64::from(n.rang));
                    if let Some(b) = n.but {
                        w.pos(b);
                    }
                    if let Some(p) = &n.patrouille {
                        ecrire_patrouille(&mut w, p);
                    }
                    if let Some(x) = &n.navette {
                        w.varint(u64::from(x.navire));
                        w.u8(x.etape as u8);
                    }
                }
                w.varint(tirs.len() as u64);
                for t in tirs {
                    w.pos(t.de);
                    w.i16(t.vers[0]);
                    w.i16(t.vers[1]);
                    w.u8(u8::from(t.abat));
                    w.u16(t.arme);
                    w.u8(t.munition);
                    w.u8(t.hauteur);
                }
                w.varint(explosions.len() as u64);
                for x in explosions {
                    w.pos(x.pos);
                    w.u16(x.rayon);
                    w.u8(u8::from(x.incendiaire));
                }
                w.varint(munitions.len() as u64);
                let mut suivant = 0u64;
                for m in munitions {
                    w.varint(u64::from(m.numero).saturating_sub(suivant));
                    suivant = u64::from(m.numero) + 1;
                    w.u16(m.bombe);
                    w.pos(m.pos);
                    w.u16(m.hauteur);
                    w.u8(m.cap);
                    w.varint(u64::from(m.tireur));
                    w.pos(m.but);
                    w.u16(m.reste);
                }
                w.varint(plateformes.len() as u64);
                let mut suivant = 0u64;
                for p in plateformes {
                    w.varint(u64::from(p.numero).saturating_sub(suivant));
                    suivant = u64::from(p.numero) + 1;
                    w.pos(p.pos);
                    w.u16(p.hauteur);
                    w.u16(p.ressource);
                }
                w.varint(batiments.len() as u64);
                for b in batiments {
                    w.tile(b.tile);
                    w.varint(b.batiment);
                    w.varint(b.occupants.len() as u64);
                    let mut suivant = 0u64;
                    for &n in &b.occupants {
                        w.varint(u64::from(n).saturating_sub(suivant));
                        suivant = u64::from(n) + 1;
                    }
                    w.varint(u64::from(b.zombies));
                }
            }
            ServerMessage::Feux { tick, tiles } => {
                w.u8(S_FEUX);
                w.u64(*tick);
                w.varint(tiles.len() as u64);
                for t in tiles {
                    w.tile(t.tile);
                    ecrire_plages(&mut w, &t.en_feu);
                    ecrire_plages(&mut w, &t.brulees);
                }
            }
            ServerMessage::Constructions { tick, tiles } => {
                w.u8(S_CONSTRUCTIONS);
                w.u64(*tick);
                w.varint(tiles.len() as u64);
                for t in tiles {
                    w.tile(t.tile);
                    w.varint(t.liste.len() as u64);
                    let mut suivant = 0u64;
                    for c in &t.liste {
                        w.varint(u64::from(c.numero).saturating_sub(suivant));
                        suivant = u64::from(c.numero) + 1;
                        w.u16(c.genre);
                        for v in c.local {
                            w.i16((v * 64.0).round().clamp(-32_000.0, 31_999.0) as i16);
                        }
                        w.u8(c.cap);
                        w.u8(c.niveau);
                        w.u8(c.avancement);
                        w.u8(c.drapeaux);
                    }
                    w.varint(t.manques.len() as u64);
                    let mut suivant = 0u64;
                    for m in &t.manques {
                        w.varint(u64::from(m.numero).saturating_sub(suivant));
                        suivant = u64::from(m.numero);
                        w.u16(m.ressource);
                        w.f32(m.quantite);
                    }
                }
            }
            ServerMessage::Depots { tick, depots } => {
                w.u8(S_DEPOTS);
                w.u64(*tick);
                w.varint(depots.len() as u64);
                let mut suivant = 0u64;
                for d in depots {
                    w.varint(u64::from(d.numero).saturating_sub(suivant));
                    suivant = u64::from(d.numero) + 1;
                    w.pos(d.pos);
                    w.f32(d.rayon);
                    match d.navire {
                        None => w.u8(u8::from(d.mairie)),
                        Some(n) => {
                            w.u8(2);
                            w.varint(u64::from(n));
                        }
                    }
                    w.varint(d.stocks.len() as u64);
                    for (ressource, quantite) in &d.stocks {
                        w.u16(*ressource);
                        w.f32(*quantite);
                    }
                }
            }
            ServerMessage::Corps { tick, tiles } => {
                w.u8(S_CORPS);
                w.u64(*tick);
                w.varint(tiles.len() as u64);
                for t in tiles {
                    w.tile(t.tile);
                    w.varint(t.cases.len() as u64);
                    let mut suivant = 0u64;
                    for &(k, c) in &t.cases {
                        w.varint(u64::from(k).saturating_sub(suivant));
                        suivant = u64::from(k) + 1;
                        w.varint(u64::from(c).saturating_sub(1));
                    }
                }
            }
            ServerMessage::Cargaisons { tick, cargaisons } => {
                w.u8(S_CARGAISONS);
                w.u64(*tick);
                w.varint(cargaisons.len() as u64);
                let mut suivant = 0u64;
                for c in cargaisons {
                    w.varint(u64::from(c.numero).saturating_sub(suivant));
                    suivant = u64::from(c.numero) + 1;
                    w.varint(c.lots.len() as u64);
                    for &(ressource, q) in &c.lots {
                        w.u16(ressource);
                        w.f32(q);
                    }
                }
            }
            ServerMessage::Passagers { tick, vehicules } => {
                w.u8(S_PASSAGERS);
                w.u64(*tick);
                w.varint(vehicules.len() as u64);
                let mut suivant = 0u64;
                for v in vehicules {
                    w.varint(u64::from(v.numero).saturating_sub(suivant));
                    suivant = u64::from(v.numero) + 1;
                    w.varint(v.unites.len() as u64);
                    let mut s = 0u64;
                    for p in &v.unites {
                        w.varint(u64::from(p.numero).saturating_sub(s));
                        s = u64::from(p.numero) + 1;
                        w.u16(p.genre);
                        w.u8(p.etat);
                    }
                }
            }
            ServerMessage::Actions { tick, unites, zones } => {
                w.u8(S_ACTIONS);
                w.u64(*tick);
                w.varint(unites.len() as u64);
                let mut suivant = 0u64;
                for a in unites {
                    w.varint(u64::from(a.numero).saturating_sub(suivant));
                    suivant = u64::from(a.numero) + 1;
                    w.u8(a.genre as u8);
                    w.u8(a.part);
                }
                w.varint(zones.len() as u64);
                for z in zones {
                    w.pos(z.pos);
                    w.u8(z.genre as u8);
                    w.u8(z.part);
                }
            }
            ServerMessage::Alertes { tick, alertes } => {
                w.u8(S_ALERTES);
                w.u64(*tick);
                w.varint(alertes.len() as u64);
                for a in alertes {
                    w.varint(u64::from(a.unite));
                    w.u8(a.genre as u8);
                    w.pos(a.pos);
                    w.u64(a.depuis);
                }
            }
            // Par tile : la tile, puis ses unités (écart de numéro, genre et nature, case).
            ServerMessage::Positions { tick, positions } => {
                w.u8(S_POSITIONS);
                w.u64(*tick);
                let groupes: Vec<&[PositionVue]> = positions.chunk_by(|a, b| a.tile == b.tile).collect();
                w.varint(groupes.len() as u64);
                for g in groupes {
                    w.tile(g[0].tile);
                    w.varint(g.len() as u64 - 1);
                    let mut suivant = 0u64;
                    for p in g {
                        w.varint(u64::from(p.numero).saturating_sub(suivant));
                        suivant = u64::from(p.numero) + 1;
                        w.varint(u64::from(p.genre) << 2 | p.sorte as u64);
                        w.u8(p.case[0]);
                        w.u8(p.case[1]);
                    }
                }
            }
            ServerMessage::Controle { tick, bilan, communes } => {
                w.u8(S_CONTROLE);
                w.u64(*tick);
                w.varint(bilan.elimines);
                w.varint(bilan.incineres);
                w.varint(bilan.restants);
                w.varint(communes.len() as u64);
                let mut suivant = 0u64;
                for c in communes {
                    w.varint(u64::from(c.code).saturating_sub(suivant));
                    suivant = u64::from(c.code) + 1;
                    w.varint(u64::from(c.zombies));
                    w.varint(u64::from(c.corps));
                    w.u8(u8::from(c.mairie) | if c.incinerateur { 2 } else { 0 });
                }
            }
            ServerMessage::AccusePose { jeton, elements, refus } => {
                w.u8(S_ACCUSE_POSE);
                w.u16(*jeton);
                w.u16(*elements);
                w.varint(refus.len() as u64);
                for (rang, raison) in refus {
                    w.u16(*rang);
                    w.u8(*raison as u8);
                }
            }
            ServerMessage::Organigramme { tick, formations } => {
                w.u8(S_ORGANIGRAMME);
                w.u64(*tick);
                ecrire_suite(&mut w, formations.iter().map(|f| f.numero));
                for f in formations {
                    ecrire_formation(&mut w, f);
                }
            }
            ServerMessage::Itineraires { tick, itineraires } => {
                w.u8(S_ITINERAIRES);
                w.u64(*tick);
                w.varint(itineraires.len() as u64);
                let mut suivant = 0u64;
                for it in itineraires {
                    w.varint(u64::from(it.numero).saturating_sub(suivant));
                    suivant = u64::from(it.numero) + 1;
                    w.u8(it.etat as u8);
                    if it.etat == EtatItineraire::Pret {
                        w.varint(it.points.len() as u64);
                        let mut prec: Option<[i64; 2]> = None;
                        for p in &it.points {
                            let d = decimetres(p.pos);
                            let o = prec.unwrap_or([0, 0]);
                            w.svarint(d[0] - o[0]);
                            w.svarint(d[1] - o[1]);
                            w.u8(p.vitesse);
                            prec = Some(d);
                        }
                    }
                }
            }
            ServerMessage::Nucleaire { explosions } => {
                w.u8(S_NUCLEAIRE);
                w.u16(explosions.len().min(NUCLEAIRES_MAX) as u16);
                for x in explosions.iter().take(NUCLEAIRES_MAX) {
                    w.pos(x.pos);
                    w.f32(x.kt);
                    w.f32(x.hauteur);
                    w.u64(x.tick);
                    w.u64(x.graine);
                    w.f32(x.humide);
                    w.f32(x.visibilite);
                    w.f32(x.z);
                }
            }
            ServerMessage::Votes { tick, votes } => {
                w.u8(S_VOTES);
                w.u64(*tick);
                w.u8(votes.len().min(MAX_VOTES) as u8);
                for v in votes.iter().take(MAX_VOTES) {
                    w.varint(u64::from(v.numero));
                    ecrire_demande(&mut w, &v.demande);
                    w.u64(v.fin);
                    w.u16(v.pour);
                    w.u16(v.contre);
                    w.u16(v.votants);
                    w.u8(v.etat as u8 | v.voix.map_or(0, |p| if p { 0x10 } else { 0x20 }));
                }
            }
            ServerMessage::AccuseDemande { reponse } => {
                w.u8(S_ACCUSE_DEMANDE);
                match reponse {
                    Ok(n) => {
                        w.u8(0xFF);
                        w.varint(u64::from(*n));
                    }
                    Err(x) => w.u8(*x as u8),
                }
            }
            ServerMessage::Dissuasion(d) => {
                w.u8(S_DISSUASION);
                match d.ctm {
                    None => w.u8(0),
                    Some(p) => {
                        w.u8(1);
                        w.pos(p);
                    }
                }
                w.u16(d.garnison);
                w.f32(d.carburant);
                w.u8(d.missiles.len() as u8);
                for m in &d.missiles {
                    w.u16(*m);
                }
                w.u8(d.tirs.len().min(MAX_TIRS) as u8);
                for t in d.tirs.iter().take(MAX_TIRS) {
                    w.u8(t.snle);
                    w.u64(t.depart);
                    w.u64(t.arrivee);
                    w.u8(t.cibles.len() as u8);
                    for c in &t.cibles {
                        w.pos(*c);
                    }
                }
            }
            ServerMessage::Degats { tick, tiles } => {
                w.u8(S_DEGATS);
                w.u64(*tick);
                w.varint(tiles.len() as u64);
                for t in tiles {
                    w.tile(t.tile);
                    w.varint(t.etats.len() as u64);
                    ecrire_2bits(&mut w, &t.etats);
                    // Même longueur : le feu complété d'intacts, ou coupé.
                    let mut f = t.feux.clone();
                    f.resize(t.etats.len(), 0);
                    ecrire_2bits(&mut w, &f);
                }
            }
            ServerMessage::Meteo { tick, meteo } => {
                w.u8(S_METEO);
                w.u64(*tick);
                ecrire_meteo(&mut w, meteo);
            }
            ServerMessage::Comptes { tick, tiles } => {
                w.u8(S_COMPTES);
                w.u64(*tick);
                w.varint(tiles.len() as u64);
                let mut prec: Option<TileId> = None;
                for &(t, v) in tiles {
                    // Première tile entière ; puis l'écart de colonne, et dans la même
                    // colonne l'écart de ligne moins un, sinon la ligne : une seule écriture.
                    match prec {
                        None => w.tile(t),
                        Some(p) => {
                            let dx = i64::from(t.ix) - i64::from(p.ix);
                            w.varint(dx as u64);
                            if dx == 0 {
                                w.varint((i64::from(t.iy) - i64::from(p.iy) - 1) as u64);
                            } else {
                                w.svarint(t.iy.into());
                            }
                        }
                    }
                    w.u8(v);
                    prec = Some(t);
                }
            }
        }
        w.buf
    }
    /// Décode un message entier ; refuse les octets en trop.
    pub fn decode(b: &[u8]) -> Result<ServerMessage> {
        let mut r = Reader::new(b);
        let m = match r.u8()? {
            S_WELCOME => {
                let (tick, heure, vitesse, camera) = (r.u64()?, r.i64()?, r.u8()?, r.pos()?);
                let publication = r.string()?;
                let densite = r.f32()?;
                let zones = r.u8()?;
                let n = r.count()?;
                let mut sans_zombie: Vec<TileId> = Vec::with_capacity(n / 8);
                for _ in 0..n {
                    let t = r.tile()?;
                    if sans_zombie.last().is_some_and(|p| *p >= t) {
                        return Err(Invalid);
                    }
                    sans_zombie.push(t);
                }
                let n = r.count()?;
                let catalogue = r.slice(n)?.to_vec();
                let n = r.count()?;
                let affichage = r.slice(n)?.to_vec();
                let hex = |c: u8| c.is_ascii_digit() || (b'a'..=b'f').contains(&c);
                if publication.is_empty()
                    || publication.len() > 64
                    || !publication.bytes().all(hex)
                    || densite < 0.0
                    || densite.to_bits() == (-0.0f32).to_bits()
                    || zones & !ZONES_VALIDES != 0
                    || !(1..=VITESSE_MAX).contains(&vitesse)
                {
                    return Err(Invalid);
                }
                ServerMessage::Welcome {
                    tick,
                    heure,
                    vitesse,
                    camera,
                    depart: Depart { publication, densite, zones, sans_zombie },
                    catalogue,
                    affichage,
                }
            }
            S_METEO => ServerMessage::Meteo { tick: r.u64()?, meteo: lire_meteo(&mut r)? },
            S_NUCLEAIRE => {
                let n = usize::from(r.u16()?);
                if n > NUCLEAIRES_MAX {
                    return Err(Invalid);
                }
                let mut explosions = Vec::with_capacity(n);
                for _ in 0..n {
                    let (pos, kt, hauteur, tick) = (r.pos()?, r.f32()?, r.f32()?, r.u64()?);
                    let (graine, humide, visibilite, z) = (r.u64()?, r.f32()?, r.f32()?, r.f32()?);
                    if !(kt.is_finite() && hauteur.is_finite() && kt > 0.0 && hauteur >= 0.0)
                        || !((1.0..=4.0).contains(&humide)
                            && visibilite.is_finite()
                            && visibilite > 0.0
                            && (-1000.0..=20_000.0).contains(&z))
                    {
                        return Err(Invalid);
                    }
                    explosions.push(ExplosionNucleaire { pos, kt, hauteur, tick, graine, humide, visibilite, z });
                }
                ServerMessage::Nucleaire { explosions }
            }
            S_VOTES => {
                let tick = r.u64()?;
                let k = usize::from(r.u8()?);
                if k > MAX_VOTES {
                    return Err(Invalid);
                }
                let mut votes: Vec<VoteVue> = Vec::with_capacity(k);
                for _ in 0..k {
                    let numero = u32::try_from(r.varint()?).map_err(|_| Invalid)?;
                    if votes.last().is_some_and(|p| p.numero >= numero) {
                        return Err(Invalid);
                    }
                    let demande = lire_demande(&mut r)?;
                    let (fin, pour, contre, votants) = (r.u64()?, r.u16()?, r.u16()?, r.u16()?);
                    let o = r.u8()?;
                    let etat = *EtatVote::TOUS.get(usize::from(o & 0x0F)).ok_or(Invalid)?;
                    let voix = match o >> 4 {
                        0 => None,
                        1 => Some(true),
                        2 => Some(false),
                        _ => return Err(Invalid),
                    };
                    votes.push(VoteVue { numero, demande, fin, pour, contre, votants, etat, voix });
                }
                ServerMessage::Votes { tick, votes }
            }
            S_ACCUSE_DEMANDE => {
                let reponse = match r.u8()? {
                    0xFF => Ok(u32::try_from(r.varint()?).map_err(|_| Invalid)?),
                    x => Err(*RefusDemande::TOUS.get(usize::from(x)).ok_or(Invalid)?),
                };
                ServerMessage::AccuseDemande { reponse }
            }
            S_DISSUASION => {
                let ctm = match r.u8()? {
                    0 => None,
                    1 => Some(r.pos()?),
                    _ => return Err(Invalid),
                };
                let (garnison, carburant) = (r.u16()?, r.f32()?);
                if !(carburant.is_finite() && carburant >= 0.0) {
                    return Err(Invalid);
                }
                let k = usize::from(r.u8()?);
                if k > crate::catalogue::MAX_SNLE {
                    return Err(Invalid);
                }
                let missiles = (0..k).map(|_| r.u16()).collect::<Result<Vec<_>>>()?;
                let k = usize::from(r.u8()?);
                if k > MAX_TIRS {
                    return Err(Invalid);
                }
                let mut tirs = Vec::with_capacity(k);
                for _ in 0..k {
                    let (snle, depart, arrivee) = (r.u8()?, r.u64()?, r.u64()?);
                    let n = usize::from(r.u8()?);
                    if n == 0 || n > crate::catalogue::MAX_TETES || arrivee < depart {
                        return Err(Invalid);
                    }
                    let cibles = (0..n).map(|_| r.pos()).collect::<Result<Vec<_>>>()?;
                    tirs.push(TirBalistiqueVue { snle, cibles, depart, arrivee });
                }
                ServerMessage::Dissuasion(EtatDissuasion { ctm, garnison, carburant, missiles, tirs })
            }
            S_DEGATS => {
                let tick = r.u64()?;
                let n = r.count()?;
                if n == 0 || n > MAX_TILES_DEGATS {
                    return Err(Invalid);
                }
                let mut tiles: Vec<DegatsTile> = Vec::with_capacity(n);
                for _ in 0..n {
                    let tile = r.tile()?;
                    // Strict : tiles croissantes.
                    if tiles.last().is_some_and(|t| t.tile >= tile) {
                        return Err(Invalid);
                    }
                    // Quatre bâtiments par octet : pas `count`, qui en veut un par octet restant.
                    let k = usize::try_from(r.varint()?).map_err(|_| Invalid)?;
                    if k > MAX_BATIMENTS_TILE || 2 * k.div_ceil(4) > r.remaining() {
                        return Err(Invalid);
                    }
                    let etats = lire_2bits(&mut r, k)?;
                    let feux = lire_2bits(&mut r, k)?;
                    // Strict : un feu vaut au plus « brûlé ».
                    if feux.iter().any(|&f| f > BATIMENT_BRULE) {
                        return Err(Invalid);
                    }
                    tiles.push(DegatsTile { tile, etats, feux });
                }
                ServerMessage::Degats { tick, tiles }
            }
            S_REJECTED => ServerMessage::Rejected { reason: RejectReason::from_u8(r.u8()?)? },
            S_STATE => {
                let (tick, joueurs, cadence) = (r.u64()?, r.u16()?, r.u8()?);
                if !(1..=CADENCE_PLEINE).contains(&cadence) {
                    return Err(Invalid);
                }
                ServerMessage::State { tick, joueurs, cadence }
            }
            S_ZOMBIES => {
                let (tick, ancre, total) = (r.u64()?, r.tile()?, r.u32()?);
                let retraits = lire_numeros(&mut r, |_, n| Ok(n))?;
                let poses =
                    lire_numeros(&mut r, |r, n| Ok(Pose { n, d: [r.i16()?, r.i16()?], cap: r.u8()?, ve: r.u8()? }))?;
                let corrections = lire_numeros(&mut r, |r, n| {
                    Ok(Correction { n, d: [r.u8()? as i8, r.u8()? as i8], cap: r.u8()?, ve: r.u8()? })
                })?;
                ServerMessage::Zombies { tick, ancre, total, retraits, poses, corrections }
            }
            S_DENSITES => {
                let tick = r.u64()?;
                let n = r.count()?;
                let mut tiles = Vec::with_capacity(n);
                for _ in 0..n {
                    let tile = r.tile()?;
                    let mode = r.u8()?;
                    let niveaux = match mode {
                        MODE_PLEIN => r.slice(CASES_DENSITE * CASES_DENSITE)?.to_vec(),
                        MODE_CREUX => {
                            let cases = r.count()?;
                            let mut niveaux = vec![0u8; CASES_DENSITE * CASES_DENSITE];
                            let mut suivante = 0u64;
                            for _ in 0..cases {
                                let k = suivante.checked_add(r.varint()?).ok_or(Invalid)?;
                                let v = r.u8()?;
                                // Case hors de la tile, ou niveau nul (il ne s'écrit pas) : refusé.
                                if k >= niveaux.len() as u64 || v == 0 {
                                    return Err(Invalid);
                                }
                                niveaux[k as usize] = v;
                                suivante = k + 1;
                            }
                            niveaux
                        }
                        _ => return Err(Invalid),
                    };
                    let d = DensiteTile { tile, niveaux };
                    // Le mode doit être celui que l'encodeur aurait choisi : une seule écriture.
                    if d.plein() != (mode == MODE_PLEIN) {
                        return Err(Invalid);
                    }
                    tiles.push(d);
                }
                ServerMessage::Densites { tick, tiles }
            }
            S_UNITES => {
                let tick = r.u64()?;
                let n = r.count()?;
                if n > MAX_UNITES_VUES {
                    return Err(Invalid);
                }
                let mut unites = Vec::with_capacity(n / 8);
                let mut suivant = 0u64;
                for _ in 0..n {
                    let numero = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                    let numero = u32::try_from(numero).map_err(|_| Invalid)?;
                    suivant = u64::from(numero) + 1;
                    let genre = r.u16()?;
                    let pos = r.pos()?;
                    let cap = r.u8()?;
                    let d = r.u8()?;
                    if d & 0x3F & !(U_TOUS | U_MUNITIONS | U_TOURELLE | U_SANTE) != 0 {
                        return Err(Invalid);
                    }
                    let but = if d & 0x80 != 0 { Some(r.pos()?) } else { None };
                    let vehicule = if d & 0x40 != 0 {
                        Some(EtatVehicule { carburant: r.u8()?, passagers: r.u8()?, perte: r.u8()? })
                    } else {
                        None
                    };
                    let mut munitions = [None; ARMES_VUES];
                    if d & U_MUNITIONS != 0 {
                        let n = usize::from(r.u8()?);
                        if !(1..=ARMES_VUES).contains(&n) {
                            return Err(Invalid);
                        }
                        for m in munitions.iter_mut().take(n) {
                            *m = Some(r.u8()?);
                        }
                    }
                    let tourelle = if d & U_TOURELLE != 0 { Some(r.u8()?) } else { None };
                    let sante = if d & U_SANTE != 0 {
                        let [fatigue, moral, faim, soif, usure, experience, etat] = r.bytes::<7>()?;
                        Some(SanteVue { fatigue, moral, faim, soif, usure, experience, etat })
                    } else {
                        None
                    };
                    unites.push(UniteVue {
                        numero,
                        genre,
                        pos,
                        cap,
                        drapeaux: d & U_TOUS,
                        but,
                        vehicule,
                        munitions,
                        tourelle,
                        sante,
                    });
                }
                let n = r.count()?;
                if n > MAX_AERONEFS_VUS {
                    return Err(Invalid);
                }
                let mut aeronefs = Vec::with_capacity(n / 8);
                let mut suivant = 0u64;
                for _ in 0..n {
                    let numero = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                    let numero = u32::try_from(numero).map_err(|_| Invalid)?;
                    suivant = u64::from(numero) + 1;
                    let genre = r.u16()?;
                    let pos = r.pos()?;
                    let hauteur = r.u16()?;
                    let cap = r.u8()?;
                    let d = r.u8()?;
                    let phase = PhaseVol::decode(d & A_PHASE)?;
                    let carburant = r.u8()?;
                    let passagers = r.u8()?;
                    let emport = r.u8()?;
                    let chargement = r.u8()?;
                    if usize::from(chargement) >= crate::catalogue::MAX_CHARGEMENTS {
                        return Err(Invalid);
                    }
                    let munitions = r.u8()?;
                    let f = r.u8()?;
                    let fret = match f & 0x7f {
                        0 => None,
                        x if x & 0x50 == 0x10 => {
                            Some(FretVue { etape: EtapeFret::decode(x & 0x0f)?, navette: x & 0x20 != 0 })
                        }
                        _ => return Err(Invalid),
                    };
                    let but = if d & 0x80 != 0 { Some(r.pos()?) } else { None };
                    let patrouille = if d & 0x40 != 0 { Some(lire_patrouille(&mut r)?) } else { None };
                    let frappe = if d & A_FRAPPE != 0 { Some((r.pos()?, r.pos()?)) } else { None };
                    let emplacement = if d & A_EMPLACEMENT != 0 {
                        Some(u32::try_from(r.varint()?).map_err(|_| Invalid)?)
                    } else {
                        None
                    };
                    let pont =
                        if f & 0x80 != 0 { Some(u32::try_from(r.varint()?).map_err(|_| Invalid)?) } else { None };
                    aeronefs.push(AeronefVue {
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
                    });
                }
                let n = r.count()?;
                if n > MAX_NAVIRES_VUS {
                    return Err(Invalid);
                }
                let mut navires = Vec::with_capacity(n / 8);
                let mut suivant = 0u64;
                for _ in 0..n {
                    let numero = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                    let numero = u32::try_from(numero).map_err(|_| Invalid)?;
                    suivant = u64::from(numero) + 1;
                    let genre = r.u16()?;
                    let pos = r.pos()?;
                    let cap = r.u8()?;
                    let d = r.u8()?;
                    if d & 0x1e != 0 {
                        return Err(Invalid);
                    }
                    let unites = u16::try_from(r.varint()?).map_err(|_| Invalid)?;
                    let embarcations = r.u8()?;
                    let tonnes = u32::try_from(r.varint()?).map_err(|_| Invalid)?;
                    let rang = u16::try_from(r.varint()?).map_err(|_| Invalid)?;
                    let but = if d & 0x80 != 0 { Some(r.pos()?) } else { None };
                    let patrouille = if d & 0x40 != 0 { Some(lire_patrouille(&mut r)?) } else { None };
                    let navette = if d & 0x20 != 0 {
                        let navire = u32::try_from(r.varint()?).map_err(|_| Invalid)?;
                        Some(NavetteVue { navire, etape: EtapeNavette::depuis(r.u8()?).ok_or(Invalid)? })
                    } else {
                        None
                    };
                    navires.push(NavireVue {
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
                    });
                }
                let n = r.count()?;
                if n > MAX_TIRS_VUS {
                    return Err(Invalid);
                }
                let mut tirs = Vec::with_capacity(n / 8);
                for _ in 0..n {
                    let de = r.pos()?;
                    let vers = [r.i16()?, r.i16()?];
                    if vers.iter().any(|v| !(-32_000..=32_000).contains(v)) {
                        return Err(Invalid);
                    }
                    let abat = match r.u8()? {
                        0 => false,
                        1 => true,
                        _ => return Err(Invalid),
                    };
                    let arme = r.u16()?;
                    let munition = r.u8()?;
                    if usize::from(munition) >= crate::catalogue::MAX_MUNITIONS_ARME {
                        return Err(Invalid);
                    }
                    let hauteur = r.u8()?;
                    tirs.push(TirVue { de, vers, abat, arme, munition, hauteur });
                }
                let n = r.count()?;
                if n > MAX_EXPLOSIONS_VUES {
                    return Err(Invalid);
                }
                let mut explosions = Vec::with_capacity(n / 8);
                for _ in 0..n {
                    let (pos, rayon) = (r.pos()?, r.u16()?);
                    let incendiaire = match r.u8()? {
                        0 => false,
                        1 => true,
                        _ => return Err(Invalid),
                    };
                    explosions.push(ExplosionVue { pos, rayon, incendiaire });
                }
                let n = r.count()?;
                if n > MAX_MUNITIONS_VUES {
                    return Err(Invalid);
                }
                let mut munitions = Vec::with_capacity(n / 8);
                let mut suivant = 0u64;
                for _ in 0..n {
                    let numero = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                    let numero = u32::try_from(numero).map_err(|_| Invalid)?;
                    suivant = u64::from(numero) + 1;
                    let (bombe, pos, hauteur, cap) = (r.u16()?, r.pos()?, r.u16()?, r.u8()?);
                    let tireur = u32::try_from(r.varint()?).map_err(|_| Invalid)?;
                    let (but, reste) = (r.pos()?, r.u16()?);
                    munitions.push(MunitionVue { numero, bombe, pos, hauteur, cap, tireur, but, reste });
                }
                let n = r.count()?;
                if n > MAX_PLATEFORMES_VUES {
                    return Err(Invalid);
                }
                let mut plateformes = Vec::with_capacity(n / 8);
                let mut suivant = 0u64;
                for _ in 0..n {
                    let numero = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                    let numero = u32::try_from(numero).map_err(|_| Invalid)?;
                    suivant = u64::from(numero) + 1;
                    let (pos, hauteur, ressource) = (r.pos()?, r.u16()?, r.u16()?);
                    plateformes.push(PlateformeVue { numero, pos, hauteur, ressource });
                }
                let n = r.count()?;
                if n > MAX_BATIMENTS_VUS {
                    return Err(Invalid);
                }
                let mut batiments: Vec<BatimentVue> = Vec::with_capacity(n / 8);
                for _ in 0..n {
                    let (tile, batiment) = (r.tile()?, r.varint()?);
                    if batiments.last().is_some_and(|p| (p.tile, p.batiment) >= (tile, batiment)) {
                        return Err(Invalid);
                    }
                    let k = r.count()?;
                    if k > MAX_OCCUPANTS_VUS {
                        return Err(Invalid);
                    }
                    let mut occupants = Vec::with_capacity(k / 8);
                    let mut suivant = 0u64;
                    for _ in 0..k {
                        let numero = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                        let numero = u32::try_from(numero).map_err(|_| Invalid)?;
                        suivant = u64::from(numero) + 1;
                        occupants.push(numero);
                    }
                    let zombies = u32::try_from(r.varint()?).map_err(|_| Invalid)?;
                    batiments.push(BatimentVue { tile, batiment, occupants, zombies });
                }
                ServerMessage::Unites {
                    tick,
                    unites,
                    aeronefs,
                    navires,
                    tirs,
                    explosions,
                    munitions,
                    plateformes,
                    batiments,
                }
            }
            S_FEUX => {
                let tick = r.u64()?;
                let n = r.count()?;
                if n > MAX_TILES_FEUX {
                    return Err(Invalid);
                }
                let mut tiles: Vec<FeuTile> = Vec::with_capacity(n / 8);
                for _ in 0..n {
                    let tile = r.tile()?;
                    if tiles.last().is_some_and(|p| p.tile >= tile) {
                        return Err(Invalid);
                    }
                    let en_feu = lire_plages(&mut r)?;
                    let brulees = lire_plages(&mut r)?;
                    tiles.push(FeuTile { tile, en_feu, brulees });
                }
                ServerMessage::Feux { tick, tiles }
            }
            S_CONSTRUCTIONS => {
                let tick = r.u64()?;
                let n = r.count()?;
                if n > MAX_TILES_CONSTRUCTIONS {
                    return Err(Invalid);
                }
                let mut tiles: Vec<ConstructionsTile> = Vec::with_capacity(n / 8);
                for _ in 0..n {
                    let tile = r.tile()?;
                    if tiles.last().is_some_and(|p| p.tile >= tile) {
                        return Err(Invalid);
                    }
                    // Une construction tient au moins en 11 octets.
                    let k = r.count()?;
                    let mut liste = Vec::with_capacity(k / 11);
                    let mut suivant = 0u64;
                    for _ in 0..k {
                        let numero = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                        let numero = u32::try_from(numero).map_err(|_| Invalid)?;
                        suivant = u64::from(numero) + 1;
                        let genre = r.u16()?;
                        let mut local = [0.0; 2];
                        for l in &mut local {
                            let v = r.i16()?;
                            if !(-32_000..=31_999).contains(&v) {
                                return Err(Invalid);
                            }
                            *l = f32::from(v) / 64.0;
                        }
                        let (cap, niveau, avancement, drapeaux) = (r.u8()?, r.u8()?, r.u8()?, r.u8()?);
                        let valide = niveau < crate::catalogue::MAX_NIVEAUX
                            && drapeaux & !(C_MATERIAUX | C_BATISSEURS | C_OCCUPEE | C_BLOQUE) == 0
                            && (avancement < BATIE || drapeaux == 0);
                        if !valide {
                            return Err(Invalid);
                        }
                        liste.push(ConstructionVue { numero, genre, local, cap, niveau, avancement, drapeaux });
                    }
                    // Un manque tient au moins en 7 octets ; il désigne un chantier de la liste.
                    let k = r.count()?;
                    if k > MAX_MANQUES_TILE {
                        return Err(Invalid);
                    }
                    let mut manques: Vec<ManqueChantier> = Vec::with_capacity(k / 7);
                    let mut suivant = 0u64;
                    for _ in 0..k {
                        let numero = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                        let numero = u32::try_from(numero).map_err(|_| Invalid)?;
                        suivant = u64::from(numero);
                        let (ressource, quantite) = (r.u16()?, r.f32()?);
                        let croissant = manques
                            .last()
                            .is_none_or(|p: &ManqueChantier| (p.numero, p.ressource) < (numero, ressource));
                        let chantier = liste
                            .binary_search_by_key(&numero, |c| c.numero)
                            .is_ok_and(|i| liste[i].avancement < BATIE);
                        if !(quantite.is_finite() && quantite > 0.0) || !croissant || !chantier {
                            return Err(Invalid);
                        }
                        manques.push(ManqueChantier { numero, ressource, quantite });
                    }
                    tiles.push(ConstructionsTile { tile, liste, manques });
                }
                ServerMessage::Constructions { tick, tiles }
            }
            S_DEPOTS => {
                let tick = r.u64()?;
                let n = r.count()?;
                if n > MAX_DEPOTS_VUS {
                    return Err(Invalid);
                }
                let mut depots: Vec<DepotVue> = Vec::with_capacity(n);
                let mut suivant = 0u64;
                for _ in 0..n {
                    let numero = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                    let numero = u32::try_from(numero).map_err(|_| Invalid)?;
                    suivant = u64::from(numero) + 1;
                    let pos = r.pos()?;
                    let rayon = r.f32()?;
                    if !(rayon.is_finite() && rayon >= 0.0) || rayon.to_bits() == (-0.0f32).to_bits() {
                        return Err(Invalid);
                    }
                    let (mairie, navire) = match r.u8()? {
                        0 => (false, None),
                        1 => (true, None),
                        2 => (false, Some(u32::try_from(r.varint()?).map_err(|_| Invalid)?)),
                        _ => return Err(Invalid),
                    };
                    let k = r.count()?;
                    if k > MAX_STOCKS_DEPOT {
                        return Err(Invalid);
                    }
                    let mut stocks: Vec<(u16, f32)> = Vec::with_capacity(k);
                    for _ in 0..k {
                        let ressource = r.u16()?;
                        let quantite = r.f32()?;
                        let valide = quantite.is_finite()
                            && quantite >= 0.0
                            && quantite.to_bits() != (-0.0f32).to_bits()
                            && stocks.last().is_none_or(|(p, _)| *p < ressource);
                        if !valide {
                            return Err(Invalid);
                        }
                        stocks.push((ressource, quantite));
                    }
                    depots.push(DepotVue { numero, pos, rayon, stocks, mairie, navire });
                }
                ServerMessage::Depots { tick, depots }
            }
            S_CORPS => {
                let tick = r.u64()?;
                let n = r.count()?;
                if n > MAX_TILES_CORPS {
                    return Err(Invalid);
                }
                let mut tiles: Vec<CorpsTile> = Vec::with_capacity(n / 8);
                for _ in 0..n {
                    let tile = r.tile()?;
                    if tiles.last().is_some_and(|p| p.tile >= tile) {
                        return Err(Invalid);
                    }
                    // Une case tient au moins en deux octets.
                    let k = r.count()?;
                    if k > CASES_CORPS * CASES_CORPS {
                        return Err(Invalid);
                    }
                    let mut cases = Vec::with_capacity(k / 2);
                    let mut suivant = 0u64;
                    for _ in 0..k {
                        let case = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                        if case >= (CASES_CORPS * CASES_CORPS) as u64 {
                            return Err(Invalid);
                        }
                        suivant = case + 1;
                        let nombre = r.varint()?.checked_add(1).and_then(|c| u16::try_from(c).ok()).ok_or(Invalid)?;
                        cases.push((case as u16, nombre));
                    }
                    tiles.push(CorpsTile { tile, cases });
                }
                ServerMessage::Corps { tick, tiles }
            }
            S_CARGAISONS => {
                let tick = r.u64()?;
                let n = r.count()?;
                if n > MAX_SUIVIES {
                    return Err(Invalid);
                }
                let mut cargaisons = Vec::with_capacity(n);
                let mut suivant = 0u64;
                for _ in 0..n {
                    let numero = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                    let numero = u32::try_from(numero).map_err(|_| Invalid)?;
                    suivant = u64::from(numero) + 1;
                    let k = r.count()?;
                    if k > MAX_LOTS {
                        return Err(Invalid);
                    }
                    let mut lots: Vec<(u16, f32)> = Vec::with_capacity(k);
                    for _ in 0..k {
                        let ressource = r.u16()?;
                        let q = quantite(&mut r)?;
                        if lots.last().is_some_and(|(p, _)| *p >= ressource) {
                            return Err(Invalid);
                        }
                        lots.push((ressource, q));
                    }
                    cargaisons.push(CargaisonVue { numero, lots });
                }
                ServerMessage::Cargaisons { tick, cargaisons }
            }
            S_PASSAGERS => {
                let tick = r.u64()?;
                let n = r.count()?;
                if n > MAX_SUIVIES {
                    return Err(Invalid);
                }
                let mut vehicules = Vec::with_capacity(n);
                let mut suivant = 0u64;
                for _ in 0..n {
                    let numero = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                    let numero = u32::try_from(numero).map_err(|_| Invalid)?;
                    suivant = u64::from(numero) + 1;
                    let k = r.count()?;
                    if k > MAX_PASSAGERS_VUS {
                        return Err(Invalid);
                    }
                    let mut unites = Vec::with_capacity(k);
                    let mut s = 0u64;
                    for _ in 0..k {
                        let p = s.checked_add(r.varint()?).ok_or(Invalid)?;
                        let p = u32::try_from(p).map_err(|_| Invalid)?;
                        s = u64::from(p) + 1;
                        unites.push(PassagerVue { numero: p, genre: r.u16()?, etat: r.u8()? });
                    }
                    vehicules.push(PassagersVue { numero, unites });
                }
                ServerMessage::Passagers { tick, vehicules }
            }
            S_ACTIONS => {
                let tick = r.u64()?;
                let n = r.count()?;
                if n > MAX_ACTIONS {
                    return Err(Invalid);
                }
                let mut unites = Vec::with_capacity(n);
                let mut suivant = 0u64;
                for _ in 0..n {
                    let numero = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                    let numero = u32::try_from(numero).map_err(|_| Invalid)?;
                    suivant = u64::from(numero) + 1;
                    let (genre, part) = action(&mut r)?;
                    unites.push(ActionVue { numero, genre, part });
                }
                let n = r.count()?;
                if n > MAX_ACTIONS {
                    return Err(Invalid);
                }
                let mut zones = Vec::with_capacity(n);
                for _ in 0..n {
                    let pos = r.pos()?;
                    let (genre, part) = action(&mut r)?;
                    zones.push(ZoneActive { pos, genre, part });
                }
                ServerMessage::Actions { tick, unites, zones }
            }
            S_ALERTES => {
                let tick = r.u64()?;
                let n = r.count()?;
                if n > MAX_ALERTES {
                    return Err(Invalid);
                }
                let mut alertes: Vec<AlerteVue> = Vec::with_capacity(n);
                for _ in 0..n {
                    let unite = u32::try_from(r.varint()?).map_err(|_| Invalid)?;
                    let genre = *GenreAlerte::TOUS.get(usize::from(r.u8()?)).ok_or(Invalid)?;
                    let (pos, depuis) = (r.pos()?, r.u64()?);
                    if alertes.last().is_some_and(|p| (p.unite, p.genre) >= (unite, genre)) {
                        return Err(Invalid);
                    }
                    alertes.push(AlerteVue { unite, genre, pos, depuis });
                }
                ServerMessage::Alertes { tick, alertes }
            }
            S_POSITIONS => {
                let tick = r.u64()?;
                let groupes = r.count()?;
                if groupes > MAX_POSITIONS {
                    return Err(Invalid);
                }
                let mut positions: Vec<PositionVue> = Vec::new();
                let mut prec: Option<TileId> = None;
                for _ in 0..groupes {
                    let tile = r.tile()?;
                    if prec.is_some_and(|t| t >= tile) {
                        return Err(Invalid);
                    }
                    prec = Some(tile);
                    let n = usize::try_from(r.varint()?).map_err(|_| Invalid)?.checked_add(1).ok_or(Invalid)?;
                    if positions.len().saturating_add(n) > MAX_POSITIONS {
                        return Err(Invalid);
                    }
                    let mut suivant = 0u64;
                    for _ in 0..n {
                        let numero = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                        let numero = u32::try_from(numero).map_err(|_| Invalid)?;
                        suivant = u64::from(numero) + 1;
                        let g = r.varint()?;
                        let genre = u16::try_from(g >> 2).map_err(|_| Invalid)?;
                        let sorte = match g & 3 {
                            0 => Sorte::Unite,
                            1 => Sorte::Aeronef,
                            2 => Sorte::Navire,
                            _ => return Err(Invalid),
                        };
                        let case = [r.u8()?, r.u8()?];
                        positions.push(PositionVue { numero, genre, sorte, tile, case });
                    }
                }
                ServerMessage::Positions { tick, positions }
            }
            S_CONTROLE => {
                let tick = r.u64()?;
                let bilan = Bilan { elimines: r.varint()?, incineres: r.varint()?, restants: r.varint()? };
                let n = r.count()?;
                if n > MAX_COMMUNES_CONTROLE {
                    return Err(Invalid);
                }
                let mut communes = Vec::with_capacity(n);
                let mut suivant = 0u64;
                for _ in 0..n {
                    let code = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                    let code = u32::try_from(code).map_err(|_| Invalid)?;
                    suivant = u64::from(code) + 1;
                    let zombies = u32::try_from(r.varint()?).map_err(|_| Invalid)?;
                    let corps = u32::try_from(r.varint()?).map_err(|_| Invalid)?;
                    let drapeaux = r.u8()?;
                    if drapeaux & !3 != 0 {
                        return Err(Invalid);
                    }
                    communes.push(EtatCommune {
                        code,
                        zombies,
                        corps,
                        mairie: drapeaux & 1 != 0,
                        incinerateur: drapeaux & 2 != 0,
                    });
                }
                ServerMessage::Controle { tick, bilan, communes }
            }
            S_ACCUSE_POSE => {
                let (jeton, elements) = (r.u16()?, r.u16()?);
                let k = r.count()?;
                if elements == 0 || usize::from(elements) > MAX_ELEMENTS_POSE || k > usize::from(elements) {
                    return Err(Invalid);
                }
                let mut refus: Vec<(u16, RefusChantier)> = Vec::with_capacity(k);
                for _ in 0..k {
                    let rang = r.u16()?;
                    let raison = *RefusChantier::TOUS.get(usize::from(r.u8()?)).ok_or(Invalid)?;
                    if rang >= elements || refus.last().is_some_and(|p| p.0 >= rang) {
                        return Err(Invalid);
                    }
                    refus.push((rang, raison));
                }
                ServerMessage::AccusePose { jeton, elements, refus }
            }
            S_ORGANIGRAMME => {
                let tick = r.u64()?;
                let k = r.count()?;
                if k > MAX_FORMATIONS_VUES {
                    return Err(Invalid);
                }
                let numeros = lire_suite(&mut r, k)?;
                let mut formations = Vec::with_capacity(k);
                for n in numeros {
                    formations.push(lire_formation(&mut r, n)?);
                }
                ServerMessage::Organigramme { tick, formations }
            }
            S_ITINERAIRES => {
                let tick = r.u64()?;
                let n = r.count()?;
                if n > MAX_SUIVIES {
                    return Err(Invalid);
                }
                let mut itineraires = Vec::with_capacity(n);
                let mut suivant = 0u64;
                for _ in 0..n {
                    let numero = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                    let numero = u32::try_from(numero).map_err(|_| Invalid)?;
                    suivant = u64::from(numero) + 1;
                    let etat = match r.u8()? {
                        0 => EtatItineraire::Aucun,
                        1 => EtatItineraire::Calcul,
                        2 => EtatItineraire::Pret,
                        3 => EtatItineraire::Echec,
                        _ => return Err(Invalid),
                    };
                    let mut points = Vec::new();
                    if etat == EtatItineraire::Pret {
                        // Un point tient au moins en trois octets.
                        let k = r.count()?;
                        if k == 0 || k > MAX_POINTS_ITINERAIRE {
                            return Err(Invalid);
                        }
                        points.reserve(k / 3);
                        let mut prec: Option<[i64; 2]> = None;
                        for _ in 0..k {
                            let e = [r.svarint()?, r.svarint()?];
                            let d = match prec {
                                None => e,
                                Some(o) => {
                                    if e.iter().any(|x| x.unsigned_abs() > MAX_ECART_ITINERAIRE.unsigned_abs()) {
                                        return Err(Invalid);
                                    }
                                    [o[0] + e[0], o[1] + e[1]]
                                }
                            };
                            let pos = depuis_decimetres(d).ok_or(Invalid)?;
                            points.push(PointItineraire { pos, vitesse: r.u8()? });
                            prec = Some(d);
                        }
                    }
                    itineraires.push(ItineraireVue { numero, etat, points });
                }
                ServerMessage::Itineraires { tick, itineraires }
            }
            S_COMPTES => {
                let tick = r.u64()?;
                // Une entrée tient au moins en trois octets (écart de colonne, de ligne, niveau).
                let n = r.count()?;
                let mut tiles: Vec<(TileId, u8)> = Vec::with_capacity(n / 3);
                for _ in 0..n {
                    let t = match tiles.last() {
                        None => r.tile()?,
                        Some(&(p, _)) => {
                            let dx = i64::try_from(r.varint()?).map_err(|_| Invalid)?;
                            let ix = i32::try_from(i64::from(p.ix) + dx).map_err(|_| Invalid)?;
                            let iy = if dx == 0 {
                                let dy = i64::try_from(r.varint()?).map_err(|_| Invalid)?;
                                i32::try_from(i64::from(p.iy) + dy + 1).map_err(|_| Invalid)?
                            } else {
                                i32::try_from(r.svarint()?).map_err(|_| Invalid)?
                            };
                            TileId { ix, iy }
                        }
                    };
                    tiles.push((t, r.u8()?));
                }
                ServerMessage::Comptes { tick, tiles }
            }
            _ => return Err(Invalid),
        };
        r.finish()?;
        Ok(m)
    }
}

/// Numéros strictement croissants : nombre, puis l'écart de chacun au numéro suivant
/// le précédent (une seule écriture possible).
fn ecrire_suite(w: &mut Writer, numeros: impl ExactSizeIterator<Item = u32>) {
    w.varint(numeros.len() as u64);
    let mut suivant = 0u64;
    for n in numeros {
        w.varint(u64::from(n).saturating_sub(suivant));
        suivant = u64::from(n) + 1;
    }
}

/// Quantité d'une ressource : finie, positive ou nulle, jamais −0.
fn quantite(r: &mut Reader) -> Result<f32> {
    let q = r.f32()?;
    if q.is_finite() && q >= 0.0 && q.to_bits() != (-0.0f32).to_bits() { Ok(q) } else { Err(Invalid) }
}

/// Lit `k` numéros écrits par [`ecrire_suite`].
fn lire_suite(r: &mut Reader, k: usize) -> Result<Vec<u32>> {
    let mut v = Vec::with_capacity(k);
    let mut suivant = 0u64;
    for _ in 0..k {
        let n = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
        v.push(u32::try_from(n).map_err(|_| Invalid)?);
        suivant = n + 1;
    }
    Ok(v)
}

/// Liste à numéros croissants : nombre, puis pour chaque élément l'écart au
/// numéro suivant le précédent (une seule écriture possible), puis la charge.
/// Les numéros doivent être strictement croissants (le serveur les trie).
fn ecrire_numeros<T>(
    w: &mut Writer,
    elements: impl ExactSizeIterator<Item = (u16, T)>,
    charge: impl Fn(&mut Writer, T),
) {
    w.varint(elements.len() as u64);
    let mut suivant = 0u32;
    for (n, e) in elements {
        w.varint(u64::from(u32::from(n).saturating_sub(suivant)));
        charge(w, e);
        suivant = u32::from(n) + 1;
    }
}

/// Écrit une [`MeteoLocale`] (8 octets).
pub(crate) fn ecrire_meteo(w: &mut Writer, m: &MeteoLocale) {
    w.u8(m.vent[0] as u8);
    w.u8(m.vent[1] as u8);
    w.u8(m.rafales);
    w.u8(m.temperature as u8);
    w.u8(m.humidite);
    w.u8(m.nuages);
    w.u8(m.pluie);
    w.u8(m.neige);
}

/// Lit une [`MeteoLocale`] ; humidité et nébulosité au-delà de 100 % refusées.
pub(crate) fn lire_meteo(r: &mut Reader<'_>) -> Result<MeteoLocale> {
    let m = MeteoLocale {
        vent: [r.u8()? as i8, r.u8()? as i8],
        rafales: r.u8()?,
        temperature: r.u8()? as i8,
        humidite: r.u8()?,
        nuages: r.u8()?,
        pluie: r.u8()?,
        neige: r.u8()?,
    };
    if m.humidite > 100 || m.nuages > 100 {
        return Err(Invalid);
    }
    Ok(m)
}

fn lire_numeros<T>(r: &mut Reader<'_>, mut charge: impl FnMut(&mut Reader<'_>, u16) -> Result<T>) -> Result<Vec<T>> {
    let k = r.count()?;
    let mut v = Vec::with_capacity(k);
    let mut suivant = 0u64;
    for _ in 0..k {
        let n = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
        let n = u16::try_from(n).map_err(|_| Invalid)?;
        v.push(charge(r, n)?);
        suivant = u64::from(n) + 1;
    }
    Ok(v)
}

/// Réponse du serveur au premier message d'un client ; `heure` : heure UTC du
/// tick `tick` (ms depuis 1970) ; `vitesse` : vitesse du temps ; `camera` : où le placer
/// au départ ; `depart` : population de départ des tiles ; `catalogue` :
/// catalogue compilé, encodé ([`Catalogue::octets`](crate::catalogue::Catalogue::octets)) ;
/// `affichage` : affichage compilé ([`Affichage::octets`](crate::affichage::Affichage::octets)).
#[allow(clippy::too_many_arguments)]
pub fn handshake(
    first: &[u8],
    tick: u64,
    heure: i64,
    vitesse: u8,
    camera: Pos,
    depart: &Depart,
    catalogue: &[u8],
    affichage: &[u8],
) -> ServerMessage {
    match ClientMessage::decode(first) {
        Ok(ClientMessage::Hello { fingerprint }) if fingerprint == FINGERPRINT => ServerMessage::Welcome {
            tick,
            heure,
            vitesse,
            camera,
            depart: depart.clone(),
            catalogue: catalogue.to_vec(),
            affichage: affichage.to_vec(),
        },
        Ok(ClientMessage::Hello { .. }) => ServerMessage::Rejected { reason: RejectReason::Version },
        Ok(_) | Err(_) => ServerMessage::Rejected { reason: RejectReason::Invalid },
    }
}

/// Plages : nombre, puis pour chacune l'écart à la fin de la précédente (moins un, sauf
/// pour la première : son début) et sa longueur moins un. Une seule écriture possible.
fn ecrire_plages(w: &mut Writer, p: &Plages) {
    w.varint(p.0.len() as u64);
    let mut fin = 0;
    for (k, &(a, b)) in p.0.iter().enumerate() {
        w.varint(u64::from(if k == 0 { a } else { a - fin - 1 }));
        w.varint(u64::from(b - a - 1));
        fin = b;
    }
}

/// Strict : plages non vides, disjointes, jamais contiguës, dans la tile.
fn lire_plages(r: &mut Reader) -> Result<Plages> {
    let n = r.count()?;
    if n as u64 > u64::from(CASES_TILE).div_ceil(2) {
        return Err(Invalid);
    }
    let mut v = Vec::with_capacity(n.min(4096));
    let mut fin = 0u64;
    for k in 0..n {
        let ecart = r.varint()?;
        let a = if k == 0 { ecart } else { fin.checked_add(ecart).and_then(|x| x.checked_add(1)).ok_or(Invalid)? };
        let b = a.checked_add(r.varint()?).and_then(|x| x.checked_add(1)).ok_or(Invalid)?;
        if b > u64::from(CASES_TILE) {
            return Err(Invalid);
        }
        v.push((a as u32, b as u32));
        fin = b;
    }
    Ok(Plages(v))
}

/// Écrit une consigne : son genre ([`Consigne::genre`]), puis ses champs ; celle d'un ordre, et
/// celle d'une formation dans un instantané du serveur.
pub fn ecrire_consigne(w: &mut Writer, consigne: &Consigne) {
    w.u8(consigne.genre());
    match consigne {
        Consigne::Tenir | Consigne::Debarquer | Consigne::Detacher => {}
        Consigne::Rejoindre { but } => w.pos(*but),
        Consigne::Embarquer { vehicule } => w.varint(u64::from(*vehicule)),
        Consigne::Entrer { tile, batiment } => {
            w.tile(*tile);
            w.varint(*batiment);
        }
        Consigne::Patrouiller(p) => ecrire_patrouille(w, p),
        Consigne::Frapper { de, a } | Consigne::Larguer { de, a } => {
            w.pos(*de);
            w.pos(*a);
        }
        Consigne::Construire { elements, jeton } => {
            w.u16(*jeton);
            w.varint(elements.len() as u64);
            for e in elements {
                w.u16(e.construction);
                w.pos(e.pos);
                w.u8(e.cap);
                w.u8(e.niveau);
            }
        }
        Consigne::Approvisionner { zone } | Consigne::Batir { zone } | Consigne::Decontaminer { zone } => w.pos(*zone),
        Consigne::Ravitailler { unite, depot } => {
            w.varint(u64::from(*unite));
            w.varint(u64::from(*depot));
        }
        Consigne::Incinerer { site } => w.varint(u64::from(*site)),
        Consigne::MissionDeFeu { centre, rayon, coups } => {
            w.pos(*centre);
            w.u16(*rayon);
            w.u16(*coups);
        }
        Consigne::Charger { depot, ressource, quantite, vers, navette: _ } => {
            w.varint(u64::from(*depot));
            w.u16(*ressource);
            w.f32(*quantite);
            match vers {
                Destination::Depot(n) => {
                    w.u8(VERS_DEPOT);
                    w.varint(u64::from(*n));
                }
                Destination::Point(p) => {
                    w.u8(VERS_POINT);
                    w.pos(*p);
                }
                Destination::Unite(n) => {
                    w.u8(VERS_UNITE);
                    w.varint(u64::from(*n));
                }
            }
        }
        Consigne::Rattacher { formation } => w.varint(u64::from(*formation)),
        Consigne::Transborder { navire, plage } => {
            w.varint(u64::from(*navire));
            w.pos(*plage);
        }
        Consigne::NavetteLargage { depot, ressources, de, a } => {
            w.varint(u64::from(*depot));
            w.varint(ressources.len() as u64);
            for x in ressources {
                w.u16(*x);
            }
            w.pos(*de);
            w.pos(*a);
        }
        Consigne::Armer { chargement } => w.u8(*chargement),
    }
}

/// Lit ce qu'écrit [`ecrire_consigne`] (strict).
pub fn lire_consigne(r: &mut Reader) -> Result<Consigne> {
    let numero = |r: &mut Reader| u32::try_from(r.varint()?).map_err(|_| Invalid);
    Ok(match r.u8()? {
        CONSIGNE_TENIR => Consigne::Tenir,
        CONSIGNE_REJOINDRE => Consigne::Rejoindre { but: r.pos()? },
        CONSIGNE_EMBARQUER => Consigne::Embarquer { vehicule: numero(r)? },
        CONSIGNE_DEBARQUER => Consigne::Debarquer,
        CONSIGNE_ENTRER => Consigne::Entrer { tile: r.tile()?, batiment: r.varint()? },
        CONSIGNE_PATROUILLER => Consigne::Patrouiller(lire_patrouille(r)?),
        CONSIGNE_FRAPPER => Consigne::Frapper { de: r.pos()?, a: r.pos()? },
        CONSIGNE_CONSTRUIRE => {
            let jeton = r.u16()?;
            let k = r.count()?;
            if k == 0 || k > MAX_ELEMENTS_POSE {
                return Err(Invalid);
            }
            let mut elements = Vec::with_capacity(k);
            for _ in 0..k {
                let (construction, pos, cap, niveau) = (r.u16()?, r.pos()?, r.u8()?, r.u8()?);
                if niveau >= crate::catalogue::MAX_NIVEAUX {
                    return Err(Invalid);
                }
                elements.push(ElementPose { construction, pos, cap, niveau });
            }
            Consigne::Construire { elements, jeton }
        }
        CONSIGNE_APPROVISIONNER => Consigne::Approvisionner { zone: r.pos()? },
        CONSIGNE_BATIR => Consigne::Batir { zone: r.pos()? },
        CONSIGNE_DECONTAMINER => Consigne::Decontaminer { zone: r.pos()? },
        CONSIGNE_INCINERER => Consigne::Incinerer { site: numero(r)? },
        CONSIGNE_MISSION_DE_FEU => {
            let (centre, rayon, coups) = (r.pos()?, r.u16()?, r.u16()?);
            if rayon > RAYON_MISSION_MAX || coups == 0 {
                return Err(Invalid);
            }
            Consigne::MissionDeFeu { centre, rayon, coups }
        }
        CONSIGNE_LARGUER => Consigne::Larguer { de: r.pos()?, a: r.pos()? },
        CONSIGNE_RAVITAILLER => Consigne::Ravitailler { unite: numero(r)?, depot: numero(r)? },
        c @ (CONSIGNE_CHARGER | CONSIGNE_NAVETTE) => {
            let depot = numero(r)?;
            let ressource = r.u16()?;
            let quantite = quantite(r)?;
            let vers = match r.u8()? {
                VERS_DEPOT => Destination::Depot(numero(r)?),
                VERS_POINT => Destination::Point(r.pos()?),
                VERS_UNITE => Destination::Unite(numero(r)?),
                _ => return Err(Invalid),
            };
            Consigne::Charger { depot, ressource, quantite, vers, navette: c == CONSIGNE_NAVETTE }
        }
        CONSIGNE_DETACHER => Consigne::Detacher,
        CONSIGNE_RATTACHER => Consigne::Rattacher { formation: numero(r)? },
        CONSIGNE_TRANSBORDER => Consigne::Transborder { navire: numero(r)?, plage: r.pos()? },
        CONSIGNE_NAVETTE_LARGAGE => {
            let depot = numero(r)?;
            let k = r.count()?;
            if k > MAX_LOTS {
                return Err(Invalid);
            }
            let mut ressources: Vec<u16> = Vec::with_capacity(k);
            for _ in 0..k {
                let x = r.u16()?;
                if ressources.last().is_some_and(|p| *p >= x) {
                    return Err(Invalid);
                }
                ressources.push(x);
            }
            Consigne::NavetteLargage { depot, ressources, de: r.pos()?, a: r.pos()? }
        }
        CONSIGNE_ARMER => {
            let chargement = r.u8()?;
            if usize::from(chargement) >= crate::catalogue::MAX_CHARGEMENTS {
                return Err(Invalid);
            }
            Consigne::Armer { chargement }
        }
        _ => return Err(Invalid),
    })
}

/// Écrit une [`FormationVue`].
fn ecrire_formation(w: &mut Writer, f: &FormationVue) {
    w.u8(f.echelon as u8 | u8::from(f.propre) << 4 | u8::from(f.dissoute) << 5);
    let opt16 = |w: &mut Writer, x: Option<u16>| match x {
        None => w.u8(0),
        Some(x) => {
            w.u8(1);
            w.u16(x);
        }
    };
    opt16(w, f.modele);
    match f.parent {
        None => w.varint(0),
        Some(p) => w.varint(u64::from(p) + 1),
    }
    w.u8(f.ordinal);
    opt16(w, f.regiment);
    ecrire_plages(w, &f.membres);
    w.u8(f.consigne);
    match f.but {
        None => w.u8(0),
        Some(p) => {
            w.u8(1);
            w.pos(p);
        }
    }
    match f.navire {
        None => w.varint(0),
        Some(n) => w.varint(u64::from(n) + 1),
    }
}

/// Lit ce qu'écrit [`ecrire_formation`] (strict : une dissoute n'a ni membres, ni consigne,
/// ni but, ni navire ; jamais sa propre supérieure).
fn lire_formation(r: &mut Reader, numero: u32) -> Result<FormationVue> {
    let o = r.u8()?;
    if o & 0xC0 != 0 || o & 0x08 != 0 {
        return Err(Invalid);
    }
    let echelon = Echelon::depuis(o & 0x07).ok_or(Invalid)?;
    let (propre, dissoute) = (o & 0x10 != 0, o & 0x20 != 0);
    let opt16 = |r: &mut Reader| -> Result<Option<u16>> {
        match r.u8()? {
            0 => Ok(None),
            1 => Ok(Some(r.u16()?)),
            _ => Err(Invalid),
        }
    };
    let modele = opt16(r)?;
    let parent = match r.varint()? {
        0 => None,
        p => Some(u32::try_from(p - 1).map_err(|_| Invalid)?),
    };
    let ordinal = r.u8()?;
    let regiment = opt16(r)?;
    let membres = lire_numeros_plages(r)?;
    let consigne = r.u8()?;
    let but = match r.u8()? {
        0 => None,
        1 => Some(r.pos()?),
        _ => return Err(Invalid),
    };
    let navire = match r.varint()? {
        0 => None,
        n => Some(u32::try_from(n - 1).map_err(|_| Invalid)?),
    };
    if parent == Some(numero)
        || consigne > CONSIGNE_ARMER
        || (dissoute
            && (!membres.is_empty() || consigne != CONSIGNE_TENIR || but.is_some() || propre || navire.is_some()))
    {
        return Err(Invalid);
    }
    Ok(FormationVue {
        numero,
        modele,
        echelon,
        parent,
        ordinal,
        regiment,
        membres,
        consigne,
        but,
        propre,
        dissoute,
        navire,
    })
}

/// Plages de numéros d'unités ([`ecrire_plages`]) : [`MAX_PLAGES_MEMBRES`] plages au plus,
/// dans les `u32`.
fn lire_numeros_plages(r: &mut Reader) -> Result<Plages> {
    let n = r.count()?;
    if n > MAX_PLAGES_MEMBRES {
        return Err(Invalid);
    }
    let mut v = Vec::with_capacity(n);
    let mut fin = 0u64;
    for k in 0..n {
        let ecart = r.varint()?;
        let a = if k == 0 { ecart } else { fin.checked_add(ecart).and_then(|x| x.checked_add(1)).ok_or(Invalid)? };
        let b = a.checked_add(r.varint()?).and_then(|x| x.checked_add(1)).ok_or(Invalid)?;
        if b > u64::from(u32::MAX) {
            return Err(Invalid);
        }
        v.push((a as u32, b as u32));
        fin = b;
    }
    Ok(Plages(v))
}

fn ecrire_patrouille(w: &mut Writer, p: &Patrouille) {
    w.pos(p.centre);
    w.u16(p.rayon);
    w.u8(p.axe);
    w.u8(match p.forme {
        Forme::Cercle => 0,
        Forme::Huit => 1,
    });
}

/// Strict : rayon borné, forme connue, axe nul pour un cercle (une seule écriture).
fn lire_patrouille(r: &mut Reader) -> Result<Patrouille> {
    let (centre, rayon, axe) = (r.pos()?, r.u16()?, r.u8()?);
    let forme = match r.u8()? {
        0 if axe == 0 => Forme::Cercle,
        1 => Forme::Huit,
        _ => return Err(Invalid),
    };
    if !RAYON_PATROUILLE.contains(&rayon) {
        return Err(Invalid);
    }
    Ok(Patrouille { centre, rayon, axe, forme })
}
