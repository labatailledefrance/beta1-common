//! Catalogue compilé : aller-retour, hash, refus du décodage strict.

use beta1_common::assise::Assise;
use beta1_common::catalogue::{
    Abri, Acces, AeronefInitial, ArmeDeBord, ArmeNucleaire, ArmeServie, Arrivages, Atelier, Balistique, Bassin,
    BatimentAjoute, BatimentDesigne, Batiments, CanonNaval, Cargaison, Catalogue, Categorie, Charge, ChargePont,
    Chargement, Chute, ClasseBatiment, ClasseItineraire, Commandement, ConsigneInitiale, ConstructionInitiale,
    Contenance, Contenu, Depannage, DepotInitial, Destinataire, Dotation, Echelon, Eclairage, Eclats, Ecopage,
    Ejection, Electrique, ElementFormation, ElementPlan, Elingue, Emballages, Emplacement, Emploi, Engin, EnginNeuf,
    Entretien, Escale, Essence, Extinction, Fleuve, FormationInitiale, Fret, Fusee, Gabarit, GroupeElectrogene,
    GroupeInitial, Groupes, Heliportage, Hopital, IdAeronef, IdArme, IdBombe, IdCombustible, IdCommandement,
    IdConstruction, IdFormation, IdItineraire, IdMetier, IdNavire, IdRecette, IdRegiment, IdRessource, IdTrain,
    IdUnite, IdZombie, Instruction, Inventaire, Journee, LONGUEUR_VOITURE_MAX, LargageEau, LargageFret, LienMer,
    LieuInitial, Logement, MAX_EFFECTIF_FORMATION, MAX_EQUIPAGE, MAX_POCHES, Mecanicien, Metier, ModeleEpave,
    Motorisation, MunitionArme, NavireInitial, Obstacle, Oceans, OrdreInitial, Ouvert, PartEssence, Passage, Plan,
    Plateau, PocheInitiale, PontDuGenie, PontEnvol, Porte, Poste, Propulsion, Provisions, Ravitailleur,
    RavitailleurEnVol, Recette, Redemarrage, Regiment, ReglesBatiments, ReglesColons, ReglesCrateres, ReglesEaux,
    ReglesEpaves, ReglesFeu, ReglesGravats, ReglesMarche, ReglesSante, Remise, RemiseEnRoute, Reparation, Repas,
    RoleConstruction, Saut, Scenario, SiteInitial, SnleInitial, Solidite, SousEtage, SouteVehicules, StocksLieux,
    SurchargeBatiments, SurchargeMaree, Terrassement, Textes, TirIndirect, Traitement, TraitementEau, Travaux, Treuil,
    TronconDePiste, TypeAeronef, TypeArme, TypeBombe, TypeCombustible, TypeConstruction, TypeConteneur, TypeEmballage,
    TypeEssence, TypeFormation, TypeLieu, TypeNavire, TypeOuvrage, TypePeuplement, TypeRessource, TypeTrain, TypeUnite,
    TypeZombie, UniteCompte, VoilureFixe, Voiture, VueDeNuit,
};
use beta1_common::emprise::{Emprise, genent};
use beta1_common::geo::{Pos, TileId};
use beta1_common::geodesie::Geo;
use beta1_common::lieux::{Lieu, Lieux};
use beta1_common::protocol::{Consigne, Parcours};

/// Où vont les ordres du départ.
const OUVERTURE: Pos = Pos { tile: TileId { ix: 146, iy: 6839 }, local: [20.0, 8.0] };

const YEUX: VueDeNuit = VueDeNuit { noire: 50.0, pleine_lune: 150.0 };

/// Réflexe d'abri (D-02) : autant de zombies que de membres, un seul quand la moitié est tombée.
const ABRI: Abri = Abri { menace: 1.0, rayon_menace: 60.0, pertes: 0.5, portee: 150.0 };

/// Règles des gravats (B-02).
const GRAVATS: ReglesGravats = ReglesGravats { etalement: 0.3, hauteur: 1.5, cout: 40 };
/// Règles des cratères (B-05).
const EAUX: ReglesEaux = ReglesEaux { gue: 6.0, allure: 0.4 };
const MARCHE: ReglesMarche = ReglesMarche { a_pied: 500.0, rayon: 150.0, attente: 90.0, renoncement: 120.0 };

/// Règles des épaves (B-05), avec un seul modèle.
fn epaves() -> ReglesEpaves {
    let modele = |modele: &str, poids| ModeleEpave {
        modele: modele.into(),
        longueur: 4.0,
        largeur: 1.75,
        hauteur: 1.5,
        poids,
        pieces: 1,
        unite: (poids > 5).then_some(IdUnite(2)),
    };
    ReglesEpaves {
        ecart: 40.0,
        parts: [0.3, 0.3, 0.25, 0.2, 0.05, 0.0],
        travers: 0.02,
        largeur_min: 5.0,
        libre: 1.6,
        empiete: 1.0,
        cout: 4,
        ressource: IdRessource(5),
        modeles: vec![modele("epave-citadine", 9), modele("epave-berline", 5)],
        remise: Some(RemiseEnRoute {
            part: 0.3,
            batterie: 0.6,
            cles: 0.5,
            a_sec: 0.2,
            reste: 0.8,
            degats: 0.7,
            duree: 60.0,
            duree_cles: 120.0,
            duree_batterie: 30.0,
            cables: 15.0,
        }),
    }
}
const BATIMENTS: ReglesBatiments = ReglesBatiments {
    classes: [ClasseBatiment { souffle: [0.6, 1.5, 3.0], fluence: 6.0, eclair: 0.5, feu: 15.0, effondre: true }; 7],
    ecart: 0.25,
    eventres: 0.08,
    effondres: 0.15,
    contagion: 0.08,
    ecart_contagion: 6.0,
    portee_contagion: 40.0,
    vegetation: 0.25,
    incendiaire: 0.6,
};
const CRATERES: ReglesCrateres = ReglesCrateres { profondeur: 0.4, levre: 0.1, etendue: 1.6, bande: 12.0 };
/// Règles des colons (A-15).
const COLONS: ReglesColons = ReglesColons {
    vivres: IdRessource(1),
    repas: 2.0,
    surface: 35.0,
    rayon: 1500.0,
    debit: 30.0,
    marche: 1.3,
    detour: 1.3,
    privation: 4.0,
    secours: 40.0,
    preavis: 86_400.0,
    entassement: 2.0,
    risque_entassement: 3.0,
    alerte_malades: 0.1,
    embauche: 3000.0,
    novice: 0.5,
    plein_emploi: 4.0,
    journee: Some(JOURNEE),
};
/// Trois équipes, et de quoi sortir dans la journée.
const JOURNEE: Journee = Journee {
    itineraire: IdItineraire(0),
    releves: [5.0, 13.0, 21.0],
    mairie: [8.0, 19.0],
    part_mairie: 0.3,
    attente: 600.0,
    visites: [10.0, 21.5],
    part_visites: 0.5,
    visite: 3_600.0,
};
/// Des colons à la journée `j`.
fn sortant(j: Journee) -> ReglesColons {
    ReglesColons { journee: Some(j), ..COLONS }
}
/// Ce qui abat un feuillu (B-04, G-05).
const CHUTE: Chute = Chute { seuils: [1.6, 2.0], reponse: 0.2, encombrement: 0.7 };

/// Essences et peuplements (B-04) : une forêt mixte, une lande.
fn arbres() -> (Vec<TypeEssence>, Vec<TypePeuplement>) {
    let essence = |id: &str, essence, chute| TypeEssence { id: id.into(), essence, chute };
    let conifere = Chute { seuils: [2.25, 3.3], ..CHUTE };
    let essences = vec![
        essence("buisson", Essence::Buisson, None),
        essence("conifere", Essence::Conifere, Some(conifere)),
        essence("feuillu", Essence::Feuillu, Some(CHUTE)),
    ];
    let part = |essence, part, hauteurs| PartEssence { essence, part, hauteurs };
    let foret = TypePeuplement {
        id: "foret-mixte".into(),
        vegetation: 3,
        pas: 3,
        densite: 0.72,
        rangs: false,
        sous_etage: Some(SousEtage { densite: 0.25, hauteurs: [3.0, 9.0] }),
        essences: vec![part(Essence::Conifere, 0.45, [11.0, 22.0]), part(Essence::Feuillu, 0.55, [10.0, 20.0])],
    };
    let lande = TypePeuplement {
        id: "lande".into(),
        vegetation: 6,
        densite: 0.12,
        sous_etage: None,
        essences: vec![part(Essence::Buisson, 1.0, [1.2, 3.0])],
        ..foret.clone()
    };
    (essences, vec![foret, lande])
}

/// Règles du feu (A-06) : l'eau d'un bâtiment, la tempête de feu.
const FEU: ReglesFeu = ReglesFeu {
    eau_batiment: 10.0,
    densite: 0.3,
    surface: 500_000.0,
    aspiration: 0.02,
    vent_max: 25.0,
    pente: 3.9,
    fumee: 0.025,
    prise: 0.1,
    vehicule: 6.0,
};

fn zombie(id: &str) -> TypeZombie {
    TypeZombie {
        id: id.into(),
        vitesse_errance: 0.5,
        vitesse_course: 3.0,
        ecart_vitesse: 0.18,
        ecart_direction: 0.35,
        facteur_eau: 0.4,
        periode_cap: 80,
        cos_demi_cone: 0.5,
        portee_vue: 800.0,
        portee_vue_ville: 400.0,
        bati_ville: 0.2,
        vue_de_nuit: YEUX,
        rayon_odorat: 10.0,
        perception_errance: 20,
        perception_chasse: 5,
        memoire_proie: 1200,
        rayon_relais: 2.5,
        fraicheur_alerte: 60,
        rayon_fumee: 2500.0,
        vent_fumee: 12.0,
        migration: 0.02,
        duree_attirance: 600,
        rayon_contact: 1.0,
        delai_zombification: 200,
        duree_brulure: 600,
        souffle_letal: 50.0,
        morsure_interieur: 0.2,
        coups: 1.0,
        entassement: 16.0,
        escalade: 0.25,
    }
}

fn solidite(points: f32) -> Solidite {
    Solidite { points, seuils: [10.0, 30.0], demontage: 0.5, recuperation: 0.25, feu: 5.0 }
}

/// Un incinérateur et une fosse commune (A-16).
const TRANCHEE: Terrassement = Terrassement { creuse: true, flanc: 1.0 };
const FOUR: Traitement =
    Traitement { debit: 30.0, portee: 4000.0, combustible: None, capacite: None, fumee: 1000.0, moral: 2.5 };
const FOSSE: Traitement =
    Traitement { debit: 240.0, portee: 2500.0, combustible: None, capacite: Some(800), fumee: 0.0, moral: 1.5 };

/// Installations électriques d'une base (G-04).
const GROUPE: GroupeElectrogene = GroupeElectrogene { ressource: IdRessource(2), par_heure: 8.0, rayon: 150.0 };
const PROJECTEURS: Eclairage = Eclairage { rayon: 45.0, attirance: 300.0 };
const POINT_D_EAU: TraitementEau =
    TraitementEau { brute: IdRessource(0), potable: IdRessource(2), par_heure: 1500.0, portee: 60.0, cuves: 9000.0 };

/// Un hangar de 20 m sur 10, posé par le scénario.
fn hangar_ajoute() -> BatimentAjoute {
    BatimentAjoute {
        tile: TileId { ix: 146, iy: 6839 },
        contour: vec![[0, 0], [320, 0], [320, 160], [0, 160]],
        porte: 3,
        nature: 1,
        usage: 4,
        leger: false,
        hauteur_dm: 70,
        toit_dm: 15,
        etages: 1,
        logements: 0,
        perte: 90,
    }
}

