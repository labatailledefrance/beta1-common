//! Types d'unités : soldats et véhicules terrestres, motorisation, fret.

#[allow(unused_imports)]
use super::*;

/// Indice d'un type d'unité dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdUnite(pub u16);

/// Seuils du **réflexe d'abri** (D-02) : quand un groupe à pied sans ordre, au combat, embarque dans
/// un véhicule ou entre dans un bâtiment. Ce sont ceux du type de son chef.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Abri {
    /// Zombies en chasse autour du chef, par membre du groupe, à partir desquels il s'abrite.
    pub menace: f32,
    /// Distance au chef (m) où ils comptent.
    pub rayon_menace: f32,
    /// Part de son effectif perdue à partir de laquelle un seul suffit ; 1 : jamais.
    pub pertes: f32,
    /// Distance au chef (m) où il cherche un véhicule ou un bâtiment.
    pub portee: f32,
}

impl Abri {
    /// Un groupe de `n` membres, d'un effectif complet de `complet`, s'abrite-t-il de `zombies`
    /// en chasse ?
    pub fn decide(&self, n: u32, complet: u32, zombies: u32) -> bool {
        let perdus = complet.saturating_sub(n) as f32;
        let entame = self.pertes < 1.0 && perdus > 0.0 && perdus >= self.pertes * complet as f32;
        zombies > 0 && (entame || zombies as f32 >= self.menace * n as f32)
    }

    fn ecrire(self, w: &mut Writer) {
        for x in [self.menace, self.rayon_menace, self.pertes, self.portee] {
            w.f32(x);
        }
    }

    fn lire(r: &mut Reader<'_>) -> Result<Abri> {
        let a = Abri { menace: fini(r)?, rayon_menace: fini(r)?, pertes: fini(r)?, portee: fini(r)? };
        let valide = a.menace >= 0.0 && a.rayon_menace >= 0.0 && (0.0..=1.0).contains(&a.pertes) && a.portee >= 0.0;
        if valide { Ok(a) } else { Err(Invalid) }
    }
}

/// Le métier d'un mécanicien, un fantassin (SYSTEMES, véhicules) : à l'arrêt près d'un véhicule ou d'un aéronef qu'on répare
/// ou qu'on entretient, il fait avancer le travail plus vite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mecanicien {
    /// Distance où il travaille (m), au plus [`Mecanicien::PORTEE_MAX`].
    pub portee: f32,
    /// Ce qu'il ajoute à la vitesse du travail : 1 sans aucun mécanicien.
    pub gain: f32,
    /// Combien ils sont au plus sur un même engin.
    pub equipe: u8,
}

impl Mecanicien {
    /// Distance où il travaille, au plus (m) : moins d'une demi-tile, pour ne chercher que dans les voisines.
    pub const PORTEE_MAX: f32 = 200.0;
    /// Ce qu'une équipe entière ajoute au plus à la vitesse du travail.
    pub const GAIN_MAX: f32 = 4.0;

    fn ecrire(&self, w: &mut Writer) {
        w.f32(self.portee);
        w.f32(self.gain);
        w.u8(self.equipe);
    }

    fn lire(r: &mut Reader<'_>) -> Result<Mecanicien> {
        let m = Mecanicien { portee: fini(r)?, gain: fini(r)?, equipe: r.u8()? };
        let entiere = m.gain * f32::from(m.equipe);
        let valide = m.portee > 0.0 && m.portee <= Self::PORTEE_MAX && m.gain > 0.0;
        if valide && entiere > 0.0 && entiere <= Self::GAIN_MAX { Ok(m) } else { Err(Invalid) }
    }
}

