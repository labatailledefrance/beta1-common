//! Types de lieux (LOCATIONS, règles communes) : qui tient un lieu de la carte, ce qu'il faut pour le
//! redémarrer, le courant qu'il consomme (G-04) et ce qu'il produit (A-09) ; leur encodage dans le catalogue. Un lieu sans type
//! s'utilise sans garnison.

use super::feu::{booleen, ecrire_option, lire_option};
use super::{
    Arrivages, Atelier, Bassin, Catalogue, Contenu, Emploi, IdRecette, IdRegiment, IdRessource, IdUnite, Recette,
    ecrire_types, fini, lire_types, liste, ressource,
};
use crate::codec::{Invalid, Reader, Result, Writer};
use crate::communes::categorie_de_centrale;
use crate::lieux::{CATEGORIES, Lieu, MAX_CATEGORIES, MAX_NOM};

/// Redémarrage d'une centrale (G-04) : du carburant pour ses groupes de secours, brûlé tant que sa garnison la
/// tient. Achevé, elle marche pour toujours, sans personne.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Redemarrage {
    /// Ressource, prise aux dépôts de son emprise.
    pub ressource: IdRessource,
    /// Ce qu'il en faut en tout, plus de 0.
    pub quantite: f32,
    /// Durée, si rien ne manque (s), plus de 0.
    pub duree: f32,
}

/// Groupes électrogènes d'un lieu qui ne sert pas sans courant (G-04) : ils tournent quand sa région est éteinte.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Groupes {
    /// Ressource, prise aux dépôts de son emprise.
    pub ressource: IdRessource,
    /// Ce qu'ils en brûlent par heure, plus de 0.
    pub par_heure: f32,
}

/// Escale d'un port, ou d'une gare : ce qu'un navire peut y faire, mouillé devant, ou un train, arrêté à quai (D-03,
/// A-15, A-18).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Escale {
    /// Distance du lieu où un navire mouille au plus, ou d'une gare à sa voie (m), plus de 0.
    pub portee: f32,
    /// Fret que ses dockers chargent ou déchargent par navire ou par train (kg/s), en vrac, plus de 0 : en caisses et
    /// sur palettes, il va plus vite ([`TypeEmballage::rapidite`](super::TypeEmballage)).
    pub debit: f32,
    /// Un conteneur plein levé toutes les tant de secondes par ses grues, pendant que les dockers font le reste ; 0 : il
    /// n'en a pas, et les conteneurs restent à quai ou s'ouvrent à bord.
    pub levage: f32,
    /// Unités, à pied ou véhicules, qui montent à bord ou en descendent par minute, plus de 0.
    pub passages: f32,
    /// C'est une gare : on y vient en train, jamais en navire.
    pub rail: bool,
    /// Ses quais ; `None` : tout navire y accoste.
    pub bassin: Option<Bassin>,
}

impl Escale {
    fn ecrire(&self, w: &mut Writer) {
        w.f32(self.portee);
        w.f32(self.debit);
        w.f32(self.levage);
        w.f32(self.passages);
        w.u8(u8::from(self.rail));
        ecrire_option(w, self.bassin.as_ref(), Bassin::ecrire);
    }

    fn lire(r: &mut Reader<'_>) -> Result<Escale> {
        let (portee, debit, levage) = (positif(r)?, positif(r)?, fini(r)?);
        let (passages, rail) = (positif(r)?, booleen(r)?);
        if levage < 0.0 {
            return Err(Invalid);
        }
        Ok(Escale { portee, debit, levage, passages, rail, bassin: lire_option(r, Bassin::lire)? })
    }
}

/// Un nombre fini, plus de 0.
fn positif(r: &mut Reader<'_>) -> Result<f32> {
    fini(r).and_then(|x| if x > 0.0 { Ok(x) } else { Err(Invalid) })
}

