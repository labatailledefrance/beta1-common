//! Grands ouvrages célèbres (C-09, B-03) : ponts à haubans, suspendus, levants ou en arc que les
//! ponts générés ne savent pas montrer. Un ouvrage est **décrit en données** par un mod, pas par
//! un modèle 3D : son axe est celui de ses chaussées dans la BD TOPO (un maillage fait à part ne
//! suivrait ni leur courbe ni leur pente), ses travées sont les vraies, et le client en tire la
//! poutre, les piles, les pylônes, les câbles et les arcs. La chaussée et ses garde-corps restent
//! ceux des tiles.
//!
//! Analogie : la tile est le service tel qu'il tourne ; l'ouvrage est la surcharge kustomize qui
//! le vise par son identifiant et n'en change que l'apparence.
//!
//! Toutes les longueurs sont en **centimètres**. Le long de l'ouvrage, un **appui** est une
//! limite de travée : le premier (0) est au début de l'axe, le dernier à sa fin.

use crate::affichage::Teinte;
use crate::codec::{Invalid, Reader, Result, Writer};
use crate::geo::ZONES;
use crate::identifiant::identifiant_valide;

/// Plus grande dimension d'une pièce ou d'une travée (cm) : 1 km.
pub const DIMENSION_MAX: u32 = 100_000;
/// Travées, points d'axe, barres ou ponts d'un ouvrage au plus.
pub const PIECES_MAX: usize = 255;
/// Écart au plus entre la somme des travées et la longueur de l'axe (part de l'axe).
pub const ECART_TRAVEES: f64 = 0.02;

/// Un grand ouvrage célèbre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrandOuvrage {
    /// Identifiant (nom du fichier du mod).
    pub id: String,
    /// Ponts de la BD TOPO qu'il habille, croissants : leurs piles générées ne sont pas dessinées.
    pub ponts: Vec<u64>,
    /// Zone de projection de l'axe (voir [`ZONES`]).
    pub zone: u8,
    /// Axe de l'ouvrage, au milieu de ses chaussées et à leur altitude : x, y dans la projection
    /// de la zone, altitude.
    pub axe: Vec<[i32; 3]>,
    /// Travées, dans le sens de l'axe ; mises à l'échelle de sa longueur.
    pub travees: Vec<u32>,
    /// Poutres sous la chaussée, une par partie de l'ouvrage ; là où il n'y en a pas, les seuls
    /// tabliers des tiles.
    pub poutres: Vec<Poutre>,
    /// Piles, une par partie de l'ouvrage : à chacun de ses appuis qu'aucun pylône ni arc ne
    /// remplace.
    pub piles: Vec<Pile>,
    /// Pylônes et tours.
    pub pylones: Vec<Pylone>,
    /// Câbles porteurs d'un pont suspendu.
    pub suspension: Option<Suspension>,
    /// Arcs sous le tablier.
    pub arcs: Vec<Arc>,
}

/// Poutre sous la chaussée, d'un appui à un autre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Poutre {
    /// Appuis de ses bouts.
    pub appuis: [u8; 2],
    /// Largeur.
    pub largeur: u32,
    /// Hauteur, sous la chaussée.
    pub hauteur: u32,
    /// En treillis (membrures et diagonales), sinon pleine.
    pub treillis: bool,
    /// Teinte.
    pub teinte: Teinte,
}

/// Piles d'une partie de l'ouvrage : sections (le long de l'axe, en travers) sous la poutre et en
/// bas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pile {
    /// Premier et dernier appuis de la partie.
    pub appuis: [u8; 2],
    /// Section sous la poutre.
    pub haut: [u32; 2],
    /// Section en bas.
    pub bas: [u32; 2],
    /// Altitude du bas : sous le terrain le plus bas que l'ouvrage franchit, qui la cache.
    pub fond: i32,
    /// Hauteur, sous la poutre, où la pile est dédoublée le long de l'axe (0 : pile simple).
    pub fourche: u32,
    /// Écart à l'axe de deux piles côte à côte (0 : une seule, sur l'axe).
    pub ecart: u32,
    /// En treillis (membrures et diagonales), sinon pleine.
    pub treillis: bool,
    /// Teinte.
    pub teinte: Teinte,
}

