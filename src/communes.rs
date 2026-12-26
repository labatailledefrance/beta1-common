//! Communes (`communes.bin`), produites par `beta1-datachain`, lues par le serveur
//! (mairie = dépôt de la commune, électricité, eau, adjacence) et le client (couches
//! de la carte) : LOCATIONS, mairies, centrales et eau potable.
//!
//! Corps :
//! - centrales : nombre (varint), puis par centrale : catégorie (u8, indice de
//!   [`lieux::CATEGORIES`] : `cnpe` ou `barrages`), position ([`Writer::pos`]), nom ;
//! - usines d'eau potable : nombre, puis par usine : position, nom ;
//! - communes, codes ([`commune_code`](crate::tile::codes::commune_code)) strictement
//!   croissants : nombre, puis par commune : code (varint), nom (chaîne, version 2),
//!   mairie (u8 0 ou 1, puis
//!   la position si 1 ; absente : le serveur prend le plus grand bâtiment), centrale
//!   (varint, indice + 1 ; 0 : aucune, électricité d'office), usine d'eau (idem),
//!   voisines (varint n, puis le premier code, puis les écarts `code − précédent − 1`).
//!
//! Voisines strictement croissantes, connues, symétriques, jamais la commune
//! elle-même. Tout est vérifié à la lecture : une seule écriture. Enveloppe :
//! [`crate::fichier`], signature `B1CM`.

use crate::codec::{Invalid, Reader, Result, Writer};
use crate::fichier;
use crate::geo::Pos;
use crate::lieux::{CATEGORIES, MAX_NOM};

/// Signature du fichier.
pub const MAGIC: &[u8; 4] = b"B1CM";
/// Version du format.
pub const VERSION: u8 = 2;
/// Communes au plus (environ 35 000, arrondissements compris) : borne contre un fichier hostile.
pub const MAX_COMMUNES: usize = 40_000;
/// Centrales au plus.
pub const MAX_CENTRALES: usize = 1024;
/// Usines d'eau potable au plus.
pub const MAX_USINES: usize = 1 << 16;
/// Voisines d'une commune au plus.
pub const MAX_VOISINES: usize = 255;

/// Catégories de lieux d'une centrale, indices dans [`CATEGORIES`].
pub(crate) fn categorie_de_centrale(c: u8) -> bool {
    matches!(CATEGORIES.get(usize::from(c)), Some(&"cnpe" | &"barrages"))
}

/// Centrale électrique du jeu (CNPE ou barrage).
#[derive(Clone, Debug, PartialEq)]
pub struct Centrale {
    /// Indice dans [`CATEGORIES`] : `cnpe` ou `barrages`.
    pub categorie: u8,
    /// Position.
    pub pos: Pos,
    /// Nom.
    pub nom: String,
}

/// Usine de production d'eau potable.
#[derive(Clone, Debug, PartialEq)]
pub struct Usine {
    /// Position.
    pub pos: Pos,
    /// Nom.
    pub nom: String,
}

/// Une commune.
#[derive(Clone, Debug, PartialEq)]
pub struct Commune {
    /// Code numérique ([`commune_code`](crate::tile::codes::commune_code)).
    pub code: u32,
    /// Nom (référence nationale de l'IGN), [`MAX_NOM`] octets au plus.
    pub nom: String,
    /// Mairie (centre de la zone « Mairie » des tiles), si les données en ont une.
    pub mairie: Option<Pos>,
    /// Centrale qui l'alimente (indice dans les centrales) ; aucune : électricité d'office.
    pub centrale: Option<u32>,
    /// Usine d'eau qui l'alimente (indice dans les usines) ; aucune : eau d'office.
    pub usine: Option<u32>,
    /// Codes des communes voisines, strictement croissants.
    pub voisines: Vec<u32>,
}

/// Communes de la publication.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Communes {
    centrales: Vec<Centrale>,
    usines: Vec<Usine>,
    communes: Vec<Commune>,
}

/// Position au 1/64 m : celle qui sera relue.
fn arrondie(p: Pos) -> Result<Pos> {
    let mut w = Writer::default();
    w.pos(p);
    Reader::new(&w.buf).pos()
}

