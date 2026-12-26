//! Armes (SYSTEMES, combat) : munitions, tir indirect, dotations des unités.

#[allow(unused_imports)]
use super::*;

/// Indice d'une arme dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdArme(pub u16);

/// Arme compilée (balles) : temps en secondes, distances en mètres.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeArme {
    /// Identifiant.
    pub id: String,
    /// Munitions qu'elle tire, dans l'ordre de préférence : elle tire la première qu'elle a
    /// (1 à [`MAX_MUNITIONS_ARME`], ressources différentes).
    pub munitions: Vec<MunitionArme>,
    /// Portée de tir (m).
    pub portee: f32,
    /// Portée sur un zombie qui erre (m) : on ne réveille pas la horde de loin.
    pub portee_errants: f32,
    /// Secondes entre deux coups d'une rafale.
    pub intervalle: f32,
    /// Coups par rafale, [min, max].
    pub rafale: [u16; 2],
    /// Pause entre deux rafales (s), [min, max].
    pub pause: [f32; 2],
    /// Coups par chargeur.
    pub chargeur: u16,
    /// Rechargement (s).
    pub rechargement: f32,
    /// Temps de réaction au premier contact (s), [min, max].
    pub reaction: [f32; 2],
    /// Probabilité d'abattre au contact.
    pub touche_pres: f32,
    /// Distance de décroissance de la probabilité (m).
    pub distance_touche: f32,
    /// Probabilité plancher, au loin.
    pub touche_plancher: f32,
    /// Facteur de la probabilité quand le tireur se déplace.
    pub facteur_mouvement: f32,
    /// Portée du bruit d'un tir (m) : les zombies qui l'entendent y vont (ZOMBIES.md).
    pub portee_bruit: f32,
    /// Arme en tourelle (canon, coaxiale) : elle ne tire que dans l'axe de la tourelle,
    /// qui tourne vers la cible à la vitesse du véhicule ; sinon, tout autour (tourelleau,
    /// arme individuelle).
    pub tourelle: bool,
    /// Tir indirect (artillerie) : l'arme ne choisit pas ses cibles, elle tire sur ordre
    /// (mission de feu, D-02) des obus qui volent jusqu'à leur point d'impact ; ses
    /// munitions ont chacune leur obus. Elle ne tire jamais au contact.
    pub indirect: Option<TirIndirect>,
    /// Zombies au moins dans le rayon d'effet de sa munition, autour de la cible, pour
    /// qu'elle tire (au moins 1) : une roquette ou un missile antichar ne part que sur un
    /// groupe, pas sur un zombie seul (1 : tout zombie).
    pub groupe_min: u16,
    /// Arme servie à deux (mitrailleuse sur trépied, poste de missile, fusil d'élite) : ce que perd
    /// son tireur sans second à côté de lui ; `None` : il s'en sert aussi bien seul.
    pub servie: Option<ArmeServie>,
    /// Longueur de tuyaux d'une lance à incendie (m) : elle prend son eau à un engin arrêté à cette distance au plus,
    /// dont la lance porte la sienne ; 0 : elle a sa propre citerne. Sa dotation est ce que tiennent les tuyaux.
    pub tuyaux: f32,
}

/// Longueur de tuyaux au plus (m) : la recherche d'un engin autour d'une lance.
pub const TUYAUX_MAX: f32 = 500.0;

/// Arme servie à deux (D-02) : un second l'approvisionne, ou observe pour le tireur. Ses autres
/// chiffres sont ceux de l'arme servie ; ceux-ci les corrigent quand le tireur est seul.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArmeServie {
    /// Le second se tient à cette distance du tireur au plus (m).
    pub portee: f32,
    /// Seul : facteur du temps de rechargement (au moins 1).
    pub rechargement_seul: f32,
    /// Seul : facteur de la probabilité d'abattre, dans [0, 1].
    pub precision_seul: f32,
}

