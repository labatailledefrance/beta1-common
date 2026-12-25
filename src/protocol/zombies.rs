//! Zombies : population de départ, densités, estimes suivies par le client.

#[allow(unused_imports)]
use super::*;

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
    /// Le pays est tombé dans la tile `tile` : ni une zone restée debout (outre-mer), ni une tile tenue au départ.
    /// Il n'y a de zombies, et d'épaves sur les routes ([`crate::epaves`]), que là.
    pub fn tombee(&self, tile: TileId) -> bool {
        let zone = tile.zone();
        zone < 8 && self.zones & (1 << zone) != 0 && self.sans_zombie.binary_search(&tile).is_err()
    }

    /// Zombies au départ de la tile `tile`, qui a `habitants` habitants ; le
    /// serveur et le client font le même calcul.
    pub fn zombies(&self, tile: TileId, habitants: u32) -> u32 {
        if self.tombee(tile) { (habitants as f32 * self.densite).round() as u32 } else { 0 }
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
pub(super) const MODE_CREUX: u8 = 0;

/// Mode plein : les 400 niveaux, un octet chacun.
pub(super) const MODE_PLEIN: u8 = 1;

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

/// Publication de tiles : identifiant hexadécimal, de 1 à 64 caractères.
fn publication_valide(p: &str) -> bool {
    let hex = |c: u8| c.is_ascii_digit() || (b'a'..=b'f').contains(&c);
    !p.is_empty() && p.len() <= 64 && p.bytes().all(hex)
}

codec_struct!(Depart { publication: Chaine, densite: Positif, zones: U8, sans_zombie: Croissants<Tuile, { usize::MAX }> }
    si publication_valide(&publication) && densite.to_bits() != (-0.0f32).to_bits() && zones & !ZONES_VALIDES == 0);

impl Codec for DensiteTile {
    /// Le plus court des deux encodages : plein (les 400 niveaux) ou creux (les cases non
    /// vides, en écart à la précédente).
    fn ecrire(&self, w: &mut Writer) {
        w.tile(self.tile);
        if self.plein() {
            w.u8(MODE_PLEIN);
            for k in 0..CASES_DENSITE * CASES_DENSITE {
                w.u8(self.niveaux.get(k).copied().unwrap_or(0));
            }
            return;
        }
        w.u8(MODE_CREUX);
        let cases: Vec<(usize, u8)> = self.niveaux.iter().copied().enumerate().filter(|(_, v)| *v != 0).collect();
        w.varint(cases.len() as u64);
        // Écart à la case précédente, moins un : une seule écriture possible.
        let mut suivante = 0;
        for (k, v) in cases {
            w.varint((k - suivante) as u64);
            w.u8(v);
            suivante = k + 1;
        }
    }
    fn lire(r: &mut Reader<'_>) -> Result<DensiteTile> {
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
        Ok(d)
    }
}

/// Comptes d'un [`ServerMessage::Comptes`] : la première tile entière ; puis l'écart de colonne,
/// et dans la même colonne l'écart de ligne moins un, sinon la ligne (une seule écriture).
pub(super) struct Comptes;

impl Format<Vec<(TileId, u8)>> for Comptes {
    fn ecrire(w: &mut Writer, tiles: &Vec<(TileId, u8)>) {
        w.varint(tiles.len() as u64);
        let mut prec: Option<TileId> = None;
        for &(t, v) in tiles {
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
    fn lire(r: &mut Reader<'_>) -> Result<Vec<(TileId, u8)>> {
        // Une entrée tient au moins en trois octets (écart de colonne, de ligne, niveau).
        let n = r.count()?;
        let mut tiles: Vec<(TileId, u8)> = Vec::with_capacity(n / 3);
        for _ in 0..n {
            let t = match tiles.last() {
                None => r.tile()?,
                Some(&(p, _)) => {
                    // Écarts venus du fil : additions vérifiées, jamais de débordement.
                    let dx = i64::try_from(r.varint()?).map_err(|_| Invalid)?;
                    let ix = i64::from(p.ix).checked_add(dx).and_then(|x| i32::try_from(x).ok()).ok_or(Invalid)?;
                    let iy = if dx == 0 {
                        let dy = i64::try_from(r.varint()?).map_err(|_| Invalid)?;
                        let y = i64::from(p.iy).checked_add(dy).and_then(|y| y.checked_add(1));
                        y.and_then(|y| i32::try_from(y).ok()).ok_or(Invalid)?
                    } else {
                        i32::try_from(r.svarint()?).map_err(|_| Invalid)?
                    };
                    TileId { ix, iy }
                }
            };
            tiles.push((t, r.u8()?));
        }
        Ok(tiles)
    }
}

/// Un élément d'une liste à numéros courts ([`Courts`]) : un zombie suivi par le client.
pub(super) trait NumeroCourt: Sized {
    fn n(&self) -> u16;
    fn ecrire_reste(&self, w: &mut Writer);
    fn lire_reste(r: &mut Reader<'_>, n: u16) -> Result<Self>;
}

impl NumeroCourt for u16 {
    fn n(&self) -> u16 {
        *self
    }
    fn ecrire_reste(&self, _: &mut Writer) {}
    fn lire_reste(_: &mut Reader<'_>, n: u16) -> Result<u16> {
        Ok(n)
    }
}

impl NumeroCourt for Pose {
    fn n(&self) -> u16 {
        self.n
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        w.i16(self.d[0]);
        w.i16(self.d[1]);
        w.u8(self.cap);
        w.u8(self.ve);
    }
    fn lire_reste(r: &mut Reader<'_>, n: u16) -> Result<Pose> {
        Ok(Pose { n, d: [r.i16()?, r.i16()?], cap: r.u8()?, ve: r.u8()? })
    }
}

impl NumeroCourt for Correction {
    fn n(&self) -> u16 {
        self.n
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        w.bytes(&[self.d[0] as u8, self.d[1] as u8, self.cap, self.ve]);
    }
    fn lire_reste(r: &mut Reader<'_>, n: u16) -> Result<Correction> {
        let [d0, d1, cap, ve] = r.bytes::<4>()?;
        Ok(Correction { n, d: [d0 as i8, d1 as i8], cap, ve })
    }
}

/// Liste à numéros courts strictement croissants : nombre, puis pour chacun l'écart au
/// numéro qui suit le précédent (une seule écriture possible), puis le reste.
pub(super) struct Courts;

impl<T: NumeroCourt> Format<Vec<T>> for Courts {
    fn ecrire(w: &mut Writer, v: &Vec<T>) {
        w.varint(v.len() as u64);
        let mut suivant = 0u32;
        for e in v {
            w.varint(u64::from(u32::from(e.n()).saturating_sub(suivant)));
            e.ecrire_reste(w);
            suivant = u32::from(e.n()) + 1;
        }
    }
    fn lire(r: &mut Reader<'_>) -> Result<Vec<T>> {
        let k = r.count()?;
        let mut suivant = 0u64;
        lire_n(r, k, |r| {
            let n = u16::try_from(suivant.checked_add(r.varint()?).ok_or(Invalid)?).map_err(|_| Invalid)?;
            suivant = u64::from(n) + 1;
            T::lire_reste(r, n)
        })
    }
}
