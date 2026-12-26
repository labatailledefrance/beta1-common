//! Carte et vue contrôle (C-02) : positions, communes, itinéraires suivis, météo locale (A-11).

#[allow(unused_imports)]
use super::*;

/// Totaux de la partie, au bandeau (D-04), les mêmes pour tous les joueurs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Bilan {
    /// Zombies éliminés depuis le début (tirs, souffle, feu).
    pub elimines: u64,
    /// Corps de zombies brûlés dans un incinérateur.
    pub incineres: u64,
    /// Zombies encore en vie dans la partie.
    pub restants: u64,
    /// Réfugiés de l'outre-mer qui attendent de revenir en métropole, par territoire (A-14).
    pub refugies: [u32; TERRITOIRES],
}

/// État d'une commune dans la vue contrôle (C-02, A-19) : sa couleur s'en déduit
/// (rouge : zombies ; sinon jaune : cadavres ; sinon vert si la mairie est reprise).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EtatCommune {
    /// Code numérique de la commune ([`commune_code`](crate::tile::codes::commune_code)).
    pub code: u32,
    /// Zombies en vie sur sa surface.
    pub zombies: u32,
    /// Cadavres restants sur sa surface (au sol et en tas).
    pub corps: u32,
    /// Sa mairie est reprise.
    pub mairie: bool,
    /// Un incinérateur y est posé, en chantier ou bâti : on n'en pose pas un second (A-16).
    pub incinerateur: bool,
    /// Colons qui y sont logés (A-15).
    pub colons: u32,
    /// Malades parmi eux (A-17), soignés ou non.
    pub malades: u32,
    /// Ce qui les rend malades, corps et froid à part.
    pub hygiene: Hygiene,
    /// Ceux qui travaillent dans un lieu des environs.
    pub travaillent: u32,
}

/// Ce qui, dans une colonie, rend malade (A-17) : autant de causes, autant de remèdes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Hygiene {
    /// Pas d'eau courante : les eaux usées restent dans les rues, d'autant plus que les logements sont serrés. Une usine
    /// d'eau en service les évacue.
    pub eaux_usees: bool,
    /// Faute d'eau potable à la mairie, on y boit de l'eau non potable.
    pub eau_douteuse: bool,
    /// Des logements ont plus de colons que de places.
    pub entasses: bool,
}

impl Hygiene {
    /// Rien n'y rend malade.
    pub fn saine(self) -> bool {
        self == Hygiene::default()
    }

    /// Celle de deux endroits à la fois.
    pub fn avec(self, autre: Hygiene) -> Hygiene {
        Hygiene {
            eaux_usees: self.eaux_usees || autre.eaux_usees,
            eau_douteuse: self.eau_douteuse || autre.eau_douteuse,
            entasses: self.entasses || autre.entasses,
        }
    }

    fn bits(self) -> u8 {
        u8::from(self.eaux_usees) | u8::from(self.eau_douteuse) << 1 | u8::from(self.entasses) << 2
    }

    fn lire(bits: u8) -> Result<Hygiene> {
        let x = Hygiene { eaux_usees: bits & 1 != 0, eau_douteuse: bits & 2 != 0, entasses: bits & 4 != 0 };
        if x.bits() == bits { Ok(x) } else { Err(Invalid) }
    }
}

/// Où en est une poche de survivants (A-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EtatPoche {
    /// Retranchés sur leur stock : les zombies les ignorent.
    Tient = 0,
    /// Le stock est épuisé, personne n'est venu : ils sont sortis, à découvert.
    Sortie = 1,
    /// Une unité les a secourus : ce sont des colons comme les autres.
    Secourue = 2,
    /// Il n'y a plus personne.
    Perdue = 3,
}

impl EtatPoche {
    /// Tous, dans l'ordre de leur octet.
    pub const TOUS: [EtatPoche; 4] = [EtatPoche::Tient, EtatPoche::Sortie, EtatPoche::Secourue, EtatPoche::Perdue];
}

impl Codec for EtatPoche {
    fn ecrire(&self, w: &mut Writer) {
        w.u8(*self as u8);
    }
    fn lire(r: &mut Reader<'_>) -> Result<EtatPoche> {
        EtatPoche::TOUS.get(usize::from(r.u8()?)).copied().ok_or(Invalid)
    }
}

