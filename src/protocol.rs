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
//! ([`ServerMessage::Unites`]), en différences avec l'état précédent
//! ([`Ecarts`]) : une unité immobile ne coûte rien. Une unité à bord d'un
//! aéronef n'est pas envoyée : l'aéronef compte ses passagers.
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
//! point visé par la vue ([`ServerMessage::Meteo`]), quand elle change, et la prévision des
//! jours qui viennent avec elle ([`ServerMessage::Prevision`]).
//!
//! Le feu (A-06) : toutes les 2 s, l'état des tiles où il y a du feu, proches de
//! la vue, si elles ont changé depuis le dernier envoi ([`ServerMessage::Feux`]) :
//! cases en feu et cases brûlées, en plages de cases consécutives.
//!
//! Les constructions (CONSTRUCTIONS.md) : un joueur pose des chantiers par l'ordre
//! [`Consigne::Construire`], même sans unité : un élément, une ligne ou une part d'un
//! plan, en un seul ordre ; le serveur juge chaque élément et répond à son seul auteur
//! ([`ServerMessage::AccusePose`]). Des bâtisseurs les bâtissent ([`Consigne::Batir`]),
//! un véhicule logistique les approvisionne ([`Consigne::Approvisionner`]). Bâties, elles ont
//! une barre de vie, que leurs bâtisseurs réparent, et se démontent ([`Consigne::Demonter`]).
//! Toutes les 0,5 s, chaque client reçoit les constructions (chantiers compris, avec ce qui
//! leur manque) des tiles proches de sa vue qui ont changé ([`ServerMessage::Constructions`]),
//! et les dépôts proches quand leurs stocks changent ([`ServerMessage::Depots`]).
//!
//! Les corps (A-16) : comptés par case de 10 m, pas des entités. Toutes les 2 s,
//! chaque client reçoit le compte des tiles proches de sa vue qui ont changé
//! ([`ServerMessage::Corps`]) ; il dessine les tas lui-même, avec une graine,
//! comme les bâtiments.
//!
//! Un parcours (D-02) est un seul ordre ([`Consigne::Parcourir`]) : des points de passage à
//! rejoindre l'un après l'autre, une fois ou en boucle. Le client voit ceux qui restent avec
//! l'itinéraire des unités qu'il suit ([`ServerMessage::Itineraires`]).
//!
//! La logistique (G-03, D-03, D-05) : un véhicule qui a du fret reçoit l'ordre
//! [`Consigne::Charger`] (charger à un dépôt, décharger à un dépôt, en un point
//! ou auprès d'une unité, ou tout garder à bord). Le client reçoit la cargaison des unités qu'il suit
//! quand elle change ([`ServerMessage::Cargaisons`]), sa part emballée comprise
//! ([`Consigne::Emballer`], [`Consigne::Deballer`]), et, comme tous les autres,
//! les alertes communes ([`ServerMessage::Alertes`], D-04). Il peut demander où il reste d'une
//! ressource dans le monde entier ([`ClientMessage::Chercher`]), et quels transports attendent un ordre, ce que portent
//! les autres ([`ClientMessage::VoirTransports`]).
//!
//! Le dépannage (SYSTEMES, véhicules) : un dépanneur ramène un véhicule immobilisé à l'atelier
//! ([`Consigne::Depanner`]) ; qui remorque qui est dans l'état des véhicules ([`Attelage`]), la
//! réparation dans les actions en cours ([`GenreAction::Reparation`]).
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
//! Les joueurs se parlent (H-03) : ce que dit l'un ([`ClientMessage::Parler`]), avec un lieu à montrer ou non, tous le
//! reçoivent ([`ServerMessage::Paroles`]).
//!
//! Un joueur peut prendre le contrôle exclusif d'un régiment ([`ClientMessage::Verrouiller`]) ; tous voient lesquels sont
//! pris, et par qui ([`ServerMessage::Verrous`]).
//!
//! Les avions ne se posent que sur une piste en service ([`ServerMessage::Pistes`], B-07) ; un aéronef qui n'exécute pas un
//! ordre le dit à qui l'a donné ([`ServerMessage::VolRefuse`]).
//!
//! La carte et le globe (C-02) montrent toutes les unités, en permanence : toutes
//! les 2 s, chaque client reçoit la position de toutes les unités et de tous les
//! aéronefs du monde, à la case de 3,9 m près ([`ServerMessage::Positions`]). Le
//! message est le même pour tous : le serveur l'encode une fois.

