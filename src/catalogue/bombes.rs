//! Bombes, obus, roquettes et missiles du catalogue (G-05) : leur vol, leur **charge** (ce que
//! fait leur explosion), l'arme nucléaire ; leur encodage dans le catalogue envoyé au handshake.
//!
//! Une explosion est une explosion : sa charge dit tout ce qu'elle fait, en parties que chaque
//! domaine lit pour lui : le souffle toujours ([`Charge::loi`]), et s'il y a lieu ses éclats, sa
//! part incendiaire, son éclair nucléaire, son cratère.
//!
//! Un largage d'eau ou de retardant (A-06) vole comme une bombe et n'explose pas : sans rendement, il
//! mouille son point d'impact ([`TypeBombe::eau`]).

use super::feu::{LargageEau, ecrire_option, lire_option};
use super::{IdRessource, IdUnite, fini, ressource};
use crate::codec::{Invalid, Reader, Result, Writer};

/// Indice d'une bombe dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdBombe(pub u16);

/// Bombe guidée compilée (aéronefs, axe de frappe), obus, roquette ou missile : larguée ou
/// tirée sur un point, elle y vole et y explose (G-05). Mètres, secondes.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeBombe {
    /// Identifiant.
    pub id: String,
    /// Munition.
    pub munition: IdRessource,
    /// Distance au point visé sous laquelle l'aéronef la largue (m).
    pub portee_largage: f32,
    /// Vitesse moyenne de son vol, du largage à l'impact (m/s).
    pub vitesse: f32,
    /// Écart de l'impact au point visé, au plus (m), quand un JTAC guide la frappe
    /// ([`TypeUnite::guidage`](crate::catalogue::TypeUnite::guidage)).
    pub precision: f32,
    /// Écart de l'impact au point visé, au plus (m), sans JTAC : au moins la précision.
    pub ecart_sans_guidage: f32,
    /// Sa charge : ce que fait son explosion (une par tête).
    pub charge: Charge,
    /// Arme nucléaire (G-05, H-04) : têtes, tir balistique ; sa charge est nucléaire.
    pub nucleaire: Option<ArmeNucleaire>,
    /// Eau ou retardant (A-06) : elle n'explose pas, sa charge est nulle.
    pub eau: Option<LargageEau>,
}

impl TypeBombe {
    /// Quantité de munition qu'elle prend au dépôt (unité de la ressource) : une bombe, ou ses litres.
    pub fn quantite(&self) -> f32 {
        self.eau.map_or(1.0, |e| e.litres)
    }
}

/// Charge d'une arme (G-05) : ce que fait son explosion, pour chaque domaine qui la subit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Charge {
    /// Rendement (kg d'équivalent TNT), dans ]0, 10¹²] ; 0 pour de l'eau ([`TypeBombe::eau`]).
    pub rendement: f32,
    /// Hauteur de l'explosion au-dessus du sol (m), dans [0, 5000] ; 0 : au sol.
    pub hauteur: f32,
    /// Portée de son bruit (m) : les zombies qui l'entendent y vont.
    pub bruit: f32,
    /// Ses éclats, s'il en a.
    pub eclats: Option<Eclats>,
    /// Rayon où elle allume la végétation (m), si elle est incendiaire.
    pub incendiaire: Option<f32>,
    /// Rayon du cratère qu'elle laisse (m), si elle explose au sol (B-05).
    pub cratere: Option<f32>,
    /// Nucléaire : la moitié environ de son rendement dans le souffle, le tiers en chaleur
    /// (éclair, fluence) ; chimique sinon, tout dans le souffle.
    pub nucleaire: bool,
}

/// Éclats d'une charge (G-05) : ils blessent les humains à découvert et peuvent toucher la tête
/// des zombies, de moins en moins jusqu'au bord de leur rayon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eclats {
    /// Rayon (m).
    pub rayon: f32,
    /// Chance de toucher la tête d'un zombie au point d'impact, dans [0, 1].
    pub tete: f32,
}

impl Charge {
    /// Ni éclats, ni part incendiaire, ni cratère, ni éclair.
    fn sans_effet(&self) -> bool {
        self.eclats.is_none() && self.incendiaire.is_none() && self.cratere.is_none() && !self.nucleaire
    }
}

/// Têtes au plus d'un missile à têtes multiples (MIRV).
pub const MAX_TETES: usize = 16;

/// Arme nucléaire (G-05, H-04) : ce qui la distingue d'une autre, hors de sa charge.
#[derive(Debug, Clone, PartialEq)]
pub struct ArmeNucleaire {
    /// Têtes, de 1 à [`MAX_TETES`] : une cible chacune, choisie par le joueur (MIRV).
    pub tetes: u8,
    /// Missile balistique tiré d'un SNLE ; `None` : tiré d'un avion, comme une bombe.
    pub balistique: Option<Balistique>,
}

/// Missile balistique d'un SNLE (G-05, H-04) : l'ordre, une fois le vote acquis, est transmis
/// par le CTM, puis le missile vole un temps fixe, quelle que soit la cible ; un tir ordonné
/// part même si le CTM tombe entre-temps.
#[derive(Debug, Clone, PartialEq)]
pub struct Balistique {
    /// Durée de la transmission de l'ordre (s).
    pub transmission: f32,
    /// Durée du vol (s).
    pub vol: f32,
    /// Écart entre l'arrivée de deux têtes (s).
    pub ecart_tetes: f32,
    /// Ce qu'il faut au CTM pour émettre.
    pub ctm: ReglesCtm,
}

