//! Ordres (D-02) et organigramme (D-01) : consignes, patrouilles, formations, poses de chantiers.

#[allow(unused_imports)]
use super::*;
use crate::catalogue::Colis;

/// Où décharger, dans un [`Consigne::Charger`] ou un [`Consigne::Decharger`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Destination {
    /// Dans un dépôt (son numéro).
    Depot(u32),
    /// Au sol en ce point : un dépôt au sol y naît, commun à tous, et disparaît une fois vide.
    Point(Pos),
    /// Auprès d'une unité (son numéro) : le véhicule s'arrête près d'elle et la ravitaille,
    /// en dépôt mobile, elle et celles qui l'entourent.
    Unite(u32),
    /// Nulle part : il garde tout à bord, et tient sur place. Un avion de transport attend ainsi, chargé, un ordre de
    /// largage. Pas en navette.
    ABord,
}

/// Points de passage au plus d'un [`Parcours`].
pub const MAX_POINTS_PARCOURS: usize = 16;

/// Parcours (D-02) : des points à rejoindre dans l'ordre, une fois ou sans fin.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Parcours {
    /// Points, dans l'ordre : de deux à [`MAX_POINTS_PARCOURS`] dans un ordre.
    pub points: Vec<Pos>,
    /// Après le dernier, revenir au premier et recommencer sans fin (une patrouille).
    pub boucle: bool,
}

/// Forme d'un circuit de patrouille.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forme {
    /// Un cercle autour du centre.
    Cercle,
    /// Un huit : deux boucles de même rayon, de part et d'autre du centre, le long de l'axe.
    Huit,
}

/// Comment des groupes se rangent autour d'un point, face à la marche ([`crate::formation::disposer`], D-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Disposition {
    /// Le dispositif de chaque échelon ([`crate::formation::dispositif`]), à l'écart de son modèle : un régiment tient plusieurs kilomètres.
    #[default]
    Etendue = 0,
    /// En carré.
    Groupee = 1,
    /// Bien plus large que profonde, face à la marche.
    Ligne = 2,
    /// Bien plus profonde que large.
    Colonne = 3,
    /// En anneaux autour du premier.
    Cercle = 4,
}

impl Disposition {
    /// Toutes, dans l'ordre de leur code.
    pub const TOUTES: [Disposition; 5] =
        [Disposition::Etendue, Disposition::Groupee, Disposition::Ligne, Disposition::Colonne, Disposition::Cercle];
}

/// Rayon d'un circuit de patrouille (m) : bornes.
pub const RAYON_PATROUILLE: std::ops::RangeInclusive<u16> = 200..=20_000;

/// Circuit de patrouille d'un aéronef. Le paramètre d'un point va de 0 à 1 sur le
/// circuit, à vitesse constante ; il part du centre pour un huit, de l'est du cercle
/// sinon, dans le sens trigonométrique.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patrouille {
    /// Centre du circuit (le croisement, pour un huit).
    pub centre: Pos,
    /// Rayon du cercle, ou de chaque boucle du huit (m), dans [`RAYON_PATROUILLE`].
    pub rayon: u16,
    /// Axe du huit, en 1/256 de tour depuis l'est (toujours 0 pour un cercle).
    pub axe: u8,
    /// Cercle ou huit.
    pub forme: Forme,
}

impl Patrouille {
    /// Longueur du circuit (m).
    pub fn longueur(&self) -> f32 {
        let tour = std::f32::consts::TAU * f32::from(self.rayon);
        match self.forme {
            Forme::Cercle => tour,
            Forme::Huit => 2.0 * tour,
        }
    }

    /// Point du circuit au paramètre `s` (ramené dans [0, 1[).
    pub fn point(&self, s: f32) -> Pos {
        let s = s.rem_euclid(1.0);
        let r = f32::from(self.rayon);
        let tau = std::f32::consts::TAU;
        match self.forme {
            Forme::Cercle => {
                let a = tau * s;
                self.centre.offset([r * a.cos(), r * a.sin()])
            }
            Forme::Huit => {
                let axe = cap_radians(self.axe);
                let (ux, uy) = (axe.cos(), axe.sin());
                // Repère du huit : x le long de l'axe, y à sa gauche.
                let (x, y) = if s < 0.5 {
                    // Boucle de devant, centre en +r, partie du croisement (angle π), sens direct.
                    let a = std::f32::consts::PI + tau * 2.0 * s;
                    (r + r * a.cos(), r * a.sin())
                } else {
                    // Boucle de derrière, centre en −r, partie du croisement (angle 0), sens indirect.
                    let a = -tau * 2.0 * (s - 0.5);
                    (-r + r * a.cos(), r * a.sin())
                };
                self.centre.offset([x * ux - y * uy, x * uy + y * ux])
            }
        }
    }
}

/// Unités au plus dans un [`ClientMessage::Ordre`].
pub const MAX_UNITES_ORDRE: usize = 256;

/// Échelon d'une formation (D-01), du plus petit au plus grand. La brigade et au-dessus ne
/// sont pas commandables : à terre, l'organigramme du jeu s'arrête au régiment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Echelon {
    /// Équipe (une demi-groupe : binôme, équipe de pièce).
    Equipe = 0,
    /// Groupe (groupe de combat, équipage d'un char isolé).
    Groupe = 1,
    /// Patrouille d'aéronefs.
    Patrouille = 2,
    /// Section (ou peloton).
    Section = 3,
    /// Compagnie (ou escadron, batterie).
    Compagnie = 4,
    /// Régiment.
    Regiment = 5,
    /// Groupe naval : des navires qui naviguent ensemble.
    GroupeNaval = 6,
}

impl Echelon {
    /// Tous les échelons, du plus petit au plus grand.
    pub const TOUS: [Echelon; 7] = [
        Echelon::Equipe,
        Echelon::Groupe,
        Echelon::Patrouille,
        Echelon::Section,
        Echelon::Compagnie,
        Echelon::Regiment,
        Echelon::GroupeNaval,
    ];

    /// Échelon d'un octet de l'encodage (`echelon as u8`).
    pub fn depuis(o: u8) -> Option<Echelon> {
        Echelon::TOUS.get(usize::from(o)).copied()
    }

    /// L'échelon d'une troupe à terre : seuls eux ont des modèles au catalogue. Un groupe naval, une patrouille se
    /// composent de navires et d'aéronefs un par un.
    pub fn a_terre(self) -> bool {
        !matches!(self, Echelon::Patrouille | Echelon::GroupeNaval)
    }
}

/// Formations au plus dans un [`ServerMessage::Organigramme`].
pub const MAX_FORMATIONS_VUES: usize = 1024;

/// Plages de membres directs d'une [`FormationVue`] au plus.
pub const MAX_PLAGES_MEMBRES: usize = 256;

/// Une formation (D-01) vue par le client : sa place dans l'organigramme, ses membres directs
/// et sa consigne. Ses subordonnées sont les formations dont elle est le `parent`.
#[derive(Debug, Clone, PartialEq)]
pub struct FormationVue {
    /// Numéro (une suite à part de celle des unités).
    pub numero: u32,
    /// Modèle (indice dans les formations du catalogue) ; `None` : groupe ad hoc (posé tel
    /// quel par le scénario, ou formé en détachant des unités).
    pub modele: Option<u16>,
    /// Échelon.
    pub echelon: Echelon,
    /// Formation supérieure ; `None` : au sommet (un régiment, une formation détachée).
    pub parent: Option<u32>,
    /// Rang parmi ses sœurs numérotées du même échelon, fixé à sa création (2 : « 2e
    /// section ») ; 0 : sans numéro (nommée par son modèle).
    pub ordinal: u8,
    /// Régiment (indice dans les régiments du catalogue).
    pub regiment: Option<u16>,
    /// Membres directs (numéros d'unités, de navires et d'aéronefs), [`MAX_PLAGES_MEMBRES`] plages au plus.
    pub membres: Plages,
    /// Genre de sa consigne ([`Consigne::genre`]).
    pub consigne: u8,
    /// But de sa consigne, si elle en a un.
    pub but: Option<Pos>,
    /// Sa consigne lui a été donnée à elle (par un joueur) : son chef ne la remplace pas.
    pub propre: bool,
    /// Dissoute (plus aucune unité) : le client l'oublie. Sans membres, consigne `Tenir`.
    pub dissoute: bool,
    /// Navire à bord duquel elle a encore des unités, subordonnées comprises (celui de la
    /// première qui n'a pas débarqué, dans l'ordre de l'organigramme).
    pub navire: Option<u32>,
}