fn contenu() -> Contenu {
    Contenu {
        mods: vec![("base".into(), "0.1.0".into())],
        ressources: [
            ("aasm-hammer", UniteCompte::Piece, 340.0, 400.0),
            ("elements-beton", UniteCompte::Piece, 3500.0, 1500.0),
            ("f-34", UniteCompte::Litre, 0.8, 1.0),
            ("munition-25x137", UniteCompte::Piece, 0.5, 0.3),
            ("munition-5-56x45", UniteCompte::Piece, 0.012, 0.01),
            ("rations-de-combat", UniteCompte::Piece, 1.5, 3.0),
        ]
        .map(|(id, unite, masse, volume)| TypeRessource {
            id: id.into(),
            unite,
            masse,
            volume,
            feu: if id == "f-34" { 0.2 } else { 0.0 },
        })
        .to_vec(),
        emballages: Some(Emballages {
            caisse: TypeEmballage { masse: 30.0, volume: 60.0, contenant: None, rapidite: 2.0, debit: 5.0 },
            palette: TypeEmballage {
                masse: 1000.0,
                volume: 1500.0,
                contenant: Some(IdRessource(1)),
                rapidite: 5.0,
                debit: 10.0,
            },
            conteneur: Some(TypeConteneur { masse: 20_000.0, volume: 33_000.0, vide: IdRessource(1), debit: 30.0 }),
        }),
        zombies: vec![zombie("coureur"), zombie("ordinaire")],
        scenarios: vec![Scenario {
            id: "officiel".into(),
            graine: 2030,
            densite_zombies: 1.0,
            type_zombie: IdZombie(1),
            zones_peuplees: vec![0],
            tiles_actives: vec![TileId { ix: 146, iy: 6839 }, TileId { ix: 146, iy: 6840 }],
            sans_zombie: vec![TileId { ix: 102, iy: 6847 }],
            groupes: vec![
                GroupeInitial {
                    position: Pos { tile: TileId { ix: 146, iy: 6839 }, local: [12.5, -3.25] },
                    cap: 48,
                    membres: vec![IdUnite(0), IdUnite(1), IdUnite(1)],
                    rayon_degage: 50.0,
                    regiment: Some(IdRegiment(0)),
                    navire: None,
                },
                // Débarqués par l'EDA-R, à bord du PHA au départ.
                GroupeInitial {
                    position: Pos { tile: TileId { ix: 140, iy: 6829 }, local: [0.0, 0.0] },
                    cap: 0,
                    membres: vec![IdUnite(0)],
                    rayon_degage: 0.0,
                    regiment: None,
                    navire: Some(1),
                },
            ],
            // Une compagnie à terre, une autre à bord du PHA.
            formations: vec![
                FormationInitiale {
                    modele: IdFormation(0),
                    position: Pos { tile: TileId { ix: 146, iy: 6839 }, local: [100.0, 0.0] },
                    cap: 64,
                    rayon_degage: 200.0,
                    regiment: Some(IdRegiment(0)),
                    navire: None,
                    places: vec![(Pos { tile: TileId { ix: 146, iy: 6839 }, local: [110.0, 4.5] }, 12)],
                },
                FormationInitiale {
                    modele: IdFormation(0),
                    position: Pos { tile: TileId { ix: 140, iy: 6829 }, local: [0.0, 0.0] },
                    cap: 0,
                    rayon_degage: 0.0,
                    regiment: None,
                    navire: Some(0),
                    places: vec![],
                },
            ],
            // Le groupe naval est du régiment ; une garde, une navette, un site de corps, un circuit.
            regiments_constitues: vec![Some(IdRegiment(0))],
            ordres: vec![
                OrdreInitial { qui: Destinataire::Groupe(0), consigne: ConsigneInitiale::Poster(OUVERTURE) },
                OrdreInitial {
                    qui: Destinataire::Formation(1),
                    consigne: ConsigneInitiale::Navette { de: OUVERTURE, ressource: IdRessource(1), vers: OUVERTURE },
                },
                OrdreInitial { qui: Destinataire::Constitue(0), consigne: ConsigneInitiale::TraiterCorps(OUVERTURE) },
                OrdreInitial { qui: Destinataire::Place(0, 0), consigne: ConsigneInitiale::Poster(OUVERTURE) },
                OrdreInitial {
                    qui: Destinataire::Formation(0),
                    consigne: ConsigneInitiale::Telle(Consigne::Parcourir(Parcours {
                        points: vec![OUVERTURE, Pos { local: [40.0, 0.0], ..OUVERTURE }],
                        boucle: true,
                    })),
                },
            ],
            navires: vec![
                NavireInitial {
                    genre: IdNavire(1),
                    position: Pos { tile: TileId { ix: 140, iy: 6829 }, local: [0.0, 0.0] },
                    cap: 64,
                    porteur: None,
                    nom: "Tonnerre".into(),
                    stocks: vec![(IdRessource(0), 1200.0), (IdRessource(1), 3.5)],
                    aviation: vec![(IdRessource(2), 300_000.0)],
                    colons: 400,
                    groupe: Some(0),
                },
                NavireInitial {
                    genre: IdNavire(0),
                    position: Pos { tile: TileId { ix: 140, iy: 6829 }, local: [0.0, 0.0] },
                    cap: 64,
                    porteur: Some(0),
                    nom: String::new(),
                    stocks: vec![],
                    aviation: vec![],
                    colons: 0,
                    groupe: None,
                },
            ],
            aeronefs: vec![AeronefInitial {
                genre: IdAeronef(0),
                position: Pos { tile: TileId { ix: 103, iy: 6848 }, local: [-40.0, 120.0] },
                cap: 200,
                carburant: 1.0,
                cargaison: vec![(IdRessource(2), 800.0), (IdRessource(5), 40.0)],
                chargement: 0,
                pont: None,
                groupe: Some(1),
            }],
            depots: vec![DepotInitial {
                position: Pos { tile: TileId { ix: 103, iy: 6848 }, local: [0.0, 100.0] },
                rayon: 150.0,
                stocks: vec![(IdRessource(2), 20_000.0), (IdRessource(5), 500.0)],
            }],
            constructions: vec![
                ConstructionInitiale {
                    genre: IdConstruction(2),
                    position: Pos { tile: TileId { ix: 103, iy: 6848 }, local: [10.0, 90.0] },
                    cap: 64,
                    niveau: 0,
                },
                ConstructionInitiale {
                    genre: IdConstruction(2),
                    position: Pos { tile: TileId { ix: 103, iy: 6848 }, local: [10.0, 90.0] },
                    cap: 64,
                    niveau: 1,
                },
            ],
            stocks_lieux: vec![
                StocksLieux {
                    categorie: 9,
                    genre: None,
                    rayon: 200.0,
                    stocks: vec![(IdRessource(2), 5000.0), (IdRessource(4), 20_000.0)],
                },
                StocksLieux { categorie: 9, genre: Some(0), rayon: 0.0, stocks: vec![(IdRessource(4), 500.0)] },
                StocksLieux { categorie: 10, genre: None, rayon: 300.0, stocks: vec![(IdRessource(2), 100_000.0)] },
            ],
            snle: vec![SnleInitial { nom: "Le Triomphant".into(), missile: IdBombe(2), nombre: 16 }],
            fob: vec![SiteInitial {
                nom: "FOB Ouessant".into(),
                position: Pos { tile: TileId { ix: 102, iy: 6847 }, local: [-250.0, 40.0] },
            }],
            poches: vec![PocheInitiale {
                site: SiteInitial {
                    nom: "Mont-Saint-Michel".into(),
                    position: Pos { tile: TileId { ix: 370, iy: 6846 }, local: [12.0, -90.0] },
                },
                batiment: 240_000_123,
                survivants: 300,
                stocks: vec![(IdRessource(2), 5000.0), (IdRessource(5), 80.0)],
            }],
            // Un port de plus, et un musée, d'une catégorie ajoutée par un mod.
            lieux: [(6, "Cale du Stiff"), (14, "Musée des phares")]
                .map(|(categorie, nom)| LieuInitial {
                    categorie,
                    site: SiteInitial {
                        nom: nom.into(),
                        position: Pos { tile: TileId { ix: 103, iy: 6847 }, local: [0.0; 2] },
                    },
                })
                .to_vec(),
            batiments: Batiments {
                supprimes: vec![],
                ajoutes: vec![hangar_ajoute()],
                endommages: vec![(BatimentDesigne { tile: TileId { ix: 146, iy: 6839 }, batiment: 301_499_771 }, 255)],
            },
            refugies: [0, 3_000_000, 1_500_000, 2_000_000, 500_000, 0],
        }],
        itineraires: vec![ClasseItineraire {
            id: "camion".into(),
            masse_t: 19,
            largeur_dm: 25,
            hauteur_dm: 35,
            chenille: false,
            vmax: [90, 80, 70, 50, 30, 30, 0],
            pluie: 0.5,
            neige: 0.6,
        }],
        armes: vec![
            TypeArme {
                id: "hk416f".into(),
                munitions: vec![MunitionArme {
                    ressource: IdRessource(4),
                    rayon_effet: 0.0,
                    efficacite: 1.0,
                    obus: None,
                    incendiaire: false,
                    extinction: None,
                    vitesse: 880.0,
                }],
                portee: 250.0,
                portee_errants: 80.0,
                intervalle: 60.0 / 850.0,
                rafale: [1, 1],
                pause: [0.7, 1.7],
                chargeur: 30,
                rechargement: 3.0,
                reaction: [0.25, 1.6],
                touche_pres: 0.55,
                distance_touche: 55.0,
                touche_plancher: 0.01,
                facteur_mouvement: 0.5,
                portee_bruit: 500.0,
                tourelle: false,
                indirect: None,
                groupe_min: 1,
                servie: Some(ArmeServie { portee: 5.0, rechargement_seul: 3.0, precision_seul: 0.7 }),
                tuyaux: 0.0,
            },
            TypeArme {
                id: "m811".into(),
                munitions: vec![
                    MunitionArme {
                        ressource: IdRessource(3),
                        rayon_effet: 3.0,
                        efficacite: 1.0,
                        obus: None,
                        incendiaire: true,
                        extinction: None,
                        vitesse: 1100.0,
                    },
                    MunitionArme {
                        ressource: IdRessource(2),
                        rayon_effet: 0.0,
                        efficacite: 0.2,
                        obus: None,
                        incendiaire: false,
                        extinction: None,
                        vitesse: 1345.0,
                    },
                ],
                portee: 1500.0,
                portee_errants: 400.0,
                intervalle: 0.3,
                rafale: [3, 6],
                pause: [1.0, 2.0],
                chargeur: 150,
                rechargement: 20.0,
                reaction: [1.0, 2.0],
                touche_pres: 0.9,
                distance_touche: 400.0,
                touche_plancher: 0.05,
                facteur_mouvement: 0.3,
                portee_bruit: 2500.0,
                tourelle: true,
                indirect: None,
                groupe_min: 3,
                servie: None,
                tuyaux: 0.0,
            },
            // Artillerie : tir indirect, un obus par munition.
            TypeArme {
                id: "z-canon-155".into(),
                munitions: vec![MunitionArme {
                    ressource: IdRessource(3),
                    rayon_effet: 0.0,
                    efficacite: 1.0,
                    obus: Some(IdBombe(0)),
                    incendiaire: false,
                    extinction: None,
                    vitesse: 0.0,
                }],
                portee: 1.0,
                portee_errants: 0.0,
                intervalle: 10.0,
                rafale: [1, 1],
                pause: [10.0, 12.0],
                chargeur: 18,
                rechargement: 600.0,
                reaction: [0.0, 0.0],
                touche_pres: 0.0,
                distance_touche: 1.0,
                touche_plancher: 0.0,
                facteur_mouvement: 0.0,
                portee_bruit: 15_000.0,
                tourelle: false,
                indirect: Some(TirIndirect { portee_min: 4500.0, portee_max: 40_000.0, mise_en_batterie: 60.0 }),
                groupe_min: 1,
                servie: None,
                tuyaux: 0.0,
            },
        ],
        unites: vec![
            TypeUnite {
                id: "chef-de-groupe".into(),
                itineraire: IdItineraire(0),
                vitesse_marche: 1.4,
                vitesse_course: 3.5,
                seuil_alerte: 0.25,
                armes: vec![Dotation { arme: IdArme(0), coups: [300, 0, 0, 0], a_passer: false }],
                vehicule: None,
                sanitaire: false,
                civil: false,
                reaffectation: Some(IdUnite(1)),
                infirmier: false,
                mecanicien: None,
                guidage: 3000.0,
                reconnaissance: 0.0,
                experience: 0.3,
                inventaire: Some(Inventaire {
                    porte: Contenance { masse: 10.0, volume: 12.0 },
                    sac: Some(Contenance { masse: 30.0, volume: 60.0 }),
                    provisions: Provisions {
                        rations: 2.0,
                        eau: 4.0,
                        medicaments: 0.0,
                        materiel: 0.2,
                        piles: 0.0,
                        sacs: 0.0,
                    },
                }),
                vue_de_nuit: None,
                optique: false,
                respirateur: false,
                commandement: 0.0,
                ravitaillement: 400.0,
                abri: ABRI,
            },
            TypeUnite {
                id: "fusilier".into(),
                itineraire: IdItineraire(0),
                vitesse_marche: 1.4,
                vitesse_course: 3.5,
                seuil_alerte: 0.25,
                armes: vec![],
                vehicule: None,
                sanitaire: true,
                civil: false,
                reaffectation: None,
                infirmier: true,
                mecanicien: Some(Mecanicien { portee: 40.0, gain: 0.25, equipe: 4 }),
                guidage: 0.0,
                reconnaissance: 2000.0,
                experience: 0.0,
                inventaire: Some(Inventaire {
                    porte: Contenance { masse: 10.0, volume: 12.0 },
                    sac: None,
                    provisions: Provisions { rations: 1.0, piles: 1.0, sacs: 1.0, ..Provisions::default() },
                }),
                vue_de_nuit: Some(YEUX),
                optique: true,
                respirateur: false,
                commandement: 0.0,
                ravitaillement: 400.0,
                abri: ABRI,
            },
            TypeUnite {
                id: "vbci".into(),
                itineraire: IdItineraire(0),
                vitesse_marche: 8.0,
                vitesse_course: 25.0,
                seuil_alerte: 0.25,
                armes: vec![
                    Dotation { arme: IdArme(1), coups: [400, 50, 0, 0], a_passer: false },
                    Dotation { arme: IdArme(0), coups: [0; 4], a_passer: false },
                ],
                vehicule: Some(Motorisation {
                    places: 9,
                    conducteur: true,
                    soins: false,
                    ouvert: Some(Ouvert { equipage: 0 }),
                    tireurs: 2,
                    carburant: IdRessource(2),
                    secours: Some(IdRessource(1)),
                    reservoir: 500.0,
                    consommation: 0.005,
                    debit_plein: 1.0,
                    portee_bruit: 800.0,
                    ecart: 10.0,
                    longueur: 7.6,
                    largeur: 3.0,
                    masse: 28_000.0,
                    vitesse_tourelle: 0.8,
                    seuil_alerte: 0.25,
                    souffle: [15.0, 40.0],
                    gue: 1.2,
                    fret: Some(Fret { masse: 2000.0, volume: 6000.0, citerne: 0.0, debit: 50.0, levage: 90.0 }),
                    dotation: vec![(IdRessource(1), 2.0)],
                    depannage: Some(Depannage {
                        classes: vec![IdItineraire(0)],
                        vitesse: 11.0,
                        attelage: 60.0,
                        plateau: Some(Plateau { charge: IdItineraire(0), recul: 3.5, hauteur: 1.1 }),
                    }),
                    travaux: Some(Travaux { bras: 10, consommation: 0.005 }),
                    reparation: Reparation {
                        cout: vec![(IdRessource(0), 4.0), (IdRessource(1), 800.0)],
                        duree: 1800.0,
                    },
                }),
                sanitaire: false,
                civil: false,
                reaffectation: None,
                infirmier: false,
                mecanicien: None,
                guidage: 0.0,
                reconnaissance: 0.0,
                experience: 0.0,
                inventaire: None,
                vue_de_nuit: None,
                optique: false,
                respirateur: false,
                commandement: 0.0,
                ravitaillement: 400.0,
                abri: ABRI,
            },
        ],
        bombes: vec![
            TypeBombe {
                id: "aasm-hammer".into(),
                munition: IdRessource(0),
                portee_largage: 5000.0,
                vitesse: 250.0,
                precision: 10.0,
                ecart_sans_guidage: 30.0,
                tous_temps: false,
                charge: Charge {
                    rendement: 100.0,
                    hauteur: 0.0,
                    bruit: 8000.0,
                    eclats: Some(Eclats { rayon: 80.0, tete: 0.3 }),
                    incendiaire: Some(60.0),
                    cratere: Some(3.7),
                    nucleaire: false,
                },
                nucleaire: None,
                eau: None,
                fusee: None,
            },
            TypeBombe {
                id: "asmp-a".into(),
                munition: IdRessource(0),
                portee_largage: 300_000.0,
                vitesse: 1000.0,
                precision: 50.0,
                ecart_sans_guidage: 50.0,
                tous_temps: true,
                charge: Charge {
                    rendement: 3.0e8,
                    hauteur: 1500.0,
                    bruit: 60_000.0,
                    eclats: None,
                    incendiaire: None,
                    cratere: None,
                    nucleaire: true,
                },
                nucleaire: Some(ArmeNucleaire { tetes: 1, balistique: None }),
                eau: None,
                fusee: None,
            },
            TypeBombe {
                id: "m51".into(),
                munition: IdRessource(0),
                portee_largage: 1.0,
                vitesse: 1.0,
                precision: 100.0,
                ecart_sans_guidage: 100.0,
                tous_temps: true,
                charge: Charge {
                    rendement: 1.0e8,
                    hauteur: 1000.0,
                    bruit: 50_000.0,
                    eclats: None,
                    incendiaire: None,
                    cratere: None,
                    nucleaire: true,
                },
                nucleaire: Some(ArmeNucleaire {
                    tetes: 10,
                    balistique: Some(Balistique { transmission: 300.0, vol: 1200.0, ecart_tetes: 2.0 }),
                }),
                eau: None,
                fusee: None,
            },
        ],
        combustibles: vec![
            TypeCombustible {
                id: "foret-feuillus".into(),
                vegetation: 1,
                vitesse: 0.02,
                duree: 900.0,
                facteur_vent: 0.2,
                humidite_extinction: 85.0,
                seuils_allumage: [4.5, 5.1],
            },
            TypeCombustible {
                id: "lande".into(),
                vegetation: 6,
                vitesse: 0.06,
                duree: 120.0,
                facteur_vent: 0.25,
                humidite_extinction: 90.0,
                seuils_allumage: [6.7, 7.6],
            },
        ],
        essences: arbres().0,
        peuplements: arbres().1,
        ouvrages: vec![
            TypeOuvrage { id: "passerelle".into(), charge: 0.0, seuils: [10.0, 30.0] },
            TypeOuvrage { id: "pont".into(), charge: 12.0, seuils: [40.0, 120.0] },
        ],
        aeronefs: vec![
            TypeAeronef {
                id: "nh90-caiman-tth".into(),
                vitesse: 72.0,
                vitesse_verticale: 7.5,
                hauteur_croisiere: 150.0,
                longueur: 16.1,
                envergure: 16.3,
                places: 20,
                carburant: IdRessource(2),
                secours: Some(IdRessource(1)),
                reservoir: 2500.0,
                consommation: 0.2,
                debit_plein: 3.0,
                portee_bruit: 2000.0,
                voilure_fixe: None,
                chargements: vec![],
                fret: Some(Fret { masse: 4000.0, volume: 10_000.0, citerne: 0.0, debit: 40.0, levage: 0.0 }),
                largage: Some(LargageFret {
                    plateforme: IdConstruction(0),
                    charge: 1000.0,
                    hauteur: 300.0,
                    descente: 7.0,
                    intervalle: 60.0,
                }),
                ecopage: None,
                soute: None,
                saut: Some(Saut { hauteur: 300.0, descente: 6.0, intervalle: 25.0 }),
                ejection: None,
                entretien: Some(Entretien {
                    intervalle: 36_000.0,
                    travail: Reparation { cout: vec![(IdRessource(2), 40.0)], duree: 7200.0 },
                }),
                treuil: Some(Treuil { hauteur: 30.0, montee: 30.0, descente: 5.0 }),
                elingue: Some(Elingue { masse: 4000.0, longueur: 12.0, vitesse: 45.0 }),
                heliportage: Some(Heliportage { chargement: 60.0 }),
                ravitailleur: None,
                perche: true,
                catapulte: false,
                guidage: 0.0,
                plafond: 0.0,
                reconnaissance: 0.0,
                armes: [1.57, -1.57]
                    .map(|axe| ArmeDeBord {
                        dotation: Dotation { arme: IdArme(0), coups: [600, 0, 0, 0], a_passer: false },
                        axe,
                        ouverture: 1.0,
                    })
                    .to_vec(),
                vue_de_nuit: Some(YEUX),
                souffle: [1.5, 4.0],
                reparation: Reparation { cout: vec![(IdRessource(2), 90.0)], duree: 172_800.0 },
            },
            TypeAeronef {
                id: "rafale-c-aasm".into(),
                vitesse: 250.0,
                vitesse_verticale: 50.0,
                hauteur_croisiere: 6000.0,
                longueur: 15.3,
                envergure: 10.9,
                places: 0,
                carburant: IdRessource(2),
                secours: None,
                reservoir: 5900.0,
                consommation: 1.5,
                debit_plein: 20.0,
                portee_bruit: 10_000.0,
                voilure_fixe: Some(VoilureFixe {
                    vitesse_min: 75.0,
                    roulage: 600.0,
                    virage: 0.2,
                    vitesse_roulage: 8.0,
                    portee_bruit: 15_000.0,
                    gabarit: Gabarit::Chasseur,
                    embarque: true,
                    sommaire: true,
                }),
                chargements: vec![
                    Chargement { id: "aasm".into(), bombe: Some(IdBombe(0)), nombre: 6 },
                    Chargement { id: "asmp-a".into(), bombe: Some(IdBombe(1)), nombre: 1 },
                ],
                fret: None,
                largage: None,
                ecopage: None,
                soute: Some(SouteVehicules { masse: 37_000.0, longueur: 17.7, largeur: 4.0 }),
                saut: None,
                ejection: Some(Ejection { equipage: vec![IdUnite(0)], hauteur: 600.0, descente: 6.0 }),
                entretien: None,
                treuil: None,
                elingue: None,
                heliportage: None,
                ravitailleur: Some(RavitailleurEnVol { tuyaux: 2, debit: 20.0 }),
                perche: false,
                catapulte: false,
                guidage: 8000.0,
                plafond: 600.0,
                reconnaissance: 3000.0,
                armes: vec![],
                vue_de_nuit: None,
                souffle: [2.0, 5.0],
                reparation: Reparation { cout: vec![], duree: 60.0 },
            },
        ],
        navires: vec![
            TypeNavire {
                id: "eda-r".into(),
                vitesse: 9.0,
                virage: 0.1,
                tirant_eau: 1.3,
                longueur: 30.0,
                largeur: 12.8,
                passagers: 30,
                colons: 0,
                vehicules: 4,
                embarcations: 0,
                lits: 0,
                embarcation: true,
                portee_bruit: 1500.0,
                chargement: 300.0,
                charge: 80_000.0,
                cargaison: Cargaison::Mixte,
                pont: None,
                mer: 2.0,
                propulsion: None,
                canon: None,
                armes: vec![],
                hauteur_tir: 0.0,
                ravitailleur: None,
                souffle: [5.0, 12.0],
                allure_avarie: 0.5,
                reparation: Reparation { cout: vec![], duree: 86_400.0 },
            },
            TypeNavire {
                id: "pha-mistral".into(),
                vitesse: 9.0,
                virage: 0.02,
                tirant_eau: 6.3,
                longueur: 199.0,
                largeur: 32.0,
                passagers: 450,
                colons: 400,
                vehicules: 40,
                embarcations: 2,
                lits: 69,
                embarcation: false,
                portee_bruit: 3000.0,
                chargement: 0.0,
                charge: 0.0,
                cargaison: Cargaison::Liquide,
                pont: Some(PontEnvol { hauteur: 15.6, spots: vec![[-80.0, 8.0], [70.0, 8.0]], avions: true }),
                mer: 4.0,
                propulsion: Some(Propulsion {
                    carburant: IdRessource(2),
                    reservoir: 1e6,
                    consommation: 0.05,
                    seuil_bas: 0.25,
                }),
                canon: Some(CanonNaval { arme: IdArme(2), dotation: 80 }),
                armes: vec![ArmeDeBord {
                    dotation: Dotation { arme: IdArme(0), coups: [600, 0, 0, 0], a_passer: false },
                    axe: 3.0,
                    ouverture: 1.2,
                }],
                hauteur_tir: 18.0,
                ravitailleur: Some(Ravitailleur { portee: 1500.0, debit: 100.0 }),
                souffle: [5.0, 12.0],
                allure_avarie: 0.5,
                reparation: Reparation { cout: vec![(IdRessource(1), 500.0)], duree: 86_400.0 },
            },
        ],
        trains: vec![train("train-de-fret", 2, 1.2e6, 0.1), train("train-de-passagers", 480, 0.0, 0.1)],
        constructions: vec![
            TypeConstruction {
                id: "bremer".into(),
                categorie: Categorie::Defenses,
                longueur: 1.2,
                largeur: 2.5,
                hauteur: 3.6,
                niveaux: 1,
                cout: vec![(IdRessource(1), 1.0)],
                batisseurs: vec![IdUnite(0), IdUnite(1)],
                regiments: vec![],
                batisseurs_min: 2,
                levage: false,
                duree: 600.0,
                remblai: 240.0,
                portee_materiaux: 300.0,
                franchissable: false,
                terrassement: Some(TRANCHEE),
                pont: None,
                piste: None,
                emplacement: None,
                hopital: None,
                logement: None,
                atelier: None,
                poste: Some(Poste { places: 4, hauteur: 3.0 }),
                electrique: Some(Electrique::Eclairage(PROJECTEURS)),
                traitement: None,
                remise: None,
                solidite: solidite(60_000.0),
                obstacle: Obstacle { cout: 200, traversee: None, porte: true },
                depot: None,
            },
            TypeConstruction {
                id: "emplacement-avion".into(),
                categorie: Categorie::Soutien,
                longueur: 25.0,
                largeur: 25.0,
                hauteur: 0.1,
                niveaux: 1,
                cout: vec![(IdRessource(1), 2.0)],
                batisseurs: vec![IdUnite(1)],
                regiments: vec![],
                batisseurs_min: 2,
                levage: false,
                duree: 1800.0,
                remblai: 240.0,
                portee_materiaux: 0.0,
                franchissable: true,
                terrassement: None,
                pont: None,
                piste: Some(TronconDePiste { denivele: 1.5 }),
                emplacement: Some(Emplacement { portee: 300.0, gabarit: Gabarit::GrosPorteur }),
                hopital: Some(Hopital { lits: 4, rayon: 40.0 }),
                logement: Some(Logement { places: 12, rayon: 15.0 }),
                atelier: Some(Atelier { postes: 2, rayon: 25.0 }),
                poste: None,
                electrique: Some(Electrique::Eau(POINT_D_EAU)),
                traitement: Some(Traitement { combustible: Some((IdRessource(1), 0.5)), ..FOUR }),
                remise: Some(Remise::Pont),
                solidite: solidite(5000.0),
                obstacle: Obstacle { cout: 0, traversee: Some(1.0), porte: false },
                depot: Some(40.0),
            },
            TypeConstruction {
                id: "hesco".into(),
                categorie: Categorie::Defenses,
                longueur: 1.06,
                largeur: 1.06,
                hauteur: 1.37,
                niveaux: 2,
                cout: vec![],
                batisseurs: vec![IdUnite(1), IdUnite(2)],
                regiments: vec![],
                batisseurs_min: 1,
                levage: true,
                duree: 900.0,
                remblai: 240.0,
                portee_materiaux: 50.0,
                franchissable: false,
                terrassement: None,
                pont: None,
                piste: None,
                emplacement: None,
                hopital: None,
                logement: None,
                atelier: None,
                poste: None,
                electrique: Some(Electrique::Groupe(GROUPE)),
                traitement: Some(FOSSE),
                remise: None,
                solidite: solidite(20_000.0),
                obstacle: Obstacle { cout: 4, traversee: Some(0.2), porte: false },
                depot: None,
            },
        ],
        plans: vec![Plan {
            id: "poste-de-combat".into(),
            elements: vec![
                ElementPlan { genre: IdConstruction(2), decalage: [0.0, 0.0], cap: 0, niveau: 0 },
                ElementPlan { genre: IdConstruction(2), decalage: [0.0, 0.0], cap: 0, niveau: 1 },
                ElementPlan { genre: IdConstruction(0), decalage: [3.0, -1.5], cap: 64, niveau: 0 },
            ],
        }],
        surcharges_marees: vec![SurchargeMaree {
            id: "rade-de-brest".into(),
            source: TileId { ix: 124, iy: 6830 },
            tiles: vec![TileId { ix: 143, iy: 6830 }, TileId { ix: 143, iy: 6831 }, TileId { ix: 144, iy: 6830 }],
        }],
        fleuves: vec![Fleuve {
            id: "loire".into(),
            profondeur: 800,
            tiles: vec![TileId { ix: 310, iy: 6700 }, TileId { ix: 311, iy: 6700 }],
        }],
        surcharges_batiments: vec![SurchargeBatiments {
            id: "monuments".into(),
            batiments: Batiments {
                supprimes: vec![
                    BatimentDesigne { tile: TileId { ix: 146, iy: 6839 }, batiment: 12 },
                    BatimentDesigne { tile: TileId { ix: 146, iy: 6839 }, batiment: 301_499_770 },
                ],
                ..Batiments::default()
            },
        }],
        charges_ponts: vec![
            ChargePont { pont: 23_279_418, charge_t: 4 },
            ChargePont { pont: 83_297_306, charge_t: 120 },
        ],
        commandements: vec![
            Commandement { id: "blb-6".into(), parent: Some(IdCommandement(1)), rang: 2 },
            Commandement { id: "terre".into(), parent: None, rang: 0 },
        ],
        regiments: vec![Regiment {
            id: "legion-2e-rei".into(),
            moral: 0.5,
            debandade: 0.25,
            commandement: Some(IdCommandement(0)),
        }],
        // Compagnie : un chef, trois sections de trois groupes de trois (28 unités).
        formations: vec![
            TypeFormation {
                id: "compagnie".into(),
                echelon: Echelon::Compagnie,
                membres: vec![IdUnite(0)],
                elements: vec![ElementFormation { modele: IdFormation(2), nombre: 3 }],
                ecart: 150.0,
                numerotee: true,
                instruction: None,
            },
            TypeFormation {
                id: "groupe-de-combat".into(),
                echelon: Echelon::Groupe,
                membres: vec![IdUnite(0), IdUnite(1), IdUnite(1)],
                elements: vec![],
                ecart: 10.0,
                numerotee: true,
                instruction: Some(Instruction {
                    duree: 86_400.0,
                    experience: 0.25,
                    depuis: vec![IdUnite(0), IdUnite(1)],
                }),
            },
            TypeFormation {
                id: "section".into(),
                echelon: Echelon::Section,
                membres: vec![],
                elements: vec![ElementFormation { modele: IdFormation(1), nombre: 3 }],
                ecart: 40.0,
                numerotee: true,
                instruction: None,
            },
        ],
        feu: Some(FEU),
        batiments: Some(BATIMENTS),
        gravats: Some(GRAVATS),
        crateres: Some(CRATERES),
        eaux: Some(EAUX),
        epaves: Some(epaves()),
        marche: Some(MARCHE),
        colons: Some(COLONS),
        oceans: Some(oceans()),
        // Un port, plus gardé s'il est de commerce, tenu par la légion seule ; un camp d'entraînement.
        // Une raffinerie, une cartoucherie.
        recettes: vec![
            Recette {
                id: "cartouches".into(),
                intrants: vec![(IdRessource(3), 2.0), (IdRessource(4), 1.0)],
                produits: vec![(IdRessource(5), 100.0)],
                engin: None,
                duree: 60.0,
            },
            Recette {
                id: "raffinage".into(),
                intrants: vec![(IdRessource(0), 1e5)],
                produits: vec![(IdRessource(1), 4e4), (IdRessource(2), 5e4)],
                engin: None,
                duree: 3600.0,
            },
        ],
        metiers: vec![Metier { id: "chimiste".into(), part: 0.25 }, Metier { id: "soudeur".into(), part: 0.5 }],
        categories_lieux: vec!["musees".into()],
        lieux: vec![
            TypeLieu {
                id: "camp".into(),
                categorie: 9,
                noms: vec![],
                rayon: 1500.0,
                garnison: 10,
                unites: vec![IdUnite(1)],
                regiments: vec![],
                instruction: true,
                redemarrage: None,
                groupes: Some(Groupes { ressource: IdRessource(2), par_heure: 20.0 }),
                recettes: vec![IdRecette(0), IdRecette(1)],
                emploi: Some(Emploi { postes: 400, metier: IdMetier(1) }),
                arrivages: None,
                escale: None,
                atelier: Some(Atelier { postes: 4, rayon: 500.0 }),
                entretien: true,
                logement: 1000,
            },
            // Une centrale, à redémarrer.
            TypeLieu {
                id: "cnpe".into(),
                categorie: 2,
                noms: vec![],
                rayon: 1000.0,
                garnison: 100,
                unites: vec![IdUnite(1)],
                regiments: vec![],
                instruction: false,
                redemarrage: Some(Redemarrage { ressource: IdRessource(2), quantite: 4e4, duree: 7200.0 }),
                groupes: None,
                recettes: vec![],
                emploi: None,
                arrivages: None,
                escale: None,
                atelier: None,
                entretien: false,
                logement: 0,
            },
            TypeLieu {
                id: "grand-port".into(),
                categorie: 6,
                noms: vec!["naval".into(), "port de commerce".into()],
                rayon: 500.0,
                garnison: 100,
                unites: vec![],
                regiments: vec![IdRegiment(0)],
                instruction: false,
                redemarrage: None,
                groupes: None,
                recettes: vec![],
                emploi: None,
                arrivages: Some(Arrivages { periode: 1.2e6, stocks: vec![(IdRessource(2), 5e5)] }),
                escale: Some(Escale {
                    portee: 3000.0,
                    debit: 100.0,
                    levage: 150.0,
                    passages: 60.0,
                    rail: false,
                    bassin: Some(BASSIN),
                }),
                atelier: None,
                entretien: false,
                logement: 0,
            },
            TypeLieu {
                id: "port".into(),
                categorie: 6,
                noms: vec![],
                rayon: 300.0,
                garnison: 10,
                unites: vec![],
                regiments: vec![IdRegiment(0)],
                instruction: false,
                redemarrage: None,
                groupes: None,
                recettes: vec![],
                emploi: None,
                arrivages: None,
                escale: None,
                atelier: None,
                entretien: false,
                logement: 0,
            },
            // Un port précis, aussi gardé que le grand port dont il a le nom.
            TypeLieu {
                id: "port-d-outre-mer".into(),
                categorie: 6,
                noms: vec!["port de commerce de jarry".into()],
                rayon: 500.0,
                garnison: 100,
                unites: vec![],
                regiments: vec![IdRegiment(0)],
                instruction: false,
                redemarrage: None,
                groupes: None,
                recettes: vec![],
                emploi: None,
                arrivages: None,
                escale: None,
                atelier: None,
                entretien: false,
                logement: 0,
            },
        ],
        sante: Some(ReglesSante { eau: IdRessource(2), ..ReglesSante::uniformes(IdRessource(5), 0.5) }),
        textes: vec![Textes { module: "base".into(), chemin: "locales/fr/base.ftl".into(), source: "a = b\n".into() }],
    }
}

