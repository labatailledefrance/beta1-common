//! Lieux d'intérêt de la carte (`lieux.bin`), produits par `beta1-datachain`
//! (classes de la BD TOPO et listes écrites à la main), lus par le client qui
//! les affiche par catégorie sur la carte et le globe (C-02, C-03).
//!
//! Corps : nombre de lieux (varint), puis par lieu : catégorie (u8), position
//! ([`Writer::pos`]), nom (chaîne, 200 octets au plus). Lieux triés par
//! (catégorie, tile, nom), sans doublon : une seule écriture. Enveloppe :
//! [`crate::fichier`], signature `B1LX`.

use crate::codec::{Invalid, Reader, Result, Writer};
use crate::fichier;
use crate::geo::Pos;

/// Signature du fichier.
pub const MAGIC: &[u8; 4] = b"B1LX";
/// Version du format.
pub const VERSION: u8 = 1;
/// Lieux au plus : borne contre un fichier hostile.
pub const MAX_LIEUX: usize = 1 << 18;
/// Longueur maximale d'un nom (octets).
pub const MAX_NOM: usize = 200;

/// Catégories au plus, celles qu'ajoutent les mods comprises.
pub const MAX_CATEGORIES: usize = 64;

/// Catégories de la chaîne de données, une par fiche de lieux ([LOCATIONS](https://github.com/labatailledefrance/documentation/blob/main/game-elements/locations/LOCATIONS.md)).
pub const CATEGORIES: [&str; 14] = [
    "ctm",
    FOB,
    "cnpe",
    "barrages",
    "aerien",
    "gares",
    "ports",
    "mairies",
    SURVIVANTS,
    "militaire",
    "raffineries",
    "armement",
    "hopitaux",
    "eau",
];

/// Catégorie des bases avancées.
pub const FOB: &str = "fob";
/// Catégorie des poches de survivants.
pub const SURVIVANTS: &str = "survivants";
/// Catégories que pose le scénario, pas la chaîne de données, qui ignore les mods (C-02).
pub const DU_SCENARIO: [&str; 2] = [FOB, SURVIVANTS];

/// Le code `c` peut être celui d'une catégorie : de la chaîne ([`CATEGORIES`]), ou d'un mod, à la suite
/// ([`Catalogue::code_categorie`](crate::catalogue::Catalogue::code_categorie)).
pub fn code_valide(c: u8) -> bool {
    usize::from(c) < MAX_CATEGORIES
}

/// Un lieu.
#[derive(Clone, Debug, PartialEq)]
pub struct Lieu {
    /// Indice dans [`CATEGORIES`], ou, à leur suite, dans les catégories que les mods ajoutent.
    pub categorie: u8,
    /// Position.
    pub pos: Pos,
    /// Nom affiché (peut être vide).
    pub nom: String,
}

fn cle(l: &Lieu) -> (u8, crate::geo::TileId, &str) {
    (l.categorie, l.pos.tile, l.nom.as_str())
}

/// Lieux de la publication.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lieux {
    lieux: Vec<Lieu>,
}

impl Lieu {
    /// Tenu d'office, sans garnison : outre-mer, que ses habitants n'ont jamais quitté (G-06).
    pub fn d_office(&self) -> bool {
        self.pos.tile.zone() != 0
    }
}

impl Lieux {
    /// Trie et dédoublonne (même catégorie, tile et nom) ; refuse une catégorie inconnue, un nom trop long.
    pub fn new(mut lieux: Vec<Lieu>) -> Result<Lieux> {
        if lieux.iter().any(|l| !code_valide(l.categorie) || l.nom.len() > MAX_NOM) {
            return Err(Invalid);
        }
        // Position au 1/64 m : celle qui sera relue.
        let mut w = Writer::default();
        for l in &mut lieux {
            w.buf.clear();
            w.pos(l.pos);
            l.pos = Reader::new(&w.buf).pos()?;
        }
        lieux.sort_by(|a, b| cle(a).cmp(&cle(b)));
        lieux.dedup_by(|a, b| cle(a) == cle(b));
        if lieux.len() > MAX_LIEUX {
            return Err(Invalid);
        }
        Ok(Lieux { lieux })
    }

    /// Lieux, dans l'ordre.
    pub fn lieux(&self) -> &[Lieu] {
        &self.lieux
    }

    /// Rang d'un lieu, par son indice : sa catégorie, et combien de lieux de celle-ci le précèdent. Le même
    /// au serveur et au client, que le scénario ait posé les siens ou non (hors de ses catégories).
    pub fn rang(&self, indice: usize) -> Option<(u8, u32)> {
        let categorie = self.lieux.get(indice)?.categorie;
        Some((categorie, (indice - self.debut(categorie)) as u32))
    }

    /// Indice du lieu de rang `rang` dans sa catégorie : l'inverse de [`Self::rang`].
    pub fn indice(&self, categorie: u8, rang: u32) -> Option<usize> {
        let indice = self.debut(categorie) + rang as usize;
        self.lieux.get(indice).filter(|l| l.categorie == categorie).map(|_| indice)
    }

    /// Indice du premier lieu de la catégorie, ou de ce qui la suit.
    fn debut(&self, categorie: u8) -> usize {
        self.lieux.partition_point(|l| l.categorie < categorie)
    }

    /// Les mêmes, avec ceux du scénario : ses bases avancées et ses poches prennent la place de celles de la publication
    /// ([`DU_SCENARIO`]), les autres s'ajoutent.
    pub fn avec_scenario(self, du_scenario: Vec<Lieu>) -> Result<Lieux> {
        let mut lieux = self.lieux;
        lieux.retain(|l| CATEGORIES.get(usize::from(l.categorie)).is_none_or(|c| !DU_SCENARIO.contains(c)));
        lieux.extend(du_scenario);
        Lieux::new(lieux)
    }