/// Rayon de la zone d'un ordre [`Consigne::Batir`] ou [`Consigne::Approvisionner`] donné en un
/// point, et au moins celui d'une pose (m).
pub const RAYON_ZONE: u16 = 60;

/// Rayon de la zone d'un ordre [`Consigne::Eteindre`] (m).
pub const RAYON_INCENDIE: u16 = 300;

/// Rayon au plus de la zone d'une pose (m) : un plan entier ([`crate::catalogue::MAX_DECALAGE_PLAN`]),
/// de coin à coin.
pub const RAYON_POSE_MAX: u16 = 1500;

/// Marge autour du centre des éléments d'une pose (m), dans sa zone.
const MARGE_POSE: f32 = 10.0;

/// Zone de toute une pose : ses bâtisseurs y travaillent, où que tombe chaque élément.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZonePose {
    /// Son centre.
    pub centre: Pos,
    /// Son rayon (m), de [`RAYON_ZONE`] à [`RAYON_POSE_MAX`].
    pub rayon: u16,
}

codec_struct!(ZonePose { centre: Position, rayon: U16 } si (RAYON_ZONE..=RAYON_POSE_MAX).contains(&rayon));

impl ZonePose {
    /// La plus petite zone, centrée sur leur emprise, qui couvre des `elements` ; `None` sans
    /// élément. Une pose de plusieurs ordres prend celle de tous ses éléments.
    pub fn de(elements: &[ElementPose]) -> Option<ZonePose> {
        let p0 = elements.first()?.pos;
        let (mut bas, mut haut) = ([0.0f32; 2], [0.0f32; 2]);
        for e in elements {
            let v = p0.vector_to(e.pos);
            for k in 0..2 {
                (bas[k], haut[k]) = (bas[k].min(v[k]), haut[k].max(v[k]));
            }
        }
        let centre = p0.offset([(bas[0] + haut[0]) / 2.0, (bas[1] + haut[1]) / 2.0]).normalized();
        let loin = elements.iter().map(|e| centre.distance(e.pos)).fold(0.0f32, f32::max);
        let rayon = ((loin + MARGE_POSE).ceil() as u16).clamp(RAYON_ZONE, RAYON_POSE_MAX);
        Some(ZonePose { centre, rayon })
    }

    /// La zone couvre chacun des `elements` : le serveur ne croit pas le client sur parole.
    pub fn couvre(&self, elements: &[ElementPose]) -> bool {
        elements.iter().all(|e| self.centre.distance(e.pos) <= f32::from(self.rayon))
    }
}

/// Genre des obus d'une mission de feu ([`Consigne::MissionDeFeu`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Obus {
    /// Ils explosent.
    #[default]
    Explosif = 0,
    /// Ils éclairent la zone la nuit (A-11) : [`crate::catalogue::Fusee`].
    Eclairant = 1,
}

/// Ce qu'un aéronef largue ([`Consigne::Larguer`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Largage {
    /// Sa cargaison, en plateformes sous voile.
    #[default]
    Fret = 0,
    /// Ses passagers aptes, en parachute ; ceux des véhicules en soute y restent.
    Passagers = 1,
}

/// Un élément à poser en chantier ([`Consigne::Construire`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementPose {
    /// Type (indice dans les constructions du catalogue).
    pub construction: u16,
    /// Centre de l'emprise au sol.
    pub pos: Pos,
    /// Cap de son axe, en 1/256 de tour depuis l'est.
    pub cap: u8,
    /// Niveau : 0 au sol, 1 sur un élément du même type, etc.
    pub niveau: u8,
}

/// Pourquoi le serveur refuse un élément d'une pose ([`ServerMessage::AccusePose`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RefusChantier {
    /// Type inconnu, ou niveau au-delà de ceux du type.
    Inconnu = 0,
    /// Terrain : eau, bâtiment, hors des terres où l'on marche, hors des tiles actives.
    Terrain = 1,
    /// Emprise prise par une autre construction du même niveau.
    Occupee = 2,
    /// Empilé sans l'élément du dessous (même type, même cap, même centre, un niveau plus bas).
    Dessous = 3,
    /// Emplacement d'avion sans piste en dur à portée.
    Piste = 4,
    /// Incinérateur dans une commune qui en a déjà un.
    Incinerateur = 5,
    /// Remise en état sans rien à remettre en état sous son emprise : ni cratère, ni pont touché, ni gravats, ni voie
    /// coupée.
    Rien = 6,
    /// Un cratère sous l'emprise : le génie le comble d'abord (B-05).
    Cratere = 7,
    /// Un pont du génie qui ne tient pas là ([`crate::pont`]) : un pont d'assaut sans terre à ses deux bouts, un module
    /// flottant hors de l'eau douce, ou qui ne touche ni la berge ni un autre module.
    Appui = 8,
    /// Un tronçon de piste sommaire sur un relief trop en pente ([`crate::piste::sommaire::denivele`]).
    Pente = 9,
    /// Emplacement d'avion sur une piste ([`crate::piste::dessus`]).
    SurPiste = 10,
}

impl RefusChantier {
    /// Tous les refus, dans l'ordre de leur code.
    pub const TOUS: [RefusChantier; 11] = [
        RefusChantier::Inconnu,
        RefusChantier::Terrain,
        RefusChantier::Occupee,
        RefusChantier::Dessous,
        RefusChantier::Piste,
        RefusChantier::Incinerateur,
        RefusChantier::Rien,
        RefusChantier::Cratere,
        RefusChantier::Appui,
        RefusChantier::Pente,
        RefusChantier::SurPiste,
    ];
}

