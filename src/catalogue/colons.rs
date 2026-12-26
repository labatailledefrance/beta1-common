//! Règles des colons (A-14, A-15), et leur encodage dans le catalogue.

use super::{Contenu, IdRessource, fini, ressource};
use crate::codec::{Invalid, Reader, Result, Writer};

/// Règles des colons (A-15) : où ils logent, ce qu'ils mangent, comment ils arrivent. Le reste de leur
/// vie (faim, soif, froid, maladie) suit les règles de santé des soldats
/// ([`ReglesSante`](super::ReglesSante)).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReglesColons {
    /// Vivres qu'ils consomment (les soldats ont leurs rations).
    pub vivres: IdRessource,
    /// Vivres mangés quand la faim passe le seuil, dans l'unité de la ressource, plus de 0.
    pub repas: f32,
    /// Plancher d'un logement par colon (m², [`crate::batiment::logement`]), plus de 0.
    pub surface: f32,
    /// Distance où l'on cherche des logements autour du point choisi (m), dans ]0, 3 000].
    pub rayon: f32,
    /// Colons qu'un navire débarque par minute, plus de 0.
    pub debit: f32,
    /// Vitesse de marche jusqu'au logement (m/s), plus de 0.
    pub marche: f32,
    /// Longueur d'un trajet par rapport à la ligne droite, au moins 1.
    pub detour: f32,
    /// Ce que la faim ou la soif, à son comble, ajoute au risque de tomber malade.
    pub privation: f32,
    /// Distance où une unité secourt une poche de survivants, d'elle à leur porte (m), plus de 0 (A-10).
    pub secours: f32,
    /// Une poche alerte quand son stock ne dure plus que cela (s).
    pub preavis: f32,
    /// Colons par place, au plus, quand on n'a nulle part ailleurs où aller : on se serre, au moins 1.
    pub entassement: f32,
    /// Risque sanitaire d'un logement qui a deux fois plus de colons que de places (A-17).
    pub risque_entassement: f32,
    /// Part de malades dans une commune, dans ]0, 1], à laquelle une alerte le dit.
    pub alerte_malades: f32,
    /// Distance où l'on va travailler, de chez soi au lieu (m), dans ]0, 5 000] (A-15).
    pub embauche: f32,
    /// Ce que vaut, au travail, qui n'est pas du métier : part de ce que fait un colon qui en est, dans [0, 1].
    pub novice: f32,
    /// Allure qu'un site gagne quand des gens du métier tiennent tous ses postes, en parts de celle que donne juste sa
    /// garnison ; au prorata s'il en manque.
    pub plein_emploi: f32,
}

/// Rayon d'installation au plus (m) : le serveur lit les tiles qu'il touche.
const RAYON_MAX: f32 = 3_000.0;
/// Trajet au plus de chez soi au travail (m) : une heure à pied.
const TRAJET_MAX: f32 = 5_000.0;

impl ReglesColons {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.u16(self.vivres.0);
        for x in [
            self.repas,
            self.surface,
            self.rayon,
            self.debit,
            self.marche,
            self.detour,
            self.privation,
            self.secours,
            self.preavis,
            self.entassement,
            self.risque_entassement,
            self.alerte_malades,
            self.embauche,
            self.novice,
            self.plein_emploi,
        ] {
            w.f32(x);
        }
    }

    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu) -> Result<ReglesColons> {
        let x = ReglesColons {
            vivres: ressource(r, c)?,
            repas: fini(r)?,
            surface: fini(r)?,
            rayon: fini(r)?,
            debit: fini(r)?,
            marche: fini(r)?,
            detour: fini(r)?,
            privation: fini(r)?,
            secours: fini(r)?,
            preavis: fini(r)?,
            entassement: fini(r)?,
            risque_entassement: fini(r)?,
            alerte_malades: fini(r)?,
            embauche: fini(r)?,
            novice: fini(r)?,
            plein_emploi: fini(r)?,
        };
        let positifs = [x.repas, x.surface, x.rayon, x.debit, x.marche, x.secours].iter().all(|v| *v > 0.0);
        let valide = positifs && x.rayon <= RAYON_MAX && x.detour >= 1.0 && x.privation >= 0.0 && x.preavis >= 0.0;
        let hygiene = x.entassement >= 1.0 && x.risque_entassement >= 0.0 && x.alerte_malades > 0.0;
        let trajet = x.embauche > 0.0 && x.embauche <= TRAJET_MAX;
        let travail = trajet && (0.0..=1.0).contains(&x.novice) && x.plein_emploi >= 0.0;
        if valide && hygiene && travail && x.alerte_malades <= 1.0 { Ok(x) } else { Err(Invalid) }
    }
}
