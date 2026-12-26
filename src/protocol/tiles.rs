//! État des tiles proches de la vue : actives, feu, corps, constructions, dégâts des bâtiments.

#[allow(unused_imports)]
use super::*;

/// Côté (tiles) du carré d'un [`ActivesVues`].
pub const COTE_ACTIVES: i32 = 32;

/// Tiles actives autour d'une vue (A-01), dans un carré de [`COTE_ACTIVES`] tiles de côté : les seules
/// dont on voit les zombies. Les autres sont sous le brouillard de guerre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActivesVues {
    /// Tile du coin sud-ouest.
    pub coin: TileId,
    /// Un bit par tile, d'ouest en est puis du sud au nord, à partir du poids faible.
    pub masque: [u8; (COTE_ACTIVES * COTE_ACTIVES / 8) as usize],
}

impl ActivesVues {
    /// Le carré centré sur `centre` ; `active` dit si une tile l'est.
    pub fn autour(centre: TileId, active: impl Fn(TileId) -> bool) -> ActivesVues {
        let coin = |v: i32| v.wrapping_sub(COTE_ACTIVES / 2);
        let coin = TileId { ix: coin(centre.ix), iy: coin(centre.iy) };
        let mut masque = [0; (COTE_ACTIVES * COTE_ACTIVES / 8) as usize];
        for k in 0..COTE_ACTIVES * COTE_ACTIVES {
            let (x, y) = (k % COTE_ACTIVES, k / COTE_ACTIVES);
            if active(TileId { ix: coin.ix.wrapping_add(x), iy: coin.iy.wrapping_add(y) }) {
                masque[(k / 8) as usize] |= 1 << (k % 8);
            }
        }
        ActivesVues { coin, masque }
    }

    /// `t` est active ; faux hors du carré.
    pub fn active(&self, t: TileId) -> bool {
        let (x, y) = (t.ix.wrapping_sub(self.coin.ix), t.iy.wrapping_sub(self.coin.iy));
        let k = y.wrapping_mul(COTE_ACTIVES).wrapping_add(x);
        [x, y].iter().all(|v| (0..COTE_ACTIVES).contains(v)) && self.masque[(k / 8) as usize] >> (k % 8) & 1 != 0
    }
}

codec_struct!(ActivesVues { coin: Tuile, masque: Fixes });

/// État d'un bâtiment après le souffle (B-02, G-05) : intact.
pub const BATIMENT_INTACT: u8 = 0;

/// Vitres soufflées.
pub const BATIMENT_VITRES: u8 = 1;

/// Toit arraché, façade éventrée.
pub const BATIMENT_EVENTRE: u8 = 2;

/// Effondré : des gravats.
pub const BATIMENT_EFFONDRE: u8 = 3;

/// Bâtiments au plus d'une tile dans un [`DegatsTile`].
pub const MAX_BATIMENTS_TILE: usize = 65_536;

/// Portée des dégâts envoyés autour de la vue du client (m) : les bâtiments se voient de loin.
pub const RAYON_DEGATS: f32 = 12_000.0;

/// Tiles au plus dans un [`ServerMessage::Degats`].
pub const MAX_TILES_DEGATS: usize = 128;

/// Octets visés par message [`ServerMessage::Degats`].
pub const BUDGET_DEGATS: usize = 32_000;

/// Feu d'un bâtiment : intact.
pub const BATIMENT_SANS_FEU: u8 = 0;

/// En feu.
pub const BATIMENT_EN_FEU: u8 = 1;

/// Brûlé.
pub const BATIMENT_BRULE: u8 = 2;

/// Dégâts et feu des bâtiments d'une tile (P-27) : l'état de chacun (0 à 3) et son feu (0 à 2),
/// dans l'ordre de la section des bâtiments de la tile, que le serveur et le client lisent de
/// la même façon ; ce que le génie y a dégagé, et les souffles qui y ont abattu des arbres.
#[derive(Debug, Clone, PartialEq)]
pub struct DegatsTile {
    /// Tile.
    pub tile: TileId,
    /// État de chaque bâtiment ([`BATIMENT_INTACT`] à [`BATIMENT_EFFONDRE`]).
    pub etats: Vec<u8>,
    /// Feu de chaque bâtiment ([`BATIMENT_SANS_FEU`] à [`BATIMENT_BRULE`]), même longueur.
    pub feux: Vec<u8>,
    /// Cases dégagées des gravats d'un bâtiment effondré ([`crate::gravats`]) ou d'un arbre abattu, de la
    /// tile ou d'une voisine.
    pub deblayees: Plages,
    /// Souffles qui ont abattu des arbres de la tile, dans l'ordre, [`MAX_SOUFFLES_TILE`] au plus.
    pub souffles: Vec<SouffleArbres>,
}