/// Pylône, à un ou plusieurs appuis : des barres et, s'il en porte, des haubans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pylone {
    /// Appuis où il est posé, croissants.
    pub appuis: Vec<u8>,
    /// Posé sur la pile de l'appui, qui reste ; sinon ses barres descendent au sol.
    pub sur_pile: bool,
    /// Barres.
    pub barres: Vec<Barre>,
    /// Haubans.
    pub haubans: Option<Haubans>,
}

/// Barre droite d'un pylône, dans le repère de son appui : le long de l'axe (vers le milieu de
/// l'ouvrage), en travers (vers la gauche du sens de l'axe), au-dessus de la chaussée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Barre {
    /// Début.
    pub de: [i32; 3],
    /// Fin.
    pub a: [i32; 3],
    /// Sections au début et à la fin : ses dimensions dans les deux directions du repère autres
    /// que celle où elle s'étend le plus (une jambe : le long, en travers ; une traverse : le
    /// long, en hauteur).
    pub sections: [[u32; 2]; 2],
    /// Doublée par symétrie : en travers, le long de l'axe.
    pub miroir: [bool; 2],
    /// Section ronde (la section donne alors ses diamètres), sinon rectangulaire.
    pub ronde: bool,
    /// Teinte.
    pub teinte: Teinte,
}

/// Haubans d'un pylône : un éventail de chaque côté, le long de l'axe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Haubans {
    /// Nombre par nappe, côté rive et côté milieu de l'ouvrage.
    pub nombre: [u8; 2],
    /// Distance du pylône au premier ancrage sur le tablier.
    pub premier: u32,
    /// Distance entre deux ancrages, côté rive et côté milieu.
    pub pas: [u32; 2],
    /// Hauteurs des ancrages sur le pylône, au-dessus de la chaussée : premier et dernier hauban.
    pub tete: [u32; 2],
    /// Écart des nappes à l'axe, sur le tablier et en tête (0 sur le tablier : une seule nappe,
    /// axiale).
    pub ecart: [u32; 2],
    /// Décalage en travers des ancrages sur le pylône, du premier et du dernier hauban (un pylône
    /// incliné).
    pub decalage: [i32; 2],
    /// Diamètre.
    pub diametre: u32,
    /// Teinte.
    pub teinte: Teinte,
}

/// Câbles porteurs d'un pont suspendu et leurs suspentes, une nappe de chaque côté du tablier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Suspension {
    /// Appuis des deux pylônes.
    pub pylones: [u8; 2],
    /// Appuis où les câbles rejoignent le tablier, avant et après les pylônes.
    pub ancrages: [u8; 2],
    /// Altitude des câbles en tête des pylônes.
    pub tete: i32,
    /// Hauteur des câbles au milieu de la travée centrale, au-dessus de la chaussée.
    pub milieu: u32,
    /// Écart des câbles à l'axe.
    pub ecart: u32,
    /// Distance entre deux suspentes.
    pub pas: u32,
    /// Diamètres du câble et d'une suspente.
    pub diametres: [u32; 2],
    /// Teinte.
    pub teinte: Teinte,
}

/// Arc sous le tablier, entre deux appuis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arc {
    /// Appuis de ses naissances ; entre eux, pas de piles.
    pub appuis: [u8; 2],
    /// Altitudes de sa ligne moyenne, aux naissances et à la clé.
    pub altitudes: [i32; 2],
    /// Épaisseurs, aux naissances et à la clé.
    pub epaisseurs: [u32; 2],
    /// Largeurs, aux naissances et à la clé.
    pub largeurs: [u32; 2],
    /// Distance entre deux montants de l'arc au tablier (0 : aucun).
    pub montants: u32,
    /// En treillis (membrures et diagonales), sinon plein.
    pub treillis: bool,
    /// Teinte.
    pub teinte: Teinte,
}

