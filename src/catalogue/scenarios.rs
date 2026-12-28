//! Scénarios d'un mod : ce qu'ils posent au départ (G-06).

#[allow(unused_imports)]
use super::*;
use crate::codec::Format;
use crate::codec::format::{Tableau, Varint, lire_n};
use crate::geo::TERRITOIRES;
use crate::lieux::{CATEGORIES, DU_SCENARIO, FOB, Lieu, MAX_NOM, SURVIVANTS};

/// Cap d'un objet du scénario, du fichier (degrés, 0 = nord, sens horaire, comme une
/// boussole) au jeu (1/256 de tour depuis l'est, sens direct, comme [`crate::emprise`] et
/// le protocole). Le serveur et l'éditeur de scénario arrondissent de la même façon.
pub fn cap_scenario(degres: f64) -> u8 {
    ((90.0 - degres) / 360.0 * 256.0).round().rem_euclid(256.0) as u8
}

/// Cap du jeu en degrés du fichier du scénario (0 = nord, sens horaire), dans [0, 360[.
pub fn degres_scenario(cap: u8) -> f64 {
    (90.0 - f64::from(cap) * 360.0 / 256.0).rem_euclid(360.0)
}

/// Groupe ad hoc placé au départ : une position, des membres (le premier commande, D-01) ;
/// une organisation réelle se pose plutôt en [`FormationInitiale`].
#[derive(Debug, Clone, PartialEq)]
pub struct GroupeInitial {
    /// Position du groupe (au 1/64 m).
    pub position: Pos,
    /// Cap du groupe ([`cap_scenario`]) : sa formation tourne avec lui, ses membres le prennent.
    pub cap: u8,
    /// Types des membres, dans l'ordre de commandement.
    pub membres: Vec<IdUnite>,
    /// Rayon dégagé de zombies au départ (m), autour de la position.
    pub rayon_degage: f32,
    /// Régiment, dont les traits s'appliquent à ses membres (SYSTEMES, traits de régiment).
    pub regiment: Option<IdRegiment>,
    /// À bord de ce navire au départ (indice dans les navires du scénario) ; sa position
    /// est alors celle du navire.
    pub navire: Option<u16>,
}

/// Navire placé au départ, à flot, ou à bord d'un autre (une embarcation sur le radier).
#[derive(Debug, Clone, PartialEq)]
pub struct NavireInitial {
    /// Type.
    pub genre: IdNavire,
    /// Position (celle du porteur s'il est à bord).
    pub position: Pos,
    /// Cap ([`cap_scenario`]).
    pub cap: u8,
    /// À bord de ce navire (indice plus petit dans les navires du scénario).
    pub porteur: Option<u16>,
    /// Nom affiché (un nom propre, sans traduction) ; vide : celui de son type.
    pub nom: String,
    /// Stocks en cale (ressource, quantité), ressources strictement croissantes : une navette
    /// les débarque une fois ses unités à terre.
    pub stocks: Vec<(IdRessource, f32)>,
    /// Soute d'aviation (ressource, quantité), ressources strictement croissantes : carburant
    /// et munitions des hélicoptères posés sur son pont ; une navette ne la débarque pas.
    pub aviation: Vec<(IdRessource, f32)>,
    /// Colons à bord (A-15), au plus ceux que prend son type.
    pub colons: u16,
    /// Son groupe naval au départ (D-01) : rang parmi les groupes constitués du scénario ([`Scenario::constitues`]).
    pub groupe: Option<u16>,
}

/// Longueur au plus du nom affiché d'un navire (octets).
pub const MAX_NOM_NAVIRE: usize = 64;

/// Aéronef placé au départ, posé.
#[derive(Debug, Clone, PartialEq)]
pub struct AeronefInitial {
    /// Type.
    pub genre: IdAeronef,
    /// Position (posé sur la case libre la plus proche).
    pub position: Pos,
    /// Cap ([`cap_scenario`]).
    pub cap: u8,
    /// Remplissage du réservoir, dans [0, 1].
    pub carburant: f32,
    /// Fret à bord au départ (ressource, quantité), dans la limite de son fret.
    pub cargaison: Vec<(IdRessource, f32)>,
    /// Chargement au départ (indice dans ceux de son type), armé.
    pub chargement: u8,
    /// Posé sur le pont d'envol de ce navire au départ (indice dans les navires du scénario),
    /// sur le premier spot libre ; sa position est alors celle du navire.
    pub pont: Option<u16>,
    /// Sa patrouille au départ (D-01) : rang parmi les groupes constitués du scénario ([`Scenario::constitues`]).
    pub groupe: Option<u16>,
}