/// Souffles au plus dans un [`DegatsTile`].
pub const MAX_SOUFFLES_TILE: usize = 1024;

/// Un souffle qui a abattu des arbres (G-05) : une ligne de la recette dont le serveur et le client
/// tirent les mêmes arbres couchés ([`crate::arbres::coucher`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SouffleArbres {
    /// Point d'impact ou point zéro, tel que le protocole l'écrit : au 1/64 m.
    pub pied: Pos,
    /// Rendement ([`crate::nucleaire::Explosion::kt`]).
    pub kt: f32,
    /// Hauteur de l'explosion (m).
    pub hauteur: f32,
}

impl SouffleArbres {
    /// Taille encodée (octets).
    const TAILLE: usize = 20;

    /// Souffle d'une explosion de loi `loi` au-dessus de `pied`.
    pub fn new(pied: Pos, loi: &crate::nucleaire::Explosion) -> SouffleArbres {
        let p = pied.normalized();
        let local = p.local.map(|v| (v * 64.0).round().clamp(-32_000.0, 31_999.0) / 64.0);
        SouffleArbres { pied: Pos { tile: p.tile, local }, kt: loi.kt, hauteur: loi.hauteur }
    }
}

impl DegatsTile {
    /// Taille encodée (octets) : tile, nombre, 2 bits par bâtiment et par champ, cases dégagées, souffles.
    pub fn taille(&self) -> usize {
        let batiments = varint_len(self.etats.len() as u64) + 2 * self.etats.len().div_ceil(4);
        let souffles = varint_len(self.souffles.len() as u64) + SouffleArbres::TAILLE * self.souffles.len();
        8 + batiments + self.deblayees.taille() + souffles
    }
}

/// Écrit des valeurs de 2 bits, quatre par octet.
pub(super) fn ecrire_2bits(w: &mut Writer, v: &[u8]) {
    for q in v.chunks(4) {
        w.u8(q.iter().enumerate().fold(0u8, |o, (k, e)| o | ((e & 3) << (2 * k))));
    }
}

/// Lit `k` valeurs de 2 bits ; strict : les bits au-delà de la dernière sont nuls.
pub(super) fn lire_2bits(r: &mut Reader, k: usize) -> Result<Vec<u8>> {
    let mut v = Vec::with_capacity(k);
    for o in 0..k.div_ceil(4) {
        let b = r.u8()?;
        let dans = (k - 4 * o).min(4);
        if dans < 4 && b >> (2 * dans) != 0 {
            return Err(Invalid);
        }
        v.extend((0..dans).map(|j| (b >> (2 * j)) & 3));
    }
    Ok(v)
}

/// État du feu d'une tile (A-06) : ce qui brûle et ce qui a brûlé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeuTile {
    /// Tile.
    pub tile: TileId,
    /// Cases en feu.
    pub en_feu: Plages,
    /// Cases brûlées (le feu y est passé, éteint).
    pub brulees: Plages,
    /// Cases mouillées à l'eau : elles ne prennent pas feu tant qu'elles le sont.
    pub mouillees: Plages,
    /// Cases couvertes de retardant : de même, bien plus longtemps.
    pub retardant: Plages,
    /// Ce qui brûle sans être de la végétation ni un bâtiment : constructions et dépôts, cases strictement croissantes.
    pub objets: Vec<ObjetEnFeu>,
}

/// Une construction ou un dépôt en feu (A-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjetEnFeu {
    /// Case de son centre.
    pub case: u32,
    /// Rayon de ses flammes (m).
    pub rayon: u8,
}

/// Objets en feu envoyés par tile, au plus.
pub const MAX_OBJETS_EN_FEU: usize = 1_000;

