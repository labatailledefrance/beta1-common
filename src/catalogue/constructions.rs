//! Constructions (CONSTRUCTIONS.md) et plans de pose.

#[allow(unused_imports)]
use super::*;
use crate::emprise::HAUTEUR_OEIL;

/// Indice d'un type de construction dans le catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdConstruction(pub u16);

/// Catégorie d'une construction (CONSTRUCTIONS.md) : où le joueur la trouve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Categorie {
    /// Obstacles et défenses.
    Defenses = 0,
    /// Franchissement et circulation.
    Franchissement = 1,
    /// Logistique et soutien.
    Soutien = 2,
}

impl Categorie {
    /// Toutes, dans l'ordre des codes.
    pub const TOUTES: [Categorie; 3] = [Categorie::Defenses, Categorie::Franchissement, Categorie::Soutien];
}

/// Type de construction compilé (CONSTRUCTIONS.md) : un élément, posé en chantier,
/// que des bâtisseurs bâtissent avec des matériaux pris au dépôt. Mètres, secondes.
///
/// L'élément est un pavé : `longueur` le long de son axe (son cap), `largeur` en
/// travers. Bâti, il ferme le passage de ses cases aux piétons, aux véhicules et
/// aux zombies.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeConstruction {
    /// Identifiant.
    pub id: String,
    /// Catégorie.
    pub categorie: Categorie,
    /// Longueur (m), le long de son axe.
    pub longueur: f32,
    /// Largeur (m), en travers.
    pub largeur: f32,
    /// Hauteur (m) : un élément empilé se pose à cette hauteur au-dessus du précédent.
    pub hauteur: f32,
    /// Niveaux au plus : 1, on n'empile rien dessus ; 2, un élément du même type peut s'y poser, etc.
    pub niveaux: u8,
    /// Matériaux à prendre au dépôt : (ressource, quantité), ressources strictement croissantes.
    /// La terre, prise sur place, n'en fait pas partie.
    pub cout: Vec<(IdRessource, f32)>,
    /// Types d'unités qui la bâtissent, triés, sans doublon, au moins un.
    pub batisseurs: Vec<IdUnite>,
    /// Régiments seuls à la bâtir, strictement croissants ; aucun : tous (G-06 : une voie ferrée n'est réparée que
    /// par le régiment de chemin de fer).
    pub regiments: Vec<IdRegiment>,
    /// Bâtisseurs présents au moins pour que le travail avance ; au-delà, chacun l'accélère, en
    /// proportion, jusqu'au double de ce minimum (CONSTRUCTIONS.md, 2026-12-13).
    pub batisseurs_min: u16,
    /// Ses éléments ne se portent pas : il faut un engin parmi ses bâtisseurs, une grue, pour la bâtir et la démonter.
    pub levage: bool,
    /// Durée du travail (s) avec `batisseurs_min` bâtisseurs ; la moitié avec le double.
    pub duree: f32,
    /// Travail (s, d'un bâtisseur seul) de chaque m³ de terre à mettre sous elle, sur une pente
    /// ([`Assise::remblai`](crate::assise::Assise::remblai)).
    pub remblai: f32,
    /// Distance (m) sous laquelle le chantier prend ses matériaux à un dépôt, ou à un véhicule
    /// logistique à l'arrêt, même hors de son rayon : les bâtisseurs les portent.
    pub portee_materiaux: f32,
    /// Bâtie, elle ne ferme pas le passage et ne coupe pas la vue (filet de camouflage,
    /// emplacement d'avion).
    pub franchissable: bool,
    /// Fossé ou talus (B-05) : bâti, il change le relief au lieu de se dresser dessus.
    pub terrassement: Option<Terrassement>,
    /// Pont du génie (A-08) : bâti, on passe par-dessus ce qu'il enjambe.
    pub pont: Option<PontDuGenie>,
    /// Tronçon de piste sommaire : bout à bout, ils font une piste ([`crate::piste::sommaire`]).
    pub piste: Option<TronconDePiste>,
    /// Emplacement d'avion : où stationne un avion, rattaché à une piste (bases aériennes).
    pub emplacement: Option<Emplacement>,
    /// Hôpital de campagne : on y opère les blessés graves (A-18).
    pub hopital: Option<Hopital>,
    /// Tente, abri modulaire : des personnes s'y abritent (A-17).
    pub logement: Option<Logement>,
    /// Atelier de maintenance : on y répare les véhicules (SYSTEMES, véhicules).
    pub atelier: Option<Atelier>,
    /// Tour de guet : on y monte pour voir et tirer par-dessus les constructions.
    pub poste: Option<Poste>,
    /// Installation électrique d'une base (G-04) : groupe électrogène, éclairage de périmètre, point d'eau.
    pub electrique: Option<Electrique>,
    /// Site de traitement des corps (A-16) : incinérateur, un par commune au plus, ou fosse commune.
    pub traitement: Option<Traitement>,
    /// Remise en état (B-05) : bâtie, elle remet en état ce que couvre son emprise, puis
    /// disparaît.
    pub remise: Option<Remise>,
    /// Barre de vie, et ce que rend son démontage.
    pub solidite: Solidite,
    /// Ce qu'elle oppose aux zombies, si elle ferme le passage.
    pub obstacle: Obstacle,
    /// Rayon (m) du dépôt qu'elle ouvre, une fois bâtie (D-05) ; `None` : elle n'en est pas un.
    pub depot: Option<f32>,
}