/// SNLE en patrouille au départ (G-05) : invisible, sans besoins ; il ne fait que tirer ses
/// missiles, sur ordre transmis par le CTM après un vote.
#[derive(Debug, Clone, PartialEq)]
pub struct SnleInitial {
    /// Nom affiché (un nom propre), de 1 à [`MAX_NOM_NAVIRE`] octets.
    pub nom: String,
    /// Missile (une bombe balistique du catalogue).
    pub missile: IdBombe,
    /// Missiles à bord.
    pub nombre: u16,
}

/// SNLE au plus d'un scénario.
pub const MAX_SNLE: usize = 8;

/// Poches de survivants au plus d'un scénario ; autant de sites.
pub const MAX_POCHES: usize = 64;

/// Un site du scénario, montré sur la carte : la FOB (G-06). La chaîne de données, qui ignore les mods, ne le
/// connaît pas (C-02).
#[derive(Debug, Clone, PartialEq)]
pub struct SiteInitial {
    /// Nom affiché ([`crate::lieux::MAX_NOM`] octets au plus).
    pub nom: String,
    /// Où.
    pub position: Pos,
}

/// Un lieu que le scénario ajoute à ceux de la publication (C-02) : il sert comme eux, si sa catégorie et son nom lui
/// donnent un type.
#[derive(Debug, Clone, PartialEq)]
pub struct LieuInitial {
    /// Catégorie ([`Lieu::categorie`]), hors de celles qui ont leur propre liste ([`DU_SCENARIO`]).
    pub categorie: u8,
    /// Nom et position.
    pub site: SiteInitial,
}

/// Une poche de survivants (A-10) : des gens retranchés dans un bâtiment, sur leur stock. Ils tiennent tant
/// qu'il dure, puis tentent une sortie.
#[derive(Debug, Clone, PartialEq)]
pub struct PocheInitiale {
    /// Nom et position, comme un site.
    pub site: SiteInitial,
    /// Le bâtiment où ils sont (identifiant de la BD TOPO).
    pub batiment: u64,
    /// Combien ils sont, au moins un.
    pub survivants: u16,
    /// Leur stock : (ressource, quantité), ressources strictement croissantes.
    pub stocks: Vec<(IdRessource, f32)>,
}

/// Construction déjà bâtie au départ (G-06), sans coût ni chantier ; le serveur la refuse
/// au démarrage si elle ne tient pas (case occupée, rien dessous).
#[derive(Debug, Clone, PartialEq)]
pub struct ConstructionInitiale {
    /// Type.
    pub genre: IdConstruction,
    /// Centre de l'emprise.
    pub position: Pos,
    /// Cap de son axe ([`cap_scenario`]).
    pub cap: u8,
    /// Niveau : 0 au sol, 1 sur un élément du même type, etc. (moins que ses `niveaux`).
    pub niveau: u8,
}

/// Dépôt placé au départ : un stock par ressource, puisé dans un rayon (SYSTEMES, logistique).
#[derive(Debug, Clone, PartialEq)]
pub struct DepotInitial {
    /// Position.
    pub position: Pos,
    /// Rayon où l'on y puise (m).
    pub rayon: f32,
    /// (ressource, quantité), ressources strictement croissantes.
    pub stocks: Vec<(IdRessource, f32)>,
}