impl Numerote for ObjetEnFeu {
    fn numero(&self) -> u32 {
        self.case
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        w.u8(self.rayon);
    }
    fn lire_reste(r: &mut Reader<'_>, case: u32) -> Result<ObjetEnFeu> {
        if case < CASES_TILE { Ok(ObjetEnFeu { case, rayon: r.u8()? }) } else { Err(Invalid) }
    }
}

impl FeuTile {
    /// Taille encodée (octets), au plus.
    pub fn taille(&self) -> usize {
        let cases = [&self.en_feu, &self.brulees, &self.mouillees, &self.retardant];
        // Un objet : trois octets d'écart, un de rayon ; leur nombre, deux.
        8 + cases.into_iter().map(Plages::taille).sum::<usize>() + 2 + 4 * self.objets.len()
    }
}

/// Corps d'une tile (A-16) : nombre de corps des cases de 10 m qui en ont.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpsTile {
    /// Tile.
    pub tile: TileId,
    /// (case, nombre) : cases strictement croissantes (indice `j * 100 + i`), nombres d'au
    /// moins 1 ; une liste vide : la tile n'a plus de corps.
    pub cases: Vec<(u16, u16)>,
}

impl CorpsTile {
    /// Taille encodée (octets).
    pub fn taille(&self) -> usize {
        let mut n = 8 + varint_len(self.cases.len() as u64);
        let mut suivant = 0u64;
        for &(k, c) in &self.cases {
            n += varint_len(u64::from(k).saturating_sub(suivant)) + varint_len(u64::from(c).saturating_sub(1));
            suivant = u64::from(k) + 1;
        }
        n
    }
}

/// Tiles au plus dans un [`ServerMessage::Constructions`].
pub const MAX_TILES_CONSTRUCTIONS: usize = 64;

/// Octets visés par message [`ServerMessage::Constructions`] (24 ko au plus deux fois par seconde,
/// seulement quand des constructions changent près de la vue).
pub const BUDGET_CONSTRUCTIONS: usize = 24_000;

/// Rayon autour de la vue où le client reçoit les constructions (m).
pub const RAYON_CONSTRUCTIONS: f32 = 5000.0;

/// Avancement d'une construction bâtie.
pub const BATIE: u8 = 255;

/// Drapeau d'un chantier : il attend des matériaux qu'aucun dépôt à portée n'a.
pub const C_MATERIAUX: u8 = 1;

/// Drapeau d'un chantier : il attend des bâtisseurs (moins que le minimum sur place).
pub const C_BATISSEURS: u8 = 2;

/// Drapeau d'un chantier : son emprise est occupée (zombies, unités, corps), le travail attend.
pub const C_OCCUPEE: u8 = 4;

/// Drapeau d'un chantier : bloqué, il n'avance plus depuis [`ATTENTE_BLOQUE`] avec des bâtisseurs
/// à pied d'œuvre ; une alerte [`GenreAlerte::ChantierBloque`] le signale (D-04).
pub const C_BLOQUE: u8 = 8;

/// Drapeau d'une construction, bâtie ou non : à démonter ([`Consigne::Demonter`]) ; son
/// avancement baisse, puis elle disparaît.
pub const C_DEMONTAGE: u8 = 16;

/// Drapeau d'une installation électrique bâtie ([`Electrique`](crate::catalogue::Electrique)) : elle sert. Le groupe
/// tourne, l'éclairage est allumé, le point d'eau produit.
pub const C_EN_SERVICE: u8 = 32;

/// Drapeau d'une installation électrique bâtie : elle n'a pas de courant, ni de sa région, ni d'un groupe à portée qui ait
/// du carburant.
pub const C_SANS_COURANT: u8 = 64;

/// Drapeau d'une installation électrique bâtie : ce qu'elle consomme lui manque, le carburant d'un groupe ou l'eau à
/// traiter.
pub const C_A_SEC: u8 = 128;

/// Drapeaux d'une installation électrique bâtie : un seul à la fois ; aucun, elle n'a rien à faire.
pub const C_INSTALLATION: u8 = C_EN_SERVICE | C_SANS_COURANT | C_A_SEC;

/// Barre de vie d'une construction intacte.
pub const INTACTE: u8 = 255;

/// Ticks sans avancer, des bâtisseurs à pied d'œuvre, après lesquels un chantier est bloqué : 2 min.
pub const ATTENTE_BLOQUE: u32 = 120 * TICKS_PER_SECOND;