/// Une poche de survivants vue par le client, au rang de celle du scénario
/// ([`crate::catalogue::PocheInitiale`]), qui en donne le nom et la place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PocheVue {
    /// Où elle en est.
    pub etat: EtatPoche,
    /// Survivants encore en vie dans leur bâtiment.
    pub survivants: u16,
    /// Tick où son stock est, ou a été, épuisé.
    pub jusqu_au: u64,
}

codec_struct!(PocheVue { etat: Lui, survivants: U16, jusqu_au: U64 });

/// Lieux au plus dans un [`ServerMessage::Garnisons`] : environ 4 octets chacun.
pub const MAX_GARNISONS: usize = 4096;

/// Qui garde un lieu de la publication.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GarnisonVue {
    /// Catégorie du lieu ([`crate::lieux::Lieu::categorie`]).
    pub categorie: u8,
    /// Son rang dans sa catégorie ([`crate::lieux::Lieux::rang`]).
    pub rang: u32,
    /// Combien d'unités de son emprise comptent dans sa garnison, au moins une.
    pub nombre: u16,
}

codec_struct!(GarnisonVue { categorie: U8, rang: Varint, nombre: U16 }
    si crate::lieux::code_valide(categorie) && nombre > 0);

impl Cle for GarnisonVue {
    type Cle = (u8, u32);
    fn cle(&self) -> (u8, u32) {
        (self.categorie, self.rang)
    }
}

/// Une centrale en marche, dans [`ServerMessage::Energie`] ; en dessous, la part de son redémarrage déjà faite.
pub const EN_MARCHE: u8 = u8::MAX;

/// Un lieu tenu qui a besoin de courant, dans une région éteinte (G-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SecoursVue {
    /// Catégorie du lieu ([`crate::lieux::Lieu::categorie`]).
    pub categorie: u8,
    /// Son rang dans sa catégorie ([`crate::lieux::Lieux::rang`]).
    pub rang: u32,
    /// Ses groupes électrogènes tournent ; sinon il n'a pas de courant, et ne sert pas.
    pub groupes: bool,
}

codec_struct!(SecoursVue { categorie: U8, rang: Varint, groupes: Booleen }
    si crate::lieux::code_valide(categorie));

impl Cle for SecoursVue {
    type Cle = (u8, u32);
    fn cle(&self) -> (u8, u32) {
        (self.categorie, self.rang)
    }
}

/// Communes au plus dans un [`ServerMessage::Controle`] : environ 7 octets chacune.
pub const MAX_COMMUNES_CONTROLE: usize = 4096;

/// Unités, aéronefs, navires et trains au plus dans un [`ServerMessage::Positions`] : environ 6 octets
/// chacun, soit 100 ko toutes les 2 s au plus ; au-delà de quelques milliers
/// d'unités, n'envoyer que ce qui a bougé (H-05).
pub const MAX_POSITIONS: usize = 16_384;

/// Cases d'une [`PositionVue`] par côté de tile : 256 cases de 3,9 m.
pub const CASES_POSITION: usize = 256;

/// Ce qu'est une [`PositionVue`] : son `genre` est un indice dans la liste du catalogue
/// de cette sorte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sorte {
    /// Une unité (soldat ou véhicule terrestre).
    Unite = 0,
    /// Un aéronef.
    Aeronef = 1,
    /// Un navire.
    Navire = 2,
    /// Un train : là où est son milieu.
    Train = 3,
}

/// Une unité, un aéronef, un navire ou un train, où qu'il soit : de quoi le montrer sur la carte
/// et le globe (C-02), à la case de 3,9 m près.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionVue {
    /// Numéro (la même suite pour tous).
    pub numero: u32,
    /// Type : indice dans les unités, les aéronefs, les navires ou les trains du catalogue, selon `sorte`.
    pub genre: u16,
    /// Unité, aéronef, navire ou train.
    pub sorte: Sorte,
    /// Tile.
    pub tile: TileId,
    /// Case dans la tile, sur chaque axe (de -500 m à +500 m).
    pub case: [u8; 2],
}