/// Tir indirect d'une arme (artillerie) : mètres, secondes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TirIndirect {
    /// Portée minimale (m).
    pub portee_min: f32,
    /// Portée maximale (m) : une mission de feu plus loin est refusée.
    pub portee_max: f32,
    /// Mise en batterie, de l'arrêt au premier coup (s).
    pub mise_en_batterie: f32,
}

/// Munitions au plus d'une arme.
pub const MAX_MUNITIONS_ARME: usize = 4;

/// Une munition d'une arme et son effet (RESOURCES.md : une ressource par variante).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MunitionArme {
    /// Ressource.
    pub ressource: IdRessource,
    /// Rayon d'effet d'un projectile explosif (m) : 0 pour une balle ou un obus flèche, qui
    /// n'atteint que le zombie visé ; au-delà, l'obus éclate au point d'impact et tue dans ce rayon.
    pub rayon_effet: f32,
    /// Efficacité sur un zombie, dans [0, 1] : facteur de la probabilité d'abattre (un obus
    /// flèche traverse le zombie sans l'arrêter : faible).
    pub efficacite: f32,
    /// Tir indirect : l'obus tiré (vol, souffle, feu, bruit), décrit comme une bombe ; `None`
    /// pour une arme à tir direct.
    pub obus: Option<IdBombe>,
    /// Munition incendiaire (lance-flammes, grenade incendiaire ; tir direct seulement) : au
    /// lieu d'abattre, elle enflamme le zombie touché (ceux de son rayon d'effet) et allume la
    /// végétation au point d'impact.
    pub incendiaire: bool,
    /// Eau (lance à incendie, A-06 ; tir direct seulement) : un coup est un litre, il vise les
    /// flammes et jamais un zombie, et mouille son point d'impact.
    pub extinction: Option<Extinction>,
    /// Vitesse du projectile au départ (m/s), tir direct : le coup produit son effet à son
    /// arrivée, et les clients dessinent le projectile à cette vitesse ; 0 au tir indirect, où
    /// l'obus vole comme une bombe.
    pub vitesse: f32,
}

impl TypeArme {
    /// Lance à incendie : elle combat le feu ([`MunitionArme::extinction`]).
    pub fn lance(&self) -> bool {
        self.munitions.first().is_some_and(|m| m.extinction.is_some())
    }

    /// Probabilité qu'un coup de la munition `m` abatte un zombie à `distance` m.
    pub fn probabilite(&self, m: usize, distance: f32, en_mouvement: bool) -> f32 {
        let p = self.touche_pres * (-distance / self.distance_touche).exp() + self.touche_plancher;
        let e = self.munitions.get(m).map_or(0.0, |x| x.efficacite);
        (if en_mouvement { p * self.facteur_mouvement } else { p } * e).clamp(0.0, 1.0)
    }

    /// Facteurs du temps de rechargement et de la probabilité d'abattre, selon que le tireur a son
    /// second à côté de lui (`secondee`) ou est seul.
    pub fn facteurs(&self, secondee: bool) -> (f32, f32) {
        self.servie.filter(|_| !secondee).map_or((1.0, 1.0), |s| (s.rechargement_seul, s.precision_seul))
    }
}

/// Une arme d'une unité et ses coups au départ, munition par munition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dotation {
    /// Arme.
    pub arme: IdArme,
    /// Coups portés au départ, par munition de l'arme (dans son ordre) ; 0 au-delà.
    pub coups: [u32; MAX_MUNITIONS_ARME],
    /// Ces coups sont pour le tireur qu'il seconde (pourvoyeur, D-02) : il ne tire pas avec cette
    /// arme, il les lui passe.
    pub a_passer: bool,
}

impl Dotation {
    /// Coups au départ, toutes munitions.
    pub fn total(&self) -> u32 {
        self.coups.iter().sum()
    }
}

