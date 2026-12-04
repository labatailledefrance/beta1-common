//! Formation de départ d'un groupe du scénario (G-06) : l'ordre des cases de 2 m où le
//! serveur pose ses membres, en anneaux carrés autour du point, tourné avec le cap du
//! groupe. L'éditeur de scénario montre les mêmes places : une seule définition.

/// Cap du nord (1/256 de tour depuis l'est, sens direct) : la formation n'est pas tournée.
pub const NORD: u8 = 64;

/// Cases de l'anneau carré de rayon `r` autour de (0, 0), dans un ordre fixe.
pub fn anneau(r: i32) -> Vec<(i32, i32)> {
    if r == 0 {
        return vec![(0, 0)];
    }
    let mut c = Vec::with_capacity(8 * r as usize);
    for d in -r..r {
        c.push((d, -r));
        c.push((r, d));
        c.push((-d, r));
        c.push((-r, -d));
    }
    c
}

/// Décalages (en cases, i vers l'est, j vers le nord) des anneaux 0 à `rayon`, tournés
/// du cap `cap` (1/256 de tour depuis l'est, sens direct) autour du centre : au nord, les
/// anneaux tels quels ; sinon chaque case tournée puis arrondie, sans doublon, dans l'ordre.
pub fn cases(cap: u8, rayon: i32) -> Vec<(i32, i32)> {
    let mut v = Vec::with_capacity(((2 * rayon + 1) * (2 * rayon + 1)) as usize);
    if cap == NORD {
        for r in 0..=rayon {
            v.extend(anneau(r));
        }
        return v;
    }
    let a = f32::from(cap.wrapping_sub(NORD)) / 256.0 * std::f32::consts::TAU;
    // libm : mêmes cases au client (Linux, Windows, macOS) et au serveur.
    let (s, c) = (libm::sinf(a), libm::cosf(a));
    let mut vues = std::collections::HashSet::with_capacity(v.capacity());
    for r in 0..=rayon {
        for (di, dj) in anneau(r) {
            let (x, y) = (di as f32, dj as f32);
            let q = ((x * c - y * s).round() as i32, (x * s + y * c).round() as i32);
            if vues.insert(q) {
                v.push(q);
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nord_sans_rotation() {
        let v = cases(NORD, 2);
        assert_eq!(v.len(), 25);
        assert_eq!(v[..3], [(0, 0), (-1, -1), (1, -1)]);
    }

    #[test]
    fn quart_de_tour() {
        // Tournée d'un quart de tour vers l'ouest (cap 128) : (i, j) devient (-j, i).
        let ouest = cases(128, 3);
        let nord = cases(NORD, 3);
        assert_eq!(ouest.len(), nord.len());
        for (a, b) in ouest.iter().zip(&nord) {
            assert_eq!(*a, (-b.1, b.0));
        }
    }

    #[test]
    fn sans_doublon_et_centre_d_abord() {
        for cap in [0u8, 10, 48, 100, 200] {
            let v = cases(cap, 5);
            assert_eq!(v[0], (0, 0));
            let mut u = v.clone();
            u.sort_unstable();
            u.dedup();
            assert_eq!(u.len(), v.len(), "cap {cap}");
            // Les cases tournées restent à moins d'un anneau et demi du centre.
            assert!(v.iter().all(|(i, j)| i.abs() <= 8 && j.abs() <= 8));
        }
    }
}