/// Éléments au plus d'une pose ([`Consigne::Construire`]) : une ligne, ou une part d'un plan.
pub const MAX_ELEMENTS_POSE: usize = 128;

/// Matériaux manquants au plus d'une tile dans un [`ServerMessage::Constructions`].
pub const MAX_MANQUES_TILE: usize = 1024;

/// Une construction vue par le client, bâtie ou en chantier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConstructionVue {
    /// Numéro (celui de [`Consigne::Batir`] ne sert pas : on bâtit une zone).
    pub numero: u32,
    /// Type (indice dans les constructions du catalogue).
    pub genre: u16,
    /// Centre de l'emprise au sol, dans le repère de sa tile (m, au 1/64 m, dans [-500, 500[,
    /// comme une [`Pos`]).
    pub local: [f32; 2],
    /// Cap de son axe (longueur), en 1/256 de tour depuis l'est.
    pub cap: u8,
    /// Niveau : 0 au sol, 1 posé sur un élément du même type, etc.
    pub niveau: u8,
    /// Avancement du travail, en 1/255 ; [`BATIE`] : bâtie.
    pub avancement: u8,
    /// Drapeaux `C_*` d'un chantier ; bâtie, ceux de sa réparation si elle est endommagée, ou de
    /// son démontage, et ceux d'une installation électrique ([`C_INSTALLATION`]).
    pub drapeaux: u8,
    /// Barre de vie, en 1/255, jamais 0 ; [`INTACTE`] : intacte (un chantier l'est toujours).
    pub vie: u8,
}

impl ConstructionVue {
    /// On y travaille, ou elle attend qu'on y travaille : chantier, réparation, démontage.
    pub fn ouverte(&self) -> bool {
        self.avancement < BATIE || self.vie < INTACTE || self.drapeaux & C_DEMONTAGE != 0
    }
}

/// Ce qui manque encore à un chantier : une ressource, une quantité dans son unité de compte.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ManqueChantier {
    /// Numéro du chantier.
    pub numero: u32,
    /// Ressource (indice dans les ressources du catalogue).
    pub ressource: u16,
    /// Quantité qui manque, plus de zéro.
    pub quantite: f32,
}

/// Constructions d'une tile, numéros strictement croissants ; une liste vide : il n'y en a plus.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstructionsTile {
    /// Tile.
    pub tile: TileId,
    /// Constructions.
    pub liste: Vec<ConstructionVue>,
    /// Matériaux qui manquent aux chantiers et aux réparations de la liste, (numéro, ressource)
    /// strictement croissants.
    pub manques: Vec<ManqueChantier>,
}

impl ConstructionsTile {
    /// Taille encodée (octets), au plus.
    pub fn taille(&self) -> usize {
        8 + 6 + self.liste.len() * 16 + self.manques.len() * 11
    }
}

codec_struct!(SouffleArbres { pied: Position, kt: F32, hauteur: F32 } si kt > 0.0 && hauteur >= 0.0);

/// Souffles d'un [`DegatsTile`].
type Souffles = Liste<Lui, MAX_SOUFFLES_TILE>;

impl Codec for DegatsTile {
    fn ecrire(&self, w: &mut Writer) {
        w.tile(self.tile);
        w.varint(self.etats.len() as u64);
        ecrire_2bits(w, &self.etats);
        // Même longueur : le feu complété d'intacts, ou coupé.
        let mut f = self.feux.clone();
        f.resize(self.etats.len(), 0);
        ecrire_2bits(w, &f);
        PlagesCases::ecrire(w, &self.deblayees);
        Souffles::ecrire(w, &self.souffles);
    }
    fn lire(r: &mut Reader<'_>) -> Result<DegatsTile> {
        let tile = r.tile()?;
        // Quatre bâtiments par octet : pas `count`, qui en veut un par octet restant.
        let k = usize::try_from(r.varint()?).map_err(|_| Invalid)?;
        if k > MAX_BATIMENTS_TILE || 2 * k.div_ceil(4) > r.remaining() {
            return Err(Invalid);
        }
        let etats = lire_2bits(r, k)?;
        let feux = lire_2bits(r, k)?;
        // Strict : un feu vaut au plus « brûlé ».
        if feux.iter().any(|&f| f > BATIMENT_BRULE) {
            return Err(Invalid);
        }
        let deblayees = PlagesCases::lire(r)?;
        Ok(DegatsTile { tile, etats, feux, deblayees, souffles: Souffles::lire(r)? })
    }
}