impl PositionVue {
    /// Position `pos` ramenée à sa case.
    pub fn new(numero: u32, genre: u16, sorte: Sorte, pos: Pos) -> PositionVue {
        let p = pos.normalized();
        let n = CASES_POSITION as f32;
        let case = |x: f32| ((x + 500.0) / 1000.0 * n).floor().clamp(0.0, n - 1.0) as u8;
        PositionVue { numero, genre, sorte, tile: p.tile, case: [case(p.local[0]), case(p.local[1])] }
    }

    /// Centre de sa case.
    pub fn pos(&self) -> Pos {
        let cote = 1000.0 / CASES_POSITION as f32;
        let x = |c: u8| (f32::from(c) + 0.5) * cote - 500.0;
        Pos { tile: self.tile, local: [x(self.case[0]), x(self.case[1])] }
    }
}

/// Unités suivies au plus dans un [`ClientMessage::Suivre`].
pub const MAX_SUIVIES: usize = 32;

/// Points au plus d'un [`ItineraireVue`] : au-delà, le serveur simplifie davantage.
pub const MAX_POINTS_ITINERAIRE: usize = 2048;

/// Écart au plus entre deux points d'un itinéraire, sur chaque axe (dm) : 100 km.
pub const MAX_ECART_ITINERAIRE: i64 = 1_000_000;

/// Octets visés par message [`ServerMessage::Itineraires`] ; le reste part avec l'état suivant.
pub const BUDGET_ITINERAIRES: usize = 16_000;

/// Où en est l'itinéraire d'une unité suivie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EtatItineraire {
    /// Pas de but : elle tient sa position.
    Aucun = 0,
    /// But reçu, itinéraire en calcul.
    Calcul = 1,
    /// Itinéraire prêt : ses points.
    Pret = 2,
    /// Aucun chemin vers ce but : elle attend un autre ordre.
    Echec = 3,
}

/// Un point d'un itinéraire, au 1/10 m.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointItineraire {
    /// Point, sur la grille du décimètre ([`au_decimetre`]).
    pub pos: Pos,
    /// Vitesse sur le segment qui mène à ce point (depuis la position de l'unité pour le
    /// premier), en 1/4 m/s.
    pub vitesse: u8,
}

impl PointItineraire {
    /// Point `pos` ramené au décimètre, vitesse en m/s ramenée au 1/4 m/s (63,75 m/s au plus).
    pub fn new(pos: Pos, vitesse: f32) -> PointItineraire {
        let v = if vitesse.is_finite() { (vitesse * 4.0).round().clamp(0.0, 255.0) as u8 } else { 0 };
        PointItineraire { pos: au_decimetre(pos), vitesse: v }
    }
    /// Vitesse (m/s).
    pub fn vitesse_ms(&self) -> f32 {
        f32::from(self.vitesse) / 4.0
    }
}

/// Itinéraire d'une unité suivie ([`ClientMessage::Suivre`]) : ses pas restants, le
/// prochain en tête, le point d'arrivée en dernier.
#[derive(Debug, Clone, PartialEq)]
pub struct ItineraireVue {
    /// Numéro de l'unité.
    pub numero: u32,
    /// État.
    pub etat: EtatItineraire,
    /// Points, de 1 à [`MAX_POINTS_ITINERAIRE`] si [`EtatItineraire::Pret`], aucun sinon.
    pub points: Vec<PointItineraire>,
    /// Suite de son parcours ([`Consigne::Parcourir`]) : les points de passage après celui où
    /// mène l'itinéraire, moins de [`MAX_POINTS_PARCOURS`] ; en boucle, ils y ramènent.
    pub suite: Parcours,
}

/// Coordonnées au décimètre de `p` dans le quadrillage de sa zone.
pub(super) fn decimetres(p: Pos) -> [i64; 2] {
    let p = p.normalized();
    let q = |t: i32, l: f32| i64::from(t) * 10_000 + (l * 10.0).round() as i64;
    [q(p.tile.ix, p.local[0]), q(p.tile.iy, p.local[1])]
}

/// Position aux coordonnées au décimètre `d` ; `None` hors des tiles.
pub(super) fn depuis_decimetres(d: [i64; 2]) -> Option<Pos> {
    let axe = |x: i64| -> Option<(i32, f32)> {
        let t = (x.checked_add(5_000)?).div_euclid(10_000);
        Some((i32::try_from(t).ok()?, (x - t * 10_000) as f32 / 10.0))
    };
    let ((ix, x), (iy, y)) = (axe(d[0])?, axe(d[1])?);
    Some(Pos { tile: TileId { ix, iy }, local: [x, y] })
}

