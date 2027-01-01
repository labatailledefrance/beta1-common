//! Catalogue compilé : tout ce qui décrit le jeu, en unités de simulation (E-02).
//!
//! Le serveur le compile depuis les fichiers TOML des mods (beta1-server,
//! module `catalogue`), le hache (graine du hash d'état) et l'envoie tel quel
//! au client au handshake ([`ServerMessage::Welcome`](crate::protocol::ServerMessage::Welcome)).
//! Le client le décode ici : mêmes types, mêmes indices, mêmes textes.
//!
//! Analogie : les TOML sont les manifestes, ce catalogue est l'objet compilé
//! qu'on distribue, adressé par son hash comme une image par son digest.
//!
//! Hors du fingerprint du protocole : il a sa propre version ([`FORMAT`]).
//! Ordre de l'encodage : mods, ressources, emballages, zombies, itinéraires, armes, bombes, combustibles,
//! essences d'arbres, peuplements, ouvrages d'art, unités, aéronefs, constructions, régiments, formations, scénarios, surcharges de marée, fleuves, règles
//! de santé, règles du feu, des bâtiments, des gravats, des cratères, des colons, camps d'entraînement, textes ; chaque liste ne renvoie qu'à celles d'avant (sauf la réaffectation d'un type
//! d'unité, qui peut viser n'importe quel type, et les subordonnées d'une formation, n'importe
//! quelle formation d'un échelon plus petit). Décodage strict :
//! identifiants valides et uniques, indices dans les bornes, réels finis ; une
//! seule écriture possible, fuzzée.

use std::collections::BTreeSet;

use crate::codec::{Invalid, Reader, Result, Writer};

mod aeronefs;
mod arbres;
mod armes;
mod bassins;
mod batiments;
mod bombes;
mod colons;
mod combustibles;
mod constructions;
mod crateres;
mod eaux;
mod electriques;
mod emballages;
mod epaves;
mod feu;
mod fleuves;
mod formations;
mod fusee;
mod gravats;
mod instruction;
mod inventaire;
mod lieux;
mod marche;
mod metiers;
mod navires;
mod oceans;
mod ouverture;
mod ouvrages;
mod recettes;
mod sante;
mod scenarios;
mod surcharges;
mod trains;
mod transport;
mod unites;
mod vue;
use crate::geo::{Pos, TileId, ZONES};
pub use crate::protocol::Echelon;
use crate::protocol::MeteoLocale;
pub use aeronefs::*;
pub use arbres::{Chute, Essence, PartEssence, SousEtage, TypeEssence, TypePeuplement};
pub use armes::*;
pub use bassins::{Acces, Bassin};
pub use batiments::{CLASSES_BATIMENTS, ClasseBatiment, ReglesBatiments};
pub use bombes::{ArmeNucleaire, Balistique, Charge, Eclats, IdBombe, MAX_TETES, TypeBombe};
pub use colons::{Journee, ReglesColons};
pub use combustibles::TypeCombustible;
pub use constructions::*;
pub use crateres::ReglesCrateres;
pub use eaux::ReglesEaux;
pub use electriques::{Eclairage, Electrique, GroupeElectrogene, TraitementEau};
pub use emballages::{Colis, Emballages, TypeConteneur, TypeEmballage};
pub use epaves::{MAX_MODELES_EPAVE, ModeleEpave, ReglesEpaves, RemiseEnRoute};
pub use feu::{Ecopage, Extinction, LargageEau, RAYON_MOUILLE_MAX, ReglesFeu};
pub use fleuves::{Fleuve, PROFONDEUR_FLEUVE_MAX};
pub use formations::*;
pub use fusee::{DUREE_FUSEE_MAX, Fusee};
pub use gravats::ReglesGravats;
pub use instruction::Instruction;
pub use inventaire::{Contenance, Inventaire, Provisions, Repas};
pub use lieux::{Escale, Groupes, Redemarrage, TypeLieu};
pub use marche::ReglesMarche;
pub use metiers::{Emploi, IdMetier, Metier};
pub use navires::*;
pub use oceans::{Jambe, LienMer, MAX_PASSAGES, Oceans, Passage, Porte};
pub use ouverture::{ConsigneInitiale, Destinataire, OrdreInitial};
pub use ouvrages::TypeOuvrage;
pub use recettes::{Arrivages, Engin, EnginNeuf, IdRecette, Recette};
pub use sante::*;
pub use scenarios::*;
pub use surcharges::*;
pub use trains::{IdTrain, LONGUEUR_VOITURE_MAX, MAX_VOITURES, TypeTrain, Voiture};
pub use transport::{Elingue, Heliportage, RavitailleurEnVol, Saut, SouteVehicules, Treuil};
pub use unites::*;
pub use vue::VueDeNuit;

pub use crate::identifiant::identifiant_valide;

/// Version de l'encodage binaire du catalogue.
pub const FORMAT: u8 = 103;
const MAGIC: &[u8; 4] = b"CATA";

/// Indice d'une ressource dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdRessource(pub u16);

/// Unité de compte d'une ressource : celle des stocks, des cargaisons et des consommations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UniteCompte {
    /// Litres (carburants, eau, liquides).
    Litre = 0,
    /// Kilogrammes (vrac).
    Kilogramme = 1,
    /// Pièces : une cartouche, un obus, un missile, une ration, un sac…
    Piece = 2,
}

/// Ressource compilée (RESOURCES.md) : tout ce qui se stocke, se transporte et se consomme.
/// Son nom affiché, nom exact de RESOURCES.md, est le texte `ressource-<id>`.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeRessource {
    /// Identifiant.
    pub id: String,
    /// Unité de compte.
    pub unite: UniteCompte,
    /// Masse d'une unité de compte (kg), emballage compris.
    pub masse: f32,
    /// Volume d'une unité de compte (L), emballage compris.
    pub volume: f32,
    /// Part qui en brûle chaque minute dans un dépôt en feu (A-06), dans [0, 1] ; 0 : elle ne brûle pas.
    pub feu: f32,
}

/// Indice d'un type de zombie dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdZombie(pub u16);

