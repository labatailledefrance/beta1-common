//! Transports du monde entier (D-03) : lesquels attendent un ordre, et ce que portent les autres, d'où et vers où. Le
//! client dit qu'il les regarde ([`ClientMessage::VoirTransports`]) ; tant qu'il les regarde, le serveur les lui dit
//! ([`ServerMessage::Transports`]).

#[allow(unused_imports)]
use super::*;

/// Types de transports au plus dans un [`ServerMessage::Transports`].
pub const MAX_PARCS: usize = 64;
/// Transports libres au plus d'un [`ParcVu`].
pub const MAX_LIBRES: usize = 16;
/// Flux au plus dans un [`ServerMessage::Transports`].
pub const MAX_FLUX: usize = 64;

/// Sorte de transport : elle dit dans quelle liste du catalogue est son type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Moyen {
    /// Un véhicule à charge utile.
    Vehicule = 0,
    /// Un aéronef qui porte du fret.
    Aeronef = 1,
    /// Un navire qui a des cales, ou un engin de débarquement.
    Navire = 2,
    /// Un train.
    Train = 3,
}

impl Moyen {
    /// Toutes, dans l'ordre de leur octet.
    pub const TOUS: [Moyen; 4] = [Moyen::Vehicule, Moyen::Aeronef, Moyen::Navire, Moyen::Train];
}

impl Codec for Moyen {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }
    fn lire(r: &mut Reader<'_>) -> Result<Moyen> {
        Moyen::TOUS.get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}

/// Un transport qui attend un ordre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Libre {
    /// Son numéro.
    pub numero: u32,
    /// Où il est.
    pub pos: Pos,
}

impl Numerote for Libre {
    fn numero(&self) -> u32 {
        self.numero
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        Position::ecrire(w, &self.pos);
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<Libre> {
        Ok(Libre { numero, pos: Position::lire(r)? })
    }
}

/// Les transports d'un même type, en état de marche et pas eux-mêmes transportés.
#[derive(Debug, Clone, PartialEq)]
pub struct ParcVu {
    /// Leur sorte.
    pub moyen: Moyen,
    /// Leur type (indice dans sa liste du catalogue).
    pub genre: u16,
    /// Combien.
    pub total: u32,
    /// Combien attendent un ordre.
    pub attente: u32,
    /// Ceux-là, numéros croissants, [`MAX_LIBRES`] au plus.
    pub libres: Vec<Libre>,
}

codec_struct!(ParcVu { moyen: Lui, genre: U16, total: Varint, attente: Varint, libres: Numerotes<MAX_LIBRES> }
    si attente <= total && libres.len() == (attente as usize).min(MAX_LIBRES));

impl Cle for ParcVu {
    type Cle = (Moyen, u16);
    fn cle(&self) -> (Moyen, u16) {
        (self.moyen, self.genre)
    }
}

/// Un bout d'un flux.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Bout {
    /// Des stocks : un dépôt, une mairie, un navire à vider.
    Stocks {
        /// Ce qui les garde.
        garde: Garde,
        /// Où ; `None` pour un navire, qui bouge.
        pos: Option<Pos>,
    },
    /// Un port ou une gare.
    Port(Port),
    /// Les chantiers d'une zone, dont voici le centre.
    Chantiers(Pos),
    /// Une formation à ravitailler (son numéro).
    Formation(u32),
    /// Une unité à ravitailler (son numéro).
    Unite(u32),
    /// Un point : là où un dépôt au sol naîtra, une grève, le début d'un axe de largage.
    Point(Pos),
}

const B_STOCKS: u8 = 0;
const B_PORT: u8 = 1;
const B_CHANTIERS: u8 = 2;
const B_FORMATION: u8 = 3;
const B_UNITE: u8 = 4;
const B_POINT: u8 = 5;

codec_enum!(Bout {
    B_STOCKS => Stocks { garde: Lui, pos: Peut<Position> },
    B_PORT => Port(port: Lui),
    B_CHANTIERS => Chantiers(centre: Position),
    B_FORMATION => Formation(n: Varint),
    B_UNITE => Unite(n: Varint),
    B_POINT => Point(pos: Position),
});

/// Ce que porte un flux.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Porte {
    /// Ces ressources (indices dans celles du catalogue), strictement croissantes ; vide : tout ce qu'il y a au départ.
    Ressources(Vec<u16>),
    /// Ce dont ceux qu'il sert ont besoin.
    Besoins,
    /// Des unités, puis des stocks, mis à terre depuis un navire.
    Debarquement,
    /// Des colons.
    Colons,
}

const P_RESSOURCES: u8 = 0;
const P_BESOINS: u8 = 1;
const P_DEBARQUEMENT: u8 = 2;
const P_COLONS: u8 = 3;

codec_enum!(Porte {
    P_RESSOURCES => Ressources(ressources: Liste<U16, MAX_LOTS>)
        si ressources.windows(2).all(|p: &[u16]| p[0] < p[1]),
    P_BESOINS => Besoins(),
    P_DEBARQUEMENT => Debarquement(),
    P_COLONS => Colons(),
});

/// Un flux : la même chose, du même endroit au même endroit, par des transports de même sorte.
#[derive(Debug, Clone, PartialEq)]
pub struct FluxVu {
    /// La sorte de ces transports.
    pub moyen: Moyen,
    /// Ce qu'ils portent.
    pub porte: Porte,
    /// D'où ; `None` : ils l'ont déjà à bord, ou n'ont pas encore de quoi charger.
    pub de: Option<Bout>,
    /// Vers où ; `None` : ils le gardent à bord.
    pub vers: Option<Bout>,
    /// Ordre permanent : ils recommencent sans fin.
    pub permanent: bool,
    /// Combien ils sont.
    pub transports: u32,
}

codec_struct!(FluxVu {
    moyen: Lui, porte: Lui, de: Peut<Lui>, vers: Peut<Lui>, permanent: Booleen, transports: Varint
} si transports > 0);

/// Les transports du monde.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TransportsVus {
    /// Ceux de chaque type, par sorte puis par type.
    pub parcs: Vec<ParcVu>,
    /// Les plus gros flux, [`MAX_FLUX`] au plus.
    pub flux: Vec<FluxVu>,
    /// Combien d'autres flux n'y sont pas.
    pub autres: u32,
}

codec_struct!(TransportsVus { parcs: Croissants<Lui, MAX_PARCS>, flux: Liste<Lui, MAX_FLUX>, autres: Varint }
    si autres == 0 || flux.len() == MAX_FLUX);