/// À quoi sert une construction bâtie, pour qui lit la carte (C-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoleConstruction {
    /// Hôpital de campagne : on y soigne.
    Hopital,
    /// Incinérateur : on y brûle les corps.
    Incinerateur,
    /// Fosse commune : on y enterre les corps.
    Fosse,
    /// Atelier : on y répare les véhicules.
    Atelier,
    /// Groupe électrogène : il alimente une base.
    Groupe,
    /// Point de traitement de l'eau : on y fait de l'eau potable.
    Eau,
    /// Dépôt : on s'y ravitaille.
    Depot,
}

/// Ce qu'une construction bâtie oppose aux zombies (A-05, ZOMBIES.md).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obstacle {
    /// Coût de son franchissement dans leur chemin, en cases de rue (2 m) : quand le détour est plus
    /// long, ils viennent à elle au lieu de la contourner.
    pub cout: u16,
    /// Allure d'un zombie qui la traverse, en part de sa vitesse, de 0 (exclu) à 1 (barbelés) ;
    /// `None` : elle l'arrête tant que le tas à son pied est trop bas ([`TypeZombie::tas_pour`]).
    pub traversee: Option<f32>,
    /// Porte (point de contrôle) : elle arrête les zombies, mais unités et véhicules la passent.
    pub porte: bool,
}

/// Ce qu'un tronçon de piste sommaire a de plus qu'une autre construction (B-07).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TronconDePiste {
    /// Dénivelé (m) du relief sous son emprise, au plus : au-delà, la pose est refusée
    /// ([`RefusChantier::Pente`](crate::protocol::RefusChantier::Pente)).
    pub denivele: f32,
}

/// Ce qu'un fossé ou un talus a de plus qu'une autre construction (B-05) : sa hauteur est sa profondeur, ou celle
/// de sa crête ; sa forme est dans [`crate::terrassement`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Terrassement {
    /// Creusé (un fossé) ; sinon, levé (un talus).
    pub creuse: bool,
    /// Largeur (m) de chacun de ses flancs, du sol intact au fond ou à la crête : au plus la moitié de la sienne.
    pub flanc: f32,
}

impl Terrassement {
    fn ecrire(self, w: &mut Writer) {
        w.u8(u8::from(self.creuse));
        w.f32(self.flanc);
    }

    fn lire(r: &mut Reader<'_>) -> Result<Terrassement> {
        let creuse = match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err(Invalid),
        };
        match fini(r)? {
            flanc if flanc > 0.0 => Ok(Terrassement { creuse, flanc }),
            _ => Err(Invalid),
        }
    }
}

/// Ce qui porte un pont du génie (A-08) : où il tient est dans [`crate::pont`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PontDuGenie {
    /// Pont d'assaut : d'un seul tenant, posé sur la terre par ses deux bouts.
    Assaut = 1,
    /// Pont flottant : des modules bout à bout, depuis la berge, sur l'eau douce.
    Flottant = 2,
}