/// L'Iroise, les Antilles, et le cap entre elles.
fn oceans() -> Oceans {
    let passage = |id: &str, lat, lon, porte| Passage { id: id.into(), geo: Geo { lat, lon }, porte };
    let passages = vec![
        passage("antilles", 16.7, -60.4, Some(Porte { zone: 1, bassin: 0 })),
        passage("cap", 36.0, -9.5, None),
        passage("iroise", 48.35, -5.9, Some(Porte { zone: 0, bassin: 0 })),
    ];
    let lien = |a, b, vitesse| LienMer { entre: [a, b], vitesse };
    Oceans::new(passages, vec![lien(0, 1, None), lien(1, 2, Some(4.0))]).unwrap()
}

#[test]
fn civils_et_leurs_repas() {
    let civils = |rangs: &[usize]| {
        let mut c = Contenu { colons: Some(ReglesColons { vivres: IdRessource(5), ..COLONS }), ..contenu() };
        rangs.iter().for_each(|&k| c.unites[k].civil = true);
        Catalogue::decode(Catalogue::new(c).unwrap().octets()).unwrap()
    };
    let c = civils(&[]);
    let [groupe, section] = ["groupe-de-combat", "section"].map(|id| c.id_formation(id).unwrap());
    assert_eq!(c.repas(&c.unites()[1]), Some(Repas { ressource: IdRessource(5), quantite: 1.0 }));
    assert!(!c.civile(section));
    // Un seul militaire, et la formation ne se lève pas parmi les colons.
    let c = civils(&[1]);
    assert!(!c.civile(groupe) && !c.civile(section) && !c.civile(IdFormation(99)));
    let c = civils(&[0, 1]);
    assert!(c.civile(groupe) && c.civile(section));
    // Un civil mange les vivres des colons, par leur repas.
    let repas = c.repas(&c.unites()[1]).unwrap();
    assert_eq!(repas, Repas { ressource: IdRessource(5), quantite: COLONS.repas });
    let provisions = Provisions { rations: 3.0, eau: 1.0, ..Provisions::default() };
    let [vivres, eau, ..] = provisions.par_ressource(c.sante().unwrap(), repas);
    assert_eq!((vivres, eau), ((IdRessource(5), 3.0 * COLONS.repas), (IdRessource(2), 1.0)));
}

#[test]
fn instruction_dans_un_camp() {
    let c = Catalogue::new(contenu()).unwrap();
    let groupe = c.formation(c.id_formation("groupe-de-combat").unwrap()).unwrap();
    let i = groupe.instruction.as_ref().unwrap();
    assert!(i.admet(IdUnite(1), 0.25) && !i.admet(IdUnite(1), 0.24) && !i.admet(IdUnite(2), 1.0));
}

#[test]
fn types_de_lieux_et_leurs_gardes() {
    let c = Catalogue::new(contenu()).unwrap();
    let type_de = |categorie, nom: &str| {
        let l = Lieu { categorie, pos: Pos::new(141, 6829, 0.0, 0.0), nom: nom.into() };
        c.type_lieu(&l).map(|t| t.id.as_str())
    };
    // Reconnu par un morceau de son nom, sans égard aux capitales ; sinon, le type courant de la catégorie.
    assert_eq!(type_de(6, "Port de Commerce de Redon"), Some("grand-port"));
    assert_eq!((type_de(6, "Porspaul"), type_de(6, "")), (Some("port"), Some("port")));
    // De deux types aussi gardés, celui qui en reconnaît le plus.
    assert_eq!(type_de(6, "Port de commerce de Jarry"), Some("port-d-outre-mer"));
    assert_eq!((type_de(9, "Camp de Canjuers"), type_de(12, "Hôpital")), (Some("camp"), None));
    // Un port : son régiment, de tout métier, à pied. Ce régiment ne compte dans aucun autre lieu.
    let [camp, port] = [&c.lieux()[0], &c.lieux()[3]];
    let (chef, fusilier, vbci) = (IdUnite(0), IdUnite(1), IdUnite(2));
    let legion = Some(IdRegiment(0));
    assert!(c.garde(port, chef, legion) && c.garde(port, fusilier, legion));
    assert!(!c.garde(port, fusilier, None) && !c.garde(port, vbci, legion));
    assert!(c.garde(camp, fusilier, None) && !c.garde(camp, chef, None) && !c.garde(camp, fusilier, legion));
}

/// Une catégorie d'un mod suit celles de la chaîne ; ses lieux ont un type comme les autres.
#[test]
fn un_mod_ajoute_une_categorie_de_lieux() {
    let mut x = contenu();
    x.lieux.insert(1, TypeLieu { id: "campus".into(), categorie: 14, ..x.lieux[3].clone() });
    let c = Catalogue::new(x).unwrap();
    assert_eq!((c.code_categorie("ctm"), c.code_categorie("musees"), c.code_categorie("x")), (Some(0), Some(14), None));
    assert_eq!(
        (c.categorie_lieux(6), c.categorie_lieux(14), c.categorie_lieux(15)),
        (Some("ports"), Some("musees"), None)
    );
    let poses = c.scenarios()[0].lieux();
    assert_eq!(poses.iter().map(|l| l.categorie).collect::<Vec<_>>(), [1, 8, 6, 14]);
    assert_eq!(c.type_lieu(&poses[3]).map(|t| t.id.as_str()), Some("campus"));
    let carte = Lieux::new(vec![Lieu { nom: "Brest".into(), ..poses[2].clone() }]).and_then(|l| l.avec_scenario(poses));
    let noms = carte.map(|l| l.lieux().iter().map(|x| x.nom.clone()).collect::<Vec<_>>());
    let voulus = ["FOB Ouessant", "Brest", "Cale du Stiff", "Mont-Saint-Michel", "Musée des phares"];
    assert_eq!(noms, Ok(voulus.map(String::from).to_vec()));
}

