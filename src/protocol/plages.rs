//! Ensembles d'entiers en plages consécutives : cases d'une tile, membres d'une formation.

#[allow(unused_imports)]
use super::*;

/// Ensemble d'entiers (cases d'une tile, numéros d'unités), en plages d'entiers consécutifs
/// [début, fin[ : croissantes, disjointes et jamais contiguës (deux plages qui se touchent
/// n'en font qu'une) ; des cases, dans [0, [`CASES_TILE`]]. Un front de feu ou une zone
/// brûlée tient en quelques plages par ligne de la tile ; les membres d'une formation, créés
/// à la suite, en une seule.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plages(pub Vec<(u32, u32)>);

impl Plages {
    /// Plages de cases données dans l'ordre croissant (doublons ignorés).
    pub fn depuis(cases: impl IntoIterator<Item = u32>) -> Plages {
        let mut v: Vec<(u32, u32)> = Vec::new();
        for c in cases {
            match v.last_mut() {
                Some((_, fin)) if c < *fin => {}
                Some((_, fin)) if c == *fin => *fin = c + 1,
                _ => v.push((c, c + 1)),
            }
        }
        Plages(v)
    }
    /// Nombre de cases.
    pub fn len(&self) -> u32 {
        self.0.iter().map(|(a, b)| b - a).sum()
    }
    /// Aucune case.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// La case `k` en fait partie.
    pub fn contient(&self, k: u32) -> bool {
        let i = self.0.partition_point(|&(_, fin)| fin <= k);
        self.0.get(i).is_some_and(|&(debut, _)| debut <= k)
    }
    /// Cases, dans l'ordre.
    pub fn cases(&self) -> impl Iterator<Item = u32> + '_ {
        self.0.iter().flat_map(|&(a, b)| a..b)
    }
    /// Taille encodée (octets).
    pub fn taille(&self) -> usize {
        let mut fin = 0;
        let mut n = varint_len(self.0.len() as u64);
        for (k, &(a, b)) in self.0.iter().enumerate() {
            n += varint_len(u64::from(if k == 0 { a } else { a - fin - 1 })) + varint_len(u64::from(b - a - 1));
            fin = b;
        }
        n
    }
}

/// Plages de cases d'une tile : nombre, puis pour chacune l'écart à la fin de la précédente
/// (moins un, sauf pour la première : son début) et sa longueur moins un. Une seule écriture
/// possible. Strict : plages non vides, disjointes, jamais contiguës, dans la tile.
pub(super) struct PlagesCases;

/// Plages de numéros d'unités (membres d'une formation) : même écriture que
/// [`PlagesCases`], [`MAX_PLAGES_MEMBRES`] plages au plus, dans les `u32`.
pub(super) struct PlagesNumeros;

/// Les mêmes, pour un groupement : [`MAX_UNITES_GROUPEMENT`] plages au plus.
pub(super) struct PlagesGroupement;

fn ecrire_plages(w: &mut Writer, p: &Plages) {
    w.varint(p.0.len() as u64);
    let mut fin = 0;
    for (k, &(a, b)) in p.0.iter().enumerate() {
        w.varint(u64::from(if k == 0 { a } else { a - fin - 1 }));
        w.varint(u64::from(b - a - 1));
        fin = b;
    }
}

/// `max` plages au plus, finissant à `borne` au plus.
fn lire_plages(r: &mut Reader<'_>, max: u64, borne: u64) -> Result<Plages> {
    let n = r.count()?;
    if n as u64 > max {
        return Err(Invalid);
    }
    let mut fin = 0u64;
    let mut v = Vec::with_capacity(n.min(4096));
    for k in 0..n {
        let ecart = r.varint()?;
        let a = if k == 0 { ecart } else { fin.checked_add(ecart).and_then(|x| x.checked_add(1)).ok_or(Invalid)? };
        let b = a.checked_add(r.varint()?).and_then(|x| x.checked_add(1)).ok_or(Invalid)?;
        if b > borne {
            return Err(Invalid);
        }
        v.push((a as u32, b as u32));
        fin = b;
    }
    Ok(Plages(v))
}

impl Format<Plages> for PlagesCases {
    fn ecrire(w: &mut Writer, v: &Plages) {
        ecrire_plages(w, v);
    }
    fn lire(r: &mut Reader<'_>) -> Result<Plages> {
        lire_plages(r, u64::from(CASES_TILE).div_ceil(2), u64::from(CASES_TILE))
    }
}

impl Format<Plages> for PlagesNumeros {
    fn ecrire(w: &mut Writer, v: &Plages) {
        ecrire_plages(w, v);
    }
    fn lire(r: &mut Reader<'_>) -> Result<Plages> {
        lire_plages(r, MAX_PLAGES_MEMBRES as u64, u64::from(u32::MAX))
    }
}

impl Format<Plages> for PlagesGroupement {
    fn ecrire(w: &mut Writer, v: &Plages) {
        ecrire_plages(w, v);
    }
    fn lire(r: &mut Reader<'_>) -> Result<Plages> {
        lire_plages(r, MAX_UNITES_GROUPEMENT as u64, u64::from(u32::MAX))
    }
}
