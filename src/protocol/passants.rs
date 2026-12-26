//! Colons dans les rues (A-14, A-15) : ceux qui marchent dehors, près de la vue, dans les tiles sûres.
//!
//! Le serveur envoie le **trajet** d'un colon, une fois : d'où il part, quand, et par où ; il marche à l'allure du
//! catalogue ([`ReglesColons::marche`](crate::catalogue::ReglesColons)), et le client l'anime tout seul, comme une
//! vidéo qu'on lance au lieu d'une image par dixième de seconde. Ces trajets n'ont aucun effet dans la partie.

#[allow(unused_imports)]
use super::*;

/// Portée des passants envoyés autour de la vue du client (m).
pub const RAYON_PASSANTS: f32 = 1_500.0;
/// Octets visés par message [`ServerMessage::Passants`].
pub const BUDGET_PASSANTS: usize = 16_000;
/// Tiles au plus dans un [`ServerMessage::Passants`].
pub const MAX_TILES_PASSANTS: usize = 32;
/// Passants au plus d'une tile.
pub const MAX_PASSANTS_TILE: usize = 512;
/// Points au plus d'un trajet.
pub const MAX_POINTS_TRAJET: usize = 128;
/// Écart au plus entre deux points d'un trajet sur chaque axe (dm) : 5 km.
const MAX_ECART_TRAJET: u64 = 50_000;

/// Où va un passant, ou d'où il revient.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Sortie {
    /// À son travail.
    Travail = 0,
    /// À la mairie, chercher ses provisions.
    Mairie = 1,
    /// Chez un voisin.
    Voisin = 2,
}

impl Codec for Sortie {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }
    fn lire(r: &mut Reader<'_>) -> Result<Sortie> {
        [Sortie::Travail, Sortie::Mairie, Sortie::Voisin].get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}

/// Par où l'on passe, au décimètre : du départ à l'arrivée, de 2 à [`MAX_POINTS_TRAJET`] points.
#[derive(Debug, Clone, PartialEq)]
pub struct Trajet(Vec<Pos>);

impl Trajet {
    /// Trajet par ces points ; `None` : il n'en a pas assez, en a trop, ou deux qui se suivent sont trop loin.
    pub fn new(points: impl IntoIterator<Item = Pos>) -> Option<Trajet> {
        let v: Vec<Pos> = points.into_iter().map(au_decimetre).collect();
        let proches = |p: &[Pos]| {
            let (a, b) = (decimetres(p[0]), decimetres(p[1]));
            a[0].abs_diff(b[0]) <= MAX_ECART_TRAJET && a[1].abs_diff(b[1]) <= MAX_ECART_TRAJET
        };
        ((2..=MAX_POINTS_TRAJET).contains(&v.len()) && v.windows(2).all(proches)).then_some(Trajet(v))
    }

    /// Les points, du départ à l'arrivée.
    pub fn points(&self) -> &[Pos] {
        &self.0
    }

    /// Le même, dans l'autre sens.
    pub fn retour(&self) -> Trajet {
        Trajet(self.0.iter().rev().copied().collect())
    }

    /// Sa longueur (m).
    pub fn longueur(&self) -> f32 {
        self.0.windows(2).map(|p| p[0].distance(p[1])).sum()
    }

    /// À `parcouru` m du départ : où l'on est, et vers où l'on va (est, nord) ; `None` : arrivé.
    pub fn a(&self, parcouru: f32) -> Option<(Pos, [f32; 2])> {
        let mut reste = parcouru.max(0.0);
        for p in self.0.windows(2) {
            let (v, d) = (p[0].vector_to(p[1]), p[0].distance(p[1]));
            if reste < d {
                let t = reste / d;
                return Some((p[0].offset([v[0] * t, v[1] * t]), [v[0] / d, v[1] / d]));
            }
            reste -= d;
        }
        None
    }
}

impl Codec for Trajet {
    fn ecrire(&self, w: &mut Writer) {
        w.varint(self.0.len() as u64);
        let mut avant = [0, 0];
        for p in &self.0 {
            let d = decimetres(*p);
            w.svarint(d[0] - avant[0]);
            w.svarint(d[1] - avant[1]);
            avant = d;
        }
    }
    fn lire(r: &mut Reader<'_>) -> Result<Trajet> {
        let n = r.count()?;
        if !(2..=MAX_POINTS_TRAJET).contains(&n) {
            return Err(Invalid);
        }
        let mut avant: Option<[i64; 2]> = None;
        let points = lire_n(r, n, |r| {
            let e = [r.svarint()?, r.svarint()?];
            let d = match avant {
                None => e,
                Some(_) if e.iter().any(|x| x.unsigned_abs() > MAX_ECART_TRAJET) => return Err(Invalid),
                Some(a) => [a[0] + e[0], a[1] + e[1]],
            };
            avant = Some(d);
            depuis_decimetres(d).ok_or(Invalid)
        })?;
        Ok(Trajet(points))
    }
}

/// Un colon dehors.
#[derive(Debug, Clone, PartialEq)]
pub struct Passant {
    /// Son numéro : il en tire son nom ([`crate::affichage::civils::Civils::identite`]).
    pub numero: u32,
    /// Où il va.
    pub sortie: Sortie,
    /// Il en revient.
    pub retour: bool,
    /// Son métier (indice dans ceux du catalogue), s'il en a un.
    pub metier: Option<u16>,
    /// Tick où il part.
    pub depart: u64,
    /// Par où il passe.
    pub trajet: Trajet,
}

codec_struct!(Passant { numero: Varint, sortie: Lui, retour: Booleen, metier: Peut<U16>, depart: Varint, trajet: Lui });

/// Colons dehors qui vivent dans une tile ; liste vide : il n'y en a plus.
#[derive(Debug, Clone, PartialEq)]
pub struct PassantsTile {
    /// Tile de leurs logements.
    pub tile: TileId,
    /// Qui, [`MAX_PASSANTS_TILE`] au plus.
    pub passants: Vec<Passant>,
}

codec_struct!(PassantsTile { tile: Tuile, passants: Liste<Lui, MAX_PASSANTS_TILE> });

impl PassantsTile {
    /// Taille encodée (octets), à peu près : six octets par point, une trentaine par trajet.
    pub fn taille(&self) -> usize {
        10 + self.passants.iter().map(|p| 30 + 6 * p.trajet.0.len()).sum::<usize>()
    }
}

impl Cle for PassantsTile {
    type Cle = TileId;
    fn cle(&self) -> TileId {
        self.tile
    }
}