use crate::codec::format::*;
use crate::codec::{Codec, Format, Invalid, Reader, Result, Writer, codec_enum, codec_struct};
use crate::geo::{Pos, TERRITOIRES, TileId};
pub use crate::geo::{cap_octet, cap_radians};
pub use crate::piste::{MAX_PISTES, PisteVue, RefusVol};

mod unites;
pub use unites::*;
mod ecarts;
pub use ecarts::*;
mod dissuasion;
pub use dissuasion::*;
mod tiles;
pub use tiles::*;
mod plages;
pub use plages::*;
mod logistique;
pub use logistique::*;
mod carte;
pub use carte::*;
mod couches;
pub use couches::*;
mod ordres;
pub use ordres::*;
mod paroles;
pub use paroles::*;
mod passants;
pub use passants::*;
mod groupements;
pub use groupements::*;
mod production;
pub use production::*;
mod haute_mer;
pub use haute_mer::*;
mod fret;
pub use fret::*;
mod liaison;
pub use liaison::*;
mod recherche;
pub use recherche::*;
mod tir;
pub use tir::*;
mod trains;
pub use trains::*;
mod transports;
pub use transports::*;
mod verrous;
pub use verrous::*;
mod zombies;
pub use zombies::*;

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

/// Aéronefs au plus dans un [`ServerMessage::Unites`].
pub const MAX_AERONEFS_VUS: usize = 256;
/// Navires au plus dans un [`ServerMessage::Unites`].
pub const MAX_NAVIRES_VUS: usize = 256;
/// Explosions au plus dans un [`ServerMessage::Unites`].
pub const MAX_EXPLOSIONS_VUES: usize = 64;
/// Munitions en vol au plus dans un [`ServerMessage::Unites`].
pub const MAX_MUNITIONS_VUES: usize = 64;
/// Plateformes de largage et parachutistes sous voile au plus dans un [`ServerMessage::Unites`] : deux avions pleins.
pub const MAX_PLATEFORMES_VUES: usize = 256;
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

fn varint_len(mut v: u64) -> usize {
    let mut n = 1;
    while v >= 0x80 {
        v >>= 7;
        n += 1;
    }
    n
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
    /// Exclu par l'administrateur, pour un temps ; en cours de partie aussi.
    Exclu = 4,
}

