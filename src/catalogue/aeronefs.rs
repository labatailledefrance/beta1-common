//! Aéronefs : voilure fixe et gabarits (B-07), chargements, largage de fret, armes de bord ; ce que porte et sert un avion
//! de transport est dans `transport`.

#[allow(unused_imports)]
use super::*;

/// Indice d'un type d'aéronef dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdAeronef(pub u16);

/// Une arme de bord d'un aéronef (mitrailleuse de sabord) ou d'un navire : elle tire seule, en vol ou à flot comme
/// posé ou à quai, sur ce qui est dans son secteur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArmeDeBord {
    /// Arme et coups au départ.
    pub dotation: Dotation,
    /// Milieu de son secteur de tir (rad depuis le nez, sens trigonométrique : +π/2 à gauche),
    /// dans [-π, π].
    pub axe: f32,
    /// Demi-ouverture de son secteur (rad), dans ]0, π].
    pub ouverture: f32,
}

impl ArmeDeBord {
    /// Écrit une liste d'armes de bord.
    pub(super) fn ecrire_liste(armes: &[ArmeDeBord], w: &mut Writer, c: &Contenu) {
        w.u8(armes.len() as u8);
        for x in armes {
            ecrire_dotation(w, &x.dotation, c);
            w.f32(x.axe);
            w.f32(x.ouverture);
        }
    }

    /// Lit une liste d'armes de bord, [`MAX_ARMES_UNITE`] au plus.
    pub(super) fn lire_liste(r: &mut Reader<'_>, c: &Contenu) -> Result<Vec<ArmeDeBord>> {
        let n = usize::from(r.u8()?);
        if n > MAX_ARMES_UNITE {
            return Err(Invalid);
        }
        let mut armes = Vec::with_capacity(n);
        for _ in 0..n {
            let dotation = lire_dotation(r, c)?;
            let (axe, ouverture) = (fini(r)?, fini(r)?);
            let tour = std::f32::consts::PI;
            if dotation.a_passer || !(-tour..=tour).contains(&axe) || ouverture <= 0.0 || ouverture > tour {
                return Err(Invalid);
            }
            armes.push(ArmeDeBord { dotation, axe, ouverture });
        }
        Ok(armes)
    }
}