fn dimensions(v: &[u32]) -> bool {
    v.iter().all(|x| (1..=DIMENSION_MAX).contains(x))
}

fn altitude(z: i32) -> bool {
    z.unsigned_abs() <= 10 * DIMENSION_MAX
}

impl Barre {
    fn valide(&self) -> bool {
        self.de != self.a
            && self.de.iter().chain(&self.a).all(|v| v.unsigned_abs() <= DIMENSION_MAX)
            && self.sections.iter().all(|s| dimensions(s))
    }
}

impl Haubans {
    fn valide(&self) -> bool {
        self.nombre != [0; 2]
            && dimensions(&[self.premier, self.pas[0], self.pas[1], self.tete[0], self.tete[1], self.diametre])
            && self.tete[0] <= self.tete[1]
            && self.ecart.iter().all(|e| *e <= DIMENSION_MAX)
            && self.decalage.iter().all(|d| d.unsigned_abs() <= DIMENSION_MAX)
    }
}

impl GrandOuvrage {
    /// Longueur de son axe, à plat (cm).
    pub fn longueur(&self) -> f64 {
        let d = |a: i32, b: i32| f64::from(b) - f64::from(a);
        self.axe.windows(2).map(|p| d(p[0][0], p[1][0]).hypot(d(p[0][1], p[1][1]))).sum()
    }

    /// Bornes de chaque nombre, appuis qui existent, travées à la longueur de l'axe.
    pub fn valide(&self) -> bool {
        let dernier = self.travees.len();
        let interieur = |a: u8| (1..dernier).contains(&usize::from(a));
        let entre = |a: [u8; 2]| a[0] < a[1] && usize::from(a[1]) <= dernier;
        let total: f64 = self.travees.iter().map(|&t| f64::from(t)).sum();
        let longueur = self.longueur();
        let taille = |n: usize| (1..=PIECES_MAX).contains(&n);
        let croissants = |v: &[u8]| v.windows(2).all(|w| w[0] < w[1]);
        identifiant_valide(&self.id)
            && usize::from(self.zone) < ZONES.len()
            && taille(self.ponts.len())
            && self.ponts.windows(2).all(|w| w[0] < w[1])
            && (2..=PIECES_MAX).contains(&self.axe.len())
            && self.axe.windows(2).all(|w| w[0][..2] != w[1][..2])
            && self.axe.iter().all(|p| altitude(p[2]))
            && taille(dernier)
            && dimensions(&self.travees)
            && (total - longueur).abs() <= ECART_TRAVEES * longueur
            && self.poutres.iter().all(|p| entre(p.appuis) && dimensions(&[p.largeur, p.hauteur]))
            && self.poutres.windows(2).all(|w| w[0].appuis[1] <= w[1].appuis[0])
            && self.piles.windows(2).all(|w| w[0].appuis[1] < w[1].appuis[0])
            && self.piles.iter().all(|p| {
                p.appuis.iter().all(|&a| interieur(a))
                    && p.appuis[0] <= p.appuis[1]
                    && dimensions(&p.haut)
                    && dimensions(&p.bas)
                    && altitude(p.fond)
                    && p.fourche <= DIMENSION_MAX
                    && p.ecart <= DIMENSION_MAX
            })
            && self.pylones.len() <= PIECES_MAX
            && self.pylones.iter().all(|p| {
                taille(p.appuis.len())
                    && croissants(&p.appuis)
                    && p.appuis.iter().all(|&a| interieur(a))
                    && taille(p.barres.len())
                    && p.barres.iter().all(Barre::valide)
                    && p.haubans.as_ref().is_none_or(Haubans::valide)
            })
            && self.suspension.is_none_or(|s| {
                entre(s.pylones)
                    && s.pylones.iter().all(|&a| interieur(a))
                    && s.ancrages[0] < s.pylones[0]
                    && s.pylones[1] < s.ancrages[1]
                    && usize::from(s.ancrages[1]) <= dernier
                    && altitude(s.tete)
                    && dimensions(&[s.milieu, s.ecart, s.pas, s.diametres[0], s.diametres[1]])
            })
            && self.arcs.len() <= PIECES_MAX
            && self.arcs.iter().all(|a| {
                entre(a.appuis)
                    && a.altitudes.iter().all(|&z| altitude(z))
                    && a.altitudes[0] < a.altitudes[1]
                    && dimensions(&a.epaisseurs)
                    && dimensions(&a.largeurs)
                    && a.montants <= DIMENSION_MAX
            })
    }