/// Ce qu'un ordre demande (D-02) : l'état désiré des unités.
#[derive(Debug, Clone, PartialEq)]
pub enum Consigne {
    /// Tenir sa position et se défendre.
    Tenir,
    /// Rejoindre un point et y rester ; plusieurs unités s'y placent en formation.
    /// Un aéronef y vole et se pose sur la case libre la plus proche ; sans place pour lui, un hélicoptère qui a un
    /// treuil s'y tient en vol stationnaire bas. Un navire y va
    /// en ligne droite et s'arrête où la mer devient trop peu profonde ; une embarcation
    /// envoyée sur la grève s'y échoue. Un train va à la gare la plus proche du point, si elle est à sa portée
    /// ([`Escale::portee`](crate::catalogue::Escale)) : on ne choisit que sa destination.
    Rejoindre {
        /// Point à rejoindre.
        but: Pos,
    },
    /// Rejoindre un point ensemble, rangées selon une [`Disposition`] choisie (D-01) : chaque groupe a sa place autour du
    /// point, face à la marche, assez près des autres pour que l'ensemble tienne sur quelques centaines de mètres. Les
    /// aéronefs, les navires et les trains y vont comme par [`Consigne::Rejoindre`].
    Former {
        /// Centre de la disposition.
        but: Pos,
        /// Comment s'y ranger.
        disposition: Disposition,
    },
    /// Monter dans ses véhicules (D-01) : chaque unité à pied va à une place libre d'un véhicule de sa formation, sinon
    /// de celle au-dessus, et ainsi de suite ; ces véhicules s'arrêtent et l'attendent. Sans place, elle reste à pied. Les
    /// véhicules, et ceux qui sont déjà à bord, ne bougent pas.
    Monter,
    /// Monter à bord d'un aéronef posé, ou au treuil, ou d'un véhicule terrestre (son numéro) ; un véhicule ne monte
    /// que dans un avion qui a une soute, ou s'accroche sous un hélicoptère posé qui a une élingue. Monter à bord d'un **navire** arrêté devant un port tenu, ou d'un **train** arrêté dans une gare
    /// tenue : les unités y vont, véhicules compris avec qui est dedans, et y passent à son débit, tant qu'il a de la
    /// place. Un hélicoptère va se poser sur le pont d'envol de ce **navire**, sur un spot libre, l'y suit et s'y
    /// ravitaille ; il ignore le reste.
    Embarquer {
        /// Numéro de l'aéronef, du véhicule, du navire ou du train.
        vehicule: u32,
    },
    /// Un aéronef posé, ou un véhicule, fait descendre tous ses passagers autour de lui ; au treuil, un par un ;
    /// donné à un passager, il descend seul (le véhicule à l'arrêt, l'aéronef posé). Une embarcation
    /// échouée débarque ses unités devant elle, sur les cases découvertes seulement. Un navire arrêté
    /// devant un port tenu les met à terre dans le port, au débit de celui-ci ; ailleurs, un navire à radier
    /// met ses embarcations à l'eau derrière lui. Un train arrêté dans une gare tenue y laisse tous ceux qu'il porte,
    /// de même ; ailleurs, ceux qui sont à pied descendent au bord de la voie.
    Debarquer,
    /// Entrer dans un bâtiment par sa porte, et y rester (B-02) : les unités à pied seulement,
    /// jusqu'à sa capacité ; les autres attendent devant. Un autre ordre que `Tenir` les en fait
    /// sortir. Un hélicoptère qui a un treuil se tient au-dessus : ses passagers y entrent par le toit, ses occupants
    /// à qui l'on ordonne d'y monter en sortent de même.
    Entrer {
        /// Tile qui possède le bâtiment.
        tile: TileId,
        /// Identifiant du bâtiment (BD TOPO, celui de la tile).
        batiment: u64,
    },
    /// Monter à une tour de guet bâtie ([`Poste`](crate::catalogue::Poste)), et y rester : les unités à pied seulement,
    /// jusqu'à ses places ; les autres attendent au pied. Un autre ordre que `Tenir` les en fait descendre.
    Poster {
        /// Numéro de la construction.
        construction: u32,
    },
    /// Un aéronef patrouille ce circuit à sa hauteur de croisière, jusqu'à sa réserve de
    /// carburant ; plusieurs aéronefs s'y espacent. Un navire le parcourt sans fin, là où
    /// la mer le porte. Les unités au sol l'ignorent.
    Patrouiller(Patrouille),
    /// Suivre un parcours (D-02) : les unités au sol et les navires en rejoignent les points
    /// l'un après l'autre, en s'attendant, puis restent au dernier ; en boucle, ils recommencent
    /// sans fin. Un seul ordre : un autre le remplace. Les aéronefs l'ignorent
    /// ([`Consigne::Patrouiller`]).
    Parcourir(Parcours),
    /// Axe de frappe (D-02, ordonné par le joueur) : un aéronef qui emporte des bombes
    /// vole le long de la droite de `de` à `a` et les y largue toutes, réparties
    /// régulièrement, puis rentre se poser d'où il est parti. Les autres l'ignorent.
    Frapper {
        /// Premier point visé.
        de: Pos,
        /// Dernier point visé (le même que `de` : toutes les bombes sur un point).
        a: Pos,
    },
    /// Poser des chantiers (CONSTRUCTIONS.md) : un élément, une ligne d'un glisser ou une part
    /// d'un plan, de 1 à [`MAX_ELEMENTS_POSE`] éléments, posés dans l'ordre (un élément empilé
    /// après celui du dessous). Le serveur juge chaque élément seul et répond à l'auteur de
    /// l'ordre par un [`ServerMessage::AccusePose`] de même `jeton`. Les unités qui savent
    /// bâtir l'un d'eux (le catalogue le dit) vont **bâtir** sa `zone`, les autres l'ignorent.
    /// On peut le donner sans unité ([`Consigne::sans_unite`]).
    Construire {
        /// Éléments.
        elements: Vec<ElementPose>,
        /// Zone de toute la pose, la même pour chacun de ses ordres ([`ZonePose::de`]).
        zone: ZonePose,
        /// Choisi par le client, rendu dans l'accusé.
        jeton: u16,
    },
    /// Bâtir les chantiers ouverts autour de `zone`, le plus proche d'abord, et ceux qu'on y
    /// posera ensuite ; y réparer les constructions endommagées et démonter celles qui sont à
    /// démonter. Donné sur un élément d'une pose, l'ordre vaut pour toute la zone de cette pose.
    /// Seules les unités qui savent bâtir y vont.
    Batir {
        /// Centre de la zone.
        zone: Pos,
    },
    /// Ordre d'un véhicule qui a du fret (D-03) : aller au dépôt `depot`, y charger
    /// `quantite` de la ressource `ressource` (0 : autant qu'il en tient), la porter à
    /// `vers` et l'y décharger, puis tenir sur place ; en **navette** (ordre permanent),
    /// recommencer sans fin, en attendant au dépôt qu'il y en ait. S'il lève les conteneurs
    /// (D-05), il prend d'abord ceux qui contiennent cette ressource, entiers, tant que leur part
    /// ne dépasse pas la quantité voulue. Les autres l'ignorent.
    Charger {
        /// Dépôt où charger (son numéro).
        depot: u32,
        /// Ressource (indice dans les ressources du catalogue).
        ressource: u16,
        /// Quantité dans son unité de compte ; 0 : le plein.
        quantite: f32,
        /// Où décharger.
        vers: Destination,
        /// Navette : recommencer sans fin.
        navette: bool,
    },
    /// Décharger tout ce qu'il porte (D-03) : un véhicule qui a du fret, ou un avion de transport, va à `vers` et y pose
    /// toute sa cargaison, puis tient. À vide, il ne bouge pas. Les autres l'ignorent.
    Decharger {
        /// Un dépôt, ou un point : [`Destination::Depot`] ou [`Destination::Point`], rien d'autre.
        vers: Destination,
    },
    /// Ordre permanent d'un véhicule qui a du fret (D-03) : **tenir ravitaillé** le groupe de
    /// l'unité `unite` depuis le dépôt `depot`. Il charge au dépôt les munitions des armes et
    /// le carburant des véhicules du groupe, le suit à distance, s'arrête près de lui quand il
    /// en a besoin (dépôt mobile) et retourne au dépôt une fois vide. Les autres l'ignorent.
    Ravitailler {
        /// Une unité du groupe à tenir ravitaillé.
        unite: u32,
        /// Dépôt où charger.
        depot: u32,
    },
    /// Mission de feu sur zone (D-02, ordonnée par le joueur), d'un genre d'obus au choix : les unités qui ont une arme à
    /// tir indirect (artillerie), et les navires qui ont un canon, se mettent en batterie là où ils sont et tirent
    /// `coups` coups chacun, répartis au hasard dans le disque de centre `centre` et de rayon
    /// `rayon`, puis tiennent. Une unité dont la portée ne couvre pas le centre ou dont l'arme
    /// ne tire pas ce genre d'obus l'ignore, comme les autres.
    MissionDeFeu {
        /// Centre de la zone.
        centre: Pos,
        /// Rayon de la zone (m), au plus [`RAYON_MISSION_MAX`].
        rayon: u16,
        /// Coups par pièce, au moins 1.
        coups: u16,
        /// Genre des obus.
        obus: Obus,
    },
    /// Largage (D-05) : un aéronef qui en est capable vole le long de la droite de `de` à `a` à sa
    /// hauteur de largage et y largue, à intervalle régulier, toute sa cargaison en plateformes sous
    /// voile ou tous ses passagers en parachute, puis rentre se poser d'où il est parti. Les autres
    /// l'ignorent.
    Larguer {
        /// Début de l'axe.
        de: Pos,
        /// Fin de l'axe.
        a: Pos,
        /// Ce qu'il largue.
        quoi: Largage,
    },
    /// Décontaminer la zone autour de `zone` (A-16) : les fantassins y ramassent les corps et
    /// les rassemblent en un tas au centre (un dépôt au sol de corps), à charger ensuite. Les
    /// véhicules l'ignorent.
    Decontaminer {
        /// Centre de la zone.
        zone: Pos,
    },
    /// Ordre permanent d'un véhicule qui a du fret (D-03, 2026-12-13) : **approvisionner les
    /// chantiers** autour de `zone` (même rayon que [`Consigne::Batir`]). Il charge ce qui leur
    /// manque au dépôt le plus proche qui l'a, le décharge dans la zone (où les chantiers puisent),
    /// et recommence ; il s'arrête quand plus aucun chantier de la zone n'attend de matériaux.
    /// Les autres l'ignorent.
    Approvisionner {
        /// Centre de la zone.
        zone: Pos,
    },
    /// Affectation à un site de traitement des corps, incinérateur ou fosse commune (A-16) : les
    /// personnes sanitaires (le catalogue le dit) vont seules chercher les corps de sa commune, le
    /// plus proche d'abord, et les y portent ; un véhicule qui a du fret y devient leur camion : il
    /// s'arrête près des corps, elles le chargent au maximum, il les ramène au site. Les autres
    /// l'ignorent.
    TraiterCorps {
        /// Numéro du site (une construction).
        site: u32,
    },
    /// Détacher (D-01) : les unités quittent leur formation et forment ensemble un groupe ad
    /// hoc, sans formation supérieure ; elles gardent leur ordre en cours. Donné à une
    /// formation, elle quitte sa formation supérieure.
    Detacher,
    /// Rattacher à la formation `formation` (D-01) : les unités en deviennent membres directs,
    /// après les siens ; une formation, d'un échelon plus petit, en devient la dernière
    /// subordonnée. Ils prennent sa consigne en cours.
    Rattacher {
        /// Numéro de la formation.
        formation: u32,
    },
    /// Ordre permanent d'un engin de débarquement : **navette** entre le navire `navire` et la
    /// grève `plage` (G-06). Bord à bord, il y charge des formations entières, dans l'ordre de
    /// l'organigramme, puis, quand plus aucune unité n'y est, ses stocks ; il s'échoue devant
    /// `plage`, les débarque et revient, jusqu'à avoir vidé le navire. Déjà chargé, il commence
    /// par la grève. Donné au navire `navire` lui-même, il met à l'eau les engins qu'il porte, et
    /// chacun reçoit cette navette.
    ///
    /// Donné à un hélicoptère qui en est capable ([`Heliportage`](crate::catalogue::Heliportage)) : **héliportage**. Il
    /// se pose sur le pont de `navire`, y prend des formations entières, celles qui n'y ont pas de véhicule (les autres
    /// débarquent par la mer), les dépose en `plage`, n'importe où à terre, posé ou au treuil, et revient, jusqu'à ce
    /// qu'il n'en reste plus. Les autres unités l'ignorent.
    Transborder {
        /// Numéro du navire à vider.
        navire: u32,
        /// Point de débarquement ou de dépose.
        plage: Pos,
    },
    /// **Rembarquement** depuis une grève (G-06), hors de tout port : la navette dans l'autre sens. Les unités au sol vont
    /// à `plage` et y attendent ; les engins de débarquement s'y échouent, prennent des formations entières, dans l'ordre
    /// de l'organigramme, les portent au navire `navire`, et recommencent jusqu'à la dernière. Un engin déjà chargé
    /// commence par le navire ; plus personne n'attend, il rentre à son radier s'il y a une place. Donné au navire
    /// `navire` lui-même, il met à l'eau les engins qu'il porte, et chacun reçoit cette navette. Un même ordre va aux
    /// unités et aux engins : chacun en fait sa part.
    ///
    /// Donné à un hélicoptère qui en est capable ([`Heliportage`](crate::catalogue::Heliportage)), l'**héliportage** dans
    /// l'autre sens : il se pose en `plage`, n'importe où à terre, ou s'y tient au treuil, prend des formations entières
    /// de gens à pied et les porte sur le pont de `navire`.
    Rembarquer {
        /// Numéro du navire où monter.
        navire: u32,
        /// Où attendre : la grève des engins, ou la zone des hélicoptères.
        plage: Pos,
    },
    /// **Reprise** des stocks laissés sur une grève (G-06) : la navette d'un engin de débarquement va prendre le dépôt
    /// `depot`, au bord de l'eau, et le porte aux cales de `navire`, jusqu'à ce que le dépôt soit vide ou le navire plein.
    /// Déjà chargé, il commence par le navire. Donné au navire `navire` lui-même, il met à l'eau les engins qu'il porte, et
    /// chacun reçoit cette navette. Les autres l'ignorent.
    Reprendre {
        /// Numéro du navire où porter les stocks.
        navire: u32,
        /// Dépôt à vider (son numéro).
        depot: u32,
    },
    /// Ordre permanent d'un avion qui largue du fret (D-05) : **navette de largage**. Il se pose
    /// au dépôt `depot`, y charge des plateformes pleines, une ressource chacune et chacune son
    /// tour, les largue le long de l'axe de `de` à `a`, rentre et recommence, jusqu'à ce que le
    /// dépôt n'ait plus rien de demandé ou qu'un autre ordre arrive. Déjà chargé, il commence
    /// par larguer. Les autres l'ignorent.
    NavetteLargage {
        /// Dépôt où charger (son numéro).
        depot: u32,
        /// Ressources à livrer (indices dans celles du catalogue), strictement croissantes,
        /// [`MAX_LOTS`] au plus ; vide : tout le dépôt.
        ressources: Vec<u16>,
        /// Début de l'axe.
        de: Pos,
        /// Fin de l'axe.
        a: Pos,
    },
    /// Changer d'armement (D-02) : un aéronef posé prend le chargement `chargement` de son
    /// type ; il rend au dépôt à portée (ou à la soute du navire qui le porte) les bombes d'un
    /// autre et en demande de celui-ci, une à la fois, comme pour se réarmer. En vol, il le
    /// prendra à son prochain poser. Une arme nucléaire ne se décharge pas : on la tire. Les
    /// autres l'ignorent.
    Armer {
        /// Indice dans les chargements de son type.
        chargement: u8,
    },
    /// Emballer (D-05) : un véhicule qui a du fret va au dépôt `depot`, y met `quantite` de la
    /// ressource `ressource` (0 : tout) en caisses, sur palettes, ou ses palettes en conteneurs
    /// (d'abord celui qui n'est pas plein, quoi qu'il contienne), puis tient sur place. Un
    /// contenant vide par colis est pris au dépôt, s'il en faut un. Les autres l'ignorent.
    Emballer {
        /// Dépôt (son numéro).
        depot: u32,
        /// Ressource (indice dans les ressources du catalogue).
        ressource: u16,
        /// Quantité dans son unité de compte ; 0 : tout.
        quantite: f32,
        /// En caisses, sur palettes ou en conteneurs.
        colis: Colis,
    },
    /// Déballer (D-05) : le contraire de [`Consigne::Emballer`], palettes d'abord ; les
    /// contenants vides reviennent au dépôt. Si la ressource est le conteneur vide du catalogue,
    /// il ouvre des conteneurs pleins et en sort les palettes ; la quantité les compte.
    Deballer {
        /// Dépôt (son numéro).
        depot: u32,
        /// Ressource (indice dans les ressources du catalogue).
        ressource: u16,
        /// Quantité dans son unité de compte ; 0 : tout.
        quantite: f32,
    },
    /// Transvaser (D-05) : un véhicule qui a du fret rejoint le véhicule `vers` et y passe sa
    /// cargaison, colis compris, tant qu'il y a de la place, puis tient sur place. Les autres
    /// l'ignorent.
    Transvaser {
        /// Numéro du véhicule qui reçoit, qui a du fret lui aussi.
        vers: u32,
    },
    /// Démonter des constructions (CONSTRUCTIONS.md) et celles empilées dessus, ou y renoncer :
    /// comme [`Consigne::Construire`], un ordre qu'on peut donner sans unité. Les unités qui
    /// savent bâtir l'une d'elles vont **bâtir** leur zone ([`Consigne::Batir`]) ; démontée, chacune rend une part
    /// de ses matériaux, laissés au sol. Un chantier sans travail disparaît aussitôt et rend tout
    /// ce qui lui a été livré.
    Demonter {
        /// Leurs numéros, de 1 à [`MAX_ELEMENTS_POSE`].
        constructions: Vec<u32>,
        /// Y renoncer : elles restent, telles qu'elles sont.
        annuler: bool,
    },
    /// Dépanner (SYSTEMES, véhicules) : un dépanneur (le catalogue le dit) rejoint le véhicule
    /// terrestre `vehicule`, l'attelle et le ramène à l'atelier de maintenance le plus proche, où il
    /// le dételle. Sans atelier, ou s'il s'agit d'une épave, il le garde attelé et tient : un
    /// [`Consigne::Rejoindre`] l'emmène ailleurs. Les autres l'ignorent.
    Depanner {
        /// Numéro du véhicule à dépanner.
        vehicule: u32,
    },
    /// Un dépanneur dételle sur place le véhicule qu'il remorque, puis tient. Les autres l'ignorent.
    Deteler,
    /// Remettre en route un véhicule civil abandonné (SYSTEMES, véhicules civils trouvés) : les unités à pied vont à
    /// l'épave, si elle peut repartir ([`Epave::trouvee`](crate::epaves::Epave::trouvee)) ; la première y travaille, puis
    /// toutes montent à bord du véhicule, qui rejoint sa formation. Batterie à plat, il leur faut un véhicule en état de
    /// rouler à côté. Les autres l'ignorent.
    RemettreEnRoute {
        /// Son centre, dans la tile qui la sème : elles y vont, même si le serveur ne simule pas encore cette tile.
        pos: Pos,
        /// Son rang parmi celles de cette tile ([`semer`](crate::epaves::semer)).
        epave: u32,
    },
    /// Éteindre le feu autour de `zone` (A-06), à [`RAYON_INCENDIE`] m au plus, végétation et
    /// bâtiments : les unités qui ont une lance à incendie vont aux flammes les plus proches, les
    /// arrosent à portée, et recommencent tant qu'il y en a ; à court d'eau, elles tiennent. Les
    /// autres l'ignorent.
    Eteindre {
        /// Centre de la zone.
        zone: Pos,
    },
    /// Ordre permanent d'une formation (G-06) : **sécuriser** la commune où est `zone`. Chacun de ses groupes va au
    /// zombie le plus proche de lui dans la commune, l'abat et passe au suivant, sans qu'ils soient deux sur le même ; il
    /// laisse les hordes trop nombreuses pour lui. Quand il n'y en a plus, il se tient près de la mairie, prêt pour ceux
    /// qui y reviennent. Donné à des unités, elles forment d'abord ensemble un groupe ad hoc. Hors d'une commune, et pour
    /// les navires et les aéronefs, sans effet.
    Securiser {
        /// Un point de la commune.
        zone: Pos,
    },
    /// Installer des colons autour de `zone` (A-15) : le navire rejoint le port repris le plus proche de ce
    /// point, y débarque les siens, et chacun marche jusqu'à un logement libre, le plus près du point d'abord.
    /// Sans colons à bord, il fait la navette : il va en chercher outre-mer, comme pour [`Consigne::ChercherColons`], les
    /// installe, et recommence jusqu'à un autre ordre. Les navires sans place pour eux, et les autres unités, l'ignorent.
    Installer {
        /// Où les loger.
        zone: Pos,
    },
    /// Embarquer des colons parmi les réfugiés de l'outre-mer (A-14, A-15) : le navire rejoint le port d'outre-mer le
    /// plus proche de `zone` où il en reste, y fait le plein et y attend la suite. Les navires sans place pour eux, et
    /// les autres unités, l'ignorent.
    ChercherColons {
        /// Un point près du port où les prendre.
        zone: Pos,
    },
    /// Lever une formation parmi les colons logés autour de `zone` (A-18) : les colons valides les plus
    /// proches de ce point sortent de chez eux, devant leur porte, et s'y rassemblent, sans armes
    /// chargées ni provisions. S'ils ne sont pas assez nombreux, personne ne sort. Comme
    /// [`Consigne::Construire`], un ordre qu'on peut donner sans unité : celles qui le reçoivent
    /// l'ignorent.
    Mobiliser {
        /// Où ils se rassemblent.
        zone: Pos,
        /// Modèle de la formation (indice dans les formations du catalogue) : civile
        /// ([`Catalogue::civile`](crate::catalogue::Catalogue::civile)).
        modele: u16,
    },
    /// S'instruire dans le camp où l'on est, pour devenir une formation de ce modèle (G-06, A-18). Le temps
    /// court tant que le camp a sa garnison ; assez d'instruits au même camp, et ils la forment. Appelée
    /// ailleurs, une unité garde ce qu'elle a déjà appris. Celles que l'instruction n'admet pas
    /// ([`Instruction::admet`](crate::catalogue::Instruction::admet)), ou qui sont hors d'un camp, l'ignorent.
    Instruire {
        /// Modèle de la formation (indice dans les formations du catalogue).
        modele: u16,
    },
    /// Changer la file de production d'une usine ou d'une raffinerie (A-09) : elle fait sa première tâche dès qu'elle est
    /// tenue, qu'elle a du courant et de quoi, lot après lot, puis passe à la suivante. Comme
    /// [`Consigne::Construire`], un ordre qu'on peut donner sans unité : celles qui le reçoivent l'ignorent.
    Produire {
        /// Catégorie du site ([`crate::lieux::Lieu::categorie`]).
        categorie: u8,
        /// Son rang dans sa catégorie ([`crate::lieux::Lieux::rang`]).
        rang: u32,
        /// Ce qui change à sa file.
        geste: GesteFile,
    },
    /// Fret (D-03, G-03) : un navire qui a des cales ([`TypeNavire::charge`](crate::catalogue::TypeNavire))
    /// va mouiller devant un port, y charge ce que ses dépôts ont, le porte à un autre et l'y laisse ; par la haute
    /// mer s'il le faut (G-01). Un port sans garnison le fait attendre. Un autre ordre y met fin, la cargaison reste
    /// à bord. Déjà chargé, il commence par décharger. Un train de fret fait de même d'une gare à l'autre. Les autres
    /// l'ignorent.
    Fret(Liaison),
    /// Régler la consigne de tir (D-02) : ceux qui la reçoivent la gardent, et continuent ce qu'ils faisaient. Donnée à
    /// une formation, elle va à toutes ses unités, à l'ordre propre ou non.
    Tirer(ConsigneTir),
    /// Changer les groupements tactiques (D-01) : ceux qui la reçoivent continuent ce qu'ils faisaient. Donnée à une
    /// formation, elle va à toutes ses unités.
    Grouper(Regroupement),
}

