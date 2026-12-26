//! Bâtiment contenant (B-02) : porte et capacité, calculées de la même façon par le
//! serveur et le client depuis la section des bâtiments d'une tile.
//!
//! Un bâtiment est un contenant, comme un véhicule : les humains y entrent par sa
//! **porte** (une seule, rangée par la chaîne, P-08), jusqu'à sa **capacité**, qui
//! dépend de son emprise et de son nombre d'étages. Une construction légère (abri,
//! hangar ouvert) ou un bâtiment sans porte ne s'occupe pas.
//!
//! Sa **barre de vie** se compte en part perdue, sur 255 ; ce qu'on en voit va par degrés ([`etat`]).

use crate::protocol::{BATIMENT_EFFONDRE, BATIMENT_EVENTRE, BATIMENT_INTACT, BATIMENT_VITRES};
use crate::tile::codes::USAGE_RESIDENTIEL;
use crate::tile::sections::Building;

/// Surface par occupant et par étage (m²) : des soldats qui s'abritent, serrés.
pub const SURFACE_PAR_OCCUPANT: f32 = 4.0;
/// Hauteur d'un étage (m), quand la BD TOPO ne donne que la hauteur.
pub const ETAGE: f32 = 3.0;
/// Barre de vie perdue (sur 255) dès laquelle les vitres sont soufflées.
pub const PERTE_VITRES: u8 = 64;
/// Barre de vie perdue (sur 255) dès laquelle le toit et les façades sont éventrés.
pub const PERTE_EVENTRE: u8 = 128;

/// Barre de vie perdue (sur 255) d'une part de dégâts, dans [0, 1].
pub fn perte(part: f64) -> u8 {
    (part * 255.0).round() as u8
}

/// Ce qu'on voit d'un bâtiment qui a perdu `perte` de sa barre de vie : d'intact à effondré.
pub fn etat(perte: u8) -> u8 {
    match perte {
        u8::MAX => BATIMENT_EFFONDRE,
        PERTE_EVENTRE.. => BATIMENT_EVENTRE,
        PERTE_VITRES.. => BATIMENT_VITRES,
        _ => BATIMENT_INTACT,
    }
}

/// Aire d'un anneau (m²).
pub fn aire(r: &[[f32; 2]]) -> f32 {
    let n = r.len();
    ((0..n).map(|k| r[k][0] * r[(k + 1) % n][1] - r[(k + 1) % n][0] * r[k][1]).sum::<f32>() / 2.0).abs()
}

/// Aire de l'emprise extérieure d'un bâtiment (m²).
pub fn emprise(b: &Building) -> f32 {
    b.polygons.iter().filter_map(|p| p.first()).map(|r| aire(r)).sum()
}

/// Point de la porte (repère de la tile) : arête `door.0` parmi les arêtes des anneaux
/// extérieurs dans l'ordre stocké, abscisse `door.1` en huitièmes de m (chaîne, P-08).
pub fn point_de_porte(b: &Building) -> Option<[f32; 2]> {
    let (arete, abscisse) = b.door?;
    let mut k = 0u32;
    for poly in &b.polygons {
        let ext = poly.first()?;
        let n = ext.len() as u32;
        if arete < k + n {
            let i = (arete - k) as usize;
            let (a, c) = (ext[i], ext[(i + 1) % ext.len()]);
            let l = (c[0] - a[0]).hypot(c[1] - a[1]).max(1e-3);
            let s = (abscisse as f32 / 8.0 / l).clamp(0.0, 1.0);
            return Some([a[0] + (c[0] - a[0]) * s, a[1] + (c[1] - a[1]) * s]);
        }
        k += n;
    }
    None
}

/// Étages : ceux de la BD TOPO, sinon déduits de la hauteur, sinon un.
pub fn etages(b: &Building) -> u32 {
    if let Some(e) = b.floors.filter(|e| *e > 0) {
        return e;
    }
    b.height_dm.map_or(1, |h| ((h as f32 / 10.0 / ETAGE).round() as u32).max(1))
}

