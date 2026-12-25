//! Recherche par ressource (D-05) : « où reste-t-il du F-34 ? », dans le monde entier. Le client dit ce qu'il cherche
//! ([`ClientMessage::Chercher`]) ; tant qu'il le cherche, le serveur lui dit ce qu'il en reste et où
//! ([`ServerMessage::Trouvailles`]).

#[allow(unused_imports)]
use super::*;

/// Endroits au plus dans un [`ServerMessage::Trouvailles`].
pub const MAX_ENDROITS: usize = 64;

/// Ce qui garde un stock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Garde {
    /// Un dépôt.
    Depot(u32),
    /// Le dépôt d'une mairie (son numéro).
    Mairie(u32),
    /// Une fosse commune (le numéro de son dépôt).
    Fosse(u32),
    /// Un véhicule ou un aéronef, dans sa cargaison.
    Vehicule(u32),
    /// Un navire ou un train : ses cales ou ses wagons, et sa soute d'aviation.
    Cale(u32),
}

const G_DEPOT: u8 = 0;
const G_MAIRIE: u8 = 1;
const G_FOSSE: u8 = 2;
const G_VEHICULE: u8 = 3;
const G_CALE: u8 = 4;

codec_enum!(Garde {
    G_DEPOT => Depot(n: Varint),
    G_MAIRIE => Mairie(n: Varint),
    G_FOSSE => Fosse(n: Varint),
    G_VEHICULE => Vehicule(n: Varint),
    G_CALE => Cale(n: Varint),
});

impl Garde {
    /// Ce qui garde les stocks du dépôt `d` ; une soute d'aviation, c'est son navire.
    pub fn du_depot(d: &DepotVue) -> Garde {
        match (d.navire, d.mairie, d.fosse) {
            (Some(navire), ..) => Garde::Cale(navire),
            (_, true, _) => Garde::Mairie(d.numero),
            (.., Some(_)) => Garde::Fosse(d.numero),
            _ => Garde::Depot(d.numero),
        }
    }
}

/// Un endroit où il reste de la ressource cherchée.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EndroitVu {
    /// Ce qui la garde.
    pub garde: Garde,
    /// Où ; `None` : un navire en haute mer, hors de toute tile ([`ServerMessage::Traversees`]).
    pub pos: Option<Pos>,
    /// Quantité, dans l'unité de compte de la ressource : en vrac, emballée et en conteneurs.
    pub quantite: f32,
    /// Dépôt fermé : rien n'en sort tant que le lieu n'est pas repris ou gardé.
    pub ferme: bool,
}

codec_struct!(EndroitVu { garde: Lui, pos: Peut<Position>, quantite: Quantite, ferme: Booleen });

/// Ce qu'il reste d'une ressource dans le monde.
#[derive(Debug, Clone, PartialEq)]
pub struct Trouvailles {
    /// La ressource (indice dans celles du catalogue).
    pub ressource: u16,
    /// Quantité qu'on peut prendre, partout.
    pub total: f32,
    /// Quantité dans des dépôts fermés, en plus.
    pub ferme: f32,
    /// Nombre d'endroits où il y en a, fermés compris.
    pub endroits: u32,
    /// Les plus gros, [`MAX_ENDROITS`] au plus : ceux où l'on peut en prendre d'abord, du plus gros au plus petit.
    pub gros: Vec<EndroitVu>,
}

codec_struct!(Trouvailles {
    ressource: U16, total: Quantite, ferme: Quantite, endroits: Varint, gros: Liste<Lui, MAX_ENDROITS>
} si gros.len() <= endroits as usize);

impl Trouvailles {
    /// Ce qu'il reste de `ressource` dans `endroits`, chacun une fois ; les vides ne comptent pas.
    pub fn nouvelles(ressource: u16, mut endroits: Vec<EndroitVu>) -> Trouvailles {
        endroits.retain(|e| e.quantite > 0.0);
        endroits
            .sort_by(|a, b| a.ferme.cmp(&b.ferme).then(b.quantite.total_cmp(&a.quantite)).then(a.garde.cmp(&b.garde)));
        // `sum` rendrait −0 sans aucun endroit, que le codec refuse.
        let somme =
            |ferme| endroits.iter().filter(|e| e.ferme == ferme).fold(0.0, |total, e| total + f64::from(e.quantite));
        let (total, ferme) = (somme(false) as f32, somme(true) as f32);
        let nombre = endroits.len() as u32;
        endroits.truncate(MAX_ENDROITS);
        Trouvailles { ressource, total, ferme, endroits: nombre, gros: endroits }
    }
}
