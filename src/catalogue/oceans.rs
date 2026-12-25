//! Haute mer (G-01) : les passages où se croisent les routes maritimes, d'un territoire à l'autre, et leur
//! encodage dans le catalogue.
//!
//! Hors des tiles, un navire ne navigue pas sur une carte : il va d'un passage au suivant par le grand cercle,
//! comme un paquet d'un routeur à l'autre. Une **porte** est un passage au large d'un territoire, où il entre
//! dans ses tiles et d'où il en sort. Deux portes d'un même **bassin** se rejoignent par les tiles ; sinon, et
//! d'un territoire à l'autre, il faut passer par la haute mer.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::liste;
use crate::codec::{Invalid, Reader, Result, Writer};
use crate::geo::{Pos, ZONES};
use crate::geodesie::{self, Geo};
use crate::protocol::EtapeMer;

/// Passages d'un réseau au plus.
pub const MAX_PASSAGES: usize = 1024;

/// Un passage.
#[derive(Debug, Clone, PartialEq)]
pub struct Passage {
    /// Identifiant.
    pub id: String,
    /// Où il est, au 1/100 000 de degré.
    pub geo: Geo,
    /// Ce qu'il ouvre, si c'est une porte.
    pub porte: Option<Porte>,
}

/// Le bassin d'une porte : la mer d'un territoire qui se parcourt par les tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Porte {
    /// Zone de projection du territoire (indice dans [`ZONES`]).
    pub zone: u8,
    /// Bassin : le même numéro pour des portes que les tiles relient.
    pub bassin: u8,
}

/// Une route entre deux passages, dans les deux sens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LienMer {
    /// Rangs des deux passages, le plus petit d'abord.
    pub entre: [u16; 2],
    /// Vitesse au plus (m/s), dans un canal.
    pub vitesse: Option<f32>,
}

/// Une route, vue du passage d'où elle part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Jambe {
    /// Rang du passage où elle mène.
    pub vers: u16,
    /// Longueur (m).
    pub longueur: f64,
    /// Vitesse au plus (m/s), dans un canal.
    vitesse: Option<f32>,
}

impl Jambe {
    /// Vitesse qu'y tient un navire qui fait `navire` m/s au large.
    pub fn allure(&self, navire: f32) -> f32 {
        self.vitesse.map_or(navire, |v| v.min(navire))
    }
}

/// Le réseau des passages.
#[derive(Debug, Clone, PartialEq)]
pub struct Oceans {
    passages: Vec<Passage>,
    liens: Vec<LienMer>,
    /// Routes de chaque passage.
    jambes: Vec<Vec<Jambe>>,
    /// Rang de chaque porte, son bassin et sa position.
    portes: Vec<(u16, Porte, Pos)>,
}

/// Coût d'un chemin (s), pour le tas : le plus petit d'abord, puis le plus petit rang.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cout(f64, u16);

impl Eq for Cout {}
impl PartialOrd for Cout {
    fn partial_cmp(&self, o: &Cout) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Cout {
    fn cmp(&self, o: &Cout) -> std::cmp::Ordering {
        self.0.total_cmp(&o.0).then(self.1.cmp(&o.1))
    }
}

impl Oceans {
    /// Réseau de ces passages et de ces routes ; `None` si l'un est hors du globe, une porte hors de sa zone, une
    /// route sans passage, en double ou en désordre, ou si un passage n'est relié à rien.
    pub fn new(passages: Vec<Passage>, liens: Vec<LienMer>) -> Option<Oceans> {
        let n = passages.len();
        let valide = |p: &Passage| p.geo.lat.abs() <= 90.0 && p.geo.lon.abs() <= 180.0;
        let croissants = liens.windows(2).all(|p| p[0].entre < p[1].entre);
        if n > MAX_PASSAGES || !passages.iter().all(valide) || !croissants {
            return None;
        }
        let mut portes = Vec::new();
        for (k, p) in passages.iter().enumerate() {
            if let Some(x) = p.porte {
                let connue = usize::from(x.zone) < ZONES.len();
                portes.push((k as u16, x, geodesie::dans_zone(x.zone, p.geo).filter(|_| connue)?));
            }
        }
        let mut jambes = vec![Vec::new(); n];
        for l in &liens {
            let [a, b] = l.entre;
            if a >= b || usize::from(b) >= n || !l.vitesse.is_none_or(|v| v.is_finite() && v > 0.0) {
                return None;
            }
            let longueur = geodesie::distance(passages[usize::from(a)].geo, passages[usize::from(b)].geo);
            jambes[usize::from(a)].push(Jambe { vers: b, longueur, vitesse: l.vitesse });
            jambes[usize::from(b)].push(Jambe { vers: a, longueur, vitesse: l.vitesse });
        }
        let oceans = Oceans { passages, liens, jambes, portes };
        oceans.d_un_seul_tenant().then_some(oceans)
    }

