//! Listes d'objets numérotés envoyées en différences (H-05) : le serveur garde ce que chaque client sait déjà et ne lui
//! dit que ce qui change, comme un `rsync`. Une unité immobile ne coûte rien, une unité en marche quelques octets.
//!
//! Le WebSocket livre tout, dans l'ordre : après chaque message, la liste du client est celle du serveur, au bit près
//! ([`Ecart::au_fil`] : ce qu'il reste d'un objet une fois passé sur le fil).

#[allow(unused_imports)]
use super::*;
use crate::codec::{PAR_METRE, arrondie};

/// Ce qui change d'un objet d'un état au suivant.
pub trait Ecart: Numerote {
    /// L'objet vu.
    type Vue: Numerote + Clone + PartialEq;
    /// L'objet tel que le client le relit : positions arrondies, rien de ce qui ne s'écrit pas.
    fn au_fil(vue: &Self::Vue) -> Self::Vue;
    /// Ce qui mène d'`avant` (`None` : inconnu du client) à `vue`, tous deux [`au_fil`](Ecart::au_fil) ; `None` : rien.
    fn entre(avant: Option<&Self::Vue>, vue: &Self::Vue) -> Option<Self>;
    /// L'objet après ce changement ; `None` : il porte sur un objet inconnu.
    fn appliquer(self, avant: Option<&Self::Vue>) -> Option<Self::Vue>;
}

/// Changements d'une liste, d'un état au suivant.
#[derive(Debug, Clone, PartialEq)]
pub struct Ecarts<E> {
    /// Numéros de ceux qu'on ne voit plus, strictement croissants.
    pub partis: Vec<u32>,
    /// Ce qui change des autres, et les nouveaux, numéros strictement croissants.
    pub changes: Vec<E>,
}

impl<E> Default for Ecarts<E> {
    fn default() -> Self {
        Ecarts { partis: Vec::new(), changes: Vec::new() }
    }
}

impl<E: Ecart> Ecarts<E> {
    /// Une liste entière, pour qui n'en sait rien.
    pub fn entiers(vues: &[E::Vue]) -> Ecarts<E> {
        Ecarts::suivre(&mut Vec::new(), vues)
    }

    /// Ce qui mène de la liste `connues` du client à `vues` (numéros strictement croissants) ; `connues` devient ce que
    /// le client saura.
    pub fn suivre<'a>(connues: &mut Vec<E::Vue>, vues: impl IntoIterator<Item = &'a E::Vue>) -> Ecarts<E>
    where
        E::Vue: 'a,
    {
        let mut avant = std::mem::take(connues).into_iter().peekable();
        let mut e = Ecarts::default();
        for v in vues {
            while let Some(x) = avant.next_if(|x| x.numero() < v.numero()) {
                e.partis.push(x.numero());
            }
            let connue = avant.next_if(|x| x.numero() == v.numero());
            let v = E::au_fil(v);
            e.changes.extend(E::entre(connue.as_ref(), &v));
            connues.push(v);
        }
        e.partis.extend(avant.map(|x| x.numero()));
        e
    }

    /// Met à jour la liste `connues` du client (numéros strictement croissants). Un changement qui porte sur un objet
    /// inconnu est ignoré.
    pub fn recevoir(self, connues: &mut Vec<E::Vue>) {
        let mut partis = self.partis.into_iter().peekable();
        let mut avant = std::mem::take(connues).into_iter().filter(|x| {
            while partis.next_if(|p| *p < x.numero()).is_some() {}
            partis.peek() != Some(&x.numero())
        });
        let mut suivante = avant.next();
        for e in self.changes {
            let numero = e.numero();
            while let Some(x) = suivante.take_if(|x| x.numero() < numero) {
                connues.push(x);
                suivante = avant.next();
            }
            let connue = suivante.take_if(|x| x.numero() == numero);
            if connue.is_some() {
                suivante = avant.next();
            }
            connues.extend(e.appliquer(connue.as_ref()));
        }
        connues.extend(suivante);
        connues.extend(avant);
    }
}

/// Format des [`Ecarts`] d'une liste de `MAX` objets au plus.
pub struct EnEcarts<const MAX: usize>;
impl<E: Numerote, const MAX: usize> Format<Ecarts<E>> for EnEcarts<MAX> {
    fn ecrire(w: &mut Writer, v: &Ecarts<E>) {
        Suite::<MAX>::ecrire(w, &v.partis);
        Numerotes::<MAX>::ecrire(w, &v.changes);
    }
    fn lire(r: &mut Reader<'_>) -> Result<Ecarts<E>> {
        Ok(Ecarts { partis: Suite::<MAX>::lire(r)?, changes: Numerotes::<MAX>::lire(r)? })
    }
}