/// Scénario compilé.
#[derive(Debug, Clone, PartialEq)]
pub struct Scenario {
    /// Identifiant.
    pub id: String,
    /// Graine du monde.
    pub graine: u64,
    /// Zombies par habitant, dans les zones peuplées.
    pub densite_zombies: f32,
    /// Type de zombie placé au départ.
    pub type_zombie: IdZombie,
    /// Zones peuplées de zombies (indices de [`ZONES`]), triées, sans doublon.
    pub zones_peuplees: Vec<u8>,
    /// Tiles actives au démarrage, triées, sans doublon.
    pub tiles_actives: Vec<TileId>,
    /// Tiles sans zombie au départ (FOB Ouessant), triées, sans doublon.
    pub sans_zombie: Vec<TileId>,
    /// Groupes ad hoc placés au départ.
    pub groupes: Vec<GroupeInitial>,
    /// Formations placées au départ (D-01), après les groupes.
    pub formations: Vec<FormationInitiale>,
    /// Aéronefs placés au départ.
    pub aeronefs: Vec<AeronefInitial>,
    /// Navires placés au départ, un porteur avant ce qu'il porte.
    pub navires: Vec<NavireInitial>,
    /// Régiment de chaque groupe naval et de chaque patrouille, par rang ([`Scenario::constitues`]) : il les nomme et les
    /// range dans l'organigramme. Les derniers peuvent manquer.
    pub regiments_constitues: Vec<Option<IdRegiment>>,
    /// Ordres donnés au départ, dans l'ordre du fichier.
    pub ordres: Vec<OrdreInitial>,
    /// Dépôts placés au départ.
    pub depots: Vec<DepotInitial>,
    /// Constructions bâties au départ, dans l'ordre du fichier (un élément empilé après celui du dessous).
    pub constructions: Vec<ConstructionInitiale>,
    /// Stocks partiels des lieux d'une catégorie (G-06) : un dépôt par lieu de `lieux.bin`.
    /// Catégories strictement croissantes.
    pub stocks_lieux: Vec<StocksLieux>,
    /// SNLE en patrouille, de 0 à [`MAX_SNLE`].
    pub snle: Vec<SnleInitial>,
    /// Bases avancées (FOB Ouessant), de 0 à [`MAX_POCHES`].
    pub fob: Vec<SiteInitial>,
    /// Poches de survivants, de 0 à [`MAX_POCHES`] ; le serveur les désigne par leur rang.
    pub poches: Vec<PocheInitiale>,
    /// Autres lieux qu'il ajoute à la carte.
    pub lieux: Vec<LieuInitial>,
    /// Ce qu'il change aux bâtiments : ceux qu'il pose, ceux qu'il retire, les dégâts de départ.
    pub batiments: Batiments,
    /// Réfugiés de l'outre-mer au départ, par territoire (A-14) ; aucun en métropole.
    pub refugies: [u32; TERRITOIRES],
}

/// Stocks partiels des lieux d'une catégorie (bases militaires, dépôts pétroliers, hôpitaux…), ou d'un seul de ses types
/// (aéroports) : le serveur pose un dépôt sur chacun de ces lieux de la publication (G-06).
#[derive(Debug, Clone, PartialEq)]
pub struct StocksLieux {
    /// Catégorie ([`Lieu::categorie`]).
    pub categorie: u8,
    /// Type de lieu (indice dans [`Contenu::lieux`]), de cette catégorie ; `None` : tous ses lieux, sauf ceux d'un type
    /// qui a ses propres stocks.
    pub genre: Option<u8>,
    /// Rayon où l'on y puise (m).
    pub rayon: f32,
    /// (ressource, quantité), ressources strictement croissantes.
    pub stocks: Vec<(IdRessource, f32)>,
}

/// Formation posée au départ (D-01) : un modèle, déployé avec toutes ses subordonnées autour
/// de sa position, chacune à sa place du dispositif, ou à bord d'un navire.
#[derive(Debug, Clone, PartialEq)]
pub struct FormationInitiale {
    /// Modèle.
    pub modele: IdFormation,
    /// Position (au 1/64 m) : le centre de son dispositif.
    pub position: Pos,
    /// Cap ([`cap_scenario`]) : son dispositif tourne avec lui, ses membres le prennent.
    pub cap: u8,
    /// Rayon dégagé de zombies au départ (m), autour de la position.
    pub rayon_degage: f32,
    /// Régiment, dont les traits s'appliquent à tous ses membres.
    pub regiment: Option<IdRegiment>,
    /// À bord de ce navire au départ (indice dans les navires du scénario).
    pub navire: Option<u16>,
    /// Position et cap de chacun de ses groupes, dans l'ordre où elle les pose ([`crate::formation::groupes`]) ; ceux qui
    /// n'y sont pas ont leur place du dispositif.
    pub places: Vec<(Pos, u8)>,
}