/// Hauteur (m) : celle de la BD TOPO, sinon celle de ses étages.
pub fn hauteur(b: &Building) -> f32 {
    b.height_dm.map_or(etages(b) as f32 * ETAGE, |h| h as f32 / 10.0)
}

/// Le bâtiment peut s'occuper : une porte, et pas une construction légère.
pub fn occupable(b: &Building) -> bool {
    !b.light && b.door.is_some()
}

/// Occupants au plus : emprise × étages ÷ [`SURFACE_PAR_OCCUPANT`], au moins un.
pub fn capacite(b: &Building) -> u32 {
    ((emprise(b) * etages(b) as f32 / SURFACE_PAR_OCCUPANT) as u32).max(1)
}

/// Colons qu'un bâtiment loge (A-15), à `surface` m² de plancher chacun : un bâtiment occupable,
/// résidentiel ou qui a des logements ; 0 pour les autres. Un logement trop petit en loge un.
pub fn logement(b: &Building, surface: f32) -> u32 {
    let habitable =
        b.usage1 == USAGE_RESIDENTIEL || b.usage2 == USAGE_RESIDENTIEL || b.dwellings.is_some_and(|n| n > 0);
    if !occupable(b) || !habitable {
        return 0;
    }
    ((emprise(b) * etages(b) as f32 / surface) as u32).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn maison() -> Building {
        Building {
            id: 1,
            nature: 0,
            usage1: 0,
            usage2: 0,
            light: false,
            height_dm: Some(65),
            floors: None,
            dwellings: None,
            roof_dm: None,
            materials: None,
            // Deuxième arête (de (10, 0) à (10, 8)), à 4 m de son début.
            door: Some((1, 32)),
            polygons: vec![vec![vec![[0.0, 0.0], [10.0, 0.0], [10.0, 8.0], [0.0, 8.0]]]],
        }
    }

    #[test]
    fn degres_de_degats() {
        let vus = [0.0, 0.2, 0.25, 0.49, 0.5, 0.99, 1.0].map(|part| etat(perte(part)));
        assert_eq!(vus, [0, 0, 1, 1, 2, 2, 3]);
    }

    #[test]
    fn porte_et_capacite() {
        let b = maison();
        assert_eq!(emprise(&b), 80.0);
        assert_eq!(point_de_porte(&b), Some([10.0, 4.0]));
        // 6,5 m : deux étages ; 80 m² × 2 ÷ 4.
        assert_eq!(etages(&b), 2);
        assert_eq!(capacite(&b), 40);
        assert!(occupable(&b));
        let abri = Building { light: true, ..maison() };
        assert!(!occupable(&abri));
        let sans_porte = Building { door: None, ..maison() };
        assert!(!occupable(&sans_porte));
        let trois = Building { floors: Some(3), ..maison() };
        assert_eq!(capacite(&trois), 60);
        assert_eq!((hauteur(&b), hauteur(&Building { height_dm: None, ..trois })), (6.5, 9.0));
    }

    #[test]
    fn logements_des_colons() {
        // 160 m² de plancher, à 35 m² chacun ; un studio en loge un.
        let b = maison();
        assert_eq!((logement(&b, 35.0), logement(&b, 500.0)), (4, 1));
        // Une boutique ne loge personne, sauf si elle a des logements ou que l'étage est habité.
        let boutique = Building { usage1: 3, usage2: 255, ..maison() };
        assert_eq!(logement(&boutique, 35.0), 0);
        assert_eq!(logement(&Building { dwellings: Some(2), ..boutique.clone() }, 35.0), 4);
        assert_eq!(logement(&Building { usage2: USAGE_RESIDENTIEL, ..boutique.clone() }, 35.0), 4);
        assert_eq!(logement(&Building { dwellings: Some(0), ..boutique }, 35.0), 0);
        assert_eq!(logement(&Building { light: true, ..maison() }, 35.0), 0);
    }
}
