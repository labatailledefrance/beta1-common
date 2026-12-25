//! Arme nucléaire (G-05) : explosions, demandes et votes (H-04), état de la dissuasion.

#[allow(unused_imports)]
use super::*;

/// P-27 : une explosion nucléaire (G-05), gardée toute la partie : le client en tire tout le
/// rendu (`crate::nucleaire`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExplosionNucleaire {
    /// Point zéro au sol.
    pub pos: Pos,
    /// Rendement (kt).
    pub kt: f32,
    /// Hauteur de l'explosion au-dessus du sol (m).
    pub hauteur: f32,
    /// Tick de l'explosion.
    pub tick: u64,
    /// Allumage par l'éclair, que le client refait à l'identique ([`crate::allumage`]) : graine
    /// des tirages.
    pub graine: u64,
    /// Facteur d'humidité sur les seuils ([`crate::allumage::humide`]).
    pub humide: f32,
    /// Visibilité (m).
    pub visibilite: f32,
    /// Altitude de l'explosion (m) : relief grossier au point zéro et hauteur.
    pub z: f32,
}

/// Explosions nucléaires au plus dans un [`ServerMessage::Nucleaire`] : toutes celles d'une partie.
pub const NUCLEAIRES_MAX: usize = 2048;

/// Demande d'une action irréversible (H-04) : un vote des joueurs connectés la décide ; acquise,
/// le serveur donne l'ordre.
#[derive(Debug, Clone, PartialEq)]
pub enum Demande {
    /// Frappe nucléaire de l'avion `avion`, qui emporte une arme nucléaire (ASMP-A), sur `cible` :
    /// acquise, il décolle s'il est posé, tire à portée et rentre se poser d'où il est parti.
    FrappeNucleaire {
        /// Numéro de l'avion.
        avion: u32,
        /// Point visé (point zéro).
        cible: Pos,
    },
    /// Tir d'un missile balistique (M51) du SNLE `snle` : une cible par tête, dans l'ordre des
    /// têtes. Acquis, l'ordre est transmis par le CTM, puis le missile vole.
    TirBalistique {
        /// Indice du SNLE dans ceux du scénario.
        snle: u8,
        /// Cibles, une par tête, de 1 à [`crate::catalogue::MAX_TETES`].
        cibles: Vec<Pos>,
    },
}

/// Votes au plus dans un [`ServerMessage::Votes`] : en cours et récents.
pub const MAX_VOTES: usize = 32;

/// Où en est un vote (H-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EtatVote {
    /// Ouvert : on peut voter.
    EnCours = 0,
    /// Acquis : la majorité des voix exprimées pour (au moins une) ; l'ordre est donné.
    Acquis = 1,
    /// Refusé : pas de majorité pour (égalité comprise).
    Refuse = 2,
    /// Acquis mais sans suite : ce qu'il fallait a disparu entre-temps (avion abattu ou
    /// désarmé, CTM perdu, missiles épuisés).
    Annule = 3,
}

impl EtatVote {
    /// Tous, dans l'ordre de leur octet.
    pub const TOUS: [EtatVote; 4] = [EtatVote::EnCours, EtatVote::Acquis, EtatVote::Refuse, EtatVote::Annule];
}

/// Un vote vu par un client.
#[derive(Debug, Clone, PartialEq)]
pub struct VoteVue {
    /// Numéro.
    pub numero: u32,
    /// Ce qu'il décide.
    pub demande: Demande,
    /// Tick de sa fin (en cours) ou de sa clôture.
    pub fin: u64,
    /// Voix pour.
    pub pour: u16,
    /// Voix contre.
    pub contre: u16,
    /// Votants possibles : les adresses des joueurs connectés.
    pub votants: u16,
    /// Où il en est.
    pub etat: EtatVote,
    /// Voix de ce client (de son adresse), s'il a voté.
    pub voix: Option<bool>,
}

/// Pourquoi une [`Demande`] est refusée sans vote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusDemande {
    /// Avion inconnu, ou sans arme nucléaire chargée.
    SansArme = 0,
    /// Cible hors du monde du jeu.
    HorsMonde = 1,
    /// Un vote est déjà ouvert pour cet avion ou ce SNLE.
    DejaEnVote = 2,
    /// Trop de votes ouverts à la fois.
    TropDeVotes = 3,
    /// SNLE inconnu, ou sans missile.
    SansMissile = 4,
    /// Pas autant de cibles que de têtes.
    Cibles = 5,
    /// Pas de CTM dans les données du serveur.
    SansCtm = 6,
    /// CTM sans garnison du génie suffisante dans son emprise.
    CtmSansGarnison = 7,
    /// CTM sans courant : ni sa région, ni ses groupes électrogènes.
    CtmSansCourant = 8,
}

impl RefusDemande {
    /// Tous, dans l'ordre de leur octet.
    pub const TOUS: [RefusDemande; 9] = [
        RefusDemande::SansArme,
        RefusDemande::HorsMonde,
        RefusDemande::DejaEnVote,
        RefusDemande::TropDeVotes,
        RefusDemande::SansMissile,
        RefusDemande::Cibles,
        RefusDemande::SansCtm,
        RefusDemande::CtmSansGarnison,
        RefusDemande::CtmSansCourant,
    ];
}

/// Tirs balistiques en cours au plus dans un [`EtatDissuasion`].
pub const MAX_TIRS: usize = 64;

