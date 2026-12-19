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
//! Ordre de l'encodage : mods, ressources, zombies, itinéraires, armes, bombes, combustibles,
//! unités, aéronefs, constructions, régiments, formations, scénarios, surcharges de marée, règles
//! de santé, textes ; chaque liste ne renvoie qu'à celles d'avant (sauf la réaffectation d'un type
//! d'unité, qui peut viser n'importe quel type, et les subordonnées d'une formation, n'importe
//! quelle formation d'un échelon plus petit). Décodage strict :
//! identifiants valides et triés, indices dans les bornes, réels finis ; une
//! seule écriture possible, fuzzée.

use crate::codec::{Invalid, Reader, Result, Writer};
use crate::geo::{Pos, TileId, ZONES};
pub use crate::protocol::Echelon;

/// Version de l'encodage binaire du catalogue.
pub const FORMAT: u8 = 31;
const MAGIC: &[u8; 4] = b"CATA";

/// Identifiant d'objet ou de mod : minuscules ASCII, chiffres, tirets, commence par une lettre.
/// C'est aussi un identifiant Fluent valide et un nom de fichier du projet.
pub fn identifiant_valide(id: &str) -> bool {
    let mut o = id.bytes();
    matches!(o.next(), Some(b'a'..=b'z'))
        && id.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'))
        && !id.ends_with('-')
        && !id.contains("--")
}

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
    /// Portée de la vue (m) ; le bâti la coupe.
    pub portee_vue: f32,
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
    /// m.
    pub rayon_fumee: f32,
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
}

/// Indice d'une classe d'itinéraire dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdItineraire(pub u8);

/// Classe d'itinéraire compilée, dans les unités du graphe routier.
#[derive(Debug, Clone, PartialEq, Eq)]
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
}

/// Indice d'une arme dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdArme(pub u16);

/// Arme compilée (balles) : temps en secondes, distances en mètres.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeArme {
    /// Identifiant.
    pub id: String,
    /// Munitions qu'elle tire, dans l'ordre de préférence : elle tire la première qu'elle a
    /// (1 à [`MAX_MUNITIONS_ARME`], ressources différentes).
    pub munitions: Vec<MunitionArme>,
    /// Portée de tir (m).
    pub portee: f32,
    /// Portée sur un zombie qui erre (m) : on ne réveille pas la horde de loin.
    pub portee_errants: f32,
    /// Secondes entre deux coups d'une rafale.
    pub intervalle: f32,
    /// Coups par rafale, [min, max].
    pub rafale: [u16; 2],
    /// Pause entre deux rafales (s), [min, max].
    pub pause: [f32; 2],
    /// Coups par chargeur.
    pub chargeur: u16,
    /// Rechargement (s).
    pub rechargement: f32,
    /// Temps de réaction au premier contact (s), [min, max].
    pub reaction: [f32; 2],
    /// Probabilité d'abattre au contact.
    pub touche_pres: f32,
    /// Distance de décroissance de la probabilité (m).
    pub distance_touche: f32,
    /// Probabilité plancher, au loin.
    pub touche_plancher: f32,
    /// Facteur de la probabilité quand le tireur se déplace.
    pub facteur_mouvement: f32,
    /// Portée du bruit d'un tir (m) : les zombies qui l'entendent y vont (ZOMBIES.md).
    pub portee_bruit: f32,
    /// Arme en tourelle (canon, coaxiale) : elle ne tire que dans l'axe de la tourelle,
    /// qui tourne vers la cible à la vitesse du véhicule ; sinon, tout autour (tourelleau,
    /// arme individuelle).
    pub tourelle: bool,
    /// Tir indirect (artillerie) : l'arme ne choisit pas ses cibles, elle tire sur ordre
    /// (mission de feu, D-02) des obus qui volent jusqu'à leur point d'impact ; ses
    /// munitions ont chacune leur obus. Elle ne tire jamais au contact.
    pub indirect: Option<TirIndirect>,
    /// Zombies au moins dans le rayon d'effet de sa munition, autour de la cible, pour
    /// qu'elle tire (au moins 1) : une roquette ou un missile antichar ne part que sur un
    /// groupe, pas sur un zombie seul (1 : tout zombie).
    pub groupe_min: u16,
}

/// Tir indirect d'une arme (artillerie) : mètres, secondes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TirIndirect {
    /// Portée minimale (m).
    pub portee_min: f32,
    /// Portée maximale (m) : une mission de feu plus loin est refusée.
    pub portee_max: f32,
    /// Mise en batterie, de l'arrêt au premier coup (s).
    pub mise_en_batterie: f32,
}

/// Munitions au plus d'une arme.
pub const MAX_MUNITIONS_ARME: usize = 4;

/// Une munition d'une arme et son effet (RESOURCES.md : une ressource par variante).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MunitionArme {
    /// Ressource.
    pub ressource: IdRessource,
    /// Rayon d'effet d'un projectile explosif (m) : 0 pour une balle ou un obus flèche, qui
    /// n'atteint que le zombie visé ; au-delà, l'obus éclate au point d'impact et tue dans ce rayon.
    pub rayon_effet: f32,
    /// Efficacité sur un zombie, dans [0, 1] : facteur de la probabilité d'abattre (un obus
    /// flèche traverse le zombie sans l'arrêter : faible).
    pub efficacite: f32,
    /// Tir indirect : l'obus tiré (vol, souffle, feu, bruit), décrit comme une bombe ; `None`
    /// pour une arme à tir direct.
    pub obus: Option<IdBombe>,
    /// Munition incendiaire (lance-flammes, grenade incendiaire ; tir direct seulement) : au
    /// lieu d'abattre, elle enflamme le zombie touché (ceux de son rayon d'effet) et allume la
    /// végétation au point d'impact.
    pub incendiaire: bool,
    /// Vitesse du projectile au départ (m/s), tir direct : le coup produit son effet à son
    /// arrivée, et les clients dessinent le projectile à cette vitesse ; 0 au tir indirect, où
    /// l'obus vole comme une bombe.
    pub vitesse: f32,
}

impl TypeArme {
    /// Probabilité qu'un coup de la munition `m` abatte un zombie à `distance` m.
    pub fn probabilite(&self, m: usize, distance: f32, en_mouvement: bool) -> f32 {
        let p = self.touche_pres * (-distance / self.distance_touche).exp() + self.touche_plancher;
        let e = self.munitions.get(m).map_or(0.0, |x| x.efficacite);
        (if en_mouvement { p * self.facteur_mouvement } else { p } * e).clamp(0.0, 1.0)
    }
}

/// Indice d'une bombe dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdBombe(pub u16);

/// Bombe guidée compilée (aéronefs, axe de frappe), obus, roquette ou missile : larguée ou
/// tirée sur un point, elle y vole et y explose (G-05). Mètres, secondes.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeBombe {
    /// Identifiant.
    pub id: String,
    /// Munition.
    pub munition: IdRessource,
    /// Distance au point visé sous laquelle l'aéronef la largue (m).
    pub portee_largage: f32,
    /// Vitesse moyenne de son vol, du largage à l'impact (m/s).
    pub vitesse: f32,
    /// Écart de l'impact au point visé, au plus (m), quand un JTAC guide la frappe
    /// ([`TypeUnite::guidage`]).
    pub precision: f32,
    /// Écart de l'impact au point visé, au plus (m), sans JTAC : au moins la précision.
    pub ecart_sans_guidage: f32,
    /// Rendement de sa charge (kg d'équivalent TNT, [`TypeBombe::explosion`]) ; 0 : charge nucléaire.
    pub rendement: f32,
    /// Rayon de ses éclats (m), qui blessent les humains à découvert ; 0 : sans éclats.
    pub rayon_eclats: f32,
    /// Rayon où elle allume la végétation (m) ; 0 : elle n'allume rien.
    pub rayon_feu: f32,
    /// Portée du bruit de l'explosion (m) : les zombies qui l'entendent y vont.
    pub portee_bruit: f32,
    /// Charge nucléaire (G-05) : à la place du rendement, une explosion aérienne au-dessus de
    /// chaque point visé, dont le serveur tire feux, dégâts et victimes.
    pub nucleaire: Option<ChargeNucleaire>,
}

/// Têtes au plus d'un missile à têtes multiples (MIRV).
pub const MAX_TETES: usize = 16;

/// Charge nucléaire d'une bombe ou d'un missile (G-05) : explosion aérienne.
#[derive(Debug, Clone, PartialEq)]
pub struct ChargeNucleaire {
    /// Rendement d'une tête (kt), dans ]0, 1000].
    pub kt: f32,
    /// Hauteur de l'explosion au-dessus du sol (m), dans [0, 5000].
    pub hauteur: f32,
    /// Têtes, de 1 à [`MAX_TETES`] : une cible chacune, choisie par le joueur (MIRV).
    pub tetes: u8,
    /// Missile balistique tiré d'un SNLE ; `None` : tiré d'un avion, comme une bombe.
    pub balistique: Option<Balistique>,
}

/// Missile balistique d'un SNLE (G-05, H-04) : l'ordre, une fois le vote acquis, est transmis
/// par le CTM, puis le missile vole un temps fixe, quelle que soit la cible ; un tir ordonné
/// part même si le CTM tombe entre-temps.
#[derive(Debug, Clone, PartialEq)]
pub struct Balistique {
    /// Durée de la transmission de l'ordre (s).
    pub transmission: f32,
    /// Durée du vol (s).
    pub vol: f32,
    /// Écart entre l'arrivée de deux têtes (s).
    pub ecart_tetes: f32,
    /// Ce qu'il faut au CTM pour émettre.
    pub ctm: ReglesCtm,
}

/// Ce qu'il faut au CTM (lieu de catégorie `ctm`) pour transmettre un ordre de tir : une
/// garnison du génie dans son emprise, et du carburant pour ses groupes électrogènes, pris à
/// un dépôt de l'emprise (l'électricité régionale n'est pas simulée).
#[derive(Debug, Clone, PartialEq)]
pub struct ReglesCtm {
    /// Rayon de l'emprise autour du lieu (m).
    pub rayon: f32,
    /// Garnison : au moins ce nombre d'unités de `unites` dans l'emprise.
    pub garnison: u16,
    /// Types d'unités qui comptent pour la garnison (le génie), strictement croissants.
    pub unites: Vec<IdUnite>,
    /// Carburant des groupes électrogènes.
    pub carburant: IdRessource,
    /// Carburant consommé par une transmission (unité de la ressource).
    pub consommation: f32,
}

/// Indice d'un combustible dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdCombustible(pub u8);

/// Combustible compilé (SYSTEMES, feu ; A-06) : comment brûle une classe de végétation
/// de l'occupation du sol. Mètres, secondes.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeCombustible {
    /// Identifiant.
    pub id: String,
    /// Classe de végétation de l'occupation (1 à 10, [`VEGETATION`](crate::tile::codes::VEGETATION)),
    /// une par combustible.
    pub vegetation: u8,
    /// Vitesse de propagation sans vent, végétation sèche (m/s).
    pub vitesse: f32,
    /// Durée de combustion d'une case (s).
    pub duree: f32,
    /// Effet du vent (par m/s) : la vitesse est multipliée par exp(facteur × vent dans le sens du feu).
    pub facteur_vent: f32,
    /// Humidité de l'air (%) à partir de laquelle le feu ne se propage plus.
    pub humidite_extinction: f32,
    /// Seuil médian d'allumage par l'éclair d'une explosion nucléaire (cal/cm²), à 100 et à
    /// 300 kt, air sec (G-05) ; interpolé en log entre les deux.
    pub seuils_allumage: [f32; 2],
}

/// Indice d'un type d'unité dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdUnite(pub u16);

/// Type d'unité compilé (UNITS.md) : un soldat, ou un véhicule terrestre (avec sa [`Motorisation`]).
#[derive(Debug, Clone, PartialEq)]
pub struct TypeUnite {
    /// Identifiant.
    pub id: String,
    /// Classe d'itinéraire sur le réseau routier.
    pub itineraire: IdItineraire,
    /// Vitesse de marche (m/s).
    pub vitesse_marche: f32,
    /// Vitesse de course (m/s).
    pub vitesse_course: f32,
    /// Armes, la principale d'abord ([`MAX_ARMES_UNITE`] au plus, chacune une fois).
    pub armes: Vec<Dotation>,
    /// Motorisation, pour un véhicule : carburant, passagers.
    pub vehicule: Option<Motorisation>,
    /// Seuil de l'alerte « munitions basses » (D-04) : part de la dotation, dans [0, 1],
    /// comparée arme par arme.
    pub seuil_alerte: f32,
    /// Équipe sanitaire (A-16) : elle manipule les corps sans risque de tomber malade.
    pub sanitaire: bool,
    /// Poste à l'arrière d'un amputé de ce type, pertinent pour son métier (A-18) : un autre
    /// type d'unité, non combattant ; sans poste, l'amputé devient blessé de guerre.
    pub reaffectation: Option<IdUnite>,
    /// Infirmier de combat (A-18), un fantassin : il soigne les blessés légers à portée avec
    /// sa trousse et stabilise les blessés graves ([`ReglesSante`]).
    pub infirmier: bool,
    /// JTAC : distance (m) sous laquelle il guide une frappe (bombe, obus, roquette) sur son
    /// point visé, qui a alors la précision de sa bombe ; 0 : il ne guide pas.
    pub guidage: f32,
    /// Rayon (m) de ses drones de reconnaissance : les tiles à cette distance s'activent ;
    /// 0 : sans drones.
    pub reconnaissance: f32,
    /// Expérience au départ, dans [0, 1] (A-18) : celle des forces spéciales.
    pub experience: f32,
}

/// Armes d'une unité au plus.
pub const MAX_ARMES_UNITE: usize = 4;
/// Hauteur de croisière au plus d'un aéronef armé (m) : celle d'un tir vu par le client.
pub const HAUTEUR_TIR_MAX: f32 = 255.0;
/// Portée de guidage d'un JTAC au plus (m).
pub const GUIDAGE_MAX: f32 = 20_000.0;
/// Rayon des drones de reconnaissance au plus (m) : il active les tiles qu'il couvre.
pub const RECONNAISSANCE_MAX: f32 = 5_000.0;

/// Une arme d'une unité et ses coups au départ, munition par munition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dotation {
    /// Arme.
    pub arme: IdArme,
    /// Coups portés au départ, par munition de l'arme (dans son ordre) ; 0 au-delà.
    pub coups: [u32; MAX_MUNITIONS_ARME],
}

impl Dotation {
    /// Coups au départ, toutes munitions.
    pub fn total(&self) -> u32 {
        self.coups.iter().sum()
    }
}

