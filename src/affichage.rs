//! Affichage compilé : ce qui ne fait qu'afficher (B-02, E-02, F-03), à part
//! du catalogue : **hors du hash d'état**, avec son propre hash (hash
//! d'affichage). Changer un style ne remet pas le monde à zéro.
//!
//! Le serveur le compile depuis les objets `style` des mods (beta1-server,
//! module `catalogue`) et l'envoie tel quel au client au handshake
//! ([`ServerMessage::Welcome`](crate::protocol::ServerMessage::Welcome)).
//! Analogie : le catalogue est la configuration du service, l'affichage est
//! son thème ; ils ne se déploient pas au même rythme.
//!
//! Pour l'instant : les **styles régionaux** des bâtiments, par département
//! (teintes des murs et des toits selon le matériau de la BD TOPO). Hors du
//! fingerprint du protocole : format propre ([`FORMAT`]). Décodage strict,
//! une seule écriture possible, fuzzé.

use crate::catalogue::identifiant_valide;
use crate::codec::{Invalid, Reader, Result, Writer};

/// Version de l'encodage binaire de l'affichage.
pub const FORMAT: u8 = 1;
const MAGIC: &[u8; 4] = b"AFFI";

/// Matériaux des murs, dans l'ordre des codes (premier chiffre du code des
/// fichiers fonciers repris par la BD TOPO) ; 0 : inconnu (0, 7, 8, 9, absent).
pub const MURS: [&str; 7] = ["inconnu", "pierre", "meuliere", "beton", "briques", "agglomere", "bois"];
/// Matériaux des toits, dans l'ordre des codes ; 0 : inconnu.
pub const TOITS: [&str; 5] = ["inconnu", "tuiles", "ardoises", "zinc", "beton"];
/// Teintes au plus par matériau.
pub const TEINTES_MAX: usize = 16;
/// Identifiant du style des départements qu'aucun autre ne cite (obligatoire).
pub const DEFAUT: &str = "defaut";

/// Teinte sRGB.
pub type Teinte = [u8; 3];

/// Style régional : départements et teintes par matériau ; une teinte est
/// tirée par bâtiment, toujours la même.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Style {
    /// Identifiant (nom du fichier du mod).
    pub id: String,
    /// Départements (`D029`, `D02A`, `D974`), triés ; vide pour le style par défaut.
    pub departements: Vec<String>,
    /// Teintes des murs, par matériau ([`MURS`]).
    pub murs: [Vec<Teinte>; MURS.len()],
    /// Teintes des toits, par matériau ([`TOITS`]).
    pub toits: [Vec<Teinte>; TOITS.len()],
}

/// Contenu de l'affichage, avant son hash.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Contenu {
    /// Styles, triés par identifiant ; `defaut` obligatoire.
    pub styles: Vec<Style>,
}

/// Affichage compilé, en lecture seule ; son hash est celui de son encodage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Affichage {
    contenu: Contenu,
    octets: Vec<u8>,
    hash: [u8; 32],
    defaut: usize,
}

/// Code de département valide : `D` puis trois chiffres ou lettres majuscules.
pub fn departement_valide(d: &str) -> bool {
    d.len() == 4 && d.starts_with('D') && d.bytes().skip(1).all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
}

impl Affichage {
    /// Affichage d'un contenu ; refuse ce que [`Affichage::decode`] refuserait.
    pub fn new(contenu: Contenu) -> Result<Affichage> {
        Affichage::decode(&encode(&contenu))
    }

    /// Décode un affichage reçu du serveur.
    pub fn decode(b: &[u8]) -> Result<Affichage> {
        let contenu = decode(b)?;
        let defaut = contenu.styles.iter().position(|s| s.id == DEFAUT).ok_or(Invalid)?;
        Ok(Affichage { contenu, octets: b.to_vec(), hash: *blake3::hash(b).as_bytes(), defaut })
    }

    /// Contenu.
    pub fn contenu(&self) -> &Contenu {
        &self.contenu
    }
    /// Encodage binaire, celui qu'on envoie au client.
    pub fn octets(&self) -> &[u8] {
        &self.octets
    }
    /// Hash d'affichage : BLAKE3 de l'encodage.
    pub fn hash(&self) -> [u8; 32] {
        self.hash
    }
    /// Style d'un département : celui qui le cite, sinon `defaut`.
    pub fn style(&self, departement: &str) -> &Style {
        let s = &self.contenu.styles;
        s.iter()
            .find(|s| s.departements.binary_search_by(|d| d.as_str().cmp(departement)).is_ok())
            .unwrap_or(&s[self.defaut])
    }
}