/// `p` ramenée sur la grille du décimètre (celle des [`PointItineraire`]).
pub fn au_decimetre(p: Pos) -> Pos {
    depuis_decimetres(decimetres(p)).unwrap_or(p)
}

/// Forte pluie (mm/h) : elle éteint le feu (A-06) et détrempe le sol.
pub const PLUIE_FORTE: f32 = 4.0;
/// Forte neige (mm/h d'eau) : environ un centimètre par heure au sol.
pub const NEIGE_FORTE: f32 = 1.0;

/// Visibilité par temps clair (m), la plus grande que donne [`MeteoLocale::visibilite`].
pub const VISIBILITE_CLAIRE: f32 = 30_000.0;

/// Étages de nuages (A-11) : bas, moyen, haut.
pub const ETAGES: usize = 3;

/// Hauteur (m) du vent de chaque étage de nuages : celles des niveaux de pression 850, 500 et 250 hPa.
pub const HAUTEURS_VENT: [f32; ETAGES] = [1500.0, 5500.0, 10_400.0];

/// Pas (m) de la base des nuages d'une [`MeteoLocale`].
pub const PAS_PLAFOND: f32 = 20.0;

/// [`MeteoLocale::plafond`] d'un ciel que rien ne ferme sous 3 000 m.
pub const SANS_PLAFOND: u8 = u8::MAX;

/// Météo en un point (A-11), quantifiée : [`MeteoLocale::TAILLE`] octets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeteoLocale {
    /// Vent à 10 m, vers l'est et vers le nord géographiques, en 1/2 m/s :
    /// le sens où va l'air (un vent d'ouest a une composante est positive).
    pub vent: [i8; 2],
    /// Rafales, en 1/2 m/s.
    pub rafales: u8,
    /// Température à 2 m (°C).
    pub temperature: i8,
    /// Humidité relative à 2 m (%), de 0 à 100.
    pub humidite: u8,
    /// Nébulosité totale (%), de 0 à 100.
    pub nuages: u8,
    /// Pluie, en 1/10 mm/h.
    pub pluie: u8,
    /// Neige, en 1/10 mm/h d'eau.
    pub neige: u8,
    /// Nébulosité de chaque étage, bas, moyen et haut (%), de 0 à 100.
    pub etages: [u8; ETAGES],
    /// Plafond : base au-dessus du sol des nuages qui couvrent plus de la moitié du ciel, en pas de [`PAS_PLAFOND`] ;
    /// [`SANS_PLAFOND`] : aucun sous 3 000 m.
    pub plafond: u8,
    /// Vent à la hauteur de chaque étage ([`HAUTEURS_VENT`]), vers l'est et vers le nord, en m/s.
    pub vents: [[i8; 2]; ETAGES],
    /// Hauteur significative des vagues, en 1/10 m ; 0 à terre et dans les eaux abritées.
    pub vagues: u8,
}

impl MeteoLocale {
    /// Météo calme, sans données (partie sans météo réelle, A-11) : ciel peu nuageux, vent faible.
    pub const CALME: MeteoLocale = MeteoLocale {
        vent: [2, 1],
        rafales: 4,
        temperature: 14,
        humidite: 70,
        nuages: 20,
        pluie: 0,
        neige: 0,
        etages: [20, 0, 0],
        plafond: SANS_PLAFOND,
        vents: [[2, 1], [6, 2], [12, 3]],
        vagues: 0,
    };

    /// Octets d'une météo encodée.
    pub const TAILLE: usize = 19;

