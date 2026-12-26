//! Surcharges des bâtiments (B-02, F-03, G-06) : ce qu'un mod ou un scénario change à ceux de la BD
//! TOPO. Il en **supprime**, en **ajoute** et en **endommage** ; la chaîne de données, qui ignore les
//! mods, garde les siens. [`crate::surcharges`] les applique à une tile, au serveur et au client.

#[allow(unused_imports)]
use super::*;
use crate::codec::format::lire_n;
use crate::geo::TILE_SIZE;
use crate::geodesie::{self, Geo};
use crate::tile::QUANT;
use crate::tile::codes::{BUILDING_NATURES, UNKNOWN, USAGES};

/// Sommets au plus du contour d'un bâtiment ajouté.
pub const MAX_SOMMETS: usize = 64;
/// Un bâtiment ajouté tient dans la tile de son centre et ses voisines : un sommet est au plus à cette
/// distance (m) de l'un et l'autre axe du centre de la tile.
pub const PORTEE_CONTOUR: f64 = TILE_SIZE as f64;

/// Étendue au plus (m) d'un bâtiment ajouté, sur chaque axe.
pub const MAX_ETENDUE: f64 = 400.0;
/// Bâtiments ajoutés au plus par un objet ou un scénario.
pub const MAX_AJOUTS: usize = 1024;

/// Un bâtiment de la BD TOPO, et la tile qui le range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BatimentDesigne {
    /// Sa tile.
    pub tile: TileId,
    /// Les chiffres de son identifiant (`cleabs`).
    pub batiment: u64,
}

/// Un bâtiment que la BD TOPO n'a pas.
#[derive(Debug, Clone, PartialEq)]
pub struct BatimentAjoute {
    /// Tile de son centre, qui le range.
    pub tile: TileId,
    /// Contour (1/16 m, repère de la tile), non fermé, sans croisement.
    pub contour: Vec<[i32; 2]>,
    /// Côté de la porte, à son milieu : celui qui part de ce sommet.
    pub porte: u8,
    /// Nature ([`BUILDING_NATURES`]).
    pub nature: u8,
    /// Usage ([`USAGES`]).
    pub usage: u8,
    /// Construction légère : on n'y entre pas.
    pub leger: bool,
    /// Hauteur des murs (dm), au moins 1.
    pub hauteur_dm: u16,
    /// Hauteur du toit (dm) ; 0 : toit plat.
    pub toit_dm: u16,
    /// Étages, au moins 1.
    pub etages: u8,
    /// Logements.
    pub logements: u16,
    /// Barre de vie déjà perdue (sur 255) ; 255 : effondré.
    pub perte: u8,
}

/// Ce qu'un mod ou un scénario change aux bâtiments.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Batiments {
    /// Bâtiments supprimés, triés, sans doublon.
    pub supprimes: Vec<BatimentDesigne>,
    /// Bâtiments ajoutés.
    pub ajoutes: Vec<BatimentAjoute>,
    /// Bâtiments endommagés, triés, sans doublon : barre de vie déjà perdue (sur 255, au moins 1) ; 255 :
    /// effondré.
    pub endommages: Vec<(BatimentDesigne, u8)>,
}

/// Surcharge des bâtiments d'un mod : elle vaut dans tous les scénarios.
#[derive(Debug, Clone, PartialEq)]
pub struct SurchargeBatiments {
    /// Identifiant.
    pub id: String,
    /// Ce qu'elle change.
    pub batiments: Batiments,
}

/// Contour d'un bâtiment posé en `centre` (WGS84), et la tile qui le range. `cap` : en degrés depuis le
/// nord géographique, sens horaire. `points` : en m, [à droite du cap, devant].
///
/// Le serveur s'en sert au chargement, l'éditeur pour montrer le même contour. Arrondi au 1/16 m : le
/// client reçoit ce contour, il ne le recalcule pas.
pub fn contour(centre: Geo, cap: f64, points: &[[f64; 2]]) -> Option<(TileId, Vec<[i32; 2]>)> {
    let zone = geodesie::zone_de(centre)?;
    let pos = geodesie::dans_zone(zone, centre)?;
    let ([est, nord], echelle) = geodesie::nord(zone, centre)?;
    let (s, c) = cap.to_radians().sin_cos();
    // Le cap et sa droite, dans la grille de la zone.
    let devant = [est * c + nord * s, nord * c - est * s];
    let droite = [devant[1], -devant[0]];
    let sommet = |p: &[f64; 2]| {
        let m = |k: usize| f64::from(pos.local[k]) + echelle * (p[0] * droite[k] + p[1] * devant[k]);
        [(m(0) * QUANT).round() as i32, (m(1) * QUANT).round() as i32]
    };
    Some((pos.tile, points.iter().map(sommet).collect()))
}

/// Sommets d'un bâtiment rectangulaire, en m depuis son centre, [à droite du cap, devant] : `longueur` dans le sens du
/// cap ; le premier côté est la façade, puis viennent la gauche, l'arrière et la droite.
pub fn rectangle(longueur: f64, largeur: f64) -> [[f64; 2]; 4] {
    let (l, t) = (longueur / 2.0, largeur / 2.0);
    [[t, l], [-t, l], [-t, -l], [t, -l]]
}

