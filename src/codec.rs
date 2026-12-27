//! `Writer` et `Reader` binaires, little-endian, écrits à la main (repris de
//! P-24 à P-26).
//!
//! Le `Reader` lit des octets venus d'Internet : il ne panique jamais. Toute
//! entrée invalide (tronquée, longueur annoncée plus grande que le reste,
//! flottant non fini, varint trop long) rend [`Invalid`].
//!
//! Le format reste écrit à la main (F-01), mais chaque type ne le décrit qu'une fois :
//! [`Codec`] met son écriture et sa lecture côte à côte, et les messages se décrivent
//! champ par champ, chacun avec son [`Format`] (macros `codec_struct!` et `codec_enum!`), d'où
//! sortent l'écriture et la lecture. Comme un schéma protobuf, sans générateur : la
//! liste des champs, dans l'ordre du fil, est la seule description ; le compilateur
//! refuse une liste qui oublie un champ du type.

use crate::geo::{Pos, TileId};

/// Accumule les octets d'un message.
#[derive(Default, Debug)]
pub struct Writer {
    /// Octets écrits.
    pub buf: Vec<u8>,
}

impl Writer {
    /// Octet.
    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }
    /// Entier de 16 bits.
    pub fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    /// Entier signé de 16 bits.
    pub fn i16(&mut self, v: i16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    /// Entier de 32 bits.
    pub fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    /// Entier signé de 32 bits.
    pub fn i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    /// Entier de 64 bits.
    pub fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    /// Entier signé de 64 bits.
    pub fn i64(&mut self, v: i64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    /// Flottant de 32 bits.
    pub fn f32(&mut self, v: f32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    /// Varint (LEB128).
    pub fn varint(&mut self, mut v: u64) {
        while v >= 0x80 {
            self.buf.push(v as u8 | 0x80);
            v >>= 7;
        }
        self.buf.push(v as u8);
    }
    /// Entier signé en varint zigzag (0, -1, 1, -2… → 0, 1, 2, 3…).
    pub fn svarint(&mut self, v: i64) {
        self.varint(((v << 1) ^ (v >> 63)) as u64);
    }
    /// Octets bruts, de longueur fixe connue du `Reader`.
    pub fn bytes(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }
    /// Chaîne UTF-8, précédée de sa longueur.
    pub fn string(&mut self, s: &str) {
        self.varint(s.len() as u64);
        self.buf.extend_from_slice(s.as_bytes());
    }
    /// Tile (i32 × 2).
    pub fn tile(&mut self, t: TileId) {
        self.i32(t.ix);
        self.i32(t.iy);
    }
    /// Position : tile + locale au 1/64 m (i16 × 2).
    pub fn pos(&mut self, p: Pos) {
        let p = arrondie(p);
        self.tile(p.tile);
        for v in p.local {
            self.i16((v * PAR_METRE) as i16);
        }
    }
}

/// Pas de la grille des positions sur le fil, par mètre.
pub const PAR_METRE: f32 = 64.0;

/// `p` telle qu'on la relit une fois écrite par [`Writer::pos`].
pub fn arrondie(p: Pos) -> Pos {
    let p = p.normalized();
    Pos { local: p.local.map(|v| (v * PAR_METRE).round().clamp(-32_000.0, 31_999.0) / PAR_METRE), ..p }
}

/// Entrée invalide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Invalid;

impl std::fmt::Display for Invalid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("message invalide")
    }
}

impl std::error::Error for Invalid {}

/// Résultat d'une lecture.
pub type Result<T> = std::result::Result<T, Invalid>;