impl TypeUnite {
    /// Arme principale, s'il en a une.
    pub fn arme(&self) -> Option<IdArme> {
        self.armes.first().map(|d| d.arme)
    }
}

/// Motorisation d'un véhicule terrestre (SYSTEMES, véhicules) : il roule tant
/// qu'il a du carburant, emporte des passagers et s'entend. Mètres, secondes, litres.
#[derive(Debug, Clone, PartialEq)]
pub struct Motorisation {
    /// Passagers au plus (l'équipage n'en fait pas partie).
    pub places: u16,
    /// Carburant.
    pub carburant: IdRessource,
    /// Contenance du réservoir (L).
    pub reservoir: f32,
    /// Consommation en roulant (L/m).
    pub consommation: f32,
    /// Débit du plein à l'arrêt, depuis un dépôt (L/s).
    pub debit_plein: f32,
    /// Portée du bruit du moteur en marche (m) : les zombies qui l'entendent y vont.
    pub portee_bruit: f32,
    /// Écart entre deux véhicules d'une formation, ou au déploiement (m).
    pub ecart: f32,
    /// Gabarit au sol : longueur hors tout (m), canon compris.
    pub longueur: f32,
    /// Gabarit au sol : largeur hors tout (m), au plus la longueur.
    pub largeur: f32,
    /// Vitesse de rotation de la tourelle (rad/s) ; 0 : pas de tourelle.
    pub vitesse_tourelle: f32,
    /// Seuil de l'alerte « carburant bas » (D-04) : part du réservoir, dans [0, 1].
    pub seuil_alerte: f32,
    /// Fret : ce qu'il emporte en plus de ses passagers et des munitions de ses armes ;
    /// `None` : rien (un blindé). Un véhicule qui a du fret est un véhicule logistique.
    pub fret: Option<Fret>,
}

/// Fret d'un véhicule logistique (SYSTEMES, cargaison ; D-05) : des lots de ressources,
/// limités par la masse et le volume, et une citerne pour un liquide à la fois.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fret {
    /// Charge utile (kg) : masse au plus des lots, citerne comprise.
    pub masse: f32,
    /// Volume utile du plateau (L), hors citerne.
    pub volume: f32,
    /// Contenance de la citerne (L), pour une ressource comptée au litre ; 0 : pas de citerne
    /// (un liquide voyage alors en jerricans ou en fûts sur le plateau).
    pub citerne: f32,
    /// Débit du chargement et du déchargement (kg/s) : grue, hayon, équipage.
    pub debit: f32,
}

/// Indice d'un type d'aéronef dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdAeronef(pub u16);

/// Indice d'un type de navire dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdNavire(pub u16);

/// Type de navire compilé (UNITS.md, naval), version minimale : il navigue là où la mer
/// dépasse son tirant d'eau (G-02), porte des unités et des embarcations ; ni armes, ni
/// carburant, ni avions.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeNavire {
    /// Identifiant.
    pub id: String,
    /// Vitesse (m/s).
    pub vitesse: f32,
    /// Taux de virage (rad/s).
    pub virage: f32,
    /// Tirant d'eau (m) : il ne va pas là où la mer est moins profonde.
    pub tirant_eau: f32,
    /// Longueur hors tout (m).
    pub longueur: f32,
    /// Largeur (m).
    pub largeur: f32,
    /// Unités à pied à bord au plus.
    pub passagers: u16,
    /// Véhicules terrestres à bord au plus.
    pub vehicules: u16,
    /// Embarcations à bord au plus (radier), mises à l'eau par `Debarquer`.
    pub embarcations: u16,
    /// Engin de débarquement : il s'échoue sur l'estran pour débarquer ses unités, et se
    /// met à l'eau depuis le radier d'un autre navire.
    pub embarcation: bool,
    /// Portée du bruit de ses moteurs en marche (m) : les zombies qui l'entendent y vont.
    pub portee_bruit: f32,
    /// Engin de débarquement : durée d'un chargement bord à bord d'un navire (s).
    pub chargement: f32,
    /// Engin de débarquement : stocks qu'il porte d'un navire à la grève (kg).
    pub charge: f32,
    /// Pont d'envol, s'il en a un : des hélicoptères s'y posent et s'y ravitaillent.
    pub pont: Option<PontEnvol>,
}

/// Pont d'envol d'un navire : des spots d'appontage, un hélicoptère chacun.
#[derive(Debug, Clone, PartialEq)]
pub struct PontEnvol {
    /// Hauteur du pont au-dessus de la flottaison (m).
    pub hauteur: f32,
    /// Spots, dans l'ordre où ils se remplissent : écart au milieu du navire (m), vers
    /// l'avant et vers bâbord ; de 1 à [`MAX_SPOTS`], tous sur le pont.
    pub spots: Vec<[f32; 2]>,
    /// Catapultes et brins d'arrêt (porte-avions) : des avions embarqués s'y posent aussi
    /// ([`VoilureFixe::embarque`]), catapultés à l'envol.
    pub avions: bool,
}

/// Spots d'appontage d'un navire au plus.
pub const MAX_SPOTS: usize = 16;

/// Une arme de bord d'un aéronef (mitrailleuse de sabord) : elle tire seule, en vol comme
/// posé, sur ce qui est dans son secteur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArmeDeBord {
    /// Arme et coups au départ.
    pub dotation: Dotation,
    /// Milieu de son secteur de tir (rad depuis le nez, sens trigonométrique : +π/2 à gauche),
    /// dans [-π, π].
    pub axe: f32,
    /// Demi-ouverture de son secteur (rad), dans ]0, π].
    pub ouverture: f32,
}

/// Type d'aéronef compilé (UNITS.md, aérien) : vol, emport, carburant.
/// Mètres, secondes, litres.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeAeronef {
    /// Identifiant.
    pub id: String,
    /// Vitesse de croisière (m/s).
    pub vitesse: f32,
    /// Vitesse de montée et de descente (m/s).
    pub vitesse_verticale: f32,
    /// Hauteur de croisière au-dessus du sol (m).
    pub hauteur_croisiere: f32,
    /// Passagers au plus.
    pub places: u16,
    /// Carburant.
    pub carburant: IdRessource,
    /// Contenance du réservoir (L).
    pub reservoir: f32,
    /// Consommation en vol (L/s).
    pub consommation: f32,
    /// Débit du plein au sol, depuis un dépôt (L/s).
    pub debit_plein: f32,
    /// Portée du bruit du rotor ou des réacteurs en vol (m) : les zombies qui l'entendent y vont.
    pub portee_bruit: f32,
    /// Avion : il décolle et atterrit sur une piste ; `None` : hélicoptère ou drone à voilure tournante.
    pub voilure_fixe: Option<VoilureFixe>,
    /// Chargements possibles, de 0 à [`MAX_CHARGEMENTS`] : le premier au départ ; le joueur
    /// en choisit un autre posé (ordre `Armer`), servi par un dépôt à portée.
    pub chargements: Vec<Chargement>,
    /// Largage de fret en plateformes sous voile (ordre Larguer), s'il en est capable.
    pub largage: Option<LargageFret>,
    /// Fret : des lots de ressources, comme un véhicule logistique (un avion de transport) ;
    /// chargés et déchargés posé, à un dépôt à portée.
    pub fret: Option<Fret>,
    /// Rayon (m) de sa reconnaissance en vol (drone : Spy'Ranger) : les tiles à cette
    /// distance de son point d'observation s'activent ; 0 : aucune.
    pub reconnaissance: f32,
    /// Armes de bord ([`MAX_ARMES_UNITE`] au plus) : la même peut y être deux fois, une par bord.
    pub armes: Vec<ArmeDeBord>,
}

/// Chargements au plus d'un aéronef.
pub const MAX_CHARGEMENTS: usize = 8;

/// Un chargement d'armement d'un aéronef (preset) : `nombre` bombes de `bombe`.
#[derive(Debug, Clone, PartialEq)]
pub struct Chargement {
    /// Identifiant, unique dans l'aéronef (clé de traduction `chargement-<id>`).
    pub id: String,
    /// Bombe ou missile.
    pub bombe: IdBombe,
    /// Nombre, plein fait.
    pub nombre: u16,
}

impl TypeAeronef {
    /// Bombe et nombre du chargement `k`, s'il existe.
    pub fn emport(&self, k: u8) -> Option<(IdBombe, u16)> {
        self.chargements.get(usize::from(k)).map(|c| (c.bombe, c.nombre))
    }
}

/// Ce qu'un avion a de plus qu'un hélicoptère : il roule sur une piste et ne tient pas en l'air sur place.
#[derive(Debug, Clone, PartialEq)]
pub struct VoilureFixe {
    /// Vitesse de décollage et d'approche (m/s), sous la vitesse de croisière.
    pub vitesse_min: f32,
    /// Longueur de roulage au décollage comme à l'atterrissage (m).
    pub roulage: f32,
    /// Taux de virage (rad/s).
    pub virage: f32,
    /// Vitesse de roulage au sol, entre son emplacement et la piste (m/s), au plus `vitesse_min`.
    pub vitesse_roulage: f32,
    /// Gabarit : les emplacements où il peut stationner ([`Gabarit::accueille`]).
    pub gabarit: Gabarit,
    /// Embarqué : il se pose aussi sur le pont d'un porte-avions ([`PontEnvol::avions`]),
    /// d'où il est catapulté.
    pub embarque: bool,
}

/// Gabarit d'un avion et d'un emplacement d'avion (B-07), du plus petit au plus grand : un
/// petit avion prend un grand emplacement, pas l'inverse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Gabarit {
    /// Chasseur (Rafale).
    Chasseur = 0,
    /// Gros porteur (A400M).
    GrosPorteur = 1,
}

impl Gabarit {
    /// Tous, du plus petit au plus grand.
    pub const TOUS: [Gabarit; 2] = [Gabarit::Chasseur, Gabarit::GrosPorteur];

    /// Un emplacement de ce gabarit accueille un avion du gabarit `avion` : le même ou un plus petit.
    pub fn accueille(self, avion: Gabarit) -> bool {
        avion <= self
    }

    fn lire(r: &mut Reader<'_>) -> Result<Gabarit> {
        Gabarit::TOUS.get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}

/// Largage de fret d'un aéronef (D-05) : sa cargaison part en plateformes de largage
/// lourd, qui descendent sous voile et deviennent au sol des dépôts. Mètres, secondes, kg.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LargageFret {
    /// Construction posée à l'arrivée au sol (la plateforme, bâtie).
    pub plateforme: IdConstruction,
    /// Masse au plus sur une plateforme (kg).
    pub charge: f32,
    /// Hauteur de largage au-dessus du sol (m).
    pub hauteur: f32,
    /// Vitesse de descente sous voile (m/s).
    pub descente: f32,
    /// Écart entre deux plateformes le long de l'axe (m).
    pub intervalle: f32,
}

/// Indice d'un type de construction dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdConstruction(pub u16);

/// Catégorie d'une construction (CONSTRUCTIONS.md) : où le joueur la trouve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Categorie {
    /// Obstacles et défenses.
    Defenses = 0,
    /// Franchissement et circulation.
    Franchissement = 1,
    /// Logistique et soutien.
    Soutien = 2,
}

impl Categorie {
    /// Toutes, dans l'ordre des codes.
    pub const TOUTES: [Categorie; 3] = [Categorie::Defenses, Categorie::Franchissement, Categorie::Soutien];
}

/// Type de construction compilé (CONSTRUCTIONS.md) : un élément, posé en chantier,
/// que des bâtisseurs bâtissent avec des matériaux pris au dépôt. Mètres, secondes.
///
/// L'élément est un pavé : `longueur` le long de son axe (son cap), `largeur` en
/// travers. Bâti, il ferme le passage de ses cases aux piétons, aux véhicules et
/// aux zombies.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeConstruction {
    /// Identifiant.
    pub id: String,
    /// Catégorie.
    pub categorie: Categorie,
    /// Longueur (m), le long de son axe.
    pub longueur: f32,
    /// Largeur (m), en travers.
    pub largeur: f32,
    /// Hauteur (m) : un élément empilé se pose à cette hauteur au-dessus du précédent.
    pub hauteur: f32,
    /// Niveaux au plus : 1, on n'empile rien dessus ; 2, un élément du même type peut s'y poser, etc.
    pub niveaux: u8,
    /// Matériaux à prendre au dépôt : (ressource, quantité), ressources strictement croissantes.
    /// La terre, prise sur place, n'en fait pas partie.
    pub cout: Vec<(IdRessource, f32)>,
    /// Types d'unités qui la bâtissent, triés, sans doublon, au moins un.
    pub batisseurs: Vec<IdUnite>,
    /// Bâtisseurs présents au moins pour que le travail avance ; au-delà, chacun l'accélère, en
    /// proportion, jusqu'au double de ce minimum (CONSTRUCTIONS.md, 2026-12-13).
    pub batisseurs_min: u16,
    /// Durée du travail (s) avec `batisseurs_min` bâtisseurs ; la moitié avec le double.
    pub duree: f32,
    /// Distance (m) sous laquelle le chantier prend ses matériaux à un dépôt, ou à un véhicule
    /// logistique à l'arrêt, même hors de son rayon : les bâtisseurs les portent.
    pub portee_materiaux: f32,
    /// Bâtie, elle ne ferme pas le passage et ne coupe pas la vue (filet de camouflage,
    /// emplacement d'avion).
    pub franchissable: bool,
    /// Emplacement d'avion : où stationne un avion, rattaché à une piste (bases aériennes).
    pub emplacement: Option<Emplacement>,
    /// Hôpital de campagne : on y opère les blessés graves (A-18).
    pub hopital: Option<Hopital>,
    /// Incinérateur : on y brûle les corps (A-16) ; un par commune au plus.
    pub incinerateur: Option<Incinerateur>,
}

/// Ce qu'un incinérateur a de plus qu'une autre construction (A-16) : bâti, il est aussi un
/// dépôt, où l'on porte les corps et le combustible.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Incinerateur {
    /// Corps brûlés par heure, au plus.
    pub debit: f32,
    /// Distance où ses équipes cherchent les corps, dans sa commune (m).
    pub portee: f32,
    /// Combustible brûlé par corps : (ressource, quantité) ; sans combustible, il s'arrête.
    /// Aucun : il brûle sans.
    pub combustible: Option<(IdRessource, f32)>,
}

/// Ce qu'un hôpital de campagne a de plus qu'une autre construction (A-18).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hopital {
    /// Blessés opérés à la fois, au plus.
    pub lits: u16,
    /// Rayon où il prend les blessés (m).
    pub rayon: f32,
}