#[test]
fn seule_une_centrale_se_redemarre() {
    let avec = |k: usize, f: &dyn Fn(&mut TypeLieu)| {
        let mut c = contenu();
        f(&mut c.lieux[k]);
        Catalogue::new(c).is_ok()
    };
    let r = Redemarrage { ressource: IdRessource(2), quantite: 1.0, duree: 1.0 };
    assert!(avec(1, &|t| t.redemarrage = Some(r)));
    // Pas un port ; ni sans carburant, ni en un instant ; une ressource du catalogue.
    assert!(!avec(3, &|t| t.redemarrage = Some(r)));
    assert!(!avec(1, &|t| t.redemarrage = Some(Redemarrage { quantite: 0.0, ..r })));
    assert!(!avec(1, &|t| t.redemarrage = Some(Redemarrage { duree: f32::NAN, ..r })));
    assert!(!avec(1, &|t| t.redemarrage = Some(Redemarrage { ressource: IdRessource(99), ..r })));
    assert!(!avec(0, &|t| t.groupes = Some(Groupes { ressource: IdRessource(2), par_heure: -1.0 })));
    // Une base navale a son port, comme les ports ; on y mouille à une distance, et on y charge à un débit.
    let e = Escale { portee: 3000.0, debit: 100.0, levage: 0.0, passages: 60.0, rail: false, bassin: None };
    assert!(avec(0, &|t| t.escale = Some(e)));
    assert!(avec(3, &|t| t.escale = Some(Escale { rail: true, ..e })));
    assert!(!avec(3, &|t| t.escale = Some(Escale { portee: 0.0, ..e })));
    assert!(!avec(3, &|t| t.escale = Some(Escale { debit: f32::INFINITY, ..e })));
    assert!(!avec(3, &|t| t.escale = Some(Escale { passages: 0.0, ..e })));
    assert!(!avec(3, &|t| t.escale = Some(Escale { levage: -1.0, ..e })));
    let bassin = |b| Some(Escale { bassin: Some(b), ..e });
    assert!(avec(3, &|t| t.escale = bassin(BASSIN)));
    assert!(!avec(3, &|t| t.escale = bassin(Bassin { longueur: 0.0, ..BASSIN })));
    assert!(!avec(3, &|t| t.escale = bassin(Bassin { chalands: 1.5, ..BASSIN })));
}

/// Quais d'un petit port.
const BASSIN: Bassin = Bassin { longueur: 90.0, tirant: 3.0, chalands: 0.5 };

#[test]
fn a_quai_selon_la_longueur_et_la_maree() {
    let c = Catalogue::new(contenu()).unwrap();
    let navire = |longueur, tirant_eau| TypeNavire { longueur, tirant_eau, ..c.navires()[0].clone() };
    let e = Escale { portee: 3000.0, debit: 100.0, levage: 0.0, passages: 60.0, rail: false, bassin: Some(BASSIN) };
    let (court, profond, long) = (navire(60.0, 2.5), navire(90.0, 5.0), navire(199.0, 2.0));
    assert_eq!(e.acces(&court, 0.0), Acces::AQuai);
    assert_eq!((e.acces(&profond, 1.9), e.acces(&profond, 2.0)), (Acces::TropProfond, Acces::AQuai));
    assert_eq!(e.acces(&long, 10.0), Acces::TropLong);
    assert_eq!((e.part(Acces::AQuai), e.part(Acces::TropLong), e.part(Acces::TropProfond)), (1.0, 0.5, 0.5));
    // Sans bassin, aucune limite.
    let sans = Escale { bassin: None, ..e };
    assert_eq!((sans.acces(&long, 0.0), sans.part(Acces::TropLong)), (Acces::AQuai, 1.0));
}

#[test]
fn cales_des_navires() {
    let avec = |k: usize, f: &dyn Fn(&mut TypeNavire)| {
        let mut c = contenu();
        f(&mut c.navires[k]);
        Catalogue::new(c).is_ok()
    };
    // Tout navire peut avoir des cales ; seul un engin de débarquement charge bord à bord.
    assert!(avec(1, &|t| t.charge = 7e6) && !avec(1, &|t| t.charge = -1.0));
    assert!(!avec(1, &|t| t.chargement = 300.0));
}

#[test]
fn armes_de_bord_des_navires() {
    let avec = |k: usize, f: &dyn Fn(&mut TypeNavire)| {
        let mut c = contenu();
        f(&mut c.navires[k]);
        Catalogue::new(c).is_ok()
    };
    // Des armes ont une hauteur, sans arme il n'y en a pas ; un secteur ne dépasse pas le tour.
    assert!(!avec(1, &|t| t.hauteur_tir = 0.0) && !avec(1, &|t| t.hauteur_tir = 300.0));
    assert!(!avec(0, &|t| t.hauteur_tir = 5.0));
    assert!(!avec(1, &|t| t.armes[0].ouverture = 4.0) && !avec(1, &|t| t.armes[0].axe = -4.0));
    assert!(!avec(1, &|t| t.armes[0].dotation.arme = IdArme(999)));
    assert!(avec(1, &|t| (t.armes, t.hauteur_tir) = (vec![], 0.0)));
}

/// Train d'une locomotive et de deux voitures.
fn train(id: &str, passagers: u16, charge: f32, part_des_gares: f32) -> TypeTrain {
    let voiture = |modele: &str, longueur| Voiture { modele: modele.into(), longueur };
    TypeTrain {
        id: id.into(),
        vitesse: 27.8,
        acceleration: 0.3,
        voitures: vec![
            voiture("locomotive-electrique", 19.0),
            voiture("wagon-plat", 19.9),
            voiture("wagon-plat", 19.9),
        ],
        passagers,
        vehicules: 4,
        charge,
        portee_bruit: 1500.0,
        part_des_gares,
        seuils: [10.0, 30.0],
    }
}

#[test]
fn trains_et_voies() {
    let c = Catalogue::new(contenu()).unwrap();
    assert_eq!(c.trains().len(), 2);
    assert!((c.train(IdTrain(0)).unwrap().longueur() - 58.8).abs() < 1e-3);
    assert!(c.train(IdTrain(2)).is_none());
    let avec = |f: &dyn Fn(&mut Contenu)| {
        let mut c = contenu();
        f(&mut c);
        Catalogue::new(c).is_ok()
    };
    // Il faut une voiture, un conducteur, et pas plus de trains que de gares.
    assert!(!avec(&|c| c.trains[0].voitures.clear()));
    assert!(!avec(&|c| c.trains[0].voitures[1].longueur = LONGUEUR_VOITURE_MAX + 1.0));
    assert!(!avec(&|c| c.trains[0].voitures[1].modele = "Wagon plat".into()));
    assert!(!avec(&|c| c.trains[0].passagers = 0));
    assert!(avec(&|c| c.trains[1].part_des_gares = 0.9) && !avec(&|c| c.trains[1].part_des_gares = 0.95));
    assert!(!avec(&|c| c.trains[0].seuils = [30.0, 10.0]));
    // Une voie n'est réparée que par son régiment, qui est au catalogue.
    let reserver = |regiments: Vec<IdRegiment>| {
        avec(&move |c| {
            c.constructions[0].remise = Some(Remise::Voie);
            c.constructions[0].regiments = regiments.clone();
        })
    };
    assert!(reserver(vec![IdRegiment(0)]) && !reserver(vec![IdRegiment(1)]));
    assert!(!reserver(vec![IdRegiment(0), IdRegiment(0)]));
    let mur = &c.constructions()[0];
    let reserve = TypeConstruction { regiments: vec![IdRegiment(0)], ..mur.clone() };
    assert!(mur.batie_par(IdUnite(1), None) && !mur.batie_par(IdUnite(2), None));
    assert!(reserve.batie_par(IdUnite(1), Some(IdRegiment(0))) && !reserve.batie_par(IdUnite(1), None));
    // Ce qui se lève demande un engin parmi ses bâtisseurs.
    assert_eq!([0, 1, 2].map(|k| c.constructions()[k].levage), [false, false, true]);
    assert!(!avec(&|c| c.constructions[2].batisseurs = vec![IdUnite(1)]));
    assert!(avec(&|c| c.constructions[2].batisseurs = vec![IdUnite(2)]));
}

#[test]
fn recettes_et_arrivages() {
    let c = Catalogue::new(contenu()).unwrap();
    let raffinage = c.recette(IdRecette(1)).unwrap();
    assert_eq!((raffinage.id.as_str(), raffinage.produits.len()), ("raffinage", 2));
    assert!(c.recettes().len() == 2 && c.recette(IdRecette(2)).is_none());
    let avec = |f: &dyn Fn(&mut Contenu)| {
        let mut c = contenu();
        f(&mut c);
        Catalogue::new(c).is_ok()
    };
    // Rien ne sort de rien, ni en un instant ; tout ce qui entre et sort est au catalogue, une fois.
    let r = IdRessource;
    assert!(avec(&|c| c.recettes[0].intrants = vec![(r(0), 1.0)]));
    assert!(!avec(&|c| c.recettes[0].intrants.clear()));
    assert!(!avec(&|c| c.recettes[0].produits.clear()));
    assert!(!avec(&|c| c.recettes[0].produits = vec![(r(1), 0.0)]));
    assert!(!avec(&|c| c.recettes[0].produits = vec![(r(1), 1.0), (r(1), 2.0)]));
    assert!(!avec(&|c| c.recettes[0].intrants = vec![(r(99), 1.0)]));
    assert!(!avec(&|c| c.recettes[0].duree = 0.0));
    // Un engin neuf : un véhicule, un aéronef ou un navire du catalogue, seul ou avec des produits.
    let monte = |quoi, portee, seul: bool| {
        avec(&|c| {
            let x = &mut c.recettes[0];
            x.engin = Some(EnginNeuf { quoi, equipage: 2, portee });
            if seul {
                x.produits.clear();
            }
        })
    };
    let vehicule = c.unites().iter().position(|t| t.vehicule.is_some()).unwrap() as u16;
    for quoi in [Engin::Unite(IdUnite(vehicule)), Engin::Aeronef(IdAeronef(0)), Engin::Navire(IdNavire(1))] {
        assert!(monte(quoi, 500.0, true) && monte(quoi, 500.0, false));
        assert!(!monte(quoi, 0.0, true));
    }
    // Ni une personne, ni un type inconnu.
    for quoi in [Engin::Unite(IdUnite(0)), Engin::Unite(IdUnite(99)), Engin::Aeronef(IdAeronef(99))] {
        assert!(!monte(quoi, 500.0, true));
    }
    assert!(!monte(Engin::Navire(IdNavire(99)), 500.0, true));
    // Un quart de chimistes, une moitié de soudeurs, et ceux qui n'ont pas de métier.
    let metiers = [0.0, 0.24, 0.25, 0.74, 0.75, 0.99].map(|u| c.metier_de(u).map(|m| m.0));
    assert_eq!(metiers, [Some(0), Some(0), Some(1), Some(1), None, None]);
    // Les recettes d'un lieu existent, dans l'ordre.
    assert!(!avec(&|c| c.lieux[0].recettes = vec![IdRecette(2)]));
    assert!(!avec(&|c| c.lieux[0].recettes = vec![IdRecette(1), IdRecette(0)]));
    let arrivage = |periode, stocks: Vec<(IdRessource, f32)>| {
        avec(&move |c| c.lieux[2].arrivages = Some(Arrivages { periode, stocks: stocks.clone() }))
    };
    assert!(arrivage(60.0, vec![(r(0), 1.0)]));
    assert!(!arrivage(0.0, vec![(r(0), 1.0)]) && !arrivage(60.0, vec![]) && !arrivage(60.0, vec![(r(0), -1.0)]));
}

#[test]
fn aller_retour() {
    let c = Catalogue::new(contenu()).unwrap();
    let d = Catalogue::decode(c.octets()).unwrap();
    assert_eq!(d, c);
    assert_eq!(d.hash(), *blake3::hash(c.octets()).as_bytes());
    assert_eq!(d.id_zombie("ordinaire"), Some(IdZombie(1)));
    assert_eq!(d.zombie(IdZombie(1)).map(|z| z.id.as_str()), Some("ordinaire"));
    assert!(d.zombie(IdZombie(2)).is_none());
    assert!(d.scenario("officiel").is_some());
    assert!(d.id_itineraire("char").is_none());
    assert_eq!(d.id_unite("fusilier"), Some(IdUnite(1)));
    let a = d.arme(IdArme(0)).unwrap();
    assert!((a.probabilite(0, 0.0, false) - 0.56).abs() < 1e-6);
    assert!((a.probabilite(0, 0.0, true) - 0.28).abs() < 1e-6);
    assert!(a.probabilite(0, 300.0, false) < 0.02);
    assert_eq!(d.unite(IdUnite(0)).map(|u| u.id.as_str()), Some("chef-de-groupe"));
    assert_eq!(d.scenario("officiel").map(|s| s.groupes[0].membres.len()), Some(3));
    assert_eq!(d.id_aeronef("nh90-caiman-tth"), Some(IdAeronef(0)));
    assert_eq!(d.aeronef(IdAeronef(0)).map(|a| a.places), Some(20));
    assert!(d.aeronef(IdAeronef(0)).is_some_and(|a| a.voilure_fixe.is_none() && a.chargements.is_empty()));
    assert_eq!(d.aeronef(IdAeronef(1)).and_then(|a| a.emport(0)), Some((IdBombe(0), 6)));
    assert_eq!(d.aeronef(IdAeronef(1)).and_then(|a| a.emport(1)), Some((IdBombe(1), 1)));
    assert_eq!(d.aeronef(IdAeronef(1)).and_then(|a| a.emport(2)), None);
    assert_eq!(d.bombe(IdBombe(2)).and_then(|b| b.nucleaire.as_ref()).map(|n| n.tetes), Some(10));
    assert_eq!(d.scenario("officiel").map(|s| s.snle.len()), Some(1));
    assert!(d.aeronef(IdAeronef(2)).is_none());
    assert_eq!(d.id_bombe("aasm-hammer"), Some(IdBombe(0)));
    assert_eq!(d.bombe(IdBombe(0)).map(|b| b.munition), Some(IdRessource(0)));
    assert_eq!(d.combustible_de(6), Some(IdCombustible(1)));
    assert!(d.combustible_de(4).is_none());
    assert_eq!(d.combustible(IdCombustible(0)).map(|c| c.vegetation), Some(1));
    assert_eq!(d.unite(IdUnite(2)).and_then(|u| u.vehicule.as_ref()).map(|v| v.places), Some(9));
    assert!(d.unite(IdUnite(1)).is_some_and(|u| u.vehicule.is_none()));
    let s = d.scenario("officiel").unwrap();
    assert_eq!(s.aeronefs.len(), 1);
    assert_eq!(s.depots[0].stocks[0].0, IdRessource(2));
    assert_eq!(d.id_ressource("f-34"), Some(IdRessource(2)));
    assert_eq!(d.ressource(IdRessource(5)).map(|x| x.unite), Some(UniteCompte::Piece));
    assert!(d.ressource(IdRessource(6)).is_none());
    assert_eq!(d.id_construction("hesco"), Some(IdConstruction(2)));
    assert_eq!(d.construction(IdConstruction(0)).map(|c| c.batisseurs_min), Some(2));
    assert!(d.construction(IdConstruction(3)).is_none());
    assert_eq!(d.constructions()[2].niveaux, 2);
    assert_eq!(d.constructions()[2].solidite, solidite(20_000.0));
    assert_eq!(d.constructions()[2].obstacle, Obstacle { cout: 4, traversee: Some(0.2), porte: false });
    assert_eq!([0, 1, 2].map(|k| d.constructions()[k].depot), [None, Some(40.0), None]);
    assert_eq!([0, 1, 2].map(|k| d.constructions()[k].terrassement), [Some(TRANCHEE), None, None]);
    assert_eq!((d.eaux(), d.epaves(), d.marche()), (Some(&EAUX), Some(&epaves()), Some(&MARCHE)));
    // Une personne vaut un bâtisseur ; un engin du génie, plusieurs.
    assert_eq!([0, 2].map(|k| d.unite(IdUnite(k)).map(|u| u.bras())), [Some(1), Some(10)]);
    // Franchissable et plus haute que l'œil, elle passe par-dessus les autres : plus rien ne se gêne.
    let mur = &d.constructions()[0];
    let filet = TypeConstruction { franchissable: true, ..mur.clone() };
    let ici = Emprise::de(mur, Pos::new(144, 6830, 0.0, 0.0), 0);
    assert!(!mur.par_dessus() && genent((mur, &ici), (mur, &ici)));
    assert!(mur.ferme_le_passage() && !filet.ferme_le_passage());
    // Une porte n'arrête que les zombies ; un mur, tout le monde.
    let plein = TypeConstruction { obstacle: Obstacle { porte: false, ..mur.obstacle }, ..mur.clone() };
    assert!(!mur.arrete_les_notres() && plein.arrete_les_notres());
    // Un tronçon de piste se roule dessus, sans rien couvrir, même haut.
    let piste = TypeConstruction { piste: Some(TronconDePiste { denivele: 1.0 }), ..filet.clone() };
    assert!(!piste.par_dessus() && genent((mur, &ici), (&piste, &ici)));
    // Un comblement se pose sur une piste, pas sur un mur.
    let comblement = TypeConstruction { remise: Some(Remise::Cratere), piste: None, hauteur: 0.3, ..piste.clone() };
    assert!(!genent((&comblement, &ici), (&piste, &ici)) && !genent((&piste, &ici), (&comblement, &ici)));
    assert!(genent((&comblement, &ici), (mur, &ici)));
    assert!(filet.par_dessus() && !genent((mur, &ici), (&filet, &ici)));
    assert_eq!(d.zombie(IdZombie(0)).map(|z| z.coups), Some(1.0));
    // Un tas deux fois plus haut : quatre fois plus de zombies et de corps.
    assert_eq!([0.0, 1.0, 2.0, -1.0].map(|h| d.zombies()[0].tas_pour(h)), [0.0, 16.0, 64.0, 0.0]);
    // Vue par tile (A-01) : à découvert, à mi-chemin, en ville et au-delà.
    assert_eq!([0.0, 0.1, 0.2, 0.9].map(|b| d.zombies()[0].vue_en(b).round()), [800.0, 600.0, 400.0, 400.0]);
    let e = d.construction(IdConstruction(1)).unwrap();
    assert!(e.franchissable);
    assert_eq!(e.emplacement.map(|x| x.portee), Some(300.0));
    assert_eq!(d.aeronefs()[1].voilure_fixe.as_ref().map(|f| f.vitesse_roulage), Some(8.0));
    // Un emplacement de gros porteur accueille un chasseur ; l'inverse, non.
    let avion = d.aeronefs()[1].voilure_fixe.as_ref().unwrap().gabarit;
    assert!(e.emplacement.unwrap().gabarit.accueille(avion));
    assert!(!Gabarit::Chasseur.accueille(Gabarit::GrosPorteur));
    assert_eq!(d.surcharges_marees()[0].tiles.len(), 3);
    assert_eq!((d.fleuves()[0].profondeur, d.fleuves()[0].tiles.len()), (800, 2));
    // Ce que les mods changent aux bâtiments, puis le scénario.
    assert_eq!(d.batiments_changes(None).count(), 1);
    let changes: Vec<&Batiments> = d.batiments_changes(Some(s)).collect();
    assert_eq!((changes[0].supprimes.len(), changes[1].ajoutes.len(), changes[1].endommages[0].1), (2, 1, 255));
    assert!(!changes[0].est_vide() && Batiments::default().est_vide());
    assert_eq!((d.charge_pont(83_297_306), d.charge_pont(1)), (Some(120), None));
    assert_eq!(d.charges_ponts().len(), 2);
    assert_eq!(d.id_formation("section"), Some(IdFormation(2)));
    assert_eq!(s.constitues(), [Echelon::GroupeNaval, Echelon::Patrouille]);
    assert_eq!(d.formation(IdFormation(2)).map(|f| f.echelon), Some(Echelon::Section));
    assert!(d.formation(IdFormation(3)).is_none());
    assert_eq!([0, 1, 2, 3].map(|k| d.effectif(IdFormation(k))), [28, 3, 9, 0]);
    assert_eq!(s.formations[1].navire, Some(0));
    // Le plein du chef de groupe : 300 cartouches, deux rations, de l'eau et un pansement.
    let u = d.unite(IdUnite(0)).unwrap();
    let i = u.inventaire.unwrap();
    assert_eq!(i.place(), Contenance { masse: 40.0, volume: 72.0 });
    let plein = u.charge(d.ressources(), d.armes(), (d.sante(), d.colons()), &i.provisions);
    assert!((plein.masse - (3.6 + 2.2 * 1.5 + 4.0 * 0.8)).abs() < 1e-3, "{plein:?}");
    let munitions = u.charge(d.ressources(), d.armes(), (None, None), &i.provisions);
    assert!((munitions.masse - 3.6).abs() < 1e-3 && munitions.tient_dans(i.porte), "{munitions:?}");
}