/// Un tir balistique en cours : l'ordre transmis par le CTM jusqu'à `depart`, puis le vol.
#[derive(Debug, Clone, PartialEq)]
pub struct TirBalistiqueVue {
    /// SNLE qui tire (indice dans ceux du scénario).
    pub snle: u8,
    /// Cibles, une par tête.
    pub cibles: Vec<Pos>,
    /// Tick du lancement (fin de la transmission).
    pub depart: u64,
    /// Tick de l'explosion de la première tête ; les suivantes à l'écart du catalogue.
    pub arrivee: u64,
}

/// État de la dissuasion (G-05) : le CTM, les missiles des SNLE, les tirs en cours.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EtatDissuasion {
    /// Position du CTM, s'il est dans les données.
    pub ctm: Option<Pos>,
    /// Unités de la garnison dans son emprise.
    pub garnison: u16,
    /// Tenu et alimenté, par sa région ou par ses groupes électrogènes (G-04).
    pub courant: bool,
    /// Missiles à bord de chaque SNLE du scénario, dans leur ordre ([`crate::catalogue::MAX_SNLE`] au plus).
    pub missiles: Vec<u16>,
    /// Tirs en cours, [`MAX_TIRS`] au plus.
    pub tirs: Vec<TirBalistiqueVue>,
}

codec_struct!(ExplosionNucleaire {
    pos: Position, kt: F32, hauteur: F32, tick: U64, graine: U64, humide: F32, visibilite: F32, z: F32
} si kt > 0.0 && hauteur >= 0.0 && (1.0..=4.0).contains(&humide) && visibilite > 0.0 && (-1000.0..=20_000.0).contains(&z));

/// Explosions d'un [`ServerMessage::Nucleaire`] : leur nombre sur 16 bits, [`NUCLEAIRES_MAX`]
/// au plus (les premières seulement à l'écriture).
pub(super) struct Explosions;

impl Format<Vec<ExplosionNucleaire>> for Explosions {
    fn ecrire(w: &mut Writer, v: &Vec<ExplosionNucleaire>) {
        w.u16(v.len().min(NUCLEAIRES_MAX) as u16);
        for x in v.iter().take(NUCLEAIRES_MAX) {
            x.ecrire(w);
        }
    }
    fn lire(r: &mut Reader<'_>) -> Result<Vec<ExplosionNucleaire>> {
        let n = usize::from(r.u16()?);
        if n > NUCLEAIRES_MAX {
            return Err(Invalid);
        }
        lire_n(r, n, ExplosionNucleaire::lire)
    }
}

codec_enum!(Demande {
    0 => FrappeNucleaire { avion: Varint, cible: Position },
    1 => TirBalistique { snle: U8, cibles: ListeCourte<Position, { crate::catalogue::MAX_TETES }> } si !cibles.is_empty(),
});

impl Codec for VoteVue {
    fn ecrire(&self, w: &mut Writer) {
        w.varint(u64::from(self.numero));
        self.demande.ecrire(w);
        w.u64(self.fin);
        w.u16(self.pour);
        w.u16(self.contre);
        w.u16(self.votants);
        w.u8(self.etat as u8 | self.voix.map_or(0, |p| if p { 0x10 } else { 0x20 }));
    }
    fn lire(r: &mut Reader<'_>) -> Result<VoteVue> {
        let (numero, demande) = (Varint::lire(r)?, Demande::lire(r)?);
        let (fin, pour, contre, votants) = (r.u64()?, r.u16()?, r.u16()?, r.u16()?);
        let o = r.u8()?;
        let etat = *EtatVote::TOUS.get(usize::from(o & 0x0F)).ok_or(Invalid)?;
        let voix = match o >> 4 {
            0 => None,
            1 => Some(true),
            2 => Some(false),
            _ => return Err(Invalid),
        };
        Ok(VoteVue { numero, demande, fin, pour, contre, votants, etat, voix })
    }
}

/// Réponse à une [`Demande`] ([`ServerMessage::AccuseDemande`]) : `0xFF` et le numéro du vote
/// ouvert, ou l'octet du refus.
pub(super) struct Reponse;

impl Format<std::result::Result<u32, RefusDemande>> for Reponse {
    fn ecrire(w: &mut Writer, v: &std::result::Result<u32, RefusDemande>) {
        match v {
            Ok(n) => {
                w.u8(0xFF);
                w.varint(u64::from(*n));
            }
            Err(x) => w.u8(*x as u8),
        }
    }
    fn lire(r: &mut Reader<'_>) -> Result<std::result::Result<u32, RefusDemande>> {
        Ok(match r.u8()? {
            0xFF => Ok(Varint::lire(r)?),
            x => Err(*RefusDemande::TOUS.get(usize::from(x)).ok_or(Invalid)?),
        })
    }
}

codec_struct!(TirBalistiqueVue { snle: U8, depart: U64, arrivee: U64, cibles: ListeCourte<Position, { crate::catalogue::MAX_TETES }> }
    si !cibles.is_empty() && arrivee >= depart);

codec_struct!(EtatDissuasion {
    ctm: Peut<Position>,
    garnison: U16,
    courant: Booleen,
    missiles: ListeCourte<U16, { crate::catalogue::MAX_SNLE }>,
    tirs: Premiers<Lui, MAX_TIRS>,
});