/// Type d'unité compilé (UNITS.md) : un soldat, ou un véhicule terrestre (avec sa [`Motorisation`]).
#[derive(Debug, Clone, PartialEq)]
pub struct TypeUnite {
    /// Identifiant.
    pub id: String,
    /// Classe d'itinéraire sur le réseau routier.
    pub itineraire: IdItineraire,
    /// Vitesse de marche (m/s).
    pub vitesse_marche: f32,
    /// Vitesse de course (m/s).
    pub vitesse_course: f32,
    /// Armes, la principale d'abord ([`MAX_ARMES_UNITE`] au plus, chacune une fois).
    pub armes: Vec<Dotation>,
    /// Motorisation, pour un véhicule : carburant, passagers.
    pub vehicule: Option<Motorisation>,
    /// Seuil de l'alerte « munitions basses » (D-04) : part de la dotation, dans [0, 1],
    /// comparée arme par arme.
    pub seuil_alerte: f32,
    /// Seuils du réflexe d'abri (D-02) d'un groupe à pied qu'il commande.
    pub abri: Abri,
    /// Équipe sanitaire (A-16) : elle manipule les corps sans risque de tomber malade.
    pub sanitaire: bool,
    /// Civil (A-18), un fantassin : un colon mobilisé, ouvrier ou milicien. Il mange les vivres des
    /// colons, pas des rations ([`Catalogue::repas`]).
    pub civil: bool,
    /// Poste à l'arrière d'un amputé de ce type, pertinent pour son métier (A-18) : un autre
    /// type d'unité, non combattant ; sans poste, l'amputé devient blessé de guerre.
    pub reaffectation: Option<IdUnite>,
    /// Infirmier de combat (A-18), un fantassin : il soigne les blessés légers à portée avec
    /// sa trousse (le matériel médical de son inventaire) et stabilise les blessés graves
    /// ([`ReglesSante`]).
    pub infirmier: bool,
    /// Mécanicien, un fantassin : il hâte les réparations et les entretiens près de lui.
    pub mecanicien: Option<Mecanicien>,
    /// JTAC : distance (m) sous laquelle il guide une frappe (bombe, obus, roquette) sur son
    /// point visé, qui a alors la précision de sa bombe ; 0 : il ne guide pas.
    pub guidage: f32,
    /// Rayon (m) de ses drones de reconnaissance : les tiles à cette distance s'activent ;
    /// 0 : sans drones. Ceux d'un fantassin marchent sur ses piles ([`TypeUnite::drones`]).
    pub reconnaissance: f32,
    /// Expérience au départ, dans [0, 1] (A-18) : celle des forces spéciales.
    pub experience: f32,
    /// Inventaire d'un fantassin (D-05) ; `None` : il ne porte que ses munitions.
    pub inventaire: Option<Inventaire>,
    /// Vue la nuit (A-11) ; `None` : une vision ou une optique de nuit, il voit comme le jour (ou il
    /// n'a pas d'arme, sa vue ne sert pas).
    pub vue_de_nuit: Option<VueDeNuit>,
    /// Un fantassin a une optique de nuit, qui marche sur ses piles ([`Provisions::piles`]) : `vue_de_nuit` est celle
    /// qui lui reste sans elles ([`TypeUnite::nuit`]).
    pub optique: bool,
    /// Un fantassin a un appareil respiratoire (pompier, A-06) : la fumée d'un incendie ne l'intoxique pas.
    pub respirateur: bool,
    /// Officier ou chef d'un échelon au-dessus du groupe (D-01, A-18) : distance (m) à laquelle sa présence fait, sur
    /// tout soldat, ce que le chef de son groupe fait sur les siens ([`ReglesSante::rayon_chef`]) ; 0 : il n'en est pas un.
    pub commandement: f32,
    /// Réflexe de ravitaillement (D-02) : distance (m) où il va seul se refaire à un dépôt, puis revient à sa place ; 0 :
    /// jamais.
    pub ravitaillement: f32,
}

/// Portée de commandement d'une unité au plus (m) : moins d'une demi-tile, pour ne chercher que dans les voisines.
pub const COMMANDEMENT_MAX: f32 = 500.0;