/// Lecture bornée d'un message.
#[derive(Debug)]
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    /// `Reader` sur `buf`.
    pub fn new(buf: &'a [u8]) -> Self {
        Reader { buf, pos: 0 }
    }
    /// Octets restants.
    pub fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }
    /// Erreur s'il reste des octets : un message se lit en entier.
    pub fn finish(&self) -> Result<()> {
        if self.remaining() == 0 { Ok(()) } else { Err(Invalid) }
    }
    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        let s = self.buf.get(self.pos..self.pos.checked_add(N).ok_or(Invalid)?).ok_or(Invalid)?;
        self.pos += N;
        s.try_into().map_err(|_| Invalid)
    }
    /// Octet.
    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.take::<1>()?[0])
    }
    /// Entier de 16 bits.
    pub fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take()?))
    }
    /// Entier signé de 16 bits.
    pub fn i16(&mut self) -> Result<i16> {
        Ok(i16::from_le_bytes(self.take()?))
    }
    /// Entier de 32 bits.
    pub fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take()?))
    }
    /// Entier signé de 32 bits.
    pub fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.take()?))
    }
    /// Entier de 64 bits.
    pub fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.take()?))
    }
    /// Entier signé de 64 bits.
    pub fn i64(&mut self) -> Result<i64> {
        Ok(i64::from_le_bytes(self.take()?))
    }
    /// Flottant fini de 32 bits.
    pub fn f32(&mut self) -> Result<f32> {
        let v = f32::from_le_bytes(self.take()?);
        if v.is_finite() { Ok(v) } else { Err(Invalid) }
    }
    /// Varint (LEB128), 10 octets au plus.
    pub fn varint(&mut self) -> Result<u64> {
        let (mut v, mut shift) = (0u64, 0u32);
        loop {
            let b = self.u8()?;
            if shift > 63 || (shift == 63 && b > 1) {
                return Err(Invalid);
            }
            v |= u64::from(b & 0x7F) << shift;
            if b & 0x80 == 0 {
                // Forme minimale seulement : un dernier octet nul ne s'écrit jamais
                // (sinon deux écritures pour une même valeur).
                if b == 0 && shift > 0 {
                    return Err(Invalid);
                }
                return Ok(v);
            }
            shift += 7;
        }
    }
    /// Entier signé en varint zigzag.
    pub fn svarint(&mut self) -> Result<i64> {
        let z = self.varint()?;
        Ok(((z >> 1) as i64) ^ -((z & 1) as i64))
    }
    /// Nombre d'éléments annoncé : jamais plus que d'octets restants, pour
    /// qu'un message court ne fasse pas allouer une grande table.
    pub fn count(&mut self) -> Result<usize> {
        let n = usize::try_from(self.varint()?).map_err(|_| Invalid)?;
        if n > self.remaining() { Err(Invalid) } else { Ok(n) }
    }
    /// Octets bruts de longueur fixe.
    pub fn bytes<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.take()
    }
    /// Les `n` octets suivants, sans copie.
    pub fn slice(&mut self, n: usize) -> Result<&'a [u8]> {
        let s = self.buf.get(self.pos..self.pos.checked_add(n).ok_or(Invalid)?).ok_or(Invalid)?;
        self.pos += n;
        Ok(s)
    }
    /// Tous les octets restants.
    pub fn rest(&mut self) -> &'a [u8] {
        let s = &self.buf[self.pos..];
        self.pos = self.buf.len();
        s
    }
    /// Chaîne UTF-8 valide.
    pub fn string(&mut self) -> Result<String> {
        let n = self.count()?;
        let s = self.buf.get(self.pos..self.pos + n).ok_or(Invalid)?;
        self.pos += n;
        String::from_utf8(s.to_vec()).map_err(|_| Invalid)
    }
    /// Tile.
    pub fn tile(&mut self) -> Result<TileId> {
        Ok(TileId { ix: self.i32()?, iy: self.i32()? })
    }
    /// Position, telle que l'écrit [`Writer::pos`] : une position locale hors de
    /// [-500, 500[ est refusée (elle se réencoderait autrement).
    pub fn pos(&mut self) -> Result<Pos> {
        let tile = self.tile()?;
        let mut local = [0.0; 2];
        for l in &mut local {
            let v = self.i16()?;
            if !(-32_000..=31_999).contains(&v) {
                return Err(Invalid);
            }
            *l = f32::from(v) / PAR_METRE;
        }
        Ok(Pos { tile, local })
    }
}

/// Un type qui a son écriture sur le fil. [`Codec::lire`] relit ce que [`Codec::ecrire`] a
/// écrit, et refuse tout autre octet : ce qu'il accepte se réécrit à l'identique (une seule
/// écriture par valeur, que le fuzzing vérifie).
pub trait Codec: Sized {
    /// Écrit la valeur.
    fn ecrire(&self, w: &mut Writer);
    /// Lit une valeur.
    fn lire(r: &mut Reader<'_>) -> Result<Self>;
}

/// Une façon d'écrire une valeur de type `T` : un même type s'écrit de plusieurs façons (un
/// `u32` en entier fixe ou en varint). Chaque champ d'une description (`codec_struct!`,
/// `codec_enum!`) a la sienne.
pub trait Format<T> {
    /// Écrit `v`.
    fn ecrire(w: &mut Writer, v: &T);
    /// Lit une valeur.
    fn lire(r: &mut Reader<'_>) -> Result<T>;
}

/// Formats des champs : entiers, flottants, positions, chaînes, listes.
pub mod format {
    use std::marker::PhantomData;