    /// Vent (m/s), vers l'est et vers le nord.
    pub fn vent_ms(&self) -> [f32; 2] {
        [f32::from(self.vent[0]) / 2.0, f32::from(self.vent[1]) / 2.0]
    }
    /// Rafales (m/s).
    pub fn rafales_ms(&self) -> f32 {
        f32::from(self.rafales) / 2.0
    }
    /// Pluie (mm/h).
    pub fn pluie_mmh(&self) -> f32 {
        f32::from(self.pluie) / 10.0
    }
    /// Neige (mm/h d'eau).
    pub fn neige_mmh(&self) -> f32 {
        f32::from(self.neige) / 10.0
    }
    /// Plafond (m au-dessus du sol), s'il y en a un sous 3 000 m.
    pub fn plafond_m(&self) -> Option<f32> {
        (self.plafond != SANS_PLAFOND).then(|| f32::from(self.plafond) * PAS_PLAFOND)
    }
    /// Les nuages cachent-ils le sol à un aéronef qui a besoin d'un plafond d'au moins `voulu` m pour y voir ?
    pub fn sol_cache(&self, voulu: f32) -> bool {
        self.plafond_m().is_some_and(|p| p < voulu)
    }
    /// Hauteur significative des vagues (m).
    pub fn vagues_m(&self) -> f32 {
        f32::from(self.vagues) / 10.0
    }
    /// La mer est-elle trop forte pour un navire que des vagues de `limite` m arrêtent ? 0 : rien ne l'arrête.
    pub fn mer_forte(&self, limite: f32) -> bool {
        limite > 0.0 && self.vagues_m() > limite
    }
    /// Vent (m/s) à `hauteur` m au-dessus du sol, vers l'est et vers le nord : entre celui du sol et celui des étages.
    pub fn vent_a(&self, hauteur: f32) -> [f32; 2] {
        let mut bas = (10.0, self.vent_ms());
        for (h, v) in HAUTEURS_VENT.into_iter().zip(self.vents) {
            let ici = v.map(f32::from);
            if hauteur < h {
                let f = ((hauteur - bas.0) / (h - bas.0)).max(0.0);
                return [0, 1].map(|k| bas.1[k] + (ici[k] - bas.1[k]) * f);
            }
            bas = (h, ici);
        }
        bas.1
    }
    /// Sol détrempé, de 0 (sec) à 1 (forte pluie) : ce qui ralentit les roues hors route.
    pub fn boue(&self) -> f32 {
        (self.pluie_mmh() / PLUIE_FORTE).min(1.0)
    }
    /// Chaussée glissante, de 0 à 1 (forte neige, ou verglas : de la pluie sur un sol gelé).
    pub fn glissance(&self) -> f32 {
        if self.pluie > 0 && self.temperature <= 0 { 1.0 } else { (self.neige_mmh() / NEIGE_FORTE).min(1.0) }
    }
    /// Visibilité estimée (m), de 200 m à 30 km : brume et brouillard par
    /// l'humidité, puis pluie et neige. Le modèle ne la donne pas : le serveur
    /// (vue des humains et des zombies) et le client (brouillard) l'estiment de
    /// la même façon.
    pub fn visibilite(&self) -> f32 {
        let h = f32::from(self.humidite.min(100));
        // Brume à partir de 90 %, brouillard vers 100 % (200 m).
        let claire = VISIBILITE_CLAIRE;
        let brume = if h < 90.0 { claire } else { claire * (200.0 / claire).powf((h - 90.0) / 10.0) };
        let pluie = claire / (1.0 + 0.5 * self.pluie_mmh());
        let neige = claire / (1.0 + 4.0 * self.neige_mmh());
        brume.min(pluie).min(neige).clamp(200.0, claire)
    }
}

/// Échéances d'une [`PrevisionVue`], au plus : quatre jours, heure par heure (la portée d'ARPEGE).
pub const MAX_ECHEANCES: usize = 96;

/// Prévision officielle en un point (A-11), telle que le joueur la lit : la météo de chaque échéance
/// à venir. Elle peut se tromper, comme en vrai : le run suivant la remplace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrevisionVue {
    /// Heure du run du modèle (ms UTC).
    pub run: i64,
    /// Heure de la première échéance (ms UTC).
    pub debut: i64,
    /// Pas entre deux échéances (ms).
    pub pas: u32,
    /// Météo de chaque échéance, [`MAX_ECHEANCES`] au plus ; vide : aucune prévision ici (pas de
    /// fichier, trop vieux, ou hors des grilles).
    pub echeances: Vec<MeteoLocale>,
}

impl PrevisionVue {
    /// Aucune prévision.
    pub const AUCUNE: PrevisionVue = PrevisionVue { run: 0, debut: 0, pas: 1, echeances: Vec::new() };

