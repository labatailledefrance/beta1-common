//! Bombes, obus, roquettes et missiles du catalogue (G-05) : leur vol, leur explosion, leur
//! charge nucléaire ; leur encodage dans le catalogue envoyé au handshake.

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
    /// ([`TypeUnite::guidage`]).
    pub precision: f32,
    /// Écart de l'impact au point visé, au plus (m), sans JTAC : au moins la précision.
    pub ecart_sans_guidage: f32,
    /// Rendement de sa charge (kg d'équivalent TNT, [`TypeBombe::explosion`]) ; 0 : charge nucléaire.
    pub rendement: f32,
    /// Rayon de ses éclats (m), qui blessent les humains à découvert ; 0 : sans éclats.
    pub rayon_eclats: f32,
    /// Chance que ses éclats touchent la tête d'un zombie au point d'impact (0 à 1), de moins en
    /// moins jusqu'au bord de leur rayon (G-05).
    pub tete_eclats: f32,
    /// Rayon où elle allume la végétation (m) ; 0 : elle n'allume rien.
    pub rayon_feu: f32,
    /// Portée du bruit de l'explosion (m) : les zombies qui l'entendent y vont.
    pub portee_bruit: f32,
    /// Charge nucléaire (G-05) : à la place du rendement, une explosion aérienne au-dessus de
    /// chaque point visé, dont le serveur tire feux, dégâts et victimes.
    pub nucleaire: Option<ChargeNucleaire>,
}

/// Têtes au plus d'un missile à têtes multiples (MIRV).
pub const MAX_TETES: usize = 16;

/// Charge nucléaire d'une bombe ou d'un missile (G-05) : explosion aérienne.
#[derive(Debug, Clone, PartialEq)]
pub struct ChargeNucleaire {
    /// Rendement d'une tête (kt), dans ]0, 1000].
    pub kt: f32,
    /// Hauteur de l'explosion au-dessus du sol (m), dans [0, 5000].
    pub hauteur: f32,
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
    for v in [b.portee_largage, b.vitesse, b.precision, b.rendement, b.rayon_eclats, b.rayon_feu, b.portee_bruit] {
        w.f32(v);
    }
    w.f32(b.ecart_sans_guidage);
    w.f32(b.tete_eclats);
    match &b.nucleaire {
        None => w.u8(0),
        Some(n) => {
            w.u8(n.tetes);
            w.f32(n.kt);
            w.f32(n.hauteur);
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
}

/// Lit une bombe d'identifiant `id`.
pub(super) fn lire(r: &mut Reader<'_>, c: &super::Contenu, id: String) -> Result<TypeBombe> {
    let munition = ressource(r, c)?;
    let (portee_largage, vitesse, precision) = (fini(r)?, fini(r)?, fini(r)?);
    let (rendement, rayon_eclats, rayon_feu, portee_bruit) = (fini(r)?, fini(r)?, fini(r)?, fini(r)?);
    let (ecart_sans_guidage, tete_eclats) = (fini(r)?, fini(r)?);
    let nucleaire = match r.u8()? {
        0 => None,
        tetes if usize::from(tetes) <= MAX_TETES => {
            let (kt, hauteur) = (fini(r)?, fini(r)?);
            if !(kt > 0.0 && kt <= 1000.0 && (0.0..=5000.0).contains(&hauteur)) {
                return Err(Invalid);
            }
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
            Some(ChargeNucleaire { kt, hauteur, tetes, balistique })
        }
        _ => return Err(Invalid),
    };
    // Plusieurs têtes : un missile balistique seulement (un avion vise un point).
    if nucleaire.as_ref().is_some_and(|n| n.tetes > 1 && n.balistique.is_none()) {
        return Err(Invalid);
    }
    let valide = portee_largage > 0.0
        && vitesse > 0.0
        && ecart_sans_guidage >= precision
        && (0.0..=1.0e6).contains(&rendement)
        && (rendement > 0.0) != nucleaire.is_some()
        && [precision, rayon_eclats, rayon_feu, portee_bruit].iter().all(|&x| x >= 0.0)
        && (0.0..=1.0).contains(&tete_eclats);
    if !valide {
        return Err(Invalid);
    }
    Ok(TypeBombe {
        id,
        munition,
        portee_largage,
        vitesse,
        precision,
        ecart_sans_guidage,
        rendement,
        rayon_eclats,
        tete_eclats,
        rayon_feu,
        portee_bruit,
        nucleaire,
    })
}