#[test]
fn groupes_d_une_formation() {
    use beta1_common::formation::{NORD, deploiement, groupes};
    let c = Catalogue::new(contenu()).unwrap();
    let centre = Pos { tile: TileId { ix: 146, iy: 6839 }, local: [100.0, 0.0] };
    for k in 0..3 {
        let poses = groupes(&c, IdFormation(k), centre, NORD);
        let membres: usize = poses.iter().map(|(_, m)| m.len()).sum();
        assert_eq!(membres as u32, c.effectif(IdFormation(k)), "chaque membre a sa place");
        // Son commandement d'abord, s'il en a un ; deux groupes ne sont jamais au même endroit.
        let siens = &c.formation(IdFormation(k)).unwrap().membres;
        assert!(siens.is_empty() || poses[0].1 == siens.as_slice());
        for (i, a) in poses.iter().enumerate() {
            assert!(poses[..i].iter().all(|b| a.0.distance(b.0) > 1.0));
        }
    }
    assert!(groupes(&c, IdFormation(3), centre, NORD).is_empty());
    // La compagnie place son chef et trois sections, qui placent leurs groupes.
    let d = deploiement(&c, IdFormation(0), centre, NORD).unwrap();
    assert_eq!((d.membres, d.subordonnees.len()), ([IdUnite(0)].as_slice(), 3));
    let mut attendus = vec![(d.commandement, d.membres)];
    attendus.extend(d.subordonnees.iter().flat_map(|(m, p)| groupes(&c, *m, *p, NORD)));
    assert_eq!(groupes(&c, IdFormation(0), centre, NORD), attendus);
    assert!(deploiement(&c, IdFormation(3), centre, NORD).is_none());
}

/// Un objet ajouté par une mise à jour vient après les autres, où que son nom le range : ils gardent leur numéro, et les
/// parties sauvegardées leur sens.
#[test]
fn un_nouvel_objet_prend_le_numero_suivant() {
    let avant = Catalogue::new(contenu()).unwrap();
    let mut c = contenu();
    let mut nouvelle = c.ressources[0].clone();
    nouvelle.id = "aaa".into();
    c.ressources.push(nouvelle);
    let apres = Catalogue::new(c).unwrap();
    for (k, r) in avant.ressources().iter().enumerate() {
        assert_eq!(apres.id_ressource(&r.id), Some(IdRessource(k as u16)), "{}", r.id);
    }
    assert_eq!(apres.id_ressource("aaa"), Some(IdRessource(avant.ressources().len() as u16)));
    assert_eq!(apres.id_ressource("absente"), None);
}

#[test]
fn hash_change_avec_le_contenu() {
    let a = Catalogue::new(contenu()).unwrap();
    let mut x = contenu();
    x.textes[0].source = "a = c\n".into();
    assert_ne!(Catalogue::new(x).unwrap().hash(), a.hash());
}

/// Le réflexe d'abri (D-02) : débordé, ou réduit de moitié devant un seul zombie ; jamais sans.
#[test]
fn abri_selon_la_menace_et_les_pertes() {
    let decide = |n, zombies| ABRI.decide(n, 8, zombies);
    assert_eq!([0, 7, 8].map(|z| decide(8, z)), [false, false, true]);
    assert_eq!([0, 4, 5].map(|z| decide(5, z)), [false, false, true]);
    assert_eq!([0, 1].map(|z| decide(4, z)), [false, true]);
    // Sans seuil de pertes, seul le nombre compte ; sans effectif connu, aussi.
    assert!(!Abri { pertes: 1.0, ..ABRI }.decide(2, 8, 1));
    assert!(!ABRI.decide(4, 0, 1));
}

/// Ce qui se voit sur la carte (C-02) : le premier rôle d'une construction l'emporte.
#[test]
fn role_d_une_construction() {
    let c = Catalogue::new(contenu()).unwrap();
    let [mur, emplacement, fosse] = c.constructions() else { panic!("trois constructions") };
    assert_eq!((mur.role(), fosse.role()), (None, Some(RoleConstruction::Fosse)));
    let mut t = emplacement.clone();
    let mut roles = vec![t.role()];
    t.traitement = None;
    roles.push(t.role());
    t.hopital = None;
    roles.push(t.role());
    t.atelier = None;
    for electrique in [t.electrique, Some(Electrique::Groupe(GROUPE)), Some(Electrique::Eclairage(PROJECTEURS))] {
        t.electrique = electrique;
        roles.push(t.role());
    }
    t.depot = None;
    roles.push(t.role());
    use RoleConstruction::{Atelier, Depot, Eau, Groupe, Hopital, Incinerateur};
    // L'éclairage n'en est pas un : on n'y voit que le dépôt.
    let attendus = [Incinerateur, Hopital, Atelier, Eau, Groupe, Depot].map(Some);
    assert_eq!((&roles[..6], roles[6]), (&attendus[..], None));
}

/// On ne rouvre pas une fosse commune (A-16).
#[test]
fn une_fosse_commune_ne_se_demonte_pas() {
    let c = Catalogue::new(contenu()).unwrap();
    let demontables: Vec<bool> = c.constructions().iter().map(|t| t.demontable()).collect();
    assert_eq!(demontables, [true, true, false], "ni site, incinérateur, fosse");
}

/// Un pont du génie se franchit, et ne passe pas par-dessus les autres constructions.
#[test]
fn ponts_du_genie() {
    let avec = |pont: PontDuGenie, f: &dyn Fn(&mut TypeConstruction)| {
        let mut c = contenu();
        let t = &mut c.constructions[1];
        (t.pont, t.remise, t.hauteur) = (Some(pont), None, 1.0);
        f(t);
        Catalogue::new(c)
    };
    for pont in [PontDuGenie::Assaut, PontDuGenie::Flottant] {
        let lu = Catalogue::decode(avec(pont, &|_| {}).unwrap().octets()).unwrap();
        let t = &lu.constructions()[1];
        assert_eq!((t.pont, t.ferme_le_passage(), t.par_dessus()), (Some(pont), false, false));
        assert!(avec(pont, &|t| t.niveaux = 2).is_err() && avec(pont, &|t| t.franchissable = false).is_err());
        assert!(avec(pont, &|t| t.remise = Some(Remise::Cratere)).is_err());
    }
}

#[test]
fn allure_selon_la_meteo() {
    use beta1_common::protocol::MeteoLocale;
    let c = ClasseItineraire { pluie: 0.5, neige: 0.6, ..contenu().itineraires[0].clone() };
    let (calme, averse) = (MeteoLocale::CALME, MeteoLocale { pluie: 80, ..MeteoLocale::CALME });
    let bruine = MeteoLocale { pluie: 20, ..calme };
    assert_eq!([calme, bruine, averse].map(|m| c.allure(false, &m)), [1.0, 0.75, 0.5]);
    assert_eq!(c.allure(true, &averse), 1.0, "la route draine");
    let verglas = MeteoLocale { temperature: -1, ..bruine };
    assert!((c.allure(true, &verglas) - 0.6).abs() < 1e-6);
}

/// Donne cette installation électrique à la construction de l'essai qui a un dépôt.
fn electrique(c: &mut Contenu, x: Electrique) {
    c.constructions[1].electrique = Some(x);
}

/// Ce que remorque le véhicule de l'essai.
fn depannage(c: &mut Contenu) -> &mut Depannage {
    c.unites[2].vehicule.as_mut().and_then(|v| v.depannage.as_mut()).unwrap()
}

fn plateau(c: &mut Contenu) -> &mut Plateau {
    depannage(c).plateau.as_mut().unwrap()
}