/// Type d'aéronef compilé (UNITS.md, aérien) : vol, emport, carburant.
/// Mètres, secondes, litres.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeAeronef {
    /// Identifiant.
    pub id: String,
    /// Vitesse de croisière (m/s).
    pub vitesse: f32,
    /// Vitesse de montée et de descente (m/s).
    pub vitesse_verticale: f32,
    /// Hauteur de croisière au-dessus du sol (m).
    pub hauteur_croisiere: f32,
    /// Longueur, le long de son cap (m) : posé, il occupe `longueur` × `envergure` au sol.
    pub longueur: f32,
    /// Envergure, ou diamètre du rotor (m).
    pub envergure: f32,
    /// Passagers au plus.
    pub places: u16,
    /// Carburant.
    pub carburant: IdRessource,
    /// Carburant de secours : il en fait le plein là où le sien manque.
    pub secours: Option<IdRessource>,
    /// Contenance du réservoir (L).
    pub reservoir: f32,
    /// Consommation en vol (L/s).
    pub consommation: f32,
    /// Débit du plein au sol, depuis un dépôt (L/s).
    pub debit_plein: f32,
    /// Portée du bruit du rotor ou des réacteurs en vol (m) : les zombies qui l'entendent y vont.
    pub portee_bruit: f32,
    /// Avion : il décolle et atterrit sur une piste ; `None` : hélicoptère ou drone à voilure tournante.
    pub voilure_fixe: Option<VoilureFixe>,
    /// Chargements possibles, de 0 à [`MAX_CHARGEMENTS`] : le premier au départ ; le joueur
    /// en choisit un autre posé (ordre `Armer`), servi par un dépôt à portée.
    pub chargements: Vec<Chargement>,
    /// Largage de fret en plateformes sous voile (ordre Larguer), s'il en est capable.
    pub largage: Option<LargageFret>,
    /// Écopage (A-06) : il refait seul son plein d'eau sur un plan d'eau proche de son axe.
    pub ecopage: Option<Ecopage>,
    /// Fret : des lots de ressources, comme un véhicule logistique (un avion de transport) ;
    /// chargés et déchargés posé, à un dépôt à portée.
    pub fret: Option<Fret>,
    /// Soute à véhicules : ils y montent posé, par la rampe.
    pub soute: Option<SouteVehicules>,
    /// Ses passagers sautent en parachute (ordre Larguer).
    pub saut: Option<Saut>,
    /// Sièges éjectables : son équipage le quitte avant qu'il ne s'écrase.
    pub ejection: Option<Ejection>,
    /// Entretien : le temps de vol qu'il a devant lui, et ce que coûte de le refaire ; `None` : il s'en passe.
    pub entretien: Option<Entretien>,
    /// Hélicoptère : il fait monter et descendre au treuil.
    pub treuil: Option<Treuil>,
    /// Hélicoptère : il emporte un véhicule léger sous élingue.
    pub elingue: Option<Elingue>,
    /// Hélicoptère : il vide un navire de ses formations à pied.
    pub heliportage: Option<Heliportage>,
    /// Il ravitaille en vol ceux qui ont une [`Self::perche`].
    pub ravitailleur: Option<RavitailleurEnVol>,
    /// Perche de ravitaillement en vol : il prend du carburant à un [`Self::ravitailleur`].
    pub perche: bool,
    /// Drone léger sans piste ni personne à bord : lancé par catapulte, il monte en avançant ; récupéré, il descend sous un
    /// parachute.
    pub catapulte: bool,
    /// Portée (m) de sa désignation laser (drone MALE, nacelle, viseur ; D-02) : en vol à cette distance du point visé, il
    /// rend une frappe aussi précise qu'un JTAC ; 0 : il ne guide pas.
    pub guidage: f32,
    /// Plafond (m) qu'il lui faut pour voir le sol (A-11) : sous des nuages plus bas, il ne désigne, n'observe, ne largue
    /// ni ne tire plus rien, sauf une arme qui vise des coordonnées ([`TypeBombe::tous_temps`](super::TypeBombe::tous_temps)) ; 0 :
    /// il vole assez bas pour ne pas en dépendre.
    pub plafond: f32,
    /// Rayon (m) de sa reconnaissance en vol (drone : Spy'Ranger) : les tiles à cette
    /// distance de son point d'observation s'activent ; 0 : aucune.
    pub reconnaissance: f32,
    /// Armes de bord ([`MAX_ARMES_UNITE`] au plus) : la même peut y être deux fois, une par bord.
    pub armes: Vec<ArmeDeBord>,
    /// Vue de ses tireurs la nuit (A-11) ; `None` : ils ont une optique de nuit, ou il n'a pas d'arme.
    pub vue_de_nuit: Option<VueDeNuit>,
    /// Surpressions de crête (psi) qui l'avarient puis le détruisent (G-05) ; sa barre de vie perdue (sur 255) en suit la
    /// part ([`IMMOBILISE`]).
    pub souffle: [f32; 2],
    /// Ce que coûte sa réparation, dans une base ou sur un pont.
    pub reparation: Reparation,
}

/// Plafond au plus dont un aéronef a besoin (m) : au-delà, la météo ne le donne pas.
pub const PLAFOND_MAX: f32 = 3000.0;

/// Longueur et envergure au plus d'un aéronef (m).
pub const TAILLE_AERONEF_MAX: f32 = 100.0;

/// Chargements au plus d'un aéronef.
pub const MAX_CHARGEMENTS: usize = 8;

/// Un chargement d'un aéronef (preset) : `nombre` bombes de `bombe`, ou la place laissée aux passagers et au fret.
#[derive(Debug, Clone, PartialEq)]
pub struct Chargement {
    /// Identifiant, unique dans l'aéronef (clé de traduction `chargement-<id>`).
    pub id: String,
    /// Bombe ou missile ; `None` : rien, l'aéronef transporte ([`TypeAeronef::transporte`]).
    pub bombe: Option<IdBombe>,
    /// Nombre, plein fait ; 0 sans bombe.
    pub nombre: u16,
}