/// Un contour qui délimite bien une emprise : de 3 à [`MAX_SOMMETS`] sommets, dans [`PORTEE_CONTOUR`] et
/// [`MAX_ETENDUE`], sans côté nul ni croisement.
pub fn contour_valide(c: &[[i32; 2]]) -> bool {
    let (n, portee) = (c.len(), (PORTEE_CONTOUR * QUANT) as i32);
    if !(3..=MAX_SOMMETS).contains(&n) || c.iter().flatten().any(|v| v.abs() > portee) {
        return false;
    }
    let etendue = |k: usize| c.iter().map(|p| p[k]).max().zip(c.iter().map(|p| p[k]).min()).map_or(0, |(a, b)| a - b);
    if (0..2).any(|k| f64::from(etendue(k)) > MAX_ETENDUE * QUANT) {
        return false;
    }
    let cote = |k: usize| [c[k].map(i64::from), c[(k + 1) % n].map(i64::from)];
    (0..n).all(|k| {
        let [a, b] = cote(k);
        // Le sommet suivant ne revient pas sur ce côté ; les côtés qui ne le touchent pas ne le croisent pas.
        let suivant = c[(k + 2) % n].map(i64::from);
        let replie = tourne(a, b, suivant) == 0 && (0..2).map(|i| (a[i] - b[i]) * (suivant[i] - b[i])).sum::<i64>() > 0;
        a != b && !replie && !(k + 2..n).filter(|&j| (j + 1) % n != k).any(|j| se_coupent([a, b], cote(j)))
    })
}

/// De quel côté de `a`-`b` est `p` : signe de l'aire du triangle.
fn tourne(a: [i64; 2], b: [i64; 2], p: [i64; 2]) -> i64 {
    ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])).signum()
}

/// Ces deux segments ont un point commun.
fn se_coupent([a, b]: [[i64; 2]; 2], [c, d]: [[i64; 2]; 2]) -> bool {
    let dessus = |[a, b]: [[i64; 2]; 2], p: [i64; 2]| {
        tourne(a, b, p) == 0 && (0..2).all(|k| (a[k].min(b[k])..=a[k].max(b[k])).contains(&p[k]))
    };
    let croisent = tourne(a, b, c) * tourne(a, b, d) < 0 && tourne(c, d, a) * tourne(c, d, b) < 0;
    croisent || dessus([a, b], c) || dessus([a, b], d) || dessus([c, d], a) || dessus([c, d], b)
}

impl BatimentAjoute {
    fn ecrire(&self, w: &mut Writer) {
        w.tile(self.tile);
        w.u8(self.contour.len() as u8);
        for [x, y] in &self.contour {
            w.svarint(i64::from(*x));
            w.svarint(i64::from(*y));
        }
        for v in [self.porte, self.nature, self.usage, u8::from(self.leger)] {
            w.u8(v);
        }
        w.u16(self.hauteur_dm);
        w.u16(self.toit_dm);
        w.u8(self.etages);
        w.u16(self.logements);
        w.u8(self.perte);
    }

    fn lire(r: &mut Reader<'_>) -> Result<BatimentAjoute> {
        let tile = r.tile()?;
        let n = usize::from(r.u8()?);
        let coordonnee = |r: &mut Reader<'_>| i32::try_from(r.svarint()?).map_err(|_| Invalid);
        let contour = lire_n(r, n, |r| Ok([coordonnee(r)?, coordonnee(r)?]))?;
        let [porte, nature, usage, leger] = r.bytes::<4>()?;
        let b = BatimentAjoute {
            tile,
            contour,
            porte,
            nature,
            usage,
            leger: leger == 1,
            hauteur_dm: r.u16()?,
            toit_dm: r.u16()?,
            etages: r.u8()?,
            logements: r.u16()?,
            perte: r.u8()?,
        };
        (b.valide() && leger <= 1).then_some(b).ok_or(Invalid)
    }

    /// Tout y est dans ses bornes.
    pub fn valide(&self) -> bool {
        contour_valide(&self.contour)
            && usize::from(self.porte) < self.contour.len()
            && usize::from(self.nature) < BUILDING_NATURES.len()
            && (usize::from(self.usage) < USAGES.len() || self.usage == UNKNOWN)
            && self.hauteur_dm > 0
            && self.etages > 0
    }
}

impl BatimentDesigne {
    fn ecrire(&self, w: &mut Writer) {
        w.tile(self.tile);
        w.varint(self.batiment);
    }

    fn lire(r: &mut Reader<'_>) -> Result<BatimentDesigne> {
        Ok(BatimentDesigne { tile: r.tile()?, batiment: r.varint()? })
    }
}