impl Consigne {
    /// Un ordre qu'on peut donner sans unité : il porte sur des constructions, que des bâtisseurs
    /// bâtiront ou démonteront ensuite, sur des colons, qui deviennent des unités, sur une usine, que sa
    /// garnison fait marcher, ou sur un groupement entier.
    pub fn sans_unite(&self) -> bool {
        match self {
            Consigne::Construire { .. }
            | Consigne::Demonter { .. }
            | Consigne::Mobiliser { .. }
            | Consigne::Produire { .. } => true,
            Consigne::Grouper(r) => r.sans_unite(),
            _ => false,
        }
    }

    /// Genre de la consigne : l'octet `CONSIGNE_*` qui l'ouvre dans l'encodage.
    pub fn genre(&self) -> u8 {
        match self {
            Consigne::Tenir => CONSIGNE_TENIR,
            Consigne::Rejoindre { .. } => CONSIGNE_REJOINDRE,
            Consigne::Former { .. } => CONSIGNE_FORMER,
            Consigne::Monter => CONSIGNE_MONTER,
            Consigne::Decharger { .. } => CONSIGNE_DECHARGER,
            Consigne::Embarquer { .. } => CONSIGNE_EMBARQUER,
            Consigne::Debarquer => CONSIGNE_DEBARQUER,
            Consigne::Entrer { .. } => CONSIGNE_ENTRER,
            Consigne::Poster { .. } => CONSIGNE_POSTER,
            Consigne::Patrouiller(_) => CONSIGNE_PATROUILLER,
            Consigne::Frapper { .. } => CONSIGNE_FRAPPER,
            Consigne::Construire { .. } => CONSIGNE_CONSTRUIRE,
            Consigne::Batir { .. } => CONSIGNE_BATIR,
            Consigne::Charger { navette: false, .. } => CONSIGNE_CHARGER,
            Consigne::Charger { navette: true, .. } => CONSIGNE_NAVETTE,
            Consigne::Ravitailler { .. } => CONSIGNE_RAVITAILLER,
            Consigne::MissionDeFeu { .. } => CONSIGNE_MISSION_DE_FEU,
            Consigne::Larguer { .. } => CONSIGNE_LARGUER,
            Consigne::Decontaminer { .. } => CONSIGNE_DECONTAMINER,
            Consigne::Approvisionner { .. } => CONSIGNE_APPROVISIONNER,
            Consigne::TraiterCorps { .. } => CONSIGNE_TRAITER_CORPS,
            Consigne::Detacher => CONSIGNE_DETACHER,
            Consigne::Rattacher { .. } => CONSIGNE_RATTACHER,
            Consigne::Transborder { .. } => CONSIGNE_TRANSBORDER,
            Consigne::Rembarquer { .. } => CONSIGNE_REMBARQUER,
            Consigne::Reprendre { .. } => CONSIGNE_REPRENDRE,
            Consigne::NavetteLargage { .. } => CONSIGNE_NAVETTE_LARGAGE,
            Consigne::Armer { .. } => CONSIGNE_ARMER,
            Consigne::Emballer { .. } => CONSIGNE_EMBALLER,
            Consigne::Deballer { .. } => CONSIGNE_DEBALLER,
            Consigne::Transvaser { .. } => CONSIGNE_TRANSVASER,
            Consigne::Demonter { .. } => CONSIGNE_DEMONTER,
            Consigne::Parcourir(_) => CONSIGNE_PARCOURIR,
            Consigne::Depanner { .. } => CONSIGNE_DEPANNER,
            Consigne::Deteler => CONSIGNE_DETELER,
            Consigne::RemettreEnRoute { .. } => CONSIGNE_REMETTRE_EN_ROUTE,
            Consigne::Eteindre { .. } => CONSIGNE_ETEINDRE,
            Consigne::Installer { .. } => CONSIGNE_INSTALLER,
            Consigne::Securiser { .. } => CONSIGNE_SECURISER,
            Consigne::ChercherColons { .. } => CONSIGNE_CHERCHER_COLONS,
            Consigne::Mobiliser { .. } => CONSIGNE_MOBILISER,
            Consigne::Instruire { .. } => CONSIGNE_INSTRUIRE,
            Consigne::Produire { .. } => CONSIGNE_PRODUIRE,
            Consigne::Fret(_) => CONSIGNE_FRET,
            Consigne::Tirer(_) => CONSIGNE_TIRER,
            Consigne::Grouper(_) => CONSIGNE_GROUPER,
        }
    }