impl PontDuGenie {
    fn lire(r: &mut Reader<'_>) -> Result<PontDuGenie> {
        match r.u8()? {
            1 => Ok(PontDuGenie::Assaut),
            2 => Ok(PontDuGenie::Flottant),
            _ => Err(Invalid),
        }
    }
}

/// Barre de vie d'une construction (CONSTRUCTIONS.md) : ce qui l'entame, et son démontage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Solidite {
    /// Points de sa barre de vie, bâtie et intacte ([`TypeZombie::coups`] les entame).
    pub points: f32,
    /// Surpression de crête (psi) qui lui en enlève la moitié, puis le tout (B-02, G-05).
    pub seuils: [f32; 2],
    /// Durée de son démontage, en part de celle du chantier.
    pub demontage: f32,
    /// Part de ses matériaux que rend son démontage, de 0 à 1.
    pub recuperation: f32,
    /// Temps que le feu met à la détruire, bâtie et intacte (min, A-06) ; 0 : elle ne brûle pas.
    pub feu: f32,
}

/// Ce que remet en état une construction (B-05), une fois bâtie : elle disparaît ensuite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Remise {
    /// Comblement : les cratères dont le centre est sous son emprise sont comblés.
    Cratere = 1,
    /// Réparation : les ponts (traversées) que touche son emprise retrouvent toute leur barre
    /// de vie.
    Pont = 2,
    /// Déblaiement : les gravats des bâtiments effondrés sont dégagés sous son emprise (B-02).
    Gravats = 3,
    /// Reconstruction : la mairie en ruine dont la porte est sous son emprise est rebâtie à l'identique
    /// (mairies.md), la seule exception à l'effondrement définitif d'un bâtiment.
    Mairie = 4,
    /// Voie : les coupures des voies ferrées sous son emprise sont réparées, et leurs cratères comblés.
    Voie = 5,
    /// Déblaiement d'itinéraire : les épaves dont le centre est sous son emprise sont dégagées, et laissent leurs pièces
    /// sur place ([`crate::epaves`]).
    Epaves = 6,
}

impl Remise {
    fn lire(r: &mut Reader<'_>) -> Result<Remise> {
        match r.u8()? {
            1 => Ok(Remise::Cratere),
            2 => Ok(Remise::Pont),
            3 => Ok(Remise::Gravats),
            4 => Ok(Remise::Mairie),
            5 => Ok(Remise::Voie),
            6 => Ok(Remise::Epaves),
            _ => Err(Invalid),
        }
    }
}

/// Ce qu'un site de traitement des corps a de plus qu'une autre construction (A-16) : bâti, il est
/// aussi un dépôt, où l'on porte les corps, et le combustible d'un incinérateur.
///
/// Un incinérateur et une fosse commune ne diffèrent que par trois points : la place, la fumée et
/// le moral de ceux qui y travaillent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Traitement {
    /// Corps traités (brûlés, ou mis en terre) par heure, au plus.
    pub debit: f32,
    /// Distance où ses équipes cherchent les corps, dans sa commune (m).
    pub portee: f32,
    /// Combustible brûlé par corps : (ressource, quantité) ; sans combustible, il s'arrête.
    /// Aucun : il s'en passe.
    pub combustible: Option<(IdRessource, f32)>,
    /// Fosse commune : corps qu'elle reçoit au plus, au moins un. `None` : un incinérateur, qui ne
    /// se remplit jamais.
    pub capacite: Option<u32>,
    /// Portée de sa fumée par temps calme (m), tant qu'il brûle : elle attire les zombies, comme
    /// un bruit. 0 : il n'en fait pas.
    pub fumee: f32,
    /// Moral perdu par ceux qui y portent les corps, en multiple de ce qu'ils perdent à les ramasser
    /// sans les traiter.
    pub moral: f32,
}

impl Traitement {
    /// C'est une fosse commune ; sinon, un incinérateur.
    pub fn fosse(&self) -> bool {
        self.capacite.is_some()
    }