    /// Corps non compressé.
    pub fn encode_body(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.varint(self.lieux.len() as u64);
        for l in &self.lieux {
            w.u8(l.categorie);
            w.pos(l.pos);
            w.string(&l.nom);
        }
        w.buf
    }

    /// Lit un corps ; refuse tout ce que [`encode_body`](Self::encode_body) n'écrirait pas.
    pub fn decode_body(b: &[u8]) -> Result<Lieux> {
        let mut r = Reader::new(b);
        let n = r.count()?;
        if n > MAX_LIEUX {
            return Err(Invalid);
        }
        let mut lieux: Vec<Lieu> = Vec::with_capacity(n.min(4096));
        for _ in 0..n {
            let categorie = r.u8()?;
            let pos = r.pos()?;
            let nom = r.string()?;
            let l = Lieu { categorie, pos, nom };
            if usize::from(categorie) >= CATEGORIES.len()
                || l.nom.len() > MAX_NOM
                || lieux.last().is_some_and(|p| cle(p) >= cle(&l))
            {
                return Err(Invalid);
            }
            lieux.push(l);
        }
        r.finish()?;
        Ok(Lieux { lieux })
    }

    /// Fichier complet ; `compress` est le compresseur zstd de l'appelant.
    pub fn encode(&self, compress: impl FnOnce(&[u8]) -> Vec<u8>) -> Vec<u8> {
        fichier::envelopper(MAGIC, VERSION, &self.encode_body(), compress)
    }

    /// Lit un fichier complet : signature, version, empreinte, corps.
    pub fn decode(b: &[u8]) -> Result<Lieux> {
        Lieux::decode_body(&fichier::ouvrir(MAGIC, VERSION, b)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::TileId;

    fn lieu(c: u8, ix: i32, nom: &str) -> Lieu {
        Lieu { categorie: c, pos: Pos { tile: TileId { ix, iy: 6848 }, local: [10.3, -2.0] }, nom: nom.into() }
    }

    /// Les lieux du scénario remplacent ceux de leurs catégories dans la publication, et eux seuls.
    #[test]
    fn lieux_du_scenario() {
        let rang = |c: &str| CATEGORIES.iter().position(|x| *x == c).unwrap_or_default() as u8;
        let publies =
            vec![lieu(rang("ctm"), 400, "CTM"), lieu(rang(FOB), 1, "ancienne"), lieu(rang("eau"), 5, "usine")];
        let l = Lieux::new(publies).and_then(|l| l.avec_scenario(vec![lieu(rang(SURVIVANTS), 370, "Mont")]));
        let noms: Vec<String> = l.iter().flat_map(|l| l.lieux()).map(|x| x.nom.clone()).collect();
        assert_eq!(noms, ["CTM", "Mont", "usine"]);
    }

    /// Le rang d'un lieu dans sa catégorie survit aux lieux que pose le scénario.
    #[test]
    fn rang_dans_la_categorie() {
        let l = Lieux::new(vec![lieu(4, 1, "a"), lieu(6, 1, "b"), lieu(6, 2, "c"), lieu(13, 1, "d")]).unwrap();
        for k in 0..4 {
            let (c, rang) = l.rang(k).unwrap();
            assert_eq!(l.indice(c, rang), Some(k));
        }
        assert_eq!((l.rang(2), l.rang(4)), (Some((6, 1)), None));
        assert_eq!((l.indice(6, 2), l.indice(5, 0), l.indice(13, 1)), (None, None, None));
        let avec = l.avec_scenario(vec![lieu(1, 5, "FOB")]).unwrap();
        assert_eq!((avec.indice(6, 1), avec.lieux()[3].nom.as_str()), (Some(3), "c"));
    }

    /// Outre-mer, un lieu est tenu d'office.
    #[test]
    fn tenu_d_office() {
        assert!(!lieu(4, 400, "Brest").d_office());
        assert!(lieu(4, 3 * crate::geo::ZONE_STRIDE + 345, "Roland-Garros").d_office());
    }

    #[test]
    fn aller_retour_et_une_seule_ecriture() {
        let x =
            Lieux::new(vec![lieu(1, 102, "FOB Ouessant"), lieu(0, 400, "CTM de Rosnay"), lieu(1, 102, "FOB Ouessant")])
                .unwrap();
        assert_eq!(x.lieux().len(), 2);
        assert_eq!(x.lieux()[0].nom, "CTM de Rosnay");
        assert_eq!(Lieux::decode_body(&x.encode_body()), Ok(x.clone()));
        assert_eq!(Lieux::decode(&x.encode(fichier::brut)), Ok(x.clone()));
        // Dans le désordre : refusé.
        let mut w = Writer::default();
        w.varint(2);
        for l in [lieu(1, 102, "b"), lieu(0, 400, "a")] {
            w.u8(l.categorie);
            w.pos(l.pos);
            w.string(&l.nom);
        }
        assert_eq!(Lieux::decode_body(&w.buf), Err(Invalid));
        assert_eq!(Lieux::new(vec![lieu(64, 0, "")]), Err(Invalid));
        // La catégorie d'un mod : jamais dans le fichier de la chaîne.
        let d_un_mod = Lieux::new(vec![lieu(14, 0, "Louvre")]).unwrap();
        assert_eq!(Lieux::decode_body(&d_un_mod.encode_body()), Err(Invalid));
    }
}
