//! Fret (D-03, G-03) : un navire charge les stocks d'un port et les décharge dans un autre ; un train, ceux d'une
//! gare. Dans ce qui suit, « port » et « navire » valent aussi pour une gare et un train.

#[allow(unused_imports)]
use super::*;

/// Port ou gare où l'on fait escale : un lieu dont le type a une escale
/// ([`Escale`](crate::catalogue::Escale)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Port {
    /// Catégorie du lieu ([`crate::lieux::Lieu::categorie`]).
    pub categorie: u8,
    /// Son rang dans sa catégorie ([`crate::lieux::Lieux::rang`]).
    pub rang: u32,
}

codec_struct!(Port { categorie: U8, rang: Varint } si crate::lieux::code_valide(categorie));

/// Liaison de fret d'un navire : l'ordre [`Consigne::Fret`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Liaison {
    /// Port où il charge ; `None` : il ne fait que décharger.
    pub de: Option<Port>,
    /// Port où il décharge ; `None` : il ne fait que charger, et y reste.
    pub vers: Option<Port>,
    /// Ressources à charger (indices dans celles du catalogue), strictement croissantes, [`MAX_LOTS`] au plus ;
    /// vide : tout ce que le port a, sauf les corps.
    pub ressources: Vec<u16>,
    /// Ordre permanent : recommencer sans fin, en attendant au port de chargement qu'il y ait de quoi.
    pub navette: bool,
}

codec_struct!(Liaison { de: Peut<Lui>, vers: Peut<Lui>, ressources: Liste<U16, MAX_LOTS>, navette: Booleen }
    si (de.is_some() || vers.is_some())
        && de != vers
        && (!navette || de.is_some() && vers.is_some())
        && ressources.windows(2).all(|p: &[u16]| p[0] < p[1]));

/// Où en est un navire de sa liaison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EtatFret {
    /// Il fait route vers le port.
    #[default]
    EnRoute = 0,
    /// Au port, il charge ou décharge.
    AuPort = 1,
    /// Le port n'a pas sa garnison : il attend.
    SansGarnison = 2,
    /// Aucun mouillage assez profond pour lui à portée du port : il attend un autre ordre.
    PeuProfond = 3,
    /// Au port, il n'y a rien à charger : il attend.
    RienACharger = 4,
    /// Il n'a pas de quoi faire la traversée : il attend du carburant.
    SansCarburant = 5,
}

impl EtatFret {
    /// Tous les états, dans l'ordre de leur code.
    pub const TOUS: [EtatFret; 6] = [
        EtatFret::EnRoute,
        EtatFret::AuPort,
        EtatFret::SansGarnison,
        EtatFret::PeuProfond,
        EtatFret::RienACharger,
        EtatFret::SansCarburant,
    ];
}

impl Codec for EtatFret {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }

    fn lire(r: &mut Reader<'_>) -> Result<EtatFret> {
        EtatFret::TOUS.get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}

impl Liaison {
    /// Port où il va décharger, ou charger.
    pub fn port(&self, decharge: bool) -> Option<Port> {
        if decharge { self.vers } else { self.de }
    }
}

/// Liaison de fret en cours d'un navire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiaisonVue {
    /// Son ordre.
    pub liaison: Liaison,
    /// Il va décharger, ou décharge ; sinon, il va charger, ou charge.
    pub decharge: bool,
    /// Où il en est.
    pub etat: EtatFret,
}

codec_struct!(LiaisonVue { liaison: Lui, decharge: Booleen, etat: Lui } si Liaison::port(&liaison, decharge).is_some());

/// Navires au plus dans un [`ServerMessage::Cales`].
pub const MAX_CALES: usize = 1024;

/// Ce qu'un navire a à bord : dans ses cales, sa liaison de fret ; pour lui, son carburant, ses obus et les munitions
/// de ses armes de bord.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CaleVue {
    /// Numéro du navire.
    pub numero: u32,
    /// (ressource, quantité dans son unité de compte), ressources strictement croissantes (indices dans celles
    /// du catalogue).
    pub lots: Vec<(u16, f32)>,
    /// Part emballée de ces lots, ressources strictement croissantes.
    pub emballes: Vec<EmballeVue>,
    /// Conteneurs pleins, en plus de ces lots.
    pub conteneurs: Vec<ConteneurVue>,
    /// Sa liaison, s'il en a une.
    pub liaison: Option<LiaisonVue>,
    /// Carburant, en 1/255 du réservoir ; en haute mer, celui qu'il aura en arrivant. `None` : il n'en brûle pas.
    pub carburant: Option<u8>,
    /// Il n'a pas de quoi faire la traversée qu'on lui demande : il attend un plein, et partira.
    pub attend: bool,
    /// Obus de son canon, s'il en a un.
    pub obus: Option<u16>,
    /// Munitions de ses armes de bord, en 1/255 de leur dotation, s'il en a.
    pub munitions: Option<u8>,
}

codec_struct!(CaleVue {
    numero: Varint, lots: Lots<MAX_LOTS>, emballes: Croissants<Lui, MAX_LOTS>, conteneurs: Conteneurs,
    liaison: Peut<Lui>, carburant: Peut<U8>, attend: Booleen, obus: Peut<U16>, munitions: Peut<U8>
} si !attend || carburant.is_some());

impl Cle for CaleVue {
    type Cle = u32;
    fn cle(&self) -> u32 {
        self.numero
    }
}