impl Chargement {
    /// Lit les chargements d'un aéronef, [`MAX_CHARGEMENTS`] au plus.
    fn lire_liste(r: &mut Reader<'_>, c: &Contenu) -> Result<Vec<Chargement>> {
        let k = usize::from(r.u8()?);
        if k > MAX_CHARGEMENTS {
            return Err(Invalid);
        }
        let mut chargements: Vec<Chargement> = Vec::with_capacity(k);
        for _ in 0..k {
            let id = r.string()?;
            let bombe = feu::lire_option(r, |r| Ok((IdBombe(r.u16()?), r.u16()?)))?;
            // Un missile balistique ne part pas d'un avion ; un seul chargement vide.
            let part = |(b, nombre): (IdBombe, u16)| {
                let avion = |b: &TypeBombe| b.nucleaire.as_ref().is_none_or(|n| n.balistique.is_none());
                nombre > 0 && c.bombes.get(usize::from(b.0)).is_some_and(avion)
            };
            let valide = identifiant_valide(&id)
                && !chargements.iter().any(|x| x.id == id || x.bombe.is_none() && bombe.is_none())
                && bombe.is_none_or(part);
            if !valide {
                return Err(Invalid);
            }
            chargements.push(Chargement { id, bombe: bombe.map(|x| x.0), nombre: bombe.map_or(0, |x| x.1) });
        }
        Ok(chargements)
    }
}

/// Équipage au plus d'un aéronef à sièges éjectables.
pub const MAX_EQUIPAGE: usize = 4;

/// Sièges éjectables d'un avion : à sec, son équipage le quitte sous [`Self::hauteur`] et descend en parachute. Au sol, ce
/// sont des unités à pied, à récupérer.
#[derive(Debug, Clone, PartialEq)]
pub struct Ejection {
    /// Ceux qui s'éjectent, de 1 à [`MAX_EQUIPAGE`], tous à pied.
    pub equipage: Vec<IdUnite>,
    /// Hauteur sous laquelle ils quittent l'avion perdu (m).
    pub hauteur: f32,
    /// Vitesse de descente sous voile (m/s).
    pub descente: f32,
}

impl Ejection {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(self.equipage.len() as u8);
        for x in &self.equipage {
            w.u16(x.0);
        }
        w.f32(self.hauteur);
        w.f32(self.descente);
    }

    fn lire(r: &mut Reader<'_>, c: &Contenu) -> Result<Ejection> {
        let n = usize::from(r.u8()?);
        if !(1..=MAX_EQUIPAGE).contains(&n) {
            return Err(Invalid);
        }
        let mut equipage = Vec::with_capacity(n);
        for _ in 0..n {
            let genre = IdUnite(r.u16()?);
            if !c.unites.get(usize::from(genre.0)).is_some_and(TypeUnite::a_pied) {
                return Err(Invalid);
            }
            equipage.push(genre);
        }
        let e = Ejection { equipage, hauteur: fini(r)?, descente: fini(r)? };
        if e.hauteur.min(e.descente) > 0.0 { Ok(e) } else { Err(Invalid) }
    }
}

/// Entretien d'un aéronef : après [`Self::intervalle`] en vol, il ne redécolle que pour rejoindre une base
/// ([`TypeLieu::entretien`]) ou un pont, où ses mécaniciens s'en chargent.
#[derive(Debug, Clone, PartialEq)]
pub struct Entretien {
    /// Temps de vol entre deux entretiens (s), plus de 0.
    pub intervalle: f32,
    /// L'entretien entier ; fait plus tôt, il n'en coûte que sa part.
    pub travail: Reparation,
}

impl Entretien {
    fn ecrire(&self, w: &mut Writer) {
        w.f32(self.intervalle);
        self.travail.ecrire(w);
    }

    fn lire(r: &mut Reader<'_>, c: &Contenu) -> Result<Entretien> {
        let e = Entretien { intervalle: fini(r)?, travail: Reparation::lire(r, c)? };
        if e.intervalle > 0.0 { Ok(e) } else { Err(Invalid) }
    }
}

impl TypeAeronef {
    /// Bombe et nombre du chargement `k`, s'il existe et qu'il en porte.
    pub fn emport(&self, k: u8) -> Option<(IdBombe, u16)> {
        self.chargements.get(usize::from(k)).and_then(|c| Some((c.bombe?, c.nombre)))
    }

    /// Avec le chargement `k`, il prend des passagers et du fret. Celui qui a un chargement vide (un bombardier d'eau) ne
    /// transporte qu'avec lui ; les autres, toujours.
    pub fn transporte(&self, k: u8) -> bool {
        let vide = |c: &Chargement| c.bombe.is_none();
        !self.chargements.iter().any(vide) || self.chargements.get(usize::from(k)).is_some_and(vide)
    }
}