fn encode(c: &Contenu) -> Vec<u8> {
    let mut w = Writer::default();
    w.bytes(MAGIC);
    w.u8(FORMAT);
    w.varint(c.styles.len() as u64);
    for s in &c.styles {
        w.string(&s.id);
        w.varint(s.departements.len() as u64);
        for d in &s.departements {
            w.string(d);
        }
        for l in s.murs.iter().chain(s.toits.iter()) {
            w.varint(l.len() as u64);
            for t in l {
                w.bytes(t);
            }
        }
    }
    w.buf
}

fn teintes(r: &mut Reader<'_>) -> Result<Vec<Teinte>> {
    let n = r.count()?;
    if n == 0 || n > TEINTES_MAX {
        return Err(Invalid);
    }
    (0..n).map(|_| r.bytes::<3>()).collect()
}

fn decode(b: &[u8]) -> Result<Contenu> {
    let mut r = Reader::new(b);
    if &r.bytes::<4>()? != MAGIC || r.u8()? != FORMAT {
        return Err(Invalid);
    }
    let mut c = Contenu::default();
    let mut tous: Vec<String> = Vec::new();
    for _ in 0..r.count()? {
        let id = r.string()?;
        if !identifiant_valide(&id) || c.styles.last().is_some_and(|p| p.id >= id) {
            return Err(Invalid);
        }
        let mut departements: Vec<String> = Vec::new();
        for _ in 0..r.count()? {
            let d = r.string()?;
            if !departement_valide(&d) || departements.last().is_some_and(|p| *p >= d) {
                return Err(Invalid);
            }
            departements.push(d);
        }
        // Le style par défaut ne cite aucun département ; les autres en citent au moins un.
        if (id == DEFAUT) != departements.is_empty() {
            return Err(Invalid);
        }
        tous.extend(departements.iter().cloned());
        let murs = [(); MURS.len()].map(|()| teintes(&mut r));
        let toits = [(); TOITS.len()].map(|()| teintes(&mut r));
        let (murs, toits) =
            (murs.into_iter().collect::<Result<Vec<_>>>()?, toits.into_iter().collect::<Result<Vec<_>>>()?);
        c.styles.push(Style {
            id,
            departements,
            murs: murs.try_into().map_err(|_| Invalid)?,
            toits: toits.try_into().map_err(|_| Invalid)?,
        });
    }
    r.finish()?;
    // Un département dans un seul style.
    tous.sort();
    if tous.windows(2).any(|w| w[0] == w[1]) {
        return Err(Invalid);
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(id: &str, deps: &[&str], t: u8) -> Style {
        Style {
            id: id.into(),
            departements: deps.iter().map(|d| (*d).to_owned()).collect(),
            murs: [(); 7].map(|()| vec![[t, t, t]]),
            toits: [(); 5].map(|()| vec![[t, 0, 0], [0, t, 0]]),
        }
    }

    #[test]
    fn aller_retour_et_recherche() {
        let c = Contenu { styles: vec![style("bretagne", &["D022", "D029"], 9), style(DEFAUT, &[], 1)] };
        let a = Affichage::new(c.clone()).unwrap_or_else(|_| panic!());
        assert_eq!(a.contenu(), &c);
        assert_eq!(Affichage::decode(a.octets()), Ok(a.clone()));
        assert_eq!(a.style("D029").id, "bretagne");
        assert_eq!(a.style("D075").id, DEFAUT);
        assert_ne!(a.hash(), [0; 32]);
        assert!(departement_valide("D02A") && departement_valide("D974") && !departement_valide("29"));
    }

    #[test]
    fn refus() {
        // Sans style par défaut ; départements en double ; styles non triés ; défaut avec départements.
        for c in [
            vec![style("bretagne", &["D029"], 9)],
            vec![style("bretagne", &["D029"], 9), style(DEFAUT, &[], 1), style("finistere", &["D029"], 2)],
            vec![style(DEFAUT, &[], 1), style("bretagne", &["D029"], 9)],
            vec![style(DEFAUT, &["D029"], 1)],
        ] {
            assert_eq!(Affichage::new(Contenu { styles: c }), Err(Invalid));
        }
        // Liste de teintes vide.
        let mut s = style(DEFAUT, &[], 1);
        s.murs[3].clear();
        assert_eq!(Affichage::new(Contenu { styles: vec![s] }), Err(Invalid));
        // Octet de trop.
        let a = Affichage::new(Contenu { styles: vec![style(DEFAUT, &[], 1)] }).unwrap_or_else(|_| panic!());
        let mut b = a.octets().to_vec();
        b.push(0);
        assert_eq!(Affichage::decode(&b), Err(Invalid));
    }
}