#[test]
fn refus() {
    let cas: &[fn(&mut Contenu)] = &[
        // Vitesse des munitions : obligatoire au tir direct, interdite au tir indirect.
        |c| c.armes[0].munitions[0].vitesse = 0.0,
        |c| c.armes[0].munitions[0].vitesse = f32::NAN,
        |c| c.armes[2].munitions[0].vitesse = 300.0,
        // Santé : poste vers soi ou vers un véhicule, régiments, hôpital, règles.
        |c| c.unites[0].reaffectation = Some(IdUnite(0)),
        |c| c.unites[0].reaffectation = Some(IdUnite(2)),
        |c| c.unites[0].reaffectation = Some(IdUnite(9)),
        |c| c.regiments[0].moral = 1.5,
        |c| c.regiments[0].debandade = -0.1,
        |c| c.regiments.push(Regiment { id: "a".into(), moral: 1.0, debandade: 1.0, commandement: None }),
        |c| c.regiments[0].commandement = Some(IdCommandement(2)),
        // Commandements : hors de la liste, ou en rond.
        |c| c.commandements[1].parent = Some(IdCommandement(2)),
        |c| c.commandements[1].parent = Some(IdCommandement(1)),
        |c| c.commandements[1].parent = Some(IdCommandement(0)),
        // Ordres du départ : à qui n'est pas posé, ou qui ne vise pas que des points ; un régiment de trop.
        |c| c.scenarios[0].ordres[0].qui = Destinataire::Groupe(2),
        |c| c.scenarios[0].ordres[0].consigne = ConsigneInitiale::Telle(Consigne::Tenir),
        |c| c.scenarios[0].ordres[2].qui = Destinataire::Constitue(9),
        |c| c.scenarios[0].ordres[3].qui = Destinataire::Place(0, 1),
        |c| c.scenarios[0].regiments_constitues = vec![None; 9],
        |c| c.scenarios[0].groupes[0].regiment = Some(IdRegiment(1)),
        |c| c.constructions[1].hopital = Some(Hopital { lits: 0, rayon: 10.0 }),
        |c| c.constructions[1].hopital = Some(Hopital { lits: 2, rayon: 0.0 }),
        |c| c.constructions[1].logement = Some(Logement { places: 0, rayon: 15.0 }),
        |c| c.constructions[1].logement = Some(Logement { places: 4, rayon: 0.0 }),
        // Atelier, dépanneur et réparation d'un véhicule.
        |c| c.constructions[1].atelier = Some(Atelier { postes: 0, rayon: 25.0 }),
        |c| c.constructions[1].atelier = Some(Atelier { postes: 1, rayon: -1.0 }),
        // Tour de guet : sans place, plus haute que sa charpente, qu'on traverse ou qu'on empile.
        |c| c.constructions[0].poste = Some(Poste { places: 0, hauteur: 3.0 }),
        |c| c.constructions[0].poste = Some(Poste { places: 4, hauteur: 0.0 }),
        |c| c.constructions[0].poste = Some(Poste { places: 4, hauteur: 3.7 }),
        |c| c.constructions[1].poste = Some(Poste { places: 4, hauteur: 0.1 }),
        |c| c.constructions[2].poste = Some(Poste { places: 4, hauteur: 1.0 }),
        // Installations électriques : ce qu'elles consomment, leur portée, et un point d'eau sans dépôt.
        |c| electrique(c, Electrique::Groupe(GroupeElectrogene { ressource: IdRessource(99), ..GROUPE })),
        |c| electrique(c, Electrique::Groupe(GroupeElectrogene { par_heure: 0.0, ..GROUPE })),
        |c| electrique(c, Electrique::Groupe(GroupeElectrogene { rayon: 0.0, ..GROUPE })),
        |c| electrique(c, Electrique::Eclairage(Eclairage { rayon: -1.0, ..PROJECTEURS })),
        |c| electrique(c, Electrique::Eclairage(Eclairage { attirance: -1.0, ..PROJECTEURS })),
        |c| electrique(c, Electrique::Eau(TraitementEau { potable: IdRessource(0), ..POINT_D_EAU })),
        |c| electrique(c, Electrique::Eau(TraitementEau { par_heure: f32::NAN, ..POINT_D_EAU })),
        |c| electrique(c, Electrique::Eau(TraitementEau { portee: -1.0, ..POINT_D_EAU })),
        |c| electrique(c, Electrique::Eau(TraitementEau { cuves: 0.0, ..POINT_D_EAU })),
        |c| c.constructions[1].depot = None,
        |c| depannage(c).classes = vec![IdItineraire(9)],
        |c| depannage(c).classes = vec![IdItineraire(0), IdItineraire(0)],
        |c| depannage(c).vitesse = 0.0,
        |c| depannage(c).attelage = -1.0,
        |c| plateau(c).charge = IdItineraire(9),
        |c| plateau(c).recul = -1.0,
        |c| plateau(c).hauteur = f32::NAN,
        // Engin du génie, fossé et talus : flancs plus larges que lui, empilé, ou franchissable.
        |c| c.unites[2].vehicule.as_mut().unwrap().fret = None,
        // Aucune place pour son conducteur.
        |c| c.unites[2].vehicule.as_mut().unwrap().places = 0,
        // Un passager le conduit, et il a un équipage ; ni l'un ni l'autre ; plus de tireurs que de passagers.
        |c| c.unites[2].vehicule.as_mut().unwrap().ouvert = Some(Ouvert { equipage: 2 }),
        |c| c.unites[2].vehicule.as_mut().unwrap().conducteur = false,
        |c| c.unites[2].vehicule.as_mut().unwrap().tireurs = 10,
        // Un carburant de secours inconnu, ou le même.
        |c| c.unites[2].vehicule.as_mut().unwrap().secours = Some(IdRessource(6)),
        |c| c.aeronefs[0].secours = Some(IdRessource(2)),
        |c| c.unites[2].vehicule.as_mut().unwrap().dotation[0].1 = 0.0,
        |c| c.unites[2].vehicule.as_mut().unwrap().travaux = Some(Travaux { bras: 2, consommation: -1.0 }),
        |c| c.constructions[0].terrassement = Some(Terrassement { flanc: 0.0, ..TRANCHEE }),
        |c| c.constructions[0].terrassement = Some(Terrassement { flanc: 1.3, ..TRANCHEE }),
        |c| c.constructions[1].terrassement = Some(TRANCHEE),
        |c| c.constructions[2].terrassement = Some(Terrassement { flanc: 0.2, ..TRANCHEE }),
        // Un pont du génie : on y passe, et il ne remet rien en état.
        |c| c.constructions[0].pont = Some(PontDuGenie::Assaut),
        |c| c.constructions[1].pont = Some(PontDuGenie::Flottant),
        |c| c.unites[2].vehicule.as_mut().unwrap().reparation.duree = 0.0,
        |c| c.unites[2].vehicule.as_mut().unwrap().reparation.cout[0].1 = 0.0,
        |c| c.unites[2].vehicule.as_mut().unwrap().reparation.cout.reverse(),
        |c| c.constructions[1].traitement = Some(Traitement { debit: 0.0, ..FOUR }),
        |c| c.constructions[1].traitement = Some(Traitement { portee: -1.0, ..FOUR }),
        |c| c.constructions[1].traitement = Some(Traitement { fumee: -1.0, ..FOUR }),
        |c| c.constructions[1].traitement = Some(Traitement { moral: f32::NAN, ..FOUR }),
        |c| {
            c.constructions[1].traitement = Some(Traitement { combustible: Some((IdRessource(1), 0.0)), ..FOUR });
        },
        |c| {
            c.constructions[1].traitement = Some(Traitement { combustible: Some((IdRessource(99), 1.0)), ..FOUR });
        },
        // Fumée : un vent de référence nul ne se divise pas.
        |c| c.zombies[0].vent_fumee = 0.0,
        |c| c.zombies[0].migration = 1.5,
        |c| c.sante.as_mut().unwrap().flou = -1.0,
        |c| c.sante.as_mut().unwrap().corps = IdRessource(6),
        |c| c.constructions[1].id = c.constructions[0].id.clone(),
        |c| c.constructions[0].longueur = 0.0,
        |c| c.constructions[0].hauteur = f32::NAN,
        |c| c.constructions[0].niveaux = 0,
        |c| c.constructions[0].niveaux = 5,
        // Une remise en état empilable.
        |c| c.constructions[2].remise = Some(Remise::Cratere),
        // Gravats étalés plus loin que la hauteur du bâtiment, ou sans hauteur.
        |c| c.gravats = Some(ReglesGravats { etalement: 1.5, ..GRAVATS }),
        |c| c.gravats = Some(ReglesGravats { hauteur: 0.0, ..GRAVATS }),
        // Cratère sans profondeur, bourrelet sans étendue, bande sans nombre.
        |c| c.crateres = Some(ReglesCrateres { profondeur: 0.0, ..CRATERES }),
        |c| c.crateres = Some(ReglesCrateres { etendue: 1.0, ..CRATERES }),
        |c| c.eaux = Some(ReglesEaux { gue: -1.0, ..EAUX }),
        |c| c.eaux = Some(ReglesEaux { allure: 0.0, ..EAUX }),
        |c| c.marche = Some(ReglesMarche { a_pied: 0.0, ..MARCHE }),
        // Épaves les unes sur les autres, part de plus d'une, sans modèle, d'une ressource inconnue.
        |c| c.epaves = Some(ReglesEpaves { ecart: 1.0, ..epaves() }),
        |c| c.epaves = Some(ReglesEpaves { parts: [1.5; 6], ..epaves() }),
        |c| c.epaves = Some(ReglesEpaves { modeles: vec![], ..epaves() }),
        |c| c.epaves = Some(ReglesEpaves { ressource: IdRessource(60), ..epaves() }),
        // Un fantassin n'est pas un véhicule ; une part de plus d'un ; une épave détruite ne repart pas.
        |c| {
            let mut e = epaves();
            e.modeles[0].unite = Some(IdUnite(0));
            c.epaves = Some(e);
        },
        |c| {
            let remise = epaves().remise.map(|x| RemiseEnRoute { part: 1.5, ..x });
            c.epaves = Some(ReglesEpaves { remise, ..epaves() });
        },
        |c| {
            let remise = epaves().remise.map(|x| RemiseEnRoute { degats: 1.0, ..x });
            c.epaves = Some(ReglesEpaves { remise, ..epaves() });
        },
        |c| c.crateres = Some(ReglesCrateres { bande: f32::NAN, ..CRATERES }),
        // Colons sans logement, trajet plus court que la ligne droite, vivres inconnus, trop à bord.
        |c| c.colons = Some(ReglesColons { surface: 0.0, ..COLONS }),
        |c| c.colons = Some(ReglesColons { detour: 0.9, ..COLONS }),
        |c| c.colons = Some(ReglesColons { rayon: 5_000.0, ..COLONS }),
        |c| c.colons = Some(ReglesColons { privation: f32::NAN, ..COLONS }),
        |c| c.colons = Some(ReglesColons { secours: 0.0, ..COLONS }),
        |c| c.colons = Some(ReglesColons { preavis: -1.0, ..COLONS }),
        |c| c.colons = Some(ReglesColons { entassement: 0.5, ..COLONS }),
        |c| c.colons = Some(ReglesColons { alerte_malades: 0.0, ..COLONS }),
        |c| c.colons = Some(ReglesColons { embauche: 5001.0, ..COLONS }),
        |c| c.colons = Some(ReglesColons { novice: 1.5, ..COLONS }),
        |c| c.colons = Some(ReglesColons { plein_emploi: -1.0, ..COLONS }),
        // Rues d'une classe inconnue, équipes en désordre, créneau vide, part au-delà de tous.
        |c| c.colons = Some(sortant(Journee { itineraire: IdItineraire(99), ..JOURNEE })),
        |c| c.colons = Some(sortant(Journee { releves: [13.0, 5.0, 21.0], ..JOURNEE })),
        |c| c.colons = Some(sortant(Journee { releves: [5.0, 13.0, 24.0], ..JOURNEE })),
        |c| c.colons = Some(sortant(Journee { mairie: [9.0, 9.0], ..JOURNEE })),
        |c| c.colons = Some(sortant(Journee { part_visites: 1.1, ..JOURNEE })),
        |c| c.colons = Some(sortant(Journee { visite: 90_000.0, ..JOURNEE })),
        // Plus de gens de métier que de gens ; un emploi sans poste, ou d'un métier inconnu.
        |c| c.metiers[1].part = 0.8,
        |c| c.metiers[0].part = 0.0,
        |c| c.lieux[0].emploi = Some(Emploi { postes: 0, metier: IdMetier(0) }),
        |c| c.lieux[0].emploi = Some(Emploi { postes: 1, metier: IdMetier(2) }),
        |c| c.colons = Some(ReglesColons { vivres: IdRessource(999), ..COLONS }),
        |c| c.scenarios[0].navires[0].colons = 451,
        // Seuils du réflexe d'abri.
        |c| c.unites[0].abri.menace = f32::NAN,
        |c| c.unites[0].abri.rayon_menace = -1.0,
        |c| c.unites[0].abri.pertes = 1.5,
        |c| c.unites[0].abri.portee = -1.0,
        // Barre de vie : sans points, seuils nuls ou inversés, démontage sans durée, qui rend plus
        // que le coût ; zombie qui réparerait.
        |c| c.constructions[0].solidite.points = 0.0,
        |c| c.constructions[0].solidite.points = f32::INFINITY,
        |c| c.constructions[0].solidite.seuils = [0.0, 30.0],
        |c| c.constructions[0].solidite.seuils = [30.0, 10.0],
        |c| c.constructions[0].solidite.demontage = 0.0,
        |c| c.constructions[0].solidite.recuperation = 1.5,
        |c| c.constructions[0].solidite.recuperation = -0.1,
        |c| c.constructions[0].solidite.feu = -1.0,
        |c| c.zombies[0].coups = -1.0,
        // Obstacle et entassement (A-05) ; dépôt sans rayon.
        |c| c.zombies[0].entassement = -1.0,
        |c| c.zombies[0].escalade = 0.0,
        |c| c.zombies[0].escalade = 1.5,
        // Vue (A-01) : plus loin en ville qu'à découvert, part de bâti nulle ou plus que toute la tile.
        |c| c.zombies[0].portee_vue_ville = 900.0,
        |c| c.zombies[0].portee_vue_ville = -1.0,
        |c| c.zombies[0].bati_ville = 0.0,
        |c| c.zombies[0].bati_ville = 1.1,
        // Nuit et météo (A-11) : aveugle, ou plus loin par nuit noire que sous la lune ; allure nulle ou accélérée.
        |c| c.zombies[0].vue_de_nuit.noire = 0.0,
        |c| c.zombies[0].vue_de_nuit.pleine_lune = 40.0,
        |c| c.unites[1].vue_de_nuit = Some(VueDeNuit { noire: f32::NAN, ..YEUX }),
        |c| c.aeronefs[0].vue_de_nuit = Some(VueDeNuit { noire: 200.0, ..YEUX }),
        // Une optique sans piles, des piles sans rien qui en use, une optique sans la vue qui reste sans elles.
        |c| c.unites[1].inventaire.as_mut().unwrap().provisions.piles = 0.0,
        |c| (c.unites[1].optique, c.unites[1].reconnaissance) = (false, 0.0),
        |c| c.unites[1].vue_de_nuit = None,
        |c| c.itineraires[0].pluie = 0.0,
        |c| c.itineraires[0].neige = 1.1,
        |c| c.constructions[0].obstacle.traversee = Some(1.5),
        |c| c.constructions[0].obstacle.traversee = Some(-0.5),
        |c| c.constructions[0].obstacle.traversee = Some(f32::NAN),
        |c| c.constructions[0].depot = Some(0.0),
        |c| c.constructions[0].cout[0].1 = 0.0,
        |c| c.constructions[0].cout = vec![(IdRessource(1), 1.0), (IdRessource(0), 1.0)],
        |c| c.constructions[0].batisseurs = vec![IdUnite(1), IdUnite(0)],
        |c| c.constructions[0].batisseurs = vec![IdUnite(3)],
        |c| c.constructions[1].batisseurs.clear(),
        |c| c.constructions[1].batisseurs_min = 0,
        |c| c.bombes[0].munition = IdRessource(6),
        |c| c.bombes[0].portee_largage = 0.0,
        |c| c.bombes[0].charge.rendement = 0.0,
        |c| c.bombes[0].charge.hauteur = -1.0,
        |c| c.bombes[1].charge.nucleaire = false,
        |c| c.bombes[0].charge.eclats = Some(Eclats { rayon: 50.0, tete: 1.5 }),
        |c| c.bombes[0].charge.bruit = -1.0,
        |c| c.bombes[0].vitesse = f32::NAN,
        |c| c.emballages.as_mut().unwrap().caisse.masse = 0.0,
        |c| c.emballages.as_mut().unwrap().caisse.rapidite = 0.5,
        |c| c.emballages.as_mut().unwrap().palette.debit = f32::NAN,
        |c| c.emballages.as_mut().unwrap().palette.contenant = Some(IdRessource(99)),
        |c| c.emballages.as_mut().unwrap().conteneur.as_mut().unwrap().volume = 0.0,
        |c| c.emballages.as_mut().unwrap().conteneur.as_mut().unwrap().debit = -1.0,
        |c| c.emballages.as_mut().unwrap().conteneur.as_mut().unwrap().vide = IdRessource(99),
        |c| c.combustibles[1].vegetation = 1,
        |c| c.combustibles[1].vegetation = 0,
        |c| c.combustibles[1].vegetation = 11,
        |c| c.combustibles[0].duree = 0.0,
        |c| c.combustibles[0].humidite_extinction = 101.0,
        |c| c.combustibles[1].id = c.combustibles[0].id.clone(),
        |c| c.aeronefs[1].chargements[0].bombe = Some(IdBombe(3)),
        // Un missile balistique ne part pas d'un avion ; deux chargements du même nom.
        |c| c.aeronefs[1].chargements[0].bombe = Some(IdBombe(2)),
        |c| c.aeronefs[1].chargements[1].id = "aasm".into(),
        |c| c.aeronefs[1].chargements[0].nombre = 0,
        // Un chargement vide pour qui n'a ni place ni fret.
        |c| c.aeronefs[1].chargements[0].bombe = None,
        // Plusieurs têtes sans être balistique ; une charge hors bornes ; un vol instantané.
        |c| c.bombes[1].nucleaire.as_mut().unwrap().tetes = 2,
        |c| c.bombes[0].nucleaire = Some(ArmeNucleaire { tetes: 1, balistique: None }),
        |c| c.bombes[1].nucleaire.as_mut().unwrap().tetes = 17,
        |c| c.bombes[2].nucleaire.as_mut().unwrap().balistique.as_mut().unwrap().vol = 0.0,
        |c| c.combustibles[0].seuils_allumage = [0.0, 5.0],
        // Cratère négatif ; ouvrages de même charge, seuils inversés, non triés.
        |c| c.bombes[0].charge.cratere = Some(-1.0),
        |c| c.ouvrages[1].charge = 0.0,
        |c| c.ouvrages[1].seuils = [120.0, 40.0],
        |c| c.ouvrages[1].id = c.ouvrages[0].id.clone(),
        // SNLE armé d'une bombe d'avion ; aéronef d'un chargement qui n'existe pas.
        |c| c.scenarios[0].snle[0].missile = IdBombe(1),
        |c| c.scenarios[0].aeronefs[0].chargement = 1,
        |c| c.aeronefs[1].voilure_fixe.as_mut().unwrap().vitesse_min = 300.0,
        |c| c.unites[2].vehicule.as_mut().unwrap().carburant = IdRessource(6),
        |c| c.unites[2].vehicule.as_mut().unwrap().reservoir = 0.0,
        |c| c.unites[2].vehicule.as_mut().unwrap().consommation = f32::NAN,
        |c| c.unites[2].vehicule.as_mut().unwrap().ecart = 0.0,
        |c| c.unites[2].vehicule.as_mut().unwrap().largeur = 0.0,
        |c| c.unites[2].vehicule.as_mut().unwrap().souffle = [40.0, 15.0],
        |c| c.unites[2].vehicule.as_mut().unwrap().largeur = 8.0,
        |c| c.aeronefs[0].vitesse = 0.0,
        |c| c.aeronefs[0].longueur = 0.0,
        |c| c.aeronefs[1].envergure = 101.0,
        |c| c.aeronefs[0].carburant = IdRessource(6),
        |c| c.ressources[1].id = c.ressources[0].id.clone(),
        |c| c.scenarios[0].stocks_lieux.swap(0, 1),
        |c| c.scenarios[0].stocks_lieux[0].categorie = 14,
        // Un type de lieu inconnu, ou d'une autre catégorie ; deux fois le même.
        |c| c.scenarios[0].stocks_lieux[0].genre = Some(99),
        |c| c.scenarios[0].stocks_lieux[1].genre = Some(2),
        |c| c.scenarios[0].stocks_lieux[1] = c.scenarios[0].stocks_lieux[0].clone(),
        |c| c.scenarios[0].stocks_lieux[0].rayon = -1.0,
        |c| c.scenarios[0].stocks_lieux[0].stocks.reverse(),
        |c| c.scenarios[0].fob[0].nom.clear(),
        |c| c.scenarios[0].fob = vec![c.scenarios[0].fob[0].clone(); MAX_POCHES + 1],
        // Un lieu d'une catégorie que personne n'a, ou qui a sa propre liste ; un type de lieu de même.
        |c| c.scenarios[0].lieux[1].categorie = 15,
        |c| c.scenarios[0].lieux[0].categorie = 1,
        |c| c.lieux[0].categorie = 15,
        |c| c.categories_lieux = vec!["ports".into()],
        |c| c.categories_lieux = vec!["vignobles".into(), "musees".into()],
        |c| c.scenarios[0].poches[0].survivants = 0,
        |c| c.scenarios[0].poches[0].stocks[0].1 = 0.0,
        |c| c.scenarios[0].poches[0].stocks.reverse(),
        |c| c.scenarios[0].poches = vec![c.scenarios[0].poches[0].clone(); MAX_POCHES + 1],
        |c| c.unites[0].seuil_alerte = 1.5,
        |c| c.unites[2].vehicule.as_mut().unwrap().seuil_alerte = -0.1,
        |c| c.unites[2].vehicule.as_mut().unwrap().gue = -0.1,
        |c| c.unites[2].vehicule.as_mut().unwrap().fret.as_mut().unwrap().masse = 0.0,
        |c| c.unites[2].vehicule.as_mut().unwrap().fret.as_mut().unwrap().debit = 0.0,
        |c| c.unites[2].vehicule.as_mut().unwrap().fret.as_mut().unwrap().citerne = f32::NAN,
        |c| c.unites[2].vehicule.as_mut().unwrap().fret.as_mut().unwrap().levage = -1.0,
        |c| c.ressources[0].masse = -1.0,
        |c| c.ressources[0].volume = f32::NAN,
        |c| c.ressources[0].feu = 1.5,
        |c| c.ressources[0].id = "F-34".into(),
        |c| c.aeronefs[0].reservoir = f32::INFINITY,
        |c| c.aeronefs[0].consommation = -1.0,
        |c| c.scenarios[0].aeronefs[0].genre = IdAeronef(2),
        |c| c.scenarios[0].aeronefs[0].carburant = 1.5,
        |c| c.scenarios[0].depots[0].stocks.reverse(),
        |c| c.scenarios[0].constructions[0].genre = IdConstruction(3),
        // Roulage plus rapide que la rotation ; emplacement sans portée.
        |c| c.aeronefs[1].voilure_fixe.as_mut().unwrap().vitesse_roulage = 80.0,
        |c| c.constructions[1].emplacement = Some(Emplacement { portee: 0.0, gabarit: Gabarit::Chasseur }),
        // Surcharge de marée : la source parmi ses tiles, une tile deux fois, tiles non triées.
        |c| {
            let s = c.surcharges_marees[0].source;
            c.surcharges_marees[0].tiles.push(s)
        },
        |c| c.surcharges_marees.push(SurchargeMaree { id: "z".into(), ..c.surcharges_marees[0].clone() }),
        |c| c.surcharges_marees[0].tiles.reverse(),
        // Fleuve : à sec, sans tile, ses tiles en désordre.
        |c| c.fleuves[0].profondeur = 0,
        |c| c.fleuves[0].tiles.clear(),
        |c| c.fleuves[0].tiles.reverse(),
        // Bâtiments : non triés, deux fois le même, des dégâts nuls ; un ajout au contour croisé, sans hauteur ni
        // étage, la porte sur un côté qu'il n'a pas, d'une nature inconnue.
        |c| c.surcharges_batiments[0].batiments.supprimes.reverse(),
        |c| c.surcharges_batiments[0].batiments.supprimes[0].batiment = 301_499_770,
        |c| c.scenarios[0].batiments.endommages[0].1 = 0,
        |c| c.scenarios[0].batiments.ajoutes[0].contour.swap(0, 1),
        |c| c.scenarios[0].batiments.ajoutes[0].contour.truncate(2),
        |c| c.scenarios[0].batiments.ajoutes[0].porte = 4,
        |c| c.scenarios[0].batiments.ajoutes[0].hauteur_dm = 0,
        |c| c.scenarios[0].batiments.ajoutes[0].etages = 0,
        |c| c.scenarios[0].batiments.ajoutes[0].nature = 99,
        |c| c.scenarios[0].batiments.ajoutes[0].usage = 99,
        // Charges des ponts : non triées, un pont deux fois, une charge nulle.
        |c| c.charges_ponts.reverse(),
        |c| c.charges_ponts[1].pont = c.charges_ponts[0].pont,
        |c| c.charges_ponts[0].charge_t = 0,
        // Le Bremer n'a qu'un niveau, le HESCO deux.
        |c| c.scenarios[0].constructions[1].genre = IdConstruction(0),
        |c| c.scenarios[0].constructions[1].niveau = 2,
        |c| c.scenarios[0].depots[0].stocks[0].1 = -1.0,
        |c| c.unites[0].armes[0].arme = IdArme(3),
        // Arme en tourelle sur un fantassin ; véhicule sans tourelle ; deux fois la même arme.
        |c| c.unites[0].armes[0].arme = IdArme(1),
        |c| c.unites[2].vehicule.as_mut().unwrap().vitesse_tourelle = 0.0,
        |c| c.unites[2].vehicule.as_mut().unwrap().vitesse_tourelle = -1.0,
        |c| c.unites[2].armes[1].arme = IdArme(1),
        |c| c.unites[0].armes = vec![Dotation { arme: IdArme(0), coups: [1, 0, 0, 0], a_passer: false }; 5],
        |c| c.armes[1].munitions[0].rayon_effet = -1.0,
        |c| c.armes[1].munitions[1].efficacite = 1.5,
        |c| c.armes[1].munitions[1].ressource = IdRessource(3),
        |c| c.armes[1].munitions.clear(),
        |c| c.armes[1].munitions = vec![c.armes[1].munitions[0]; 5],
        |c| c.armes[0].rafale = [2, 1],
        |c| c.armes[0].touche_pres = 1.5,
        |c| c.armes[0].portee_errants = 300.0,
        |c| c.unites[1].id = c.unites[0].id.clone(),
        |c| c.unites[0].itineraire = IdItineraire(1),
        |c| c.unites[0].vitesse_course = 1.0,
        |c| c.scenarios[0].groupes[0].membres = vec![IdUnite(3)],
        |c| c.scenarios[0].groupes[0].membres.clear(),
        |c| c.scenarios[0].groupes[0].rayon_degage = -1.0,
        |c| c.zombies[1].id = c.zombies[0].id.clone(),
        |c| c.zombies[1].id = "coureur".into(),
        |c| c.zombies[0].id = "Coureur".into(),
        |c| c.zombies[0].rayon_contact = f32::NAN,
        |c| c.scenarios[0].type_zombie = IdZombie(2),
        |c| c.scenarios[0].zones_peuplees = vec![0, 0],
        |c| c.scenarios[0].tiles_actives.reverse(),
        |c| c.textes[0].module = "autre".into(),
        |c| c.mods.push(("base".into(), "0.2.0".into())),
        // Tir indirect : munition sans obus, obus d'une arme à tir direct, obus inconnu, portées.
        |c| c.armes[2].munitions[0].obus = None,
        |c| c.armes[0].munitions[0].obus = Some(IdBombe(0)),
        |c| c.armes[2].munitions[0].obus = Some(IdBombe(9)),
        |c| c.armes[2].indirect.as_mut().unwrap().portee_min = 50_000.0,
        // Largage sans fret, plateforme inconnue ; fret au départ d'un aéronef qui n'en a pas.
        |c| c.aeronefs[0].fret = None,
        |c| c.aeronefs[1].soute.as_mut().unwrap().longueur = 0.0,
        // Un treuil sans durée, ou plus haut que la croisière ; une élingue sans masse, qui accélère, avec une soute ;
        // l'un ou l'autre sous un avion. Un héliportage sans durée, ou en avion.
        |c| c.aeronefs[0].treuil.as_mut().unwrap().montee = 0.0,
        |c| c.aeronefs[0].treuil.as_mut().unwrap().descente = -5.0,
        |c| c.aeronefs[0].treuil.as_mut().unwrap().hauteur = 200.0,
        |c| c.aeronefs[0].places = 0,
        |c| c.aeronefs[0].elingue.as_mut().unwrap().masse = 0.0,
        |c| c.aeronefs[0].elingue.as_mut().unwrap().vitesse = 80.0,
        |c| c.aeronefs[0].soute = c.aeronefs[1].soute,
        |c| c.aeronefs[1].treuil = c.aeronefs[0].treuil,
        |c| c.aeronefs[0].heliportage.as_mut().unwrap().chargement = 0.0,
        |c| (c.aeronefs[1].places, c.aeronefs[1].heliportage) = (20, c.aeronefs[0].heliportage),
        |c| (c.aeronefs[1].soute, c.aeronefs[1].elingue) = (None, c.aeronefs[0].elingue),
        |c| c.aeronefs[0].saut.as_mut().unwrap().descente = -6.0,
        |c| c.aeronefs[1].saut = c.aeronefs[0].saut,
        // Une éjection sans équipage, d'un véhicule, d'une unité inconnue, sans voile, ou d'un hélicoptère.
        |c| c.aeronefs[1].ejection.as_mut().unwrap().equipage.clear(),
        |c| c.aeronefs[1].ejection.as_mut().unwrap().equipage = vec![IdUnite(2)],
        |c| c.aeronefs[1].ejection.as_mut().unwrap().equipage = vec![IdUnite(99)],
        |c| c.aeronefs[1].ejection.as_mut().unwrap().equipage = vec![IdUnite(0); MAX_EQUIPAGE + 1],
        |c| c.aeronefs[1].ejection.as_mut().unwrap().descente = 0.0,
        |c| c.aeronefs[0].ejection = c.aeronefs[1].ejection.clone(),
        // Une catapulte pour qui a des passagers, ou une piste.
        |c| c.aeronefs[0].catapulte = true,
        |c| c.aeronefs[1].catapulte = true,
        // Un entretien sans intervalle, sans durée, ou d'une ressource inconnue.
        |c| c.aeronefs[0].entretien.as_mut().unwrap().intervalle = 0.0,
        |c| c.aeronefs[0].entretien.as_mut().unwrap().travail.duree = 0.0,
        |c| c.aeronefs[0].entretien.as_mut().unwrap().travail.cout[0].0 = IdRessource(99),
        |c| c.lieux[0].atelier.as_mut().unwrap().postes = 0,
        |c| c.lieux[0].atelier.as_mut().unwrap().rayon = -1.0,
        |c| c.aeronefs[1].ravitailleur.as_mut().unwrap().tuyaux = 0,
        |c| c.aeronefs[0].ravitailleur = c.aeronefs[1].ravitailleur,
        |c| c.unites[2].vehicule.as_mut().unwrap().masse = 0.0,
        |c| c.aeronefs[0].largage.as_mut().unwrap().plateforme = IdConstruction(9),
        |c| c.scenarios[0].aeronefs[0].genre = IdAeronef(1),
        // Nouvelles unités : obus incendiaire, groupe nul, écart sans guidage sous la précision,
        // infirmier en véhicule, guidage, drones et expérience hors bornes, stabilisation et risques > 1.
        |c| c.armes[2].munitions[0].incendiaire = true,
        |c| c.armes[1].groupe_min = 0,
        // Arme servie à deux : distance nulle, plus prompt ou plus juste seul, en tourelle, au tir indirect.
        |c| c.armes[0].servie.as_mut().unwrap().portee = 0.0,
        |c| c.armes[0].servie.as_mut().unwrap().rechargement_seul = 0.5,
        |c| c.armes[0].servie.as_mut().unwrap().precision_seul = 1.5,
        |c| c.armes[1].servie = c.armes[0].servie,
        |c| c.armes[2].servie = c.armes[0].servie,
        // Des coups à passer pour une arme qui se sert seul, dans un véhicule, à bord d'un aéronef.
        |c| (c.armes[0].servie, c.unites[0].armes[0].a_passer) = (None, true),
        |c| c.unites[2].armes[1].a_passer = true,
        |c| c.aeronefs[0].armes[0].dotation.a_passer = true,
        |c| c.bombes[0].ecart_sans_guidage = 5.0,
        |c| c.unites[2].infirmier = true,
        // Mécanicien en véhicule, trop loin de son travail, qui ne sert à rien, ou d'une équipe sans fin.
        |c| c.unites[2].mecanicien = c.unites[1].mecanicien,
        |c| c.unites[1].mecanicien.as_mut().unwrap().portee = 201.0,
        |c| c.unites[1].mecanicien.as_mut().unwrap().gain = 0.0,
        |c| c.unites[1].mecanicien.as_mut().unwrap().equipe = 0,
        |c| c.unites[1].mecanicien.as_mut().unwrap().equipe = 17,
        // Civil en véhicule, ou sans les règles des colons.
        |c| c.unites[2].civil = true,
        |c| (c.unites[1].civil, c.colons) = (true, None),
        |c| c.unites[0].guidage = -1.0,
        |c| c.unites[0].guidage = 50_000.0,
        |c| c.unites[1].reconnaissance = 9_000.0,
        |c| c.unites[0].experience = 1.5,
        |c| c.unites[0].commandement = -1.0,
        |c| c.unites[0].commandement = 600.0,
        |c| c.unites[2].commandement = 100.0,
        // Groupes constitués : un rang sauté, un navire et un aéronef du même groupe, les patrouilles avant les groupes
        // navals ; un modèle de formation de cet échelon.
        |c| c.scenarios[0].aeronefs[0].groupe = Some(2),
        |c| c.scenarios[0].aeronefs[0].groupe = Some(0),
        |c| (c.scenarios[0].navires[0].groupe, c.scenarios[0].aeronefs[0].groupe) = (Some(1), Some(0)),
        |c| c.formations[1].echelon = Echelon::Patrouille,
        |c| c.sante.as_mut().unwrap().stabilisation = 1.5,
        |c| c.sante.as_mut().unwrap().moral_en_sac = 1.5,
        |c| c.sante.as_mut().unwrap().risque_brulure = 1.5,
        |c| c.sante.as_mut().unwrap().risque_effondrement = 1.5,
        // Inventaire : celui d'un véhicule, sans place, négatif, non fini, trop petit pour le plein
        // (son sac à dos en moins, trop d'eau).
        |c| c.unites[2].inventaire = c.unites[0].inventaire,
        |c| c.unites[0].inventaire.as_mut().unwrap().porte.volume = 0.0,
        |c| c.unites[0].inventaire.as_mut().unwrap().provisions.materiel = -1.0,
        |c| c.unites[0].inventaire.as_mut().unwrap().provisions.piles = -1.0,
        |c| c.unites[0].inventaire.as_mut().unwrap().provisions.sacs = -1.0,
        |c| c.unites[0].inventaire.as_mut().unwrap().sac.as_mut().unwrap().masse = f32::NAN,
        |c| c.unites[0].inventaire.as_mut().unwrap().sac = None,
        |c| c.unites[0].inventaire.as_mut().unwrap().provisions.eau = 80.0,
        // Plafond, reconnaissance et guidage d'un aéronef hors bornes.
        |c| c.aeronefs[1].plafond = -1.0,
        |c| c.aeronefs[1].plafond = 5_000.0,
        |c| c.aeronefs[1].guidage = -1.0,
        |c| c.aeronefs[1].guidage = 50_000.0,
        |c| c.aeronefs[1].reconnaissance = -1.0,
        |c| c.aeronefs[1].reconnaissance = 9_000.0,
        // Formations (D-01) : subordonnée d'un échelon égal ou plus grand, inconnue ou en nombre
        // nul ; formation vide ; écart nul, trop grand ou non fini ; membre inconnu ; ordre des
        // identifiants ; effectif trop grand ; trop d'entrées ; scénario : modèle, régiment ou
        // navire inconnu.
        |c| c.formations[2].elements[0].modele = IdFormation(0),
        |c| c.formations[2].elements[0].modele = IdFormation(2),
        |c| c.formations[2].elements[0].modele = IdFormation(3),
        |c| c.formations[2].elements[0].nombre = 0,
        |c| c.formations[2].elements.clear(),
        |c| c.formations[1].ecart = 0.0,
        |c| c.formations[1].ecart = 9_000.0,
        |c| c.formations[1].ecart = f32::NAN,
        |c| c.formations[1].membres[0] = IdUnite(9),
        |c| c.formations[1].id = c.formations[0].id.clone(),
        |c| {
            c.formations[1].membres = vec![IdUnite(1); 40];
            c.formations[0].elements[0].nombre = (MAX_EFFECTIF_FORMATION / 120 + 1) as u8;
        },
        |c| c.formations[0].elements = vec![ElementFormation { modele: IdFormation(1), nombre: 1 }; 17],
        // Instruction (G-06) : sans durée, expérience hors bornes, de personne, d'un type inconnu ou d'un
        // véhicule, dans le désordre ; d'une formation qui a un véhicule, ou une subordonnée qui en a un.
        |c| c.formations[1].instruction.as_mut().unwrap().duree = 0.0,
        |c| c.formations[1].instruction.as_mut().unwrap().experience = 1.5,
        |c| c.formations[1].instruction.as_mut().unwrap().depuis.clear(),
        |c| c.formations[1].instruction.as_mut().unwrap().depuis = vec![IdUnite(9)],
        |c| c.formations[1].instruction.as_mut().unwrap().depuis = vec![IdUnite(2)],
        |c| c.formations[1].instruction.as_mut().unwrap().depuis.reverse(),
        |c| c.formations[1].membres[2] = IdUnite(2),
        |c| {
            c.formations[2].instruction = c.formations[1].instruction.take();
            c.formations[1].membres[2] = IdUnite(2);
        },
        // Types de lieux : catégorie inconnue, noms dans le désordre, vides ou en capitales, sans emprise,
        // gardé par un véhicule ou un régiment inconnu, deux sans nom dans la même catégorie.
        |c| c.lieux[0].categorie = 14,
        |c| c.lieux[2].noms.reverse(),
        |c| c.lieux[2].noms[0].clear(),
        |c| c.lieux[2].noms[1] = "Naval".into(),
        |c| c.lieux[0].rayon = 0.0,
        |c| c.lieux[0].unites = vec![IdUnite(9)],
        |c| c.lieux[3].regiments = vec![IdRegiment(9)],
        |c| c.lieux[2].noms.clear(),
        |c| c.scenarios[0].formations[0].modele = IdFormation(3),
        |c| c.scenarios[0].formations[0].regiment = Some(IdRegiment(1)),
        |c| c.scenarios[0].formations[0].navire = Some(2),
        // Navires (G-06, D-03, A-11) : temps, charge ou mer négatifs, temps bord à bord sur un autre qu'un engin ;
        // stocks en cale : inconnus, en double, nuls ; nom trop long.
        |c| c.navires[0].chargement = -1.0,
        |c| c.navires[0].charge = f32::NAN,
        |c| c.navires[1].chargement = 60.0,
        // Plus de colons que de places ; un navire du scénario en a trop ; des réfugiés en métropole.
        |c| c.navires[1].colons = 451,
        |c| c.navires[1].colons = 399,
        |c| c.scenarios[0].refugies[0] = 1,
        |c| c.navires[1].charge = -1.0,
        |c| c.navires[0].mer = -1.0,
        |c| c.aeronefs[0].souffle = [0.0, 4.0],
        |c| c.aeronefs[0].souffle = [4.0, 1.5],
        |c| c.aeronefs[0].reparation.duree = 0.0,
        |c| c.navires[0].souffle = [0.0, 12.0],
        |c| c.navires[0].souffle = [12.0, 5.0],
        |c| c.navires[0].allure_avarie = 0.0,
        |c| c.navires[0].allure_avarie = 1.1,
        |c| c.navires[1].reparation.duree = 0.0,
        |c| c.navires[1].reparation.cout[0].0 = IdRessource(999),
        |c| c.unites[0].ravitaillement = -1.0,
        |c| c.unites[0].ravitaillement = 5_001.0,
        // De la terre qui se poserait en moins de rien.
        |c| c.constructions[2].remblai = -1.0,
        |c| c.constructions[2].remblai = f32::NAN,
        |c| c.scenarios[0].navires[0].stocks[0].0 = IdRessource(999),
        |c| c.scenarios[0].navires[0].stocks[1].0 = IdRessource(0),
        |c| c.scenarios[0].navires[0].stocks[0].1 = 0.0,
        |c| c.scenarios[0].navires[0].nom = "x".repeat(65),
    ];
    for (k, f) in cas.iter().enumerate() {
        let mut c = contenu();
        f(&mut c);
        assert!(Catalogue::new(c).is_err(), "cas {k}");
    }
    let bon = Catalogue::new(contenu()).unwrap();
    let mut b = bon.octets().to_vec();
    b.push(0);
    assert!(Catalogue::decode(&b).is_err(), "octet en trop");
    b.pop();
    b[4] = beta1_common::catalogue::FORMAT + 1;
    assert!(Catalogue::decode(&b).is_err(), "format inconnu");
    for n in 0..bon.octets().len() {
        assert!(Catalogue::decode(&bon.octets()[..n]).is_err(), "tronqué à {n}");
    }
}