/// Ce qu'un avion a de plus qu'un hélicoptère : il roule sur une piste et ne tient pas en l'air sur place.
#[derive(Debug, Clone, PartialEq)]
pub struct VoilureFixe {
    /// Vitesse de décollage et d'approche (m/s), sous la vitesse de croisière.
    pub vitesse_min: f32,
    /// Longueur de roulage au décollage comme à l'atterrissage (m).
    pub roulage: f32,
    /// Taux de virage (rad/s).
    pub virage: f32,
    /// Vitesse de roulage au sol, entre son emplacement et la piste (m/s), au plus `vitesse_min`.
    pub vitesse_roulage: f32,
    /// Distance à laquelle les zombies l'entendent quand il décolle ou se pose (m), de la mise des gaz à sa hauteur de
    /// croisière et de la finale à l'arrêt ; ailleurs, [`TypeAeronef::portee_bruit`].
    pub portee_bruit: f32,
    /// Gabarit : les emplacements où il peut stationner ([`Gabarit::accueille`]).
    pub gabarit: Gabarit,
    /// Embarqué : il se pose aussi sur le pont d'un porte-avions ([`PontEnvol::avions`]),
    /// d'où il est catapulté.
    pub embarque: bool,
    /// Il décolle d'une piste sommaire et s'y pose ([`crate::piste::sommaire`]) ; sinon, il lui faut une piste en dur.
    pub sommaire: bool,
}

impl VoilureFixe {
    fn ecrire(&self, w: &mut Writer) {
        for v in [self.vitesse_min, self.roulage, self.virage, self.vitesse_roulage, self.portee_bruit] {
            w.f32(v);
        }
        w.u8(self.gabarit as u8);
        w.u8(u8::from(self.embarque) | u8::from(self.sommaire) << 1);
    }

    fn lire(r: &mut Reader<'_>) -> Result<VoilureFixe> {
        let (vitesse_min, roulage, virage, vitesse_roulage) = (fini(r)?, fini(r)?, fini(r)?, fini(r)?);
        let valide = vitesse_min.min(roulage).min(virage).min(vitesse_roulage) > 0.0 && vitesse_roulage <= vitesse_min;
        let portee_bruit = fini(r)?;
        let (gabarit, ou) = (Gabarit::lire(r)?, r.u8()?);
        if !valide || portee_bruit < 0.0 || ou > 3 {
            return Err(Invalid);
        }
        let (embarque, sommaire) = (ou & 1 != 0, ou & 2 != 0);
        Ok(VoilureFixe { vitesse_min, roulage, virage, vitesse_roulage, portee_bruit, gabarit, embarque, sommaire })
    }
}

/// Gabarit d'un avion et d'un emplacement d'avion (B-07), du plus petit au plus grand : un
/// petit avion prend un grand emplacement, pas l'inverse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Gabarit {
    /// Chasseur (Rafale).
    Chasseur = 0,
    /// Gros porteur (A400M).
    GrosPorteur = 1,
}

impl Gabarit {
    /// Tous, du plus petit au plus grand.
    pub const TOUS: [Gabarit; 2] = [Gabarit::Chasseur, Gabarit::GrosPorteur];

    /// Un emplacement de ce gabarit accueille un avion du gabarit `avion` : le même ou un plus petit.
    pub fn accueille(self, avion: Gabarit) -> bool {
        avion <= self
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<Gabarit> {
        Gabarit::TOUS.get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}

/// Largage de fret d'un aéronef (D-05) : sa cargaison part en plateformes de largage
/// lourd, qui descendent sous voile et deviennent au sol des dépôts. Mètres, secondes, kg.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LargageFret {
    /// Construction posée à l'arrivée au sol (la plateforme, bâtie).
    pub plateforme: IdConstruction,
    /// Masse au plus sur une plateforme (kg).
    pub charge: f32,
    /// Hauteur de largage au-dessus du sol (m).
    pub hauteur: f32,
    /// Vitesse de descente sous voile (m/s).
    pub descente: f32,
    /// Écart entre deux plateformes le long de l'axe (m).
    pub intervalle: f32,
}

impl TypeAeronef {
    /// Places à pied de sa soute quand des véhicules prennent `prise` m de son plancher.
    pub fn places_a_pied(&self, prise: f32) -> usize {
        match self.soute {
            Some(s) => (f32::from(self.places) * (1.0 - prise / s.longueur).max(0.0)) as usize,
            None => usize::from(self.places),
        }
    }