/// Distance au plus où une unité va se refaire seule (m) : au-delà, elle n'est plus à sa place.
pub const RAVITAILLEMENT_MAX: f32 = 5_000.0;

/// Armes d'une unité au plus.
pub const MAX_ARMES_UNITE: usize = 4;

/// Hauteur de croisière au plus d'un aéronef armé (m) : celle d'un tir vu par le client.
pub const HAUTEUR_TIR_MAX: f32 = 255.0;

/// Portée de guidage au plus d'un JTAC ou d'un aéronef (m).
pub const GUIDAGE_MAX: f32 = 20_000.0;

/// Rayon des drones de reconnaissance au plus (m) : il active les tiles qu'il couvre.
pub const RECONNAISSANCE_MAX: f32 = 5_000.0;

/// Écrit qui est à bord d'un véhicule : places, conduite, abri, soins et tir.
fn ecrire_bord(w: &mut Writer, v: &Motorisation) {
    w.u16(v.places);
    w.u8(u8::from(v.conducteur) | u8::from(v.ouvert.is_some()) << 1 | u8::from(v.soins) << 2);
    if let Some(x) = v.ouvert {
        w.u8(x.equipage);
    }
    w.u16(v.tireurs);
}

/// Qui est à bord d'un véhicule, tel que lu ([`ecrire_bord`]) : les champs de même nom de [`Motorisation`].
struct Bord {
    places: u16,
    conducteur: bool,
    soins: bool,
    ouvert: Option<Ouvert>,
    tireurs: u16,
}

/// Lit qui est à bord d'un véhicule.
fn lire_bord(r: &mut Reader<'_>) -> Result<Bord> {
    let (places, drapeaux) = (r.u16()?, r.u8()?);
    if drapeaux & !7 != 0 {
        return Err(Invalid);
    }
    let (conducteur, soins) = (drapeaux & 1 != 0, drapeaux & 4 != 0);
    let ouvert = if drapeaux & 2 != 0 { Some(Ouvert { equipage: r.u8()? }) } else { None };
    let tireurs = r.u16()?;
    // Une place pour qui conduit et pour qui l'on soigne ; un équipage, ou un passager au volant.
    let valide = (places > 0 || !(conducteur || soins))
        && ouvert.is_none_or(|x| (x.equipage == 0) == conducteur)
        && tireurs <= places;
    if valide { Ok(Bord { places, conducteur, soins, ouvert, tireurs }) } else { Err(Invalid) }
}

impl TypeUnite {
    /// Arme principale, s'il en a une.
    pub fn arme(&self) -> Option<IdArme> {
        self.armes.first().map(|d| d.arme)
    }
    /// Sa vue la nuit avec `piles` piles sur lui ; `None` : comme le jour.
    pub fn nuit(&self, piles: f32) -> Option<VueDeNuit> {
        self.vue_de_nuit.filter(|_| !self.optique || piles <= 0.0)
    }
    /// Rayon (m) que surveillent ses drones avec `piles` piles sur lui ; 0 : aucun ne vole.
    pub fn drones(&self, piles: f32) -> f32 {
        if self.vehicule.is_some() || piles > 0.0 { self.reconnaissance } else { 0.0 }
    }
    /// Une personne à pied, pas un véhicule.
    pub fn a_pied(&self) -> bool {
        self.vehicule.is_none()
    }
}

/// Écrit des types d'unités, strictement croissants.
pub(super) fn ecrire_types(w: &mut Writer, unites: &[IdUnite]) {
    w.varint(unites.len() as u64);
    for u in unites {
        w.u16(u.0);
    }
}

/// Lit ce qu'écrit [`ecrire_types`] ; qu'ils existent, à l'appelant de le vérifier.
pub(super) fn lire_types(r: &mut Reader<'_>) -> Result<Vec<IdUnite>> {
    let k = r.count()?;
    let mut unites: Vec<IdUnite> = Vec::with_capacity(k / 2);
    for _ in 0..k {
        let u = IdUnite(r.u16()?);
        if unites.last().is_some_and(|p| *p >= u) {
            return Err(Invalid);
        }
        unites.push(u);
    }
    Ok(unites)
}

