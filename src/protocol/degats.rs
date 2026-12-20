//! Ce que le souffle des explosions laisse au sol, tel que le client le reçoit, par tile :
//! dégâts et feu des bâtiments (B-02, P-27), cratères et ponts touchés (B-05).

use crate::codec::{Invalid, Reader, Result, Writer};
use crate::geo::TileId;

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
        8 + super::varint_len(self.etats.len() as u64) + 2 * self.etats.len().div_ceil(4)
    }
}

/// Écrit des valeurs de 2 bits, quatre par octet.
pub(super) fn ecrire_2bits(w: &mut Writer, v: &[u8]) {
    for q in v.chunks(4) {
        w.u8(q.iter().enumerate().fold(0u8, |o, (k, e)| o | ((e & 3) << (2 * k))));
    }
}

/// Lit `k` valeurs de 2 bits ; strict : les bits au-delà de la dernière sont nuls.
pub(super) fn lire_2bits(r: &mut Reader, k: usize) -> Result<Vec<u8>> {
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

/// Portée des coupures envoyées autour de la vue du client (m).
pub const RAYON_COUPURES: f32 = 6_000.0;
/// Tiles au plus dans un [`super::ServerMessage::Coupures`].
pub const MAX_TILES_COUPURES: usize = 128;
/// Octets visés par message [`super::ServerMessage::Coupures`].
pub const BUDGET_COUPURES: usize = 16_000;
/// Cratères au plus d'une tile dans un [`CoupuresTile`].
pub const MAX_CRATERES_TILE: usize = 16_384;
/// Ponts au plus d'une tile dans un [`CoupuresTile`].
pub const MAX_PONTS_TILE: usize = 1_024;

/// Un cratère vu par le client (B-05), dans la tile de son centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CratereVue {
    /// Centre, en position locale de la tile.
    pub local: [f32; 2],
    /// Rayon (m), dans ]0, 500].
    pub rayon: f32,
    /// Il coupe une route (à des véhicules à roues au moins).
    pub coupe: bool,
}

/// Pont endommagé : sa charge limite est réduite de moitié.
pub const PONT_ENDOMMAGE: u8 = 1;
/// Pont détruit : plus personne n'y passe.
pub const PONT_DETRUIT: u8 = 2;

/// Un pont (une traversée) touché par le souffle, vu par le client, dans la tile de son milieu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PontVue {
    /// Milieu, en position locale de la tile.
    pub local: [f32; 2],
    /// État : [`PONT_ENDOMMAGE`] ou [`PONT_DETRUIT`] ; un pont seulement entamé n'est pas envoyé.
    pub etat: u8,
}

/// Cratères et ponts touchés d'une tile (B-05) ; deux listes vides : il n'y en a plus.
#[derive(Debug, Clone, PartialEq)]
pub struct CoupuresTile {
    /// Tile.
    pub tile: TileId,
    /// Cratères.
    pub crateres: Vec<CratereVue>,
    /// Ponts touchés.
    pub ponts: Vec<PontVue>,
}

impl CoupuresTile {
    /// Taille encodée (octets), au plus.
    pub fn taille(&self) -> usize {
        8 + 6 + self.crateres.len() * 13 + self.ponts.len() * 9
    }
}

/// Écrit les dégâts de `tiles`.
pub(super) fn ecrire_degats(w: &mut Writer, tiles: &[DegatsTile]) {
    w.varint(tiles.len() as u64);
    for t in tiles {
        w.tile(t.tile);
        w.varint(t.etats.len() as u64);
        ecrire_2bits(w, &t.etats);
        // Même longueur : le feu complété d'intacts, ou coupé.
        let mut f = t.feux.clone();
        f.resize(t.etats.len(), 0);
        ecrire_2bits(w, &f);
    }
}

/// Lit les dégâts d'un message : de 1 à [`MAX_TILES_DEGATS`] tiles, croissantes.
pub(super) fn lire_degats(r: &mut Reader) -> Result<Vec<DegatsTile>> {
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
        let etats = lire_2bits(r, k)?;
        let feux = lire_2bits(r, k)?;
        // Strict : un feu vaut au plus « brûlé ».
        if feux.iter().any(|&f| f > BATIMENT_BRULE) {
            return Err(Invalid);
        }
        tiles.push(DegatsTile { tile, etats, feux });
    }
    Ok(tiles)
}

/// Écrit les coupures de `tiles`.
pub(super) fn ecrire_coupures(w: &mut Writer, tiles: &[CoupuresTile]) {
    w.varint(tiles.len() as u64);
    for t in tiles {
        w.tile(t.tile);
        w.varint(t.crateres.len() as u64);
        for c in &t.crateres {
            w.f32(c.local[0]);
            w.f32(c.local[1]);
            w.f32(c.rayon);
            w.u8(u8::from(c.coupe));
        }
        w.varint(t.ponts.len() as u64);
        for p in &t.ponts {
            w.f32(p.local[0]);
            w.f32(p.local[1]);
            w.u8(p.etat);
        }
    }
}

/// Position locale d'une tile : finie, dans la tile (à la marge près d'un arrondi).
fn local(r: &mut Reader) -> Result<[f32; 2]> {
    let p = [r.f32()?, r.f32()?];
    if p.iter().all(|v| v.is_finite() && v.abs() <= 501.0) { Ok(p) } else { Err(Invalid) }
}

/// Lit les coupures d'un message : de 1 à [`MAX_TILES_COUPURES`] tiles, croissantes.
pub(super) fn lire_coupures(r: &mut Reader) -> Result<Vec<CoupuresTile>> {
    let n = r.count()?;
    if n == 0 || n > MAX_TILES_COUPURES {
        return Err(Invalid);
    }
    let mut tiles: Vec<CoupuresTile> = Vec::with_capacity(n);
    for _ in 0..n {
        let tile = r.tile()?;
        if tiles.last().is_some_and(|t| t.tile >= tile) {
            return Err(Invalid);
        }
        let k = r.count()?;
        if k > MAX_CRATERES_TILE {
            return Err(Invalid);
        }
        let mut crateres = Vec::with_capacity(k);
        for _ in 0..k {
            let (local, rayon) = (local(r)?, r.f32()?);
            let coupe = match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err(Invalid),
            };
            if !(rayon > 0.0 && rayon <= 500.0) {
                return Err(Invalid);
            }
            crateres.push(CratereVue { local, rayon, coupe });
        }
        let k = r.count()?;
        if k > MAX_PONTS_TILE {
            return Err(Invalid);
        }
        let mut ponts = Vec::with_capacity(k);
        for _ in 0..k {
            let (local, etat) = (local(r)?, r.u8()?);
            if !matches!(etat, PONT_ENDOMMAGE | PONT_DETRUIT) {
                return Err(Invalid);
            }
            ponts.push(PontVue { local, etat });
        }
        tiles.push(CoupuresTile { tile, crateres, ponts });
    }
    Ok(tiles)
}