    /// Écrit l'ouvrage.
    pub(super) fn ecrire(&self, w: &mut Writer) {
        let entiers = |w: &mut Writer, v: &[u32]| v.iter().for_each(|&x| w.varint(u64::from(x)));
        let signes = |w: &mut Writer, v: &[i32]| v.iter().for_each(|&x| w.svarint(i64::from(x)));
        w.string(&self.id);
        w.varint(self.ponts.len() as u64);
        for p in &self.ponts {
            w.varint(*p);
        }
        w.u8(self.zone);
        w.varint(self.axe.len() as u64);
        for p in &self.axe {
            signes(w, p);
        }
        w.varint(self.travees.len() as u64);
        entiers(w, &self.travees);
        w.varint(self.poutres.len() as u64);
        for p in &self.poutres {
            w.bytes(&p.appuis);
            entiers(w, &[p.largeur, p.hauteur]);
            w.u8(p.treillis.into());
            w.bytes(&p.teinte);
        }
        w.varint(self.piles.len() as u64);
        for p in &self.piles {
            w.bytes(&p.appuis);
            entiers(w, &p.haut);
            entiers(w, &p.bas);
            signes(w, &[p.fond]);
            entiers(w, &[p.fourche, p.ecart]);
            w.u8(p.treillis.into());
            w.bytes(&p.teinte);
        }
        w.varint(self.pylones.len() as u64);
        for p in &self.pylones {
            w.varint(p.appuis.len() as u64);
            w.bytes(&p.appuis);
            w.u8(p.sur_pile.into());
            w.varint(p.barres.len() as u64);
            for b in &p.barres {
                signes(w, &b.de);
                signes(w, &b.a);
                entiers(w, b.sections.as_flattened());
                b.miroir.iter().chain([&b.ronde]).for_each(|&x| w.u8(x.into()));
                w.bytes(&b.teinte);
            }
            w.u8(p.haubans.is_some().into());
            if let Some(h) = &p.haubans {
                w.bytes(&h.nombre);
                entiers(w, &[h.premier]);
                for v in [&h.pas, &h.tete, &h.ecart] {
                    entiers(w, v);
                }
                signes(w, &h.decalage);
                entiers(w, &[h.diametre]);
                w.bytes(&h.teinte);
            }
        }
        w.u8(self.suspension.is_some().into());
        if let Some(s) = &self.suspension {
            w.bytes(&s.pylones);
            w.bytes(&s.ancrages);
            signes(w, &[s.tete]);
            entiers(w, &[s.milieu, s.ecart, s.pas, s.diametres[0], s.diametres[1]]);
            w.bytes(&s.teinte);
        }
        w.varint(self.arcs.len() as u64);
        for a in &self.arcs {
            w.bytes(&a.appuis);
            signes(w, &a.altitudes);
            entiers(w, &a.epaisseurs);
            entiers(w, &a.largeurs);
            entiers(w, &[a.montants]);
            w.u8(a.treillis.into());
            w.bytes(&a.teinte);
        }
    }