/// Motorisation d'un véhicule terrestre (SYSTEMES, véhicules) : il roule tant
/// qu'il a du carburant, emporte des passagers et s'entend. Mètres, secondes, litres.
#[derive(Debug, Clone, PartialEq)]
pub struct Motorisation {
    /// Passagers au plus (l'équipage n'en fait pas partie).
    pub places: u16,
    /// Il n'a pas d'équipage : un de ses passagers le conduit, et sans passager apte il ne roule pas. Un véhicule civil
    /// trouvé.
    pub conducteur: bool,
    /// Véhicule sanitaire (A-18) : il a de quoi panser et stabiliser les blessés qu'il emporte. Son équipage le fait ; sans
    /// équipage ([`Self::conducteur`]), un infirmier parmi ses passagers.
    pub soins: bool,
    /// Ouvert, il n'abrite pas ses occupants des morsures ; `None` : fermé.
    pub ouvert: Option<Ouvert>,
    /// Passagers qui peuvent tirer de leur arme sans descendre (trappes, benne), au plus [`Self::places`].
    pub tireurs: u16,
    /// Carburant.
    pub carburant: IdRessource,
    /// Carburant de secours : il en fait le plein là où le sien manque.
    pub secours: Option<IdRessource>,
    /// Contenance du réservoir (L).
    pub reservoir: f32,
    /// Consommation en roulant (L/m).
    pub consommation: f32,
    /// Débit du plein à l'arrêt, depuis un dépôt (L/s).
    pub debit_plein: f32,
    /// Portée du bruit du moteur en marche (m) : les zombies qui l'entendent y vont.
    pub portee_bruit: f32,
    /// Écart entre deux véhicules d'une formation, ou au déploiement (m).
    pub ecart: f32,
    /// Gabarit au sol : longueur hors tout (m), canon compris.
    pub longueur: f32,
    /// Gabarit au sol : largeur hors tout (m), au plus la longueur.
    pub largeur: f32,
    /// Masse en ordre de combat (kg) : ce qu'il pèse dans la soute d'un avion ([`SouteVehicules`]).
    pub masse: f32,
    /// Vitesse de rotation de la tourelle (rad/s) ; 0 : pas de tourelle.
    pub vitesse_tourelle: f32,
    /// Seuil de l'alerte « carburant bas » (D-04) : part du réservoir, dans [0, 1].
    pub seuil_alerte: f32,
    /// Surpressions de crête (psi) qui l'immobilisent puis le détruisent (G-05) : les seuils de sa
    /// catégorie de blindage ; sa barre de vie perdue (sur 255) en suit la part ([`IMMOBILISE`]).
    pub souffle: [f32; 2],
    /// Profondeur d'eau qu'il passe à gué (m) : au-delà, son moteur se noie (A-11).
    pub gue: f32,
    /// Fret : ce qu'il emporte en plus de ses passagers et des munitions de ses armes ;
    /// `None` : rien (un blindé). Un véhicule qui a du fret est un véhicule logistique.
    pub fret: Option<Fret>,
    /// Ce que porte son fret quand il entre en jeu (travures d'un poseur de pont) : (ressource, quantité), ressources
    /// strictement croissantes ; vide sans fret.
    pub dotation: Vec<(IdRessource, f32)>,
    /// Dépanneur : ce qu'il remorque ; `None` : rien.
    pub depannage: Option<Depannage>,
    /// Engin du génie : ce qu'il vaut sur un chantier ; `None` : il n'y travaille pas.
    pub travaux: Option<Travaux>,
    /// Ce que coûte sa réparation en atelier.
    pub reparation: Reparation,
}