impl Communes {
    /// Trie les communes par code et leurs voisines, arrondit les positions, puis vérifie
    /// tout comme à la lecture.
    pub fn new(centrales: Vec<Centrale>, usines: Vec<Usine>, mut communes: Vec<Commune>) -> Result<Communes> {
        let mut centrales = centrales;
        let mut usines = usines;
        for c in &mut centrales {
            c.pos = arrondie(c.pos)?;
        }
        for u in &mut usines {
            u.pos = arrondie(u.pos)?;
        }
        for c in &mut communes {
            c.mairie = c.mairie.map(arrondie).transpose()?;
            c.voisines.sort_unstable();
        }
        communes.sort_by_key(|c| c.code);
        let x = Communes { centrales, usines, communes };
        x.verifier()?;
        Ok(x)
    }

    /// Centrales, dans l'ordre.
    pub fn centrales(&self) -> &[Centrale] {
        &self.centrales
    }

    /// Usines d'eau potable, dans l'ordre.
    pub fn usines(&self) -> &[Usine] {
        &self.usines
    }

    /// Communes, codes croissants.
    pub fn communes(&self) -> &[Commune] {
        &self.communes
    }

    /// La commune de code `code`.
    pub fn commune(&self, code: u32) -> Option<&Commune> {
        self.communes.binary_search_by_key(&code, |c| c.code).ok().map(|k| &self.communes[k])
    }

    /// Bornes, ordre, indices et symétrie des voisines.
    fn verifier(&self) -> Result<()> {
        let noms = self.centrales.iter().map(|c| &c.nom).chain(self.usines.iter().map(|u| &u.nom));
        if self.centrales.len() > MAX_CENTRALES
            || self.usines.len() > MAX_USINES
            || self.communes.len() > MAX_COMMUNES
            || self.centrales.iter().any(|c| !categorie_de_centrale(c.categorie))
            || noms.clone().any(|n| n.len() > MAX_NOM)
            || self.communes.iter().any(|c| c.nom.len() > MAX_NOM)
        {
            return Err(Invalid);
        }
        for (k, c) in self.communes.iter().enumerate() {
            let suite = k == 0 || self.communes[k - 1].code < c.code;
            let indices = c.centrale.is_none_or(|i| (i as usize) < self.centrales.len())
                && c.usine.is_none_or(|i| (i as usize) < self.usines.len());
            let voisines = c.voisines.len() <= MAX_VOISINES
                && c.voisines.windows(2).all(|w| w[0] < w[1])
                && c.voisines.iter().all(|&v| {
                    v != c.code && self.commune(v).is_some_and(|o| o.voisines.binary_search(&c.code).is_ok())
                });
            if !(suite && indices && voisines) {
                return Err(Invalid);
            }
        }
        Ok(())
    }

    /// Corps non compressé.
    pub fn encode_body(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.varint(self.centrales.len() as u64);
        for c in &self.centrales {
            w.u8(c.categorie);
            w.pos(c.pos);
            w.string(&c.nom);
        }
        w.varint(self.usines.len() as u64);
        for u in &self.usines {
            w.pos(u.pos);
            w.string(&u.nom);
        }
        w.varint(self.communes.len() as u64);
        for c in &self.communes {
            w.varint(u64::from(c.code));
            w.string(&c.nom);
            match c.mairie {
                Some(p) => {
                    w.u8(1);
                    w.pos(p);
                }
                None => w.u8(0),
            }
            w.varint(c.centrale.map_or(0, |i| u64::from(i) + 1));
            w.varint(c.usine.map_or(0, |i| u64::from(i) + 1));
            w.varint(c.voisines.len() as u64);
            let mut suivant = 0u64;
            for &v in &c.voisines {
                w.varint(u64::from(v) - suivant);
                suivant = u64::from(v) + 1;
            }
        }
        w.buf
    }