    /// But de la consigne, s'il y a un point où aller.
    pub fn but(&self) -> Option<Pos> {
        match self {
            Consigne::Rejoindre { but } | Consigne::Former { but, .. } => Some(*but),
            Consigne::Batir { zone }
            | Consigne::Decontaminer { zone }
            | Consigne::Approvisionner { zone }
            | Consigne::Eteindre { zone }
            | Consigne::Installer { zone }
            | Consigne::ChercherColons { zone }
            | Consigne::Securiser { zone }
            | Consigne::Mobiliser { zone, .. } => Some(*zone),
            Consigne::Patrouiller(p) => Some(p.centre),
            Consigne::Parcourir(p) => p.points.first().copied(),
            Consigne::MissionDeFeu { centre, .. } => Some(*centre),
            Consigne::RemettreEnRoute { pos, .. } => Some(*pos),
            Consigne::Transborder { plage, .. } | Consigne::Rembarquer { plage, .. } => Some(*plage),
            _ => None,
        }
    }
}

/// Genre de [`Consigne::Tenir`].
pub const CONSIGNE_TENIR: u8 = 0;

/// Genre de [`Consigne::Rejoindre`].
pub const CONSIGNE_REJOINDRE: u8 = 1;

/// Genre de [`Consigne::Embarquer`].
pub const CONSIGNE_EMBARQUER: u8 = 2;

