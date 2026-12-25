//! Trains vus par le client (D-03) : où est chacun de leurs attelages, ce qu'ils font. Le serveur les fait rouler
//! sur les voies ([`crate::rails`]) : le client n'a pas besoin de les connaître.

#[allow(unused_imports)]
use super::*;
use crate::catalogue::{LONGUEUR_VOITURE_MAX, MAX_VOITURES};

/// Trains au plus dans un [`ServerMessage::Unites`].
pub const MAX_TRAINS_VUS: usize = 256;

/// Finesse d'une position : 1/64 m, celle de [`Writer::pos`].
const FINESSE: f32 = 64.0;

/// Ce qui porte un attelage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Assise {
    /// Le sol : le client connaît sa hauteur.
    #[default]
    Sol,
    /// Un tunnel : on ne le voit pas.
    Tunnel,
    /// Un tablier, à cette altitude (dm), celle des ponts des tiles.
    Tablier(i16),
}

/// Codes d'une [`Assise`] sans altitude.
const SOL: i16 = i16::MIN;
const TUNNEL: i16 = i16::MIN + 1;

impl Codec for Assise {
    fn ecrire(&self, w: &mut Writer) {
        let v = match *self {
            Assise::Sol => SOL,
            Assise::Tunnel => TUNNEL,
            Assise::Tablier(z) => z.max(TUNNEL + 1),
        };
        w.i16(v);
    }

    fn lire(r: &mut Reader<'_>) -> Result<Assise> {
        Ok(match r.i16()? {
            SOL => Assise::Sol,
            TUNNEL => Assise::Tunnel,
            z => Assise::Tablier(z),
        })
    }
}

/// Un attelage : le point de la voie où finit une voiture et où commence la suivante.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Attache {
    /// Où il est.
    pub pos: Pos,
    /// Ce qui le porte.
    pub assise: Assise,
}

/// Où en est un train.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EtatTrain {
    /// Arrêté, sans destination.
    #[default]
    Arrete = 0,
    /// En route vers sa gare.
    EnRoute = 1,
    /// Personne à bord pour le conduire : il attend.
    SansConducteur = 2,
    /// Aucune voie ne mène à cette gare.
    SansVoie = 3,
    /// Une région du trajet n'a pas de courant : il attend.
    SansCourant = 4,
    /// Les voies du trajet sont coupées : il attend.
    VoieCoupee = 5,
    /// Immobilisé par un souffle (G-05) : il ne roulera plus.
    Immobilise = 6,
}

impl EtatTrain {
    /// Tous les états, dans l'ordre de leur code.
    pub const TOUS: [EtatTrain; 7] = [
        EtatTrain::Arrete,
        EtatTrain::EnRoute,
        EtatTrain::SansConducteur,
        EtatTrain::SansVoie,
        EtatTrain::SansCourant,
        EtatTrain::VoieCoupee,
        EtatTrain::Immobilise,
    ];
}

impl Codec for EtatTrain {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }

    fn lire(r: &mut Reader<'_>) -> Result<EtatTrain> {
        EtatTrain::TOUS.get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}

/// Un train vu par le client.
#[derive(Debug, Clone, PartialEq)]
pub struct TrainVue {
    /// Numéro (celui des ordres ; même suite que les unités).
    pub numero: u32,
    /// Type (indice dans les trains du catalogue).
    pub genre: u16,
    /// Ses attelages, de la tête à la queue : un de plus que de voitures, la voiture `k` va du `k` au suivant.
    pub attaches: Vec<Attache>,
    /// Vitesse (m/s, arrondie).
    pub vitesse: u8,
    /// Où il en est.
    pub etat: EtatTrain,
    /// Gare où il est arrêté : tenue, on y monte à bord et on en descend.
    pub a_quai: Option<Port>,
    /// Gare où il va, ou attend de partir.
    pub vers: Option<Port>,
    /// Unités à bord.
    pub unites: u16,
    /// Fret à bord (t, arrondi au-dessus).
    pub tonnes: u32,
    /// Barre de vie perdue, sur 255 (G-05) : immobilisé dès [`crate::catalogue::IMMOBILISE`], détruit à 255.
    pub perte: u8,
}

impl TrainVue {
    /// Son milieu : c'est là qu'on le montre.
    pub fn pos(&self) -> Pos {
        let k = self.attaches.len();
        let au = |k: usize| self.attaches.get(k).map_or(Pos::new(0, 0, 0.0, 0.0), |a| a.pos);
        let (a, b) = (au((k.max(1) - 1) / 2), au(k / 2));
        let v = a.vector_to(b);
        a.offset([v[0] / 2.0, v[1] / 2.0])
    }
}

impl Numerote for TrainVue {
    fn numero(&self) -> u32 {
        self.numero
    }

    fn ecrire_reste(&self, w: &mut Writer) {
        w.u16(self.genre);
        w.u8(self.vitesse);
        self.etat.ecrire(w);
        Peut::<Lui>::ecrire(w, &self.a_quai);
        Peut::<Lui>::ecrire(w, &self.vers);
        w.varint(u64::from(self.unites));
        w.varint(u64::from(self.tonnes));
        w.u8(self.perte);
        // La tête où elle est, puis chacun en écart au précédent tel que le client le relit : les arrondis ne
        // s'ajoutent pas d'une voiture à l'autre.
        w.u8(self.attaches.len() as u8);
        let mut avant: Option<Pos> = None;
        for a in &self.attaches {
            avant = Some(match avant {
                None => {
                    w.pos(a.pos);
                    let p = a.pos.normalized();
                    Pos { local: p.local.map(|x| (x * FINESSE).round() / FINESSE), ..p }
                }
                Some(p) => {
                    let v = p.vector_to(a.pos).map(|x| (x * FINESSE).round() as i16);
                    v.iter().for_each(|x| w.i16(*x));
                    suivante(p, v)
                }
            });
            a.assise.ecrire(w);
        }
    }

    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<TrainVue> {
        let (genre, vitesse) = (r.u16()?, r.u8()?);
        let etat = EtatTrain::lire(r)?;
        let (a_quai, vers) = (Peut::<Lui>::lire(r)?, Peut::<Lui>::lire(r)?);
        let (unites, tonnes, perte) = (Varint::lire(r)?, Varint::lire(r)?, r.u8()?);
        let n = usize::from(r.u8()?);
        if !(2..=MAX_VOITURES + 1).contains(&n) {
            return Err(Invalid);
        }
        let mut attaches: Vec<Attache> = Vec::with_capacity(n);
        for _ in 0..n {
            let pos = match attaches.last() {
                None => r.pos()?,
                Some(a) => {
                    let v = [r.i16()?, r.i16()?];
                    if v.iter().any(|x| f32::from(*x).abs() > (LONGUEUR_VOITURE_MAX + 1.0) * FINESSE) {
                        return Err(Invalid);
                    }
                    suivante(a.pos, v)
                }
            };
            attaches.push(Attache { pos, assise: Assise::lire(r)? });
        }
        Ok(TrainVue { numero, genre, attaches, vitesse, etat, a_quai, vers, unites, tonnes, perte })
    }
}

/// L'attelage à `v` (1/64 m) de celui en `p`.
fn suivante(p: Pos, v: [i16; 2]) -> Pos {
    p.offset(v.map(|x| f32::from(x) / FINESSE)).normalized()
}
