//! Codes des énumérations de la BD TOPO, dans l'ordre du format : un octet
//! est l'indice dans la liste. 254 : valeur vide ; 255 : valeur inconnue.
//! L'ordre est figé ; ajouter une valeur, c'est l'ajouter **à la fin**.

/// Valeur vide dans la BD TOPO.
pub const EMPTY: u8 = 254;
/// Valeur absente de la liste.
pub const UNKNOWN: u8 = 255;

/// Code de `v` dans `list`.
pub fn code(list: &[&str], v: &str) -> u8 {
    list.iter().position(|x| *x == v).map_or(if v.is_empty() { EMPTY } else { UNKNOWN }, |p| p as u8)
}

/// Libellé du code `c`, s'il existe.
pub fn label<'a>(list: &[&'a str], c: u8) -> Option<&'a str> {
    list.get(c as usize).copied()
}

/// Code de l'usage « Résidentiel » dans [`USAGES`].
pub const USAGE_RESIDENTIEL: u8 = 0;

/// Usages des bâtiments (`usage_1`, `usage_2`).
pub const USAGES: &[&str] = &[
    "Résidentiel",
    "Indifférencié",
    "Annexe",
    "Commercial et services",
    "Industriel",
    "Sportif",
    "Religieux",
    "Agricole",
];

/// Natures des bâtiments.
pub const BUILDING_NATURES: &[&str] = &[
    "Indifférenciée",
    "Industriel, agricole ou commercial",
    "Eglise",
    "Chapelle",
    "Monument",
    "Serre",
    "Silo",
    "Château",
    "Tour, donjon",
    "Tribune",
    "Moulin à vent",
    "Fort, blockhaus, casemate",
    "Arc de triomphe",
    "Arène ou théâtre antique",
    "Phare",
];

/// Natures des tronçons de route.
pub const ROAD_NATURES: &[&str] = &[
    "Type autoroutier",
    "Route à 2 chaussées",
    "Route à 1 chaussée",
    "Bretelle",
    "Rond-point",
    "Route empierrée",
    "Chemin",
    "Sentier",
    "Escalier",
    "Bac ou liaison maritime",
    "Piste cyclable",
    "Bac ou liaison fluviale",
];

/// Nature d'un tablier tiré d'une voie ferrée ([`Deck`](super::sections::Deck)) : hors des
/// natures de route.
pub const DECK_RAILWAY: u8 = 254;

/// Sens de circulation.
pub const DIRECTIONS: &[&str] = &["Double sens", "Sens direct", "Sens inverse", "Sans objet"];

/// Accès des véhicules légers.
pub const LIGHT_VEHICLE_ACCESS: &[&str] =
    &["Libre", "A péage", "Restreint aux ayants droit", "Physiquement impossible", "Saisonnier"];

/// Classement administratif d'une route (`cpx_classement_administratif`, sa première partie :
/// « Départementale/Route nommée » est une départementale).
pub const ROAD_CLASSES: &[&str] = &["Autoroute", "Nationale", "Départementale", "Route nommée", "Voie communale"];

/// Aménagements cyclables d'un côté de la route.
pub const CYCLE_LANES: &[&str] = &["Bande cyclable", "Piste cyclable", "Aménagement mixte hors voie verte"];

/// Marque transversale au bout d'une route qui arrive à un carrefour (bits, C-09) : ligne
/// de cédez-le-passage.
pub const MARK_GIVE_WAY: u8 = 1;
/// Ligne de STOP.
pub const MARK_STOP: u8 = 2;
/// Passage pour piétons.
pub const MARK_CROSSING: u8 = 4;
/// Ligne d'effet des feux.
pub const MARK_SIGNALS: u8 = 8;
/// Toutes les marques connues.
pub const MARKS: u8 = MARK_GIVE_WAY | MARK_STOP | MARK_CROSSING | MARK_SIGNALS;

/// Zone de la ligne axiale : continue, la visibilité ne permet pas de dépasser (C-09).
pub const ZONE_SOLID: u8 = 1;
/// Zone de la ligne axiale : ligne d'annonce, avant ou après une zone continue.
pub const ZONE_WARNING: u8 = 2;

/// Carrefour : un anneau de giratoire y passe.
pub const JUNCTION_ROUNDABOUT: u8 = 1;
/// Carrefour : réglé par des feux.
pub const JUNCTION_SIGNALS: u8 = 2;

/// Classes de végétation (quartet bas de l'occupation, 1 à 10) ; 5 = haie.
pub const VEGETATION: &[&str] = &[
    "",
    "Forêt fermée de feuillus",
    "Forêt fermée de conifères",
    "Forêt fermée mixte",
    "Bois",
    "Haie",
    "Lande ligneuse",
    "Verger",
    "Vigne",
    "Peupleraie",
    "Forêt ouverte",
];

/// Classes de largeur des cours d'eau.
pub const WATERCOURSE_WIDTHS: &[&str] = &["Entre 0 et 15 m", "Entre 15 et 50 m", "Plus de 50 m", "Sans objet"];

/// Types de lieux d'intérêt.
pub const PLACE_KINDS: &[&str] = &[
    "Mairie",
    "Centrale électrique (CNPE)",
    "Usine de retraitement",
    "Port",
    "Gare",
    "Gare maritime",
    "Aérodrome",
    "Piste",
    "Barrage",
    "Enceinte militaire",
    "Centrale éolienne",
    "Écluse",
    "Hôpital",
    "Usine de production d'eau potable",
    "Dépôt d'hydrocarbures",
];

/// Occupation : eau douce (bit).
pub const OCC_WATER: u8 = 16;
/// Occupation : estran (bit).
pub const OCC_FORESHORE: u8 = 32;
/// Occupation : mer (bit).
pub const OCC_SEA: u8 = 64;
/// Occupation : eau salée (bit).
pub const OCC_SALT: u8 = 128;
/// Occupation : hors de France (gris, infranchissable), quartet bas à 15.
pub const OCC_FOREIGN: u8 = 15;

/// Code INSEE numérique d'une commune : `2A004` → 1 000 004, `2B033` →
/// 1 100 033 (Corse), sinon le code lui-même (`29019` → 29 019).
pub fn commune_code(insee: &str) -> u32 {
    if let Some(r) = insee.strip_prefix("2A") {
        1_000_000 + r.parse::<u32>().unwrap_or(0)
    } else if let Some(r) = insee.strip_prefix("2B") {
        1_100_000 + r.parse::<u32>().unwrap_or(0)
    } else {
        insee.parse().unwrap_or(0)
    }
}

/// La commune de ce code ([`commune_code`]) est outre-mer (`971…` à `976…`) ; ceux de Corse viennent bien après.
pub fn outre_mer(code: u32) -> bool {
    (97_000..98_000).contains(&code)
}

/// Code INSEE d'un code numérique ([`commune_code`] à l'envers).
pub fn commune_insee(code: u32) -> String {
    match code {
        1_100_000.. => format!("2B{:03}", code - 1_100_000),
        1_000_000.. => format!("2A{:03}", code - 1_000_000),
        _ => format!("{code:05}"),
    }
}