    /// Lit un ouvrage ; refuse ce que [`GrandOuvrage::valide`] refuse.
    pub(super) fn lire(r: &mut Reader<'_>) -> Result<GrandOuvrage> {
        let o = GrandOuvrage {
            id: r.string()?,
            ponts: liste(r, Reader::varint)?,
            zone: r.u8()?,
            axe: liste(r, signes)?,
            travees: liste(r, |r| Ok(entiers::<1>(r)?[0]))?,
            poutres: liste(r, |r| {
                Ok(Poutre {
                    appuis: r.bytes()?,
                    largeur: entiers::<1>(r)?[0],
                    hauteur: entiers::<1>(r)?[0],
                    treillis: booleen(r)?,
                    teinte: r.bytes()?,
                })
            })?,
            piles: liste(r, |r| {
                Ok(Pile {
                    appuis: r.bytes()?,
                    haut: entiers(r)?,
                    bas: entiers(r)?,
                    fond: signes::<1>(r)?[0],
                    fourche: entiers::<1>(r)?[0],
                    ecart: entiers::<1>(r)?[0],
                    treillis: booleen(r)?,
                    teinte: r.bytes()?,
                })
            })?,
            pylones: liste(r, pylone)?,
            suspension: if booleen(r)? { Some(suspension(r)?) } else { None },
            arcs: liste(r, |r| {
                Ok(Arc {
                    appuis: r.bytes()?,
                    altitudes: signes(r)?,
                    epaisseurs: entiers(r)?,
                    largeurs: entiers(r)?,
                    montants: entiers::<1>(r)?[0],
                    treillis: booleen(r)?,
                    teinte: r.bytes()?,
                })
            })?,
        };
        if o.valide() { Ok(o) } else { Err(Invalid) }
    }
}

fn liste<'a, T>(r: &mut Reader<'a>, mut un: impl FnMut(&mut Reader<'a>) -> Result<T>) -> Result<Vec<T>> {
    let n = r.count()?;
    if n > PIECES_MAX {
        return Err(Invalid);
    }
    (0..n).map(|_| un(r)).collect()
}

fn entiers<const N: usize>(r: &mut Reader<'_>) -> Result<[u32; N]> {
    let mut v = [0; N];
    for x in &mut v {
        *x = u32::try_from(r.varint()?).map_err(|_| Invalid)?;
    }
    Ok(v)
}

fn signes<const N: usize>(r: &mut Reader<'_>) -> Result<[i32; N]> {
    let mut v = [0; N];
    for x in &mut v {
        *x = i32::try_from(r.svarint()?).map_err(|_| Invalid)?;
    }
    Ok(v)
}

fn booleen(r: &mut Reader<'_>) -> Result<bool> {
    match r.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(Invalid),
    }
}

fn pylone(r: &mut Reader<'_>) -> Result<Pylone> {
    Ok(Pylone {
        appuis: liste(r, Reader::u8)?,
        sur_pile: booleen(r)?,
        barres: liste(r, |r| {
            Ok(Barre {
                de: signes(r)?,
                a: signes(r)?,
                sections: [entiers(r)?, entiers(r)?],
                miroir: [booleen(r)?, booleen(r)?],
                ronde: booleen(r)?,
                teinte: r.bytes()?,
            })
        })?,
        haubans: if booleen(r)? {
            Some(Haubans {
                nombre: r.bytes()?,
                premier: entiers::<1>(r)?[0],
                pas: entiers(r)?,
                tete: entiers(r)?,
                ecart: entiers(r)?,
                decalage: signes(r)?,
                diametre: entiers::<1>(r)?[0],
                teinte: r.bytes()?,
            })
        } else {
            None
        },
    })
}