/// Un véhicule ouvert (SYSTEMES, véhicules) : à l'arrêt, un zombie au contact mord ses occupants, les passagers d'abord,
/// puis l'équipage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ouvert {
    /// Son équipage implicite ; 0 pour un véhicule qu'un passager conduit ([`Motorisation::conducteur`]), et pour lui seul.
    /// Perdu, il faut un passager pour conduire.
    pub equipage: u8,
}

/// Ce qu'un dépanneur a de plus qu'un autre véhicule (SYSTEMES, véhicules) : il attelle un véhicule
/// immobilisé et le remorque. Un porte-char en est un, qui a un [`Plateau`].
#[derive(Debug, Clone, PartialEq)]
pub struct Depannage {
    /// Classes d'itinéraire des véhicules qu'il remorque, strictement croissantes, au moins une.
    pub classes: Vec<IdItineraire>,
    /// Sa vitesse au plus, un véhicule derrière lui (m/s).
    pub vitesse: f32,
    /// Temps qu'il met à l'atteler (s).
    pub attelage: f32,
    /// Porte-char : il porte le véhicule au lieu de le tirer, et en prend aussi un en état de rouler.
    pub plateau: Option<Plateau>,
}

/// Le plateau d'un porte-char.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plateau {
    /// Classe d'itinéraire du porte-char, un véhicule dessus ; à vide, c'est celle de son type.
    pub charge: IdItineraire,
    /// Milieu du plateau, en arrière du centre du porte-char (m).
    pub recul: f32,
    /// Hauteur du plancher au-dessus du sol (m).
    pub hauteur: f32,
}

/// Ce qu'un engin du génie a de plus qu'un autre véhicule (CONSTRUCTIONS.md) : il bâtit les constructions dont il
/// est un des bâtisseurs, à la place de plusieurs personnes, et brûle du carburant à l'ouvrage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Travaux {
    /// Bâtisseurs qu'il vaut, au moins un.
    pub bras: u16,
    /// Consommation au travail, à l'arrêt (L/s).
    pub consommation: f32,
}

/// Réparation d'un véhicule en atelier, d'un navire ou d'un aéronef, d'une barre de vie vide à pleine, ou
/// [entretien](Entretien) d'un aéronef ; une avarie partielle en coûte sa part.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Reparation {
    /// Pièces et liquides pris au dépôt : (ressource, quantité), ressources strictement croissantes.
    pub cout: Vec<(IdRessource, f32)>,
    /// Durée (s), plus de 0.
    pub duree: f32,
}

impl Reparation {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        ecrire_lots(w, &self.cout);
        w.f32(self.duree);
    }

    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu) -> Result<Reparation> {
        let x = Reparation { cout: lire_lots(r, c)?, duree: fini(r)? };
        if x.duree > 0.0 { Ok(x) } else { Err(Invalid) }
    }
}

fn ecrire_depannage(w: &mut Writer, depannage: &Option<Depannage>) {
    match depannage {
        None => w.u8(0),
        Some(d) => {
            w.u8(d.classes.len() as u8);
            for x in &d.classes {
                w.u8(x.0);
            }
            w.f32(d.vitesse);
            w.f32(d.attelage);
            w.u8(u8::from(d.plateau.is_some()));
            if let Some(p) = d.plateau {
                w.u8(p.charge.0);
                w.f32(p.recul);
                w.f32(p.hauteur);
            }
        }
    }
}