/// Fret d'un véhicule ou d'un aéronef : absent, ou charge utile, volume, citerne et débit.
/// Navire du scénario à bord duquel on est, s'il y en a un.
pub(super) fn ecrire_navire(w: &mut Writer, navire: Option<u16>) {
    match navire {
        None => w.u8(0),
        Some(n) => {
            w.u8(1);
            w.u16(n);
        }
    }
}

/// Relit [`ecrire_navire`].
pub(super) fn lire_navire(r: &mut Reader) -> Result<Option<u16>> {
    match r.u8()? {
        0 => Ok(None),
        1 => Ok(Some(r.u16()?)),
        _ => Err(Invalid),
    }
}

/// [`Scenario::constitues`] ; `None` : un rang sans membre, ou qui réunit des navires et des aéronefs.
fn constitues(navires: &[NavireInitial], aeronefs: &[AeronefInitial]) -> Option<Vec<Echelon>> {
    let rangs = |x: &mut dyn Iterator<Item = Option<u16>>| x.flatten().collect::<BTreeSet<u16>>();
    let (navals, patrouilles) =
        (rangs(&mut navires.iter().map(|n| n.groupe)), rangs(&mut aeronefs.iter().map(|a| a.groupe)));
    let suite = navals.iter().chain(&patrouilles).copied();
    let echelons = [(Echelon::GroupeNaval, navals.len()), (Echelon::Patrouille, patrouilles.len())];
    suite
        .eq(0..(navals.len() + patrouilles.len()) as u16)
        .then(|| echelons.iter().flat_map(|&(e, n)| std::iter::repeat_n(e, n)).collect())
}

impl Scenario {
    /// Écrit l'objet, après son identifiant.
    pub(super) fn ecrire(&self, w: &mut Writer, _: &Contenu) {
        w.u64(self.graine);
        w.f32(self.densite_zombies);
        w.u16(self.type_zombie.0);
        w.u8(self.zones_peuplees.len() as u8);
        w.bytes(&self.zones_peuplees);
        w.varint(self.tiles_actives.len() as u64);
        for t in &self.tiles_actives {
            w.tile(*t);
        }
        w.varint(self.sans_zombie.len() as u64);
        for t in &self.sans_zombie {
            w.tile(*t);
        }
        w.varint(self.groupes.len() as u64);
        for g in &self.groupes {
            w.pos(g.position);
            w.u8(g.cap);
            w.f32(g.rayon_degage);
            w.varint(g.membres.len() as u64);
            for m in &g.membres {
                w.u16(m.0);
            }
            feu::ecrire_option(w, g.regiment.as_ref(), |x, w| w.u16(x.0));
            ecrire_navire(w, g.navire);
        }
        w.varint(self.navires.len() as u64);
        for n in &self.navires {
            w.u16(n.genre.0);
            w.pos(n.position);
            w.u8(n.cap);
            ecrire_navire(w, n.porteur);
            w.string(&n.nom);
            ecrire_lots(w, &n.stocks);
            ecrire_lots(w, &n.aviation);
            w.u16(n.colons);
            ecrire_navire(w, n.groupe);
        }
        w.varint(self.formations.len() as u64);
        for f in &self.formations {
            w.u16(f.modele.0);
            w.pos(f.position);
            w.u8(f.cap);
            w.f32(f.rayon_degage);
            feu::ecrire_option(w, f.regiment.as_ref(), |x, w| w.u16(x.0));
            ecrire_navire(w, f.navire);
            w.varint(f.places.len() as u64);
            for (p, cap) in &f.places {
                w.pos(*p);
                w.u8(*cap);
            }
        }
        w.varint(self.aeronefs.len() as u64);
        for a in &self.aeronefs {
            w.u16(a.genre.0);
            w.pos(a.position);
            w.u8(a.cap);
            w.f32(a.carburant);
            ecrire_lots(w, &a.cargaison);
            w.u8(a.chargement);
            ecrire_navire(w, a.pont);
            ecrire_navire(w, a.groupe);
        }
        w.varint(self.regiments_constitues.len() as u64);
        for x in &self.regiments_constitues {
            feu::ecrire_option(w, x.as_ref(), |x, w| w.u16(x.0));
        }
        w.varint(self.ordres.len() as u64);
        for x in &self.ordres {
            x.ecrire(w);
        }
        w.varint(self.depots.len() as u64);
        for d in &self.depots {
            w.pos(d.position);
            w.f32(d.rayon);
            ecrire_lots(w, &d.stocks);
        }
        w.varint(self.constructions.len() as u64);
        for x in &self.constructions {
            w.u16(x.genre.0);
            w.pos(x.position);
            w.u8(x.cap);
            w.u8(x.niveau);
        }
        w.varint(self.stocks_lieux.len() as u64);
        for x in &self.stocks_lieux {
            w.u8(x.categorie);
            feu::ecrire_option(w, x.genre.as_ref(), |genre, w| w.u8(*genre));
            w.f32(x.rayon);
            ecrire_lots(w, &x.stocks);
        }
        w.u8(self.snle.len() as u8);
        for x in &self.snle {
            w.string(&x.nom);
            w.u16(x.missile.0);
            w.u16(x.nombre);
        }
        w.u8(self.fob.len() as u8);
        for x in &self.fob {
            x.ecrire(w);
        }
        w.u8(self.poches.len() as u8);
        for x in &self.poches {
            x.site.ecrire(w);
            w.u64(x.batiment);
            w.u16(x.survivants);
            ecrire_lots(w, &x.stocks);
        }
        w.varint(self.lieux.len() as u64);
        for x in &self.lieux {
            w.u8(x.categorie);
            x.site.ecrire(w);
        }
        self.batiments.ecrire(w);
        for n in self.refugies {
            w.varint(u64::from(n));
        }
    }

