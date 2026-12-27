//! Navires et engins de débarquement, ponts d'envol.

#[allow(unused_imports)]
use super::feu::{ecrire_option, lire_option};
use super::*;

/// Indice d'un type de navire dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdNavire(pub u16);

/// Type de navire compilé (UNITS.md, naval), version minimale : il navigue là où la mer
/// dépasse son tirant d'eau (G-02), porte des unités et des embarcations, brûle du carburant, tire au canon
/// sur la côte et avec ses armes de bord ; ni missiles, ni torpilles.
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
    /// Colons qu'il peut transporter, sur ces places (A-15) ; 0 : il n'en prend pas.
    pub colons: u16,
    /// Véhicules terrestres à bord au plus.
    pub vehicules: u16,
    /// Embarcations à bord au plus (radier), mises à l'eau par `Debarquer`.
    pub embarcations: u16,
    /// Lits de son hôpital de bord (A-18), avec de quoi opérer ; 0 : il n'en a pas.
    pub lits: u16,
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
    /// Ce que ces cales prennent.
    pub cargaison: Cargaison,
    /// Pont d'envol, s'il en a un : des hélicoptères s'y posent et s'y ravitaillent.
    pub pont: Option<PontEnvol>,
    /// Hauteur des vagues (m) au-delà de laquelle un engin de débarquement ne s'échoue plus, et rien n'apponte plus sur ce
    /// navire (A-11) ; 0 : la mer ne le gêne pas.
    pub mer: f32,
    /// Moteurs à carburant ; sans eux, il navigue sans compter (propulsion nucléaire).
    pub propulsion: Option<Propulsion>,
    /// Canon à tir indirect, pour les missions de feu (D-02).
    pub canon: Option<CanonNaval>,
    /// Armes de bord (D-02) : elles tirent seules, chacune dans son secteur.
    pub armes: Vec<ArmeDeBord>,
    /// Hauteur de leurs affûts au-dessus de l'eau (m) ; 0 sans arme de bord.
    pub hauteur_tir: f32,
    /// Ravitailleur : il refait les pleins des autres à la mer, de ce qu'il a dans ses cales.
    pub ravitailleur: Option<Ravitailleur>,
    /// Surpressions de crête (psi) qui l'avarient puis le mettent hors de combat (G-05) ; sa barre de vie perdue (sur
    /// 255) en suit la part ([`IMMOBILISE`]).
    pub souffle: [f32; 2],
    /// Part de sa vitesse qui lui reste une fois avarié, plus de 0 : il rallie un port par ses propres moyens.
    pub allure_avarie: f32,
    /// Ce que coûte sa réparation, à quai d'un port tenu.
    pub reparation: Reparation,
}

/// Ce que prennent les cales d'un navire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Cargaison {
    /// Tout : des soutes et des cales, ou des citernes et des conteneurs sur le pont.
    #[default]
    Mixte = 0,
    /// Des liquides en vrac seulement : un pétrolier.
    Liquide = 1,
    /// Tout sauf eux : un vraquier, un porte-conteneurs.
    Seche = 2,
}

impl Cargaison {
    /// Elles prennent en vrac une ressource comptée en `unite`.
    pub fn prend(self, unite: UniteCompte) -> bool {
        match self {
            Cargaison::Mixte => true,
            Cargaison::Liquide => unite == UniteCompte::Litre,
            Cargaison::Seche => unite != UniteCompte::Litre,
        }
    }

    /// Elles prennent caisses, palettes et conteneurs, quoi qu'ils contiennent : tous, sauf les citernes d'un
    /// pétrolier. Un liquide en bidons se range comme du sec.
    pub fn emballages(self) -> bool {
        self != Cargaison::Liquide
    }

    fn lire(r: &mut Reader<'_>) -> Result<Cargaison> {
        match r.u8()? {
            0 => Ok(Cargaison::Mixte),
            1 => Ok(Cargaison::Liquide),
            2 => Ok(Cargaison::Seche),
            _ => Err(Invalid),
        }
    }
}

/// Moteurs d'un navire, et ce qu'ils brûlent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Propulsion {
    /// Carburant.
    pub carburant: IdRessource,
    /// Réservoir (L).
    pub reservoir: f32,
    /// Consommation (L/m).
    pub consommation: f32,
    /// Seuil de l'alerte « carburant bas » (D-04), part du réservoir.
    pub seuil_bas: f32,
}

impl Propulsion {
    /// Distance (m) qu'il parcourt avec `litres` de carburant.
    pub fn autonomie(&self, litres: f32) -> f64 {
        f64::from(litres) / f64::from(self.consommation)
    }
}

/// Canon d'un navire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanonNaval {
    /// Arme à tir indirect.
    pub arme: IdArme,
    /// Obus à bord, de la première munition de l'arme.
    pub dotation: u16,
}