    fn ecrire(&self, w: &mut Writer) {
        for v in [self.debit, self.portee, self.fumee, self.moral] {
            w.f32(v);
        }
        w.u32(self.capacite.unwrap_or(0));
        match self.combustible {
            Some((r, q)) => {
                w.u8(1);
                w.u16(r.0);
                w.f32(q);
            }
            None => w.u8(0),
        }
    }

    fn lire(r: &mut Reader<'_>, c: &Contenu) -> Result<Traitement> {
        let (debit, portee, fumee, moral) = (fini(r)?, fini(r)?, fini(r)?, fini(r)?);
        let capacite = match r.u32()? {
            0 => None,
            n => Some(n),
        };
        let combustible = match r.u8()? {
            0 => None,
            1 => Some((ressource(r, c)?, fini(r)?)),
            _ => return Err(Invalid),
        };
        if combustible.is_some_and(|x| x.1 <= 0.0) || debit <= 0.0 || portee <= 0.0 || fumee < 0.0 || moral < 0.0 {
            return Err(Invalid);
        }
        Ok(Traitement { debit, portee, combustible, capacite, fumee, moral })
    }
}

/// Ce qu'un hôpital de campagne a de plus qu'une autre construction (A-18).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hopital {
    /// Blessés opérés à la fois, au plus.
    pub lits: u16,
    /// Rayon où il prend les blessés (m).
    pub rayon: f32,
}

/// Ce qu'une tente ou un abri modulaire a de plus qu'une autre construction (A-17) : ceux qui se
/// tiennent autour, à l'arrêt, sont comptés dedans, à l'abri du froid et de la chaleur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Logement {
    /// Personnes abritées à la fois, au plus.
    pub places: u16,
    /// Rayon où elle les prend (m).
    pub rayon: f32,
}

/// Ce qu'un atelier de maintenance a de plus qu'une autre construction (SYSTEMES, véhicules) : les
/// véhicules endommagés qui s'y tiennent à l'arrêt y sont réparés ([`Reparation`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Atelier {
    /// Véhicules réparés à la fois, au plus.
    pub postes: u16,
    /// Rayon où il les prend (m).
    pub rayon: f32,
}

impl Atelier {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.u16(self.postes);
        w.f32(self.rayon);
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<Atelier> {
        let a = Atelier { postes: r.u16()?, rayon: fini(r)? };
        if a.postes > 0 && a.rayon > 0.0 { Ok(a) } else { Err(Invalid) }
    }
}

/// Ce qu'une tour de guet a de plus qu'une autre construction (CONSTRUCTIONS.md) : on y monte
/// ([`Consigne::Poster`](crate::protocol::Consigne::Poster)), et tant qu'elle tient, les zombies n'y mordent personne.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Poste {
    /// Tireurs à la fois, au plus.
    pub places: u16,
    /// Hauteur (m) de sa plateforme : au plus la sienne.
    pub hauteur: f32,
}

/// Ce qu'un emplacement d'avion a de plus qu'une autre construction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Emplacement {
    /// Distance à l'axe d'une piste en dur sous laquelle il s'y rattache, à la pose (m) ;
    /// au-delà de toute piste, la pose est refusée ([`crate::piste::rattacher`]).
    pub portee: f32,
    /// Gabarit : les avions qu'il accueille ([`Gabarit::accueille`]).
    pub gabarit: Gabarit,
}

/// Niveaux d'empilement au plus d'un type de construction.
pub const MAX_NIVEAUX: u8 = 4;

/// Éléments au plus d'un plan.
pub const MAX_ELEMENTS_PLAN: usize = 2048;

/// Distance au pivot au plus d'un élément de plan, de part et d'autre (m).
pub const MAX_DECALAGE_PLAN: f32 = 1000.0;

/// Un plan (CONSTRUCTIONS.md, 2026-12-13) : un groupe de constructions (poste de combat, FOB)
/// enregistré depuis l'éditeur de scénario, que le joueur pose d'un coup ; chaque élément
/// devient un chantier. Les éléments sont donnés autour d'un pivot, au format des constructions
/// du scénario.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// Identifiant.
    pub id: String,
    /// Éléments, dans l'ordre de pose (un élément empilé après celui du dessous) ; au moins un.
    pub elements: Vec<ElementPlan>,
}