/// Type de zombie compilé : unités de simulation (m, m/s, ticks).
#[derive(Debug, Clone, PartialEq)]
pub struct TypeZombie {
    /// Identifiant (affichage, journaux ; jamais dans la boucle de simulation).
    pub id: String,
    /// m/s.
    pub vitesse_errance: f32,
    /// m/s.
    pub vitesse_course: f32,
    /// Fraction.
    pub ecart_vitesse: f32,
    /// Poids de l'écart individuel mêlé à la pente du champ de distance (0 : la pente seule).
    pub ecart_direction: f32,
    /// Facteur.
    pub facteur_eau: f32,
    /// Ticks.
    pub periode_cap: u32,
    /// Cosinus du demi-angle du cône de vision en errance.
    pub cos_demi_cone: f32,
    /// Portée de la vue à découvert (m) ; le bâti la coupe.
    pub portee_vue: f32,
    /// Portée de la vue en ville (m), au plus celle à découvert ([`TypeZombie::vue_en`]).
    pub portee_vue_ville: f32,
    /// Part de bâti d'une tile, de 0 (exclu) à 1, à partir de laquelle elle compte comme ville.
    pub bati_ville: f32,
    /// Vue la nuit (A-11) ; son ouïe ne change pas.
    pub vue_de_nuit: VueDeNuit,
    /// m.
    pub rayon_odorat: f32,
    /// Ticks.
    pub perception_errance: u32,
    /// Ticks.
    pub perception_chasse: u32,
    /// Ticks.
    pub memoire_proie: u32,
    /// m.
    pub rayon_relais: f32,
    /// Ticks.
    pub fraicheur_alerte: u32,
    /// Portée à laquelle la fumée d'un incendie l'attire, par temps calme (m).
    pub rayon_fumee: f32,
    /// Vent (m/s), plus de 0, à partir duquel une fumée porte deux fois plus loin sous le vent, et
    /// plus du tout contre lui (A-16) ; entre les deux, en proportion.
    pub vent_fumee: f32,
    /// Part des zombies d'une tile inerte qui passent à la tile voisine, par minute, vers un bruit ou
    /// une fumée à leur portée, de 0 à 1 (A-01).
    pub migration: f32,
    /// Ticks.
    pub duree_attirance: u32,
    /// m.
    pub rayon_contact: f32,
    /// Ticks.
    pub delai_zombification: u32,
    /// Ticks : un zombie en feu avance encore ce temps, puis le feu détruit sa tête (ZOMBIES.md).
    pub duree_brulure: u32,
    /// Surpression de crête (psi) qui le tue (G-05) : plus que celle d'une explosion nucléaire aérienne au sol.
    pub souffle_letal: f32,
    /// Chance, par seconde, qu'un zombie entré dans un bâtiment occupé y expose un humain
    /// (combat intérieur auto-résolu, B-02).
    pub morsure_interieur: f32,
    /// Points de barre de vie qu'il enlève par seconde à une construction qui l'arrête, en chasse
    /// (CONSTRUCTIONS.md) : sans humain à chasser, il ne la touche pas.
    pub coups: f32,
    /// Entassement (A-05) : zombies et corps qu'il faut sur 100 m² au pied d'un obstacle, par mètre
    /// de hauteur au carré, pour qu'il monte dessus ([`TypeZombie::tas_pour`]).
    pub entassement: f32,
    /// Allure sur un obstacle qu'il escalade, en part de sa vitesse, de 0 (exclu) à 1.
    pub escalade: f32,
}

impl TypeZombie {
    /// Zombies et corps qu'il faut sur 100 m² à son pied pour monter de `hauteur` m : un tas deux fois
    /// plus haut, à la même pente, en demande quatre fois plus.
    pub fn tas_pour(&self, hauteur: f32) -> f32 {
        let h = hauteur.max(0.0);
        self.entassement * h * h
    }

    /// Portée de la vue (m) dans une tile dont `part_bati` est bâtie, de 0 à 1 (A-01) : celle à
    /// découvert sans bâti, qui baisse en proportion jusqu'à celle de la ville.
    pub fn vue_en(&self, part_bati: f32) -> f32 {
        let ville = (part_bati / self.bati_ville).clamp(0.0, 1.0);
        self.portee_vue + (self.portee_vue_ville - self.portee_vue) * ville
    }
}

/// Indice d'une classe d'itinéraire dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdItineraire(pub u8);

/// Classe d'itinéraire compilée, dans les unités du graphe routier.
#[derive(Debug, Clone, PartialEq)]
pub struct ClasseItineraire {
    /// Identifiant.
    pub id: String,
    /// Masse (t, arrondie au-dessus).
    pub masse_t: u16,
    /// Largeur (dm).
    pub largeur_dm: u16,
    /// Hauteur (dm).
    pub hauteur_dm: u16,
    /// Chenillé.
    pub chenille: bool,
    /// Vitesse maximale par nature de route 0 à 6 (km/h) ; 0 : interdite.
    pub vmax: [u16; 7],
    /// Part de sa vitesse hors des chaussées revêtues sous une forte pluie, de 0 (exclu) à 1 (A-11).
    pub pluie: f32,
    /// Part de sa vitesse sur une chaussée revêtue sous une forte neige ou le verglas, de 0 (exclu) à 1.
    pub neige: f32,
}

/// Indice d'un combustible dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdCombustible(pub u8);

/// Surcharge des constantes de marée (A-11) : là où FES2022 se trompe, les tiles côtières
/// de `tiles` prennent les constantes de la tile `source`, un point voisin juste du modèle
/// ([`crate::marees::Marees::surcharger`]). La chaîne ignore les mods : le serveur applique
/// les surcharges à la lecture de `marees.bin`, le client à la sienne.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurchargeMaree {
    /// Identifiant.
    pub id: String,
    /// Tile dont on reprend les constantes.
    pub source: TileId,
    /// Tiles surchargées, triées, sans doublon, sans la source.
    pub tiles: Vec<TileId>,
}

/// Charge limite écrite à la main d'un pont de la BD TOPO (B-03) : elle remplace celle que la
/// chaîne estime, dans le graphe routier du serveur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChargePont {
    /// Identifiant du pont.
    pub pont: u64,
    /// Charge limite (t).
    pub charge_t: u16,
}

/// Fichier de textes Fluent d'un mod, tel quel (le client le donne à un
/// `FluentBundle`, dans l'ordre des mods).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Textes {
    /// Mod d'origine.
    pub module: String,
    /// Chemin dans le mod.
    pub chemin: String,
    /// Source Fluent.
    pub source: String,
}