/// Type de lieu : la garnison sans laquelle les lieux qui en sont ne s'utilisent pas.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeLieu {
    /// Identifiant.
    pub id: String,
    /// Catégorie de ses lieux ([`Lieu::categorie`]).
    pub categorie: u8,
    /// Ses lieux ont l'un de ces morceaux dans leur nom : en minuscules, strictement croissants. Aucun :
    /// tous ceux de la catégorie qu'aucun autre type ne reconnaît.
    pub noms: Vec<String>,
    /// Rayon de l'emprise autour du lieu (m), plus de 0.
    pub rayon: f32,
    /// Garnison : au moins ce nombre de personnes qui comptent ([`Catalogue::garde`]) dans l'emprise.
    pub garnison: u16,
    /// Types d'unités qui comptent, strictement croissants ; aucun : toutes, à pied.
    pub unites: Vec<IdUnite>,
    /// Régiments seuls à le tenir, strictement croissants ; aucun : tous, sauf ceux qui ont leurs propres
    /// lieux (G-06 : la brigade portuaire ne tient que les ports).
    pub regiments: Vec<IdRegiment>,
    /// C'est un camp d'entraînement : on s'y instruit (A-18).
    pub instruction: bool,
    /// Une centrale : ce qu'il faut pour la redémarrer (G-04).
    pub redemarrage: Option<Redemarrage>,
    /// Il ne sert pas sans courant : celui de sa région, sinon celui de ses groupes (G-04).
    pub groupes: Option<Groupes>,
    /// Ce qu'il peut produire (A-09), une recette à la fois, strictement croissantes ; aucune : il ne produit
    /// rien.
    pub recettes: Vec<IdRecette>,
    /// Ce qu'il offre aux colons des environs (A-15).
    pub emploi: Option<Emploi>,
    /// Un port : ce qu'il reçoit s'il est en outre-mer (G-03).
    pub arrivages: Option<Arrivages>,
    /// Un port ou une gare : les navires, ou les trains, y font escale.
    pub escale: Option<Escale>,
    /// On y répare les véhicules, comme dans un atelier de maintenance.
    pub atelier: Option<Atelier>,
    /// On y fait l'[entretien](super::Entretien) des aéronefs posés dans son emprise.
    pub entretien: bool,
    /// Soldats que logent ses bâtiments quand il est tenu, au repos dans son emprise (A-17) : à l'abri, servis par ses
    /// stocks. 0 : aucun.
    pub logement: u16,
}

/// Lit les catégories que les mods ajoutent : aucune n'est déjà de la chaîne.
pub(super) fn lire_categories(r: &mut Reader<'_>) -> Result<Vec<String>> {
    let nouvelle = |_: &mut Reader<'_>, _: &[String], id: String| {
        if CATEGORIES.contains(&id.as_str()) { Err(Invalid) } else { Ok(id) }
    };
    liste(r, MAX_CATEGORIES - CATEGORIES.len(), |x: &String| x, nouvelle)
}

impl Contenu {
    /// La catégorie de lieux `code` existe.
    pub(super) fn categorie_connue(&self, code: u8) -> bool {
        usize::from(code) < CATEGORIES.len() + self.categories_lieux.len()
    }
}

impl TypeLieu {
    /// Taille du plus long de ses morceaux de nom qui est dans `nom`, en minuscules ; `None` : aucun.
    fn reconnait(&self, nom: &str) -> Option<usize> {
        self.noms.iter().filter(|n| nom.contains(n.as_str())).map(String::len).max()
    }

    pub(super) fn ecrire(&self, w: &mut Writer, _: &Contenu) {
        w.u8(self.categorie);
        w.varint(self.noms.len() as u64);
        for n in &self.noms {
            w.string(n);
        }
        w.f32(self.rayon);
        w.u16(self.garnison);
        ecrire_types(w, &self.unites);
        w.varint(self.regiments.len() as u64);
        for r in &self.regiments {
            w.u16(r.0);
        }
        w.u8(u8::from(self.instruction));
        ecrire_option(w, self.redemarrage.as_ref(), |x, w| {
            w.u16(x.ressource.0);
            w.f32(x.quantite);
            w.f32(x.duree);
        });
        ecrire_option(w, self.groupes.as_ref(), |x, w| {
            w.u16(x.ressource.0);
            w.f32(x.par_heure);
        });
        w.varint(self.recettes.len() as u64);
        for x in &self.recettes {
            w.u16(x.0);
        }
        ecrire_option(w, self.emploi.as_ref(), Emploi::ecrire);
        ecrire_option(w, self.arrivages.as_ref(), Arrivages::ecrire);
        ecrire_option(w, self.escale.as_ref(), Escale::ecrire);
        ecrire_option(w, self.atelier.as_ref(), Atelier::ecrire);
        w.u8(u8::from(self.entretien));
        w.u16(self.logement);
    }