/// Un élément d'un [`Plan`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementPlan {
    /// Type.
    pub genre: IdConstruction,
    /// Centre de l'emprise depuis le pivot (m, vers l'est et vers le nord), plan non tourné.
    pub decalage: [f32; 2],
    /// Cap de son axe (1/256 de tour depuis l'est, sens direct), plan non tourné.
    pub cap: u8,
    /// Niveau : 0 au sol, 1 sur un élément du même type, etc.
    pub niveau: u8,
}

impl Plan {
    /// Éléments du plan posé au pivot `pivot`, tourné de `tour` (1/256 de tour, sens direct) :
    /// (type, centre, cap, niveau), dans l'ordre du plan. Même calcul au client et au serveur
    /// (`libm`).
    pub fn poser(&self, pivot: Pos, tour: u8) -> Vec<(IdConstruction, Pos, u8, u8)> {
        let a = crate::geo::cap_radians(tour);
        let (c, s) = (libm::cosf(a), libm::sinf(a));
        self.elements
            .iter()
            .map(|e| {
                let [x, y] = e.decalage;
                (e.genre, pivot.offset([x * c - y * s, x * s + y * c]).normalized(), e.cap.wrapping_add(tour), e.niveau)
            })
            .collect()
    }
}

impl TypeConstruction {
    /// Elle se pose **par-dessus** les autres et les unités (filet de camouflage, CONSTRUCTIONS.md) :
    /// franchissable, ni piste, ni emplacement d'avion, ni hôpital, plus haute que l'œil (elle couvre) ; elle ne
    /// gêne aucune construction et aucune ne la gêne ([`crate::emprise::genent`]), son chantier accepte
    /// des unités dans son emprise. Une construction franchissable au ras du sol (zone de poser,
    /// emplacement) n'est pas « par-dessus ».
    pub fn par_dessus(&self) -> bool {
        let au_sol = self.emplacement.is_some() || self.hopital.is_some() || self.piste.is_some();
        self.franchissable && !au_sol && self.hauteur >= HAUTEUR_OEIL
    }

    /// Son rôle sur la carte ; `None` : un mur, une tente, un filet, un éclairage, qui ne se voient que de près. Un site de
    /// traitement des corps est aussi un dépôt : son premier rôle l'emporte.
    pub fn role(&self) -> Option<RoleConstruction> {
        if let Some(t) = self.traitement {
            return Some(if t.fosse() { RoleConstruction::Fosse } else { RoleConstruction::Incinerateur });
        }
        match self.electrique {
            _ if self.hopital.is_some() => Some(RoleConstruction::Hopital),
            _ if self.atelier.is_some() => Some(RoleConstruction::Atelier),
            Some(Electrique::Groupe(_)) => Some(RoleConstruction::Groupe),
            Some(Electrique::Eau(_)) => Some(RoleConstruction::Eau),
            _ => self.depot.map(|_| RoleConstruction::Depot),
        }
    }

    /// Bâtie, elle se démonte ; pas une fosse commune : on ne la rouvre pas (A-16).
    pub fn demontable(&self) -> bool {
        self.traitement.is_none_or(|t| !t.fosse())
    }

    /// Une unité du type `genre`, du régiment `regiment`, peut-elle la bâtir ?
    pub fn batie_par(&self, genre: IdUnite, regiment: Option<IdRegiment>) -> bool {
        let du_regiment = || regiment.is_some_and(|x| self.regiments.binary_search(&x).is_ok());
        self.batisseurs.binary_search(&genre).is_ok() && (self.regiments.is_empty() || du_regiment())
    }

    /// Durée (s) de son chantier avec `batisseurs_min` bâtisseurs, sur `terre` m³ de remblai.
    pub fn duree_sur(&self, terre: f32) -> f32 {
        self.duree + terre * self.remblai / f32::from(self.batisseurs_min.max(1))
    }

    /// Bâtie, elle ferme le passage de ses cases : elle arrête ou ralentit les zombies ; pas une remise en état, qui
    /// disparaît. Une porte ne le ferme qu'à eux ([`TypeConstruction::arrete_les_notres`]).
    pub fn ferme_le_passage(&self) -> bool {
        !self.franchissable && self.remise.is_none()
    }