/// Contenu d'un catalogue, avant son hash.
///
/// L'indice d'un objet dans sa liste est son **numéro** : c'est lui, pas son identifiant, qu'une partie sauvegardée garde.
/// Le serveur donne à chacun le même d'une version à l'autre ([`numero`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Contenu {
    /// Mods chargés, dans l'ordre : (identifiant, version).
    pub mods: Vec<(String, String)>,
    /// Ressources, dans l'ordre de leurs numéros ; l'indice est un [`IdRessource`].
    pub ressources: Vec<TypeRessource>,
    /// Emballages ; `None` : ce contenu n'emballe rien.
    pub emballages: Option<Emballages>,
    /// Types de zombies, dans l'ordre de leurs numéros ; l'indice est un [`IdZombie`].
    pub zombies: Vec<TypeZombie>,
    /// Scénarios, dans l'ordre de leurs numéros.
    pub scenarios: Vec<Scenario>,
    /// Classes d'itinéraire, dans l'ordre de leurs numéros ; l'indice est un [`IdItineraire`].
    pub itineraires: Vec<ClasseItineraire>,
    /// Armes, dans l'ordre de leurs numéros ; l'indice est un [`IdArme`].
    pub armes: Vec<TypeArme>,
    /// Bombes, dans l'ordre de leurs numéros ; l'indice est un [`IdBombe`].
    pub bombes: Vec<TypeBombe>,
    /// Combustibles, dans l'ordre de leurs numéros ; l'indice est un [`IdCombustible`].
    pub combustibles: Vec<TypeCombustible>,
    /// Essences d'arbres, dans l'ordre de leurs numéros (B-04).
    pub essences: Vec<TypeEssence>,
    /// Peuplements, dans l'ordre de leurs numéros : les arbres de chaque classe de végétation.
    pub peuplements: Vec<TypePeuplement>,
    /// Types d'ouvrages d'art (ponts), dans l'ordre de leurs numéros, de charges toutes différentes.
    pub ouvrages: Vec<TypeOuvrage>,
    /// Types d'unités, dans l'ordre de leurs numéros ; l'indice est un [`IdUnite`].
    pub unites: Vec<TypeUnite>,
    /// Types d'aéronefs, dans l'ordre de leurs numéros ; l'indice est un [`IdAeronef`].
    pub aeronefs: Vec<TypeAeronef>,
    /// Types de navires, dans l'ordre de leurs numéros ; l'indice est un [`IdNavire`].
    pub navires: Vec<TypeNavire>,
    /// Types de trains, dans l'ordre de leurs numéros ; l'indice est un [`IdTrain`].
    pub trains: Vec<TypeTrain>,
    /// Types de constructions, dans l'ordre de leurs numéros ; l'indice est un [`IdConstruction`].
    pub constructions: Vec<TypeConstruction>,
    /// Plans (groupes de constructions posés d'un coup), dans l'ordre de leurs numéros.
    pub plans: Vec<Plan>,
    /// Surcharges de marée, dans l'ordre de leurs numéros ; une tile n'est surchargée qu'une fois.
    pub surcharges_marees: Vec<SurchargeMaree>,
    /// Fleuves ouverts aux navires, dans l'ordre de leurs numéros.
    pub fleuves: Vec<Fleuve>,
    /// Surcharges des bâtiments, dans l'ordre de leurs numéros.
    pub surcharges_batiments: Vec<SurchargeBatiments>,
    /// Charges limites écrites à la main, par pont croissant, sans doublon.
    pub charges_ponts: Vec<ChargePont>,
    /// Commandements au-dessus des régiments, dans l'ordre de leurs numéros ; l'indice est un [`IdCommandement`].
    pub commandements: Vec<Commandement>,
    /// Régiments, dans l'ordre de leurs numéros ; l'indice est un [`IdRegiment`].
    pub regiments: Vec<Regiment>,
    /// Modèles de formation, dans l'ordre de leurs numéros ; l'indice est un [`IdFormation`].
    pub formations: Vec<TypeFormation>,
    /// Recettes de la production, dans l'ordre de leurs numéros ; l'indice est un [`IdRecette`].
    pub recettes: Vec<Recette>,
    /// Métiers des colons, dans l'ordre de leurs numéros ; l'indice est un [`IdMetier`].
    pub metiers: Vec<Metier>,
    /// Catégories de lieux que les mods ajoutent à celles de la chaîne ([`crate::lieux::CATEGORIES`]), dans
    /// l'ordre de leurs numéros.
    pub categories_lieux: Vec<String>,
    /// Types de lieux, dans l'ordre de leurs numéros.
    pub lieux: Vec<TypeLieu>,
    /// Règles de santé (le serveur exige qu'un mod les donne).
    pub sante: Option<ReglesSante>,
    /// Règles du feu (le serveur exige qu'un mod les donne).
    pub feu: Option<ReglesFeu>,
    /// Règles des bâtiments ; sans elles, rien ne les abîme ni ne les brûle.
    pub batiments: Option<ReglesBatiments>,
    /// Règles des gravats (le serveur les exige d'un mod qui les déblaie).
    pub gravats: Option<ReglesGravats>,
    /// Règles des cratères (le serveur les exige d'un mod dont une arme en creuse).
    pub crateres: Option<ReglesCrateres>,
    /// Règles des cours d'eau ; sans elles, toute eau douce se passe à gué, sans ralentir.
    pub eaux: Option<ReglesEaux>,
    /// Règles des épaves ; sans elles, les routes sont vides.
    pub epaves: Option<ReglesEpaves>,
    /// Règles de la marche motorisée ; sans elles, on va partout à pied, sauf ordre d'embarquer.
    pub marche: Option<ReglesMarche>,
    /// Règles des colons (le serveur les exige d'un scénario qui en embarque).
    pub colons: Option<ReglesColons>,
    /// Passages de la haute mer (G-01) ; sans eux, un navire ne quitte pas son territoire.
    pub oceans: Option<Oceans>,
    /// Textes, dans l'ordre des mods.
    pub textes: Vec<Textes>,
}

/// Catalogue compilé, en lecture seule ; son hash est celui de son encodage.
#[derive(Debug, Clone, PartialEq)]
pub struct Catalogue {
    contenu: Contenu,
    octets: Vec<u8>,
    hash: [u8; 32],
    /// Effectif de chaque modèle de formation, subordonnées comprises.
    effectifs: Vec<u32>,
}

impl Catalogue {
    /// Catalogue d'un contenu ; refuse ce que [`Catalogue::decode`] refuserait
    /// (un identifiant deux fois, indices hors bornes, réels non finis).
    pub fn new(contenu: Contenu) -> Result<Catalogue> {
        let octets = encode(&contenu);
        Catalogue::decode(&octets)
    }

    /// Décode un catalogue reçu du serveur.
    pub fn decode(b: &[u8]) -> Result<Catalogue> {
        let contenu = decode(b)?;
        let effectifs = effectifs(&contenu.formations).ok_or(Invalid)?;
        Ok(Catalogue { contenu, octets: b.to_vec(), hash: *blake3::hash(b).as_bytes(), effectifs })
    }

    /// Contenu.
    pub fn contenu(&self) -> &Contenu {
        &self.contenu
    }
    /// Encodage binaire, celui qu'on envoie au client.
    pub fn octets(&self) -> &[u8] {
        &self.octets
    }
    /// Hash BLAKE3 de l'encodage : il change dès qu'un mod, un objet ou un texte change.
    pub fn hash(&self) -> [u8; 32] {
        self.hash
    }
    /// Les 8 premiers octets du hash, graine du hash d'état.
    pub fn hash_court(&self) -> u64 {
        let mut b = [0; 8];
        b.copy_from_slice(&self.hash[..8]);
        u64::from_le_bytes(b)
    }

