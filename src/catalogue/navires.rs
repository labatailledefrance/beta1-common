//! Navires et engins de débarquement, ponts d'envol.

#[allow(unused_imports)]
use super::*;

/// Indice d'un type de navire dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdNavire(pub u16);

/// Type de navire compilé (UNITS.md, naval), version minimale : il navigue là où la mer
/// dépasse son tirant d'eau (G-02), porte des unités et des embarcations ; ni armes, ni
/// carburant, ni avions.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeNavire {
    /// Identifiant.
    pub id: String,
    /// Vitesse (m/s).
    pub vitesse: f32,
    /// Taux de virage (rad/s).
    pub virage: f32,
    /// Tirant d'eau (m) : il ne va pas là où la mer est moins profonde.
    pub tirant_eau: f32,
    /// Longueur hors tout (m).
    pub longueur: f32,
    /// Largeur (m).
    pub largeur: f32,
    /// Unités à pied à bord au plus.
    pub passagers: u16,
    /// Véhicules terrestres à bord au plus.
    pub vehicules: u16,
    /// Embarcations à bord au plus (radier), mises à l'eau par `Debarquer`.
    pub embarcations: u16,
    /// Engin de débarquement : il s'échoue sur l'estran pour débarquer ses unités, et se
    /// met à l'eau depuis le radier d'un autre navire.
    pub embarcation: bool,
    /// Portée du bruit de ses moteurs en marche (m) : les zombies qui l'entendent y vont.
    pub portee_bruit: f32,
    /// Engin de débarquement : durée d'un chargement bord à bord d'un navire (s).
    pub chargement: f32,
    /// Stocks qu'il porte au plus dans ses cales (kg) : d'un port à l'autre (D-03) ou, pour un engin de débarquement,
    /// d'un navire à la grève ; 0 : aucun.
    pub charge: f32,
    /// Pont d'envol, s'il en a un : des hélicoptères s'y posent et s'y ravitaillent.
    pub pont: Option<PontEnvol>,
}

/// Pont d'envol d'un navire : des spots d'appontage, un hélicoptère chacun.
#[derive(Debug, Clone, PartialEq)]
pub struct PontEnvol {
    /// Hauteur du pont au-dessus de la flottaison (m).
    pub hauteur: f32,
    /// Spots, dans l'ordre où ils se remplissent : écart au milieu du navire (m), vers
    /// l'avant et vers bâbord ; de 1 à [`MAX_SPOTS`], tous sur le pont.
    pub spots: Vec<[f32; 2]>,
    /// Catapultes et brins d'arrêt (porte-avions) : des avions embarqués s'y posent aussi
    /// ([`VoilureFixe::embarque`]), catapultés à l'envol.
    pub avions: bool,
}

/// Spots d'appontage d'un navire au plus.
pub const MAX_SPOTS: usize = 16;

impl TypeNavire {
    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer, _: &Contenu) {
        for v in [
            self.vitesse,
            self.virage,
            self.tirant_eau,
            self.longueur,
            self.largeur,
            self.portee_bruit,
            self.chargement,
            self.charge,
        ] {
            w.f32(v);
        }
        for v in [self.passagers, self.vehicules, self.embarcations] {
            w.u16(v);
        }
        w.u8(u8::from(self.embarcation));
        match &self.pont {
            None => w.u8(0),
            Some(p) => {
                w.u8(p.spots.len() as u8);
                w.f32(p.hauteur);
                for x in &p.spots {
                    w.f32(x[0]);
                    w.f32(x[1]);
                }
                w.u8(u8::from(p.avions));
            }
        }
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; il désigne des objets déjà lus.
    pub(super) fn lire(r: &mut Reader<'_>, _: &Contenu, id: String) -> Result<TypeNavire> {
        let mut f = [0.0f32; 8];
        for v in &mut f {
            *v = fini(r)?;
        }
        let [vitesse, virage, tirant_eau, longueur, largeur, portee_bruit, chargement, charge] = f;
        let (passagers, vehicules, embarcations) = (r.u16()?, r.u16()?, r.u16()?);
        let embarcation = match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err(Invalid),
        };
        if vitesse <= 0.0
            || virage <= 0.0
            || tirant_eau < 0.0
            || longueur <= 0.0
            || largeur <= 0.0
            || portee_bruit < 0.0
            || chargement < 0.0
            || charge < 0.0
            || (!embarcation && chargement > 0.0)
        {
            return Err(Invalid);
        }
        let pont = match r.u8()? {
            0 => None,
            k if usize::from(k) <= MAX_SPOTS => {
                let hauteur = fini(r)?;
                let mut spots = Vec::with_capacity(usize::from(k));
                for _ in 0..k {
                    let x = [fini(r)?, fini(r)?];
                    if x[0].abs() > longueur / 2.0 || x[1].abs() > largeur / 2.0 {
                        return Err(Invalid);
                    }
                    spots.push(x);
                }
                if hauteur <= 0.0 {
                    return Err(Invalid);
                }
                let avions = match r.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(Invalid),
                };
                Some(PontEnvol { hauteur, spots, avions })
            }
            _ => return Err(Invalid),
        };
        Ok(TypeNavire {
            id,
            vitesse,
            virage,
            tirant_eau,
            longueur,
            largeur,
            passagers,
            vehicules,
            embarcations,
            embarcation,
            portee_bruit,
            chargement,
            charge,
            pont,
        })
    }
}