codec_struct!(FeuTile {
    tile: Tuile,
    en_feu: PlagesCases,
    brulees: PlagesCases,
    mouillees: PlagesCases,
    retardant: PlagesCases,
    objets: Numerotes<MAX_OBJETS_EN_FEU>
});

impl Codec for CorpsTile {
    fn ecrire(&self, w: &mut Writer) {
        w.tile(self.tile);
        w.varint(self.cases.len() as u64);
        let mut suivant = 0u64;
        for &(k, c) in &self.cases {
            w.varint(u64::from(k).saturating_sub(suivant));
            suivant = u64::from(k) + 1;
            w.varint(u64::from(c).saturating_sub(1));
        }
    }
    fn lire(r: &mut Reader<'_>) -> Result<CorpsTile> {
        let tile = r.tile()?;
        // Une case tient au moins en deux octets.
        let k = r.count()?;
        if k > CASES_CORPS * CASES_CORPS {
            return Err(Invalid);
        }
        let mut suivant = 0u64;
        let cases = lire_n(r, k, |r| {
            let case = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
            if case >= (CASES_CORPS * CASES_CORPS) as u64 {
                return Err(Invalid);
            }
            suivant = case + 1;
            let nombre = r.varint()?.checked_add(1).and_then(|c| u16::try_from(c).ok()).ok_or(Invalid)?;
            Ok((case as u16, nombre))
        })?;
        Ok(CorpsTile { tile, cases })
    }
}

impl Numerote for ConstructionVue {
    fn numero(&self) -> u32 {
        self.numero
    }
    fn ecrire_reste(&self, w: &mut Writer) {
        w.u16(self.genre);
        for v in self.local {
            w.i16((v * 64.0).round().clamp(-32_000.0, 31_999.0) as i16);
        }
        w.bytes(&[self.cap, self.niveau, self.avancement, self.drapeaux, self.vie]);
    }
    fn lire_reste(r: &mut Reader<'_>, numero: u32) -> Result<ConstructionVue> {
        let genre = r.u16()?;
        let mut local = [0.0; 2];
        for l in &mut local {
            let v = r.i16()?;
            if !(-32_000..=31_999).contains(&v) {
                return Err(Invalid);
            }
            *l = f32::from(v) / 64.0;
        }
        let [cap, niveau, avancement, drapeaux, vie] = r.bytes::<5>()?;
        let c = ConstructionVue { numero, genre, local, cap, niveau, avancement, drapeaux, vie };
        let valide = niveau < crate::catalogue::MAX_NIVEAUX
            && vie > 0
            && (avancement == BATIE || vie == INTACTE)
            && (drapeaux & C_INSTALLATION).count_ones() <= u32::from(avancement == BATIE)
            && (c.ouverte() || drapeaux & !C_INSTALLATION == 0);
        if !valide {
            return Err(Invalid);
        }
        Ok(c)
    }
}

impl Codec for ConstructionsTile {
    fn ecrire(&self, w: &mut Writer) {
        w.tile(self.tile);
        Numerotes::<{ usize::MAX }>::ecrire(w, &self.liste);
        // Un chantier peut manquer de plusieurs ressources : écart au numéro précédent, pas au suivant.
        w.varint(self.manques.len() as u64);
        let mut suivant = 0u64;
        for m in &self.manques {
            w.varint(u64::from(m.numero).saturating_sub(suivant));
            suivant = u64::from(m.numero);
            w.u16(m.ressource);
            w.f32(m.quantite);
        }
    }
    fn lire(r: &mut Reader<'_>) -> Result<ConstructionsTile> {
        let tile = r.tile()?;
        let liste: Vec<ConstructionVue> = Numerotes::<{ usize::MAX }>::lire(r)?;
        // Un manque désigne un chantier ou une réparation de la liste ; (numéro, ressource) croissants.
        let k = r.count()?;
        if k > MAX_MANQUES_TILE {
            return Err(Invalid);
        }
        let mut manques: Vec<ManqueChantier> = Vec::with_capacity(k.min(256));
        let mut suivant = 0u64;
        for _ in 0..k {
            let numero = u32::try_from(suivant.checked_add(r.varint()?).ok_or(Invalid)?).map_err(|_| Invalid)?;
            suivant = u64::from(numero);
            let (ressource, quantite) = (r.u16()?, r.f32()?);
            let croissant = manques.last().is_none_or(|p| (p.numero, p.ressource) < (numero, ressource));
            let chantier = liste.binary_search_by_key(&numero, |c| c.numero).is_ok_and(|i| liste[i].ouverte());
            if quantite <= 0.0 || !croissant || !chantier {
                return Err(Invalid);
            }
            manques.push(ManqueChantier { numero, ressource, quantite });
        }
        Ok(ConstructionsTile { tile, liste, manques })
    }
}