    /// Mods chargés, dans l'ordre.
    pub fn mods(&self) -> &[(String, String)] {
        &self.contenu.mods
    }
    /// Ressources.
    pub fn ressources(&self) -> &[TypeRessource] {
        &self.contenu.ressources
    }
    /// Ressource par identifiant (chargement, pas la boucle de simulation).
    pub fn id_ressource(&self, id: &str) -> Option<IdRessource> {
        numero(&self.contenu.ressources, |x| &x.id, id).map(|i| IdRessource(i as u16))
    }
    /// Ressource ; l'indice vient du catalogue lui-même.
    pub fn ressource(&self, id: IdRessource) -> Option<&TypeRessource> {
        self.contenu.ressources.get(id.0 as usize)
    }
    /// Emballages, si un mod les donne.
    pub fn emballages(&self) -> Option<&Emballages> {
        self.contenu.emballages.as_ref()
    }
    /// Types de zombies.
    pub fn zombies(&self) -> &[TypeZombie] {
        &self.contenu.zombies
    }
    /// Scénarios.
    pub fn scenarios(&self) -> &[Scenario] {
        &self.contenu.scenarios
    }
    /// Classes d'itinéraire.
    pub fn itineraires(&self) -> &[ClasseItineraire] {
        &self.contenu.itineraires
    }
    /// Classe d'itinéraire ; l'indice vient du catalogue lui-même.
    pub fn itineraire(&self, id: IdItineraire) -> Option<&ClasseItineraire> {
        self.contenu.itineraires.get(id.0 as usize)
    }
    /// Armes.
    pub fn armes(&self) -> &[TypeArme] {
        &self.contenu.armes
    }
    /// Arme ; l'indice vient du catalogue lui-même.
    pub fn arme(&self, id: IdArme) -> Option<&TypeArme> {
        self.contenu.armes.get(id.0 as usize)
    }
    /// Bombes.
    pub fn bombes(&self) -> &[TypeBombe] {
        &self.contenu.bombes
    }
    /// Bombe par identifiant.
    pub fn id_bombe(&self, id: &str) -> Option<IdBombe> {
        numero(&self.contenu.bombes, |x| &x.id, id).map(|i| IdBombe(i as u16))
    }
    /// Bombe ; l'indice vient du catalogue lui-même.
    pub fn bombe(&self, id: IdBombe) -> Option<&TypeBombe> {
        self.contenu.bombes.get(id.0 as usize)
    }
    /// Combustibles.
    pub fn combustibles(&self) -> &[TypeCombustible] {
        &self.contenu.combustibles
    }
    /// Essences d'arbres.
    pub fn essences(&self) -> &[TypeEssence] {
        &self.contenu.essences
    }
    /// Peuplements.
    pub fn peuplements(&self) -> &[TypePeuplement] {
        &self.contenu.peuplements
    }
    /// Combustible d'une classe de végétation (1 à 10), s'il y en a un.
    pub fn combustible_de(&self, vegetation: u8) -> Option<IdCombustible> {
        self.contenu.combustibles.iter().position(|c| c.vegetation == vegetation).map(|i| IdCombustible(i as u8))
    }
    /// Combustible ; l'indice vient du catalogue lui-même.
    pub fn combustible(&self, id: IdCombustible) -> Option<&TypeCombustible> {
        self.contenu.combustibles.get(id.0 as usize)
    }
    /// Types d'ouvrages d'art.
    pub fn ouvrages(&self) -> &[TypeOuvrage] {
        &self.contenu.ouvrages
    }
    /// Type d'un pont de charge limite `charge` (t), s'il y en a un (B-05).
    pub fn ouvrage(&self, charge: f32) -> Option<&TypeOuvrage> {
        ouvrages::type_de(&self.contenu.ouvrages, charge)
    }
    /// Types d'unités.
    pub fn unites(&self) -> &[TypeUnite] {
        &self.contenu.unites
    }
    /// Types d'aéronefs.
    pub fn aeronefs(&self) -> &[TypeAeronef] {
        &self.contenu.aeronefs
    }
    /// Type d'aéronef par identifiant.
    pub fn id_aeronef(&self, id: &str) -> Option<IdAeronef> {
        numero(&self.contenu.aeronefs, |x| &x.id, id).map(|i| IdAeronef(i as u16))
    }
    /// Type d'aéronef ; l'indice vient du catalogue lui-même.
    pub fn aeronef(&self, id: IdAeronef) -> Option<&TypeAeronef> {
        self.contenu.aeronefs.get(id.0 as usize)
    }
    /// Types de navires.
    pub fn navires(&self) -> &[TypeNavire] {
        &self.contenu.navires
    }
    /// Type de navire par identifiant.
    pub fn id_navire(&self, id: &str) -> Option<IdNavire> {
        numero(&self.contenu.navires, |x| &x.id, id).map(|i| IdNavire(i as u16))
    }
    /// Type de navire ; l'indice vient du catalogue lui-même.
    pub fn navire(&self, id: IdNavire) -> Option<&TypeNavire> {
        self.contenu.navires.get(id.0 as usize)
    }
    /// Types de trains.
    pub fn trains(&self) -> &[TypeTrain] {
        &self.contenu.trains
    }
    /// Type de train ; l'indice vient du catalogue lui-même.
    pub fn train(&self, id: IdTrain) -> Option<&TypeTrain> {
        self.contenu.trains.get(id.0 as usize)
    }
    /// Types de constructions.
    pub fn constructions(&self) -> &[TypeConstruction] {
        &self.contenu.constructions
    }
    /// Type de construction par identifiant.
    pub fn id_construction(&self, id: &str) -> Option<IdConstruction> {
        numero(&self.contenu.constructions, |x| &x.id, id).map(|i| IdConstruction(i as u16))
    }
    /// Type de construction ; l'indice vient du catalogue lui-même.
    pub fn construction(&self, id: IdConstruction) -> Option<&TypeConstruction> {
        self.contenu.constructions.get(id.0 as usize)
    }
    /// Textes Fluent, dans l'ordre des mods.
    pub fn textes(&self) -> &[Textes] {
        &self.contenu.textes
    }

    /// Type de zombie par identifiant (chargement, pas la boucle de simulation).
    pub fn id_zombie(&self, id: &str) -> Option<IdZombie> {
        numero(&self.contenu.zombies, |x| &x.id, id).map(|i| IdZombie(i as u16))
    }
    /// Type de zombie ; l'indice vient du catalogue lui-même.
    pub fn zombie(&self, id: IdZombie) -> Option<&TypeZombie> {
        self.contenu.zombies.get(id.0 as usize)
    }
    /// Classe d'itinéraire par identifiant.
    pub fn id_itineraire(&self, id: &str) -> Option<IdItineraire> {
        numero(&self.contenu.itineraires, |x| &x.id, id).map(|i| IdItineraire(i as u8))
    }
    /// Type d'unité par identifiant.
    pub fn id_unite(&self, id: &str) -> Option<IdUnite> {
        numero(&self.contenu.unites, |x| &x.id, id).map(|i| IdUnite(i as u16))
    }
    /// Type d'unité ; l'indice vient du catalogue lui-même.
    pub fn unite(&self, id: IdUnite) -> Option<&TypeUnite> {
        self.contenu.unites.get(id.0 as usize)
    }
    /// Ce type d'unité est un véhicule.
    pub fn est_vehicule(&self, id: IdUnite) -> bool {
        self.unite(id).is_some_and(|t| t.vehicule.is_some())
    }
    /// Plans, dans l'ordre de leurs numéros.
    pub fn plans(&self) -> &[Plan] {
        &self.contenu.plans
    }

    /// Plan d'identifiant `id`.
    pub fn plan_id(&self, id: &str) -> Option<usize> {
        numero(&self.contenu.plans, |x| &x.id, id)
    }