#[test]
fn plans() {
    let c = Catalogue::new(contenu()).unwrap();
    assert_eq!(c.plan_id("poste-de-combat"), Some(0));
    assert_eq!(c.plan_id("fob"), None);
    let p = &c.plans()[0];
    let pivot = Pos { tile: TileId { ix: 146, iy: 6839 }, local: [499.0, 0.0] };
    // Sans rotation : les décalages tels quels, la pile au pivot, le Bremer à 3 m à l'est.
    let e = p.poser(pivot, 0);
    assert_eq!(e.len(), 3);
    assert_eq!((e[0].0, e[0].2, e[0].3), (IdConstruction(2), 0, 0));
    assert_eq!((e[1].3, e[1].1), (1, pivot.normalized()));
    assert!((pivot.vector_to(e[2].1)[0] - 3.0).abs() < 1e-3 && (pivot.vector_to(e[2].1)[1] + 1.5).abs() < 1e-3);
    // Il déborde sur la tile voisine : position normalisée.
    assert_eq!(e[2].1.tile.ix, 147);
    // Un quart de tour (sens direct) : l'est devient le nord, les caps tournent avec.
    let e = p.poser(pivot, 64);
    let v = pivot.vector_to(e[2].1);
    assert!((v[0] - 1.5).abs() < 1e-3 && (v[1] - 3.0).abs() < 1e-3, "{v:?}");
    assert_eq!(e[2].2, 128);
    // Un élément hors du type (niveau au-delà) ou un plan vide : refusés.
    let mut x = contenu();
    x.plans[0].elements[2].niveau = 1;
    assert!(Catalogue::new(x).is_err());
    let mut x = contenu();
    x.plans[0].elements.clear();
    assert!(Catalogue::new(x).is_err());
}