/// Portée des coupures envoyées autour de la vue du client (m).
pub const RAYON_COUPURES: f32 = 6_000.0;

/// Tiles au plus dans un [`ServerMessage::Coupures`].
pub const MAX_TILES_COUPURES: usize = 128;

/// Octets visés par message [`ServerMessage::Coupures`].
pub const BUDGET_COUPURES: usize = 16_000;

/// Cratères au plus d'une tile dans un [`CoupuresTile`].
pub const MAX_CRATERES_TILE: usize = 16_384;

/// Ponts au plus d'une tile dans un [`CoupuresTile`].
pub const MAX_PONTS_TILE: usize = 1_024;

/// Voies ferrées coupées au plus d'une tile dans un [`CoupuresTile`].
pub const MAX_VOIES_COUPEES: usize = 4_096;

/// Pont endommagé : sa charge limite est réduite de moitié.
pub const PONT_ENDOMMAGE: u8 = 1;

/// Pont détruit : plus personne n'y passe.
pub const PONT_DETRUIT: u8 = 2;

/// Un cratère vu par le client (B-05), dans la tile de son centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CratereVue {
    /// Centre, en position locale de la tile.
    pub local: [f32; 2],
    /// Rayon (m), dans ]0, 500].
    pub rayon: f32,
    /// Il coupe une route (à des véhicules à roues au moins).
    pub coupe: bool,
}

/// Tabliers au plus d'un [`PontVue`].
pub const MAX_TABLIERS_PONT: usize = 64;

/// Un pont (une traversée) touché par le souffle, vu par le client, dans la tile de son milieu.
#[derive(Debug, Clone, PartialEq)]
pub struct PontVue {
    /// Milieu, en position locale de la tile.
    pub local: [f32; 2],
    /// État : [`PONT_ENDOMMAGE`] ou [`PONT_DETRUIT`] ; un pont seulement entamé n'est pas envoyé.
    pub etat: u8,
    /// Ses tabliers : identifiants de la BD TOPO, ceux des ponts des tiles ; [`MAX_TABLIERS_PONT`] au plus.
    pub tabliers: Vec<u64>,
}

/// Épaves dégagées et épaves qui barrent une route, au plus, d'une tile dans un [`CoupuresTile`].
pub const MAX_EPAVES_TILE: usize = 4_096;

/// Cratères, ponts touchés, voies ferrées coupées et épaves d'une tile (B-05) ; des listes vides : il n'y en a plus.
#[derive(Debug, Clone, PartialEq)]
pub struct CoupuresTile {
    /// Tile.
    pub tile: TileId,
    /// Cratères, [`MAX_CRATERES_TILE`] au plus.
    pub crateres: Vec<CratereVue>,
    /// Ponts touchés, [`MAX_PONTS_TILE`] au plus.
    pub ponts: Vec<PontVue>,
    /// Voies ferrées coupées (D-03) : où, en position locale de la tile ; [`MAX_VOIES_COUPEES`] au plus.
    pub voies: Vec<[f32; 2]>,
    /// Épaves dégagées : leur rang dans celles que sème [`crate::epaves::semer`], strictement croissants ;
    /// [`MAX_EPAVES_TILE`] au plus.
    pub epaves_degagees: Vec<u32>,
    /// Où des épaves barrent une route, dans une tile où des unités sont passées, en position locale ;
    /// [`MAX_EPAVES_TILE`] au plus.
    pub barrages: Vec<[f32; 2]>,
}