    /// De tout passage, on va à tout autre.
    fn d_un_seul_tenant(&self) -> bool {
        let mut vus = vec![false; self.passages.len()];
        let mut a_voir: Vec<u16> = (!vus.is_empty()).then_some(0).into_iter().collect();
        while let Some(k) = a_voir.pop() {
            if !std::mem::replace(&mut vus[usize::from(k)], true) {
                a_voir.extend(self.jambes[usize::from(k)].iter().map(|j| j.vers));
            }
        }
        vus.into_iter().all(|v| v)
    }

    /// Passages, par identifiant croissant.
    pub fn passages(&self) -> &[Passage] {
        &self.passages
    }

    /// La route du passage `de` à son voisin `a`.
    pub fn jambe(&self, de: u16, a: u16) -> Option<&Jambe> {
        self.jambes.get(usize::from(de))?.iter().find(|j| j.vers == a)
    }

    /// Où une porte s'ouvre dans les tiles de son territoire.
    pub fn position(&self, porte: u16) -> Option<Pos> {
        self.portes.iter().find(|p| p.0 == porte).map(|p| p.2)
    }

    /// La porte la plus proche de `p`, dans son territoire.
    fn porte(&self, p: Pos) -> Option<(u16, Porte)> {
        let du_territoire = self.portes.iter().filter(|x| x.1.zone == p.tile.zone());
        du_territoire.min_by(|a, b| a.2.distance(p).total_cmp(&b.2.distance(p))).map(|x| (x.0, x.1))
    }

    /// Faut-il la haute mer pour aller de `de` à `a` ? Non si les tiles y mènent, ou s'il manque une porte.
    pub fn separes(&self, de: Pos, a: Pos) -> bool {
        matches!((self.porte(de), self.porte(a)), (Some((_, x)), Some((_, y))) if x != y)
    }

    /// Porte où entrer pour aller à `a`.
    pub fn entree(&self, a: Pos) -> Option<u16> {
        self.porte(a).map(|x| x.0)
    }

    /// Portes d'où un navire qui est en `de` peut prendre le large, et leur distance à vol d'oiseau (m).
    pub fn sorties(&self, de: Pos) -> Vec<(u16, f32)> {
        let Some((_, bassin)) = self.porte(de) else { return Vec::new() };
        self.portes.iter().filter(|x| x.1 == bassin).map(|x| (x.0, x.2.distance(de))).collect()
    }