#[test]
fn ponts_et_armes_de_bord() {
    let refuse = |change: &dyn Fn(&mut Contenu)| {
        let mut c = contenu();
        change(&mut c);
        assert!(Catalogue::new(c).is_err());
    };
    // Spot hors du pont, pont sans hauteur, soute d'aviation sans pont.
    refuse(&|c| c.navires[1].pont = Some(PontEnvol { hauteur: 15.6, spots: vec![[120.0, 0.0]], avions: false }));
    refuse(&|c| c.navires[1].pont = Some(PontEnvol { hauteur: 0.0, spots: vec![[0.0, 0.0]], avions: false }));
    refuse(&|c| c.navires[1].pont = None);
    // Un moteur qui ne boit rien, un carburant et une arme inconnus, un canon sans obus ou qui tire droit.
    let moteur = |c: &mut Contenu, f: &dyn Fn(&mut Propulsion)| c.navires[1].propulsion.iter_mut().for_each(f);
    refuse(&|c| moteur(c, &|p| p.consommation = 0.0));
    refuse(&|c| moteur(c, &|p| p.seuil_bas = 1.5));
    refuse(&|c| moteur(c, &|p| p.carburant = IdRessource(9999)));
    refuse(&|c| c.navires[1].canon = Some(CanonNaval { arme: IdArme(9999), dotation: 1 }));
    refuse(&|c| c.navires[1].canon = Some(CanonNaval { arme: IdArme(0), dotation: 1 }));
    refuse(&|c| c.navires[1].canon = Some(CanonNaval { arme: IdArme(2), dotation: 0 }));
    refuse(&|c| c.navires[1].ravitailleur = Some(Ravitailleur { portee: 0.0, debit: 1.0 }));
    // Secteur vide, secteur de plus d'un tour, aéronef armé trop haut pour un tir vu.
    refuse(&|c| c.aeronefs[0].armes[0].ouverture = 0.0);
    refuse(&|c| c.aeronefs[0].armes[1].axe = 4.0);
    refuse(&|c| c.aeronefs[0].hauteur_croisiere = 300.0);
}

#[test]
fn eau_et_feu() {
    let eau = Extinction { rayon: 8.0, duree: 600.0, retardant: false };
    // Un avion qui largue de l'eau et écope, une lance à incendie et ses tuyaux, un pompier.
    let pompiers = || {
        let mut c = contenu();
        let largage = LargageEau { extinction: eau, litres: 500.0, hauteur: 40.0 };
        let charge =
            Charge { rendement: 0.0, bruit: 0.0, eclats: None, incendiaire: None, cratere: None, ..c.bombes[0].charge };
        c.bombes.push(TypeBombe { id: "z-eau".into(), charge, eau: Some(largage), ..c.bombes[0].clone() });
        c.aeronefs[1].chargements.push(Chargement { id: "eau".into(), bombe: Some(IdBombe(3)), nombre: 12 });
        // Sa soute vide, il prend des passagers.
        c.aeronefs[1].chargements.push(Chargement { id: "transport".into(), bombe: None, nombre: 0 });
        c.aeronefs[1].places = 64;
        c.aeronefs[1].ecopage = Some(Ecopage { longueur: 1200.0, rayon: 30_000.0 });
        c.armes[0].munitions[0].extinction = Some(eau);
        c.armes[0].tuyaux = 80.0;
        c.unites[1].respirateur = true;
        c
    };
    let c = Catalogue::new(pompiers()).unwrap();
    assert_eq!(Catalogue::decode(c.octets()).unwrap(), c);
    assert_eq!(c.bombe(IdBombe(3)).map(TypeBombe::quantite), Some(500.0));
    let a = c.aeronef(IdAeronef(1)).unwrap();
    assert_eq!((a.emport(2), a.emport(3)), (Some((IdBombe(3), 12)), None));
    assert_eq!([2, 3, 4].map(|k| a.transporte(k)), [false, true, false]);
    // Sans chargement vide, on y monte toujours.
    assert!(c.aeronef(IdAeronef(0)).is_some_and(|a| a.transporte(0)));
    assert_eq!(c.bombe(IdBombe(0)).map(TypeBombe::quantite), Some(1.0));
    assert!(c.armes()[0].lance() && !c.armes()[1].lance());
    assert_eq!(c.feu(), Some(&FEU));
    assert_eq!((c.gravats(), c.crateres(), c.colons()), (Some(&GRAVATS), Some(&CRATERES), Some(&COLONS)));
    let cas: &[fn(&mut Contenu)] = &[
        // De l'eau qui explose ; une bombe sans rendement ; un largage sans eau, au sol, trop large.
        |c| c.bombes[3].charge.rendement = 1.0,
        |c| c.bombes[3].charge.cratere = Some(2.0),
        |c| c.bombes[3].eau = None,
        |c| c.bombes[3].eau.as_mut().unwrap().litres = 0.0,
        |c| c.bombes[3].eau.as_mut().unwrap().hauteur = 0.0,
        |c| c.bombes[3].eau.as_mut().unwrap().extinction.rayon = 51.0,
        // Deux chargements vides ; un seul, sans place à donner.
        |c| c.aeronefs[1].chargements[0].bombe = None,
        |c| c.aeronefs[1].places = 0,
        // Écopage d'un avion sans eau, qui n'a que du retardant, d'un hélicoptère, sans longueur.
        |c| c.aeronefs[1].chargements.truncate(2),
        |c| c.bombes[3].eau.as_mut().unwrap().extinction.retardant = true,
        |c| c.aeronefs[1].voilure_fixe = None,
        |c| c.aeronefs[1].ecopage.as_mut().unwrap().longueur = 0.0,
        // Lance incendiaire, explosive, ou qui tire aussi des balles ; durée négative.
        |c| c.armes[0].munitions[0].incendiaire = true,
        |c| c.armes[0].munitions[0].rayon_effet = 2.0,
        |c| c.armes[1].munitions[1].extinction = c.armes[0].munitions[0].extinction,
        |c| c.armes[0].munitions[0].extinction.as_mut().unwrap().duree = -1.0,
        // Tuyaux d'un fusil, trop longs ; respirateur d'un véhicule.
        |c| c.armes[1].tuyaux = 10.0,
        |c| c.armes[0].tuyaux = 501.0,
        |c| c.unites[2].respirateur = true,
        // Règles du feu hors bornes.
        |c| c.feu.as_mut().unwrap().eau_batiment = 0.0,
        |c| c.feu.as_mut().unwrap().densite = 1.5,
        |c| c.feu.as_mut().unwrap().surface = 0.0,
        |c| c.feu.as_mut().unwrap().aspiration = f32::NAN,
    ];
    for (k, f) in cas.iter().enumerate() {
        let mut c = pompiers();
        f(&mut c);
        assert!(Catalogue::new(c).is_err(), "cas {k}");
    }
}

#[test]
fn obus_eclairant() {
    let eclairant = || {
        let mut c = contenu();
        let charge =
            Charge { rendement: 0.0, bruit: 0.0, eclats: None, incendiaire: None, cratere: None, ..c.bombes[0].charge };
        let fusee = Fusee { rayon: 500.0, duree: 60.0, hauteur: 600.0, attirance: 2000.0 };
        c.bombes.push(TypeBombe { id: "z-fusee".into(), charge, fusee: Some(fusee), ..c.bombes[0].clone() });
        c
    };
    let c = Catalogue::new(eclairant()).unwrap();
    assert_eq!(Catalogue::decode(c.octets()).unwrap(), c);
    assert!(c.bombe(IdBombe(3)).unwrap().inerte() && !c.bombe(IdBombe(0)).unwrap().inerte());
    let cas: &[fn(&mut Contenu)] = &[
        // Une fusée qui explose, ou qui mouille ; sans rayon, sans durée, trop longue, au sol.
        |c| c.bombes[3].charge.rendement = 1.0,
        |c| {
            let extinction = Extinction { rayon: 8.0, duree: 600.0, retardant: false };
            c.bombes[3].eau = Some(LargageEau { extinction, litres: 500.0, hauteur: 40.0 });
        },
        |c| c.bombes[3].fusee.as_mut().unwrap().rayon = 0.0,
        |c| c.bombes[3].fusee.as_mut().unwrap().duree = 0.0,
        |c| c.bombes[3].fusee.as_mut().unwrap().duree = 1000.0,
        |c| c.bombes[3].fusee.as_mut().unwrap().hauteur = 0.0,
        |c| c.bombes[3].fusee.as_mut().unwrap().attirance = f32::NAN,
    ];
    for (k, f) in cas.iter().enumerate() {
        let mut c = eclairant();
        f(&mut c);
        assert!(Catalogue::new(c).is_err(), "cas {k}");
    }
}

#[test]
fn un_vehicule_sanitaire_a_des_places() {
    let avec = |f: &dyn Fn(&mut Motorisation)| {
        let mut c = contenu();
        let v = c.unites[2].vehicule.as_mut().unwrap();
        (v.conducteur, v.ouvert, v.soins) = (false, None, true);
        f(v);
        Catalogue::new(c)
    };
    let lu = Catalogue::decode(avec(&|_| {}).unwrap().octets()).unwrap();
    let v = lu.unites()[2].vehicule.as_ref().unwrap();
    assert_eq!((v.soins, v.conducteur, v.places), (true, false, 9));
    assert!(avec(&|v| (v.places, v.tireurs) = (0, 0)).is_err(), "personne à soigner");
    // Une ambulance trouvée sur la route : ni équipage, ni abri.
    let trouvee = avec(&|v| (v.conducteur, v.ouvert) = (true, Some(Ouvert { equipage: 0 }))).unwrap();
    let lu = Catalogue::decode(trouvee.octets()).unwrap();
    let v = lu.unites()[2].vehicule.as_ref().unwrap();
    assert!(v.soins && v.conducteur);
}

#[test]
fn vue_de_nuit_selon_les_piles() {
    let c = Catalogue::new(contenu()).unwrap();
    let [chef, optique] = [0, 1].map(|k| c.unite(IdUnite(k)).unwrap());
    assert_eq!((optique.nuit(0.1), optique.nuit(0.0)), (None, Some(YEUX)));
    assert_eq!(chef.nuit(0.0), None, "sa vision de nuit ne tient pas à des piles");
}

#[test]
fn les_drones_volent_sur_les_piles() {
    let mut x = contenu();
    x.unites[1].optique = false;
    let c = Catalogue::decode(Catalogue::new(x).unwrap().octets()).unwrap();
    let telepilote = c.unite(IdUnite(1)).unwrap();
    assert_eq!((telepilote.drones(0.1), telepilote.drones(0.0)), (2000.0, 0.0));
    assert_eq!(c.unite(IdUnite(0)).unwrap().drones(1.0), 0.0, "sans drones");
}

#[test]
fn essences_et_peuplements() {
    let c = Catalogue::new(contenu()).unwrap();
    let (essences, peuplements) = arbres();
    assert_eq!((c.essences(), c.peuplements()), (&essences[..], &peuplements[..]));
    let cas: &[fn(&mut Contenu)] = &[
        // Une essence décrite deux fois ; seuils nuls, inversés, ou si écartés qu'elle tomberait sans souffle.
        |c| c.essences[1].essence = Essence::Feuillu,
        |c| c.essences[2].chute = Some(Chute { seuils: [0.0, 2.0], ..CHUTE }),
        |c| c.essences[2].chute = Some(Chute { seuils: [2.0, 1.6], ..CHUTE }),
        |c| c.essences[2].chute = Some(Chute { seuils: [1.0, 4.0], ..CHUTE }),
        |c| c.essences[2].chute = Some(Chute { reponse: -0.1, ..CHUTE }),
        |c| c.essences[2].chute = Some(Chute { encombrement: 1.1, ..CHUTE }),
        // Deux peuplements d'une même classe, une classe inconnue ; grille sans pas, densité hors bornes.
        |c| c.peuplements[1].vegetation = 3,
        |c| c.peuplements[1].vegetation = 0,
        |c| c.peuplements[1].vegetation = 11,
        |c| c.peuplements[0].pas = 0,
        |c| c.peuplements[0].densite = 0.0,
        |c| c.peuplements[0].densite = 1.1,
        |c| c.peuplements[0].sous_etage = Some(SousEtage { densite: 1.5, hauteurs: [3.0, 9.0] }),
        |c| c.peuplements[0].sous_etage = Some(SousEtage { densite: 0.5, hauteurs: [9.0, 3.0] }),
        // Des parts qui ne font pas 1, aucune, une essence en double ou absente du catalogue ; un arbre
        // sans hauteur.
        |c| c.peuplements[0].essences[0].part = 0.5,
        |c| c.peuplements[0].essences.clear(),
        |c| c.peuplements[0].essences[0].essence = Essence::Feuillu,
        |c| c.peuplements[1].essences[0].essence = Essence::Peuplier,
        |c| c.peuplements[1].essences[0].hauteurs = [0.0, 3.0],
    ];
    for (k, casser) in cas.iter().enumerate() {
        let mut c = contenu();
        casser(&mut c);
        assert!(Catalogue::new(c).is_err(), "cas {k}");
    }
}

#[test]
fn un_drone_se_lance_par_catapulte() {
    let mut x = contenu();
    let drone = &mut x.aeronefs[0];
    (drone.catapulte, drone.places) = (true, 0);
    (drone.saut, drone.treuil, drone.elingue, drone.heliportage) = (None, None, None, None);
    let c = Catalogue::new(x).unwrap();
    assert!(Catalogue::decode(c.octets()).unwrap().aeronefs()[0].catapulte);
}

#[test]
fn une_soute_prend_des_vehicules_a_sa_mesure() {
    let c = contenu();
    let vbci = c.unites.iter().find_map(|t| t.vehicule.clone()).unwrap();
    let soute = SouteVehicules { masse: 37_000.0, longueur: 17.7, largeur: 4.0 };
    assert!(soute.accueille([], &vbci));
    // Deux tiendraient sur le plancher, mais pèsent trop.
    assert!(!soute.accueille([&vbci], &vbci));
    let leger = Motorisation { masse: 3500.0, longueur: 3.8, largeur: 2.0, ..vbci.clone() };
    assert!(soute.accueille([&leger, &leger, &leger], &leger));
    assert!(!soute.accueille([&leger, &leger, &leger, &leger], &leger));
    assert!(!soute.accueille([], &Motorisation { largeur: 4.1, ..leger }));
}

#[test]
fn des_cales_prennent_ce_pour_quoi_elles_sont_faites() {
    let unites = [UniteCompte::Litre, UniteCompte::Kilogramme, UniteCompte::Piece];
    let prend = |c: Cargaison| unites.map(|u| c.prend(u));
    assert_eq!(prend(Cargaison::Mixte), [true; 3]);
    assert_eq!(prend(Cargaison::Liquide), [true, false, false]);
    assert_eq!(prend(Cargaison::Seche), [false, true, true]);
    // Emballé, un liquide va avec le sec, jamais dans une citerne.
    let emballages = [Cargaison::Mixte, Cargaison::Liquide, Cargaison::Seche].map(Cargaison::emballages);
    assert_eq!(emballages, [true, false, true]);
}

#[test]
fn une_pente_demande_de_la_terre() {
    let c = contenu().constructions;
    let ici = Pos { tile: TileId { ix: 146, iy: 6837 }, local: [0.0; 2] };
    // Le sol monte d'un mètre pour dix vers l'est.
    let sol = |p: Pos| Some(p.local[0] / 10.0);
    let mur = TypeConstruction { longueur: 10.0, largeur: 4.0, batisseurs_min: 2, ..c[2].clone() };
    let e = Emprise::de(&mur, ici, 0);
    let a = Assise::de(&mur, &e, sol).unwrap();
    // Sa base est au coin le plus haut, un mètre au-dessus du plus bas : un demi-mètre de terre en moyenne.
    assert!((a.base - 0.5).abs() < 1e-3 && a.pente == 0.0, "{a:?}");
    assert!((a.remblai(&mur, &e) - 20.0).abs() < 1e-2, "{a:?}");
    // Vingt mètres cubes à 240 s chacun, partagés entre deux bâtisseurs.
    assert!((mur.duree_sur(20.0) - (900.0 + 2400.0)).abs() < 1e-2);
    // En travers de la pente, moins d'écart, moins de terre.
    let travers = Emprise::de(&mur, ici, 64);
    let b = Assise::de(&mur, &travers, sol).unwrap();
    assert!((b.remblai(&mur, &travers) - 8.0).abs() < 1e-2, "{b:?}");
    // Un tronçon de piste suit la pente ; un terrassement et une remise en état ne se posent pas dessus.
    let piste = TypeConstruction { piste: Some(TronconDePiste { denivele: 1.5 }), ..mur.clone() };
    let p = Assise::de(&piste, &e, sol).unwrap();
    assert!((p.pente - 0.1).abs() < 1e-3 && p.remblai(&piste, &e).abs() < 1e-3, "{p:?}");
    let fosse = TypeConstruction { terrassement: Some(TRANCHEE), ..mur.clone() };
    let comblement = TypeConstruction { remise: Some(Remise::Cratere), ..mur.clone() };
    assert_eq!((a.remblai(&fosse, &e), a.remblai(&comblement, &e)), (0.0, 0.0));
    // Un pont d'assaut va d'une rive à l'autre, sans terre.
    let pont = TypeConstruction { pont: Some(PontDuGenie::Assaut), ..mur.clone() };
    let q = Assise::de(&pont, &e, sol).unwrap();
    assert!((q.pente - 0.1).abs() < 1e-3 && q.remblai(&pont, &e) == 0.0, "{q:?}");
    // Tant que le relief d'un coin manque, on ne sait pas.
    assert_eq!(Assise::de(&mur, &e, |p| (p.local[0] > 0.0).then_some(0.0)), None);
}