    /// Échelon de chaque groupe constitué au départ (D-01), par rang : les groupes navals, puis les patrouilles d'aéronefs.
    /// Leurs membres sont les navires et les aéronefs qui portent ce rang ; le premier commande.
    pub fn constitues(&self) -> Vec<Echelon> {
        constitues(&self.navires, &self.aeronefs).unwrap_or_default()
    }

    /// Les lieux que le scénario pose lui-même sur la carte : ses bases avancées, ses poches, et les autres.
    pub fn lieux(&self) -> Vec<Lieu> {
        let lieu = |categorie: &str, x: &SiteInitial| {
            let categorie = CATEGORIES.iter().position(|c| *c == categorie)? as u8;
            Some(Lieu { categorie, pos: x.position, nom: x.nom.clone() })
        };
        let poches = self.poches.iter().filter_map(|p| lieu(SURVIVANTS, &p.site));
        let autres = self.lieux.iter();
        let autres = autres.map(|x| Lieu { categorie: x.categorie, pos: x.site.position, nom: x.site.nom.clone() });
        self.fob.iter().filter_map(|x| lieu(FOB, x)).chain(poches).chain(autres).collect()
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; il désigne des objets déjà lus.
    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu, id: String) -> Result<Scenario> {
        let graine = r.u64()?;
        let densite_zombies = fini(r)?;
        let type_zombie = IdZombie(r.u16()?);
        if densite_zombies < 0.0 || type_zombie.0 as usize >= c.zombies.len() {
            return Err(Invalid);
        }
        let k = r.u8()? as usize;
        let zones_peuplees = r.slice(k)?.to_vec();
        if zones_peuplees.windows(2).any(|p| p[0] >= p[1]) || zones_peuplees.iter().any(|&z| z as usize >= ZONES.len())
        {
            return Err(Invalid);
        }
        let n = r.count()?;
        let mut tiles_actives: Vec<TileId> = Vec::with_capacity(n / 8);
        for _ in 0..n {
            let t = r.tile()?;
            if tiles_actives.last().is_some_and(|p| *p >= t) {
                return Err(Invalid);
            }
            tiles_actives.push(t);
        }
        let n = r.count()?;
        let mut sans_zombie: Vec<TileId> = Vec::with_capacity(n / 8);
        for _ in 0..n {
            let t = r.tile()?;
            if sans_zombie.last().is_some_and(|p| *p >= t) {
                return Err(Invalid);
            }
            sans_zombie.push(t);
        }
        let groupes = lire_groupes(r, c)?;
        let navires = lire_navires(r, c)?;
        if groupes.iter().any(|g| g.navire.is_some_and(|n| usize::from(n) >= navires.len())) {
            return Err(Invalid);
        }
        let formations = lire_formations(r, c, &navires)?;
        let aeronefs = lire_aeronefs(r, c, &navires)?;
        let constitues = constitues(&navires, &aeronefs).ok_or(Invalid)?.len();
        let n = r.count()?;
        if n > constitues {
            return Err(Invalid);
        }
        let regiments_constitues = lire_n(r, n, |r| lire_regiment(r, c))?;
        let n = r.count()?;
        let ordres = lire_n(r, n, |r| OrdreInitial::lire(r, c, (groupes.len(), &formations, constitues)))?;
        let depots = lire_depots(r, c)?;
        let constructions = lire_constructions(r, c)?;
        let stocks_lieux = lire_stocks_lieux(r, c)?;
        let k = usize::from(r.u8()?);
        if k > MAX_SNLE {
            return Err(Invalid);
        }
        let mut snle: Vec<SnleInitial> = Vec::with_capacity(k);
        for _ in 0..k {
            let nom = r.string()?;
            let (missile, nombre) = (IdBombe(r.u16()?), r.u16()?);
            let balistique = c
                .bombes
                .get(missile.0 as usize)
                .and_then(|b| b.nucleaire.as_ref())
                .is_some_and(|n| n.balistique.is_some());
            if nom.is_empty() || nom.len() > MAX_NOM_NAVIRE || !balistique {
                return Err(Invalid);
            }
            snle.push(SnleInitial { nom, missile, nombre });
        }
        let n = compte_court(r)?;
        let fob = lire_n(r, n, SiteInitial::lire)?;
        let n = compte_court(r)?;
        let poches = lire_n(r, n, |r| lire_poche(r, c))?;
        let n = r.count()?;
        let lieux = lire_n(r, n, |r| lire_lieu(r, c))?;
        let batiments = Batiments::lire(r)?;
        let refugies: [u32; TERRITOIRES] = Tableau::<Varint>::lire(r)?;
        if refugies[0] != 0 {
            return Err(Invalid);
        }
        Ok(Scenario {
            id,
            graine,
            densite_zombies,
            type_zombie,
            zones_peuplees,
            tiles_actives,
            sans_zombie,
            groupes,
            formations,
            aeronefs,
            navires,
            regiments_constitues,
            ordres,
            depots,
            constructions,
            stocks_lieux,
            snle,
            fob,
            poches,
            lieux,
            batiments,
            refugies,
        })
    }
}