    /// Régiments, dans l'ordre de leurs numéros.
    pub fn regiments(&self) -> &[Regiment] {
        &self.contenu.regiments
    }
    /// Régiment par identifiant.
    pub fn id_regiment(&self, id: &str) -> Option<IdRegiment> {
        numero(&self.contenu.regiments, |x| &x.id, id).map(|i| IdRegiment(i as u16))
    }
    /// Régiment ; l'indice vient du catalogue lui-même.
    pub fn regiment(&self, id: IdRegiment) -> Option<&Regiment> {
        self.contenu.regiments.get(id.0 as usize)
    }
    /// Modèles de formation (D-01).
    pub fn formations(&self) -> &[TypeFormation] {
        &self.contenu.formations
    }
    /// Modèle de formation par identifiant.
    pub fn id_formation(&self, id: &str) -> Option<IdFormation> {
        numero(&self.contenu.formations, |x| &x.id, id).map(|i| IdFormation(i as u16))
    }
    /// Modèle de formation ; l'indice vient du catalogue lui-même.
    pub fn formation(&self, id: IdFormation) -> Option<&TypeFormation> {
        self.contenu.formations.get(id.0 as usize)
    }
    /// Effectif d'une formation du modèle : ses unités, subordonnées comprises (0 : modèle inconnu).
    pub fn effectif(&self, id: IdFormation) -> u32 {
        self.effectifs.get(id.0 as usize).copied().unwrap_or(0)
    }
    /// Règles de santé, si un mod les donne.
    pub fn sante(&self) -> Option<&ReglesSante> {
        self.contenu.sante.as_ref()
    }
    /// Règles du feu, si un mod les donne.
    pub fn feu(&self) -> Option<&ReglesFeu> {
        self.contenu.feu.as_ref()
    }
    /// Règles des bâtiments, si un mod les donne.
    pub fn batiments(&self) -> Option<&ReglesBatiments> {
        self.contenu.batiments.as_ref()
    }
    /// Règles des gravats, si un mod les donne.
    pub fn gravats(&self) -> Option<&ReglesGravats> {
        self.contenu.gravats.as_ref()
    }
    /// Règles des cratères, si un mod les donne.
    pub fn crateres(&self) -> Option<&ReglesCrateres> {
        self.contenu.crateres.as_ref()
    }
    /// Règles des cours d'eau, si un mod les donne.
    pub fn eaux(&self) -> Option<&ReglesEaux> {
        self.contenu.eaux.as_ref()
    }
    /// Règles des épaves, si un mod les donne.
    pub fn epaves(&self) -> Option<&ReglesEpaves> {
        self.contenu.epaves.as_ref()
    }
    /// Règles de la marche motorisée, si un mod les donne.
    pub fn marche(&self) -> Option<&ReglesMarche> {
        self.contenu.marche.as_ref()
    }
    /// Règles des colons, si un mod les donne.
    pub fn colons(&self) -> Option<&ReglesColons> {
        self.contenu.colons.as_ref()
    }
    /// Passages de la haute mer, si un mod les donne.
    pub fn oceans(&self) -> Option<&Oceans> {
        self.contenu.oceans.as_ref()
    }
    /// Surcharges de marée (A-11).
    pub fn surcharges_marees(&self) -> &[SurchargeMaree] {
        &self.contenu.surcharges_marees
    }
    /// Fleuves où entrent les navires (G-01), dans l'ordre de leurs numéros.
    pub fn fleuves(&self) -> &[Fleuve] {
        &self.contenu.fleuves
    }
    /// Ce que les mods, puis le scénario `scenario`, changent aux bâtiments (B-02).
    pub fn batiments_changes<'a>(&'a self, scenario: Option<&'a Scenario>) -> impl Iterator<Item = &'a Batiments> {
        self.contenu.surcharges_batiments.iter().map(|x| &x.batiments).chain(scenario.map(|s| &s.batiments))
    }
    /// Charge limite (t) écrite à la main du pont `pont` de la BD TOPO (B-03), s'il en a une.
    pub fn charge_pont(&self, pont: u64) -> Option<u16> {
        let c = &self.contenu.charges_ponts;
        c.binary_search_by_key(&pont, |x| x.pont).ok().map(|k| c[k].charge_t)
    }
    /// Charges limites écrites à la main (B-03).
    pub fn charges_ponts(&self) -> &[ChargePont] {
        &self.contenu.charges_ponts
    }
    /// Scénario par identifiant.
    pub fn scenario(&self, id: &str) -> Option<&Scenario> {
        numero(&self.contenu.scenarios, |x| &x.id, id).map(|i| &self.contenu.scenarios[i])
    }
}

impl TypeRessource {
    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer, _: &Contenu) {
        w.u8(self.unite as u8);
        w.f32(self.masse);
        w.f32(self.volume);
        w.f32(self.feu);
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; il désigne des objets déjà lus.
    pub(super) fn lire(r: &mut Reader<'_>, _: &Contenu, id: String) -> Result<TypeRessource> {
        let unite = match r.u8()? {
            0 => UniteCompte::Litre,
            1 => UniteCompte::Kilogramme,
            2 => UniteCompte::Piece,
            _ => return Err(Invalid),
        };
        let (masse, volume, feu) = (fini(r)?, fini(r)?, fini(r)?);
        if masse < 0.0 || volume < 0.0 || !(0.0..=1.0).contains(&feu) {
            return Err(Invalid);
        }
        Ok(TypeRessource { id, unite, masse, volume, feu })
    }
}

impl TypeZombie {
    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer, _: &Contenu) {
        for v in [self.vitesse_errance, self.vitesse_course, self.ecart_vitesse, self.ecart_direction, self.facteur_eau]
        {
            w.f32(v);
        }
        w.u32(self.periode_cap);
        w.f32(self.cos_demi_cone);
        w.f32(self.portee_vue);
        w.f32(self.portee_vue_ville);
        w.f32(self.bati_ville);
        self.vue_de_nuit.ecrire(w);
        w.f32(self.rayon_odorat);
        w.u32(self.perception_errance);
        w.u32(self.perception_chasse);
        w.u32(self.memoire_proie);
        w.f32(self.rayon_relais);
        w.u32(self.fraicheur_alerte);
        w.f32(self.rayon_fumee);
        w.f32(self.vent_fumee);
        w.f32(self.migration);
        w.u32(self.duree_attirance);
        w.f32(self.rayon_contact);
        w.u32(self.delai_zombification);
        w.u32(self.duree_brulure);
        w.f32(self.souffle_letal);
        w.f32(self.morsure_interieur);
        w.f32(self.coups);
        w.f32(self.entassement);
        w.f32(self.escalade);
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; il désigne des objets déjà lus.
    pub(super) fn lire(r: &mut Reader<'_>, _: &Contenu, id: String) -> Result<TypeZombie> {
        let z = TypeZombie {
            id,
            vitesse_errance: fini(r)?,
            vitesse_course: fini(r)?,
            ecart_vitesse: fini(r)?,
            ecart_direction: fini(r)?,
            facteur_eau: fini(r)?,
            periode_cap: r.u32()?,
            cos_demi_cone: fini(r)?,
            portee_vue: fini(r)?,
            portee_vue_ville: fini(r)?,
            bati_ville: fini(r)?,
            vue_de_nuit: VueDeNuit::lire(r)?,
            rayon_odorat: fini(r)?,
            perception_errance: r.u32()?,
            perception_chasse: r.u32()?,
            memoire_proie: r.u32()?,
            rayon_relais: fini(r)?,
            fraicheur_alerte: r.u32()?,
            rayon_fumee: fini(r)?,
            vent_fumee: fini(r)?,
            migration: fini(r)?,
            duree_attirance: r.u32()?,
            rayon_contact: fini(r)?,
            delai_zombification: r.u32()?,
            duree_brulure: r.u32()?,
            souffle_letal: fini(r)?,
            morsure_interieur: fini(r)?,
            coups: fini(r)?,
            entassement: fini(r)?,
            escalade: fini(r)?,
        };
        let valide = z.coups >= 0.0 && z.entassement >= 0.0 && z.escalade > 0.0 && z.escalade <= 1.0;
        let vue = (0.0..=z.portee_vue).contains(&z.portee_vue_ville) && z.bati_ville > 0.0 && z.bati_ville <= 1.0;
        let stimuli = z.vent_fumee > 0.0 && (0.0..=1.0).contains(&z.migration);
        if valide && vue && stimuli { Ok(z) } else { Err(Invalid) }
    }
}