/// Ces objets s'envoient entiers dès qu'ils changent : ils sont peu nombreux.
macro_rules! entiers {
    ($($t:ty),*) => {$(
        impl Ecart for $t {
            type Vue = $t;
            fn au_fil(vue: &$t) -> $t {
                vue.to_owned()
            }
            fn entre(avant: Option<&$t>, vue: &$t) -> Option<$t> {
                (avant != Some(vue)).then(|| vue.to_owned())
            }
            fn appliquer(self, _: Option<&$t>) -> Option<$t> {
                Some(self)
            }
        }
    )*};
}
entiers!(AeronefVue, NavireVue, TrainVue);

/// Ce qui change d'une unité : elle entière si le client ne la connaît pas (ou d'un bond), sinon ses seules parties
/// changées.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EcartUnite {
    /// Nouvelle, ou tout à fait changée.
    Entiere(UniteVue),
    /// Ses parties changées.
    Parties(PartiesUnite),
}

/// Parties changées d'une unité connue, une au moins.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PartiesUnite {
    /// Numéro (celui des ordres).
    pub numero: u32,
    /// Déplacement, en 1/64 m.
    pub pas: Option<[i16; 2]>,
    /// Cap, en 1/256 de tour.
    pub cap: Option<u8>,
    /// Cap de sa tourelle, en 1/256 de tour.
    pub tourelle: Option<u8>,
    /// Drapeaux `U_*`, tâche et but.
    pub conduite: Option<(u8, Tache, Option<Pos>)>,
    /// Carburant et passagers.
    pub vehicule: Option<EtatVehicule>,
    /// Munitions de ses armes, et si le tireur a son second.
    pub munitions: Option<([Option<u8>; ARMES_VUES], bool)>,
    /// État de santé.
    pub sante: Option<SanteVue>,
}

/// Parties présentes, un bit chacune ; seul, [`P_ENTIERE`] : l'unité entière suit.
const P_PAS: u8 = 1;
const P_CAP: u8 = 2;
const P_TOURELLE: u8 = 4;
const P_CONDUITE: u8 = 8;
const P_VEHICULE: u8 = 16;
const P_MUNITIONS: u8 = 32;
const P_SANTE: u8 = 64;
const P_ENTIERE: u8 = 128;

/// Bit des drapeaux d'une conduite : un but suit.
const C_BUT: u8 = 0x80;

impl PartiesUnite {
    /// Les bits de ses parties présentes.
    fn presentes(&self) -> u8 {
        let bit = |oui: bool, b: u8| if oui { b } else { 0 };
        bit(self.pas.is_some(), P_PAS)
            | bit(self.cap.is_some(), P_CAP)
            | bit(self.tourelle.is_some(), P_TOURELLE)
            | bit(self.conduite.is_some(), P_CONDUITE)
            | bit(self.vehicule.is_some(), P_VEHICULE)
            | bit(self.munitions.is_some(), P_MUNITIONS)
            | bit(self.sante.is_some(), P_SANTE)
    }
}

/// La valeur neuve d'une partie, si elle a changé.
fn neuve<T: PartialEq>(avant: &T, apres: T) -> Option<T> {
    (*avant != apres).then_some(apres)
}

/// `pos` après un déplacement `pas`, en 1/64 m.
fn avancer(pos: Pos, pas: [i16; 2]) -> Pos {
    pos.offset(pas.map(|v| f32::from(v) / PAR_METRE))
}

impl Ecart for EcartUnite {
    type Vue = UniteVue;

    fn au_fil(u: &UniteVue) -> UniteVue {
        let mut munitions = [None; ARMES_VUES];
        for (m, v) in munitions.iter_mut().zip(u.munitions.iter().map_while(|m| *m)) {
            *m = Some(v);
        }
        UniteVue {
            pos: arrondie(u.pos),
            but: u.but.map(arrondie),
            drapeaux: u.drapeaux & U_TOUS,
            munitions,
            secondee: u.secondee && munitions[0].is_some(),
            ..*u
        }
    }