/// Genre de [`Consigne::Debarquer`].
pub const CONSIGNE_DEBARQUER: u8 = 3;

/// Genre de [`Consigne::Patrouiller`].
pub const CONSIGNE_PATROUILLER: u8 = 4;

/// Genre de [`Consigne::Frapper`].
pub const CONSIGNE_FRAPPER: u8 = 5;

/// Genre de [`Consigne::Construire`].
pub const CONSIGNE_CONSTRUIRE: u8 = 6;

/// Genre de [`Consigne::Batir`].
pub const CONSIGNE_BATIR: u8 = 7;

/// Genre de [`Consigne::Charger`] sans navette.
pub const CONSIGNE_CHARGER: u8 = 8;

/// Genre de [`Consigne::Charger`] en navette.
pub const CONSIGNE_NAVETTE: u8 = 9;

/// Genre de [`Consigne::Ravitailler`].
pub const CONSIGNE_RAVITAILLER: u8 = 10;

/// Genre de [`Consigne::Decontaminer`].
pub const CONSIGNE_DECONTAMINER: u8 = 11;

/// Genre de [`Consigne::Entrer`].
pub const CONSIGNE_ENTRER: u8 = 12;

/// Genre de [`Consigne::MissionDeFeu`].
pub const CONSIGNE_MISSION_DE_FEU: u8 = 13;

/// Genre de [`Consigne::Larguer`].
pub const CONSIGNE_LARGUER: u8 = 14;

/// Genre de [`Consigne::TraiterCorps`].
pub const CONSIGNE_TRAITER_CORPS: u8 = 15;

/// Genre de [`Consigne::Approvisionner`].
pub const CONSIGNE_APPROVISIONNER: u8 = 16;

/// Genre de [`Consigne::Detacher`].
pub const CONSIGNE_DETACHER: u8 = 17;

/// Genre de [`Consigne::Rattacher`].
pub const CONSIGNE_RATTACHER: u8 = 18;

/// Genre de [`Consigne::Transborder`].
pub const CONSIGNE_TRANSBORDER: u8 = 19;

/// Genre de [`Consigne::NavetteLargage`].
pub const CONSIGNE_NAVETTE_LARGAGE: u8 = 20;

/// Genre de [`Consigne::Armer`].
pub const CONSIGNE_ARMER: u8 = 21;

/// Genre de [`Consigne::Emballer`].
pub const CONSIGNE_EMBALLER: u8 = 22;

/// Genre de [`Consigne::Deballer`].
pub const CONSIGNE_DEBALLER: u8 = 23;

/// Genre de [`Consigne::Transvaser`].
pub const CONSIGNE_TRANSVASER: u8 = 24;

/// Genre de [`Consigne::Demonter`].
pub const CONSIGNE_DEMONTER: u8 = 25;

/// Genre de [`Consigne::Parcourir`].
pub const CONSIGNE_PARCOURIR: u8 = 26;

/// Genre de [`Consigne::Depanner`].
pub const CONSIGNE_DEPANNER: u8 = 27;

/// Genre de [`Consigne::Deteler`].
pub const CONSIGNE_DETELER: u8 = 28;

/// Genre de [`Consigne::Eteindre`].
pub const CONSIGNE_ETEINDRE: u8 = 29;

/// Genre de [`Consigne::Installer`].
pub const CONSIGNE_INSTALLER: u8 = 30;

/// Genre de [`Consigne::Mobiliser`].
pub const CONSIGNE_MOBILISER: u8 = 31;

/// Genre de [`Consigne::Instruire`].
pub const CONSIGNE_INSTRUIRE: u8 = 32;

/// Genre de [`Consigne::Produire`].
pub const CONSIGNE_PRODUIRE: u8 = 33;

/// Genre de [`Consigne::Fret`].
pub const CONSIGNE_FRET: u8 = 34;

/// Genre de [`Consigne::RemettreEnRoute`].
pub const CONSIGNE_REMETTRE_EN_ROUTE: u8 = 35;

/// Genre de [`Consigne::Poster`].
pub const CONSIGNE_POSTER: u8 = 36;

/// Genre de [`Consigne::Securiser`].
pub const CONSIGNE_SECURISER: u8 = 37;

/// Genre de [`Consigne::ChercherColons`].
pub const CONSIGNE_CHERCHER_COLONS: u8 = 38;

/// Genre de [`Consigne::Rembarquer`].
pub const CONSIGNE_REMBARQUER: u8 = 39;

/// Genre de [`Consigne::Reprendre`].
pub const CONSIGNE_REPRENDRE: u8 = 40;

/// Genre de [`Consigne::Tirer`].
pub const CONSIGNE_TIRER: u8 = 41;

/// Genre de [`Consigne::Former`].
pub const CONSIGNE_FORMER: u8 = 42;

/// Genre de [`Consigne::Monter`].
pub const CONSIGNE_MONTER: u8 = 43;

/// Genre de [`Consigne::Decharger`].
pub const CONSIGNE_DECHARGER: u8 = 44;

/// Genre de [`Consigne::Grouper`].
pub const CONSIGNE_GROUPER: u8 = 45;

/// Le plus grand genre d'une consigne : une formation peut avoir reçu n'importe laquelle.
pub const CONSIGNE_DERNIERE: u8 = CONSIGNE_GROUPER;

pub(super) const VERS_DEPOT: u8 = 0;

pub(super) const VERS_POINT: u8 = 1;

pub(super) const VERS_UNITE: u8 = 2;

pub(super) const VERS_A_BORD: u8 = 3;

impl Parcours {
    /// Un octet (le nombre de points, et la boucle dans le bit de poids fort), puis les points.
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.u8(self.points.len().min(0x7f) as u8 | (u8::from(self.boucle) << 7));
        for p in &self.points {
            w.pos(*p);
        }
    }

    /// Strict : un nombre de points dans `bornes`, et pas de boucle sans point.
    pub(super) fn lire(r: &mut Reader<'_>, bornes: std::ops::RangeInclusive<usize>) -> Result<Parcours> {
        let x = r.u8()?;
        let (n, boucle) = (usize::from(x & 0x7f), x & 0x80 != 0);
        if !bornes.contains(&n) || (boucle && n == 0) {
            return Err(Invalid);
        }
        Ok(Parcours { points: (0..n).map(|_| r.pos()).collect::<Result<_>>()?, boucle })
    }
}