    /// Heure de l'échéance `k` (ms UTC).
    pub fn heure(&self, k: usize) -> i64 {
        self.debut.saturating_add((k as i64).saturating_mul(i64::from(self.pas)))
    }
}

codec_struct!(PrevisionVue { run: I64, debut: I64, pas: U32, echeances: Liste<Lui, MAX_ECHEANCES> } si pas > 0);

/// Météo locale : [`MeteoLocale::TAILLE`] octets ; humidité et nébulosités au-delà de 100 % refusées.
impl Codec for MeteoLocale {
    fn ecrire(&self, w: &mut Writer) {
        let m = self;
        w.bytes(&[
            m.vent[0] as u8,
            m.vent[1] as u8,
            m.rafales,
            m.temperature as u8,
            m.humidite,
            m.nuages,
            m.pluie,
            m.neige,
        ]);
        w.bytes(&m.etages);
        w.u8(m.plafond);
        w.bytes(&m.vents.as_flattened().iter().map(|&v| v as u8).collect::<Vec<_>>());
        w.u8(m.vagues);
    }
    fn lire(r: &mut Reader<'_>) -> Result<MeteoLocale> {
        let [v0, v1, rafales, temperature, humidite, nuages, pluie, neige] = r.bytes::<8>()?;
        let (etages, plafond) = (r.bytes::<ETAGES>()?, r.u8()?);
        if humidite > 100 || nuages > 100 || etages.iter().any(|&x| x > 100) {
            return Err(Invalid);
        }
        let mut vents = [[0; 2]; ETAGES];
        for v in vents.as_flattened_mut() {
            *v = r.u8()? as i8;
        }
        Ok(MeteoLocale {
            vent: [v0 as i8, v1 as i8],
            rafales,
            temperature: temperature as i8,
            humidite,
            nuages,
            pluie,
            neige,
            etages,
            plafond,
            vents,
            vagues: r.u8()?,
        })
    }
}

codec_struct!(Bilan { elimines: Varint, incineres: Varint, restants: Varint, refugies: Tableau<Varint> });

impl Numerote for EtatCommune {
    fn numero(&self) -> u32 {
        self.code
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        w.varint(u64::from(self.zombies));
        w.varint(u64::from(self.corps));
        // Peu de communes ont des colons : un drapeau, puis leur nombre, leurs malades, leur hygiène et ceux
        // qui travaillent s'il y en a.
        let colons = if self.colons > 0 { 4 } else { 0 };
        w.u8(u8::from(self.mairie) | if self.incinerateur { 2 } else { 0 } | colons);
        if self.colons > 0 {
            w.varint(u64::from(self.colons));
            w.varint(u64::from(self.malades));
            w.u8(self.hygiene.bits());
            w.varint(u64::from(self.travaillent));
        }
    }
    fn lire_reste(r: &mut Reader<'_>, code: u32) -> Result<EtatCommune> {
        let (zombies, corps, drapeaux) = (Varint::lire(r)?, Varint::lire(r)?, r.u8()?);
        let (colons, malades, hygiene, travaillent) = if drapeaux & 4 != 0 {
            (Varint::lire(r)?, Varint::lire(r)?, Hygiene::lire(r.u8()?)?, Varint::lire(r)?)
        } else {
            (0, 0, Hygiene::default(), 0)
        };
        if drapeaux & !7 != 0 || (drapeaux & 4 != 0 && colons == 0) || malades.max(travaillent) > colons {
            return Err(Invalid);
        }
        let (mairie, incinerateur) = (drapeaux & 1 != 0, drapeaux & 2 != 0);
        Ok(EtatCommune { code, zombies, corps, mairie, incinerateur, colons, malades, hygiene, travaillent })
    }
}

/// Positions d'un [`ServerMessage::Positions`], [`MAX_POSITIONS`] au plus, par tile (tiles
/// strictement croissantes) : la tile, le nombre de ses positions moins un, puis pour chacune
/// l'écart de numéro, le genre et la sorte, la case.
pub(super) struct Positions;

