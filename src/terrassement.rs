//! Fossés et talus du génie (B-05) : la forme qu'ils donnent au relief.
//!
//! Comme un cratère, un terrassement n'est ni stocké ni transmis nœud par nœud : la **recette** suffit, celle de toute
//! construction (type, centre, cap). Le client en tire le relief qu'il dessine ; le serveur, les cases qu'il ferme,
//! celles de son emprise.
//!
//! En travers, un trapèze : les flancs montent ou descendent sur leur largeur, puis le fond ou la crête est plat. En
//! long, les flancs des bouts débordent de l'emprise : deux éléments accolés n'ont pas de marche entre eux, une ligne
//! est un seul fossé.

use crate::catalogue::TypeConstruction;
use crate::emprise::Emprise;
use crate::geo::Pos;

/// Dénivelé (m) que donne au sol, en `p`, un élément du type `t` posé sur `e` : négatif dans un fossé ; nul hors de son
/// [`etendue`], ou si ce n'est pas un terrassement.
pub fn denivele(t: &TypeConstruction, e: &Emprise, p: Pos) -> f32 {
    let Some(x) = t.terrassement else { return 0.0 };
    let [long, travers] = e.repere(p).map(f32::abs);
    let au_flanc = (e.demi[1] - travers).min(e.demi[0] + x.flanc - long);
    let z = t.hauteur * (au_flanc / x.flanc).clamp(0.0, 1.0);
    if x.creuse { -z } else { z }
}

/// Ce que couvre un élément du type `t` posé sur `e`, flancs des bouts compris ; `None` : ce n'est pas un terrassement.
pub fn etendue(t: &TypeConstruction, e: &Emprise) -> Option<Emprise> {
    let x = t.terrassement?;
    Some(Emprise { demi: [e.demi[0] + x.flanc, e.demi[1]], ..*e })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::{Categorie, IdUnite, Obstacle, Solidite, Terrassement};
    use crate::geo::TileId;

    const ICI: Pos = Pos { tile: TileId { ix: 146, iy: 6837 }, local: [0.0, 0.0] };

    /// Six mètres de long, quatre de large, deux de haut ; des flancs d'un mètre.
    fn element(creuse: bool) -> TypeConstruction {
        TypeConstruction {
            id: "essai".into(),
            categorie: Categorie::Defenses,
            longueur: 6.0,
            largeur: 4.0,
            hauteur: 2.0,
            niveaux: 1,
            cout: vec![],
            batisseurs: vec![IdUnite(0)],
            regiments: vec![],
            batisseurs_min: 1,
            levage: false,
            duree: 60.0,
            remblai: 0.0,
            portee_materiaux: 0.0,
            franchissable: false,
            terrassement: Some(Terrassement { creuse, flanc: 1.0 }),
            pont: None,
            piste: None,
            emplacement: None,
            hopital: None,
            logement: None,
            atelier: None,
            poste: None,
            electrique: None,
            traitement: None,
            remise: None,
            solidite: Solidite { points: 1.0, seuils: [1.0, 2.0], demontage: 0.5, recuperation: 0.0, feu: 0.0 },
            obstacle: Obstacle { cout: 40, traversee: None, porte: false },
            depot: None,
        }
    }

    #[test]
    fn un_trapeze_en_travers() {
        let (fosse, talus) = (element(true), element(false));
        let e = Emprise::de(&fosse, ICI, 0);
        let z = |t: &TypeConstruction, x: f32, y: f32| denivele(t, &e, ICI.offset([x, y]));
        assert_eq!([0.0, 0.9, 1.5, 2.0, 3.0].map(|y| z(&fosse, 0.0, y)), [-2.0, -2.0, -1.0, 0.0, 0.0]);
        assert_eq!([0.0, 0.9, 1.5, 2.0, 3.0].map(|y| z(&talus, 0.0, -y)), [2.0, 2.0, 1.0, 0.0, 0.0]);
        // Les flancs des bouts débordent de l'emprise, et s'arrêtent à l'étendue.
        assert_eq!([3.0, 3.5, 4.0, 5.0].map(|x| z(&fosse, x, 0.0)), [-2.0, -1.0, 0.0, 0.0]);
        assert_eq!(etendue(&fosse, &e).unwrap().demi, [4.0, 2.0]);
        let mur = TypeConstruction { terrassement: None, ..fosse };
        assert_eq!((z(&mur, 0.0, 0.0), etendue(&mur, &e)), (0.0, None));
    }

    #[test]
    fn deux_elements_accoles_font_un_seul_fosse() {
        let t = element(true);
        // Un quart de tour : l'axe vers le nord.
        let [a, b] = [0.0, 6.0].map(|y| Emprise::de(&t, ICI.offset([0.0, y]), 64));
        for k in 0..60 {
            let p = ICI.offset([0.0, k as f32 / 10.0]);
            let z = denivele(&t, &a, p).min(denivele(&t, &b, p));
            assert!((z + 2.0).abs() < 1e-3, "une marche à {} m : {z}", k as f32 / 10.0);
        }
    }

    #[test]
    fn un_talus_cache_ce_qu_un_fosse_laisse_voir() {
        assert!(element(false).coupe_la_vue(0));
        assert!(!element(true).coupe_la_vue(0));
        let bas = TypeConstruction { hauteur: 1.2, terrassement: None, ..element(false) };
        assert_eq!([0, 1].map(|n| bas.coupe_la_vue(n)), [false, true]);
    }
}