/// Ce qu'il faut au CTM (lieu de catégorie `ctm`) pour transmettre un ordre de tir : une
/// garnison du génie dans son emprise, et du carburant pour ses groupes électrogènes, pris à
/// un dépôt de l'emprise (l'électricité régionale n'est pas simulée).
#[derive(Debug, Clone, PartialEq)]
pub struct ReglesCtm {
    /// Rayon de l'emprise autour du lieu (m).
    pub rayon: f32,
    /// Garnison : au moins ce nombre d'unités de `unites` dans l'emprise.
    pub garnison: u16,
    /// Types d'unités qui comptent pour la garnison (le génie), strictement croissants.
    pub unites: Vec<IdUnite>,
    /// Carburant des groupes électrogènes.
    pub carburant: IdRessource,
    /// Carburant consommé par une transmission (unité de la ressource).
    pub consommation: f32,
}

/// Écrit une bombe (après son identifiant, écrit par l'appelant).
pub(super) fn ecrire(w: &mut Writer, b: &TypeBombe) {
    w.u16(b.munition.0);
    let c = &b.charge;
    let (eclats, tete) = c.eclats.map_or((0.0, 0.0), |e| (e.rayon, e.tete));
    for v in [b.portee_largage, b.vitesse, b.precision, b.ecart_sans_guidage, c.rendement, c.hauteur, c.bruit] {
        w.f32(v);
    }
    for v in [eclats, tete, c.incendiaire.unwrap_or(0.0), c.cratere.unwrap_or(0.0)] {
        w.f32(v);
    }
    w.u8(u8::from(c.nucleaire));
    match &b.nucleaire {
        None => w.u8(0),
        Some(n) => {
            w.u8(n.tetes);
            match &n.balistique {
                None => w.u8(0),
                Some(x) => {
                    w.u8(1);
                    for v in [x.transmission, x.vol, x.ecart_tetes, x.ctm.rayon, x.ctm.consommation] {
                        w.f32(v);
                    }
                    w.u16(x.ctm.garnison);
                    w.u16(x.ctm.carburant.0);
                    w.varint(x.ctm.unites.len() as u64);
                    for u in &x.ctm.unites {
                        w.u16(u.0);
                    }
                }
            }
        }
    }
    ecrire_option(w, b.eau.as_ref(), LargageEau::ecrire);
}

/// Lit une bombe d'identifiant `id`.
pub(super) fn lire(r: &mut Reader<'_>, c: &super::Contenu, id: String) -> Result<TypeBombe> {
    let munition = ressource(r, c)?;
    let (portee_largage, vitesse, precision, ecart_sans_guidage) = (fini(r)?, fini(r)?, fini(r)?, fini(r)?);
    let (rendement, hauteur, bruit) = (fini(r)?, fini(r)?, fini(r)?);
    let (eclats, tete, incendiaire, cratere) = (fini(r)?, fini(r)?, fini(r)?, fini(r)?);
    let charge = Charge {
        rendement,
        hauteur,
        bruit,
        eclats: (eclats > 0.0).then_some(Eclats { rayon: eclats, tete }),
        incendiaire: (incendiaire > 0.0).then_some(incendiaire),
        cratere: (cratere > 0.0).then_some(cratere),
        nucleaire: match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err(Invalid),
        },
    };
    let nucleaire = match r.u8()? {
        0 => None,
        tetes if usize::from(tetes) <= MAX_TETES => {
            let balistique = match r.u8()? {
                0 => None,
                1 => {
                    let (transmission, vol, ecart_tetes) = (fini(r)?, fini(r)?, fini(r)?);
                    let (rayon, consommation) = (fini(r)?, fini(r)?);
                    let garnison = r.u16()?;
                    let carburant = ressource(r, c)?;
                    let k = r.count()?;
                    let mut unites: Vec<IdUnite> = Vec::with_capacity(k / 2);
                    for _ in 0..k {
                        let u = IdUnite(r.u16()?);
                        // Bornes vérifiées une fois les unités lues.
                        if unites.last().is_some_and(|p| *p >= u) {
                            return Err(Invalid);
                        }
                        unites.push(u);
                    }
                    if [transmission, ecart_tetes, consommation].iter().any(|&x| x < 0.0)
                        || vol.min(rayon) <= 0.0
                        || (garnison > 0 && unites.is_empty())
                    {
                        return Err(Invalid);
                    }
                    Some(Balistique {
                        transmission,
                        vol,
                        ecart_tetes,
                        ctm: ReglesCtm { rayon, garnison, unites, carburant, consommation },
                    })
                }
                _ => return Err(Invalid),
            };
            Some(ArmeNucleaire { tetes, balistique })
        }
        _ => return Err(Invalid),
    };
    // Plusieurs têtes : un missile balistique seulement (un avion vise un point).
    if nucleaire.as_ref().is_some_and(|n| n.tetes > 1 && n.balistique.is_none()) {
        return Err(Invalid);
    }
    let eau = lire_option(r, LargageEau::lire)?;
    // De l'eau n'a aucun effet d'une explosion ; tout le reste a un rendement.
    let inerte = rendement == 0.0 && hauteur == 0.0 && bruit == 0.0 && charge.sans_effet();
    let rendement_valide = if eau.is_some() { inerte } else { rendement > 0.0 && rendement <= 1.0e12 };
    let valide = portee_largage > 0.0
        && vitesse > 0.0
        && ecart_sans_guidage >= precision
        && rendement_valide
        && (0.0..=5000.0).contains(&hauteur)
        && [precision, eclats, incendiaire, cratere, bruit].iter().all(|&x| x >= 0.0)
        && (0.0..=1.0).contains(&tete)
        && charge.nucleaire == nucleaire.is_some();
    if !valide {
        return Err(Invalid);
    }
    Ok(TypeBombe { id, munition, portee_largage, vitesse, precision, ecart_sans_guidage, charge, nucleaire, eau })
}