/// Postes de ravitaillement à la mer d'un navire.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ravitailleur {
    /// Il ravitaille les navires à moins de cette distance (m).
    pub portee: f32,
    /// Débit (kg/s), partagé entre eux.
    pub debit: f32,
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
    pub(super) fn ecrire(&self, w: &mut Writer, c: &Contenu) {
        for v in [
            self.vitesse,
            self.virage,
            self.tirant_eau,
            self.longueur,
            self.largeur,
            self.portee_bruit,
            self.chargement,
            self.charge,
            self.mer,
        ] {
            w.f32(v);
        }
        for v in [self.passagers, self.colons, self.vehicules, self.embarcations, self.lits] {
            w.u16(v);
        }
        w.u8(u8::from(self.embarcation));
        w.u8(self.cargaison as u8);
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
        ecrire_option(w, self.propulsion.as_ref(), |x, w| {
            w.u16(x.carburant.0);
            for v in [x.reservoir, x.consommation, x.seuil_bas] {
                w.f32(v);
            }
        });
        ecrire_option(w, self.canon.as_ref(), |x, w| {
            w.u16(x.arme.0);
            w.u16(x.dotation);
        });
        ArmeDeBord::ecrire_liste(&self.armes, w, c);
        w.f32(self.hauteur_tir);
        ecrire_option(w, self.ravitailleur.as_ref(), |x, w| {
            w.f32(x.portee);
            w.f32(x.debit);
        });
        for v in [self.souffle[0], self.souffle[1], self.allure_avarie] {
            w.f32(v);
        }
        self.reparation.ecrire(w);
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; il désigne des objets déjà lus.
    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu, id: String) -> Result<TypeNavire> {
        let mut f = [0.0f32; 9];
        for v in &mut f {
            *v = fini(r)?;
        }
        let [vitesse, virage, tirant_eau, longueur, largeur, portee_bruit, chargement, charge, mer] = f;
        let (passagers, colons) = (r.u16()?, r.u16()?);
        let (vehicules, embarcations, lits) = (r.u16()?, r.u16()?, r.u16()?);
        let embarcation = match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err(Invalid),
        };
        let cargaison = Cargaison::lire(r)?;
        if vitesse <= 0.0
            || virage <= 0.0
            || tirant_eau < 0.0
            || longueur <= 0.0
            || largeur <= 0.0
            || portee_bruit < 0.0
            || chargement < 0.0
            || charge < 0.0
            || mer < 0.0
            || (!embarcation && chargement > 0.0)
            || colons > passagers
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
        let positif = |r: &mut Reader| fini(r).and_then(|x| if x > 0.0 { Ok(x) } else { Err(Invalid) });
        let propulsion = lire_option(r, |r| {
            let carburant = ressource(r, c)?;
            let (reservoir, consommation, seuil_bas) = (positif(r)?, positif(r)?, fini(r)?);
            let valide = (0.0..=1.0).contains(&seuil_bas);
            valide.then_some(Propulsion { carburant, reservoir, consommation, seuil_bas }).ok_or(Invalid)
        })?;
        let canon = lire_option(r, |r| {
            let (arme, dotation) = (IdArme(r.u16()?), r.u16()?);
            let tire = c.armes.get(usize::from(arme.0)).is_some_and(|a| a.indirect.is_some());
            (tire && dotation > 0).then_some(CanonNaval { arme, dotation }).ok_or(Invalid)
        })?;
        let (armes, hauteur_tir) = (ArmeDeBord::lire_liste(r, c)?, fini(r)?);
        // Au-delà de cette hauteur, un tir ne tient pas dans un `TirVue` ; sans arme, elle n'a pas de sens.
        if !(0.0..=HAUTEUR_TIR_MAX).contains(&hauteur_tir) || armes.is_empty() != (hauteur_tir == 0.0) {
            return Err(Invalid);
        }
        let ravitailleur = lire_option(r, |r| Ok(Ravitailleur { portee: positif(r)?, debit: positif(r)? }))?;
        let souffle = [positif(r)?, positif(r)?];
        let allure_avarie = positif(r)?;
        if souffle[0] > souffle[1] || allure_avarie > 1.0 {
            return Err(Invalid);
        }
        let reparation = Reparation::lire(r, c)?;
        Ok(TypeNavire {
            id,
            vitesse,
            virage,
            tirant_eau,
            longueur,
            largeur,
            passagers,
            colons,
            vehicules,
            embarcations,
            lits,
            embarcation,
            portee_bruit,
            chargement,
            charge,
            cargaison,
            pont,
            mer,
            propulsion,
            canon,
            armes,
            hauteur_tir,
            ravitailleur,
            souffle,
            allure_avarie,
            reparation,
        })
    }
}