impl CoupuresTile {
    /// Taille encodée (octets), au plus.
    pub fn taille(&self) -> usize {
        let ponts: usize = self.ponts.iter().map(|p| 10 + 8 * p.tabliers.len()).sum();
        8 + 15
            + self.crateres.len() * 13
            + ponts
            + (self.voies.len() + self.barrages.len()) * 8
            + self.epaves_degagees.len() * 5
    }
}

/// Position locale dans une tile, marge comprise (m).
fn dans_la_tile(p: &[f32; 2]) -> bool {
    p.iter().all(|v| v.abs() <= 501.0)
}

codec_struct!(CratereVue { local: Tableau<F32>, rayon: F32, coupe: Booleen }
    si dans_la_tile(&local) && rayon > 0.0 && rayon <= 500.0);

codec_struct!(PontVue {
    local: Tableau<F32>,
    etat: OctetDans<PONT_ENDOMMAGE, PONT_DETRUIT>,
    tabliers: ListeCourte<U64, MAX_TABLIERS_PONT>,
} si dans_la_tile(&local));

codec_struct!(CoupuresTile {
    tile: Tuile,
    crateres: Liste<Lui, MAX_CRATERES_TILE>,
    ponts: Liste<Lui, MAX_PONTS_TILE>,
    voies: Liste<Tableau<F32>, MAX_VOIES_COUPEES>,
    epaves_degagees: Suite<MAX_EPAVES_TILE>,
    barrages: Liste<Tableau<F32>, MAX_EPAVES_TILE>,
} si voies.iter().chain(&barrages).all(dans_la_tile));

/// Portée des logements de colons envoyés autour de la vue du client (m).
pub const RAYON_HABITANTS: f32 = 3_000.0;

/// Octets visés par message [`ServerMessage::Habitants`].
pub const BUDGET_HABITANTS: usize = 16_000;

/// Tiles au plus dans un [`ServerMessage::Habitants`].
pub const MAX_TILES_HABITANTS: usize = 64;

/// Bâtiments au plus d'une tile dans un [`HabitantsTile`].
pub const MAX_LOGEMENTS_TILE: usize = 16_384;

/// Logements occupés d'une tile (A-15) ; liste vide : il n'y en a plus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HabitantsTile {
    /// Tile.
    pub tile: TileId,
    /// (bâtiment de la BD TOPO, colons présents), bâtiments strictement croissants, au moins un colon ;
    /// [`MAX_LOGEMENTS_TILE`] au plus.
    pub logements: Vec<(u64, u32)>,
}

impl HabitantsTile {
    /// Taille encodée (octets), au plus.
    pub fn taille(&self) -> usize {
        8 + 5 + 15 * self.logements.len()
    }
}

impl Codec for HabitantsTile {
    fn ecrire(&self, w: &mut Writer) {
        w.tile(self.tile);
        w.varint(self.logements.len() as u64);
        let mut suivant = 0u64;
        for &(b, n) in &self.logements {
            w.varint(b.saturating_sub(suivant));
            suivant = b.saturating_add(1);
            w.varint(u64::from(n).saturating_sub(1));
        }
    }
    fn lire(r: &mut Reader<'_>) -> Result<HabitantsTile> {
        let tile = r.tile()?;
        // Un logement tient au moins en deux octets.
        let k = r.count()?;
        if k > MAX_LOGEMENTS_TILE {
            return Err(Invalid);
        }
        let mut suivant = 0u64;
        let logements = lire_n(r, k, |r| {
            let b = suivant.checked_add(r.varint()?).ok_or(Invalid)?;
            suivant = b.checked_add(1).ok_or(Invalid)?;
            let n = r.varint()?.checked_add(1).and_then(|n| u32::try_from(n).ok()).ok_or(Invalid)?;
            Ok((b, n))
        })?;
        Ok(HabitantsTile { tile, logements })
    }
}

macro_rules! cle_tile {
    ($($t:ident),*) => {$(
        impl Cle for $t {
            type Cle = TileId;
            fn cle(&self) -> TileId {
                self.tile
            }
        }
    )*};
}
cle_tile!(DegatsTile, FeuTile, CorpsTile, ConstructionsTile, CoupuresTile, HabitantsTile);