impl Codec for Patrouille {
    fn ecrire(&self, w: &mut Writer) {
        w.pos(self.centre);
        w.u16(self.rayon);
        w.u8(self.axe);
        w.u8(match self.forme {
            Forme::Cercle => 0,
            Forme::Huit => 1,
        });
    }
    /// Strict : rayon borné, forme connue, axe nul pour un cercle (une seule écriture).
    fn lire(r: &mut Reader<'_>) -> Result<Patrouille> {
        let (centre, rayon, axe) = (r.pos()?, r.u16()?, r.u8()?);
        let forme = match r.u8()? {
            0 if axe == 0 => Forme::Cercle,
            1 => Forme::Huit,
            _ => return Err(Invalid),
        };
        if !RAYON_PATROUILLE.contains(&rayon) {
            return Err(Invalid);
        }
        Ok(Patrouille { centre, rayon, axe, forme })
    }
}

codec_enum!(Destination {
    VERS_DEPOT => Depot(n: Varint),
    VERS_POINT => Point(p: Position),
    VERS_UNITE => Unite(n: Varint),
    VERS_A_BORD => ABord(),
});

codec_struct!(ElementPose { construction: U16, pos: Position, cap: U8, niveau: U8 }
    si niveau < crate::catalogue::MAX_NIVEAUX);

impl Codec for Colis {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }
    fn lire(r: &mut Reader<'_>) -> Result<Colis> {
        Colis::TOUTES.get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}

impl Destination {
    /// Strict : là où l'on pose une cargaison entière, un dépôt ou un point ([`Consigne::Decharger`]).
    fn lire_une_pose(r: &mut Reader<'_>) -> Result<Destination> {
        match Destination::lire(r)? {
            vers @ (Destination::Depot(_) | Destination::Point(_)) => Ok(vers),
            Destination::Unite(_) | Destination::ABord => Err(Invalid),
        }
    }
}

impl Codec for Disposition {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }
    fn lire(r: &mut Reader<'_>) -> Result<Disposition> {
        Disposition::TOUTES.get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}

impl Codec for RefusChantier {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }
    fn lire(r: &mut Reader<'_>) -> Result<RefusChantier> {
        RefusChantier::TOUS.get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}

/// Une consigne : son genre ([`Consigne::genre`]), puis ses champs ; celle d'un ordre, et
/// celle d'une formation dans un instantané du serveur. `Charger` a deux genres : en navette
/// ou non.
impl Codec for Consigne {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(self.genre());
        match self {
            Consigne::Tenir | Consigne::Debarquer | Consigne::Detacher | Consigne::Deteler | Consigne::Monter => {}
            Consigne::Former { but, disposition } => {
                w.pos(*but);
                disposition.ecrire(w);
            }
            Consigne::Decharger { vers } => vers.ecrire(w),
            Consigne::Rejoindre { but: p }
            | Consigne::Approvisionner { zone: p }
            | Consigne::Batir { zone: p }
            | Consigne::Eteindre { zone: p }
            | Consigne::Installer { zone: p }
            | Consigne::ChercherColons { zone: p }
            | Consigne::Securiser { zone: p }
            | Consigne::Decontaminer { zone: p } => w.pos(*p),
            Consigne::Embarquer { vehicule: n }
            | Consigne::Depanner { vehicule: n }
            | Consigne::Poster { construction: n }
            | Consigne::TraiterCorps { site: n }
            | Consigne::Rattacher { formation: n }
            | Consigne::Transvaser { vers: n } => w.varint(u64::from(*n)),
            Consigne::Entrer { tile, batiment } => {
                w.tile(*tile);
                w.varint(*batiment);
            }
            Consigne::RemettreEnRoute { pos, epave } => {
                w.pos(*pos);
                w.varint(u64::from(*epave));
            }
            Consigne::Patrouiller(p) => p.ecrire(w),
            Consigne::Parcourir(p) => p.ecrire(w),
            Consigne::Frapper { de, a } => {
                w.pos(*de);
                w.pos(*a);
            }
            Consigne::Larguer { de, a, quoi } => {
                w.pos(*de);
                w.pos(*a);
                w.u8(*quoi as u8);
            }
            Consigne::Construire { elements, zone, jeton } => {
                w.u16(*jeton);
                zone.ecrire(w);
                Liste::<Lui, MAX_ELEMENTS_POSE>::ecrire(w, elements);
            }
            Consigne::Ravitailler { unite, depot } => {
                w.varint(u64::from(*unite));
                w.varint(u64::from(*depot));
            }
            Consigne::MissionDeFeu { centre, rayon, coups, obus } => {
                w.pos(*centre);
                w.u16(*rayon);
                w.u16(*coups);
                w.u8(*obus as u8);
            }
            Consigne::Charger { depot, ressource, quantite, vers, navette: _ } => {
                w.varint(u64::from(*depot));
                w.u16(*ressource);
                w.f32(*quantite);
                vers.ecrire(w);
            }
            Consigne::Transborder { navire, plage } | Consigne::Rembarquer { navire, plage } => {
                w.varint(u64::from(*navire));
                w.pos(*plage);
            }
            Consigne::Reprendre { navire, depot } => {
                w.varint(u64::from(*navire));
                w.varint(u64::from(*depot));
            }
            Consigne::NavetteLargage { depot, ressources, de, a } => {
                w.varint(u64::from(*depot));
                Liste::<U16, MAX_LOTS>::ecrire(w, ressources);
                w.pos(*de);
                w.pos(*a);
            }
            Consigne::Armer { chargement } => w.u8(*chargement),
            Consigne::Emballer { depot, ressource, quantite, colis } => {
                w.varint(u64::from(*depot));
                w.u16(*ressource);
                w.f32(*quantite);
                colis.ecrire(w);
            }
            Consigne::Deballer { depot, ressource, quantite } => {
                w.varint(u64::from(*depot));
                w.u16(*ressource);
                w.f32(*quantite);
            }
            Consigne::Demonter { constructions, annuler } => {
                w.u8(u8::from(*annuler));
                Liste::<Varint, MAX_ELEMENTS_POSE>::ecrire(w, constructions);
            }
            Consigne::Mobiliser { zone, modele } => {
                w.pos(*zone);
                w.u16(*modele);
            }
            Consigne::Instruire { modele } => w.u16(*modele),
            Consigne::Produire { categorie, rang, geste } => {
                w.u8(*categorie);
                w.varint(u64::from(*rang));
                geste.ecrire(w);
            }
            Consigne::Tirer(c) => c.ecrire(w),
            Consigne::Grouper(x) => x.ecrire(w),
            Consigne::Fret(liaison) => liaison.ecrire(w),
        }
    }

    /// Strict : ce qu'écrit [`Codec::ecrire`], rien d'autre.
    fn lire(r: &mut Reader<'_>) -> Result<Consigne> {
        Ok(match r.u8()? {
            CONSIGNE_TENIR => Consigne::Tenir,
            CONSIGNE_REJOINDRE => Consigne::Rejoindre { but: r.pos()? },
            CONSIGNE_FORMER => Consigne::Former { but: r.pos()?, disposition: Disposition::lire(r)? },
            CONSIGNE_MONTER => Consigne::Monter,
            CONSIGNE_DECHARGER => Consigne::Decharger { vers: Destination::lire_une_pose(r)? },
            CONSIGNE_EMBARQUER => Consigne::Embarquer { vehicule: Varint::lire(r)? },
            CONSIGNE_DEBARQUER => Consigne::Debarquer,
            CONSIGNE_DEPANNER => Consigne::Depanner { vehicule: Varint::lire(r)? },
            CONSIGNE_DETELER => Consigne::Deteler,
            CONSIGNE_ENTRER => Consigne::Entrer { tile: r.tile()?, batiment: r.varint()? },
            CONSIGNE_REMETTRE_EN_ROUTE => Consigne::RemettreEnRoute { pos: r.pos()?, epave: Varint::lire(r)? },
            CONSIGNE_PATROUILLER => Consigne::Patrouiller(Patrouille::lire(r)?),
            CONSIGNE_PARCOURIR => Consigne::Parcourir(Parcours::lire(r, 2..=MAX_POINTS_PARCOURS)?),
            CONSIGNE_FRAPPER => Consigne::Frapper { de: r.pos()?, a: r.pos()? },
            CONSIGNE_CONSTRUIRE => {
                let jeton = r.u16()?;
                let zone = ZonePose::lire(r)?;
                let elements = Liste::<Lui, MAX_ELEMENTS_POSE>::lire(r)?;
                if elements.is_empty() {
                    return Err(Invalid);
                }
                Consigne::Construire { elements, zone, jeton }
            }
            CONSIGNE_APPROVISIONNER => Consigne::Approvisionner { zone: r.pos()? },
            CONSIGNE_BATIR => Consigne::Batir { zone: r.pos()? },
            CONSIGNE_ETEINDRE => Consigne::Eteindre { zone: r.pos()? },
            CONSIGNE_INSTALLER => Consigne::Installer { zone: r.pos()? },
            CONSIGNE_SECURISER => Consigne::Securiser { zone: r.pos()? },
            CONSIGNE_CHERCHER_COLONS => Consigne::ChercherColons { zone: r.pos()? },
            CONSIGNE_DECONTAMINER => Consigne::Decontaminer { zone: r.pos()? },
            CONSIGNE_TRAITER_CORPS => Consigne::TraiterCorps { site: Varint::lire(r)? },
            CONSIGNE_MISSION_DE_FEU => {
                let (centre, rayon, coups) = (r.pos()?, r.u16()?, r.u16()?);
                let obus = match r.u8()? {
                    0 => Obus::Explosif,
                    1 => Obus::Eclairant,
                    _ => return Err(Invalid),
                };
                if rayon > RAYON_MISSION_MAX || coups == 0 {
                    return Err(Invalid);
                }
                Consigne::MissionDeFeu { centre, rayon, coups, obus }
            }
            CONSIGNE_LARGUER => {
                let (de, a) = (r.pos()?, r.pos()?);
                let quoi = match r.u8()? {
                    0 => Largage::Fret,
                    1 => Largage::Passagers,
                    _ => return Err(Invalid),
                };
                Consigne::Larguer { de, a, quoi }
            }
            CONSIGNE_RAVITAILLER => Consigne::Ravitailler { unite: Varint::lire(r)?, depot: Varint::lire(r)? },
            c @ (CONSIGNE_CHARGER | CONSIGNE_NAVETTE) => {
                let (depot, ressource, quantite) = (Varint::lire(r)?, r.u16()?, Quantite::lire(r)?);
                let (vers, navette) = (Destination::lire(r)?, c == CONSIGNE_NAVETTE);
                if navette && vers == Destination::ABord {
                    return Err(Invalid);
                }
                Consigne::Charger { depot, ressource, quantite, vers, navette }
            }
            CONSIGNE_DETACHER => Consigne::Detacher,
            CONSIGNE_TIRER => Consigne::Tirer(ConsigneTir::lire(r)?),
            CONSIGNE_GROUPER => Consigne::Grouper(Regroupement::lire(r)?),
            CONSIGNE_RATTACHER => Consigne::Rattacher { formation: Varint::lire(r)? },
            CONSIGNE_TRANSBORDER => Consigne::Transborder { navire: Varint::lire(r)?, plage: r.pos()? },
            CONSIGNE_REMBARQUER => Consigne::Rembarquer { navire: Varint::lire(r)?, plage: r.pos()? },
            CONSIGNE_REPRENDRE => Consigne::Reprendre { navire: Varint::lire(r)?, depot: Varint::lire(r)? },
            CONSIGNE_NAVETTE_LARGAGE => {
                let depot = Varint::lire(r)?;
                let ressources = Liste::<U16, MAX_LOTS>::lire(r)?;
                if ressources.windows(2).any(|p| p[0] >= p[1]) {
                    return Err(Invalid);
                }
                Consigne::NavetteLargage { depot, ressources, de: r.pos()?, a: r.pos()? }
            }
            CONSIGNE_ARMER => {
                let chargement = r.u8()?;
                if usize::from(chargement) >= crate::catalogue::MAX_CHARGEMENTS {
                    return Err(Invalid);
                }
                Consigne::Armer { chargement }
            }
            CONSIGNE_EMBALLER => Consigne::Emballer {
                depot: Varint::lire(r)?,
                ressource: r.u16()?,
                quantite: Quantite::lire(r)?,
                colis: Colis::lire(r)?,
            },
            CONSIGNE_DEBALLER => {
                Consigne::Deballer { depot: Varint::lire(r)?, ressource: r.u16()?, quantite: Quantite::lire(r)? }
            }
            CONSIGNE_TRANSVASER => Consigne::Transvaser { vers: Varint::lire(r)? },
            CONSIGNE_POSTER => Consigne::Poster { construction: Varint::lire(r)? },
            CONSIGNE_DEMONTER => {
                let annuler = match r.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(Invalid),
                };
                let constructions = Liste::<Varint, MAX_ELEMENTS_POSE>::lire(r)?;
                if constructions.is_empty() {
                    return Err(Invalid);
                }
                Consigne::Demonter { constructions, annuler }
            }
            CONSIGNE_MOBILISER => Consigne::Mobiliser { zone: r.pos()?, modele: r.u16()? },
            CONSIGNE_INSTRUIRE => Consigne::Instruire { modele: r.u16()? },
            CONSIGNE_PRODUIRE => {
                let categorie = r.u8()?;
                if !crate::lieux::code_valide(categorie) {
                    return Err(Invalid);
                }
                Consigne::Produire { categorie, rang: Varint::lire(r)?, geste: GesteFile::lire(r)? }
            }
            CONSIGNE_FRET => Consigne::Fret(Liaison::lire(r)?),
            _ => return Err(Invalid),
        })
    }
}