    fn entre(avant: Option<&UniteVue>, u: &UniteVue) -> Option<EcartUnite> {
        let entiere = Some(EcartUnite::Entiere(*u));
        let Some(a) = avant else { return entiere };
        if a == u {
            return None;
        }
        let v = a.pos.vector_to(u.pos).map(|x| (x * PAR_METRE).round());
        let court = v.iter().all(|x| x.abs() <= f32::from(i16::MAX));
        let pas = v.map(|x| x as i16);
        let p = PartiesUnite {
            numero: u.numero,
            pas: (pas != [0; 2]).then_some(pas),
            cap: neuve(&a.cap, u.cap),
            tourelle: neuve(&a.tourelle, u.tourelle).flatten(),
            conduite: neuve(&(a.drapeaux, a.tache, a.but), (u.drapeaux, u.tache, u.but)),
            vehicule: neuve(&a.vehicule, u.vehicule).flatten(),
            munitions: neuve(&(a.munitions, a.secondee), (u.munitions, u.secondee)).filter(|m| m.0[0].is_some()),
            sante: neuve(&a.sante, u.sante).flatten(),
        };
        // Un autre type, une partie qui disparaît, un bond : elle repart entière.
        let parties = EcartUnite::Parties(p);
        if court && p.presentes() != 0 && parties.appliquer(avant) == Some(*u) { Some(parties) } else { entiere }
    }

    fn appliquer(self, avant: Option<&UniteVue>) -> Option<UniteVue> {
        let p = match self {
            EcartUnite::Entiere(u) => return Some(u),
            EcartUnite::Parties(p) => p,
        };
        let a = *avant?;
        let (drapeaux, tache, but) = p.conduite.unwrap_or((a.drapeaux, a.tache, a.but));
        let (munitions, secondee) = p.munitions.unwrap_or((a.munitions, a.secondee));
        Some(UniteVue {
            pos: p.pas.map_or(a.pos, |pas| avancer(a.pos, pas)),
            cap: p.cap.unwrap_or(a.cap),
            tourelle: p.tourelle.or(a.tourelle),
            vehicule: p.vehicule.or(a.vehicule),
            sante: p.sante.or(a.sante),
            drapeaux,
            tache,
            but,
            munitions,
            secondee,
            ..a
        })
    }
}

impl Numerote for EcartUnite {
    fn numero(&self) -> u32 {
        match self {
            EcartUnite::Entiere(u) => u.numero,
            EcartUnite::Parties(p) => p.numero,
        }
    }

    fn ecrire_reste(&self, w: &mut Writer) {
        let p = match self {
            EcartUnite::Entiere(u) => {
                w.u8(P_ENTIERE);
                return u.ecrire_reste(w);
            }
            EcartUnite::Parties(p) => p,
        };
        w.u8(p.presentes());
        for v in p.pas.iter().flatten() {
            w.svarint(i64::from(*v));
        }
        for v in p.cap.iter().chain(&p.tourelle) {
            w.u8(*v);
        }
        if let Some((drapeaux, tache, but)) = p.conduite {
            w.u8(drapeaux | if but.is_some() { C_BUT } else { 0 });
            tache.ecrire(w);
            if let Some(b) = but {
                w.pos(b);
            }
        }
        if let Some(v) = p.vehicule {
            v.ecrire(w);
        }
        if let Some((munitions, secondee)) = p.munitions {
            ecrire_munitions(w, &munitions, secondee);
        }
        if let Some(s) = p.sante {
            s.ecrire(w);
        }
    }

    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<EcartUnite> {
        let parties = r.u8()?;
        if parties == P_ENTIERE {
            return UniteVue::lire_reste(r, numero).map(EcartUnite::Entiere);
        }
        if parties == 0 || parties & P_ENTIERE != 0 {
            return Err(Invalid);
        }
        let a = |b: u8| parties & b != 0;
        let mut p = PartiesUnite { numero, ..PartiesUnite::default() };
        if a(P_PAS) {
            let mut lire = || i16::try_from(r.svarint()?).map_err(|_| Invalid);
            let pas = [lire()?, lire()?];
            if pas == [0; 2] {
                return Err(Invalid);
            }
            p.pas = Some(pas);
        }
        p.cap = if a(P_CAP) { Some(r.u8()?) } else { None };
        p.tourelle = if a(P_TOURELLE) { Some(r.u8()?) } else { None };
        if a(P_CONDUITE) {
            let d = r.u8()?;
            if d & !(U_TOUS | C_BUT) != 0 {
                return Err(Invalid);
            }
            let tache = Tache::lire(r)?;
            let but = if d & C_BUT != 0 { Some(r.pos()?) } else { None };
            p.conduite = Some((d & U_TOUS, tache, but));
        }
        p.vehicule = if a(P_VEHICULE) { Some(EtatVehicule::lire(r)?) } else { None };
        p.munitions = if a(P_MUNITIONS) { Some(lire_munitions(r)?) } else { None };
        p.sante = if a(P_SANTE) { Some(SanteVue::lire(r)?) } else { None };
        Ok(EcartUnite::Parties(p))
    }
}