    /// Une unité de plus y monte-t-elle, avec `a_pied` personnes et les véhicules `dedans` ? `nouveau` : son véhicule ;
    /// aucun, elle est à pied.
    pub fn embarque(&self, a_pied: usize, dedans: &[&Motorisation], nouveau: Option<&Motorisation>) -> bool {
        let prise = dedans.iter().map(|v| v.longueur).fold(0.0, |a, b| a + b);
        let Some(v) = nouveau else { return a_pied < self.places_a_pied(prise) };
        let en_soute = self.soute.is_some_and(|s| s.accueille(dedans.iter().copied(), v));
        // À l'élingue : un seul, qui ne prend pas de place à bord.
        let suspendu = self.elingue.is_some_and(|e| dedans.is_empty() && v.masse <= e.masse);
        en_soute && a_pied <= self.places_a_pied(prise + v.longueur) || suspendu
    }

    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer, c: &Contenu) {
        for v in [self.vitesse, self.vitesse_verticale, self.hauteur_croisiere, self.longueur, self.envergure] {
            w.f32(v);
        }
        w.u16(self.places);
        ecrire_carburants(w, self.carburant, self.secours);
        for v in [self.reservoir, self.consommation, self.debit_plein, self.portee_bruit] {
            w.f32(v);
        }
        feu::ecrire_option(w, self.voilure_fixe.as_ref(), VoilureFixe::ecrire);
        w.u8(self.chargements.len() as u8);
        for x in &self.chargements {
            w.string(&x.id);
            feu::ecrire_option(w, x.bombe.as_ref(), |b, w| {
                w.u16(b.0);
                w.u16(x.nombre);
            });
        }
        ecrire_fret(w, &self.fret);
        match self.largage {
            None => w.u8(0),
            Some(l) => {
                w.u8(1);
                w.u16(l.plateforme.0);
                for v in [l.charge, l.hauteur, l.descente, l.intervalle] {
                    w.f32(v);
                }
            }
        }
        feu::ecrire_option(w, self.ecopage.as_ref(), Ecopage::ecrire);
        feu::ecrire_option(w, self.soute.as_ref(), SouteVehicules::ecrire);
        feu::ecrire_option(w, self.saut.as_ref(), Saut::ecrire);
        feu::ecrire_option(w, self.ejection.as_ref(), Ejection::ecrire);
        feu::ecrire_option(w, self.entretien.as_ref(), Entretien::ecrire);
        feu::ecrire_option(w, self.treuil.as_ref(), Treuil::ecrire);
        feu::ecrire_option(w, self.elingue.as_ref(), Elingue::ecrire);
        feu::ecrire_option(w, self.heliportage.as_ref(), Heliportage::ecrire);
        feu::ecrire_option(w, self.ravitailleur.as_ref(), RavitailleurEnVol::ecrire);
        w.u8(u8::from(self.perche));
        w.u8(u8::from(self.catapulte));
        w.f32(self.guidage);
        w.f32(self.plafond);
        w.f32(self.reconnaissance);
        ArmeDeBord::ecrire_liste(&self.armes, w, c);
        vue::ecrire(w, self.vue_de_nuit);
        self.souffle.iter().for_each(|&v| w.f32(v));
        self.reparation.ecrire(w);
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; il désigne des objets déjà lus.
    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu, id: String) -> Result<TypeAeronef> {
        let (vitesse, vitesse_verticale, hauteur_croisiere) = (fini(r)?, fini(r)?, fini(r)?);
        let (longueur, envergure) = (fini(r)?, fini(r)?);
        let places = r.u16()?;
        let (carburant, secours) = lire_carburants(r, c)?;
        let (reservoir, consommation) = (fini(r)?, fini(r)?);
        let (debit_plein, portee_bruit) = (fini(r)?, fini(r)?);
        let valide = vitesse > 0.0
            && vitesse_verticale > 0.0
            && hauteur_croisiere > 0.0
            && [longueur, envergure].iter().all(|v| *v > 0.0 && *v <= TAILLE_AERONEF_MAX)
            && reservoir > 0.0
            && consommation >= 0.0
            && debit_plein > 0.0
            && portee_bruit >= 0.0;
        if !valide {
            return Err(Invalid);
        }
        let voilure_fixe = feu::lire_option(r, VoilureFixe::lire)?;
        if voilure_fixe.as_ref().is_some_and(|f| f.vitesse_min > vitesse) {
            return Err(Invalid);
        }
        let chargements = Chargement::lire_liste(r, c)?;
        let fret = lire_fret(r)?;
        // Un chargement vide laisse la place à quelque chose.
        if places == 0 && fret.is_none() && chargements.iter().any(|x| x.bombe.is_none()) {
            return Err(Invalid);
        }
        let largage = match r.u8()? {
            0 => None,
            1 => {
                let plateforme = IdConstruction(r.u16()?);
                let (charge, hauteur) = (fini(r)?, fini(r)?);
                let (descente, intervalle) = (fini(r)?, fini(r)?);
                // Il largue ce qu'il porte : il lui faut du fret.
                if charge <= 0.0 || hauteur <= 0.0 || descente <= 0.0 || intervalle <= 0.0 || fret.is_none() {
                    return Err(Invalid);
                }
                Some(LargageFret { plateforme, charge, hauteur, descente, intervalle })
            }
            _ => return Err(Invalid),
        };
        let ecopage = feu::lire_option(r, Ecopage::lire)?;
        // Un avion, qui largue de l'eau (jamais de retardant : il vient d'un dépôt).
        let eau = |x: &Chargement| x.bombe.and_then(|b| c.bombes.get(usize::from(b.0))).and_then(|b| b.eau);
        let ecope = voilure_fixe.is_some() && chargements.iter().filter_map(eau).any(|e| !e.extinction.retardant);
        if ecopage.is_some() && !ecope {
            return Err(Invalid);
        }
        let (soute, saut) = (feu::lire_option(r, SouteVehicules::lire)?, feu::lire_option(r, Saut::lire)?);
        let ejection = feu::lire_option(r, |r| Ejection::lire(r, c))?;
        let entretien = feu::lire_option(r, |r| Entretien::lire(r, c))?;
        let sur_place = transport::SurPlace { avion: voilure_fixe.is_some(), soute: soute.is_some(), places, vitesse };
        let (treuil, elingue, heliportage) = sur_place.lire(r, hauteur_croisiere)?;
        let (ravitailleur, perche) = (feu::lire_option(r, RavitailleurEnVol::lire)?, feu::booleen(r)?);
        // On saute quand on a des passagers ; on ravitaille depuis un avion, et on s'en éjecte.
        let d_avion = ravitailleur.is_some() || ejection.is_some();
        if saut.is_some() && places == 0 || d_avion && voilure_fixe.is_none() {
            return Err(Invalid);
        }
        let catapulte = feu::booleen(r)?;
        if catapulte && (voilure_fixe.is_some() || places > 0) {
            return Err(Invalid);
        }
        let (guidage, plafond, reconnaissance) = (fini(r)?, fini(r)?, fini(r)?);
        let bornes = [(guidage, GUIDAGE_MAX), (plafond, PLAFOND_MAX), (reconnaissance, RECONNAISSANCE_MAX)];
        if bornes.iter().any(|(v, max)| !(0.0..=*max).contains(v)) {
            return Err(Invalid);
        }
        let armes = ArmeDeBord::lire_liste(r, c)?;
        // Au-delà, la hauteur d'un tir ne tient pas dans un `TirVue`.
        if !armes.is_empty() && hauteur_croisiere > HAUTEUR_TIR_MAX {
            return Err(Invalid);
        }
        let vue_de_nuit = vue::lire(r)?;
        let souffle = [fini(r)?, fini(r)?];
        if souffle[0] <= 0.0 || souffle[0] > souffle[1] {
            return Err(Invalid);
        }
        let reparation = Reparation::lire(r, c)?;
        Ok(TypeAeronef {
            id,
            vitesse,
            vitesse_verticale,
            hauteur_croisiere,
            longueur,
            envergure,
            places,
            carburant,
            secours,
            reservoir,
            consommation,
            debit_plein,
            portee_bruit,
            voilure_fixe,
            chargements,
            fret,
            largage,
            ecopage,
            soute,
            saut,
            ejection,
            entretien,
            treuil,
            elingue,
            heliportage,
            ravitailleur,
            perche,
            catapulte,
            guidage,
            plafond,
            reconnaissance,
            armes,
            vue_de_nuit,
            souffle,
            reparation,
        })
    }
}