impl SiteInitial {
    fn ecrire(&self, w: &mut Writer) {
        w.string(&self.nom);
        w.pos(self.position);
    }

    fn lire(r: &mut Reader<'_>) -> Result<SiteInitial> {
        let (nom, position) = (r.string()?, r.pos()?);
        if nom.is_empty() || nom.len() > MAX_NOM {
            return Err(Invalid);
        }
        Ok(SiteInitial { nom, position })
    }
}

/// Lit une poche de survivants.
fn lire_poche(r: &mut Reader<'_>, c: &Contenu) -> Result<PocheInitiale> {
    let site = SiteInitial::lire(r)?;
    let (batiment, survivants) = (r.u64()?, r.u16()?);
    let stocks = lire_lots(r, c)?;
    if survivants == 0 {
        return Err(Invalid);
    }
    Ok(PocheInitiale { site, batiment, survivants, stocks })
}

/// Compte d'une liste de [`MAX_POCHES`] éléments au plus, sur un octet.
fn compte_court(r: &mut Reader<'_>) -> Result<usize> {
    Some(usize::from(r.u8()?)).filter(|n| *n <= MAX_POCHES).ok_or(Invalid)
}

/// Régiment d'un scénario, s'il y en a un.
fn lire_regiment(r: &mut Reader<'_>, c: &Contenu) -> Result<Option<IdRegiment>> {
    let x = feu::lire_option(r, |r| r.u16().map(IdRegiment))?;
    if x.is_some_and(|x| usize::from(x.0) >= c.regiments.len()) { Err(Invalid) } else { Ok(x) }
}