    use super::{Codec, Format, Invalid, Reader, Result, Writer};
    use crate::geo::{Pos, TileId};

    macro_rules! fixe {
        ($($(#[$doc:meta])* $f:ident : $t:ty => $w:ident, $r:ident;)*) => {$(
            $(#[$doc])*
            pub struct $f;
            impl Format<$t> for $f {
                fn ecrire(w: &mut Writer, v: &$t) {
                    w.$w(*v);
                }
                fn lire(r: &mut Reader<'_>) -> Result<$t> {
                    r.$r()
                }
            }
        )*};
    }

    fixe! {
        /// Octet.
        U8: u8 => u8, u8;
        /// Entier de 16 bits.
        U16: u16 => u16, u16;
        /// Entier signé de 16 bits.
        I16: i16 => i16, i16;
        /// Entier de 32 bits.
        U32: u32 => u32, u32;
        /// Entier signé de 32 bits.
        I32: i32 => i32, i32;
        /// Entier de 64 bits.
        U64: u64 => u64, u64;
        /// Entier signé de 64 bits.
        I64: i64 => i64, i64;
        /// Flottant fini de 32 bits.
        F32: f32 => f32, f32;
        /// Position : tile et locale au 1/64 m.
        Position: Pos => pos, pos;
        /// Tile.
        Tuile: TileId => tile, tile;
    }

    /// Entier non signé en varint (LEB128) ; refusé s'il ne tient pas dans son type.
    pub struct Varint;
    impl<T: Copy + Into<u64> + TryFrom<u64>> Format<T> for Varint {
        fn ecrire(w: &mut Writer, v: &T) {
            w.varint((*v).into());
        }
        fn lire(r: &mut Reader<'_>) -> Result<T> {
            T::try_from(r.varint()?).map_err(|_| Invalid)
        }
    }

    /// Booléen : un octet, 0 ou 1.
    pub struct Booleen;
    impl Format<bool> for Booleen {
        fn ecrire(w: &mut Writer, v: &bool) {
            w.u8(u8::from(*v));
        }
        fn lire(r: &mut Reader<'_>) -> Result<bool> {
            match r.u8()? {
                0 => Ok(false),
                1 => Ok(true),
                _ => Err(Invalid),
            }
        }
    }

    /// Octet dans [`MIN`, `MAX`].
    pub struct OctetDans<const MIN: u8, const MAX: u8>;
    impl<const MIN: u8, const MAX: u8> Format<u8> for OctetDans<MIN, MAX> {
        fn ecrire(w: &mut Writer, v: &u8) {
            w.u8(*v);
        }
        fn lire(r: &mut Reader<'_>) -> Result<u8> {
            let v = r.u8()?;
            if (MIN..=MAX).contains(&v) { Ok(v) } else { Err(Invalid) }
        }
    }

    /// Octets de longueur fixe.
    pub struct Fixes;
    impl<const N: usize> Format<[u8; N]> for Fixes {
        fn ecrire(w: &mut Writer, v: &[u8; N]) {
            w.bytes(v);
        }
        fn lire(r: &mut Reader<'_>) -> Result<[u8; N]> {
            r.bytes()
        }
    }

    /// Octets, précédés de leur nombre.
    pub struct Octets;
    impl Format<Vec<u8>> for Octets {
        fn ecrire(w: &mut Writer, v: &Vec<u8>) {
            w.varint(v.len() as u64);
            w.bytes(v);
        }
        fn lire(r: &mut Reader<'_>) -> Result<Vec<u8>> {
            let n = r.count()?;
            Ok(r.slice(n)?.to_vec())
        }
    }

    /// Chaîne UTF-8, précédée de sa longueur.
    pub struct Chaine;
    impl Format<String> for Chaine {
        fn ecrire(w: &mut Writer, v: &String) {
            w.string(v);
        }
        fn lire(r: &mut Reader<'_>) -> Result<String> {
            r.string()
        }
    }

    /// Le type a son propre [`Codec`].
    pub struct Lui;
    impl<T: Codec> Format<T> for Lui {
        fn ecrire(w: &mut Writer, v: &T) {
            v.ecrire(w);
        }
        fn lire(r: &mut Reader<'_>) -> Result<T> {
            T::lire(r)
        }
    }

    /// Valeur facultative : un octet, 0 (absente) ou 1, puis la valeur.
    pub struct Peut<F>(PhantomData<F>);
    impl<T, F: Format<T>> Format<Option<T>> for Peut<F> {
        fn ecrire(w: &mut Writer, v: &Option<T>) {
            match v {
                None => w.u8(0),
                Some(x) => {
                    w.u8(1);
                    F::ecrire(w, x);
                }
            }
        }
        fn lire(r: &mut Reader<'_>) -> Result<Option<T>> {
            match r.u8()? {
                0 => Ok(None),
                1 => F::lire(r).map(Some),
                _ => Err(Invalid),
            }
        }
    }

    /// Liste de `MAX` éléments au plus : leur nombre en varint, puis chacun.
    pub struct Liste<F, const MAX: usize>(PhantomData<F>);
    impl<T, F: Format<T>, const MAX: usize> Format<Vec<T>> for Liste<F, MAX> {
        fn ecrire(w: &mut Writer, v: &Vec<T>) {
            w.varint(v.len() as u64);
            for x in v {
                F::ecrire(w, x);
            }
        }
        fn lire(r: &mut Reader<'_>) -> Result<Vec<T>> {
            let n = r.count()?;
            if n > MAX {
                return Err(Invalid);
            }
            lire_n(r, n, F::lire)
        }
    }

    /// `n` éléments lus par `lire`. La place réservée d'avance est bornée : un nombre
    /// annoncé n'alloue jamais plus que quelques kilo-octets avant d'être lu.
    pub(crate) fn lire_n<T>(
        r: &mut Reader<'_>,
        n: usize,
        mut lire: impl FnMut(&mut Reader<'_>) -> Result<T>,
    ) -> Result<Vec<T>> {
        let mut v = Vec::with_capacity(n.min(256));
        for _ in 0..n {
            v.push(lire(r)?);
        }
        Ok(v)
    }

    /// Liste de `MAX` éléments au plus, leur nombre sur un octet.
    pub struct ListeCourte<F, const MAX: usize>(PhantomData<F>);
    impl<T, F: Format<T>, const MAX: usize> Format<Vec<T>> for ListeCourte<F, MAX> {
        fn ecrire(w: &mut Writer, v: &Vec<T>) {
            w.u8(v.len() as u8);
            for x in v {
                F::ecrire(w, x);
            }
        }
        fn lire(r: &mut Reader<'_>) -> Result<Vec<T>> {
            let n = usize::from(r.u8()?);
            if n > MAX {
                return Err(Invalid);
            }
            lire_n(r, n, F::lire)
        }
    }

    /// Comme [`ListeCourte`], mais seuls les `MAX` premiers s'écrivent : une liste plus longue
    /// (votes récents, tirs en cours) est coupée plutôt que refusée à la lecture.
    pub struct Premiers<F, const MAX: usize>(PhantomData<F>);
    impl<T, F: Format<T>, const MAX: usize> Format<Vec<T>> for Premiers<F, MAX> {
        fn ecrire(w: &mut Writer, v: &Vec<T>) {
            w.u8(v.len().min(MAX) as u8);
            for x in v.iter().take(MAX) {
                F::ecrire(w, x);
            }
        }
        fn lire(r: &mut Reader<'_>) -> Result<Vec<T>> {
            ListeCourte::<F, MAX>::lire(r)
        }
    }

    /// Valeurs de même format, à la suite, en nombre fixe.
    pub struct Tableau<F>(PhantomData<F>);
    impl<T: Copy + Default, F: Format<T>, const N: usize> Format<[T; N]> for Tableau<F> {
        fn ecrire(w: &mut Writer, v: &[T; N]) {
            for x in v {
                F::ecrire(w, x);
            }
        }
        fn lire(r: &mut Reader<'_>) -> Result<[T; N]> {
            let mut v = [T::default(); N];
            for x in &mut v {
                *x = F::lire(r)?;
            }
            Ok(v)
        }
    }

    /// Deux valeurs, chacune avec son format, à la suite.
    pub struct Couple<F, G>(PhantomData<(F, G)>);
    impl<A, B, F: Format<A>, G: Format<B>> Format<(A, B)> for Couple<F, G> {
        fn ecrire(w: &mut Writer, v: &(A, B)) {
            F::ecrire(w, &v.0);
            G::ecrire(w, &v.1);
        }
        fn lire(r: &mut Reader<'_>) -> Result<(A, B)> {
            Ok((F::lire(r)?, G::lire(r)?))
        }
    }

    /// Flottant fini, positif ou nul (−0 compris).
    pub struct Positif;
    impl Format<f32> for Positif {
        fn ecrire(w: &mut Writer, v: &f32) {
            w.f32(*v);
        }
        fn lire(r: &mut Reader<'_>) -> Result<f32> {
            let q = r.f32()?;
            if q >= 0.0 { Ok(q) } else { Err(Invalid) }
        }
    }

    /// Quantité d'une ressource : flottant fini, positif ou nul, jamais −0.
    pub struct Quantite;
    impl Format<f32> for Quantite {
        fn ecrire(w: &mut Writer, v: &f32) {
            w.f32(*v);
        }
        fn lire(r: &mut Reader<'_>) -> Result<f32> {
            let q = r.f32()?;
            if q >= 0.0 && q.to_bits() != (-0.0f32).to_bits() { Ok(q) } else { Err(Invalid) }
        }
    }

    /// Un élément d'une liste [`Numerotes`] : son numéro s'écrit en écart au précédent, le
    /// reste à la suite.
    pub trait Numerote: Sized {
        /// Numéro.
        fn numero(&self) -> u32;
        /// Écrit le reste, après le numéro.
        fn ecrire_reste(&self, w: &mut Writer);
        /// Lit le reste de l'élément de numéro `numero`.
        fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<Self>;
    }

    /// Liste à numéros strictement croissants, `MAX` éléments au plus : leur nombre, puis pour
    /// chacun l'écart au numéro qui suit le précédent et le reste (une seule écriture).
    pub struct Numerotes<const MAX: usize>;
    impl<T: Numerote, const MAX: usize> Format<Vec<T>> for Numerotes<MAX> {
        fn ecrire(w: &mut Writer, v: &Vec<T>) {
            w.varint(v.len() as u64);
            let mut suivant = 0u64;
            for x in v {
                w.varint(u64::from(x.numero()).saturating_sub(suivant));
                suivant = u64::from(x.numero()) + 1;
                x.ecrire_reste(w);
            }
        }
        fn lire(r: &mut Reader<'_>) -> Result<Vec<T>> {
            let n = r.count()?;
            if n > MAX {
                return Err(Invalid);
            }
            let mut suivant = 0u64;
            lire_n(r, n, |r| {
                let numero = u32::try_from(suivant.checked_add(r.varint()?).ok_or(Invalid)?).map_err(|_| Invalid)?;
                suivant = u64::from(numero) + 1;
                T::lire_reste(r, numero)
            })
        }
    }

    /// Ce qui ordonne les éléments d'une liste [`Croissants`].
    pub trait Cle {
        /// Clé, strictement croissante dans la liste.
        type Cle: Ord;
        /// Clé de l'élément.
        fn cle(&self) -> Self::Cle;
    }

    impl Cle for TileId {
        type Cle = TileId;
        fn cle(&self) -> TileId {
            *self
        }
    }

    /// Liste de `MAX` éléments au plus, à clés ([`Cle`]) strictement croissantes : leur nombre,
    /// puis chacun.
    pub struct Croissants<F, const MAX: usize>(PhantomData<F>);
    impl<T: Cle, F: Format<T>, const MAX: usize> Format<Vec<T>> for Croissants<F, MAX> {
        fn ecrire(w: &mut Writer, v: &Vec<T>) {
            Liste::<F, MAX>::ecrire(w, v);
        }
        fn lire(r: &mut Reader<'_>) -> Result<Vec<T>> {
            let n = r.count()?;
            if n > MAX {
                return Err(Invalid);
            }
            let mut v: Vec<T> = Vec::with_capacity(n.min(256));
            for _ in 0..n {
                let x = F::lire(r)?;
                if v.last().is_some_and(|p| p.cle() >= x.cle()) {
                    return Err(Invalid);
                }
                v.push(x);
            }
            Ok(v)
        }
    }

    /// Numéros strictement croissants, `MAX` au plus : leur nombre, puis l'écart de chacun au
    /// numéro qui suit le précédent (une seule écriture possible).
    pub struct Suite<const MAX: usize>;
    impl<const MAX: usize> Format<Vec<u32>> for Suite<MAX> {
        fn ecrire(w: &mut Writer, v: &Vec<u32>) {
            w.varint(v.len() as u64);
            let mut suivant = 0u64;
            for &n in v {
                w.varint(u64::from(n).saturating_sub(suivant));
                suivant = u64::from(n) + 1;
            }
        }
        fn lire(r: &mut Reader<'_>) -> Result<Vec<u32>> {
            let k = r.count()?;
            if k > MAX {
                return Err(Invalid);
            }
            let mut v = Vec::with_capacity(k);
            let mut suivant = 0u64;
            for _ in 0..k {
                let n = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                v.push(u32::try_from(n).map_err(|_| Invalid)?);
                suivant = n + 1;
            }
            Ok(v)
        }
    }
}

/// Écriture et lecture d'une structure, depuis la liste de ses champs dans l'ordre du fil,
/// chacun avec son [`Format`] ; `si` : condition sur les champs lus, sinon [`Invalid`].
///
/// ```ignore
/// codec_struct!(ExplosionVue { pos: Position, rayon: U16, incendiaire: Booleen });
/// ```
macro_rules! codec_struct {
    ($t:ident { $($c:ident : $f:ty),* $(,)? } $(si $cond:expr)?) => {
        impl $crate::codec::Codec for $t {
            fn ecrire(&self, w: &mut $crate::codec::Writer) {
                let $t { $($c),* } = self;
                $( <$f as $crate::codec::Format<_>>::ecrire(w, $c); )*
            }
            fn lire(r: &mut $crate::codec::Reader<'_>) -> $crate::codec::Result<Self> {
                $( let $c = <$f as $crate::codec::Format<_>>::lire(r)?; )*
                $(
                    let accepte: bool = $cond;
                    if !accepte { return Err($crate::codec::Invalid); }
                )?
                Ok($t { $($c),* })
            }
        }
    };
}
pub(crate) use codec_struct;

/// Écriture et lecture d'une énumération : un octet de code, puis les champs de la variante,
/// chacun avec son [`Format`] ; `si` : condition sur les champs lus, sinon [`Invalid`].
/// Variantes à champs nommés (`V { a: U8 }`), à un champ (`V(nom: Lui)`) ou sans champ (`V()`).
///
/// ```ignore
/// codec_enum!(ClientMessage {
///     C_HELLO => Hello { fingerprint: Fixes },
///     C_DEMANDER => Demander(d: Lui),
/// });
/// ```
macro_rules! codec_enum {
    ($t:ident { $( $code:expr => $v:ident $corps:tt $(si $cond:expr)? ),* $(,)? }) => {
        impl $crate::codec::Codec for $t {
            fn ecrire(&self, w: &mut $crate::codec::Writer) {
                match self {
                    $( $crate::codec::codec_enum!(@motif $t $v $corps) => {
                        w.u8($code);
                        $crate::codec::codec_enum!(@ecrire w $corps);
                    } )*
                }
            }
            fn lire(r: &mut $crate::codec::Reader<'_>) -> $crate::codec::Result<Self> {
                let code = r.u8()?;
                $( if code == $code {
                    return Ok($crate::codec::codec_enum!(@lire r $t $v $corps $($cond)?));
                } )*
                Err($crate::codec::Invalid)
            }
        }
    };
    (@motif $t:ident $v:ident { $($c:ident : $f:ty),* $(,)? }) => { $t::$v { $($c),* } };
    (@motif $t:ident $v:ident ( $c:ident : $f:ty )) => { $t::$v($c) };
    (@motif $t:ident $v:ident ()) => { $t::$v };
    (@ecrire $w:ident { $($c:ident : $f:ty),* $(,)? }) => { $( <$f as $crate::codec::Format<_>>::ecrire($w, $c); )* };
    (@ecrire $w:ident ( $c:ident : $f:ty )) => { <$f as $crate::codec::Format<_>>::ecrire($w, $c); };
    (@ecrire $w:ident ()) => {};
    (@lire $r:ident $t:ident $v:ident { $($c:ident : $f:ty),* $(,)? } $($cond:expr)?) => {{
        $( let $c = <$f as $crate::codec::Format<_>>::lire($r)?; )*
        $( if !($cond) { return Err($crate::codec::Invalid); } )?
        $t::$v { $($c),* }
    }};
    (@lire $r:ident $t:ident $v:ident ( $c:ident : $f:ty ) $($cond:expr)?) => {{
        let $c = <$f as $crate::codec::Format<_>>::lire($r)?;
        $( if !($cond) { return Err($crate::codec::Invalid); } )?
        $t::$v($c)
    }};
    (@lire $r:ident $t:ident $v:ident ()) => { $t::$v };
}
pub(crate) use codec_enum;
