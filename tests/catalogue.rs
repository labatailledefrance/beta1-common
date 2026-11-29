//! Catalogue compilé : aller-retour, hash, refus du décodage strict.

use beta1_common::catalogue::{
    Catalogue, ClasseItineraire, Contenu, GroupeInitial, IdItineraire, IdUnite, IdZombie, Scenario, Textes, TypeUnite,
    TypeZombie,
};
use beta1_common::geo::{Pos, TileId};

fn zombie(id: &str) -> TypeZombie {
    TypeZombie {
        id: id.into(),
        vitesse_errance: 0.5,
        vitesse_course: 3.0,
        ecart_vitesse: 0.18,
        facteur_eau: 0.4,
        periode_cap: 80,
        cos_demi_cone: 0.5,
        portee_vue: 800.0,
        rayon_odorat: 10.0,
        perception_errance: 20,
        perception_chasse: 5,
        memoire_proie: 1200,
        rayon_relais: 2.5,
        fraicheur_alerte: 60,
        rayon_fumee: 2500.0,
        duree_attirance: 600,
        rayon_contact: 1.0,
        delai_zombification: 200,
    }
}

fn contenu() -> Contenu {
    Contenu {
        mods: vec![("base".into(), "0.1.0".into())],
        zombies: vec![zombie("coureur"), zombie("ordinaire")],
        scenarios: vec![Scenario {
            id: "officiel".into(),
            graine: 2030,
            densite_zombies: 1.0,
            type_zombie: IdZombie(1),
            zones_peuplees: vec![0],
            tiles_actives: vec![TileId { ix: 146, iy: 6839 }, TileId { ix: 146, iy: 6840 }],
            groupes: vec![GroupeInitial {
                position: Pos { tile: TileId { ix: 146, iy: 6839 }, local: [12.5, -3.25] },
                membres: vec![IdUnite(0), IdUnite(1), IdUnite(1)],
                rayon_degage: 50.0,
            }],
        }],
        itineraires: vec![ClasseItineraire {
            id: "camion".into(),
            masse_t: 19,
            largeur_dm: 25,
            hauteur_dm: 35,
            chenille: false,
            vmax: [90, 80, 70, 50, 30, 30, 0],
        }],
        unites: vec![
            TypeUnite {
                id: "chef-de-groupe".into(),
                itineraire: IdItineraire(0),
                vitesse_marche: 1.4,
                vitesse_course: 3.5,
            },
            TypeUnite { id: "fusilier".into(), itineraire: IdItineraire(0), vitesse_marche: 1.4, vitesse_course: 3.5 },
        ],
        textes: vec![Textes { module: "base".into(), chemin: "locales/fr/base.ftl".into(), source: "a = b\n".into() }],
    }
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
    assert_eq!(d.unite(IdUnite(0)).map(|u| u.id.as_str()), Some("chef-de-groupe"));
    assert_eq!(d.scenario("officiel").map(|s| s.groupes[0].membres.len()), Some(3));
}

#[test]
fn hash_change_avec_le_contenu() {
    let a = Catalogue::new(contenu()).unwrap();
    let mut x = contenu();
    x.textes[0].source = "a = c\n".into();
    assert_ne!(Catalogue::new(x).unwrap().hash(), a.hash());
}

#[test]
fn refus() {
    let cas: [fn(&mut Contenu); 15] = [
        |c| c.unites.swap(0, 1),
        |c| c.unites[0].itineraire = IdItineraire(1),
        |c| c.unites[0].vitesse_course = 1.0,
        |c| c.scenarios[0].groupes[0].membres = vec![IdUnite(2)],
        |c| c.scenarios[0].groupes[0].membres.clear(),
        |c| c.scenarios[0].groupes[0].rayon_degage = -1.0,
        |c| c.zombies.swap(0, 1),
        |c| c.zombies[1].id = "coureur".into(),
        |c| c.zombies[0].id = "Coureur".into(),
        |c| c.zombies[0].rayon_contact = f32::NAN,
        |c| c.scenarios[0].type_zombie = IdZombie(2),
        |c| c.scenarios[0].zones_peuplees = vec![0, 0],
        |c| c.scenarios[0].tiles_actives.reverse(),
        |c| c.textes[0].module = "autre".into(),
        |c| c.mods.push(("base".into(), "0.2.0".into())),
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