/// Lit ce qu'écrit [`ecrire_depannage`] : des classes connues, triées, sans doublon.
fn lire_depannage(r: &mut Reader<'_>, c: &Contenu) -> Result<Option<Depannage>> {
    let n = usize::from(r.u8()?);
    if n == 0 {
        return Ok(None);
    }
    let mut classes: Vec<IdItineraire> = Vec::with_capacity(n);
    for _ in 0..n {
        let x = IdItineraire(r.u8()?);
        if usize::from(x.0) >= c.itineraires.len() || classes.last().is_some_and(|p| *p >= x) {
            return Err(Invalid);
        }
        classes.push(x);
    }
    let (vitesse, attelage) = (fini(r)?, fini(r)?);
    if vitesse <= 0.0 || attelage < 0.0 {
        return Err(Invalid);
    }
    let plateau = match r.u8()? {
        0 => None,
        1 => Some(Plateau { charge: IdItineraire(r.u8()?), recul: fini(r)?, hauteur: fini(r)? }),
        _ => return Err(Invalid),
    };
    if plateau.is_some_and(|p| usize::from(p.charge.0) >= c.itineraires.len() || p.recul < 0.0 || p.hauteur < 0.0) {
        return Err(Invalid);
    }
    Ok(Some(Depannage { classes, vitesse, attelage, plateau }))
}

fn ecrire_travaux(w: &mut Writer, travaux: Option<Travaux>) {
    w.u16(travaux.map_or(0, |t| t.bras));
    if let Some(t) = travaux {
        w.f32(t.consommation);
    }
}

fn lire_travaux(r: &mut Reader<'_>) -> Result<Option<Travaux>> {
    match r.u16()? {
        0 => Ok(None),
        bras => match fini(r)? {
            consommation if consommation >= 0.0 => Ok(Some(Travaux { bras, consommation })),
            _ => Err(Invalid),
        },
    }
}

/// Barre de vie perdue (sur 255) à partir de laquelle un véhicule est immobilisé : la moitié.
pub const IMMOBILISE: u8 = 128;

/// Fret d'un véhicule logistique (SYSTEMES, cargaison ; D-05) : des lots de ressources,
/// limités par la masse et le volume, et une citerne pour un liquide à la fois.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fret {
    /// Charge utile (kg) : masse au plus des lots, citerne comprise.
    pub masse: f32,
    /// Volume utile du plateau (L), hors citerne.
    pub volume: f32,
    /// Contenance de la citerne (L), pour une ressource comptée au litre ; 0 : pas de citerne
    /// (un liquide voyage alors en jerricans ou en fûts sur le plateau).
    pub citerne: f32,
    /// Débit du chargement et du déchargement (kg/s) : grue, hayon, équipage.
    pub debit: f32,
    /// Temps qu'il met à prendre ou à poser un conteneur plein (s) : grue ou bras hydraulique ;
    /// 0 : il ne peut pas en porter.
    pub levage: f32,
}

pub(super) fn ecrire_fret(w: &mut Writer, fret: &Option<Fret>) {
    match fret {
        None => w.u8(0),
        Some(f) => {
            w.u8(1);
            for x in [f.masse, f.volume, f.citerne, f.debit, f.levage] {
                w.f32(x);
            }
        }
    }
}

/// Lit ce qu'écrit [`ecrire_fret`] : charge utile et débit positifs, volume, citerne et levage
/// positifs ou nuls.
pub(super) fn lire_fret(r: &mut Reader<'_>) -> Result<Option<Fret>> {
    match r.u8()? {
        0 => Ok(None),
        1 => {
            let (masse, volume, citerne, debit, levage) = (fini(r)?, fini(r)?, fini(r)?, fini(r)?, fini(r)?);
            let f = Fret { masse, volume, citerne, debit, levage };
            if !(f.masse > 0.0 && f.volume >= 0.0 && f.citerne >= 0.0 && f.debit > 0.0 && f.levage >= 0.0) {
                return Err(Invalid);
            }
            Ok(Some(f))
        }
        _ => Err(Invalid),
    }
}