impl ClasseItineraire {
    /// Part de sa vitesse que lui laisse la météo `m` (A-11) : sur une chaussée revêtue, la neige et
    /// le verglas ; ailleurs (chemins compris), la pluie.
    pub fn allure(&self, revetue: bool, m: &MeteoLocale) -> f32 {
        let (part, force) = if revetue { (self.neige, m.glissance()) } else { (self.pluie, m.boue()) };
        1.0 - (1.0 - part) * force
    }

    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer, _: &Contenu) {
        w.u16(self.masse_t);
        w.u16(self.largeur_dm);
        w.u16(self.hauteur_dm);
        w.u8(self.chenille as u8);
        for v in self.vmax {
            w.u16(v);
        }
        w.f32(self.pluie);
        w.f32(self.neige);
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; il désigne des objets déjà lus.
    pub(super) fn lire(r: &mut Reader<'_>, _: &Contenu, id: String) -> Result<ClasseItineraire> {
        let (masse_t, largeur_dm, hauteur_dm) = (r.u16()?, r.u16()?, r.u16()?);
        let chenille = match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err(Invalid),
        };
        let mut vmax = [0; 7];
        for v in &mut vmax {
            *v = r.u16()?;
        }
        let (pluie, neige) = (fini(r)?, fini(r)?);
        if [pluie, neige].iter().any(|v| *v <= 0.0 || *v > 1.0) {
            return Err(Invalid);
        }
        Ok(ClasseItineraire { id, masse_t, largeur_dm, hauteur_dm, chenille, vmax, pluie, neige })
    }
}

/// Écrit des tiles : leur compte, puis chacune.
fn ecrire_tiles(w: &mut Writer, tiles: &[TileId]) {
    w.varint(tiles.len() as u64);
    for t in tiles {
        w.tile(*t);
    }
}

/// Lit ce qu'écrit [`ecrire_tiles`] : des tiles strictement croissantes.
fn lire_tiles(r: &mut Reader<'_>) -> Result<Vec<TileId>> {
    let k = r.count()?;
    let mut tiles: Vec<TileId> = Vec::with_capacity(k / 8);
    for _ in 0..k {
        let t = r.tile()?;
        if tiles.last().is_some_and(|p| *p >= t) {
            return Err(Invalid);
        }
        tiles.push(t);
    }
    Ok(tiles)
}

impl SurchargeMaree {
    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer, _: &Contenu) {
        w.tile(self.source);
        ecrire_tiles(w, &self.tiles);
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; il désigne des objets déjà lus.
    /// `surchargees` : les tiles déjà surchargées, par toute surcharge lue avant.
    pub(super) fn lire(r: &mut Reader<'_>, id: String, surchargees: &mut BTreeSet<TileId>) -> Result<SurchargeMaree> {
        let source = r.tile()?;
        let tiles = lire_tiles(r)?;
        if tiles.contains(&source) || !tiles.iter().all(|t| surchargees.insert(*t)) {
            return Err(Invalid);
        }
        Ok(SurchargeMaree { id, source, tiles })
    }
}

fn encode(c: &Contenu) -> Vec<u8> {
    let mut w = Writer::default();
    w.bytes(MAGIC);
    w.u8(FORMAT);
    w.varint(c.mods.len() as u64);
    for (id, version) in &c.mods {
        w.string(id);
        w.string(version);
    }
    ecrire_objets(&mut w, &c.ressources, |x: &TypeRessource| &x.id, |w, x| x.ecrire(w, c));
    match &c.emballages {
        None => w.u8(0),
        Some(x) => {
            w.u8(1);
            x.ecrire(&mut w);
        }
    }
    ecrire_objets(&mut w, &c.zombies, |x: &TypeZombie| &x.id, |w, x| x.ecrire(w, c));
    ecrire_objets(&mut w, &c.itineraires, |x: &ClasseItineraire| &x.id, |w, x| x.ecrire(w, c));
    ecrire_objets(&mut w, &c.armes, |x: &TypeArme| &x.id, |w, x| x.ecrire(w, c));
    w.varint(c.bombes.len() as u64);
    for b in &c.bombes {
        w.string(&b.id);
        bombes::ecrire(&mut w, b);
    }
    w.varint(c.combustibles.len() as u64);
    for x in &c.combustibles {
        w.string(&x.id);
        combustibles::ecrire(&mut w, x);
    }
    ecrire_objets(&mut w, &c.essences, |x: &TypeEssence| &x.id, |w, x| x.ecrire(w));
    ecrire_objets(&mut w, &c.peuplements, |x: &TypePeuplement| &x.id, |w, x| x.ecrire(w));
    w.varint(c.ouvrages.len() as u64);
    for o in &c.ouvrages {
        w.string(&o.id);
        ouvrages::ecrire(&mut w, o);
    }
    ecrire_objets(&mut w, &c.unites, |x: &TypeUnite| &x.id, |w, x| x.ecrire(w, c));
    ecrire_objets(&mut w, &c.aeronefs, |x: &TypeAeronef| &x.id, |w, x| x.ecrire(w, c));
    ecrire_objets(&mut w, &c.navires, |x: &TypeNavire| &x.id, |w, x| x.ecrire(w, c));
    ecrire_objets(&mut w, &c.trains, |x: &TypeTrain| &x.id, |w, x| x.ecrire(w));
    ecrire_objets(&mut w, &c.constructions, |x: &TypeConstruction| &x.id, |w, x| x.ecrire(w, c));
    ecrire_objets(&mut w, &c.plans, |x: &Plan| &x.id, |w, x| x.ecrire(w, c));
    ecrire_objets(&mut w, &c.commandements, |x: &Commandement| &x.id, |w, x| x.ecrire(w));
    ecrire_objets(&mut w, &c.regiments, |x: &Regiment| &x.id, |w, x| x.ecrire(w, c));
    ecrire_objets(&mut w, &c.formations, |x: &TypeFormation| &x.id, |w, x| x.ecrire(w, c));
    ecrire_objets(&mut w, &c.recettes, |x: &Recette| &x.id, |w, x| x.ecrire(w));
    ecrire_objets(&mut w, &c.metiers, |x: &Metier| &x.id, |w, x| x.ecrire(w));
    ecrire_objets(&mut w, &c.categories_lieux, |x: &String| x, |_, _| ());
    ecrire_objets(&mut w, &c.lieux, |x: &TypeLieu| &x.id, |w, x| x.ecrire(w, c));
    ecrire_objets(&mut w, &c.scenarios, |x: &Scenario| &x.id, |w, x| x.ecrire(w, c));
    ecrire_objets(&mut w, &c.surcharges_marees, |x: &SurchargeMaree| &x.id, |w, x| x.ecrire(w, c));
    ecrire_objets(&mut w, &c.fleuves, |x: &Fleuve| &x.id, |w, x| x.ecrire(w));
    ecrire_objets(&mut w, &c.surcharges_batiments, |x: &SurchargeBatiments| &x.id, |w, x| x.batiments.ecrire(w));
    w.varint(c.charges_ponts.len() as u64);
    for x in &c.charges_ponts {
        w.varint(x.pont);
        w.u16(x.charge_t);
    }
    match &c.sante {
        None => w.u8(0),
        Some(x) => {
            w.u8(1);
            x.ecrire(&mut w);
        }
    }
    feu::ecrire_option(&mut w, c.feu.as_ref(), ReglesFeu::ecrire);
    feu::ecrire_option(&mut w, c.batiments.as_ref(), ReglesBatiments::ecrire);
    feu::ecrire_option(&mut w, c.gravats.as_ref(), ReglesGravats::ecrire);
    feu::ecrire_option(&mut w, c.crateres.as_ref(), ReglesCrateres::ecrire);
    feu::ecrire_option(&mut w, c.eaux.as_ref(), ReglesEaux::ecrire);
    feu::ecrire_option(&mut w, c.epaves.as_ref(), ReglesEpaves::ecrire);
    feu::ecrire_option(&mut w, c.marche.as_ref(), ReglesMarche::ecrire);
    feu::ecrire_option(&mut w, c.colons.as_ref(), ReglesColons::ecrire);
    feu::ecrire_option(&mut w, c.oceans.as_ref(), Oceans::ecrire);
    w.varint(c.textes.len() as u64);
    for t in &c.textes {
        w.string(&t.module);
        w.string(&t.chemin);
        w.string(&t.source);
    }
    w.buf
}