/// Lit les groupes d'un scénario.
fn lire_groupes(r: &mut Reader<'_>, c: &Contenu) -> Result<Vec<GroupeInitial>> {
    let mut groupes: Vec<GroupeInitial> = Vec::new();
    for _ in 0..r.count()? {
        let position = r.pos()?;
        let cap = r.u8()?;
        let rayon_degage = fini(r)?;
        if rayon_degage < 0.0 {
            return Err(Invalid);
        }
        let k = r.count()?;
        let mut membres = Vec::with_capacity(k / 2);
        for _ in 0..k {
            let m = IdUnite(r.u16()?);
            if m.0 as usize >= c.unites.len() {
                return Err(Invalid);
            }
            membres.push(m);
        }
        if membres.is_empty() {
            return Err(Invalid);
        }
        let regiment = lire_regiment(r, c)?;
        let navire = lire_navire(r)?;
        groupes.push(GroupeInitial { position, cap, membres, rayon_degage, regiment, navire });
    }
    Ok(groupes)
}

/// Lit les navires d'un scénario.
fn lire_navires(r: &mut Reader<'_>, c: &Contenu) -> Result<Vec<NavireInitial>> {
    let mut navires: Vec<NavireInitial> = Vec::new();
    for k in 0..r.count()? {
        let genre = IdNavire(r.u16()?);
        let position = r.pos()?;
        let cap = r.u8()?;
        let porteur = lire_navire(r)?;
        // Un porteur avant ce qu'il porte, qui est une embarcation et lui a un radier.
        let valide = c.navires.get(genre.0 as usize).is_some_and(|t| {
            porteur.is_none_or(|p| {
                usize::from(p) < k
                    && t.embarcation
                    && navires.get(usize::from(p)).is_some_and(|x| c.navires[x.genre.0 as usize].embarcations > 0)
            })
        });
        if !valide {
            return Err(Invalid);
        }
        let nom = r.string()?.to_owned();
        if nom.len() > MAX_NOM_NAVIRE {
            return Err(Invalid);
        }
        let (stocks, aviation) = (lire_lots(r, c)?, lire_lots(r, c)?);
        // Une soute d'aviation sur un navire qui a un pont d'envol seulement.
        if !aviation.is_empty() && c.navires[genre.0 as usize].pont.is_none() {
            return Err(Invalid);
        }
        let colons = r.u16()?;
        if colons > c.navires[genre.0 as usize].colons {
            return Err(Invalid);
        }
        let groupe = lire_navire(r)?;
        navires.push(NavireInitial { genre, position, cap, porteur, nom, stocks, aviation, colons, groupe });
    }
    Ok(navires)
}

/// Lit les formations d'un scénario.
fn lire_formations(r: &mut Reader<'_>, c: &Contenu, navires: &[NavireInitial]) -> Result<Vec<FormationInitiale>> {
    let mut formations: Vec<FormationInitiale> = Vec::new();
    for _ in 0..r.count()? {
        let modele = IdFormation(r.u16()?);
        let position = r.pos()?;
        let cap = r.u8()?;
        let rayon_degage = fini(r)?;
        if rayon_degage < 0.0 || modele.0 as usize >= c.formations.len() {
            return Err(Invalid);
        }
        let regiment = lire_regiment(r, c)?;
        let navire = lire_navire(r)?;
        if navire.is_some_and(|n| usize::from(n) >= navires.len()) {
            return Err(Invalid);
        }
        let n = r.count()?;
        let places = lire_n(r, n, |r| Ok((r.pos()?, r.u8()?)))?;
        formations.push(FormationInitiale { modele, position, cap, rayon_degage, regiment, navire, places });
    }
    Ok(formations)
}