    /// Bâtie, elle ferme aussi le passage aux piétons et aux véhicules.
    pub fn arrete_les_notres(&self) -> bool {
        self.ferme_le_passage() && !self.obstacle.porte
    }

    /// Bâtie, elle cache ce qui est derrière elle : son sommet, à `niveau` éléments au-dessus du premier, dépasse
    /// l'œil. Jamais un fossé, qui n'a pas de sommet.
    pub fn coupe_la_vue(&self, niveau: u8) -> bool {
        self.hauteur * f32::from(niveau + 1) > HAUTEUR_OEIL && !self.terrassement.is_some_and(|x| x.creuse)
    }

    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer, _: &Contenu) {
        w.u8(self.categorie as u8);
        for v in [self.longueur, self.largeur, self.hauteur] {
            w.f32(v);
        }
        w.u8(self.niveaux);
        ecrire_lots(w, &self.cout);
        w.varint(self.batisseurs.len() as u64);
        for b in &self.batisseurs {
            w.u16(b.0);
        }
        w.varint(self.regiments.len() as u64);
        self.regiments.iter().for_each(|x| w.u16(x.0));
        w.u16(self.batisseurs_min);
        w.f32(self.duree);
        w.f32(self.remblai);
        w.f32(self.portee_materiaux);
        w.u16(
            u16::from(self.franchissable)
                | if self.emplacement.is_some() { 2 } else { 0 }
                | if self.hopital.is_some() { 4 } else { 0 }
                | if self.traitement.is_some() { 8 } else { 0 }
                | if self.remise.is_some() { 16 } else { 0 }
                | if self.depot.is_some() { 32 } else { 0 }
                | if self.logement.is_some() { 64 } else { 0 }
                | if self.atelier.is_some() { 128 } else { 0 }
                | if self.terrassement.is_some() { 256 } else { 0 }
                | if self.pont.is_some() { 512 } else { 0 }
                | if self.poste.is_some() { 1024 } else { 0 }
                | if self.electrique.is_some() { 2048 } else { 0 }
                | if self.obstacle.porte { 4096 } else { 0 }
                | if self.piste.is_some() { 8192 } else { 0 }
                | if self.levage { 16384 } else { 0 },
        );
        if let Some(p) = self.piste {
            w.f32(p.denivele);
        }
        if let Some(e) = self.emplacement {
            w.f32(e.portee);
            w.u8(e.gabarit as u8);
        }
        if let Some(h) = self.hopital {
            w.u16(h.lits);
            w.f32(h.rayon);
        }
        if let Some(l) = self.logement {
            w.u16(l.places);
            w.f32(l.rayon);
        }
        if let Some(a) = self.atelier {
            a.ecrire(w);
        }
        if let Some(p) = self.poste {
            w.u16(p.places);
            w.f32(p.hauteur);
        }
        if let Some(e) = self.electrique {
            e.ecrire(w);
        }
        if let Some(t) = self.traitement {
            t.ecrire(w);
        }
        if let Some(x) = self.terrassement {
            x.ecrire(w);
        }
        if let Some(p) = self.pont {
            w.u8(p as u8);
        }
        if let Some(m) = self.remise {
            w.u8(m as u8);
        }
        let s = self.solidite;
        for v in [s.points, s.seuils[0], s.seuils[1], s.demontage, s.recuperation, s.feu] {
            w.f32(v);
        }
        w.u16(self.obstacle.cout);
        w.f32(self.obstacle.traversee.unwrap_or(0.0));
        if let Some(rayon) = self.depot {
            w.f32(rayon);
        }
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; il désigne des objets déjà lus.
    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu, id: String) -> Result<TypeConstruction> {
        let categorie = match r.u8()? {
            0 => Categorie::Defenses,
            1 => Categorie::Franchissement,
            2 => Categorie::Soutien,
            _ => return Err(Invalid),
        };
        let (longueur, largeur, hauteur) = (fini(r)?, fini(r)?, fini(r)?);
        let niveaux = r.u8()?;
        let cout = lire_lots(r, c)?;
        let (batisseurs, regiments) = lire_batisseurs(r, c)?;
        let batisseurs_min = r.u16()?;
        let (duree, remblai) = (fini(r)?, fini(r)?);
        let portee_materiaux = fini(r)?;
        let drapeaux = r.u16()?;
        if drapeaux & !32767 != 0 {
            return Err(Invalid);
        }
        // Un de ses bâtisseurs au moins est un engin.
        let levage = drapeaux & 16384 != 0;
        let engin = |b: &IdUnite| c.unites.get(usize::from(b.0)).is_some_and(|u| u.vehicule.is_some());
        if levage && !batisseurs.iter().any(engin) {
            return Err(Invalid);
        }
        let piste = if drapeaux & 8192 != 0 { Some(TronconDePiste { denivele: fini(r)? }) } else { None };
        // On roule dessus.
        if piste.is_some_and(|p| p.denivele <= 0.0 || drapeaux & 1 == 0) {
            return Err(Invalid);
        }
        let emplacement = if drapeaux & 2 != 0 {
            let portee = fini(r)?;
            if portee <= 0.0 {
                return Err(Invalid);
            }
            Some(Emplacement { portee, gabarit: Gabarit::lire(r)? })
        } else {
            None
        };
        let hopital = if drapeaux & 4 != 0 {
            let (lits, rayon) = (r.u16()?, fini(r)?);
            if lits == 0 || rayon <= 0.0 {
                return Err(Invalid);
            }
            Some(Hopital { lits, rayon })
        } else {
            None
        };
        let logement = if drapeaux & 64 != 0 { Some(Logement { places: r.u16()?, rayon: fini(r)? }) } else { None };
        if logement.is_some_and(|l| l.places == 0 || l.rayon <= 0.0) {
            return Err(Invalid);
        }
        let atelier = if drapeaux & 128 != 0 { Some(Atelier::lire(r)?) } else { None };
        let poste = if drapeaux & 1024 != 0 { Some(Poste { places: r.u16()?, hauteur: fini(r)? }) } else { None };
        // Une plateforme sur une construction qui se dresse et que l'on ne traverse pas.
        let porte = |p: Poste| p.places > 0 && p.hauteur > 0.0 && p.hauteur <= hauteur && drapeaux & 1 == 0;
        if !poste.is_none_or(porte) {
            return Err(Invalid);
        }
        let electrique = if drapeaux & 2048 != 0 { Some(Electrique::lire(r, c)?) } else { None };
        let traitement = if drapeaux & 8 != 0 { Some(Traitement::lire(r, c)?) } else { None };
        let terrassement = if drapeaux & 256 != 0 { Some(Terrassement::lire(r)?) } else { None };
        // Des flancs qui tiennent dans sa largeur, et le passage fermé : on ne le franchit pas sans s'y entasser.
        if terrassement.is_some_and(|x| x.flanc > largeur / 2.0 || drapeaux & 1 != 0) {
            return Err(Invalid);
        }
        let pont = if drapeaux & 512 != 0 { Some(PontDuGenie::lire(r)?) } else { None };
        let remise = if drapeaux & 16 != 0 { Some(Remise::lire(r)?) } else { None };
        let solidite = Solidite {
            points: fini(r)?,
            seuils: [fini(r)?, fini(r)?],
            demontage: fini(r)?,
            recuperation: fini(r)?,
            feu: fini(r)?,
        };
        let solide = solidite.points > 0.0
            && solidite.seuils[0] > 0.0
            && solidite.seuils[0] < solidite.seuils[1]
            && solidite.demontage > 0.0
            && (0.0..=1.0).contains(&solidite.recuperation)
            && solidite.feu >= 0.0;
        let (cout_zombies, traversee) = (r.u16()?, fini(r)?);
        // Une porte arrête les zombies : ils ne la traversent pas, et elle ferme le passage.
        let porte = drapeaux & 4096 != 0;
        if !(0.0..=1.0).contains(&traversee) || porte && (traversee > 0.0 || drapeaux & 1 != 0) {
            return Err(Invalid);
        }
        let obstacle = Obstacle { cout: cout_zombies, traversee: (traversee > 0.0).then_some(traversee), porte };
        let depot = if drapeaux & 32 != 0 { Some(fini(r)?) } else { None };
        // Un point d'eau range ce qu'il produit dans son dépôt.
        if depot.is_some_and(|rayon| rayon <= 0.0) || depot.is_none() && matches!(electrique, Some(Electrique::Eau(_)))
        {
            return Err(Invalid);
        }
        // Ni une remise en état, ni un terrassement, ni un pont, ni une tour, ni une piste, ni une porte ne s'empile ; on
        // passe sur un pont, qui n'est rien d'autre.
        let au_sol =
            [remise.is_some(), terrassement.is_some(), pont.is_some(), poste.is_some(), piste.is_some(), porte];
        let au_sol = au_sol.contains(&true);
        let valide = solide
            && (niveaux == 1 || !au_sol)
            && (pont.is_none() || (drapeaux & 1 != 0 && remise.is_none()))
            && [longueur, largeur, hauteur].iter().all(|v| *v > 0.0)
            && (1..=MAX_NIVEAUX).contains(&niveaux)
            && !batisseurs.is_empty()
            && batisseurs_min >= 1
            && duree > 0.0
            && remblai >= 0.0
            && portee_materiaux >= 0.0;
        if !valide {
            return Err(Invalid);
        }
        Ok(TypeConstruction {
            id,
            categorie,
            longueur,
            largeur,
            hauteur,
            niveaux,
            cout,
            batisseurs,
            regiments,
            batisseurs_min,
            levage,
            duree,
            remblai,
            portee_materiaux,
            franchissable: drapeaux & 1 != 0,
            terrassement,
            pont,
            piste,
            emplacement,
            hopital,
            logement,
            atelier,
            poste,
            electrique,
            traitement,
            remise,
            solidite,
            obstacle,
            depot,
        })
    }
}