pub(super) fn ecrire_dotation(w: &mut Writer, d: &Dotation, c: &Contenu) {
    w.u16(d.arme.0);
    let n = c.armes.get(d.arme.0 as usize).map_or(0, |a| a.munitions.len());
    for &k in d.coups.iter().take(n) {
        w.u32(k);
    }
    w.u8(u8::from(d.a_passer));
}

pub(super) fn lire_dotation(r: &mut Reader<'_>, c: &Contenu) -> Result<Dotation> {
    let arme = IdArme(r.u16()?);
    let t = c.armes.get(arme.0 as usize).ok_or(Invalid)?;
    let mut coups = [0; MAX_MUNITIONS_ARME];
    for k in coups.iter_mut().take(t.munitions.len()) {
        *k = r.u32()?;
    }
    let a_passer = match r.u8()? {
        0 => false,
        1 => true,
        _ => return Err(Invalid),
    };
    // On ne passe de coups qu'au tireur d'une arme servie à deux.
    if a_passer && t.servie.is_none() {
        return Err(Invalid);
    }
    Ok(Dotation { arme, coups, a_passer })
}

impl TypeArme {
    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer, _: &Contenu) {
        w.u8(self.munitions.len() as u8);
        for m in &self.munitions {
            w.u16(m.ressource.0);
            w.f32(m.rayon_effet);
            w.f32(m.efficacite);
            match m.obus {
                None => w.u8(0),
                Some(b) => {
                    w.u8(1);
                    w.u16(b.0);
                }
            }
            w.u8(u8::from(m.incendiaire));
            feu::ecrire_option(w, m.extinction.as_ref(), Extinction::ecrire);
            w.f32(m.vitesse);
        }
        for v in [self.portee, self.portee_errants, self.intervalle] {
            w.f32(v);
        }
        w.u16(self.rafale[0]);
        w.u16(self.rafale[1]);
        w.f32(self.pause[0]);
        w.f32(self.pause[1]);
        w.u16(self.chargeur);
        for v in [self.rechargement, self.reaction[0], self.reaction[1], self.touche_pres, self.distance_touche] {
            w.f32(v);
        }
        w.f32(self.touche_plancher);
        w.f32(self.facteur_mouvement);
        w.f32(self.portee_bruit);
        w.u8(u8::from(self.tourelle));
        match self.indirect {
            None => w.u8(0),
            Some(t) => {
                w.u8(1);
                for v in [t.portee_min, t.portee_max, t.mise_en_batterie] {
                    w.f32(v);
                }
            }
        }
        w.u16(self.groupe_min);
        feu::ecrire_option(w, self.servie.as_ref(), ArmeServie::ecrire);
        w.f32(self.tuyaux);
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; il désigne des objets déjà lus.
    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu, id: String) -> Result<TypeArme> {
        let k = usize::from(r.u8()?);
        if !(1..=MAX_MUNITIONS_ARME).contains(&k) {
            return Err(Invalid);
        }
        let mut munitions: Vec<MunitionArme> = Vec::with_capacity(k);
        for _ in 0..k {
            let m = MunitionArme {
                ressource: ressource(r, c)?,
                rayon_effet: fini(r)?,
                efficacite: fini(r)?,
                obus: match r.u8()? {
                    0 => None,
                    1 => Some(IdBombe(r.u16()?)),
                    _ => return Err(Invalid),
                },
                incendiaire: match r.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(Invalid),
                },
                extinction: feu::lire_option(r, Extinction::lire)?,
                vitesse: fini(r)?,
            };
            // Une vitesse au tir direct, aucune au tir indirect.
            let vitesse_attendue = m.obus.is_none();
            if m.rayon_effet < 0.0
                || !(0.0..=1.0).contains(&m.efficacite)
                || m.vitesse < 0.0
                || (m.vitesse > 0.0) != vitesse_attendue
                || (m.incendiaire && m.obus.is_some())
                || (m.extinction.is_some() && (m.incendiaire || m.obus.is_some() || m.rayon_effet > 0.0))
                || munitions.iter().any(|x| x.ressource == m.ressource)
            {
                return Err(Invalid);
            }
            munitions.push(m);
        }
        let (portee, portee_errants, intervalle) = (fini(r)?, fini(r)?, fini(r)?);
        let rafale = [r.u16()?, r.u16()?];
        let pause = [fini(r)?, fini(r)?];
        let chargeur = r.u16()?;
        let rechargement = fini(r)?;
        let reaction = [fini(r)?, fini(r)?];
        let (touche_pres, distance_touche, touche_plancher) = (fini(r)?, fini(r)?, fini(r)?);
        let facteur_mouvement = fini(r)?;
        let portee_bruit = fini(r)?;
        let tourelle = match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err(Invalid),
        };
        let indirect = match r.u8()? {
            0 => None,
            1 => {
                let (portee_min, portee_max, mise_en_batterie) = (fini(r)?, fini(r)?, fini(r)?);
                if !(0.0..portee_max).contains(&portee_min) || mise_en_batterie < 0.0 {
                    return Err(Invalid);
                }
                Some(TirIndirect { portee_min, portee_max, mise_en_batterie })
            }
            _ => return Err(Invalid),
        };
        // Tir indirect : chaque munition a son obus ; tir direct : aucune.
        if munitions.iter().any(|m| m.obus.is_some() != indirect.is_some()) {
            return Err(Invalid);
        }
        // Une lance ne tire que de l'eau : elle ne vise pas de zombie.
        if munitions.iter().any(|m| m.extinction.is_some() != munitions[0].extinction.is_some()) {
            return Err(Invalid);
        }
        let groupe_min = r.u16()?;
        let servie = feu::lire_option(r, ArmeServie::lire)?;
        // Ni l'équipe d'une pièce d'artillerie ni les servants d'une tourelle ne sont des unités.
        if servie.is_some() && (tourelle || indirect.is_some()) {
            return Err(Invalid);
        }
        let tuyaux = fini(r)?;
        if !(0.0..=TUYAUX_MAX).contains(&tuyaux) || tuyaux > 0.0 && munitions[0].extinction.is_none() {
            return Err(Invalid);
        }
        let valide = portee > 0.0
            && (0.0..=portee).contains(&portee_errants)
            && intervalle > 0.0
            && (1..=rafale[1]).contains(&rafale[0])
            && (0.0..=pause[1]).contains(&pause[0])
            && chargeur > 0
            && rechargement >= 0.0
            && (0.0..=reaction[1]).contains(&reaction[0])
            && distance_touche > 0.0
            && portee_bruit >= 0.0
            && groupe_min >= 1
            && [touche_pres, touche_plancher, facteur_mouvement].iter().all(|p| (0.0..=1.0).contains(p));
        if !valide {
            return Err(Invalid);
        }
        Ok(TypeArme {
            id,
            munitions,
            portee,
            portee_errants,
            intervalle,
            rafale,
            pause,
            chargeur,
            rechargement,
            reaction,
            touche_pres,
            distance_touche,
            touche_plancher,
            facteur_mouvement,
            portee_bruit,
            tourelle,
            indirect,
            groupe_min,
            servie,
            tuyaux,
        })
    }
}

impl ArmeServie {
    fn ecrire(&self, w: &mut Writer) {
        for v in [self.portee, self.rechargement_seul, self.precision_seul] {
            w.f32(v);
        }
    }

    fn lire(r: &mut Reader<'_>) -> Result<ArmeServie> {
        let s = ArmeServie { portee: fini(r)?, rechargement_seul: fini(r)?, precision_seul: fini(r)? };
        if s.portee <= 0.0 || s.rechargement_seul < 1.0 || !(0.0..=1.0).contains(&s.precision_seul) {
            return Err(Invalid);
        }
        Ok(s)
    }
}