/// Écrit une consigne ([`Codec::ecrire`]) : celle d'une formation dans un instantané du serveur.
pub fn ecrire_consigne(w: &mut Writer, consigne: &Consigne) {
    consigne.ecrire(w);
}

/// Lit une consigne ([`Codec::lire`], strict).
pub fn lire_consigne(r: &mut Reader) -> Result<Consigne> {
    Consigne::lire(r)
}

impl FormationVue {
    /// Écrit la formation, sans son numéro ([`Formations`] les écrit tous d'abord).
    fn ecrire_reste(&self, w: &mut Writer) {
        w.u8(self.echelon as u8 | u8::from(self.propre) << 4 | u8::from(self.dissoute) << 5);
        Peut::<U16>::ecrire(w, &self.modele);
        w.varint(self.parent.map_or(0, |p| u64::from(p) + 1));
        w.u8(self.ordinal);
        Peut::<U16>::ecrire(w, &self.regiment);
        PlagesNumeros::ecrire(w, &self.membres);
        w.u8(self.consigne);
        Peut::<Position>::ecrire(w, &self.but);
        w.varint(self.navire.map_or(0, |n| u64::from(n) + 1));
    }

    /// Lit la formation `numero` (strict : une dissoute n'a ni membres, ni consigne, ni but,
    /// ni navire ; jamais sa propre supérieure).
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<FormationVue> {
        let o = r.u8()?;
        if o & 0xC0 != 0 || o & 0x08 != 0 {
            return Err(Invalid);
        }
        let echelon = Echelon::depuis(o & 0x07).ok_or(Invalid)?;
        let (propre, dissoute) = (o & 0x10 != 0, o & 0x20 != 0);
        // Un numéro plus un, 0 pour aucun.
        let peut_numero = |r: &mut Reader<'_>| match r.varint()? {
            0 => Ok(None),
            n => u32::try_from(n - 1).map(Some).map_err(|_| Invalid),
        };
        let modele = Peut::<U16>::lire(r)?;
        let parent = peut_numero(r)?;
        let ordinal = r.u8()?;
        let regiment = Peut::<U16>::lire(r)?;
        let membres = PlagesNumeros::lire(r)?;
        let consigne = r.u8()?;
        let but = Peut::<Position>::lire(r)?;
        let navire = peut_numero(r)?;
        if parent == Some(numero)
            || consigne > CONSIGNE_DERNIERE
            || (dissoute
                && (!membres.is_empty() || consigne != CONSIGNE_TENIR || but.is_some() || propre || navire.is_some()))
        {
            return Err(Invalid);
        }
        Ok(FormationVue {
            numero,
            modele,
            echelon,
            parent,
            ordinal,
            regiment,
            membres,
            consigne,
            but,
            propre,
            dissoute,
            navire,
        })
    }
}

/// Formations d'un [`ServerMessage::Organigramme`], [`MAX_FORMATIONS_VUES`] au plus : leurs
/// numéros d'abord ([`Suite`]), puis chacune.
pub(super) struct Formations;

impl Format<Vec<FormationVue>> for Formations {
    fn ecrire(w: &mut Writer, v: &Vec<FormationVue>) {
        Suite::<MAX_FORMATIONS_VUES>::ecrire(w, &v.iter().map(|f| f.numero).collect());
        for f in v {
            f.ecrire_reste(w);
        }
    }
    fn lire(r: &mut Reader<'_>) -> Result<Vec<FormationVue>> {
        let numeros = Suite::<MAX_FORMATIONS_VUES>::lire(r)?;
        numeros.into_iter().map(|n| FormationVue::lire_reste(r, n)).collect()
    }
}
