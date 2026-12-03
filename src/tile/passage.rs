//! Passage des cases de 2 m d'une tile (règles de P-26) : qui y passe, ce qui coupe la
//! vue, où l'on bâtit.
//!
//! Le serveur s'en sert pour simuler ; le client et l'éditeur de scénario, pour montrer
//! d'avance ce que le serveur refusera (fantôme d'une construction, construction du
//! scénario sur une case occupée). Une seule définition, comme l'[emprise](crate::emprise).

use super::codes::{OCC_SALT, OCC_SEA, OCC_WATER};
use super::sections::{BITMAP_LEN, Bitmap, CELLS};

/// Un piéton (humain, unité à pied) passe.
pub const P_PIETON: u8 = 1;
/// Un zombie passe (partout sauf dans le bâti : il entre dans l'eau et sur l'estran).
pub const P_ZOMBIE: u8 = 2;
/// Bâti ou obstacle : personne ne passe, la vue est coupée.
pub const P_BATI: u8 = 4;
/// Eau (mer, cours d'eau, plan d'eau) : déplacement ralenti.
pub const P_EAU: u8 = 8;

/// Passage de chaque case (bits `P_*`), indice `j * 500 + i`, j = 0 au sud, depuis
/// l'occupation du sol, les cases franchissables (section `Passable` ; toutes sans elle)
/// et les cases exclues de la zone accessible (section `Zone`).
pub fn calculer(occupation: &[u8], franchissable: Option<&Bitmap>, exclues: Option<&Bitmap>) -> Vec<u8> {
    let bit = |b: &Bitmap, k: usize| b.words.get(k >> 6).is_some_and(|w| w >> (k & 63) & 1 == 1);
    (0..CELLS)
        .map(|k| {
            let o = occupation.get(k).copied().unwrap_or(OCC_SEA);
            if franchissable.is_some_and(|f| !bit(f, k)) {
                return P_BATI;
            }
            // Estran (OCC_FORESHORE) : à terre tant que les marées ne sont pas simulées (A-11).
            let mer = o & (OCC_SEA | OCC_SALT) != 0;
            let eau = if mer || o & OCC_WATER != 0 { P_EAU } else { 0 };
            let dans_la_zone = exclues.is_none_or(|e| !bit(e, k));
            let pieton = if !mer && dans_la_zone { P_PIETON } else { 0 };
            P_ZOMBIE | eau | pieton
        })
        .collect()
}

/// On peut poser un élément au sol sur une case de ce passage : terre où l'on marche,
/// hors de l'eau (une case fermée par une construction voisine compte aussi : le serveur
/// le sait, pas le passage de la tile).
pub fn constructible(passage: u8) -> bool {
    passage & P_PIETON != 0 && passage & P_EAU == 0
}

/// Cases constructibles d'un passage, en bits : ce que le client garde par tile.
pub fn constructibles(passage: &[u8]) -> Bitmap {
    let mut words = vec![0u64; BITMAP_LEN / 8];
    for (k, &p) in passage.iter().enumerate().take(CELLS) {
        if constructible(p) {
            words[k >> 6] |= 1 << (k & 63);
        }
    }
    Bitmap { words }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::codes::OCC_FORESHORE;

    #[test]
    fn regles() {
        let mut occ = vec![0u8; CELLS];
        occ[1] = OCC_SEA;
        occ[2] = OCC_WATER;
        occ[3] = OCC_FORESHORE;
        let mut franchissable = constructibles(&vec![P_PIETON; CELLS]);
        franchissable.words[0] &= !(1 << 4);
        let mut exclues = Bitmap { words: vec![0; BITMAP_LEN / 8] };
        exclues.words[0] |= 1 << 5;
        let p = calculer(&occ, Some(&franchissable), Some(&exclues));
        assert_eq!(
            p[..6],
            [P_ZOMBIE | P_PIETON, P_ZOMBIE | P_EAU, P_ZOMBIE | P_EAU | P_PIETON, P_ZOMBIE | P_PIETON, P_BATI, P_ZOMBIE]
        );
        let c = constructibles(&p);
        assert_eq!((0..6).map(|k| c.get(k, 0)).collect::<Vec<_>>(), [true, false, false, true, false, false]);
        assert_eq!(c.count(), CELLS - 4);
        // Sans sections : tout est franchissable et dans la zone.
        assert!(calculer(&vec![0; CELLS], None, None).iter().all(|&x| x == P_ZOMBIE | P_PIETON));
    }
}