    /// Lit l'objet d'identifiant `id`, après son identifiant ; `avant` : les types déjà lus. Deux types d'une
    /// même catégorie ne peuvent pas être tous deux sans nom.
    pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu, avant: &[TypeLieu], id: String) -> Result<TypeLieu> {
        let categorie = r.u8()?;
        let mut noms: Vec<String> = Vec::new();
        for _ in 0..r.count()? {
            let n = r.string()?;
            let valide = !n.is_empty() && n.len() <= MAX_NOM && n == n.to_lowercase();
            if !valide || noms.last().is_some_and(|p| *p >= n) {
                return Err(Invalid);
            }
            noms.push(n);
        }
        let (rayon, garnison, unites) = (fini(r)?, r.u16()?, lire_types(r)?);
        let mut regiments: Vec<IdRegiment> = Vec::new();
        for _ in 0..r.count()? {
            let x = IdRegiment(r.u16()?);
            if usize::from(x.0) >= c.regiments.len() || regiments.last().is_some_and(|p| *p >= x) {
                return Err(Invalid);
            }
            regiments.push(x);
        }
        let instruction = booleen(r)?;
        let redemarrage = lire_option(r, |r| {
            Ok(Redemarrage { ressource: ressource(r, c)?, quantite: positif(r)?, duree: positif(r)? })
        })?;
        let groupes = lire_option(r, |r| Ok(Groupes { ressource: ressource(r, c)?, par_heure: positif(r)? }))?;
        let mut recettes: Vec<IdRecette> = Vec::new();
        for _ in 0..r.count()? {
            let x = IdRecette(r.u16()?);
            if usize::from(x.0) >= c.recettes.len() || recettes.last().is_some_and(|p| *p >= x) {
                return Err(Invalid);
            }
            recettes.push(x);
        }
        let emploi = lire_option(r, |r| Emploi::lire(r, c))?;
        let arrivages = lire_option(r, |r| Arrivages::lire(r, c))?;
        let escale = lire_option(r, Escale::lire)?;
        let (atelier, entretien, logement) = (lire_option(r, Atelier::lire)?, booleen(r)?, r.u16()?);
        if redemarrage.is_some() && !categorie_de_centrale(categorie) {
            return Err(Invalid);
        }
        let a_pied = |u: &IdUnite| c.unites.get(usize::from(u.0)).is_some_and(|t| t.vehicule.is_none());
        let en_double = noms.is_empty() && avant.iter().any(|x| x.categorie == categorie && x.noms.is_empty());
        if !c.categorie_connue(categorie) || rayon <= 0.0 || !unites.iter().all(a_pied) || en_double {
            return Err(Invalid);
        }
        Ok(TypeLieu {
            id,
            categorie,
            noms,
            rayon,
            garnison,
            unites,
            regiments,
            instruction,
            redemarrage,
            groupes,
            recettes,
            emploi,
            arrivages,
            escale,
            atelier,
            entretien,
            logement,
        })
    }
}

impl Catalogue {
    /// Catégories de lieux, dans l'ordre de leurs codes : celles de la chaîne, puis celles des mods.
    pub fn categories_lieux(&self) -> impl Iterator<Item = &str> {
        CATEGORIES.into_iter().chain(self.contenu.categories_lieux.iter().map(String::as_str))
    }

    /// Identifiant de la catégorie de lieux `code`.
    pub fn categorie_lieux(&self, code: u8) -> Option<&str> {
        self.categories_lieux().nth(usize::from(code))
    }

    /// Code de la catégorie de lieux `id`.
    pub fn code_categorie(&self, id: &str) -> Option<u8> {
        self.categories_lieux().position(|c| c == id).map(|k| k as u8)
    }

    /// Types de lieux.
    pub fn lieux(&self) -> &[TypeLieu] {
        &self.contenu.lieux
    }

    /// Recettes de la production.
    pub fn recettes(&self) -> &[Recette] {
        &self.contenu.recettes
    }

    /// Une recette par son indice.
    pub fn recette(&self, id: IdRecette) -> Option<&Recette> {
        self.contenu.recettes.get(usize::from(id.0))
    }

    /// Type d'un lieu, d'après sa catégorie et son nom : le même au serveur et au client. De plusieurs qui le
    /// reconnaissent, celui de la garnison la plus forte (une base navale est aussi un port), puis celui qui en
    /// reconnaît le plus long morceau (un port précis plutôt que « port de commerce »).
    pub fn type_lieu(&self, l: &Lieu) -> Option<&TypeLieu> {
        let nom = l.nom.to_lowercase();
        let ici = || self.contenu.lieux.iter().filter(|t| t.categorie == l.categorie);
        // Le premier par identifiant, à garnisons égales.
        let nommes = ici().filter_map(|t| Some((std::cmp::Reverse((t.garnison, t.reconnait(&nom)?)), t)));
        let nomme = nommes.min_by_key(|(cle, _)| *cle).map(|(_, t)| t);
        nomme.or_else(|| ici().find(|t| t.noms.is_empty()))
    }

    /// Une unité de ce type et de ce régiment compte dans la garnison d'un lieu de type `t`.
    pub fn garde(&self, t: &TypeLieu, genre: IdUnite, regiment: Option<IdRegiment>) -> bool {
        let du_regiment = match regiment {
            _ if t.regiments.is_empty() => !regiment.is_some_and(|r| self.specialise(r)),
            Some(r) => t.regiments.binary_search(&r).is_ok(),
            None => false,
        };
        let du_type = t.unites.is_empty() || t.unites.binary_search(&genre).is_ok();
        du_regiment && du_type && self.unite(genre).is_some_and(|u| u.vehicule.is_none())
    }

    /// Le régiment `r` a ses propres lieux : il ne compte dans aucun autre.
    fn specialise(&self, r: IdRegiment) -> bool {
        self.contenu.lieux.iter().any(|t| t.regiments.binary_search(&r).is_ok())
    }
}