fn suspension(r: &mut Reader<'_>) -> Result<Suspension> {
    let (pylones, ancrages) = (r.bytes()?, r.bytes()?);
    let tete = signes::<1>(r)?[0];
    let [milieu, ecart, pas, cable, suspente] = entiers::<5>(r)?;
    Ok(Suspension { pylones, ancrages, tete, milieu, ecart, pas, diametres: [cable, suspente], teinte: r.bytes()? })
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Un ouvrage qui a de tout, tous les nombres différents : l'écriture et la lecture suivent
    /// le même ordre.
    pub fn complet(id: &str, ponts: &[u64]) -> GrandOuvrage {
        let barre = Barre {
            de: [1, -2, -3_000],
            a: [4, 5, 6_000],
            sections: [[101, 102], [103, 104]],
            miroir: [true, false],
            ronde: false,
            teinte: [1, 2, 3],
        };
        GrandOuvrage {
            id: id.into(),
            ponts: ponts.to_vec(),
            zone: 0,
            axe: vec![
                [15_300_000, 683_550_000, 2_500],
                [15_330_000, 683_590_000, 3_000],
                [15_330_000, 683_640_000, 2_600],
            ],
            travees: vec![20_000, 40_000, 25_000, 15_100],
            poutres: vec![Poutre { appuis: [1, 3], largeur: 2_310, hauteur: 350, treillis: true, teinte: [4, 5, 6] }],
            piles: vec![Pile {
                appuis: [1, 2],
                haut: [111, 112],
                bas: [113, 114],
                fond: -1_500,
                fourche: 115,
                ecart: 130,
                treillis: true,
                teinte: [7, 8, 9],
            }],
            pylones: vec![Pylone {
                appuis: vec![1, 2],
                sur_pile: true,
                barres: vec![barre, Barre { ronde: true, miroir: [false, true], ..barre }],
                haubans: Some(Haubans {
                    nombre: [12, 13],
                    premier: 116,
                    pas: [117, 118],
                    tete: [119, 120],
                    ecart: [0, 121],
                    decalage: [-131, 132],
                    diametre: 20,
                    teinte: [10, 11, 12],
                }),
            }],
            suspension: Some(Suspension {
                pylones: [1, 2],
                ancrages: [0, 3],
                tete: -6_200,
                milieu: 122,
                ecart: 123,
                pas: 124,
                diametres: [60, 8],
                teinte: [13, 14, 15],
            }),
            arcs: vec![Arc {
                appuis: [2, 4],
                altitudes: [-100, 2_200],
                epaisseurs: [125, 126],
                largeurs: [127, 128],
                montants: 129,
                treillis: false,
                teinte: [16, 17, 18],
            }],
        }
    }

    #[test]
    fn aller_retour() {
        let o = complet("iroise", &[83_297_306]);
        assert!(o.valide());
        assert!((o.longueur() - 100_000.0).abs() < 1e-6);
        let nu = GrandOuvrage {
            poutres: Vec::new(),
            piles: Vec::new(),
            pylones: Vec::new(),
            suspension: None,
            arcs: Vec::new(),
            ..o.clone()
        };
        for o in [o, nu] {
            let mut w = Writer::default();
            o.ecrire(&mut w);
            let mut r = Reader::new(&w.buf);
            assert_eq!(GrandOuvrage::lire(&mut r), Ok(o));
            assert_eq!(r.finish(), Ok(()));
        }
    }

    #[test]
    fn refus() {
        let faux: [fn(&mut GrandOuvrage); 17] = [
            |o| o.id = "Iroise".into(),
            |o| o.ponts.clear(),
            |o| o.ponts = vec![2, 1],
            |o| o.zone = 6,
            |o| o.axe.truncate(1),
            |o| o.axe[1] = o.axe[0],
            // Travées 3 % trop longues.
            |o| o.travees[0] += 3_000,
            |o| o.travees[0] = 0,
            // Un pylône à une culée ; un appui qui n'existe pas.
            |o| o.pylones[0].appuis = vec![0],
            |o| o.pylones[0].appuis = vec![4],
            |o| o.pylones[0].barres[0].a = o.pylones[0].barres[0].de,
            |o| o.suspension = o.suspension.map(|s| Suspension { ancrages: [1, 3], ..s }),
            // Deux poutres ou deux piles qui se chevauchent ; une pile à une culée.
            |o| o.poutres.push(Poutre { appuis: [2, 4], ..o.poutres[0] }),
            |o| o.piles.push(Pile { appuis: [2, 3], ..o.piles[0] }),
            |o| o.piles[0].appuis = [0, 2],
            |o| o.arcs[0].appuis = [2, 5],
            |o| o.arcs[0].altitudes = [100, 100],
        ];
        for (k, f) in faux.iter().enumerate() {
            let mut o = complet("iroise", &[1]);
            f(&mut o);
            assert!(!o.valide(), "cas {k}");
        }
    }
}