impl Format<Vec<PositionVue>> for Positions {
    fn ecrire(w: &mut Writer, positions: &Vec<PositionVue>) {
        let groupes: Vec<&[PositionVue]> = positions.chunk_by(|a, b| a.tile == b.tile).collect();
        w.varint(groupes.len() as u64);
        for g in groupes {
            w.tile(g[0].tile);
            w.varint(g.len() as u64 - 1);
            let mut suivant = 0u64;
            for p in g {
                w.varint(u64::from(p.numero).saturating_sub(suivant));
                suivant = u64::from(p.numero) + 1;
                w.varint(u64::from(p.genre) << 2 | p.sorte as u64);
                w.u8(p.case[0]);
                w.u8(p.case[1]);
            }
        }
    }
    fn lire(r: &mut Reader<'_>) -> Result<Vec<PositionVue>> {
        let groupes = r.count()?;
        if groupes > MAX_POSITIONS {
            return Err(Invalid);
        }
        let mut positions: Vec<PositionVue> = Vec::new();
        let mut prec: Option<TileId> = None;
        for _ in 0..groupes {
            let tile = r.tile()?;
            if prec.is_some_and(|t| t >= tile) {
                return Err(Invalid);
            }
            prec = Some(tile);
            let n = usize::try_from(r.varint()?).map_err(|_| Invalid)?.checked_add(1).ok_or(Invalid)?;
            if positions.len().saturating_add(n) > MAX_POSITIONS {
                return Err(Invalid);
            }
            let mut suivant = 0u64;
            for _ in 0..n {
                let numero = u32::try_from(suivant.checked_add(r.varint()?).ok_or(Invalid)?).map_err(|_| Invalid)?;
                suivant = u64::from(numero) + 1;
                let g = r.varint()?;
                let genre = u16::try_from(g >> 2).map_err(|_| Invalid)?;
                let sorte = match g & 3 {
                    0 => Sorte::Unite,
                    1 => Sorte::Aeronef,
                    2 => Sorte::Navire,
                    3 => Sorte::Train,
                    _ => return Err(Invalid),
                };
                let case = [r.u8()?, r.u8()?];
                positions.push(PositionVue { numero, genre, sorte, tile, case });
            }
        }
        Ok(positions)
    }
}

impl Numerote for ItineraireVue {
    fn numero(&self) -> u32 {
        self.numero
    }
    /// Les points d'un itinéraire prêt seulement : le premier en décimètres de sa zone, les
    /// suivants en écart au précédent ; puis la suite du parcours.
    fn ecrire_reste(&self, w: &mut Writer) {
        w.u8(self.etat as u8);
        if self.etat == EtatItineraire::Pret {
            w.varint(self.points.len() as u64);
            let mut prec: Option<[i64; 2]> = None;
            for p in &self.points {
                let d = decimetres(p.pos);
                let o = prec.unwrap_or([0, 0]);
                w.svarint(d[0] - o[0]);
                w.svarint(d[1] - o[1]);
                w.u8(p.vitesse);
                prec = Some(d);
            }
        }
        self.suite.ecrire(w);
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<ItineraireVue> {
        let etat = match r.u8()? {
            0 => EtatItineraire::Aucun,
            1 => EtatItineraire::Calcul,
            2 => EtatItineraire::Pret,
            3 => EtatItineraire::Echec,
            _ => return Err(Invalid),
        };
        let mut points = Vec::new();
        if etat == EtatItineraire::Pret {
            // Un point tient au moins en trois octets.
            let k = r.count()?;
            if k == 0 || k > MAX_POINTS_ITINERAIRE {
                return Err(Invalid);
            }
            points.reserve(k / 3);
            let mut prec: Option<[i64; 2]> = None;
            for _ in 0..k {
                let e = [r.svarint()?, r.svarint()?];
                let d = match prec {
                    None => e,
                    Some(o) => {
                        if e.iter().any(|x| x.unsigned_abs() > MAX_ECART_ITINERAIRE.unsigned_abs()) {
                            return Err(Invalid);
                        }
                        [o[0] + e[0], o[1] + e[1]]
                    }
                };
                let pos = depuis_decimetres(d).ok_or(Invalid)?;
                points.push(PointItineraire { pos, vitesse: r.u8()? });
                prec = Some(d);
            }
        }
        let suite = Parcours::lire(r, 0..=MAX_POINTS_PARCOURS - 1)?;
        Ok(ItineraireVue { numero, etat, points, suite })
    }
}