    /// Route la plus rapide vers `arrivee` pour un navire qui fait `vitesse` m/s, depuis l'un des `departs`
    /// (passage, temps pour y être en secondes) : les passages, départ compris.
    pub fn route(&self, departs: &[(u16, f64)], arrivee: u16, vitesse: f32) -> Option<Vec<u16>> {
        let mut couts = vec![f64::INFINITY; self.passages.len()];
        let mut avant: Vec<Option<u16>> = vec![None; self.passages.len()];
        let mut tas = BinaryHeap::new();
        for &(k, t) in departs {
            if t < *couts.get(usize::from(k))? {
                couts[usize::from(k)] = t;
                tas.push(Reverse(Cout(t, k)));
            }
        }
        while let Some(Reverse(Cout(t, k))) = tas.pop() {
            if k == arrivee {
                let mut route = vec![k];
                while let Some(p) = avant[usize::from(route[route.len() - 1])] {
                    route.push(p);
                }
                route.reverse();
                return Some(route);
            }
            if t > couts[usize::from(k)] {
                continue;
            }
            for j in &self.jambes[usize::from(k)] {
                let u = t + j.longueur / f64::from(j.allure(vitesse));
                if u < couts[usize::from(j.vers)] {
                    couts[usize::from(j.vers)] = u;
                    avant[usize::from(j.vers)] = Some(k);
                    tas.push(Reverse(Cout(u, j.vers)));
                }
            }
        }
        None
    }

    /// Les routes d'un passage au suivant, le long de `route`.
    fn jambes<'a>(&'a self, route: &'a [u16]) -> impl Iterator<Item = &'a Jambe> {
        route.windows(2).filter_map(|p| self.jambe(p[0], p[1]))
    }

    /// Temps (s) que met un navire qui fait `vitesse` m/s à finir sa route, `fait` mètres après son premier
    /// passage.
    pub fn duree(&self, route: &[u16], fait: f64, vitesse: f32) -> f64 {
        let temps = |(k, j): (usize, &Jambe)| {
            let reste = if k == 0 { (j.longueur - fait).max(0.0) } else { j.longueur };
            reste / f64::from(j.allure(vitesse))
        };
        self.jambes(route).enumerate().map(temps).sum()
    }

    /// Ce qu'il reste d'une route (m), `fait` mètres après son premier passage.
    pub fn longueur(&self, route: &[u16], fait: f64) -> f64 {
        (self.jambes(route).map(|j| j.longueur).sum::<f64>() - fait).max(0.0)
    }

    /// Où il en est `secondes` plus tard : le rang dans `route` du dernier passage franchi, et les mètres faits
    /// depuis. Au bout, il reste au dernier passage.
    pub fn apres(&self, route: &[u16], fait: f64, vitesse: f32, secondes: f64) -> (usize, f64) {
        let (mut fait, mut reste) = (fait, secondes);
        for (k, j) in self.jambes(route).enumerate() {
            let allure = f64::from(j.allure(vitesse));
            let temps = (j.longueur - fait).max(0.0) / allure;
            if reste < temps {
                return (k, fait + reste * allure);
            }
            (fait, reste) = (0.0, reste - temps);
        }
        (route.len().saturating_sub(1), 0.0)
    }

    /// Étapes d'une route pour un navire qui fait `vitesse` m/s : d'abord où il est, `fait` mètres après le
    /// premier passage, puis les suivants.
    pub fn etapes(&self, route: &[u16], fait: f64, vitesse: f32) -> Vec<EtapeMer> {
        let geo = |k: u16| self.passages.get(usize::from(k)).map(|p| p.geo);
        let Some(depart) = route.first().and_then(|&k| geo(k)) else { return Vec::new() };
        let premiere = route.get(1).and_then(|&b| Some((geo(b)?, self.jambe(route[0], b)?.longueur)));
        let ici = premiere.map_or(depart, |(b, l)| geodesie::entre(depart, b, (fait / l).clamp(0.0, 1.0)));
        let suite = self.jambes(route).filter_map(|j| Some(EtapeMer::new(geo(j.vers)?, j.allure(vitesse))));
        std::iter::once(EtapeMer::new(ici, vitesse)).chain(suite).collect()
    }