    /// Lit un corps ; refuse tout ce que [`encode_body`](Self::encode_body) n'écrirait pas.
    pub fn decode_body(b: &[u8]) -> Result<Communes> {
        let mut r = Reader::new(b);
        let n = r.count()?;
        if n > MAX_CENTRALES {
            return Err(Invalid);
        }
        let mut centrales = Vec::with_capacity(n);
        for _ in 0..n {
            centrales.push(Centrale { categorie: r.u8()?, pos: r.pos()?, nom: r.string()? });
        }
        let n = r.count()?;
        if n > MAX_USINES {
            return Err(Invalid);
        }
        let mut usines = Vec::with_capacity(n.min(4096));
        for _ in 0..n {
            usines.push(Usine { pos: r.pos()?, nom: r.string()? });
        }
        let n = r.count()?;
        if n > MAX_COMMUNES {
            return Err(Invalid);
        }
        let indice = |x: u64| -> Result<Option<u32>> {
            match x {
                0 => Ok(None),
                i => u32::try_from(i - 1).map(Some).map_err(|_| Invalid),
            }
        };
        let mut communes = Vec::with_capacity(n.min(4096));
        for _ in 0..n {
            let code = u32::try_from(r.varint()?).map_err(|_| Invalid)?;
            let nom = r.string()?;
            let mairie = match r.u8()? {
                0 => None,
                1 => Some(r.pos()?),
                _ => return Err(Invalid),
            };
            let centrale = indice(r.varint()?)?;
            let usine = indice(r.varint()?)?;
            let k = r.count()?;
            if k > MAX_VOISINES {
                return Err(Invalid);
            }
            let mut voisines = Vec::with_capacity(k);
            let mut suivant = 0u64;
            for _ in 0..k {
                let v = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
                let v = u32::try_from(v).map_err(|_| Invalid)?;
                voisines.push(v);
                suivant = u64::from(v) + 1;
            }
            communes.push(Commune { code, nom, mairie, centrale, usine, voisines });
        }
        r.finish()?;
        let x = Communes { centrales, usines, communes };
        x.verifier()?;
        Ok(x)
    }

    /// La commune de `p`, à très peu près : celle de la mairie la plus proche. Sa centrale et son usine d'eau
    /// sont celles d'un lieu qui y est (G-04), les mêmes au serveur et au client. Parcourt toutes les communes.
    pub fn proche(&self, p: Pos) -> Option<&Commune> {
        plus_proche(self.mairies(), p).map(|(_, c)| c)
    }

    /// Les communes que touche un lieu d'emprise `rayon` (m) autour de `p`, à très peu près ([`Self::proche`]), une fois
    /// chacune : celle de son centre d'abord. Il appartient à toutes (LOCATIONS). Parcourt deux fois toutes les communes.
    pub fn touchees(&self, p: Pos, rayon: f32) -> Vec<&Commune> {
        let Some((distance, _)) = plus_proche(self.mairies(), p) else { return Vec::new() };
        // Un point du lieu est à `rayon` du centre : sa mairie n'est pas à plus de deux rayons de la première distance.
        let limite = distance + 2.0 * rayon + 1.0;
        let voisines: Vec<_> = self.mairies().filter(|(m, _)| m.distance(p) <= limite).collect();
        let bord = (0..8u8).map(|k| f32::from(k) * std::f32::consts::FRAC_PI_4);
        let bord = bord.map(|a| p.offset([libm::cosf(a) * rayon, libm::sinf(a) * rayon]));
        let mut v: Vec<&Commune> = Vec::new();
        for (_, c) in std::iter::once(p).chain(bord).filter_map(|q| plus_proche(voisines.iter().copied(), q)) {
            if v.iter().all(|x| x.code != c.code) {
                v.push(c);
            }
        }
        v
    }

    /// Les communes qui ont une mairie, et où.
    fn mairies(&self) -> impl Iterator<Item = (Pos, &Commune)> {
        self.communes.iter().filter_map(|c| Some((c.mairie?, c)))
    }

    /// Fichier complet ; `compress` est le compresseur zstd de l'appelant.
    pub fn encode(&self, compress: impl FnOnce(&[u8]) -> Vec<u8>) -> Vec<u8> {
        fichier::envelopper(MAGIC, VERSION, &self.encode_body(), compress)
    }

    /// Lit un fichier complet : signature, version, empreinte, corps.
    pub fn decode(b: &[u8]) -> Result<Communes> {
        Communes::decode_body(&fichier::ouvrir(MAGIC, VERSION, b)?)
    }
}