/// Ce qu'un emplacement d'avion a de plus qu'une autre construction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Emplacement {
    /// Distance à l'axe d'une piste en dur sous laquelle il s'y rattache, à la pose (m) ;
    /// au-delà de toute piste, la pose est refusée ([`crate::piste::rattacher`]).
    pub portee: f32,
    /// Gabarit : les avions qu'il accueille ([`Gabarit::accueille`]).
    pub gabarit: Gabarit,
}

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

/// Niveaux d'empilement au plus d'un type de construction.
pub const MAX_NIVEAUX: u8 = 4;

/// Éléments au plus d'un plan.
pub const MAX_ELEMENTS_PLAN: usize = 2048;
/// Distance au pivot au plus d'un élément de plan, de part et d'autre (m).
pub const MAX_DECALAGE_PLAN: f32 = 1000.0;

/// Un plan (CONSTRUCTIONS.md, 2026-12-13) : un groupe de constructions (poste de combat, FOB)
/// enregistré depuis l'éditeur de scénario, que le joueur pose d'un coup ; chaque élément
/// devient un chantier. Les éléments sont donnés autour d'un pivot, au format des constructions
/// du scénario.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// Identifiant.
    pub id: String,
    /// Éléments, dans l'ordre de pose (un élément empilé après celui du dessous) ; au moins un.
    pub elements: Vec<ElementPlan>,
}

/// Un élément d'un [`Plan`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementPlan {
    /// Type.
    pub genre: IdConstruction,
    /// Centre de l'emprise depuis le pivot (m, vers l'est et vers le nord), plan non tourné.
    pub decalage: [f32; 2],
    /// Cap de son axe (1/256 de tour depuis l'est, sens direct), plan non tourné.
    pub cap: u8,
    /// Niveau : 0 au sol, 1 sur un élément du même type, etc.
    pub niveau: u8,
}

impl Plan {
    /// Éléments du plan posé au pivot `pivot`, tourné de `tour` (1/256 de tour, sens direct) :
    /// (type, centre, cap, niveau), dans l'ordre du plan. Même calcul au client et au serveur
    /// (`libm`).
    pub fn poser(&self, pivot: Pos, tour: u8) -> Vec<(IdConstruction, Pos, u8, u8)> {
        let a = f32::from(tour) / 256.0 * std::f32::consts::TAU;
        let (c, s) = (libm::cosf(a), libm::sinf(a));
        self.elements
            .iter()
            .map(|e| {
                let [x, y] = e.decalage;
                (e.genre, pivot.offset([x * c - y * s, x * s + y * c]).normalized(), e.cap.wrapping_add(tour), e.niveau)
            })
            .collect()
    }
}

/// Cap d'un objet du scénario, du fichier (degrés, 0 = nord, sens horaire, comme une
/// boussole) au jeu (1/256 de tour depuis l'est, sens direct, comme [`crate::emprise`] et
/// le protocole). Le serveur et l'éditeur de scénario arrondissent de la même façon.
pub fn cap_scenario(degres: f64) -> u8 {
    ((90.0 - degres) / 360.0 * 256.0).round().rem_euclid(256.0) as u8
}

/// Cap du jeu en degrés du fichier du scénario (0 = nord, sens horaire), dans [0, 360[.
pub fn degres_scenario(cap: u8) -> f64 {
    (90.0 - f64::from(cap) * 360.0 / 256.0).rem_euclid(360.0)
}

/// Groupe ad hoc placé au départ : une position, des membres (le premier commande, D-01) ;
/// une organisation réelle se pose plutôt en [`FormationInitiale`].
#[derive(Debug, Clone, PartialEq)]
pub struct GroupeInitial {
    /// Position du groupe (au 1/64 m).
    pub position: Pos,
    /// Cap du groupe ([`cap_scenario`]) : sa formation tourne avec lui, ses membres le prennent.
    pub cap: u8,
    /// Types des membres, dans l'ordre de commandement.
    pub membres: Vec<IdUnite>,
    /// Rayon dégagé de zombies au départ (m), autour de la position.
    pub rayon_degage: f32,
    /// Régiment, dont les traits s'appliquent à ses membres (SYSTEMES, traits de régiment).
    pub regiment: Option<IdRegiment>,
    /// À bord de ce navire au départ (indice dans les navires du scénario) ; sa position
    /// est alors celle du navire.
    pub navire: Option<u16>,
}

/// Navire placé au départ, à flot, ou à bord d'un autre (une embarcation sur le radier).
#[derive(Debug, Clone, PartialEq)]
pub struct NavireInitial {
    /// Type.
    pub genre: IdNavire,
    /// Position (celle du porteur s'il est à bord).
    pub position: Pos,
    /// Cap ([`cap_scenario`]).
    pub cap: u8,
    /// À bord de ce navire (indice plus petit dans les navires du scénario).
    pub porteur: Option<u16>,
    /// Nom affiché (un nom propre, sans traduction) ; vide : celui de son type.
    pub nom: String,
    /// Stocks en cale (ressource, quantité), ressources strictement croissantes : une navette
    /// les débarque une fois ses unités à terre.
    pub stocks: Vec<(IdRessource, f32)>,
    /// Soute d'aviation (ressource, quantité), ressources strictement croissantes : carburant
    /// et munitions des hélicoptères posés sur son pont ; une navette ne la débarque pas.
    pub aviation: Vec<(IdRessource, f32)>,
}

/// Longueur au plus du nom affiché d'un navire (octets).
pub const MAX_NOM_NAVIRE: usize = 64;

/// Aéronef placé au départ, posé.
#[derive(Debug, Clone, PartialEq)]
pub struct AeronefInitial {
    /// Type.
    pub genre: IdAeronef,
    /// Position (posé sur la case libre la plus proche).
    pub position: Pos,
    /// Cap ([`cap_scenario`]).
    pub cap: u8,
    /// Remplissage du réservoir, dans [0, 1].
    pub carburant: f32,
    /// Fret à bord au départ (ressource, quantité), dans la limite de son fret.
    pub cargaison: Vec<(IdRessource, f32)>,
    /// Chargement au départ (indice dans ceux de son type), armé.
    pub chargement: u8,
    /// Posé sur le pont d'envol de ce navire au départ (indice dans les navires du scénario),
    /// sur le premier spot libre ; sa position est alors celle du navire.
    pub pont: Option<u16>,
}

/// SNLE en patrouille au départ (G-05) : invisible, sans besoins ; il ne fait que tirer ses
/// missiles, sur ordre transmis par le CTM après un vote.
#[derive(Debug, Clone, PartialEq)]
pub struct SnleInitial {
    /// Nom affiché (un nom propre), de 1 à [`MAX_NOM_NAVIRE`] octets.
    pub nom: String,
    /// Missile (une bombe balistique du catalogue).
    pub missile: IdBombe,
    /// Missiles à bord.
    pub nombre: u16,
}

/// SNLE au plus d'un scénario.
pub const MAX_SNLE: usize = 8;

/// Construction déjà bâtie au départ (G-06), sans coût ni chantier ; le serveur la refuse
/// au démarrage si elle ne tient pas (case occupée, rien dessous).
#[derive(Debug, Clone, PartialEq)]
pub struct ConstructionInitiale {
    /// Type.
    pub genre: IdConstruction,
    /// Centre de l'emprise.
    pub position: Pos,
    /// Cap de son axe ([`cap_scenario`]).
    pub cap: u8,
    /// Niveau : 0 au sol, 1 sur un élément du même type, etc. (moins que ses `niveaux`).
    pub niveau: u8,
}

/// Dépôt placé au départ : un stock par ressource, puisé dans un rayon (SYSTEMES, logistique).
#[derive(Debug, Clone, PartialEq)]
pub struct DepotInitial {
    /// Position.
    pub position: Pos,
    /// Rayon où l'on y puise (m).
    pub rayon: f32,
    /// (ressource, quantité), ressources strictement croissantes.
    pub stocks: Vec<(IdRessource, f32)>,
}

/// Scénario compilé.
#[derive(Debug, Clone, PartialEq)]
pub struct Scenario {
    /// Identifiant.
    pub id: String,
    /// Graine du monde.
    pub graine: u64,
    /// Zombies par habitant, dans les zones peuplées.
    pub densite_zombies: f32,
    /// Type de zombie placé au départ.
    pub type_zombie: IdZombie,
    /// Zones peuplées de zombies (indices de [`ZONES`]), triées, sans doublon.
    pub zones_peuplees: Vec<u8>,
    /// Tiles actives au démarrage, triées, sans doublon.
    pub tiles_actives: Vec<TileId>,
    /// Tiles sans zombie au départ (FOB Ouessant), triées, sans doublon.
    pub sans_zombie: Vec<TileId>,
    /// Groupes ad hoc placés au départ.
    pub groupes: Vec<GroupeInitial>,
    /// Formations placées au départ (D-01), après les groupes.
    pub formations: Vec<FormationInitiale>,
    /// Aéronefs placés au départ.
    pub aeronefs: Vec<AeronefInitial>,
    /// Navires placés au départ, un porteur avant ce qu'il porte.
    pub navires: Vec<NavireInitial>,
    /// Dépôts placés au départ.
    pub depots: Vec<DepotInitial>,
    /// Constructions bâties au départ, dans l'ordre du fichier (un élément empilé après celui du dessous).
    pub constructions: Vec<ConstructionInitiale>,
    /// Stocks partiels des lieux d'une catégorie (G-06) : un dépôt par lieu de `lieux.bin`.
    /// Catégories strictement croissantes.
    pub stocks_lieux: Vec<StocksLieux>,
    /// SNLE en patrouille, de 0 à [`MAX_SNLE`].
    pub snle: Vec<SnleInitial>,
}

/// Stocks partiels des lieux d'une catégorie (bases militaires, dépôts pétroliers, hôpitaux…) :
/// le serveur pose un dépôt sur chaque lieu de cette catégorie de la publication (G-06).
#[derive(Debug, Clone, PartialEq)]
pub struct StocksLieux {
    /// Catégorie (indice dans [`crate::lieux::CATEGORIES`]).
    pub categorie: u8,
    /// Rayon où l'on y puise (m).
    pub rayon: f32,
    /// (ressource, quantité), ressources strictement croissantes.
    pub stocks: Vec<(IdRessource, f32)>,
}

/// Indice d'un régiment dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdRegiment(pub u16);

/// Régiment et ses traits (SYSTEMES, traits de régiment) : ils modifient le comportement
/// de ses soldats. Premier exemple : la Légion étrangère, qui résiste à la débandade.
#[derive(Debug, Clone, PartialEq)]
pub struct Regiment {
    /// Identifiant.
    pub id: String,
    /// Facteur des pertes de moral de ses soldats, dans [0, 1] (1 : sans trait).
    pub moral: f32,
    /// Facteur du seuil de débandade, dans [0, 1] (0 : il ne se débande jamais).
    pub debandade: f32,
}

/// Indice d'un modèle de formation dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdFormation(pub u16);

/// Subordonnées d'un modèle de formation : `nombre` formations du modèle `modele`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementFormation {
    /// Modèle, d'un échelon plus petit.
    pub modele: IdFormation,
    /// Nombre, au moins 1.
    pub nombre: u8,
}

/// Modèle de formation (D-01) : une organisation réelle (groupe de combat, section, compagnie,
/// régiment), que le scénario pose d'un coup avec toutes ses subordonnées, comme un chart
/// déploie tout un arbre de ressources. Son **ordre de commandement** : ses membres directs
/// dans l'ordre, puis celui de chacune de ses subordonnées, dans l'ordre ; le premier vivant
/// la commande.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeFormation {
    /// Identifiant.
    pub id: String,
    /// Échelon.
    pub echelon: Echelon,
    /// Membres directs (son commandement), dans l'ordre de commandement ; peut être vide.
    pub membres: Vec<IdUnite>,
    /// Subordonnées, dans l'ordre ([`MAX_ELEMENTS_FORMATION`] entrées au plus).
    pub elements: Vec<ElementFormation>,
    /// Écart entre ses subordonnées en dispositif (m), dans ]0, [`ECART_FORMATION_MAX`]].
    pub ecart: f32,
    /// Numérotée parmi ses sœurs du même échelon (« 2e section ») ; sinon nommée par son
    /// modèle (« Section de commandement »).
    pub numerotee: bool,
}

/// Entrées de subordonnées d'un modèle de formation au plus.
pub const MAX_ELEMENTS_FORMATION: usize = 16;
/// Unités d'une formation au plus, subordonnées comprises (un régiment en compte 1 500).
pub const MAX_EFFECTIF_FORMATION: u32 = 8192;
/// Écart entre subordonnées d'une formation au plus (m).
pub const ECART_FORMATION_MAX: f32 = 5000.0;

/// Formation posée au départ (D-01) : un modèle, déployé avec toutes ses subordonnées autour
/// de sa position, chacune à sa place du dispositif, ou à bord d'un navire.
#[derive(Debug, Clone, PartialEq)]
pub struct FormationInitiale {
    /// Modèle.
    pub modele: IdFormation,
    /// Position (au 1/64 m) : le centre de son dispositif.
    pub position: Pos,
    /// Cap ([`cap_scenario`]) : son dispositif tourne avec lui, ses membres le prennent.
    pub cap: u8,
    /// Rayon dégagé de zombies au départ (m), autour de la position.
    pub rayon_degage: f32,
    /// Régiment, dont les traits s'appliquent à tous ses membres.
    pub regiment: Option<IdRegiment>,
    /// À bord de ce navire au départ (indice dans les navires du scénario).
    pub navire: Option<u16>,
}