/// Réel fini.
fn fini(r: &mut Reader<'_>) -> Result<f32> {
    let v = r.f32()?;
    if v.is_finite() { Ok(v) } else { Err(Invalid) }
}

/// Identifiant valide.
fn identifiant(r: &mut Reader<'_>) -> Result<String> {
    let id = r.string()?;
    if identifiant_valide(&id) { Ok(id) } else { Err(Invalid) }
}

/// Numéro de l'objet `id` dans `liste` : son rang, que les parties gardent. Les objets n'y sont pas triés : un nouveau
/// vient après tous les autres, qui gardent leur numéro d'une version à l'autre.
pub fn numero<T>(liste: &[T], nom: impl Fn(&T) -> &String, id: &str) -> Option<usize> {
    liste.iter().position(|x| nom(x) == id)
}

/// Écrit une liste d'objets, que [`liste`] relit : leur nombre, puis chacun après son identifiant.
fn ecrire_objets<T>(w: &mut Writer, v: &[T], id: impl Fn(&T) -> &str, ecrire: impl Fn(&mut Writer, &T)) {
    w.varint(v.len() as u64);
    for x in v {
        w.string(id(x));
        ecrire(w, x);
    }
}

/// Lit une liste d'au plus `max` objets, chacun d'un autre identifiant (`id`), dans l'ordre de leurs numéros ; `lire` lit un
/// objet d'identifiant donné, après ceux déjà lus.
fn liste<T>(
    r: &mut Reader<'_>,
    max: usize,
    id: impl Fn(&T) -> &str,
    mut lire: impl FnMut(&mut Reader<'_>, &[T], String) -> Result<T>,
) -> Result<Vec<T>> {
    let n = r.count()?;
    if n > max {
        return Err(Invalid);
    }
    let mut v: Vec<T> = Vec::with_capacity(n.min(256));
    for _ in 0..n {
        let i = identifiant(r)?;
        let x = lire(r, &v, i)?;
        v.push(x);
    }
    let distincts: BTreeSet<&str> = v.iter().map(&id).collect();
    if distincts.len() < v.len() { Err(Invalid) } else { Ok(v) }
}

/// Écrit le carburant d'un moteur, et celui qu'il brûle à défaut.
fn ecrire_carburants(w: &mut Writer, carburant: IdRessource, secours: Option<IdRessource>) {
    w.u16(carburant.0);
    w.u8(u8::from(secours.is_some()));
    if let Some(x) = secours {
        w.u16(x.0);
    }
}

/// Lit le carburant d'un moteur, et celui qu'il brûle à défaut : un autre.
fn lire_carburants(r: &mut Reader<'_>, c: &Contenu) -> Result<(IdRessource, Option<IdRessource>)> {
    let carburant = ressource(r, c)?;
    let secours = match r.u8()? {
        0 => None,
        1 => Some(ressource(r, c)?),
        _ => return Err(Invalid),
    };
    if secours == Some(carburant) { Err(Invalid) } else { Ok((carburant, secours)) }
}

/// Indice d'une ressource déjà décodée.
fn ressource(r: &mut Reader<'_>, c: &Contenu) -> Result<IdRessource> {
    let x = IdRessource(r.u16()?);
    if (x.0 as usize) < c.ressources.len() { Ok(x) } else { Err(Invalid) }
}

/// Écrit un coût, un stock ou une cargaison : leur compte, puis (ressource, quantité).
fn ecrire_lots(w: &mut Writer, cout: &[(IdRessource, f32)]) {
    w.varint(cout.len() as u64);
    for (ressource, quantite) in cout {
        w.u16(ressource.0);
        w.f32(*quantite);
    }
}

/// Lit ce qu'écrit [`ecrire_lots`] : ressources strictement croissantes, quantités de 0 ou plus (un dépôt vide).
fn lire_stocks(r: &mut Reader<'_>, c: &Contenu) -> Result<Vec<(IdRessource, f32)>> {
    let k = r.count()?;
    let mut stocks: Vec<(IdRessource, f32)> = Vec::with_capacity(k / 8);
    for _ in 0..k {
        let (x, q) = (ressource(r, c)?, fini(r)?);
        if q < 0.0 || stocks.last().is_some_and(|(p, _)| *p >= x) {
            return Err(Invalid);
        }
        stocks.push((x, q));
    }
    Ok(stocks)
}

/// Des lots sans quantité nulle : un coût, ce qu'on porte.
fn lire_lots(r: &mut Reader<'_>, c: &Contenu) -> Result<Vec<(IdRessource, f32)>> {
    let lots = lire_stocks(r, c)?;
    if lots.iter().any(|(_, q)| *q <= 0.0) { Err(Invalid) } else { Ok(lots) }
}

fn decode(b: &[u8]) -> Result<Contenu> {
    let mut r = Reader::new(b);
    if &r.bytes::<4>()? != MAGIC || r.u8()? != FORMAT {
        return Err(Invalid);
    }
    let mut c = Contenu::default();
    for _ in 0..r.count()? {
        let id = r.string()?;
        let version = r.string()?;
        if !identifiant_valide(&id) || c.mods.iter().any(|(m, _)| *m == id) {
            return Err(Invalid);
        }
        c.mods.push((id, version));
    }
    c.ressources =
        liste(&mut r, u16::MAX as usize, |x: &TypeRessource| &x.id, |r, _, id| TypeRessource::lire(r, &c, id))?;
    c.emballages = match r.u8()? {
        0 => None,
        1 => Some(Emballages::lire(&mut r, &c)?),
        _ => return Err(Invalid),
    };
    c.zombies = liste(&mut r, u16::MAX as usize, |x: &TypeZombie| &x.id, |r, _, id| TypeZombie::lire(r, &c, id))?;
    c.itineraires =
        liste(&mut r, u8::MAX as usize, |x: &ClasseItineraire| &x.id, |r, _, id| ClasseItineraire::lire(r, &c, id))?;
    c.armes = liste(&mut r, u16::MAX as usize, |x: &TypeArme| &x.id, |r, _, id| TypeArme::lire(r, &c, id))?;
    c.bombes = liste(&mut r, u16::MAX as usize, |b: &TypeBombe| &b.id, |r, _, id| bombes::lire(r, &c, id))?;
    // Obus des armes à tir indirect : des bombes du catalogue.
    if c.armes.iter().flat_map(|a| &a.munitions).filter_map(|m| m.obus).any(|b| b.0 as usize >= c.bombes.len()) {
        return Err(Invalid);
    }
    let max = crate::tile::codes::VEGETATION.len();
    c.combustibles = liste(&mut r, max, |x: &TypeCombustible| &x.id, combustibles::lire)?;
    c.essences = liste(&mut r, Essence::TOUTES.len(), |x: &TypeEssence| &x.id, TypeEssence::lire)?;
    c.peuplements =
        liste(&mut r, max, |x: &TypePeuplement| &x.id, |r, avant, id| TypePeuplement::lire(r, avant, &c.essences, id))?;
    c.ouvrages = liste(&mut r, u8::MAX as usize, |x: &TypeOuvrage| &x.id, ouvrages::lire)?;
    c.unites = liste(&mut r, u16::MAX as usize, |x: &TypeUnite| &x.id, |r, _, id| TypeUnite::lire(r, &c, id))?;
    // Un poste à l'arrière est un fantassin, autre que soi.
    for (k, u) in c.unites.iter().enumerate() {
        if let Some(x) = u.reaffectation
            && (x.0 as usize == k || c.unites.get(x.0 as usize).is_none_or(|t| t.vehicule.is_some()))
        {
            return Err(Invalid);
        }
    }
    c.aeronefs = liste(&mut r, u16::MAX as usize, |x: &TypeAeronef| &x.id, |r, _, id| TypeAeronef::lire(r, &c, id))?;
    c.navires = liste(&mut r, u16::MAX as usize, |x: &TypeNavire| &x.id, |r, _, id| TypeNavire::lire(r, &c, id))?;
    c.trains = liste(&mut r, u16::MAX as usize, |x: &TypeTrain| &x.id, TypeTrain::lire)?;
    c.constructions =
        liste(&mut r, u16::MAX as usize, |x: &TypeConstruction| &x.id, |r, _, id| TypeConstruction::lire(r, &c, id))?;
    // Plateformes de largage : des constructions du catalogue.
    if c.aeronefs.iter().filter_map(|a| a.largage).any(|l| l.plateforme.0 as usize >= c.constructions.len()) {
        return Err(Invalid);
    }
    c.plans = liste(&mut r, usize::MAX, |x: &Plan| &x.id, |r, _, id| Plan::lire(r, &c, id))?;
    c.commandements = lire_commandements(&mut r)?;
    c.regiments = liste(&mut r, u16::MAX as usize, |x: &Regiment| &x.id, |r, _, id| Regiment::lire(r, &c, id))?;
    // Une remise en état réservée à des régiments du catalogue.
    if c.constructions.iter().flat_map(|t| &t.regiments).any(|x| x.0 as usize >= c.regiments.len()) {
        return Err(Invalid);
    }
    c.formations =
        liste(&mut r, u16::MAX as usize, |x: &TypeFormation| &x.id, |r, _, id| TypeFormation::lire(r, &c, id))?;
    // Subordonnées d'un échelon plus petit (donc sans cycle), effectifs bornés.
    effectifs(&c.formations).ok_or(Invalid)?;
    let instruite = |(k, f): (usize, &TypeFormation)| f.instruction.is_some().then_some(IdFormation(k as u16));
    if !c.formations.iter().enumerate().filter_map(instruite).all(|id| tous(&c, id, TypeUnite::a_pied)) {
        return Err(Invalid);
    }
    c.recettes = liste(&mut r, u16::MAX as usize, |x: &Recette| &x.id, |r, _, id| Recette::lire(r, &c, id))?;
    c.metiers = liste(&mut r, u16::MAX as usize, |x: &Metier| &x.id, Metier::lire)?;
    c.categories_lieux = lieux::lire_categories(&mut r)?;
    c.lieux = liste(&mut r, u8::MAX as usize, |x: &TypeLieu| &x.id, |r, avant, id| TypeLieu::lire(r, &c, avant, id))?;
    c.scenarios = liste(&mut r, usize::MAX, |x: &Scenario| &x.id, |r, _, id| Scenario::lire(r, &c, id))?;
    // Surcharges de marée : une tile surchargée une seule fois, jamais source d'elle-même.
    let mut surchargees = BTreeSet::new();
    c.surcharges_marees = liste(
        &mut r,
        usize::MAX,
        |x: &SurchargeMaree| &x.id,
        |r, _, id| SurchargeMaree::lire(r, id, &mut surchargees),
    )?;
    c.fleuves = liste(&mut r, usize::MAX, |x: &Fleuve| &x.id, |r, _, id| Fleuve::lire(r, id))?;
    c.surcharges_batiments = liste(&mut r, usize::MAX, |x: &SurchargeBatiments| &x.id, SurchargeBatiments::lire)?;
    for _ in 0..r.count()? {
        let x = ChargePont { pont: r.varint()?, charge_t: r.u16()? };
        if x.charge_t == 0 || c.charges_ponts.last().is_some_and(|p| p.pont >= x.pont) {
            return Err(Invalid);
        }
        c.charges_ponts.push(x);
    }
    c.sante = match r.u8()? {
        0 => None,
        1 => Some(ReglesSante::lire(&mut r, &c)?),
        _ => return Err(Invalid),
    };
    // Un facteur de vitesse du délai, des chances : au plus 1.
    let parts =
        |s: ReglesSante| [s.moral_en_sac, s.stabilisation, s.risque_brulure, s.risque_fumee, s.risque_effondrement];
    if c.sante.is_some_and(|s| parts(s).iter().any(|x| *x > 1.0)) {
        return Err(Invalid);
    }
    c.feu = feu::lire_option(&mut r, ReglesFeu::lire)?;
    c.batiments = feu::lire_option(&mut r, ReglesBatiments::lire)?;
    c.gravats = feu::lire_option(&mut r, ReglesGravats::lire)?;
    c.crateres = feu::lire_option(&mut r, ReglesCrateres::lire)?;
    c.eaux = feu::lire_option(&mut r, ReglesEaux::lire)?;
    c.epaves = feu::lire_option(&mut r, |r| ReglesEpaves::lire(r, &c))?;
    c.marche = feu::lire_option(&mut r, ReglesMarche::lire)?;
    c.colons = feu::lire_option(&mut r, |r| ReglesColons::lire(r, &c))?;
    c.oceans = feu::lire_option(&mut r, Oceans::lire)?;
    // Un civil mange les vivres des colons.
    if c.colons.is_none() && c.unites.iter().any(|u| u.civil) {
        return Err(Invalid);
    }
    // Inventaires des soldats : leur plein y tient.
    if !inventaire::pleins_valides(&c) {
        return Err(Invalid);
    }
    for _ in 0..r.count()? {
        let module = r.string()?;
        if !c.mods.iter().any(|(m, _)| *m == module) {
            return Err(Invalid);
        }
        c.textes.push(Textes { module, chemin: r.string()?, source: r.string()? });
    }
    r.finish()?;
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_du_scenario() {
        // Nord, est, sud, ouest : un quart de tour, 0, trois quarts, une moitié depuis l'est.
        assert_eq!([0.0, 90.0, 180.0, 270.0, 360.0].map(cap_scenario), [64, 0, 192, 128, 64]);
        assert_eq!(cap_scenario(-90.0), 128);
        // Un seizième de tour (22,5°) : 16 pas de 1/256.
        assert_eq!(cap_scenario(22.5), 48);
        for cap in 0..=255u8 {
            assert_eq!(cap_scenario(degres_scenario(cap)), cap);
        }
        assert_eq!(degres_scenario(64), 0.0);
        assert_eq!(degres_scenario(0), 90.0);
    }
}