impl Batiments {
    /// Rien n'est changé.
    pub fn est_vide(&self) -> bool {
        self.supprimes.is_empty() && self.ajoutes.is_empty() && self.endommages.is_empty()
    }

    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.varint(self.supprimes.len() as u64);
        self.supprimes.iter().for_each(|b| b.ecrire(w));
        w.varint(self.ajoutes.len() as u64);
        self.ajoutes.iter().for_each(|b| b.ecrire(w));
        w.varint(self.endommages.len() as u64);
        for (b, perte) in &self.endommages {
            b.ecrire(w);
            w.u8(*perte);
        }
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<Batiments> {
        let n = r.count()?;
        let supprimes = lire_n(r, n, BatimentDesigne::lire)?;
        let n = r.count()?;
        if n > MAX_AJOUTS {
            return Err(Invalid);
        }
        let ajoutes = lire_n(r, n, BatimentAjoute::lire)?;
        let n = r.count()?;
        let endommages = lire_n(r, n, |r| Ok((BatimentDesigne::lire(r)?, r.u8()?)))?;
        let tries = supprimes.is_sorted_by(|a, b| a < b) && endommages.is_sorted_by(|a, b| a.0 < b.0);
        if !tries || endommages.iter().any(|(_, perte)| *perte == 0) {
            return Err(Invalid);
        }
        Ok(Batiments { supprimes, ajoutes, endommages })
    }
}

impl SurchargeBatiments {
    /// Lit l'objet d'identifiant `id`, après son identifiant.
    pub(super) fn lire(r: &mut Reader<'_>, _: &[SurchargeBatiments], id: String) -> Result<SurchargeBatiments> {
        Ok(SurchargeBatiments { id, batiments: Batiments::lire(r)? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contours_valides() {
        let carre = [[0, 0], [160, 0], [160, 160], [0, 160]];
        assert!(contour_valide(&carre));
        let en_l = [[0, 0], [160, 0], [160, 80], [80, 80], [80, 160], [0, 160]];
        assert!(contour_valide(&en_l));
        // Un point au milieu d'un côté ne gêne pas.
        assert!(contour_valide(&[[0, 0], [80, 0], [160, 0], [160, 160]]));
        // Deux sommets, un côté nul, un nœud papillon, un aller-retour, un sommet sur un autre côté, trop loin.
        assert!(!contour_valide(&carre[..2]));
        assert!(!contour_valide(&[[0, 0], [160, 0], [160, 0], [0, 160]]));
        assert!(!contour_valide(&[[0, 0], [160, 160], [160, 0], [0, 160]]));
        assert!(!contour_valide(&[[0, 0], [160, 0], [80, 0], [0, 160]]));
        assert!(!contour_valide(&[[0, 0], [160, 0], [160, 160], [80, 0], [0, 160]]));
        assert!(!contour_valide(&[[15_000, 0], [16_001, 0], [15_160, 160]]));
        assert!(!contour_valide(&[[-3_201, 0], [3_200, 0], [160, 160]]));
        assert!(!contour_valide(&vec![[0, 0]; MAX_SOMMETS + 1]));
    }

    #[test]
    fn contour_depuis_le_nord() {
        // Ouessant : le nord de la grille du Lambert-93 est à plus de 5° de celui de la Terre.
        let g = Geo { lat: 48.4632, lon: -5.0844 };
        let points = [[-5.0, -10.0], [5.0, -10.0], [5.0, 10.0], [-5.0, 10.0]];
        let (tile, au_nord) = contour(g, 0.0, &points).unwrap();
        let pos = geodesie::dans_zone(0, g).unwrap();
        assert_eq!(tile, pos.tile);
        let (nord, _) = geodesie::nord(0, g).unwrap();
        // Le côté droit (du 2e au 3e sommet) suit le nord géographique, sur 20 m.
        let cote = [0, 1].map(|k| f64::from(au_nord[2][k] - au_nord[1][k]) / QUANT);
        assert!((cote[0] - 20.0 * nord[0]).abs() < 0.2 && (cote[1] - 20.0 * nord[1]).abs() < 0.2, "{cote:?}");
        assert!(cote[0].abs() > 1.0, "convergence des méridiens : {cote:?}");
        // Cap à l'est : devant est à l'est, la droite au sud.
        let (_, a_l_est) = contour(g, 90.0, &[[0.0, 0.0], [0.0, 20.0], [10.0, 0.0]]).unwrap();
        assert!(a_l_est[1][0] - a_l_est[0][0] > 300 && a_l_est[2][1] - a_l_est[0][1] < -150, "{a_l_est:?}");
        // Le centre est au milieu.
        let milieu = [0, 1].map(|k| au_nord.iter().map(|p| f64::from(p[k])).sum::<f64>() / 4.0 / QUANT);
        assert!((0..2).all(|k| (milieu[k] - f64::from(pos.local[k])).abs() < 0.1));
        // Au milieu de l'Atlantique : aucun territoire.
        assert!(contour(Geo { lat: 30.0, lon: -35.0 }, 0.0, &points).is_none());
        // Un contour reste près de sa tile.
        assert!(au_nord.iter().flatten().all(|v| f64::from(v.abs()) < f64::from(TILE_SIZE) * QUANT));
    }
}