/// Déclare [`ReglesSante`] : ressources, puis réels positifs, dans l'ordre de l'encodage.
macro_rules! regles_sante {
    (
        ressources { $( #[doc = $rdoc:literal] $r:ident, )* }
        reels { $( #[doc = $doc:literal] $champ:ident, )* }
    ) => {
        /// Règles de santé, de moral et d'usure des personnes (A-16 à A-18, SYSTEMES, soldats ;
        /// corps et maladies) : un seul objet `sante` dans le catalogue. Jauges dans [0, 1] ;
        /// taux par heure de jeu, durées en secondes, distances en mètres, quantités dans
        /// l'unité de compte de la ressource.
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct ReglesSante {
            $( #[doc = $rdoc] pub $r: IdRessource, )*
            $( #[doc = $doc] pub $champ: f32, )*
        }

        impl ReglesSante {
            /// Règles où toutes les ressources sont `r` et tous les réels `v` : pour les tests.
            pub fn uniformes(r: IdRessource, v: f32) -> ReglesSante {
                ReglesSante { $( $r: r, )* $( $champ: v, )* }
            }

            fn ecrire(&self, w: &mut Writer) {
                $( w.u16(self.$r.0); )*
                $( w.f32(self.$champ); )*
            }

            fn lire(r: &mut Reader<'_>, c: &Contenu) -> Result<ReglesSante> {
                let x = ReglesSante {
                    $( $r: ressource(r, c)?, )*
                    $( $champ: fini(r)?, )*
                };
                if [$( x.$champ, )*].iter().any(|v| *v < 0.0) {
                    return Err(Invalid);
                }
                Ok(x)
            }
        }
    };
}

regles_sante! {
    ressources {
        /// Ration consommée quand la faim passe le seuil (une à la fois).
        ration,
        /// Eau bue quand la soif passe le seuil.
        eau,
        /// Médicaments : malades, chirurgie.
        medicaments,
        /// Matériel médical : chirurgie, blessures légères.
        materiel,
        /// Vêtements chauds : protègent du froid (un par personne).
        vetements,
        /// Couvertures : protègent du froid (une par personne).
        couvertures,
        /// Corps : ce que ramasse la décontamination.
        corps,
    }
    reels {
        /// Faim gagnée par heure.
        faim_par_heure,
        /// Soif gagnée par heure.
        soif_par_heure,
        /// Au-delà, la personne demande une ration ou de l'eau ; une prise remet la jauge à zéro.
        seuil_vivres,
        /// Eau bue par prise (L).
        eau_par_prise,
        /// Fatigue gagnée par heure de marche.
        fatigue_marche_par_heure,
        /// Fatigue gagnée par heure de course (au-delà de la vitesse de marche).
        fatigue_course_par_heure,
        /// Fatigue gagnée par heure de travail (chantier, corps).
        fatigue_travail_par_heure,
        /// Fatigue gagnée par heure de combat.
        fatigue_combat_par_heure,
        /// Fatigue perdue par heure de repos (à l'arrêt, hors combat).
        repos_par_heure,
        /// Moral regagné par heure hors combat, besoins satisfaits.
        moral_repos_par_heure,
        /// Moral regagné en plus par heure, chef de groupe vivant à portée.
        moral_chef_par_heure,
        /// Moral perdu par heure de combat.
        moral_combat_par_heure,
        /// Moral perdu par heure quand la faim, la soif ou la fatigue passe `seuil_besoins`.
        moral_besoins_par_heure,
        /// Seuil des besoins pressants (faim, soif, fatigue).
        seuil_besoins,
        /// Moral perdu à la mort d'un ami à portée (`rayon_pertes`).
        moral_perte_ami,
        /// Moral perdu par le groupe à la mort de son chef.
        moral_perte_chef,
        /// Moral perdu par heure de manipulation des corps (personne ne s'y habitue).
        moral_corps_par_heure,
        /// Portée où la mort d'un ami se ressent (m).
        rayon_pertes,
        /// Sous ce moral, la personne se débande.
        seuil_debandade,
        /// Moral à retrouver pour cesser la débandade.
        sortie_debandade,
        /// Distance de fuite d'une débandade, à l'opposé de la menace (m).
        distance_fuite,
        /// Portée du chef de groupe : moral et précision (m).
        rayon_chef,
        /// Précision en plus, chef de groupe vivant à portée (fraction).
        precision_chef,
        /// Usure gagnée par heure de combat.
        usure_combat_par_heure,
        /// Usure gagnée à la mort d'un ami à portée.
        usure_perte_ami,
        /// Usure gagnée par le groupe à la mort de son chef.
        usure_perte_chef,
        /// Usure gagnée par heure de manipulation des corps.
        usure_corps_par_heure,
        /// Usure perdue par heure de repos en tile sûre.
        usure_repos_par_heure,
        /// Usure de l'alerte « relève ».
        seuil_releve,
        /// Au-delà, la personne devient blessé psychique.
        seuil_psychique,
        /// Le blessé psychique revient avec cette usure de moins que le seuil.
        marge_retour,
        /// Inaptitude d'un blessé psychique, en tile sûre (s).
        duree_psychique,
        /// Chance d'accident par heure de travail sur un chantier.
        accident_chantier_par_heure,
        /// Chance d'accident par heure à bord d'un véhicule terrestre en marche.
        accident_vehicule_par_heure,
        /// Le risque d'accident est multiplié par (1 + ce facteur × fatigue).
        facteur_fatigue,
        /// Chance d'une blessure par un éclat d'obus ami, au point d'impact (décroît jusqu'au rayon).
        eclats,
        /// Part des blessures qui sont graves.
        part_grave,
        /// Délai où un blessé grave doit être opéré, sinon il meurt (s).
        delai_chirurgie,
        /// Durée d'une opération (s).
        duree_chirurgie,
        /// Inaptitude d'un blessé grave opéré (s).
        duree_convalescence,
        /// Part des blessés graves opérés qui sont amputés.
        part_amputation,
        /// Guérison d'une blessure légère soignée (s).
        duree_legere,
        /// Médicaments d'une opération.
        medicaments_chirurgie,
        /// Matériel médical d'une opération.
        materiel_chirurgie,
        /// Matériel médical d'une blessure légère.
        materiel_legere,
        /// Facteur de vitesse d'un blessé grave (porté par ses camarades).
        vitesse_grave,
        /// Facteur de précision et de vitesse d'un blessé léger ou d'un malade.
        malus,
        /// Lits d'un hôpital fixe (lieu « hopitaux »).
        lits_hopital,
        /// Rayon où un hôpital fixe prend les blessés (m).
        rayon_hopital,
        /// Un hôpital fixe opère s'il n'a aucun zombie à moins de cette distance (m).
        rayon_tenu,
        /// Expérience gagnée par zombie abattu.
        xp_abattu,
        /// Expérience gagnée par heure de combat.
        xp_combat_par_heure,
        /// Expérience gagnée par heure de travail (ouvriers, sapeurs).
        xp_travail_par_heure,
        /// Précision en plus à expérience 1 (fraction).
        precision_xp,
        /// Usure gagnée en moins à expérience 1 (fraction).
        resistance_xp,
        /// Rendement en plus au travail à expérience 1 (fraction).
        rendement_xp,
        /// Risque sanitaire partout, sans source.
        risque_fond,
        /// Risque sanitaire par corps dans la case de 100 m.
        risque_corps,
        /// Part du risque d'une case qui déborde sur chacune de ses voisines.
        flou,
        /// Chance de tomber malade par heure, à risque 1, sans froid, ni faim ni fatigue.
        maladie_par_heure,
        /// Température ressentie (°C) sous laquelle on a froid.
        temperature_froid,
        /// Écart de température (°C) qui double la chance de tomber malade.
        echelle_froid,
        /// Part du froid qu'enlèvent les vêtements chauds.
        protection_vetements,
        /// Part du froid qu'enlèvent les couvertures.
        protection_couvertures,
        /// Part du froid qu'enlève un abri (à bord).
        protection_abri,
        /// Médicaments pour soigner un malade.
        medicaments_maladie,
        /// Guérison d'un malade soigné (s).
        duree_guerison,
        /// Chance de mourir par heure d'un malade sans médicaments.
        mortalite_par_heure,
        /// Risque sanitaire en plus en manipulant les corps (hors équipes sanitaires).
        risque_decontamination,
        /// Corps ramassés par minute et par personne qui décontamine.
        debit_decontamination,
        /// Portée des soins d'un infirmier (m).
        rayon_soins,
        /// Matériel médical de la trousse d'un infirmier.
        trousse,
        /// Vitesse du délai avant la mort d'un blessé grave stabilisé par un infirmier, dans [0, 1].
        stabilisation,
        /// Matériel médical par heure pour stabiliser un blessé grave.
        materiel_stabilisation_par_heure,
        /// Explosion (G-05) : fluence (cal/cm²) qui tue un humain exposé (brûlures).
        brulure_mortelle,
        /// Fluence (cal/cm²) qui blesse un humain exposé (brûlures), sous la mortelle.
        brulure_blessure,
        /// Surpression de crête (psi) qui tue un humain (souffle).
        souffle_mortel,
        /// Surpression de crête (psi) qui blesse gravement un humain, sous la mortelle.
        souffle_blessure,
        /// Surpression de crête (psi) qui blesse légèrement un humain, sous la grave ; distance de sécurité.
        souffle_leger,
        /// Fluence (cal/cm²) qui enflamme un zombie exposé.
        brulure_zombie,
    }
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
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Contenu {
    /// Mods chargés, dans l'ordre : (identifiant, version).
    pub mods: Vec<(String, String)>,
    /// Ressources, triées par identifiant ; l'indice est un [`IdRessource`].
    pub ressources: Vec<TypeRessource>,
    /// Types de zombies, triés par identifiant ; l'indice est un [`IdZombie`].
    pub zombies: Vec<TypeZombie>,
    /// Scénarios, triés par identifiant.
    pub scenarios: Vec<Scenario>,
    /// Classes d'itinéraire, triées par identifiant ; l'indice est un [`IdItineraire`].
    pub itineraires: Vec<ClasseItineraire>,
    /// Armes, triées par identifiant ; l'indice est un [`IdArme`].
    pub armes: Vec<TypeArme>,
    /// Bombes, triées par identifiant ; l'indice est un [`IdBombe`].
    pub bombes: Vec<TypeBombe>,
    /// Combustibles, triés par identifiant ; l'indice est un [`IdCombustible`].
    pub combustibles: Vec<TypeCombustible>,
    /// Types d'unités, triés par identifiant ; l'indice est un [`IdUnite`].
    pub unites: Vec<TypeUnite>,
    /// Types d'aéronefs, triés par identifiant ; l'indice est un [`IdAeronef`].
    pub aeronefs: Vec<TypeAeronef>,
    /// Types de navires, triés par identifiant ; l'indice est un [`IdNavire`].
    pub navires: Vec<TypeNavire>,
    /// Types de constructions, triés par identifiant ; l'indice est un [`IdConstruction`].
    pub constructions: Vec<TypeConstruction>,
    /// Plans (groupes de constructions posés d'un coup), triés par identifiant.
    pub plans: Vec<Plan>,
    /// Surcharges de marée, triées par identifiant ; une tile n'est surchargée qu'une fois.
    pub surcharges_marees: Vec<SurchargeMaree>,
    /// Régiments, triés par identifiant ; l'indice est un [`IdRegiment`].
    pub regiments: Vec<Regiment>,
    /// Modèles de formation, triés par identifiant ; l'indice est un [`IdFormation`].
    pub formations: Vec<TypeFormation>,
    /// Règles de santé (le serveur exige qu'un mod les donne).
    pub sante: Option<ReglesSante>,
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
    /// (identifiants non triés, indices hors bornes, réels non finis).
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
        self.contenu.ressources.binary_search_by(|x| x.id.as_str().cmp(id)).ok().map(|i| IdRessource(i as u16))
    }
    /// Ressource ; l'indice vient du catalogue lui-même.
    pub fn ressource(&self, id: IdRessource) -> Option<&TypeRessource> {
        self.contenu.ressources.get(id.0 as usize)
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
        self.contenu.bombes.binary_search_by(|b| b.id.as_str().cmp(id)).ok().map(|i| IdBombe(i as u16))
    }
    /// Bombe ; l'indice vient du catalogue lui-même.
    pub fn bombe(&self, id: IdBombe) -> Option<&TypeBombe> {
        self.contenu.bombes.get(id.0 as usize)
    }
    /// Combustibles.
    pub fn combustibles(&self) -> &[TypeCombustible] {
        &self.contenu.combustibles
    }
    /// Combustible d'une classe de végétation (1 à 10), s'il y en a un.
    pub fn combustible_de(&self, vegetation: u8) -> Option<IdCombustible> {
        self.contenu.combustibles.iter().position(|c| c.vegetation == vegetation).map(|i| IdCombustible(i as u8))
    }
    /// Combustible ; l'indice vient du catalogue lui-même.
    pub fn combustible(&self, id: IdCombustible) -> Option<&TypeCombustible> {
        self.contenu.combustibles.get(id.0 as usize)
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
        self.contenu.aeronefs.binary_search_by(|a| a.id.as_str().cmp(id)).ok().map(|i| IdAeronef(i as u16))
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
        self.contenu.navires.binary_search_by(|a| a.id.as_str().cmp(id)).ok().map(|i| IdNavire(i as u16))
    }
    /// Type de navire ; l'indice vient du catalogue lui-même.
    pub fn navire(&self, id: IdNavire) -> Option<&TypeNavire> {
        self.contenu.navires.get(id.0 as usize)
    }
    /// Types de constructions.
    pub fn constructions(&self) -> &[TypeConstruction] {
        &self.contenu.constructions
    }
    /// Type de construction par identifiant.
    pub fn id_construction(&self, id: &str) -> Option<IdConstruction> {
        self.contenu.constructions.binary_search_by(|c| c.id.as_str().cmp(id)).ok().map(|i| IdConstruction(i as u16))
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
        self.contenu.zombies.binary_search_by(|z| z.id.as_str().cmp(id)).ok().map(|i| IdZombie(i as u16))
    }
    /// Type de zombie ; l'indice vient du catalogue lui-même.
    pub fn zombie(&self, id: IdZombie) -> Option<&TypeZombie> {
        self.contenu.zombies.get(id.0 as usize)
    }
    /// Classe d'itinéraire par identifiant.
    pub fn id_itineraire(&self, id: &str) -> Option<IdItineraire> {
        self.contenu.itineraires.binary_search_by(|c| c.id.as_str().cmp(id)).ok().map(|i| IdItineraire(i as u8))
    }
    /// Type d'unité par identifiant.
    pub fn id_unite(&self, id: &str) -> Option<IdUnite> {
        self.contenu.unites.binary_search_by(|u| u.id.as_str().cmp(id)).ok().map(|i| IdUnite(i as u16))
    }
    /// Type d'unité ; l'indice vient du catalogue lui-même.
    pub fn unite(&self, id: IdUnite) -> Option<&TypeUnite> {
        self.contenu.unites.get(id.0 as usize)
    }
    /// Plans, triés par identifiant.
    pub fn plans(&self) -> &[Plan] {
        &self.contenu.plans
    }

    /// Plan d'identifiant `id`.
    pub fn plan_id(&self, id: &str) -> Option<usize> {
        self.contenu.plans.binary_search_by(|p| p.id.as_str().cmp(id)).ok()
    }

    /// Régiments, triés par identifiant.
    pub fn regiments(&self) -> &[Regiment] {
        &self.contenu.regiments
    }
    /// Régiment par identifiant.
    pub fn id_regiment(&self, id: &str) -> Option<IdRegiment> {
        self.contenu.regiments.binary_search_by(|x| x.id.as_str().cmp(id)).ok().map(|i| IdRegiment(i as u16))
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
        self.contenu.formations.binary_search_by(|x| x.id.as_str().cmp(id)).ok().map(|i| IdFormation(i as u16))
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
    /// Surcharges de marée (A-11).
    pub fn surcharges_marees(&self) -> &[SurchargeMaree] {
        &self.contenu.surcharges_marees
    }
    /// Scénario par identifiant.
    pub fn scenario(&self, id: &str) -> Option<&Scenario> {
        self.contenu.scenarios.binary_search_by(|s| s.id.as_str().cmp(id)).ok().map(|i| &self.contenu.scenarios[i])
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
    w.varint(c.ressources.len() as u64);
    for x in &c.ressources {
        w.string(&x.id);
        w.u8(x.unite as u8);
        w.f32(x.masse);
        w.f32(x.volume);
    }
    w.varint(c.zombies.len() as u64);
    for z in &c.zombies {
        w.string(&z.id);
        for v in [z.vitesse_errance, z.vitesse_course, z.ecart_vitesse, z.ecart_direction, z.facteur_eau] {
            w.f32(v);
        }
        w.u32(z.periode_cap);
        w.f32(z.cos_demi_cone);
        w.f32(z.portee_vue);
        w.f32(z.rayon_odorat);
        w.u32(z.perception_errance);
        w.u32(z.perception_chasse);
        w.u32(z.memoire_proie);
        w.f32(z.rayon_relais);
        w.u32(z.fraicheur_alerte);
        w.f32(z.rayon_fumee);
        w.u32(z.duree_attirance);
        w.f32(z.rayon_contact);
        w.u32(z.delai_zombification);
        w.u32(z.duree_brulure);
        w.f32(z.souffle_letal);
        w.f32(z.morsure_interieur);
    }
    w.varint(c.itineraires.len() as u64);
    for i in &c.itineraires {
        w.string(&i.id);
        w.u16(i.masse_t);
        w.u16(i.largeur_dm);
        w.u16(i.hauteur_dm);
        w.u8(i.chenille as u8);
        for v in i.vmax {
            w.u16(v);
        }
    }
    w.varint(c.armes.len() as u64);
    for a in &c.armes {
        w.string(&a.id);
        w.u8(a.munitions.len() as u8);
        for m in &a.munitions {
            w.u16(m.ressource.0);
            w.f32(m.rayon_effet);
            w.f32(m.efficacite);
            match m.obus {
                None => w.u8(0),
                Some(b) => {
                    w.u8(1);
                    w.u16(b.0);
                }
            }
            w.u8(u8::from(m.incendiaire));
            w.f32(m.vitesse);
        }
        for v in [a.portee, a.portee_errants, a.intervalle] {
            w.f32(v);
        }
        w.u16(a.rafale[0]);
        w.u16(a.rafale[1]);
        w.f32(a.pause[0]);
        w.f32(a.pause[1]);
        w.u16(a.chargeur);
        for v in [a.rechargement, a.reaction[0], a.reaction[1], a.touche_pres, a.distance_touche] {
            w.f32(v);
        }
        w.f32(a.touche_plancher);
        w.f32(a.facteur_mouvement);
        w.f32(a.portee_bruit);
        w.u8(u8::from(a.tourelle));
        match a.indirect {
            None => w.u8(0),
            Some(t) => {
                w.u8(1);
                for v in [t.portee_min, t.portee_max, t.mise_en_batterie] {
                    w.f32(v);
                }
            }
        }
        w.u16(a.groupe_min);
    }
    w.varint(c.bombes.len() as u64);
    for b in &c.bombes {
        w.string(&b.id);
        w.u16(b.munition.0);
        for v in [b.portee_largage, b.vitesse, b.precision, b.rendement, b.rayon_eclats, b.rayon_feu, b.portee_bruit] {
            w.f32(v);
        }
        w.f32(b.ecart_sans_guidage);
        match &b.nucleaire {
            None => w.u8(0),
            Some(n) => {
                w.u8(n.tetes);
                w.f32(n.kt);
                w.f32(n.hauteur);
                match &n.balistique {
                    None => w.u8(0),
                    Some(x) => {
                        w.u8(1);
                        for v in [x.transmission, x.vol, x.ecart_tetes, x.ctm.rayon, x.ctm.consommation] {
                            w.f32(v);
                        }
                        w.u16(x.ctm.garnison);
                        w.u16(x.ctm.carburant.0);
                        w.varint(x.ctm.unites.len() as u64);
                        for u in &x.ctm.unites {
                            w.u16(u.0);
                        }
                    }
                }
            }
        }
    }
    w.varint(c.combustibles.len() as u64);
    for x in &c.combustibles {
        w.string(&x.id);
        w.u8(x.vegetation);
        for v in [x.vitesse, x.duree, x.facteur_vent, x.humidite_extinction] {
            w.f32(v);
        }
        w.f32(x.seuils_allumage[0]);
        w.f32(x.seuils_allumage[1]);
    }
    w.varint(c.unites.len() as u64);
    for u in &c.unites {
        w.string(&u.id);
        w.u8(u.itineraire.0);
        w.f32(u.vitesse_marche);
        w.f32(u.vitesse_course);
        w.f32(u.seuil_alerte);
        w.u8(u.armes.len() as u8);
        for d in &u.armes {
            ecrire_dotation(&mut w, d, c);
        }
        match &u.vehicule {
            None => w.u8(0),
            Some(v) => {
                w.u8(1);
                w.u16(v.places);
                w.u16(v.carburant.0);
                for x in [v.reservoir, v.consommation, v.debit_plein, v.portee_bruit, v.ecart, v.longueur, v.largeur] {
                    w.f32(x);
                }
                w.f32(v.vitesse_tourelle);
                w.f32(v.seuil_alerte);
                ecrire_fret(&mut w, &v.fret);
            }
        }
        let drapeaux = u8::from(u.sanitaire) | u8::from(u.reaffectation.is_some()) << 1 | u8::from(u.infirmier) << 2;
        w.u8(drapeaux);
        if let Some(x) = u.reaffectation {
            w.u16(x.0);
        }
        for v in [u.guidage, u.reconnaissance, u.experience] {
            w.f32(v);
        }
    }
    w.varint(c.aeronefs.len() as u64);
    for a in &c.aeronefs {
        w.string(&a.id);
        for v in [a.vitesse, a.vitesse_verticale, a.hauteur_croisiere] {
            w.f32(v);
        }
        w.u16(a.places);
        w.u16(a.carburant.0);
        for v in [a.reservoir, a.consommation, a.debit_plein, a.portee_bruit] {
            w.f32(v);
        }
        match &a.voilure_fixe {
            None => w.u8(0),
            Some(f) => {
                w.u8(1);
                for v in [f.vitesse_min, f.roulage, f.virage, f.vitesse_roulage] {
                    w.f32(v);
                }
                w.u8(f.gabarit as u8);
                w.u8(u8::from(f.embarque));
            }
        }
        w.u8(a.chargements.len() as u8);
        for x in &a.chargements {
            w.string(&x.id);
            w.u16(x.bombe.0);
            w.u16(x.nombre);
        }
        ecrire_fret(&mut w, &a.fret);
        match a.largage {
            None => w.u8(0),
            Some(l) => {
                w.u8(1);
                w.u16(l.plateforme.0);
                for v in [l.charge, l.hauteur, l.descente, l.intervalle] {
                    w.f32(v);
                }
            }
        }
        w.f32(a.reconnaissance);
        w.u8(a.armes.len() as u8);
        for x in &a.armes {
            ecrire_dotation(&mut w, &x.dotation, c);
            w.f32(x.axe);
            w.f32(x.ouverture);
        }
    }
    w.varint(c.navires.len() as u64);
    for n in &c.navires {
        w.string(&n.id);
        for v in [n.vitesse, n.virage, n.tirant_eau, n.longueur, n.largeur, n.portee_bruit, n.chargement, n.charge] {
            w.f32(v);
        }
        for v in [n.passagers, n.vehicules, n.embarcations] {
            w.u16(v);
        }
        w.u8(u8::from(n.embarcation));
        match &n.pont {
            None => w.u8(0),
            Some(p) => {
                w.u8(p.spots.len() as u8);
                w.f32(p.hauteur);
                for x in &p.spots {
                    w.f32(x[0]);
                    w.f32(x[1]);
                }
                w.u8(u8::from(p.avions));
            }
        }
    }
    w.varint(c.constructions.len() as u64);
    for x in &c.constructions {
        w.string(&x.id);
        w.u8(x.categorie as u8);
        for v in [x.longueur, x.largeur, x.hauteur] {
            w.f32(v);
        }
        w.u8(x.niveaux);
        w.varint(x.cout.len() as u64);
        for (ressource, quantite) in &x.cout {
            w.u16(ressource.0);
            w.f32(*quantite);
        }
        w.varint(x.batisseurs.len() as u64);
        for b in &x.batisseurs {
            w.u16(b.0);
        }
        w.u16(x.batisseurs_min);
        w.f32(x.duree);
        w.f32(x.portee_materiaux);
        w.u8(u8::from(x.franchissable)
            | if x.emplacement.is_some() { 2 } else { 0 }
            | if x.hopital.is_some() { 4 } else { 0 }
            | if x.incinerateur.is_some() { 8 } else { 0 });
        if let Some(e) = x.emplacement {
            w.f32(e.portee);
            w.u8(e.gabarit as u8);
        }
        if let Some(h) = x.hopital {
            w.u16(h.lits);
            w.f32(h.rayon);
        }
        if let Some(i) = x.incinerateur {
            w.f32(i.debit);
            w.f32(i.portee);
            match i.combustible {
                Some((r, q)) => {
                    w.u8(1);
                    w.u16(r.0);
                    w.f32(q);
                }
                None => w.u8(0),
            }
        }
    }
    w.varint(c.plans.len() as u64);
    for p in &c.plans {
        w.string(&p.id);
        w.varint(p.elements.len() as u64);
        for e in &p.elements {
            w.u16(e.genre.0);
            w.f32(e.decalage[0]);
            w.f32(e.decalage[1]);
            w.u8(e.cap);
            w.u8(e.niveau);
        }
    }
    w.varint(c.regiments.len() as u64);
    for x in &c.regiments {
        w.string(&x.id);
        w.f32(x.moral);
        w.f32(x.debandade);
    }
    w.varint(c.formations.len() as u64);
    for f in &c.formations {
        w.string(&f.id);
        w.u8(f.echelon as u8);
        w.varint(f.membres.len() as u64);
        for m in &f.membres {
            w.u16(m.0);
        }
        w.varint(f.elements.len() as u64);
        for e in &f.elements {
            w.u16(e.modele.0);
            w.u8(e.nombre);
        }
        w.f32(f.ecart);
        w.u8(u8::from(f.numerotee));
    }
    w.varint(c.scenarios.len() as u64);
    for s in &c.scenarios {
        w.string(&s.id);
        w.u64(s.graine);
        w.f32(s.densite_zombies);
        w.u16(s.type_zombie.0);
        w.u8(s.zones_peuplees.len() as u8);
        w.bytes(&s.zones_peuplees);
        w.varint(s.tiles_actives.len() as u64);
        for t in &s.tiles_actives {
            w.tile(*t);
        }
        w.varint(s.sans_zombie.len() as u64);
        for t in &s.sans_zombie {
            w.tile(*t);
        }
        w.varint(s.groupes.len() as u64);
        for g in &s.groupes {
            w.pos(g.position);
            w.u8(g.cap);
            w.f32(g.rayon_degage);
            w.varint(g.membres.len() as u64);
            for m in &g.membres {
                w.u16(m.0);
            }
            match g.regiment {
                None => w.u8(0),
                Some(x) => {
                    w.u8(1);
                    w.u16(x.0);
                }
            }
            ecrire_navire(&mut w, g.navire);
        }
        w.varint(s.navires.len() as u64);
        for n in &s.navires {
            w.u16(n.genre.0);
            w.pos(n.position);
            w.u8(n.cap);
            ecrire_navire(&mut w, n.porteur);
            w.string(&n.nom);
            w.varint(n.stocks.len() as u64);
            for (x, q) in &n.stocks {
                w.u16(x.0);
                w.f32(*q);
            }
            w.varint(n.aviation.len() as u64);
            for (x, q) in &n.aviation {
                w.u16(x.0);
                w.f32(*q);
            }
        }
        w.varint(s.formations.len() as u64);
        for f in &s.formations {
            w.u16(f.modele.0);
            w.pos(f.position);
            w.u8(f.cap);
            w.f32(f.rayon_degage);
            match f.regiment {
                None => w.u8(0),
                Some(x) => {
                    w.u8(1);
                    w.u16(x.0);
                }
            }
            ecrire_navire(&mut w, f.navire);
        }
        w.varint(s.aeronefs.len() as u64);
        for a in &s.aeronefs {
            w.u16(a.genre.0);
            w.pos(a.position);
            w.u8(a.cap);
            w.f32(a.carburant);
            w.varint(a.cargaison.len() as u64);
            for (x, q) in &a.cargaison {
                w.u16(x.0);
                w.f32(*q);
            }
            w.u8(a.chargement);
            ecrire_navire(&mut w, a.pont);
        }
        w.varint(s.depots.len() as u64);
        for d in &s.depots {
            w.pos(d.position);
            w.f32(d.rayon);
            w.varint(d.stocks.len() as u64);
            for (ressource, quantite) in &d.stocks {
                w.u16(ressource.0);
                w.f32(*quantite);
            }
        }
        w.varint(s.constructions.len() as u64);
        for x in &s.constructions {
            w.u16(x.genre.0);
            w.pos(x.position);
            w.u8(x.cap);
            w.u8(x.niveau);
        }
        w.varint(s.stocks_lieux.len() as u64);
        for x in &s.stocks_lieux {
            w.u8(x.categorie);
            w.f32(x.rayon);
            w.varint(x.stocks.len() as u64);
            for (ressource, quantite) in &x.stocks {
                w.u16(ressource.0);
                w.f32(*quantite);
            }
        }
        w.u8(s.snle.len() as u8);
        for x in &s.snle {
            w.string(&x.nom);
            w.u16(x.missile.0);
            w.u16(x.nombre);
        }
    }
    w.varint(c.surcharges_marees.len() as u64);
    for s in &c.surcharges_marees {
        w.string(&s.id);
        w.tile(s.source);
        w.varint(s.tiles.len() as u64);
        for t in &s.tiles {
            w.tile(*t);
        }
    }
    match &c.sante {
        None => w.u8(0),
        Some(x) => {
            w.u8(1);
            x.ecrire(&mut w);
        }
    }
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

/// Fret d'un véhicule ou d'un aéronef : absent, ou charge utile, volume, citerne et débit.
/// Navire du scénario à bord duquel on est, s'il y en a un.
fn ecrire_navire(w: &mut Writer, navire: Option<u16>) {
    match navire {
        None => w.u8(0),
        Some(n) => {
            w.u8(1);
            w.u16(n);
        }
    }
}

/// Relit [`ecrire_navire`].
fn lire_navire(r: &mut Reader) -> Result<Option<u16>> {
    match r.u8()? {
        0 => Ok(None),
        1 => Ok(Some(r.u16()?)),
        _ => Err(Invalid),
    }
}

fn ecrire_dotation(w: &mut Writer, d: &Dotation, c: &Contenu) {
    w.u16(d.arme.0);
    let n = c.armes.get(d.arme.0 as usize).map_or(0, |a| a.munitions.len());
    for &k in d.coups.iter().take(n) {
        w.u32(k);
    }
}

fn lire_dotation(r: &mut Reader<'_>, c: &Contenu) -> Result<Dotation> {
    let arme = IdArme(r.u16()?);
    let t = c.armes.get(arme.0 as usize).ok_or(Invalid)?;
    let mut coups = [0; MAX_MUNITIONS_ARME];
    for k in coups.iter_mut().take(t.munitions.len()) {
        *k = r.u32()?;
    }
    Ok(Dotation { arme, coups })
}

fn ecrire_fret(w: &mut Writer, fret: &Option<Fret>) {
    match fret {
        None => w.u8(0),
        Some(f) => {
            w.u8(1);
            for x in [f.masse, f.volume, f.citerne, f.debit] {
                w.f32(x);
            }
        }
    }
}

/// Lit ce qu'écrit [`ecrire_fret`] : charge utile et débit positifs, volume et citerne positifs ou nuls.
fn lire_fret(r: &mut Reader<'_>) -> Result<Option<Fret>> {
    match r.u8()? {
        0 => Ok(None),
        1 => {
            let f = Fret { masse: fini(r)?, volume: fini(r)?, citerne: fini(r)?, debit: fini(r)? };
            if !(f.masse > 0.0 && f.volume >= 0.0 && f.citerne >= 0.0 && f.debit > 0.0) {
                return Err(Invalid);
            }
            Ok(Some(f))
        }
        _ => Err(Invalid),
    }
}

/// Identifiant valide, strictement après le précédent.
fn identifiant(r: &mut Reader<'_>, precedent: Option<&str>) -> Result<String> {
    let id = r.string()?;
    if !identifiant_valide(&id) || precedent.is_some_and(|p| p >= id.as_str()) {
        return Err(Invalid);
    }
    Ok(id)
}

/// Indice d'une ressource déjà décodée.
fn ressource(r: &mut Reader<'_>, c: &Contenu) -> Result<IdRessource> {
    let x = IdRessource(r.u16()?);
    if (x.0 as usize) < c.ressources.len() { Ok(x) } else { Err(Invalid) }
}

/// Effectif de chaque modèle de formation, subordonnées comprises ; `None` si une subordonnée
/// n'est pas d'un échelon plus petit ou si un effectif dépasse [`MAX_EFFECTIF_FORMATION`].
/// Les échelons du plus petit au plus grand : chaque modèle ne compte que des effectifs déjà
/// connus.
fn effectifs(formations: &[TypeFormation]) -> Option<Vec<u32>> {
    let mut v = vec![0u32; formations.len()];
    for echelon in Echelon::TOUS {
        for (k, f) in formations.iter().enumerate().filter(|(_, f)| f.echelon == echelon) {
            let mut n = f.membres.len() as u32;
            for e in &f.elements {
                let s = formations.get(e.modele.0 as usize)?;
                if s.echelon >= f.echelon {
                    return None;
                }
                n = n.checked_add(v[e.modele.0 as usize].checked_mul(u32::from(e.nombre))?)?;
            }
            if n > MAX_EFFECTIF_FORMATION {
                return None;
            }
            v[k] = n;
        }
    }
    Some(v)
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
    let n = r.count()?;
    if n > u16::MAX as usize {
        return Err(Invalid);
    }
    for _ in 0..n {
        let id = identifiant(&mut r, c.ressources.last().map(|x| x.id.as_str()))?;
        let unite = match r.u8()? {
            0 => UniteCompte::Litre,
            1 => UniteCompte::Kilogramme,
            2 => UniteCompte::Piece,
            _ => return Err(Invalid),
        };
        let (masse, volume) = (fini(&mut r)?, fini(&mut r)?);
        if masse < 0.0 || volume < 0.0 {
            return Err(Invalid);
        }
        c.ressources.push(TypeRessource { id, unite, masse, volume });
    }
    let n = r.count()?;
    if n > u16::MAX as usize {
        return Err(Invalid);
    }
    for _ in 0..n {
        let id = identifiant(&mut r, c.zombies.last().map(|z| z.id.as_str()))?;
        c.zombies.push(TypeZombie {
            id,
            vitesse_errance: fini(&mut r)?,
            vitesse_course: fini(&mut r)?,
            ecart_vitesse: fini(&mut r)?,
            ecart_direction: fini(&mut r)?,
            facteur_eau: fini(&mut r)?,
            periode_cap: r.u32()?,
            cos_demi_cone: fini(&mut r)?,
            portee_vue: fini(&mut r)?,
            rayon_odorat: fini(&mut r)?,
            perception_errance: r.u32()?,
            perception_chasse: r.u32()?,
            memoire_proie: r.u32()?,
            rayon_relais: fini(&mut r)?,
            fraicheur_alerte: r.u32()?,
            rayon_fumee: fini(&mut r)?,
            duree_attirance: r.u32()?,
            rayon_contact: fini(&mut r)?,
            delai_zombification: r.u32()?,
            duree_brulure: r.u32()?,
            souffle_letal: fini(&mut r)?,
            morsure_interieur: fini(&mut r)?,
        });
    }
    let n = r.count()?;
    if n > u8::MAX as usize {
        return Err(Invalid);
    }
    for _ in 0..n {
        let id = identifiant(&mut r, c.itineraires.last().map(|i| i.id.as_str()))?;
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
        c.itineraires.push(ClasseItineraire { id, masse_t, largeur_dm, hauteur_dm, chenille, vmax });
    }
    let n = r.count()?;
    if n > u16::MAX as usize {
        return Err(Invalid);
    }
    for _ in 0..n {
        let id = identifiant(&mut r, c.armes.last().map(|a| a.id.as_str()))?;
        let k = usize::from(r.u8()?);
        if !(1..=MAX_MUNITIONS_ARME).contains(&k) {
            return Err(Invalid);
        }
        let mut munitions: Vec<MunitionArme> = Vec::with_capacity(k);
        for _ in 0..k {
            let m = MunitionArme {
                ressource: ressource(&mut r, &c)?,
                rayon_effet: fini(&mut r)?,
                efficacite: fini(&mut r)?,
                obus: match r.u8()? {
                    0 => None,
                    1 => Some(IdBombe(r.u16()?)),
                    _ => return Err(Invalid),
                },
                incendiaire: match r.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(Invalid),
                },
                vitesse: fini(&mut r)?,
            };
            // Une vitesse au tir direct, aucune au tir indirect.
            let vitesse_attendue = m.obus.is_none();
            if m.rayon_effet < 0.0
                || !(0.0..=1.0).contains(&m.efficacite)
                || m.vitesse < 0.0
                || (m.vitesse > 0.0) != vitesse_attendue
                || (m.incendiaire && m.obus.is_some())
                || munitions.iter().any(|x| x.ressource == m.ressource)
            {
                return Err(Invalid);
            }
            munitions.push(m);
        }
        let (portee, portee_errants, intervalle) = (fini(&mut r)?, fini(&mut r)?, fini(&mut r)?);
        let rafale = [r.u16()?, r.u16()?];
        let pause = [fini(&mut r)?, fini(&mut r)?];
        let chargeur = r.u16()?;
        let rechargement = fini(&mut r)?;
        let reaction = [fini(&mut r)?, fini(&mut r)?];
        let (touche_pres, distance_touche, touche_plancher) = (fini(&mut r)?, fini(&mut r)?, fini(&mut r)?);
        let facteur_mouvement = fini(&mut r)?;
        let portee_bruit = fini(&mut r)?;
        let tourelle = match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err(Invalid),
        };
        let indirect = match r.u8()? {
            0 => None,
            1 => {
                let (portee_min, portee_max, mise_en_batterie) = (fini(&mut r)?, fini(&mut r)?, fini(&mut r)?);
                if !(0.0..portee_max).contains(&portee_min) || mise_en_batterie < 0.0 {
                    return Err(Invalid);
                }
                Some(TirIndirect { portee_min, portee_max, mise_en_batterie })
            }
            _ => return Err(Invalid),
        };
        // Tir indirect : chaque munition a son obus ; tir direct : aucune.
        if munitions.iter().any(|m| m.obus.is_some() != indirect.is_some()) {
            return Err(Invalid);
        }
        let groupe_min = r.u16()?;
        let valide = portee > 0.0
            && (0.0..=portee).contains(&portee_errants)
            && intervalle > 0.0
            && (1..=rafale[1]).contains(&rafale[0])
            && (0.0..=pause[1]).contains(&pause[0])
            && chargeur > 0
            && rechargement >= 0.0
            && (0.0..=reaction[1]).contains(&reaction[0])
            && distance_touche > 0.0
            && portee_bruit >= 0.0
            && groupe_min >= 1
            && [touche_pres, touche_plancher, facteur_mouvement].iter().all(|p| (0.0..=1.0).contains(p));
        if !valide {
            return Err(Invalid);
        }
        c.armes.push(TypeArme {
            id,
            munitions,
            portee,
            portee_errants,
            intervalle,
            rafale,
            pause,
            chargeur,
            rechargement,
            reaction,
            touche_pres,
            distance_touche,
            touche_plancher,
            facteur_mouvement,
            portee_bruit,
            tourelle,
            indirect,
            groupe_min,
        });
    }
    let n = r.count()?;
    if n > u16::MAX as usize {
        return Err(Invalid);
    }
    for _ in 0..n {
        let id = identifiant(&mut r, c.bombes.last().map(|b| b.id.as_str()))?;
        let munition = ressource(&mut r, &c)?;
        let (portee_largage, vitesse, precision) = (fini(&mut r)?, fini(&mut r)?, fini(&mut r)?);
        let (rendement, rayon_eclats, rayon_feu, portee_bruit) =
            (fini(&mut r)?, fini(&mut r)?, fini(&mut r)?, fini(&mut r)?);
        let ecart_sans_guidage = fini(&mut r)?;
        let nucleaire = match r.u8()? {
            0 => None,
            tetes if usize::from(tetes) <= MAX_TETES => {
                let (kt, hauteur) = (fini(&mut r)?, fini(&mut r)?);
                if !(kt > 0.0 && kt <= 1000.0 && (0.0..=5000.0).contains(&hauteur)) {
                    return Err(Invalid);
                }
                let balistique = match r.u8()? {
                    0 => None,
                    1 => {
                        let (transmission, vol, ecart_tetes) = (fini(&mut r)?, fini(&mut r)?, fini(&mut r)?);
                        let (rayon, consommation) = (fini(&mut r)?, fini(&mut r)?);
                        let garnison = r.u16()?;
                        let carburant = ressource(&mut r, &c)?;
                        let k = r.count()?;
                        let mut unites: Vec<IdUnite> = Vec::with_capacity(k / 2);
                        for _ in 0..k {
                            let u = IdUnite(r.u16()?);
                            // Bornes vérifiées une fois les unités lues.
                            if unites.last().is_some_and(|p| *p >= u) {
                                return Err(Invalid);
                            }
                            unites.push(u);
                        }
                        if [transmission, ecart_tetes, consommation].iter().any(|&x| x < 0.0)
                            || vol.min(rayon) <= 0.0
                            || (garnison > 0 && unites.is_empty())
                        {
                            return Err(Invalid);
                        }
                        Some(Balistique {
                            transmission,
                            vol,
                            ecart_tetes,
                            ctm: ReglesCtm { rayon, garnison, unites, carburant, consommation },
                        })
                    }
                    _ => return Err(Invalid),
                };
                Some(ChargeNucleaire { kt, hauteur, tetes, balistique })
            }
            _ => return Err(Invalid),
        };
        // Plusieurs têtes : un missile balistique seulement (un avion vise un point).
        if nucleaire.as_ref().is_some_and(|n| n.tetes > 1 && n.balistique.is_none()) {
            return Err(Invalid);
        }
        let valide = portee_largage > 0.0
            && vitesse > 0.0
            && ecart_sans_guidage >= precision
            && (0.0..=1.0e6).contains(&rendement)
            && (rendement > 0.0) != nucleaire.is_some()
            && [precision, rayon_eclats, rayon_feu, portee_bruit].iter().all(|&x| x >= 0.0);
        if !valide {
            return Err(Invalid);
        }
        c.bombes.push(TypeBombe {
            id,
            munition,
            portee_largage,
            vitesse,
            precision,
            ecart_sans_guidage,
            rendement,
            rayon_eclats,
            rayon_feu,
            portee_bruit,
            nucleaire,
        });
    }
    // Obus des armes à tir indirect : des bombes du catalogue.
    if c.armes.iter().flat_map(|a| &a.munitions).filter_map(|m| m.obus).any(|b| b.0 as usize >= c.bombes.len()) {
        return Err(Invalid);
    }
    let n = r.count()?;
    if n > crate::tile::codes::VEGETATION.len() {
        return Err(Invalid);
    }
    for _ in 0..n {
        let id = identifiant(&mut r, c.combustibles.last().map(|x| x.id.as_str()))?;
        let vegetation = r.u8()?;
        let (vitesse, duree, facteur_vent, humidite_extinction) =
            (fini(&mut r)?, fini(&mut r)?, fini(&mut r)?, fini(&mut r)?);
        let seuils_allumage = [fini(&mut r)?, fini(&mut r)?];
        let valide = (1..crate::tile::codes::VEGETATION.len() as u8).contains(&vegetation)
            && seuils_allumage.iter().all(|&x| x > 0.0)
            && !c.combustibles.iter().any(|x| x.vegetation == vegetation)
            && vitesse > 0.0
            && duree > 0.0
            && facteur_vent >= 0.0
            && (0.0..=100.0).contains(&humidite_extinction);
        if !valide {
            return Err(Invalid);
        }
        c.combustibles.push(TypeCombustible {
            id,
            vegetation,
            vitesse,
            duree,
            facteur_vent,
            humidite_extinction,
            seuils_allumage,
        });
    }
    let n = r.count()?;
    if n > u16::MAX as usize {
        return Err(Invalid);
    }
    for _ in 0..n {
        let id = identifiant(&mut r, c.unites.last().map(|u| u.id.as_str()))?;
        let itineraire = IdItineraire(r.u8()?);
        let vitesse_marche = fini(&mut r)?;
        let vitesse_course = fini(&mut r)?;
        let seuil_alerte = fini(&mut r)?;
        if itineraire.0 as usize >= c.itineraires.len()
            || vitesse_marche <= 0.0
            || vitesse_course < vitesse_marche
            || !(0.0..=1.0).contains(&seuil_alerte)
        {
            return Err(Invalid);
        }
        let n_armes = usize::from(r.u8()?);
        if n_armes > MAX_ARMES_UNITE {
            return Err(Invalid);
        }
        let mut armes: Vec<Dotation> = Vec::with_capacity(n_armes);
        for _ in 0..n_armes {
            let d = lire_dotation(&mut r, &c)?;
            if armes.iter().any(|x| x.arme == d.arme) {
                return Err(Invalid);
            }
            armes.push(d);
        }
        let vehicule = match r.u8()? {
            0 => None,
            1 => {
                let places = r.u16()?;
                let carburant = ressource(&mut r, &c)?;
                let (reservoir, consommation, debit_plein) = (fini(&mut r)?, fini(&mut r)?, fini(&mut r)?);
                let (portee_bruit, ecart) = (fini(&mut r)?, fini(&mut r)?);
                let (longueur, largeur) = (fini(&mut r)?, fini(&mut r)?);
                let vitesse_tourelle = fini(&mut r)?;
                let seuil_alerte = fini(&mut r)?;
                let fret = lire_fret(&mut r)?;
                let valide = vitesse_tourelle >= 0.0
                    && (0.0..=1.0).contains(&seuil_alerte)
                    && reservoir > 0.0
                    && consommation >= 0.0
                    && debit_plein > 0.0
                    && portee_bruit >= 0.0
                    && ecart > 0.0
                    && largeur > 0.0
                    && largeur <= longueur;
                if !valide {
                    return Err(Invalid);
                }
                Some(Motorisation {
                    places,
                    carburant,
                    reservoir,
                    consommation,
                    debit_plein,
                    portee_bruit,
                    ecart,
                    longueur,
                    largeur,
                    vitesse_tourelle,
                    seuil_alerte,
                    fret,
                })
            }
            _ => return Err(Invalid),
        };
        // Une arme en tourelle demande un véhicule qui a une tourelle.
        let tourelle = vehicule.as_ref().is_some_and(|v| v.vitesse_tourelle > 0.0);
        if armes.iter().any(|d| c.armes[d.arme.0 as usize].tourelle) && !tourelle {
            return Err(Invalid);
        }
        let drapeaux = r.u8()?;
        if drapeaux & !7 != 0 {
            return Err(Invalid);
        }
        // Vérifiée une fois tous les types lus : elle peut viser un type d'après.
        let reaffectation = if drapeaux & 2 != 0 { Some(IdUnite(r.u16()?)) } else { None };
        let infirmier = drapeaux & 4 != 0;
        let (guidage, reconnaissance, experience) = (fini(&mut r)?, fini(&mut r)?, fini(&mut r)?);
        // Un infirmier est un fantassin ; drones et guidage à portée bornée.
        let valide = !(infirmier && vehicule.is_some())
            && (0.0..=GUIDAGE_MAX).contains(&guidage)
            && (0.0..=RECONNAISSANCE_MAX).contains(&reconnaissance)
            && (0.0..=1.0).contains(&experience);
        if !valide {
            return Err(Invalid);
        }
        c.unites.push(TypeUnite {
            id,
            itineraire,
            vitesse_marche,
            vitesse_course,
            armes,
            vehicule,
            seuil_alerte,
            sanitaire: drapeaux & 1 != 0,
            reaffectation,
            infirmier,
            guidage,
            reconnaissance,
            experience,
        });
    }
    // Un poste à l'arrière est un fantassin, autre que soi.
    for (k, u) in c.unites.iter().enumerate() {
        if let Some(x) = u.reaffectation
            && (x.0 as usize == k || c.unites.get(x.0 as usize).is_none_or(|t| t.vehicule.is_some()))
        {
            return Err(Invalid);
        }
    }
    // Garnison du CTM : des unités du catalogue.
    let garnisons = c.bombes.iter().filter_map(|b| b.nucleaire.as_ref()?.balistique.as_ref());
    if garnisons.flat_map(|x| &x.ctm.unites).any(|u| u.0 as usize >= c.unites.len()) {
        return Err(Invalid);
    }
    let n = r.count()?;
    if n > u16::MAX as usize {
        return Err(Invalid);
    }
    for _ in 0..n {
        let id = identifiant(&mut r, c.aeronefs.last().map(|a| a.id.as_str()))?;
        let (vitesse, vitesse_verticale, hauteur_croisiere) = (fini(&mut r)?, fini(&mut r)?, fini(&mut r)?);
        let places = r.u16()?;
        let carburant = ressource(&mut r, &c)?;
        let (reservoir, consommation) = (fini(&mut r)?, fini(&mut r)?);
        let (debit_plein, portee_bruit) = (fini(&mut r)?, fini(&mut r)?);
        let valide = vitesse > 0.0
            && vitesse_verticale > 0.0
            && hauteur_croisiere > 0.0
            && reservoir > 0.0
            && consommation >= 0.0
            && debit_plein > 0.0
            && portee_bruit >= 0.0;
        if !valide {
            return Err(Invalid);
        }
        let voilure_fixe = match r.u8()? {
            0 => None,
            1 => {
                let (vitesse_min, roulage, virage) = (fini(&mut r)?, fini(&mut r)?, fini(&mut r)?);
                let vitesse_roulage = fini(&mut r)?;
                let valide = vitesse_min > 0.0
                    && vitesse_min <= vitesse
                    && roulage > 0.0
                    && virage > 0.0
                    && vitesse_roulage > 0.0
                    && vitesse_roulage <= vitesse_min;
                if !valide {
                    return Err(Invalid);
                }
                let gabarit = Gabarit::lire(&mut r)?;
                let embarque = match r.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(Invalid),
                };
                Some(VoilureFixe { vitesse_min, roulage, virage, vitesse_roulage, gabarit, embarque })
            }
            _ => return Err(Invalid),
        };
        let k = usize::from(r.u8()?);
        if k > MAX_CHARGEMENTS {
            return Err(Invalid);
        }
        let mut chargements: Vec<Chargement> = Vec::with_capacity(k);
        for _ in 0..k {
            let id = r.string()?;
            let (bombe, nombre) = (IdBombe(r.u16()?), r.u16()?);
            // Un missile balistique ne part pas d'un avion.
            let valide = identifiant_valide(&id)
                && !chargements.iter().any(|x| x.id == id)
                && nombre > 0
                && c.bombes
                    .get(bombe.0 as usize)
                    .is_some_and(|b| b.nucleaire.as_ref().is_none_or(|n| n.balistique.is_none()));
            if !valide {
                return Err(Invalid);
            }
            chargements.push(Chargement { id, bombe, nombre });
        }
        let fret = lire_fret(&mut r)?;
        let largage = match r.u8()? {
            0 => None,
            1 => {
                let plateforme = IdConstruction(r.u16()?);
                let (charge, hauteur) = (fini(&mut r)?, fini(&mut r)?);
                let (descente, intervalle) = (fini(&mut r)?, fini(&mut r)?);
                // Il largue ce qu'il porte : il lui faut du fret.
                if charge <= 0.0 || hauteur <= 0.0 || descente <= 0.0 || intervalle <= 0.0 || fret.is_none() {
                    return Err(Invalid);
                }
                Some(LargageFret { plateforme, charge, hauteur, descente, intervalle })
            }
            _ => return Err(Invalid),
        };
        let reconnaissance = fini(&mut r)?;
        if !(0.0..=RECONNAISSANCE_MAX).contains(&reconnaissance) {
            return Err(Invalid);
        }
        let n_armes = usize::from(r.u8()?);
        if n_armes > MAX_ARMES_UNITE {
            return Err(Invalid);
        }
        let mut armes: Vec<ArmeDeBord> = Vec::with_capacity(n_armes);
        for _ in 0..n_armes {
            let dotation = lire_dotation(&mut r, &c)?;
            let (axe, ouverture) = (fini(&mut r)?, fini(&mut r)?);
            let tour = std::f32::consts::PI;
            if !(-tour..=tour).contains(&axe) || ouverture <= 0.0 || ouverture > tour {
                return Err(Invalid);
            }
            armes.push(ArmeDeBord { dotation, axe, ouverture });
        }
        // Au-delà, la hauteur d'un tir ne tient pas dans un `TirVue`.
        if !armes.is_empty() && hauteur_croisiere > HAUTEUR_TIR_MAX {
            return Err(Invalid);
        }
        c.aeronefs.push(TypeAeronef {
            id,
            vitesse,
            vitesse_verticale,
            hauteur_croisiere,
            places,
            carburant,
            reservoir,
            consommation,
            debit_plein,
            portee_bruit,
            voilure_fixe,
            chargements,
            fret,
            largage,
            reconnaissance,
            armes,
        });
    }
    let n = r.count()?;
    if n > u16::MAX as usize {
        return Err(Invalid);
    }
    for _ in 0..n {
        let id = identifiant(&mut r, c.navires.last().map(|x| x.id.as_str()))?;
        let mut f = [0.0f32; 8];
        for v in &mut f {
            *v = fini(&mut r)?;
        }
        let [vitesse, virage, tirant_eau, longueur, largeur, portee_bruit, chargement, charge] = f;
        let (passagers, vehicules, embarcations) = (r.u16()?, r.u16()?, r.u16()?);
        let embarcation = match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err(Invalid),
        };
        if vitesse <= 0.0
            || virage <= 0.0
            || tirant_eau < 0.0
            || longueur <= 0.0
            || largeur <= 0.0
            || portee_bruit < 0.0
            || chargement < 0.0
            || charge < 0.0
            || (!embarcation && (chargement > 0.0 || charge > 0.0))
        {
            return Err(Invalid);
        }
        let pont = match r.u8()? {
            0 => None,
            k if usize::from(k) <= MAX_SPOTS => {
                let hauteur = fini(&mut r)?;
                let mut spots = Vec::with_capacity(usize::from(k));
                for _ in 0..k {
                    let x = [fini(&mut r)?, fini(&mut r)?];
                    if x[0].abs() > longueur / 2.0 || x[1].abs() > largeur / 2.0 {
                        return Err(Invalid);
                    }
                    spots.push(x);
                }
                if hauteur <= 0.0 {
                    return Err(Invalid);
                }
                let avions = match r.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(Invalid),
                };
                Some(PontEnvol { hauteur, spots, avions })
            }
            _ => return Err(Invalid),
        };
        c.navires.push(TypeNavire {
            id,
            vitesse,
            virage,
            tirant_eau,
            longueur,
            largeur,
            passagers,
            vehicules,
            embarcations,
            embarcation,
            portee_bruit,
            chargement,
            charge,
            pont,
        });
    }
    let n = r.count()?;
    if n > u16::MAX as usize {
        return Err(Invalid);
    }
    for _ in 0..n {
        let id = identifiant(&mut r, c.constructions.last().map(|x| x.id.as_str()))?;
        let categorie = match r.u8()? {
            0 => Categorie::Defenses,
            1 => Categorie::Franchissement,
            2 => Categorie::Soutien,
            _ => return Err(Invalid),
        };
        let (longueur, largeur, hauteur) = (fini(&mut r)?, fini(&mut r)?, fini(&mut r)?);
        let niveaux = r.u8()?;
        let k = r.count()?;
        let mut cout: Vec<(IdRessource, f32)> = Vec::with_capacity(k / 8);
        for _ in 0..k {
            let x = ressource(&mut r, &c)?;
            let quantite = fini(&mut r)?;
            if quantite <= 0.0 || cout.last().is_some_and(|(p, _)| *p >= x) {
                return Err(Invalid);
            }
            cout.push((x, quantite));
        }
        let k = r.count()?;
        let mut batisseurs: Vec<IdUnite> = Vec::with_capacity(k / 2);
        for _ in 0..k {
            let b = IdUnite(r.u16()?);
            if b.0 as usize >= c.unites.len() || batisseurs.last().is_some_and(|p| *p >= b) {
                return Err(Invalid);
            }
            batisseurs.push(b);
        }
        let batisseurs_min = r.u16()?;
        let duree = fini(&mut r)?;
        let portee_materiaux = fini(&mut r)?;
        let drapeaux = r.u8()?;
        if drapeaux & !15 != 0 {
            return Err(Invalid);
        }
        let emplacement = if drapeaux & 2 != 0 {
            let portee = fini(&mut r)?;
            if portee <= 0.0 {
                return Err(Invalid);
            }
            Some(Emplacement { portee, gabarit: Gabarit::lire(&mut r)? })
        } else {
            None
        };
        let hopital = if drapeaux & 4 != 0 {
            let (lits, rayon) = (r.u16()?, fini(&mut r)?);
            if lits == 0 || rayon <= 0.0 {
                return Err(Invalid);
            }
            Some(Hopital { lits, rayon })
        } else {
            None
        };
        let incinerateur = if drapeaux & 8 != 0 {
            let (debit, portee) = (fini(&mut r)?, fini(&mut r)?);
            let combustible = match r.u8()? {
                0 => None,
                1 => {
                    let x = ressource(&mut r, &c)?;
                    let q = fini(&mut r)?;
                    if q <= 0.0 {
                        return Err(Invalid);
                    }
                    Some((x, q))
                }
                _ => return Err(Invalid),
            };
            if debit <= 0.0 || portee <= 0.0 {
                return Err(Invalid);
            }
            Some(Incinerateur { debit, portee, combustible })
        } else {
            None
        };
        let valide = [longueur, largeur, hauteur].iter().all(|v| *v > 0.0)
            && (1..=MAX_NIVEAUX).contains(&niveaux)
            && !batisseurs.is_empty()
            && batisseurs_min >= 1
            && duree > 0.0
            && portee_materiaux >= 0.0;
        if !valide {
            return Err(Invalid);
        }
        c.constructions.push(TypeConstruction {
            id,
            categorie,
            longueur,
            largeur,
            hauteur,
            niveaux,
            cout,
            batisseurs,
            batisseurs_min,
            duree,
            portee_materiaux,
            franchissable: drapeaux & 1 != 0,
            emplacement,
            hopital,
            incinerateur,
        });
    }
    // Plateformes de largage : des constructions du catalogue.
    if c.aeronefs.iter().filter_map(|a| a.largage).any(|l| l.plateforme.0 as usize >= c.constructions.len()) {
        return Err(Invalid);
    }
    for _ in 0..r.count()? {
        let id = identifiant(&mut r, c.plans.last().map(|p| p.id.as_str()))?;
        let k = r.count()?;
        if k == 0 || k > MAX_ELEMENTS_PLAN {
            return Err(Invalid);
        }
        let mut elements = Vec::with_capacity(k);
        for _ in 0..k {
            let genre = IdConstruction(r.u16()?);
            let decalage = [fini(&mut r)?, fini(&mut r)?];
            let (cap, niveau) = (r.u8()?, r.u8()?);
            let niveaux = c.constructions.get(genre.0 as usize).ok_or(Invalid)?.niveaux;
            if niveau >= niveaux || decalage.iter().any(|v| v.abs() > MAX_DECALAGE_PLAN) {
                return Err(Invalid);
            }
            elements.push(ElementPlan { genre, decalage, cap, niveau });
        }
        c.plans.push(Plan { id, elements });
    }
    let n = r.count()?;
    if n > u16::MAX as usize {
        return Err(Invalid);
    }
    for _ in 0..n {
        let id = identifiant(&mut r, c.regiments.last().map(|x| x.id.as_str()))?;
        let (moral, debandade) = (fini(&mut r)?, fini(&mut r)?);
        if !(0.0..=1.0).contains(&moral) || !(0.0..=1.0).contains(&debandade) {
            return Err(Invalid);
        }
        c.regiments.push(Regiment { id, moral, debandade });
    }
    let n = r.count()?;
    if n > u16::MAX as usize {
        return Err(Invalid);
    }
    for _ in 0..n {
        let id = identifiant(&mut r, c.formations.last().map(|x| x.id.as_str()))?;
        let echelon = Echelon::depuis(r.u8()?).ok_or(Invalid)?;
        let k = r.count()?;
        if k > MAX_EFFECTIF_FORMATION as usize {
            return Err(Invalid);
        }
        let mut membres = Vec::with_capacity(k.min(64));
        for _ in 0..k {
            let m = IdUnite(r.u16()?);
            if m.0 as usize >= c.unites.len() {
                return Err(Invalid);
            }
            membres.push(m);
        }
        let k = r.count()?;
        if k > MAX_ELEMENTS_FORMATION {
            return Err(Invalid);
        }
        let mut elements = Vec::with_capacity(k);
        for _ in 0..k {
            let e = ElementFormation { modele: IdFormation(r.u16()?), nombre: r.u8()? };
            // L'échelon des subordonnées se vérifie quand toutes les formations sont lues.
            if e.modele.0 as usize >= n || e.nombre == 0 {
                return Err(Invalid);
            }
            elements.push(e);
        }
        let ecart = fini(&mut r)?;
        let numerotee = match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err(Invalid),
        };
        if !(ecart > 0.0 && ecart <= ECART_FORMATION_MAX) || (membres.is_empty() && elements.is_empty()) {
            return Err(Invalid);
        }
        c.formations.push(TypeFormation { id, echelon, membres, elements, ecart, numerotee });
    }
    // Subordonnées d'un échelon plus petit (donc sans cycle), effectifs bornés.
    effectifs(&c.formations).ok_or(Invalid)?;
    for _ in 0..r.count()? {
        let id = identifiant(&mut r, c.scenarios.last().map(|s| s.id.as_str()))?;
        let graine = r.u64()?;
        let densite_zombies = fini(&mut r)?;
        let type_zombie = IdZombie(r.u16()?);
        if densite_zombies < 0.0 || type_zombie.0 as usize >= c.zombies.len() {
            return Err(Invalid);
        }
        let k = r.u8()? as usize;
        let zones_peuplees = r.slice(k)?.to_vec();
        if zones_peuplees.windows(2).any(|p| p[0] >= p[1]) || zones_peuplees.iter().any(|&z| z as usize >= ZONES.len())
        {
            return Err(Invalid);
        }
        let n = r.count()?;
        let mut tiles_actives: Vec<TileId> = Vec::with_capacity(n / 8);
        for _ in 0..n {
            let t = r.tile()?;
            if tiles_actives.last().is_some_and(|p| *p >= t) {
                return Err(Invalid);
            }
            tiles_actives.push(t);
        }
        let n = r.count()?;
        let mut sans_zombie: Vec<TileId> = Vec::with_capacity(n / 8);
        for _ in 0..n {
            let t = r.tile()?;
            if sans_zombie.last().is_some_and(|p| *p >= t) {
                return Err(Invalid);
            }
            sans_zombie.push(t);
        }
        let mut groupes = Vec::new();
        for _ in 0..r.count()? {
            let position = r.pos()?;
            let cap = r.u8()?;
            let rayon_degage = fini(&mut r)?;
            if rayon_degage < 0.0 {
                return Err(Invalid);
            }
            let k = r.count()?;
            let mut membres = Vec::with_capacity(k / 2);
            for _ in 0..k {
                let m = IdUnite(r.u16()?);
                if m.0 as usize >= c.unites.len() {
                    return Err(Invalid);
                }
                membres.push(m);
            }
            if membres.is_empty() {
                return Err(Invalid);
            }
            let regiment = match r.u8()? {
                0 => None,
                1 => {
                    let x = IdRegiment(r.u16()?);
                    if x.0 as usize >= c.regiments.len() {
                        return Err(Invalid);
                    }
                    Some(x)
                }
                _ => return Err(Invalid),
            };
            let navire = lire_navire(&mut r)?;
            groupes.push(GroupeInitial { position, cap, membres, rayon_degage, regiment, navire });
        }
        let mut navires: Vec<NavireInitial> = Vec::new();
        for k in 0..r.count()? {
            let genre = IdNavire(r.u16()?);
            let position = r.pos()?;
            let cap = r.u8()?;
            let porteur = lire_navire(&mut r)?;
            // Un porteur avant ce qu'il porte, qui est une embarcation et lui a un radier.
            let valide = c.navires.get(genre.0 as usize).is_some_and(|t| {
                porteur.is_none_or(|p| {
                    usize::from(p) < k
                        && t.embarcation
                        && navires.get(usize::from(p)).is_some_and(|x| c.navires[x.genre.0 as usize].embarcations > 0)
                })
            });
            if !valide {
                return Err(Invalid);
            }
            let nom = r.string()?.to_owned();
            if nom.len() > MAX_NOM_NAVIRE {
                return Err(Invalid);
            }
            let mut listes: [Vec<(IdRessource, f32)>; 2] = Default::default();
            for liste in &mut listes {
                for _ in 0..r.count()? {
                    let x = ressource(&mut r, &c)?;
                    let q = fini(&mut r)?;
                    if q <= 0.0 || liste.last().is_some_and(|p| p.0 >= x) {
                        return Err(Invalid);
                    }
                    liste.push((x, q));
                }
            }
            let [stocks, aviation] = listes;
            // Une soute d'aviation sur un navire qui a un pont d'envol seulement.
            if !aviation.is_empty() && c.navires[genre.0 as usize].pont.is_none() {
                return Err(Invalid);
            }
            navires.push(NavireInitial { genre, position, cap, porteur, nom, stocks, aviation });
        }
        if groupes.iter().any(|g| g.navire.is_some_and(|n| usize::from(n) >= navires.len())) {
            return Err(Invalid);
        }
        let mut formations = Vec::new();
        for _ in 0..r.count()? {
            let modele = IdFormation(r.u16()?);
            let position = r.pos()?;
            let cap = r.u8()?;
            let rayon_degage = fini(&mut r)?;
            if rayon_degage < 0.0 || modele.0 as usize >= c.formations.len() {
                return Err(Invalid);
            }
            let regiment = match r.u8()? {
                0 => None,
                1 => {
                    let x = IdRegiment(r.u16()?);
                    if x.0 as usize >= c.regiments.len() {
                        return Err(Invalid);
                    }
                    Some(x)
                }
                _ => return Err(Invalid),
            };
            let navire = lire_navire(&mut r)?;
            if navire.is_some_and(|n| usize::from(n) >= navires.len()) {
                return Err(Invalid);
            }
            formations.push(FormationInitiale { modele, position, cap, rayon_degage, regiment, navire });
        }
        let mut aeronefs = Vec::new();
        for _ in 0..r.count()? {
            let genre = IdAeronef(r.u16()?);
            let position = r.pos()?;
            let cap = r.u8()?;
            let carburant = fini(&mut r)?;
            if genre.0 as usize >= c.aeronefs.len() || !(0.0..=1.0).contains(&carburant) {
                return Err(Invalid);
            }
            let k = r.count()?;
            let mut cargaison: Vec<(IdRessource, f32)> = Vec::with_capacity(k / 8);
            for _ in 0..k {
                let x = ressource(&mut r, &c)?;
                let q = fini(&mut r)?;
                if q <= 0.0 || cargaison.last().is_some_and(|p| p.0 >= x) {
                    return Err(Invalid);
                }
                cargaison.push((x, q));
            }
            // Du fret seulement à bord d'un aéronef qui en a.
            let t = &c.aeronefs[genre.0 as usize];
            if !cargaison.is_empty() && t.fret.is_none() {
                return Err(Invalid);
            }
            let chargement = r.u8()?;
            if usize::from(chargement) >= t.chargements.len().max(1) {
                return Err(Invalid);
            }
            // Sur un pont : un navire placé avant, qui en a un, qui accueille ce genre d'aéronef.
            let pont = lire_navire(&mut r)?;
            if let Some(n) = pont {
                let pont_ok = navires
                    .get(usize::from(n))
                    .and_then(|x| c.navires[x.genre.0 as usize].pont.as_ref())
                    .is_some_and(|p| match &t.voilure_fixe {
                        None => true,
                        Some(f) => f.embarque && p.avions,
                    });
                if !pont_ok {
                    return Err(Invalid);
                }
            }
            aeronefs.push(AeronefInitial { genre, position, cap, carburant, cargaison, chargement, pont });
        }
        let mut depots = Vec::new();
        for _ in 0..r.count()? {
            let position = r.pos()?;
            let rayon = fini(&mut r)?;
            if rayon < 0.0 {
                return Err(Invalid);
            }
            let k = r.count()?;
            let mut stocks: Vec<(IdRessource, f32)> = Vec::with_capacity(k / 8);
            for _ in 0..k {
                let x = ressource(&mut r, &c)?;
                let quantite = fini(&mut r)?;
                if quantite < 0.0 || stocks.last().is_some_and(|(p, _)| *p >= x) {
                    return Err(Invalid);
                }
                stocks.push((x, quantite));
            }
            depots.push(DepotInitial { position, rayon, stocks });
        }
        let mut constructions = Vec::new();
        for _ in 0..r.count()? {
            let genre = IdConstruction(r.u16()?);
            let position = r.pos()?;
            let (cap, niveau) = (r.u8()?, r.u8()?);
            if c.constructions.get(genre.0 as usize).is_none_or(|t| niveau >= t.niveaux) {
                return Err(Invalid);
            }
            constructions.push(ConstructionInitiale { genre, position, cap, niveau });
        }
        let mut stocks_lieux: Vec<StocksLieux> = Vec::new();
        for _ in 0..r.count()? {
            let categorie = r.u8()?;
            let rayon = fini(&mut r)?;
            if usize::from(categorie) >= crate::lieux::CATEGORIES.len()
                || rayon < 0.0
                || stocks_lieux.last().is_some_and(|p| p.categorie >= categorie)
            {
                return Err(Invalid);
            }
            let k = r.count()?;
            let mut stocks: Vec<(IdRessource, f32)> = Vec::with_capacity(k / 8);
            for _ in 0..k {
                let x = ressource(&mut r, &c)?;
                let quantite = fini(&mut r)?;
                if quantite < 0.0 || stocks.last().is_some_and(|(p, _)| *p >= x) {
                    return Err(Invalid);
                }
                stocks.push((x, quantite));
            }
            stocks_lieux.push(StocksLieux { categorie, rayon, stocks });
        }
        let k = usize::from(r.u8()?);
        if k > MAX_SNLE {
            return Err(Invalid);
        }
        let mut snle: Vec<SnleInitial> = Vec::with_capacity(k);
        for _ in 0..k {
            let nom = r.string()?;
            let (missile, nombre) = (IdBombe(r.u16()?), r.u16()?);
            let balistique = c
                .bombes
                .get(missile.0 as usize)
                .and_then(|b| b.nucleaire.as_ref())
                .is_some_and(|n| n.balistique.is_some());
            if nom.is_empty() || nom.len() > MAX_NOM_NAVIRE || !balistique {
                return Err(Invalid);
            }
            snle.push(SnleInitial { nom, missile, nombre });
        }
        c.scenarios.push(Scenario {
            id,
            graine,
            densite_zombies,
            type_zombie,
            zones_peuplees,
            tiles_actives,
            sans_zombie,
            groupes,
            formations,
            aeronefs,
            navires,
            depots,
            constructions,
            stocks_lieux,
            snle,
        });
    }
    // Surcharges de marée : une tile surchargée une seule fois, jamais source d'elle-même.
    let mut surchargees = std::collections::BTreeSet::new();
    for _ in 0..r.count()? {
        let id = identifiant(&mut r, c.surcharges_marees.last().map(|s| s.id.as_str()))?;
        let source = r.tile()?;
        let k = r.count()?;
        let mut tiles: Vec<TileId> = Vec::with_capacity(k / 8);
        for _ in 0..k {
            let t = r.tile()?;
            if t == source || tiles.last().is_some_and(|p| *p >= t) || !surchargees.insert(t) {
                return Err(Invalid);
            }
            tiles.push(t);
        }
        c.surcharges_marees.push(SurchargeMaree { id, source, tiles });
    }
    c.sante = match r.u8()? {
        0 => None,
        1 => Some(ReglesSante::lire(&mut r, &c)?),
        _ => return Err(Invalid),
    };
    // Un facteur de vitesse du délai : au plus 1.
    if c.sante.is_some_and(|s| s.stabilisation > 1.0) {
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

    #[test]
    fn identifiants() {
        for ok in ["base", "ordinaire", "vab-ultima", "p4"] {
            assert!(identifiant_valide(ok), "{ok}");
        }
        for ko in ["", "Base", "4x4", "a_b", "fin-", "a--b", "é"] {
            assert!(!identifiant_valide(ko), "{ko}");
        }
    }
}