impl Codec for RejectReason {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }
    fn lire(r: &mut Reader<'_>) -> Result<RejectReason> {
        match r.u8()? {
            1 => Ok(RejectReason::Version),
            2 => Ok(RejectReason::Full),
            3 => Ok(RejectReason::Invalid),
            4 => Ok(RejectReason::Exclu),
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
    /// Ressource que ce client cherche (D-05), indice dans celles du catalogue ; `None` : plus aucune. Tant qu'il la
    /// cherche, il reçoit ce qu'il en reste ([`ServerMessage::Trouvailles`]).
    Chercher {
        /// La ressource.
        ressource: Option<u16>,
    },
    /// Ce client regarde les transports du monde entier (D-03), ou plus : tant qu'il les regarde, il les reçoit
    /// ([`ServerMessage::Transports`]).
    VoirTransports {
        /// Il les regarde.
        oui: bool,
    },
    /// Ce que ce joueur dit à tous (H-03) : dans la discussion, et sur la carte s'il y montre un lieu. Pseudo et texte
    /// sont [`propre`]s, sinon le message est refusé.
    Parler {
        /// Pseudo du joueur, [`MAX_PSEUDO`] caractères au plus.
        auteur: String,
        /// Texte, [`MAX_TEXTE`] caractères au plus ; vide : seulement pour un signal.
        texte: String,
        /// Lieu qu'il montre.
        lieu: Option<Pos>,
    },
    /// Ce joueur demande le contrôle exclusif d'un régiment ou d'un groupement tactique (H-03), ou renouvelle le
    /// sien pour [`DUREE_VERROU`]. Si l'une de ses unités est déjà sous le contrôle d'un autre, rien ne change. La réponse est la liste ([`ServerMessage::Verrous`]).
    Verrouiller {
        /// Ce qu'il tient.
        cible: CibleVerrou,
        /// Pseudo du joueur, montré aux autres, [`MAX_PSEUDO`] caractères au plus.
        auteur: String,
    },
    /// Ce joueur rend un contrôle.
    Liberer {
        /// Ce qu'il tient.
        cible: CibleVerrou,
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
    /// Handshake rejeté, ou joueur exclu en cours de partie ; le serveur ferme la connexion.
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
    /// Unités et aéronefs à moins de [`RAYON_UNITES`] de la vue, et tirs récents à moins de [`RAYON_TIRS`]. Unités,
    /// aéronefs, navires et trains en différences ([`Ecarts`]) avec le message `Unites` précédent du même client.
    Unites {
        /// Tick de ces positions.
        tick: u64,
        /// Unités.
        unites: Ecarts<EcartUnite>,
        /// Aéronefs.
        aeronefs: Ecarts<AeronefVue>,
        /// Navires.
        navires: Ecarts<NavireVue>,
        /// Trains.
        trains: Ecarts<TrainVue>,
        /// Tirs depuis l'état précédent.
        tirs: Vec<TirVue>,
        /// Explosions depuis l'état précédent, à moins de [`RAYON_UNITES`].
        explosions: Vec<ExplosionVue>,
        /// Munitions en vol, numéros strictement croissants.
        munitions: Vec<MunitionVue>,
        /// Plateformes de largage sous voile, numéros strictement croissants.
        plateformes: Vec<PlateformeVue>,
        /// Bâtiments occupés à moins de [`RAYON_UNITES`] de la vue, (tile, identifiant)
        /// strictement croissants ; `None` : les mêmes qu'au message précédent.
        batiments: Option<Vec<BatimentVue>>,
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
    /// B-05 : cratères, ponts touchés et voies ferrées coupées des tiles proches de la vue qui ont changé ; une
    /// tile sans rien (trois listes vides) n'en a plus.
    Coupures {
        /// Tick.
        tick: u64,
        /// Tiles, de 1 à [`MAX_TILES_COUPURES`].
        tiles: Vec<CoupuresTile>,
    },
    /// A-15 : logements de colons des tiles proches de la vue qui ont changé ; une tile sans logement
    /// n'en a plus.
    Habitants {
        /// Tick.
        tick: u64,
        /// Tiles, de 1 à [`MAX_TILES_HABITANTS`].
        tiles: Vec<HabitantsTile>,
    },
    /// A-10 : les poches de survivants, dans l'ordre du scénario, à la connexion puis quand l'une d'elles
    /// change : la liste remplace la précédente.
    Poches {
        /// Tick.
        tick: u64,
        /// Poches, [`MAX_POCHES`](crate::catalogue::MAX_POCHES) au plus.
        poches: Vec<PocheVue>,
    },
    /// Garnisons des lieux de la publication (LOCATIONS), à la connexion puis quand l'une d'elles change : la
    /// liste remplace la précédente, un lieu qui n'y est pas n'a personne.
    Garnisons {
        /// Tick.
        tick: u64,
        /// Lieux gardés, [`MAX_GARNISONS`] au plus.
        lieux: Vec<GarnisonVue>,
    },
    /// Électricité (G-04), à la connexion puis quand elle change : remplace la précédente. Une commune est
    /// alimentée quand sa centrale marche, ou sans centrale.
    Energie {
        /// Tick.
        tick: u64,
        /// Où en est chaque centrale de `communes.bin`, dans leur ordre : [`EN_MARCHE`], ou la part de son
        /// redémarrage déjà faite.
        centrales: Vec<u8>,
        /// Lieux tenus des régions éteintes qui ont besoin de courant, [`MAX_GARNISONS`] au plus.
        secours: Vec<SecoursVue>,
    },
    /// Production (A-09), à la connexion puis quand elle change : remplace la précédente. Un site qui n'y est
    /// pas ne produit rien.
    Production {
        /// Tick.
        tick: u64,
        /// Sites dont la production est choisie, [`MAX_GARNISONS`] au plus.
        sites: Vec<ProductionVue>,
    },
    /// Navires qui passent par la haute mer (G-01), à la connexion puis quand l'un part, arrive, s'arrête ou
    /// change de route : remplace les précédents. D'ici là, le client les fait avancer lui-même
    /// ([`TraverseeVue::apres`]).
    Traversees {
        /// Tick où ils en sont là.
        tick: u64,
        /// Navires, numéros strictement croissants, [`MAX_TRAVERSEES`] au plus.
        navires: Vec<TraverseeVue>,
    },
    /// Ce que les navires et les trains ont à bord (D-03) : fret, liaison, carburant, obus ; à la connexion puis
    /// quand l'un d'eux change : remplace les précédents. Celui qui n'y est pas n'a rien de tout cela.
    Cales {
        /// Tick.
        tick: u64,
        /// Navires et trains, numéros strictement croissants, [`MAX_CALES`] au plus.
        navires: Vec<CaleVue>,
    },
    /// Météo au centre de la vue, envoyée quand elle change (et après chaque
    /// nouvelle vue lointaine) ; à défaut, le client garde [`MeteoLocale::CALME`].
    Meteo {
        /// Tick de cette météo.
        tick: u64,
        /// Météo.
        meteo: MeteoLocale,
    },
    /// Prévision au centre de la vue (A-11), envoyée à chaque nouvelle échéance, à chaque nouveau
    /// run et après chaque nouvelle vue lointaine.
    Prevision(PrevisionVue),
    /// Météo de tout le territoire de la vue (C-02), à la connexion, au changement de territoire, puis de temps en
    /// temps ; remplace la précédente. Rien sans prévision : la carte n'a alors pas de météo.
    CarteMeteo {
        /// Tick de cette météo.
        tick: u64,
        /// Météo.
        carte: CarteMeteo,
    },
    /// Constructions bâties qui ont un rôle (C-02), partout dans le monde ; à la connexion puis quand l'une d'elles
    /// change : remplace les précédentes.
    Installations {
        /// Tick de cet état.
        tick: u64,
        /// Constructions, numéros strictement croissants, [`MAX_INSTALLATIONS`] au plus.
        installations: Vec<InstallationVue>,
    },
    /// Ce qu'il reste, partout, de la ressource que ce client cherche ([`ClientMessage::Chercher`]) ; à la demande, puis
    /// quand cela change, une fois toutes les deux secondes au plus.
    Trouvailles {
        /// Tick de cet état.
        tick: u64,
        /// Ce qu'il en reste.
        trouvailles: Trouvailles,
    },
    /// Transports qui attendent un ordre, et ce que portent les autres, partout, pour un client qui les regarde
    /// ([`ClientMessage::VoirTransports`]) ; à la demande, puis quand cela change, une fois toutes les deux secondes au
    /// plus.
    Transports {
        /// Tick de cet état.
        tick: u64,
        /// Eux.
        transports: TransportsVus,
    },
    /// A-15 : colons dehors dont le logement est dans les tiles proches de la vue, quand ils changent ; une tile sans
    /// passant n'en a plus. Un trajet fini se retire tout seul.
    Passants {
        /// Tick.
        tick: u64,
        /// Tiles, de 1 à [`MAX_TILES_PASSANTS`].
        tiles: Vec<PassantsTile>,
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
    /// Passagers des véhicules, des aéronefs et des navires suivis qui ont changé depuis le dernier envoi, ou
    /// qui viennent d'être suivis ; un véhicule absent est inchangé.
    Passagers {
        /// Tick de cet état.
        tick: u64,
        /// Véhicules, aéronefs et navires, numéros strictement croissants, [`MAX_SUIVIES`] au plus.
        vehicules: Vec<PassagersVue>,
    },
    /// Tiles actives autour de la vue (A-01), à la connexion puis quand elles changent.
    Actives(ActivesVues),
    /// Un ordre de ce client, de pose comprise, est perdu (H-02) : à son seul auteur, une fois par
    /// seconde au plus, même s'il en perd davantage.
    OrdrePerdu {
        /// Pourquoi.
        raison: RaisonPerdu,
    },
    /// Épaves des aéronefs détruits (G-05), partout dans le monde ; à la connexion puis quand il y en a une de plus ou de
    /// moins : remplace les précédentes.
    Epaves {
        /// Épaves, numéros strictement croissants, [`MAX_EPAVES`] au plus.
        epaves: Vec<EpaveVue>,
    },
    /// Consignes de tir (D-02), partout dans le monde ; à la connexion puis quand l'une d'elles change : remplace les
    /// précédentes. Qui n'y est pas a celle par défaut.
    ConsignesTir {
        /// Ceux qui en ont une autre, par consigne, [`MAX_CONSIGNES_TIR`] groupes au plus.
        groupes: Vec<ConsigneTirVue>,
    },
    /// Ce que des joueurs ont dit (H-03) et que ce client n'a pas encore : à la connexion les dernières paroles, puis
    /// chacune dans le dixième de seconde. Elles s'ajoutent aux précédentes.
    Paroles {
        /// Paroles, numéros strictement croissants, [`MAX_PAROLES`] au plus.
        paroles: Vec<Parole>,
    },
    /// Pistes en service (B-07), partout dans le monde ; à la connexion puis quand l'une d'elles change : remplace les
    /// précédentes.
    Pistes {
        /// Pistes, références strictement croissantes, [`MAX_PISTES`] au plus.
        pistes: Vec<PisteVue>,
    },
    /// Un aéronef n'exécute pas l'ordre que ce client lui a donné : à son seul auteur.
    VolRefuse {
        /// Numéro de l'aéronef.
        aeronef: u32,
        /// Pourquoi.
        refus: RefusVol,
    },
    /// Ce que le lien de ce client supporte (H-05), quand cela change ; [`NiveauLiaison::Libre`] à la connexion.
    Liaison {
        /// Niveau.
        niveau: NiveauLiaison,
    },
    /// Régiments et groupements sous contrôle exclusif (H-03) : à la connexion s'il y en a, puis à chaque changement ; remplace les
    /// précédents. Le client décompte lui-même le temps qui reste.
    Verrous {
        /// Verrous, ce qu'ils tiennent strictement croissant, [`MAX_VERROUS`] au plus.
        verrous: Vec<VerrouVue>,
    },
    /// Groupements tactiques (D-01) : à la connexion s'il y en a, puis à chaque changement ; remplace les précédents.
    Groupements {
        /// Groupements, numéros strictement croissants, [`MAX_GROUPEMENTS`] au plus.
        groupements: Vec<GroupementVue>,
    },
}

/// Pourquoi un ordre est perdu ([`ServerMessage::OrdrePerdu`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaisonPerdu {
    /// Trop d'ordres, ou trop d'unités à faire marcher, en peu de temps.
    Debit = 0,
    /// Le serveur en reçoit trop à la fois, de tous les joueurs.
    Charge = 1,
    /// Un autre joueur a le contrôle exclusif du régiment (H-03).
    Verrou = 2,
}

impl RaisonPerdu {
    /// Toutes, dans l'ordre de leur octet.
    pub const TOUS: [RaisonPerdu; 3] = [RaisonPerdu::Debit, RaisonPerdu::Charge, RaisonPerdu::Verrou];
}

impl Codec for RaisonPerdu {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }
    fn lire(r: &mut Reader<'_>) -> Result<RaisonPerdu> {
        RaisonPerdu::TOUS.get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}

const C_HELLO: u8 = 1;
const C_VUE: u8 = 2;
const C_ORDRE: u8 = 3;
const C_SUIVRE: u8 = 4;
const C_ORDRE_FORMATION: u8 = 5;
const C_DEMANDER: u8 = 6;
const C_VOTER: u8 = 7;
const C_CHERCHER: u8 = 8;
const C_VOIR_TRANSPORTS: u8 = 9;
const C_PARLER: u8 = 10;
const C_VERROUILLER: u8 = 11;
const C_LIBERER: u8 = 12;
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
const S_COUPURES: u8 = 27;
const S_ORDRE_PERDU: u8 = 28;
const S_ACTIVES: u8 = 29;
const S_PREVISION: u8 = 30;
const S_HABITANTS: u8 = 31;
const S_POCHES: u8 = 32;
const S_GARNISONS: u8 = 33;
const S_ENERGIE: u8 = 34;
const S_PRODUCTION: u8 = 35;
const S_TRAVERSEES: u8 = 36;
const S_CALES: u8 = 37;
const S_CARTE_METEO: u8 = 38;
const S_INSTALLATIONS: u8 = 39;
const S_TROUVAILLES: u8 = 40;
const S_PASSANTS: u8 = 41;
const S_LIAISON: u8 = 42;
const S_TRANSPORTS: u8 = 43;
const S_EPAVES: u8 = 44;
const S_CONSIGNES_TIR: u8 = 45;
const S_PAROLES: u8 = 46;
const S_PISTES: u8 = 47;
const S_VOL_REFUSE: u8 = 48;
const S_VERROUS: u8 = 49;
const S_GROUPEMENTS: u8 = 50;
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
        self.ecrire(&mut w);
        w.buf
    }

    /// Décode un message entier ([`MAX_CLIENT_MESSAGE`] octets au plus) ; refuse les octets en trop.
    pub fn decode(b: &[u8]) -> Result<ClientMessage> {
        if b.len() > MAX_CLIENT_MESSAGE {
            return Err(Invalid);
        }
        let mut r = Reader::new(b);
        let m = ClientMessage::lire(&mut r)?;
        r.finish()?;
        Ok(m)
    }
}

codec_enum!(ClientMessage {
    C_HELLO => Hello { fingerprint: Fixes },
    // Strict : une seule écriture possible pour chaque message.
    C_VUE => Vue { centre: Position, rayon: F32 }
        si (0.0..=RAYON_MAX).contains(&rayon) && rayon.to_bits() != (-0.0f32).to_bits(),
    C_ORDRE => Ordre { unites: Suite<MAX_UNITES_ORDRE>, consigne: Lui }
        si !unites.is_empty() || Consigne::sans_unite(&consigne),
    C_ORDRE_FORMATION => OrdreFormation { formation: Varint, consigne: Lui },
    C_SUIVRE => Suivre { unites: Suite<MAX_SUIVIES> },
    C_DEMANDER => Demander(demande: Lui),
    C_VOTER => Voter { vote: Varint, pour: Booleen },
    C_CHERCHER => Chercher { ressource: Peut<U16> },
    C_VOIR_TRANSPORTS => VoirTransports { oui: Booleen },
    C_PARLER => Parler { auteur: Chaine, texte: Chaine, lieu: Peut<Position> }
        si recevable(&auteur, &texte, lieu.is_some()),
    C_VERROUILLER => Verrouiller { cible: Lui, auteur: Chaine } si pseudo_valide(&auteur),
    C_LIBERER => Liberer { cible: Lui },
});

impl ServerMessage {
    /// Encode le message.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::default();
        self.ecrire(&mut w);
        w.buf
    }

    /// Décode un message entier ; refuse les octets en trop.
    pub fn decode(b: &[u8]) -> Result<ServerMessage> {
        let mut r = Reader::new(b);
        let m = ServerMessage::lire(&mut r)?;
        r.finish()?;
        Ok(m)
    }
}