    pub(super) fn ecrire(&self, w: &mut Writer) {
        super::ecrire_objets(
            w,
            &self.passages,
            |x| &x.id,
            |w, x| {
                let [lat, lon] = geodesie::arrondir(x.geo);
                w.i32(lat);
                w.i32(lon);
                w.u8(u8::from(x.porte.is_some()));
                if let Some(p) = x.porte {
                    w.u8(p.zone);
                    w.u8(p.bassin);
                }
            },
        );
        w.varint(self.liens.len() as u64);
        for l in &self.liens {
            w.u16(l.entre[0]);
            w.u16(l.entre[1]);
            w.u8(u8::from(l.vitesse.is_some()));
            if let Some(v) = l.vitesse {
                w.f32(v);
            }
        }
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<Oceans> {
        let passages = liste(
            r,
            MAX_PASSAGES,
            |x: &Passage| &x.id,
            |r, _, id| {
                let arrondi = [r.i32()?, r.i32()?];
                let porte = match r.u8()? {
                    0 => None,
                    1 => Some(Porte { zone: r.u8()?, bassin: r.u8()? }),
                    _ => return Err(Invalid),
                };
                Ok(Passage { id, geo: geodesie::depuis_arrondi(arrondi), porte })
            },
        )?;
        let n = r.count()?;
        let mut liens = Vec::with_capacity(n.min(256));
        for _ in 0..n {
            let entre = [r.u16()?, r.u16()?];
            let vitesse = match r.u8()? {
                0 => None,
                1 => Some(r.f32()?),
                _ => return Err(Invalid),
            };
            liens.push(LienMer { entre, vitesse });
        }
        Oceans::new(passages, liens).ok_or(Invalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deux portes de métropole, une des Antilles, un cap entre elles et un canal qui le coupe.
    fn oceans() -> Oceans {
        let p = |id: &str, lat, lon, porte: Option<(u8, u8)>| Passage {
            id: id.into(),
            geo: Geo { lat, lon },
            porte: porte.map(|(zone, bassin)| Porte { zone, bassin }),
        };
        let passages = vec![
            p("antilles", 16.7, -60.4, Some((1, 0))),
            p("cap", 36.0, -9.5, None),
            p("iroise", 48.35, -5.9, Some((0, 0))),
            p("lion", 42.5, 4.2, Some((0, 1))),
        ];
        let l = |a, b, vitesse| LienMer { entre: [a, b], vitesse };
        Oceans::new(passages, vec![l(0, 1, None), l(0, 2, None), l(1, 2, None), l(1, 3, None), l(2, 3, Some(1.0))])
            .unwrap()
    }

    #[test]
    fn la_haute_mer_seulement_quand_les_tiles_n_y_menent_pas() {
        let o = oceans();
        let (brest, nantes) = (Pos::new(146, 6837, 0.0, 0.0), Pos::new(290, 6690, 0.0, 0.0));
        let (marseille, antilles) = (Pos::new(892, 6246, 0.0, 0.0), o.position(0).unwrap());
        assert!(!o.separes(brest, nantes), "le même bassin");
        assert!(o.separes(brest, marseille), "l'Espagne entre les deux");
        assert!(o.separes(antilles, brest));
        assert_eq!([brest, marseille, antilles].map(|p| o.entree(p)), [Some(2), Some(3), Some(0)]);
        let [(porte, distance)] = o.sorties(brest)[..] else { panic!("une porte en Atlantique") };
        assert!(porte == 2 && (80_000.0..130_000.0).contains(&distance), "{porte} à {distance} m");
        // Un territoire sans porte : personne n'en part, personne n'y va.
        let reunion = geodesie::dans_zone(3, Geo { lat: -20.9, lon: 55.3 }).unwrap();
        assert!(!o.separes(brest, reunion) && o.entree(reunion).is_none() && o.sorties(reunion).is_empty());
        assert_eq!(o.position(1), None);
    }

    #[test]
    fn la_route_la_plus_rapide() {
        let o = oceans();
        // Tout droit par le canal, mais au pas : le cap va plus vite. Un navire aussi lent que le canal le prend.
        assert_eq!(o.route(&[(2, 0.0)], 3, 10.0), Some(vec![2, 1, 3]));
        assert_eq!(o.route(&[(2, 0.0)], 3, 1.0), Some(vec![2, 3]));
        // En route, il part du passage qui l'arrange : celui de devant ou celui de derrière.
        assert_eq!(o.route(&[(0, 1e5), (1, 1e6)], 0, 10.0), Some(vec![0]));
        assert_eq!(o.route(&[(0, 1e6), (1, 1e5)], 3, 10.0), Some(vec![1, 3]));
        assert_eq!(o.route(&[(9, 0.0)], 0, 10.0), None);
        let l = o.jambe(0, 2).unwrap().longueur;
        let e = o.etapes(&[0, 2, 3], l / 2.0, 10.0);
        assert_eq!((e.len(), e[1].vitesse, e[2].vitesse), (3, 1000, 100));
        assert!((geodesie::distance(e[0].geo(), o.passages()[2].geo) - l / 2.0).abs() < 5.0);
        assert!(o.etapes(&[], 0.0, 10.0).is_empty());
    }

    #[test]
    fn la_marche_le_long_d_une_route() {
        let o = oceans();
        let (route, l) = ([0u16, 2, 3], o.jambe(0, 2).unwrap().longueur);
        // Au canal, il va au pas.
        let canal = o.jambe(2, 3).unwrap().longueur;
        let duree = o.duree(&route, 1000.0, 10.0);
        assert!((duree - (l - 1000.0) / 10.0 - canal).abs() < 1e-3);
        assert!((o.longueur(&route, 1000.0) - (l - 1000.0 + canal)).abs() < 1e-3);
        assert_eq!(o.longueur(&route[..1], 0.0), 0.0);
        assert_eq!(o.apres(&route, 1000.0, 10.0, 50.0), (0, 1500.0));
        let (k, fait) = o.apres(&route, 1000.0, 10.0, (l - 1000.0) / 10.0 + 7.0);
        assert!(k == 1 && (fait - 7.0).abs() < 1e-3, "{k} {fait}");
        assert_eq!(o.apres(&route, 1000.0, 10.0, duree + 60.0), (2, 0.0));
    }

    #[test]
    fn un_reseau_casse_est_refuse() {
        let o = oceans();
        let casse = |f: &dyn Fn(&mut Vec<Passage>, &mut Vec<LienMer>)| {
            let (mut p, mut l) = (o.passages.clone(), o.liens.clone());
            f(&mut p, &mut l);
            Oceans::new(p, l).is_none()
        };
        assert!(!casse(&|_, _| {}));
        assert!(casse(&|_, l| l.truncate(2)), "le lion n'est relié à rien");
        assert!(casse(&|_, l| l.swap(0, 1)));
        assert!(casse(&|_, l| l[0].entre = [1, 0]));
        assert!(casse(&|_, l| l[4].entre = [2, 4]));
        assert!(casse(&|_, l| l[4].vitesse = Some(0.0)));
        assert!(casse(&|p, _| p[0].geo.lat = 91.0));
        assert!(casse(&|p, _| p[0].porte = Some(Porte { zone: 0, bassin: 0 })), "hors de la métropole");
        assert!(casse(&|p, _| p[0].porte = Some(Porte { zone: 6, bassin: 0 })));
    }

    #[test]
    fn aller_retour() {
        let o = oceans();
        let mut w = Writer::default();
        o.ecrire(&mut w);
        let mut r = Reader::new(&w.buf);
        assert_eq!(Oceans::lire(&mut r), Ok(o));
        assert_eq!(r.finish(), Ok(()));
        for n in 0..w.buf.len() {
            assert!(Oceans::lire(&mut Reader::new(&w.buf[..n])).is_err());
        }
    }
}