/// Types d'unités qui bâtissent, puis régiments seuls à le faire, chacun en ordre strictement croissant.
fn lire_batisseurs(r: &mut Reader<'_>, c: &Contenu) -> Result<(Vec<IdUnite>, Vec<IdRegiment>)> {
    let k = r.count()?;
    let mut batisseurs: Vec<IdUnite> = Vec::with_capacity(k / 2);
    for _ in 0..k {
        let b = IdUnite(r.u16()?);
        if b.0 as usize >= c.unites.len() || batisseurs.last().is_some_and(|p| *p >= b) {
            return Err(Invalid);
        }
        batisseurs.push(b);
    }
    // Des régiments du catalogue : vérifié une fois ceux-ci lus.
    let k = r.count()?;
    let mut regiments: Vec<IdRegiment> = Vec::with_capacity(k.min(1 << 10));
    for _ in 0..k {
        regiments.push(IdRegiment(r.u16()?));
    }
    if regiments.windows(2).any(|p| p[0] >= p[1]) {
        return Err(Invalid);
    }
    Ok((batisseurs, regiments))
}

impl Plan {
    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer, _: &Contenu) {
        w.varint(self.elements.len() as u64);
        for e in &self.elements {
            w.u16(e.genre.0);
            w.f32(e.decalage[0]);
            w.f32(e.decalage[1]);
            w.u8(e.cap);
            w.u8(e.niveau);
        }
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; il désigne des objets déjà lus.
    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu, id: String) -> Result<Plan> {
        let k = r.count()?;
        if k == 0 || k > MAX_ELEMENTS_PLAN {
            return Err(Invalid);
        }
        let mut elements = Vec::with_capacity(k);
        for _ in 0..k {
            let genre = IdConstruction(r.u16()?);
            let decalage = [fini(r)?, fini(r)?];
            let (cap, niveau) = (r.u8()?, r.u8()?);
            let niveaux = c.constructions.get(genre.0 as usize).ok_or(Invalid)?.niveaux;
            if niveau >= niveaux || decalage.iter().any(|v| v.abs() > MAX_DECALAGE_PLAN) {
                return Err(Invalid);
            }
            elements.push(ElementPlan { genre, decalage, cap, niveau });
        }
        Ok(Plan { id, elements })
    }
}