codec_enum!(ServerMessage {
    S_WELCOME => Welcome {
        tick: U64,
        heure: I64,
        vitesse: OctetDans<1, VITESSE_MAX>,
        camera: Position,
        depart: Lui,
        catalogue: Octets,
        affichage: Octets,
    },
    S_REJECTED => Rejected { reason: Lui },
    S_STATE => State { tick: U64, joueurs: U16, cadence: OctetDans<1, CADENCE_PLEINE> },
    S_ZOMBIES => Zombies { tick: U64, ancre: Tuile, total: U32, retraits: Courts, poses: Courts, corrections: Courts },
    S_DENSITES => Densites { tick: U64, tiles: Liste<Lui, { usize::MAX }> },
    S_UNITES => Unites {
        tick: U64,
        unites: EnEcarts<MAX_UNITES_VUES>,
        aeronefs: EnEcarts<MAX_AERONEFS_VUS>,
        navires: EnEcarts<MAX_NAVIRES_VUS>,
        trains: EnEcarts<MAX_TRAINS_VUS>,
        tirs: Liste<Lui, MAX_TIRS_VUS>,
        explosions: Liste<Lui, MAX_EXPLOSIONS_VUES>,
        munitions: Numerotes<MAX_MUNITIONS_VUES>,
        plateformes: Numerotes<MAX_PLATEFORMES_VUES>,
        batiments: Peut<Croissants<Lui, MAX_BATIMENTS_VUS>>,
    },
    S_COMPTES => Comptes { tick: U64, tiles: Comptes },
    S_METEO => Meteo { tick: U64, meteo: Lui },
    S_FEUX => Feux { tick: U64, tiles: Croissants<Lui, MAX_TILES_FEUX> },
    S_CONSTRUCTIONS => Constructions { tick: U64, tiles: Croissants<Lui, MAX_TILES_CONSTRUCTIONS> },
    S_DEPOTS => Depots { tick: U64, depots: Numerotes<MAX_DEPOTS_VUS> },
    S_ITINERAIRES => Itineraires { tick: U64, itineraires: Numerotes<MAX_SUIVIES> },
    S_CORPS => Corps { tick: U64, tiles: Croissants<Lui, MAX_TILES_CORPS> },
    S_CARGAISONS => Cargaisons { tick: U64, cargaisons: Numerotes<MAX_SUIVIES> },
    S_ALERTES => Alertes { tick: U64, alertes: Croissants<Lui, MAX_ALERTES> },
    S_POSITIONS => Positions { tick: U64, positions: Positions },
    S_CONTROLE => Controle { tick: U64, bilan: Lui, communes: Numerotes<MAX_COMMUNES_CONTROLE> },
    // Les refus désignent des éléments de la pose, rangs strictement croissants.
    S_ACCUSE_POSE => AccusePose { jeton: U16, elements: U16, refus: Liste<Couple<U16, Lui>, { usize::MAX }> }
        si elements != 0
            && usize::from(elements) <= MAX_ELEMENTS_POSE
            && refus.iter().all(|(rang, _)| *rang < elements)
            && refus.windows(2).all(|p| p[0].0 < p[1].0),
    S_ORGANIGRAMME => Organigramme { tick: U64, formations: Formations },
    S_ACTIONS => Actions { tick: U64, unites: Numerotes<MAX_ACTIONS>, zones: Liste<Lui, MAX_ACTIONS> },
    S_PASSAGERS => Passagers { tick: U64, vehicules: Numerotes<MAX_SUIVIES> },
    S_NUCLEAIRE => Nucleaire { explosions: Explosions },
    // Au moins une tile.
    S_DEGATS => Degats { tick: U64, tiles: Croissants<Lui, MAX_TILES_DEGATS> } si !tiles.is_empty(),
    // Numéros strictement croissants.
    S_VOTES => Votes { tick: U64, votes: Premiers<Lui, MAX_VOTES> }
        si votes.windows(2).all(|p: &[VoteVue]| p[0].numero < p[1].numero),
    S_ACCUSE_DEMANDE => AccuseDemande { reponse: Reponse },
    S_DISSUASION => Dissuasion(etat: Lui),
    // Au moins une tile.
    S_COUPURES => Coupures { tick: U64, tiles: Croissants<Lui, MAX_TILES_COUPURES> } si !tiles.is_empty(),
    S_ORDRE_PERDU => OrdrePerdu { raison: Lui },
    S_ACTIVES => Actives(actives: Lui),
    S_PREVISION => Prevision(prevision: Lui),
    // Au moins une tile.
    S_HABITANTS => Habitants { tick: U64, tiles: Croissants<Lui, MAX_TILES_HABITANTS> } si !tiles.is_empty(),
    S_POCHES => Poches { tick: U64, poches: Liste<Lui, { crate::catalogue::MAX_POCHES }> },
    S_GARNISONS => Garnisons { tick: U64, lieux: Croissants<Lui, MAX_GARNISONS> },
    S_ENERGIE => Energie {
        tick: U64, centrales: Liste<U8, { crate::communes::MAX_CENTRALES }>, secours: Croissants<Lui, MAX_GARNISONS>
    },
    S_PRODUCTION => Production { tick: U64, sites: Croissants<Lui, MAX_GARNISONS> },
    S_TRAVERSEES => Traversees { tick: U64, navires: Croissants<Lui, MAX_TRAVERSEES> },
    S_CALES => Cales { tick: U64, navires: Croissants<Lui, MAX_CALES> },
    S_CARTE_METEO => CarteMeteo { tick: U64, carte: Lui },
    S_INSTALLATIONS => Installations { tick: U64, installations: Numerotes<MAX_INSTALLATIONS> },
    S_TROUVAILLES => Trouvailles { tick: U64, trouvailles: Lui },
    // Au moins une tile.
    S_PASSANTS => Passants { tick: U64, tiles: Croissants<Lui, MAX_TILES_PASSANTS> } si !tiles.is_empty(),
    S_LIAISON => Liaison { niveau: Lui },
    S_TRANSPORTS => Transports { tick: U64, transports: Lui },
    S_EPAVES => Epaves { epaves: Numerotes<MAX_EPAVES> },
    S_CONSIGNES_TIR => ConsignesTir { groupes: Liste<Lui, MAX_CONSIGNES_TIR> },
    S_PAROLES => Paroles { paroles: Numerotes<MAX_PAROLES> },
    S_PISTES => Pistes { pistes: Croissants<Lui, MAX_PISTES> },
    S_VOL_REFUSE => VolRefuse { aeronef: Varint, refus: Lui },
    S_VERROUS => Verrous { verrous: Croissants<Lui, MAX_VERROUS> },
    S_GROUPEMENTS => Groupements { groupements: Numerotes<MAX_GROUPEMENTS> },
});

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