/// Lit les aeronefs d'un scénario.
fn lire_aeronefs(r: &mut Reader<'_>, c: &Contenu, navires: &[NavireInitial]) -> Result<Vec<AeronefInitial>> {
    let mut aeronefs: Vec<AeronefInitial> = Vec::new();
    for _ in 0..r.count()? {
        let genre = IdAeronef(r.u16()?);
        let position = r.pos()?;
        let cap = r.u8()?;
        let carburant = fini(r)?;
        if genre.0 as usize >= c.aeronefs.len() || !(0.0..=1.0).contains(&carburant) {
            return Err(Invalid);
        }
        let cargaison = lire_lots(r, c)?;
        // Du fret seulement à bord d'un aéronef qui en a.
        let t = &c.aeronefs[genre.0 as usize];
        if !cargaison.is_empty() && t.fret.is_none() {
            return Err(Invalid);
        }
        let chargement = r.u8()?;
        if usize::from(chargement) >= t.chargements.len().max(1) {
            return Err(Invalid);
        }
        // Sur un pont : un navire placé avant, qui en a un, qui accueille ce genre d'aéronef.
        let pont = lire_navire(r)?;
        if let Some(n) = pont {
            let pont_ok = navires
                .get(usize::from(n))
                .and_then(|x| c.navires[x.genre.0 as usize].pont.as_ref())
                .is_some_and(|p| match &t.voilure_fixe {
                    None => true,
                    Some(f) => f.embarque && p.avions,
                });
            if !pont_ok {
                return Err(Invalid);
            }
        }
        let groupe = lire_navire(r)?;
        aeronefs.push(AeronefInitial { genre, position, cap, carburant, cargaison, chargement, pont, groupe });
    }
    Ok(aeronefs)
}

/// Lit les depots d'un scénario.
fn lire_depots(r: &mut Reader<'_>, c: &Contenu) -> Result<Vec<DepotInitial>> {
    let mut depots: Vec<DepotInitial> = Vec::new();
    for _ in 0..r.count()? {
        let position = r.pos()?;
        let rayon = fini(r)?;
        if rayon < 0.0 {
            return Err(Invalid);
        }
        let stocks = lire_stocks(r, c)?;
        depots.push(DepotInitial { position, rayon, stocks });
    }
    Ok(depots)
}

/// Lit les constructions d'un scénario.
fn lire_constructions(r: &mut Reader<'_>, c: &Contenu) -> Result<Vec<ConstructionInitiale>> {
    let mut constructions: Vec<ConstructionInitiale> = Vec::new();
    for _ in 0..r.count()? {
        let genre = IdConstruction(r.u16()?);
        let position = r.pos()?;
        let (cap, niveau) = (r.u8()?, r.u8()?);
        if c.constructions.get(genre.0 as usize).is_none_or(|t| niveau >= t.niveaux) {
            return Err(Invalid);
        }
        constructions.push(ConstructionInitiale { genre, position, cap, niveau });
    }
    Ok(constructions)
}

/// Lit un lieu ajouté.
fn lire_lieu(r: &mut Reader<'_>, c: &Contenu) -> Result<LieuInitial> {
    let categorie = r.u8()?;
    let a_part = CATEGORIES.get(usize::from(categorie)).is_some_and(|x| DU_SCENARIO.contains(x));
    if a_part || !c.categorie_connue(categorie) {
        return Err(Invalid);
    }
    Ok(LieuInitial { categorie, site: SiteInitial::lire(r)? })
}

/// Lit les stocks lieux d'un scénario.
fn lire_stocks_lieux(r: &mut Reader<'_>, c: &Contenu) -> Result<Vec<StocksLieux>> {
    let mut stocks_lieux: Vec<StocksLieux> = Vec::new();
    for _ in 0..r.count()? {
        let categorie = r.u8()?;
        let genre = feu::lire_option(r, |r| r.u8())?;
        let rayon = fini(r)?;
        let en_est = |g: u8| c.lieux.get(usize::from(g)).is_some_and(|t| t.categorie == categorie);
        if !c.categorie_connue(categorie)
            || genre.is_some_and(|g| !en_est(g))
            || rayon < 0.0
            || stocks_lieux.last().is_some_and(|p| (p.categorie, p.genre) >= (categorie, genre))
        {
            return Err(Invalid);
        }
        let stocks = lire_stocks(r, c)?;
        stocks_lieux.push(StocksLieux { categorie, genre, rayon, stocks });
    }
    Ok(stocks_lieux)
}