impl TypeUnite {
    /// Bâtisseurs qu'elle vaut sur un chantier : une personne, un ; un engin du génie, plusieurs ; un autre véhicule,
    /// aucun.
    pub fn bras(&self) -> u16 {
        self.vehicule.as_ref().map_or(1, |v| v.travaux.map_or(0, |t| t.bras))
    }

    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer, c: &Contenu) {
        w.u8(self.itineraire.0);
        w.f32(self.vitesse_marche);
        w.f32(self.vitesse_course);
        w.f32(self.seuil_alerte);
        self.abri.ecrire(w);
        w.u8(self.armes.len() as u8);
        for d in &self.armes {
            ecrire_dotation(w, d, c);
        }
        match &self.vehicule {
            None => w.u8(0),
            Some(v) => {
                w.u8(1);
                ecrire_bord(w, v);
                ecrire_carburants(w, v.carburant, v.secours);
                for x in [v.reservoir, v.consommation, v.debit_plein, v.portee_bruit, v.ecart, v.longueur, v.largeur] {
                    w.f32(x);
                }
                w.f32(v.masse);
                for x in [v.vitesse_tourelle, v.seuil_alerte, v.souffle[0], v.souffle[1], v.gue] {
                    w.f32(x);
                }
                ecrire_fret(w, &v.fret);
                ecrire_lots(w, &v.dotation);
                ecrire_depannage(w, &v.depannage);
                ecrire_travaux(w, v.travaux);
                v.reparation.ecrire(w);
            }
        }
        let drapeaux = u8::from(self.sanitaire)
            | u8::from(self.reaffectation.is_some()) << 1
            | u8::from(self.infirmier) << 2
            | u8::from(self.civil) << 3
            | u8::from(self.optique) << 4
            | u8::from(self.respirateur) << 5
            | u8::from(self.mecanicien.is_some()) << 6;
        w.u8(drapeaux);
        if let Some(x) = self.reaffectation {
            w.u16(x.0);
        }
        if let Some(m) = self.mecanicien {
            m.ecrire(w);
        }
        for v in [self.guidage, self.reconnaissance, self.experience, self.commandement, self.ravitaillement] {
            w.f32(v);
        }
        inventaire::ecrire(w, &self.inventaire);
        vue::ecrire(w, self.vue_de_nuit);
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; il désigne des objets déjà lus.
    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu, id: String) -> Result<TypeUnite> {
        let itineraire = IdItineraire(r.u8()?);
        let vitesse_marche = fini(r)?;
        let vitesse_course = fini(r)?;
        let seuil_alerte = fini(r)?;
        let abri = Abri::lire(r)?;
        if itineraire.0 as usize >= c.itineraires.len()
            || vitesse_marche <= 0.0
            || vitesse_course < vitesse_marche
            || !(0.0..=1.0).contains(&seuil_alerte)
        {
            return Err(Invalid);
        }
        let n_armes = usize::from(r.u8()?);
        if n_armes > MAX_ARMES_UNITE {
            return Err(Invalid);
        }
        let mut armes: Vec<Dotation> = Vec::with_capacity(n_armes);
        for _ in 0..n_armes {
            let d = lire_dotation(r, c)?;
            if armes.iter().any(|x| x.arme == d.arme) {
                return Err(Invalid);
            }
            armes.push(d);
        }
        let vehicule = match r.u8()? {
            0 => None,
            1 => {
                let Bord { places, conducteur, soins, ouvert, tireurs } = lire_bord(r)?;
                let (carburant, secours) = lire_carburants(r, c)?;
                let (reservoir, consommation, debit_plein) = (fini(r)?, fini(r)?, fini(r)?);
                let (portee_bruit, ecart) = (fini(r)?, fini(r)?);
                let (longueur, largeur, masse) = (fini(r)?, fini(r)?, fini(r)?);
                let (vitesse_tourelle, seuil_alerte) = (fini(r)?, fini(r)?);
                let souffle = [fini(r)?, fini(r)?];
                let gue = fini(r)?;
                let fret = lire_fret(r)?;
                let dotation = lire_lots(r, c)?;
                let depannage = lire_depannage(r, c)?;
                let travaux = lire_travaux(r)?;
                let reparation = Reparation::lire(r, c)?;
                let valide = vitesse_tourelle >= 0.0
                    && (0.0..=1.0).contains(&seuil_alerte)
                    && reservoir.min(debit_plein).min(ecart).min(largeur).min(masse) > 0.0
                    && consommation >= 0.0
                    && portee_bruit >= 0.0
                    && gue >= 0.0
                    && 0.0 < souffle[0]
                    && souffle[0] <= souffle[1]
                    && (fret.is_some() || dotation.is_empty())
                    && largeur <= longueur;
                if !valide {
                    return Err(Invalid);
                }
                Some(Motorisation {
                    places,
                    conducteur,
                    soins,
                    ouvert,
                    tireurs,
                    carburant,
                    secours,
                    reservoir,
                    consommation,
                    debit_plein,
                    portee_bruit,
                    ecart,
                    longueur,
                    largeur,
                    masse,
                    vitesse_tourelle,
                    seuil_alerte,
                    souffle,
                    gue,
                    fret,
                    dotation,
                    depannage,
                    travaux,
                    reparation,
                })
            }
            _ => return Err(Invalid),
        };
        // Une arme en tourelle demande un véhicule qui a une tourelle.
        let tourelle = vehicule.as_ref().is_some_and(|v| v.vitesse_tourelle > 0.0);
        if armes.iter().any(|d| c.armes[d.arme.0 as usize].tourelle) && !tourelle {
            return Err(Invalid);
        }
        // Un pourvoyeur est à pied.
        if vehicule.is_some() && armes.iter().any(|d| d.a_passer) {
            return Err(Invalid);
        }
        let drapeaux = r.u8()?;
        if drapeaux & !127 != 0 {
            return Err(Invalid);
        }
        // Vérifiée une fois tous les types lus : elle peut viser un type d'après.
        let reaffectation = if drapeaux & 2 != 0 { Some(IdUnite(r.u16()?)) } else { None };
        let mecanicien = if drapeaux & 64 != 0 { Some(Mecanicien::lire(r)?) } else { None };
        let (infirmier, civil, optique) = (drapeaux & 4 != 0, drapeaux & 8 != 0, drapeaux & 16 != 0);
        let respirateur = drapeaux & 32 != 0;
        let (guidage, reconnaissance, experience) = (fini(r)?, fini(r)?, fini(r)?);
        let (commandement, ravitaillement) = (fini(r)?, fini(r)?);
        let inventaire = inventaire::lire(r)?;
        let vue_de_nuit = vue::lire(r)?;
        // Un infirmier, un mécanicien, un civil, un officier est un fantassin, un inventaire, un respirateur est celui d'un
        // fantassin ;
        // drones, guidage et commandement à portée bornée. Des piles vont avec une optique ou des drones, et une optique avec la vue qui reste sans elles.
        let piles = inventaire.as_ref().is_some_and(|i| i.provisions.piles > 0.0);
        let metier = infirmier || mecanicien.is_some() || civil || commandement > 0.0;
        let valide = piles == (optique || reconnaissance > 0.0 && vehicule.is_none())
            && (!optique || vue_de_nuit.is_some())
            && !((metier || respirateur || inventaire.is_some()) && vehicule.is_some())
            && (0.0..=GUIDAGE_MAX).contains(&guidage)
            && (0.0..=RECONNAISSANCE_MAX).contains(&reconnaissance)
            && (0.0..=COMMANDEMENT_MAX).contains(&commandement)
            && (0.0..=RAVITAILLEMENT_MAX).contains(&ravitaillement)
            && (0.0..=1.0).contains(&experience);
        if !valide {
            return Err(Invalid);
        }
        Ok(TypeUnite {
            id,
            itineraire,
            vitesse_marche,
            vitesse_course,
            armes,
            vehicule,
            seuil_alerte,
            abri,
            sanitaire: drapeaux & 1 != 0,
            civil,
            reaffectation,
            infirmier,
            mecanicien,
            guidage,
            reconnaissance,
            experience,
            inventaire,
            vue_de_nuit,
            optique,
            respirateur,
            commandement,
            ravitaillement,
        })
    }
}