/// Celle de ces mairies qui est la plus proche de `p`, et à quelle distance (m).
fn plus_proche<'a>(mairies: impl Iterator<Item = (Pos, &'a Commune)>, p: Pos) -> Option<(f32, &'a Commune)> {
    mairies.map(|(m, c)| (m.distance(p), c)).min_by(|a, b| a.0.total_cmp(&b.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::TileId;

    fn pos(ix: i32) -> Pos {
        Pos { tile: TileId { ix, iy: 6848 }, local: [10.3, -2.0] }
    }

    fn commune(code: u32, voisines: &[u32]) -> Commune {
        Commune {
            code,
            nom: format!("Commune {code}"),
            mairie: Some(pos(100)),
            centrale: Some(0),
            usine: None,
            voisines: voisines.to_vec(),
        }
    }

    fn exemple() -> Communes {
        let cnpe = CATEGORIES.iter().position(|c| *c == "cnpe").unwrap() as u8;
        Communes::new(
            vec![Centrale { categorie: cnpe, pos: pos(90), nom: "Flamanville".into() }],
            vec![Usine { pos: pos(91), nom: "Usine de Pont-Rouge".into() }],
            vec![
                commune(29_019, &[29_075, 29_011]),
                Commune { mairie: None, usine: Some(0), ..commune(29_011, &[29_019]) },
                commune(29_075, &[29_019]),
                Commune { centrale: None, ..commune(1_000_004, &[]) },
            ],
        )
        .unwrap()
    }

    #[test]
    fn aller_retour_et_une_seule_ecriture() {
        let x = exemple();
        assert_eq!(x.communes().iter().map(|c| c.code).collect::<Vec<_>>(), vec![29_011, 29_019, 29_075, 1_000_004]);
        assert_eq!(x.commune(29_019).unwrap().voisines, vec![29_011, 29_075]);
        assert!(x.commune(29_020).is_none());
        assert_eq!(Communes::decode_body(&x.encode_body()), Ok(x.clone()));
        assert_eq!(Communes::decode(&x.encode(fichier::brut)), Ok(x.clone()));
        let b = x.encode_body();
        for n in 0..b.len() {
            assert!(Communes::decode_body(&b[..n]).is_err());
        }
    }

    #[test]
    fn la_commune_d_un_lieu() {
        // Au 1/64 m près, comme le fichier : les distances sont exactes.
        let en = |ix: i32| Pos { local: [10.5, -2.0], ..pos(ix) };
        let commune = |code: u32, ix: i32| Commune { mairie: Some(en(ix)), ..commune(code, &[]) };
        let sans = Commune { mairie: None, ..commune(3, 100) };
        let x = Communes::new(exemple().centrales, vec![], vec![commune(1, 100), commune(2, 104), sans]).unwrap();
        let de = |ix: i32| x.proche(en(ix)).map(|c| c.code);
        assert_eq!([90, 101, 103, 200].map(de), [Some(1), Some(1), Some(2), Some(2)]);
        // À égale distance : le plus petit code.
        assert_eq!(de(102), Some(1));
        assert_eq!(Communes::default().proche(pos(100)), None);
    }

    /// Un grand lieu au milieu de deux communes appartient aux deux, un petit à une seule.
    #[test]
    fn communes_touchees() {
        let en = |ix: i32| Commune { mairie: Some(pos(ix)), ..commune(ix as u32, &[]) };
        let x = Communes::new(exemple().centrales, vec![], vec![en(100), en(104), en(120)]).unwrap();
        let de = |rayon: f32| x.touchees(pos(103), rayon).iter().map(|c| c.code).collect::<Vec<_>>();
        assert_eq!(de(300.0), [104]);
        assert_eq!(de(2_000.0), [104, 100], "celle de son centre d'abord");
        assert_eq!(de(0.0), [104]);
        assert!(Communes::default().touchees(pos(103), 300.0).is_empty());
    }

    #[test]
    fn refus() {
        let x = exemple();
        let refuse = |communes: Vec<Commune>| Communes::new(x.centrales.clone(), x.usines.clone(), communes);
        // Voisine non réciproque, inconnue, soi-même ; indice de centrale ou d'usine hors bornes.
        assert_eq!(refuse(vec![commune(1, &[2]), commune(2, &[])]), Err(Invalid));
        assert_eq!(refuse(vec![commune(1, &[3])]), Err(Invalid));
        assert_eq!(refuse(vec![commune(1, &[1])]), Err(Invalid));
        assert_eq!(refuse(vec![Commune { centrale: Some(1), ..commune(1, &[]) }]), Err(Invalid));
        assert_eq!(refuse(vec![Commune { usine: Some(1), ..commune(1, &[]) }]), Err(Invalid));
        // Code en double, voisine en double.
        assert_eq!(refuse(vec![commune(1, &[]), commune(1, &[])]), Err(Invalid));
        assert_eq!(refuse(vec![commune(1, &[2, 2]), commune(2, &[1])]), Err(Invalid));
        // Un nom trop long.
        assert_eq!(refuse(vec![Commune { nom: "x".repeat(MAX_NOM + 1), ..commune(1, &[]) }]), Err(Invalid));
        // Une centrale qui n'est ni un CNPE ni un barrage.
        let mairies = CATEGORIES.iter().position(|c| *c == "mairies").unwrap() as u8;
        let c = vec![Centrale { categorie: mairies, pos: pos(1), nom: String::new() }];
        assert_eq!(Communes::new(c, vec![], vec![]), Err(Invalid));
    }
}
