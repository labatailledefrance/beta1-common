//! Tests du protocole et du codec.

use beta1_common::codec::{Invalid, Reader, Writer};
use beta1_common::geo::{Pos, TileId};
use beta1_common::protocol::{
    BatimentVue, CADENCE_PLEINE, ClientMessage, Correction, Depart, Destination, Ecarts, ElementPose, Estime,
    FINGERPRINT, GesteFile, Liaison, MeteoLocale, Port, Pose, RAYON_MAX, RAYON_POSE_MAX, RAYON_ZONE, RejectReason,
    ServerMessage, VITESSE_MAX, ZonePose, cap_octet, handshake, vitesse_etat,
};

/// Brest, position exacte au 1/64 m.
const BREST: Pos = Pos { tile: TileId { ix: 146, iy: 6839 }, local: [12.5, -250.25] };

/// 30 novembre 2026, 12 h UTC.
const HEURE: i64 = 1_795_867_200_000;

/// Premier code qui ne peut être celui d'aucune catégorie de lieux.
const SANS_CATEGORIE: u8 = beta1_common::lieux::MAX_CATEGORIES as u8;

fn depart() -> Depart {
    Depart {
        publication: "6a68e7e871939982".into(),
        densite: 0.75,
        zones: 1,
        sans_zombie: vec![TileId { ix: 102, iy: 6847 }, TileId { ix: 102, iy: 6848 }],
    }
}

fn welcome(tick: u64) -> ServerMessage {
    ServerMessage::Welcome {
        tick,
        heure: HEURE,
        vitesse: 1,
        camera: BREST,
        depart: depart(),
        catalogue: b"CATA".to_vec(),
        affichage: b"AFFI".to_vec(),
    }
}

fn zombies(n: usize) -> ServerMessage {
    let n16 = |k: usize| (k * 3) as u16;
    ServerMessage::Zombies {
        tick: 99,
        ancre: BREST.tile,
        total: n as u32 + 5,
        retraits: (0..n).map(|k| n16(k) + 1).collect(),
        poses: (0..n).map(|k| Pose { n: n16(k), d: [k as i16 * 7 - 3000, -(k as i16)], cap: k as u8, ve: 9 }).collect(),
        corrections: (0..n)
            .map(|k| Correction { n: n16(k) + 2, d: [(k % 100) as i8, -((k % 100) as i8)], cap: 3, ve: k as u8 })
            .collect(),
    }
}

#[test]
fn aller_retour_des_messages() {
    for c in [ClientMessage::Hello { fingerprint: FINGERPRINT }, ClientMessage::Vue { centre: BREST, rayon: 800.0 }] {
        assert_eq!(ClientMessage::decode(&c.encode()), Ok(c));
    }
    for s in [
        welcome(42),
        ServerMessage::Rejected { reason: RejectReason::Version },
        ServerMessage::State { tick: u64::MAX, joueurs: 1000, cadence: CADENCE_PLEINE },
        ServerMessage::State { tick: 7, joueurs: 0, cadence: 12 },
        ServerMessage::Meteo { tick: 3, meteo: MeteoLocale::CALME },
        ServerMessage::Meteo {
            tick: 4,
            meteo: MeteoLocale {
                vent: [-128, 127],
                rafales: 255,
                temperature: -40,
                humidite: 100,
                nuages: 100,
                pluie: 255,
                neige: 0,
                etages: [100, 0, 50],
                plafond: 3,
                vents: [[-128, 127], [0, 1], [-1, 60]],
                vagues: 142,
            },
        },
        zombies(0),
        zombies(800),
        ServerMessage::Zombies {
            tick: 1,
            ancre: BREST.tile,
            total: 1,
            retraits: vec![u16::MAX],
            poses: vec![],
            corrections: vec![],
        },
    ] {
        assert_eq!(ServerMessage::decode(&s.encode()), Ok(s));
    }
}

#[test]
fn rayon_de_vue_borne() {
    // L'aide borne ; le décodeur refuse ce qui sort des bornes.
    assert_eq!(ClientMessage::vue(BREST, 1e9), ClientMessage::Vue { centre: BREST, rayon: RAYON_MAX });
    assert_eq!(ClientMessage::vue(BREST, -3.0), ClientMessage::Vue { centre: BREST, rayon: 0.0 });
    assert_eq!(ClientMessage::vue(BREST, f32::NAN), ClientMessage::Vue { centre: BREST, rayon: RAYON_MAX });
    for rayon in [1e9, -3.0, -0.0] {
        assert!(ClientMessage::decode(&ClientMessage::Vue { centre: BREST, rayon }.encode()).is_err(), "{rayon}");
    }
}

/// Trouvé par le fuzzing : une vue de rayon négatif ne doit pas se décoder (elle se réencodait autrement).
#[test]
fn regression_fuzzing_rayon_negatif() {
    // Base64 : AgAAAAAAAAAAAAAAAAC12P0=
    let b = [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xB5, 0xD8, 0xFD];
    assert!(ClientMessage::decode(&b).is_err());
}

/// Une cadence nulle ou au-delà de 100 % n'a pas de sens (A-02) : refusée.
#[test]
fn cadence_hors_bornes_refusee() {
    for cadence in [0, CADENCE_PLEINE + 1, u8::MAX] {
        let b = ServerMessage::State { tick: 1, joueurs: 1, cadence }.encode();
        assert!(ServerMessage::decode(&b).is_err(), "cadence {cadence}");
    }
}

#[test]
fn position_hors_de_la_tile_refusee() {
    // Locale de 31 999 / 64 = 499,98 m : acceptée ; 32 000 / 64 = 500 m : refusée.
    let mut w = Writer::default();
    w.tile(BREST.tile);
    w.i16(31_999);
    w.i16(-32_000);
    assert!(Reader::new(&w.buf).pos().is_ok());
    let mut w = Writer::default();
    w.tile(BREST.tile);
    w.i16(32_000);
    w.i16(0);
    assert!(Reader::new(&w.buf).pos().is_err());
}

#[test]
fn numeros_canoniques() {
    use beta1_common::codec::Writer;
    // Numéro au-delà de u16 : refusé.
    let mut w = Writer::default();
    w.u8(4);
    w.u64(1);
    w.tile(BREST.tile);
    w.u32(0);
    w.varint(1);
    w.varint(70_000);
    w.varint(0);
    w.varint(0);
    assert!(ServerMessage::decode(&w.buf).is_err());
    // 800 poses, retraits et corrections : environ 7 + 1 + 5 octets chacun, numéros compris.
    let b = zombies(800).encode();
    assert!(b.len() < 800 * 15, "{} octets", b.len());
}

#[test]
fn estime_et_pose() {
    // Vers l'est à 2 m/s : 2 m par seconde, 4 m au plus (2 s d'estime).
    let e = Estime { pos: BREST, tick: 100, cap: cap_octet(0.0), ve: vitesse_etat(2.0, 0) };
    assert_eq!((e.vitesse(), e.etat()), (2.0, 0));
    assert!(e.a(120).distance(BREST.offset([2.0, 0.0])) < 1e-3);
    assert!(e.a(1000).distance(BREST.offset([4.0, 0.0])) < 1e-3);
    assert_eq!(e.a(50), BREST, "avant son tick : la position connue");
    assert_eq!(cap_octet(-std::f32::consts::FRAC_PI_2), 192);
    assert_eq!(vitesse_etat(99.0, 7), 63 << 2 | 3);
    // Pose au 1/10 m ; au-delà de 3,2 km, pas représentable.
    let p = BREST.offset([-731.23, 412.06]);
    let pose = Pose::new(4, BREST.tile, p, 0, 0).unwrap();
    assert!(pose.pos(BREST.tile).distance(p) < 0.08);
    assert_eq!(Pose::new(4, BREST.tile, BREST.offset([4000.0, 0.0]), 0, 0), None);
    let c = Correction { n: 4, d: [-127, 15], cap: 0, ve: 0 };
    assert!(c.pos(BREST).distance(BREST.offset([-12.7, 1.5])) < 1e-3);
}

#[test]
fn handshake_selon_le_fingerprint() {
    let bon = ClientMessage::Hello { fingerprint: FINGERPRINT }.encode();
    assert_eq!(handshake(&bon, 7, HEURE, 1, BREST, &depart(), b"CATA", b"AFFI"), welcome(7));
    let mut autre = FINGERPRINT;
    autre[0] ^= 1;
    let mauvais = ClientMessage::Hello { fingerprint: autre }.encode();
    assert_eq!(
        handshake(&mauvais, 7, HEURE, 1, BREST, &depart(), b"CATA", b"AFFI"),
        ServerMessage::Rejected { reason: RejectReason::Version }
    );
    assert_eq!(
        handshake(&[0xFF], 7, HEURE, 1, BREST, &depart(), b"CATA", b"AFFI"),
        ServerMessage::Rejected { reason: RejectReason::Invalid }
    );
    // Une vue avant le Hello : refusée.
    let vue = ClientMessage::Vue { centre: BREST, rayon: 1.0 }.encode();
    assert_eq!(
        handshake(&vue, 7, HEURE, 1, BREST, &depart(), b"CATA", b"AFFI"),
        ServerMessage::Rejected { reason: RejectReason::Invalid }
    );
}

#[test]
fn toute_troncature_est_refusee_sans_paniquer() {
    for b in [welcome(1 << 40).encode(), zombies(3).encode()] {
        for n in 0..b.len() {
            assert!(ServerMessage::decode(&b[..n]).is_err());
        }
        let mut long = b.clone();
        long.push(0);
        assert!(ServerMessage::decode(&long).is_err());
    }
    let b = ClientMessage::Vue { centre: BREST, rayon: 3.0 }.encode();
    for n in 0..b.len() {
        assert!(ClientMessage::decode(&b[..n]).is_err());
    }
}

#[test]
fn troncature_du_welcome() {
    let b = welcome(1 << 40).encode();
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    let mut long = b.clone();
    long.push(0);
    assert!(ServerMessage::decode(&long).is_err());
}

#[test]
fn varints_et_longueurs_hostiles() {
    // 11 octets de continuation : refusé.
    assert!(Reader::new(&[0xFF; 11]).varint().is_err());
    // Longueur annoncée plus grande que le message : refusé sans allouer.
    let mut w = Writer::default();
    w.varint(u64::MAX);
    assert!(Reader::new(&w.buf).string().is_err());
    // Flottant non fini : refusé.
    assert!(Reader::new(&f32::NAN.to_le_bytes()).f32().is_err());
}

#[test]
fn positions_au_soixante_quatrieme_de_metre() {
    let p = Pos::new(TileId::from_zone(0, 652, 6862).map_or(0, |t| t.ix), 6862, 499.99, -500.0);
    let mut w = Writer::default();
    w.pos(p);
    let q = Reader::new(&w.buf).pos().unwrap();
    assert!(p.distance(q) < 0.02, "{p:?} {q:?}");
    let loin = Pos::new(0, 0, 1499.0, -1500.2);
    assert_eq!(loin.tile, TileId { ix: 1, iy: -2 });
    assert!((-500.0..500.0).contains(&loin.local[0]) && (-500.0..500.0).contains(&loin.local[1]));
}

fn densites() -> ServerMessage {
    use beta1_common::protocol::{CASES_DENSITE, DensiteTile};
    let mut a = vec![0u8; CASES_DENSITE * CASES_DENSITE];
    a[0] = 1;
    a[17] = 200;
    a[399] = 255;
    let pleine = (0..CASES_DENSITE * CASES_DENSITE).map(|k| (k % 250 + 1) as u8).collect();
    let vide = vec![0u8; CASES_DENSITE * CASES_DENSITE];
    ServerMessage::Densites {
        tick: 40,
        tiles: vec![
            DensiteTile { tile: BREST.tile, niveaux: a },
            DensiteTile { tile: TileId { ix: 147, iy: 6839 }, niveaux: pleine },
            DensiteTile { tile: TileId { ix: 148, iy: 6839 }, niveaux: vide },
        ],
    }
}

#[test]
fn densites_aller_retour_et_taille() {
    let d = densites();
    let b = d.encode();
    assert_eq!(ServerMessage::decode(&b), Ok(d.clone()));
    let ServerMessage::Densites { tiles, .. } = &d else { panic!() };
    // Tailles exactes : type, tick, nombre de tiles, puis chaque tile.
    assert_eq!(b.len(), 1 + 8 + 1 + tiles.iter().map(|t| t.taille()).sum::<usize>());
    // La tile pleine part en encodage plein (409 octets), les autres en creux.
    assert!(tiles[1].plein() && !tiles[0].plein() && !tiles[2].plein());
    assert_eq!(tiles[1].taille(), 8 + 1 + 400);
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
}

#[test]
fn tiles_actives_aller_retour() {
    use beta1_common::protocol::{ActivesVues, COTE_ACTIVES};
    let demi = COTE_ACTIVES / 2;
    let t = |dx, dy| TileId { ix: BREST.tile.ix + dx, iy: BREST.tile.iy + dy };
    // La vue, les coins du carré, et une tile de l'autre côté du bord.
    let actives = [t(0, 0), t(3, -7), t(-demi, -demi), t(demi - 1, demi - 1), t(demi, 0)];
    let v = ActivesVues::autour(BREST.tile, |x| actives.contains(&x));
    assert_eq!(v.coin, t(-demi, -demi));
    for dx in -demi - 1..=demi {
        for dy in -demi - 1..=demi {
            assert_eq!(v.active(t(dx, dy)), dx < demi && actives.contains(&t(dx, dy)), "{dx}, {dy}");
        }
    }
    let m = ServerMessage::Actives(v);
    let b = m.encode();
    assert_eq!((b.len(), ServerMessage::decode(&b)), (1 + 8 + 128, Ok(m)));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    // Une vue au bout du monde ne déborde pas.
    let bout = TileId { ix: i32::MIN, iy: i32::MAX };
    assert!(ActivesVues::autour(bout, |x| x == bout).active(bout));
    assert!(!v.active(bout));
}

#[test]
fn densites_non_canoniques_refusees() {
    use beta1_common::codec::Writer;
    // Une case de niveau nul, ou au-delà de la 400e : refusées.
    for (ecart, niveau) in [(3u64, 0u8), (400, 1)] {
        let mut w = Writer::default();
        w.u8(5);
        w.u64(1);
        w.varint(1);
        w.tile(BREST.tile);
        w.u8(0);
        w.varint(1);
        w.varint(ecart);
        w.u8(niveau);
        assert!(ServerMessage::decode(&w.buf).is_err(), "écart {ecart}, niveau {niveau}");
    }
}

#[test]
fn niveaux_de_densite() {
    use beta1_common::protocol::{de_niveau, niveau};
    assert_eq!(niveau(0), 0);
    assert_eq!(niveau(1), 8);
    assert_eq!(niveau(3), 16);
    assert!(niveau(u32::MAX) == 255);
    for n in [1u32, 10, 100, 1000] {
        let e = de_niveau(niveau(n));
        assert!((e - n as f32).abs() / n as f32 <= 0.05 + 1.0 / n as f32, "{n} → {e}");
    }
}

#[test]
fn varint_non_minimal_refuse() {
    // 0 écrit sur deux octets : il ne se réencoderait pas pareil.
    assert!(Reader::new(&[0x80, 0x00]).varint().is_err());
    assert!(Reader::new(&[0xFF, 0x00]).varint().is_err());
    assert_eq!(Reader::new(&[0xFF, 0x01]).varint(), Ok(255));
    assert_eq!(Reader::new(&[0x00]).varint(), Ok(0));
}

#[test]
fn densites_mode_non_canonique_refuse() {
    use beta1_common::codec::Writer;
    // Une tile presque vide envoyée en mode plein : l'encodeur aurait pris le creux.
    let mut w = Writer::default();
    w.u8(5);
    w.u64(1);
    w.varint(1);
    w.tile(BREST.tile);
    w.u8(1);
    let mut cases = [0u8; 400];
    cases[7] = 9;
    w.bytes(&cases);
    assert!(ServerMessage::decode(&w.buf).is_err());
    // Mode inconnu.
    let mut w = Writer::default();
    w.u8(5);
    w.u64(1);
    w.varint(1);
    w.tile(BREST.tile);
    w.u8(2);
    assert!(ServerMessage::decode(&w.buf).is_err());
}

fn comptes() -> ServerMessage {
    let t = |ix, iy| TileId { ix, iy };
    ServerMessage::Comptes {
        tick: 77,
        tiles: vec![
            (t(-5, i32::MIN), 0),
            (t(-5, -4), 3),
            (t(-5, -3), 255),
            (t(146, 6839), 120),
            (t(146, 7000), 1),
            (t(2 * 2048 + 600, 1800), 9),
            (t(i32::MAX, i32::MAX), 4),
        ],
    }
}

#[test]
fn comptes_aller_retour() {
    let c = comptes();
    let b = c.encode();
    assert_eq!(ServerMessage::decode(&b), Ok(c));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    let vide = ServerMessage::Comptes { tick: 0, tiles: vec![] };
    assert_eq!(ServerMessage::decode(&vide.encode()), Ok(vide));
}

#[test]
fn comptes_non_canoniques_refuses() {
    // Deux fois la même tile : l'écart de ligne moins un ne peut pas l'écrire, et
    // une colonne qui recule déborde des varints non signés.
    let mut w = Writer::default();
    w.u8(6);
    w.u64(1);
    w.varint(2);
    w.tile(TileId { ix: 10, iy: 10 });
    w.u8(1);
    w.varint(0);
    w.varint(u64::MAX);
    w.u8(1);
    assert!(ServerMessage::decode(&w.buf).is_err());
    // Débordement de i32 par l'écart de colonne.
    let mut w = Writer::default();
    w.u8(6);
    w.u64(1);
    w.varint(2);
    w.tile(TileId { ix: i32::MAX, iy: 0 });
    w.u8(1);
    w.varint(1);
    w.svarint(0);
    w.u8(1);
    assert!(ServerMessage::decode(&w.buf).is_err());
}

#[test]
fn welcome_strict() {
    let avec = |d: Depart| {
        ServerMessage::Welcome {
            tick: 1,
            heure: -1,
            vitesse: 16,
            camera: BREST,
            depart: d,
            catalogue: Vec::new(),
            affichage: Vec::new(),
        }
        .encode()
    };
    for d in [
        Depart { publication: String::new(), ..depart() },
        Depart { publication: "6A68".into(), ..depart() },
        Depart { publication: "../x".into(), ..depart() },
        Depart { publication: "a".repeat(65), ..depart() },
        Depart { densite: -1.0, ..depart() },
        Depart { densite: -0.0, ..depart() },
        Depart { zones: 1 << 6, ..depart() },
        // Tiles sans zombie dans le désordre, ou en double : refusées.
        Depart { sans_zombie: vec![TileId { ix: 102, iy: 6848 }, TileId { ix: 102, iy: 6847 }], ..depart() },
        Depart { sans_zombie: vec![TileId { ix: 102, iy: 6847 }; 2], ..depart() },
    ] {
        assert!(ServerMessage::decode(&avec(d.clone())).is_err(), "{d:?}");
    }
    let tout = Depart { publication: "a".repeat(64), densite: 10.0, zones: 0b11_1111, sans_zombie: Vec::new() };
    assert!(ServerMessage::decode(&avec(tout)).is_ok());
    // Vitesse du temps : de 1 à VITESSE_MAX.
    for vitesse in [0, VITESSE_MAX + 1] {
        let w = ServerMessage::Welcome {
            tick: 1,
            heure: -1,
            vitesse,
            camera: BREST,
            depart: depart(),
            catalogue: Vec::new(),
            affichage: Vec::new(),
        };
        assert!(ServerMessage::decode(&w.encode()).is_err(), "vitesse {vitesse}");
    }
}

#[test]
fn zombies_au_depart() {
    let d = depart();
    let brest = BREST.tile;
    assert_eq!(d.zombies(brest, 0), 0);
    assert_eq!(d.zombies(brest, 4), 3);
    assert_eq!(d.zombies(brest, 1_000_000), 750_000);
    assert_eq!(d.zombies(TileId { ix: 102, iy: 6847 }, 800), 0, "Ouessant : sans zombie");
    let antilles = TileId::from_zone(1, 650, 1790).unwrap_or(brest);
    assert_eq!(d.zombies(antilles, 1000), 0, "outre-mer : zone non peuplée");
    assert_eq!(d.zombies(TileId { ix: 200 * 2048, iy: 0 }, 1000), 0);
    // Le pays est tombé là même où personne n'habite, et où la densité est nulle.
    assert!(d.tombee(brest) && Depart { densite: 0.0, ..depart() }.tombee(brest));
    assert!(!d.tombee(TileId { ix: 102, iy: 6847 }) && !d.tombee(TileId { ix: 200 * 2048, iy: 0 }));
}

/// L'organigramme porte le genre de toute consigne : sinon, plus personne ne lirait celui d'une formation qui l'a reçue.
fn dans_l_organigramme(m: &ClientMessage) {
    if let ClientMessage::Ordre { consigne, .. } | ClientMessage::OrdreFormation { consigne, .. } = m {
        assert!(consigne.genre() <= beta1_common::protocol::CONSIGNE_DERNIERE, "{consigne:?}");
    }
}

#[test]
fn ordres() {
    use beta1_common::protocol::{Consigne, Largage, MAX_UNITES_ORDRE, Obus};
    let rejoindre = Consigne::Rejoindre { but: BREST };
    for c in [
        ClientMessage::Ordre { unites: vec![0], consigne: Consigne::Tenir },
        ClientMessage::Ordre { unites: vec![3, 4, 900, u32::MAX], consigne: rejoindre.clone() },
        ClientMessage::Ordre { unites: (0..MAX_UNITES_ORDRE as u32).collect(), consigne: rejoindre.clone() },
        ClientMessage::Ordre { unites: vec![1, 2], consigne: Consigne::Embarquer { vehicule: 9 } },
        ClientMessage::Ordre { unites: vec![1], consigne: Consigne::Embarquer { vehicule: u32::MAX } },
        ClientMessage::Ordre { unites: vec![9], consigne: Consigne::Debarquer },
        ClientMessage::Ordre { unites: vec![9], consigne: Consigne::Entrer { tile: BREST.tile, batiment: 42 } },
        ClientMessage::Ordre { unites: vec![8, 9], consigne: Consigne::Patrouiller(huit()) },
        ClientMessage::Ordre { unites: vec![8], consigne: Consigne::Patrouiller(cercle()) },
        ClientMessage::Ordre { unites: vec![3, 4], consigne: Consigne::Parcourir(parcours(2, false)) },
        ClientMessage::OrdreFormation { formation: 3, consigne: Consigne::Parcourir(parcours(16, true)) },
        ClientMessage::Ordre {
            unites: vec![8, 9],
            consigne: Consigne::Frapper { de: BREST, a: BREST.offset([800.0, 0.0]) },
        },
        // Un chantier se pose sans unité, ou avec ses bâtisseurs.
        ClientMessage::Ordre {
            unites: vec![],
            consigne: Consigne::Construire {
                elements: vec![ElementPose { construction: 2, pos: BREST, cap: 200, niveau: 0 }],
                zone: ZonePose { centre: BREST, rayon: RAYON_ZONE },
                jeton: 0,
            },
        },
        ClientMessage::Ordre {
            unites: vec![4, 5],
            consigne: Consigne::Construire {
                elements: vec![
                    ElementPose { construction: u16::MAX, pos: BREST, cap: 0, niveau: 3 },
                    ElementPose { construction: 1, pos: BREST.offset([1.1875, 0.0]), cap: 0, niveau: 0 },
                ],
                zone: ZonePose { centre: BREST, rayon: RAYON_POSE_MAX },
                jeton: u16::MAX,
            },
        },
        ClientMessage::Ordre { unites: vec![7], consigne: Consigne::Approvisionner { zone: BREST } },
        ClientMessage::Ordre { unites: vec![4, 5], consigne: Consigne::Batir { zone: BREST } },
        ClientMessage::Ordre {
            unites: vec![7],
            consigne: Consigne::Charger {
                depot: 1,
                ressource: 12,
                quantite: 0.0,
                vers: Destination::Unite(3),
                navette: false,
            },
        },
        ClientMessage::Ordre {
            unites: vec![7, 9],
            consigne: Consigne::Charger {
                depot: 0,
                ressource: 2,
                quantite: 2500.0,
                vers: Destination::Depot(4),
                navette: true,
            },
        },
        ClientMessage::Ordre {
            unites: vec![7],
            consigne: Consigne::Charger {
                depot: 0,
                ressource: 0,
                quantite: 1.0,
                vers: Destination::Point(BREST),
                navette: false,
            },
        },
        ClientMessage::Ordre { unites: vec![7], consigne: Consigne::Decharger { vers: Destination::Depot(4) } },
        ClientMessage::Ordre { unites: vec![9], consigne: Consigne::Decharger { vers: Destination::Point(BREST) } },
        ClientMessage::Ordre { unites: vec![1, 2], consigne: Consigne::Monter },
        ClientMessage::OrdreFormation { formation: 3, consigne: Consigne::Monter },
        ClientMessage::Ordre { unites: vec![7], consigne: Consigne::Ravitailler { unite: 30, depot: 1 } },
        ClientMessage::Ordre { unites: vec![8, 9], consigne: Consigne::Decontaminer { zone: BREST } },
        ClientMessage::Ordre {
            unites: vec![7],
            consigne: Consigne::Emballer {
                depot: 1,
                ressource: 3,
                quantite: 0.0,
                colis: beta1_common::catalogue::Colis::Palette,
            },
        },
        ClientMessage::Ordre {
            unites: vec![7],
            consigne: Consigne::Emballer {
                depot: 1,
                ressource: 3,
                quantite: 200.0,
                colis: beta1_common::catalogue::Colis::Caisse,
            },
        },
        ClientMessage::Ordre {
            unites: vec![7],
            consigne: Consigne::Emballer {
                depot: 1,
                ressource: 3,
                quantite: 0.0,
                colis: beta1_common::catalogue::Colis::Conteneur,
            },
        },
        ClientMessage::Ordre {
            unites: vec![7],
            consigne: Consigne::Deballer { depot: 70_000, ressource: 3, quantite: 12.5 },
        },
        ClientMessage::Ordre { unites: vec![7], consigne: Consigne::Transvaser { vers: 30 } },
        ClientMessage::Ordre { unites: vec![7], consigne: Consigne::Depanner { vehicule: 70_000 } },
        ClientMessage::Ordre { unites: vec![7], consigne: Consigne::Deteler },
        ClientMessage::Ordre { unites: vec![7, 8], consigne: Consigne::RemettreEnRoute { pos: BREST, epave: 70_000 } },
        ClientMessage::Ordre { unites: vec![7, 8], consigne: Consigne::Poster { construction: 70_000 } },
        ClientMessage::Ordre { unites: vec![7, 8], consigne: Consigne::Eteindre { zone: BREST } },
        ClientMessage::Ordre { unites: vec![7], consigne: Consigne::Installer { zone: BREST } },
        ClientMessage::Ordre { unites: vec![7], consigne: Consigne::ChercherColons { zone: BREST } },
        ClientMessage::Ordre { unites: vec![7, 8], consigne: Consigne::Securiser { zone: BREST } },
        ClientMessage::Ordre { unites: vec![], consigne: Consigne::Mobiliser { zone: BREST, modele: 12 } },
        ClientMessage::Ordre { unites: vec![7, 8], consigne: Consigne::Instruire { modele: 12 } },
        ClientMessage::Ordre {
            unites: vec![],
            consigne: Consigne::Produire {
                categorie: 11,
                rang: 300,
                geste: GesteFile::Ajouter { recette: 4, lots: 12 },
            },
        },
        ClientMessage::Ordre {
            unites: vec![],
            consigne: Consigne::Produire { categorie: 10, rang: 0, geste: GesteFile::Retirer { place: 2, recette: 4 } },
        },
        ClientMessage::Ordre {
            unites: vec![],
            consigne: Consigne::Produire {
                categorie: 10,
                rang: 0,
                geste: GesteFile::Deplacer { place: 2, recette: 4, vers: 0 },
            },
        },
        ClientMessage::Ordre {
            unites: vec![],
            consigne: Consigne::Produire { categorie: 10, rang: 0, geste: GesteFile::Vider },
        },
        ClientMessage::Ordre {
            unites: vec![7, 9],
            consigne: Consigne::Fret(Liaison {
                de: Some(Port { categorie: 6, rang: 3_000 }),
                vers: Some(Port { categorie: 9, rang: 4 }),
                ressources: vec![1, 40],
                navette: true,
            }),
        },
        ClientMessage::Ordre {
            unites: vec![],
            consigne: Consigne::Demonter { constructions: vec![70_000, 3], annuler: false },
        },
        ClientMessage::Ordre {
            unites: vec![7],
            consigne: Consigne::Demonter { constructions: vec![4], annuler: true },
        },
        ClientMessage::Ordre { unites: vec![8, 9, 31], consigne: Consigne::TraiterCorps { site: 70_000 } },
        ClientMessage::Ordre {
            unites: vec![3, 4],
            consigne: Consigne::MissionDeFeu { centre: BREST, rayon: 300, coups: 6, obus: Obus::Explosif },
        },
        ClientMessage::Ordre {
            unites: vec![3],
            consigne: Consigne::MissionDeFeu { centre: BREST, rayon: 300, coups: 2, obus: Obus::Eclairant },
        },
        ClientMessage::Ordre {
            unites: vec![12],
            consigne: Consigne::Larguer { de: BREST, a: BREST.offset([800.0, 0.0]), quoi: Largage::Passagers },
        },
    ] {
        dans_l_organigramme(&c);
        let b = c.encode();
        assert!(b.len() <= beta1_common::protocol::MAX_CLIENT_MESSAGE);
        assert_eq!(ClientMessage::decode(&b), Ok(c));
    }
    // Aucune unité, trop d'unités, numéro au-delà de u32, consigne inconnue : refusés.
    let refuse = |b: &[u8]| assert!(ClientMessage::decode(b).is_err(), "{b:?}");
    refuse(&[3, 0, 0]);
    let trop = ClientMessage::Ordre { unites: (0..MAX_UNITES_ORDRE as u32 + 1).collect(), consigne: Consigne::Tenir };
    refuse(&trop.encode());
    refuse(&[3, 2, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F, 0, 0]);
    refuse(&[3, 1, 5, 7]);
    // Aéronef au-delà de u32, varint non minimal : refusés.
    refuse(&[3, 1, 5, 2, 0x80, 0x80, 0x80, 0x80, 0x10]);
    refuse(&[3, 1, 5, 2, 0x89, 0x00]);
    // Bâtir sans unité, chantier au-delà du dernier niveau : refusés.
    let mut b = ClientMessage::Ordre { unites: vec![1], consigne: Consigne::Batir { zone: BREST } }.encode();
    b.remove(2);
    b[1] = 0;
    refuse(&b);
    let element = ElementPose { construction: 0, pos: BREST, cap: 0, niveau: 3 };
    let mut b = ClientMessage::Ordre {
        unites: vec![],
        consigne: Consigne::Construire {
            elements: vec![element],
            zone: ZonePose { centre: BREST, rayon: RAYON_ZONE },
            jeton: 1,
        },
    }
    .encode();
    *b.last_mut().unwrap() = beta1_common::catalogue::MAX_NIVEAUX;
    refuse(&b);
    // Pose : de 1 à MAX_ELEMENTS_POSE éléments, qui tiennent dans un message.
    use beta1_common::protocol::{MAX_CLIENT_MESSAGE, MAX_ELEMENTS_POSE};
    let pose = |n: usize| ClientMessage::Ordre {
        unites: (0..MAX_UNITES_ORDRE as u32).collect(),
        consigne: Consigne::Construire {
            elements: (0..n)
                .map(|k| ElementPose {
                    pos: Pos { tile: TileId { ix: i32::MAX, iy: i32::MIN }, ..BREST },
                    cap: k as u8,
                    ..element
                })
                .collect(),
            zone: ZonePose {
                centre: Pos { tile: TileId { ix: i32::MAX, iy: i32::MIN }, ..BREST },
                rayon: RAYON_POSE_MAX,
            },
            jeton: u16::MAX,
        },
    };
    let b = pose(MAX_ELEMENTS_POSE).encode();
    assert!(b.len() <= MAX_CLIENT_MESSAGE, "{} octets", b.len());
    assert_eq!(ClientMessage::decode(&b), Ok(pose(MAX_ELEMENTS_POSE)));
    refuse(&pose(MAX_ELEMENTS_POSE + 1).encode());
    // Zone d'une pose : ni plus petite que celle d'un ordre Bâtir, ni plus grande qu'un plan.
    for rayon in [0, RAYON_ZONE - 1, RAYON_POSE_MAX + 1] {
        let zone = ZonePose { centre: BREST, rayon };
        let consigne = Consigne::Construire { elements: vec![ElementPose { niveau: 0, ..element }], zone, jeton: 1 };
        refuse(&ClientMessage::Ordre { unites: vec![], consigne }.encode());
    }
    refuse(&pose(0).encode());
    // Quantité négative, −0 ou non finie, destination inconnue : refusées.
    for quantite in [-1.0, -0.0, f32::NAN, f32::INFINITY] {
        let c = Consigne::Charger { depot: 0, ressource: 0, quantite, vers: Destination::Unite(1), navette: false };
        refuse(&ClientMessage::Ordre { unites: vec![1], consigne: c }.encode());
    }
    let mut b = ClientMessage::Ordre {
        unites: vec![1],
        consigne: Consigne::Charger {
            depot: 0,
            ressource: 0,
            quantite: 1.0,
            vers: Destination::Unite(1),
            navette: false,
        },
    }
    .encode();
    let k = b.len() - 2;
    b[k] = 3;
    refuse(&b);
    // Tronqué.
    let b = ClientMessage::Ordre { unites: vec![1, 2], consigne: rejoindre }.encode();
    for n in 0..b.len() {
        refuse(&b[..n]);
    }
}

#[test]
fn une_disposition_se_choisit_et_on_ne_decharge_que_dans_un_depot_ou_au_sol() {
    use beta1_common::protocol::{Consigne, Disposition};
    let ordre = |consigne| ClientMessage::OrdreFormation { formation: 3, consigne }.encode();
    for disposition in Disposition::TOUTES {
        let b = ordre(Consigne::Former { but: BREST, disposition });
        let Ok(ClientMessage::OrdreFormation { consigne, .. }) = ClientMessage::decode(&b) else {
            panic!("{disposition:?} : illisible")
        };
        assert_eq!((consigne.but(), &consigne), (Some(BREST), &Consigne::Former { but: BREST, disposition }));
    }
    let mut b = ordre(Consigne::Former { but: BREST, disposition: Disposition::Cercle });
    *b.last_mut().unwrap() = Disposition::TOUTES.len() as u8;
    assert!(ClientMessage::decode(&b).is_err(), "disposition inconnue");
    for vers in [Destination::Unite(4), Destination::ABord] {
        assert!(ClientMessage::decode(&ordre(Consigne::Decharger { vers })).is_err(), "{vers:?}");
    }
}

#[test]
fn unites_et_tirs() {
    use beta1_common::protocol::{
        Attelage, EtatVehicule, ExplosionVue, MAX_UNITES_VUES, PROVISIONS_PLEINES, S_GRAVE, S_INAPTE, SanteVue, Tache,
        TirVue, U_EN_MARCHE, U_MORDUE, U_TIRE, UniteVue,
    };
    let u = |numero: u32, but: Option<Pos>| UniteVue {
        numero,
        genre: 2,
        pos: BREST,
        cap: 200,
        drapeaux: U_EN_MARCHE | U_TIRE,
        tache: if but.is_some() { Tache::Rejoindre } else { Tache::Tenir },
        but,
        vehicule: None,
        munitions: [None; 4],
        secondee: false,
        tourelle: None,
        sante: None,
    };
    let vbci =
        EtatVehicule { carburant: 180, passagers: 9, perte: 40, attelage: Attelage::Libre, sans_conducteur: false };
    let depanneur = EtatVehicule { attelage: Attelage::Tracteur, ..vbci };
    let tir = TirVue::new(BREST, 150.2, BREST.offset([123.45, -67.8]), true, 3, 1).unwrap();
    assert!((tir.vers().distance(BREST.offset([123.45, -67.8]))) < 0.08);
    assert!(TirVue::new(BREST, 0.0, BREST.offset([3300.0, 0.0]), false, 0, 0).is_none());
    let m = ServerMessage::Unites {
        tick: 77,
        unites: Ecarts::entiers(&[
            u(0, None),
            u(5, Some(BREST.offset([10.0, 10.0]))),
            UniteVue { drapeaux: U_MORDUE, ..u(6, None) },
            UniteVue { vehicule: Some(vbci), ..u(7, None) },
            UniteVue { vehicule: Some(depanneur), tache: Tache::Depanner, ..u(8, Some(BREST)) },
            UniteVue { munitions: [Some(87), None, None, None], ..u(9, None) },
            UniteVue {
                munitions: [Some(0), None, None, None],
                vehicule: Some(EtatVehicule { attelage: Attelage::Remorque, sans_conducteur: true, ..vbci }),
                ..u(10, Some(BREST))
            },
            // Véhicule à tourelle et quatre armes.
            UniteVue {
                munitions: [Some(255), Some(10), Some(0), Some(200)],
                vehicule: Some(vbci),
                tourelle: Some(91),
                ..u(11, None)
            },
            UniteVue { tourelle: Some(0), ..u(12, None) },
            // Une personne, avec son état de santé.
            UniteVue {
                sante: Some(SanteVue {
                    fatigue: 10,
                    moral: 200,
                    faim: 0,
                    soif: 255,
                    usure: 77,
                    experience: 3,
                    etat: S_GRAVE | S_INAPTE,
                    provisions: PROVISIONS_PLEINES,
                }),
                ..u(13, Some(BREST))
            },
            // Une autre, qui a bu toute son eau, entamé son matériel médical et presque vidé ses piles.
            UniteVue {
                sante: Some(SanteVue { provisions: [255, 0, 255, 254, 12, 7], ..SanteVue::default() }),
                ..u(14, None)
            },
            // Le tireur d'une arme servie à deux, son second à côté de lui.
            UniteVue { munitions: [Some(255), Some(3), None, None], secondee: true, ..u(15, None) },
        ]),
        aeronefs: Ecarts::default(),
        navires: Ecarts::default(),
        trains: Ecarts::default(),
        tirs: vec![tir, TirVue { abat: false, arme: 65_535, ..tir }],
        explosions: vec![
            ExplosionVue { pos: BREST, rayon: 80, incendiaire: false },
            ExplosionVue { pos: BREST.offset([50.0, 0.0]), rayon: 60, incendiaire: true },
        ],
        munitions: vec![],
        plateformes: vec![],
        batiments: Some(vec![
            BatimentVue { tile: BREST.tile, batiment: 7, occupants: vec![3, 13], zombies: 4 },
            BatimentVue { tile: BREST.tile, batiment: 1_000_000_000_007, occupants: vec![], zombies: 0 },
        ]),
    };
    assert_eq!(ServerMessage::decode(&m.encode()), Ok(m.clone()));
    let b = m.encode();
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    // Drapeau inconnu, numéros non croissants (écart au-delà de u32), trop d'unités : refusés.
    let mut x = ServerMessage::Unites {
        tick: 1,
        unites: Ecarts::entiers(&[u(3, None)]),
        aeronefs: Ecarts::default(),
        navires: Ecarts::default(),
        trains: Ecarts::default(),
        tirs: vec![],
        explosions: vec![],
        munitions: vec![],
        plateformes: vec![],
        batiments: None,
    }
    .encode();
    // Aucun départ, une unité, son numéro, entière : son type, sa position, son cap, puis ses drapeaux.
    let k = 1 + 8 + 1 + 1 + 1 + 1 + 2 + 12 + 1;
    let mut z = x.clone();
    x[k] |= 0x08;
    assert!(ServerMessage::decode(&x).is_err());
    // Tâche inconnue, juste après les drapeaux.
    z[k + 1] = Tache::TOUTES.len() as u8;
    assert!(ServerMessage::decode(&z).is_err());
    // Munitions : de 1 à 4 armes, pas 0 ni 5.
    for n in [0u8, 5] {
        let mut y = ServerMessage::Unites {
            tick: 1,
            unites: Ecarts::entiers(&[UniteVue { munitions: [Some(1), None, None, None], ..u(3, None) }]),
            aeronefs: Ecarts::default(),
            navires: Ecarts::default(),
            trains: Ecarts::default(),
            tirs: vec![],
            explosions: vec![],
            munitions: vec![],
            plateformes: vec![],
            batiments: None,
        }
        .encode();
        y[k + 2] = n;
        assert!(ServerMessage::decode(&y).is_err());
    }
    let trop = ServerMessage::Unites {
        tick: 1,
        unites: Ecarts::entiers(&(0..MAX_UNITES_VUES as u32 + 1).map(|n| u(n, None)).collect::<Vec<_>>()),
        aeronefs: Ecarts::default(),
        navires: Ecarts::default(),
        trains: Ecarts::default(),
        tirs: vec![],
        explosions: vec![],
        munitions: vec![],
        plateformes: vec![],
        batiments: None,
    };
    assert!(ServerMessage::decode(&trop.encode()).is_err());
}

#[test]
fn navires_vus() {
    use beta1_common::protocol::{EtapeConvoi, EtapeNavette, MAX_NAVIRES_VUS, NavetteVue, NavireVue, SensNavette};
    let n = |numero| NavireVue {
        numero,
        genre: 1,
        pos: BREST,
        cap: 200,
        echoue: false,
        but: None,
        patrouille: None,
        unites: 0,
        embarcations: 2,
        tonnes: 0,
        rang: 0,
        navette: None,
        colons: 0,
        convoi: None,
        perte: 0,
    };
    let vide = |navires: Vec<NavireVue>| ServerMessage::Unites {
        tick: 5,
        unites: Ecarts::default(),
        aeronefs: Ecarts::default(),
        navires: Ecarts::entiers(&navires),
        trains: Ecarts::default(),
        tirs: vec![],
        explosions: vec![],
        munitions: vec![],
        plateformes: vec![],
        batiments: None,
    };
    let m = vide(vec![
        n(4),
        NavireVue { echoue: true, unites: 10, embarcations: 0, but: Some(BREST.offset([300.0, 40.0])), ..n(9) },
        NavireVue { patrouille: Some(cercle()), unites: 2400, tonnes: 3_000, rang: 12, colons: 1_800, ..n(70_000) },
        NavireVue {
            navette: Some(NavetteVue { navire: 70_000, etape: EtapeNavette::VersPlage, sens: SensNavette::Rembarque }),
            but: Some(BREST),
            ..n(70_001)
        },
        NavireVue {
            navette: Some(NavetteVue { navire: 4, etape: EtapeNavette::ATerre, sens: SensNavette::Reprend }),
            ..n(70_002)
        },
        NavireVue { convoi: Some(EtapeConvoi::VersRefuge), ..n(70_003) },
        NavireVue { colons: 12, convoi: Some(EtapeConvoi::SansLogement), perte: 140, ..n(70_004) },
    ]);
    assert_eq!(ServerMessage::decode(&m.encode()), Ok(m.clone()));
    let b = m.encode();
    for k in 0..b.len() {
        assert!(ServerMessage::decode(&b[..k]).is_err());
    }
    // Drapeau inconnu, trop de navires : refusés.
    let mut x = vide(vec![n(3)]).encode();
    // Après les drapeaux : unités, embarcations, tonnes et rang, puis les trains (deux listes) et cinq listes vides.
    let k = x.len() - 12;
    assert_eq!(x[k], 0);
    x[k] |= 0x02;
    assert!(ServerMessage::decode(&x).is_err());
    let trop = vide((0..MAX_NAVIRES_VUS as u32 + 1).map(n).collect());
    assert!(ServerMessage::decode(&trop.encode()).is_err());
}

#[test]
fn trains_vus() {
    use beta1_common::catalogue::MAX_VOITURES;
    use beta1_common::protocol::{Assise, Attache, EtatTrain, MAX_TRAINS_VUS, Port, TrainVue};
    // Une courbe de voitures de 20 m ; la tête n'est pas sur la grille du 1/64 m.
    let train = |numero, n: usize| {
        let attache = |k: usize| Attache {
            pos: BREST.offset([0.003 - 20.0 * k as f32, (k * k) as f32 / 7.0]),
            assise: [Assise::Sol, Assise::Tunnel, Assise::Tablier(-35), Assise::Tablier(1_250)][k % 4],
        };
        TrainVue {
            numero,
            genre: 1,
            attaches: (0..n).map(attache).collect(),
            vitesse: 44,
            etat: EtatTrain::EnRoute,
            a_quai: None,
            vers: Some(Port { categorie: 2, rang: 1_200 }),
            unites: 480,
            tonnes: 1_200,
            perte: 12,
        }
    };
    let avec = |trains: &[TrainVue]| ServerMessage::Unites {
        tick: 5,
        unites: Ecarts::default(),
        aeronefs: Ecarts::default(),
        navires: Ecarts::default(),
        trains: Ecarts::entiers(trains),
        tirs: vec![],
        explosions: vec![],
        munitions: vec![],
        plateformes: vec![],
        batiments: None,
    };
    let en_route = train(9, 2);
    let a_quai =
        TrainVue { etat: EtatTrain::Arrete, a_quai: en_route.vers, vers: None, unites: 0, perte: 0, ..en_route };
    let trains = vec![train(4, 11), a_quai, train(70_000, MAX_VOITURES + 1)];
    let b = avec(&trains).encode();
    let Ok(ServerMessage::Unites { trains: lus, .. }) = ServerMessage::decode(&b) else { panic!("illisible") };
    let lus = lus.changes;
    // Aucun attelage à plus d'un arrondi du sien, même en queue ; relu, il se réécrit à l'identique.
    for (t, l) in trains.iter().zip(&lus) {
        assert_eq!((t.numero, t.etat, t.attaches.len()), (l.numero, l.etat, l.attaches.len()));
        assert_eq!((t.a_quai, t.vers), (l.a_quai, l.vers));
        let ecart = t.attaches.iter().zip(&l.attaches).map(|(a, b)| a.pos.distance(b.pos)).fold(0.0, f32::max);
        assert!(ecart < 0.02, "{ecart}");
        assert!(t.attaches.iter().zip(&l.attaches).all(|(a, b)| a.assise == b.assise));
    }
    assert_eq!(avec(&lus).encode(), b);
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    // Son milieu : un attelage, ou le milieu d'une voiture.
    assert_eq!(train(1, 3).pos(), train(1, 3).attaches[1].pos);
    assert!((train(1, 2).pos().distance(BREST) - 10.0).abs() < 0.1);
    // Sans voiture, trop long, une voiture démesurée, trop de trains : refusés.
    let refuse = |t: Vec<TrainVue>| assert!(ServerMessage::decode(&avec(&t).encode()).is_err());
    refuse(vec![train(1, 1)]);
    refuse(vec![train(1, MAX_VOITURES + 2)]);
    let mut longue = train(1, 2);
    longue.attaches[1].pos = BREST.offset([60.0, 0.0]);
    refuse(vec![longue]);
    refuse((0..MAX_TRAINS_VUS as u32 + 1).map(|n| train(n, 2)).collect());
}

#[test]
fn aeronefs_vus() {
    use beta1_common::protocol::{AeronefVue, EtapeFret, FretVue, MAX_AERONEFS_VUS, PhaseVol, Tournee};
    let a = |numero, phase, but| AeronefVue {
        numero,
        genre: 0,
        pos: BREST,
        hauteur: 1500,
        cap: 64,
        phase,
        carburant: 200,
        passagers: 8,
        but,
        patrouille: None,
        emport: 0,
        chargement: 1,
        frappe: None,
        emplacement: None,
        pont: None,
        munitions: 0,
        fret: None,
        charge: None,
        potentiel: 255,
        perte: 0,
    };
    let fret = |etape, tournee| Some(FretVue { etape, tournee });
    let m = ServerMessage::Unites {
        tick: 9,
        unites: Ecarts::default(),
        aeronefs: Ecarts::entiers(&[
            a(8, PhaseVol::Pose, None),
            a(9, PhaseVol::Croisiere, Some(BREST.offset([400.0, 0.0]))),
            a(40, PhaseVol::Panne, None),
            AeronefVue { patrouille: Some(huit()), ..a(41, PhaseVol::Croisiere, None) },
            AeronefVue { patrouille: Some(cercle()), ..a(42, PhaseVol::Montee, Some(BREST)) },
            a(43, PhaseVol::Roulage, None),
            AeronefVue {
                emport: 6,
                frappe: Some((BREST, BREST.offset([600.0, 0.0]))),
                ..a(44, PhaseVol::Croisiere, None)
            },
            AeronefVue { emplacement: Some(70_000), ..a(45, PhaseVol::Taxi, None) },
            AeronefVue { emplacement: Some(12), ..a(46, PhaseVol::Pose, Some(BREST)) },
            AeronefVue { pont: Some(70_001), munitions: 255, ..a(47, PhaseVol::Pose, None) },
            AeronefVue { fret: fret(EtapeFret::VersDepot, Tournee::Simple), ..a(48, PhaseVol::Croisiere, None) },
            AeronefVue { fret: fret(EtapeFret::VersDestination, Tournee::Largage), ..a(49, PhaseVol::Croisiere, None) },
            AeronefVue { potentiel: 0, perte: 200, ..a(50, PhaseVol::Treuil, Some(BREST)) },
            AeronefVue { charge: Some(3), pont: Some(1), ..a(51, PhaseVol::Croisiere, None) },
            AeronefVue {
                fret: fret(EtapeFret::Dechargement, Tournee::Heliportage),
                pont: Some(1),
                ..a(52, PhaseVol::Pose, None)
            },
            AeronefVue { fret: fret(EtapeFret::Chargement, Tournee::Rembarquement), ..a(53, PhaseVol::Treuil, None) },
        ]),
        navires: Ecarts::default(),
        trains: Ecarts::default(),
        tirs: vec![],
        explosions: vec![],
        munitions: vec![],
        plateformes: vec![],
        batiments: None,
    };
    let b = m.encode();
    assert_eq!(ServerMessage::decode(&b), Ok(m));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    // Phase inconnue, trop d'aéronefs : refusés.
    let mut x = ServerMessage::Unites {
        tick: 1,
        unites: Ecarts::default(),
        aeronefs: Ecarts::entiers(&[a(3, PhaseVol::Pose, None)]),
        navires: Ecarts::default(),
        trains: Ecarts::default(),
        tirs: vec![],
        explosions: vec![],
        munitions: vec![],
        plateformes: vec![],
        batiments: None,
    }
    .encode();
    let k = 1 + 8 + 2 + 1 + 1 + 1 + 2 + 12 + 2 + 1;
    assert_eq!(x[k], 0);
    x[k] = 8;
    assert!(ServerMessage::decode(&x).is_err());
    x[k] = 0x0F;
    assert!(ServerMessage::decode(&x).is_err());
    // Transport : étape inconnue, seule ou avec une tournée, étape sans transport.
    x[k] = 0;
    assert!(ServerMessage::decode(&x).is_ok());
    for fret in [0x24, 0x3f, 0x01] {
        x[k + 8] = fret;
        assert!(ServerMessage::decode(&x).is_err(), "{fret:#x}");
    }
    let trop = ServerMessage::Unites {
        tick: 1,
        unites: Ecarts::default(),
        aeronefs: Ecarts::entiers(
            &(0..MAX_AERONEFS_VUS as u32 + 1).map(|n| a(n, PhaseVol::Pose, None)).collect::<Vec<_>>(),
        ),
        navires: Ecarts::default(),
        trains: Ecarts::default(),
        tirs: vec![],
        explosions: vec![],
        munitions: vec![],
        plateformes: vec![],
        batiments: None,
    };
    assert!(ServerMessage::decode(&trop.encode()).is_err());
}

#[test]
fn prevision_stricte() {
    use beta1_common::protocol::{MAX_ECHEANCES, PrevisionVue};
    let p = |pas, n| PrevisionVue {
        run: 1_796_796_000_000,
        debut: 1_796_817_600_000,
        pas,
        echeances: vec![MeteoLocale::CALME; n],
    };
    let m = ServerMessage::Prevision(p(3_600_000, 43));
    let b = m.encode();
    assert_eq!(b.len(), 1 + 8 + 8 + 4 + 1 + 43 * MeteoLocale::TAILLE);
    assert_eq!(ServerMessage::decode(&b), Ok(m));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    for x in [PrevisionVue::AUCUNE, p(1, MAX_ECHEANCES)] {
        let m = ServerMessage::Prevision(x);
        assert_eq!(ServerMessage::decode(&m.encode()), Ok(m));
    }
    // Pas nul, trop d'échéances.
    for x in [p(0, 2), p(1, MAX_ECHEANCES + 1)] {
        assert!(ServerMessage::decode(&ServerMessage::Prevision(x).encode()).is_err());
    }
}

#[test]
fn couches_de_la_carte_strictes() {
    use beta1_common::protocol::{CarteMeteo, InstallationVue, MAX_POINTS_METEO};
    let carte = |lignes: u16, colonnes: u16, n: usize, pas| ServerMessage::CarteMeteo {
        tick: 9,
        carte: CarteMeteo { sud: 41_000, ouest: -5_750, pas, lignes, colonnes, points: vec![MeteoLocale::CALME; n] },
    };
    let m = carte(43, 64, 43 * 64, 250);
    let b = m.encode();
    assert_eq!(b.len(), 1 + 8 + 3 * 4 + 2 * 2 + 2 + 43 * 64 * MeteoLocale::TAILLE);
    assert_eq!(ServerMessage::decode(&b), Ok(m));
    assert!(ServerMessage::decode(&b[..b.len() - 1]).is_err());
    // Une ligne seule, un point de trop, un pas nul, une grille trop fine.
    for x in [carte(1, 64, 64, 250), carte(2, 2, 5, 250), carte(2, 2, 4, 0), carte(2, 2049, MAX_POINTS_METEO + 2, 250)]
    {
        assert!(ServerMessage::decode(&x.encode()).is_err());
    }

    let o = |numero, x| InstallationVue { numero, genre: 3, pos: Pos { local: [x, 2.0], ..BREST } };
    let installations = |v| ServerMessage::Installations { tick: 9, installations: v };
    for v in [Vec::new(), vec![o(4, 1.0), o(5, 1.0), o(90, -3.5)]] {
        let m = installations(v);
        assert_eq!(ServerMessage::decode(&m.encode()), Ok(m));
    }
}

#[test]
fn epaves_d_aeronefs() {
    use beta1_common::protocol::{EpaveVue, MAX_EPAVES};
    let e = |numero| EpaveVue { numero, genre: 7, pos: BREST, cap: 200 };
    for epaves in [vec![], vec![e(0), e(9), e(70_000)]] {
        let m = ServerMessage::Epaves { epaves };
        let b = m.encode();
        assert_eq!(ServerMessage::decode(&b), Ok(m));
        for n in 0..b.len() {
            assert!(ServerMessage::decode(&b[..n]).is_err());
        }
    }
    // Pas une de trop.
    let lue = |n: usize| {
        let epaves = (0..n as u32).map(e).collect();
        ServerMessage::decode(&ServerMessage::Epaves { epaves }.encode()).is_ok()
    };
    assert!(lue(MAX_EPAVES) && !lue(MAX_EPAVES + 1));
}

/// Consignes de tir (D-02) : l'ordre qui les règle, et ce que le client en reçoit.
#[test]
fn consignes_de_tir() {
    use beta1_common::protocol::{
        Consigne, ConsigneTir, ConsigneTirVue, MAX_CONSIGNES_TIR, ModeTir, PORTEES_TIR, Plages,
    };
    let ordre = |consigne| ClientMessage::OrdreFormation { formation: 3, consigne: Consigne::Tirer(consigne) };
    for mode in ModeTir::TOUS {
        for portee in [None, Some(*PORTEES_TIR.start()), Some(300), Some(*PORTEES_TIR.end())] {
            let m = ordre(ConsigneTir { mode, portee });
            let b = m.encode();
            assert_eq!(ClientMessage::decode(&b), Ok(m));
            assert!((0..b.len()).all(|n| ClientMessage::decode(&b[..n]).is_err()));
        }
    }
    // Hors des bornes : refusée.
    for portee in [0, PORTEES_TIR.start() - 1, PORTEES_TIR.end() + 1] {
        let m = ordre(ConsigneTir { mode: ModeTir::Libre, portee: Some(portee) });
        assert!(ClientMessage::decode(&m.encode()).is_err(), "{portee} m");
    }
    let g = |mode, unites: &[u32]| ConsigneTirVue {
        consigne: ConsigneTir { mode, portee: None },
        unites: Plages::depuis(unites.iter().copied()),
    };
    let lu = |groupes| {
        let m = ServerMessage::ConsignesTir { groupes };
        ServerMessage::decode(&m.encode()).is_ok_and(|x| x == m)
    };
    assert!(lu(vec![]) && lu(vec![g(ModeTir::Riposte, &[1, 2, 3, 70_000]), g(ModeTir::CessezLeFeu, &[4])]));
    assert!(!lu(vec![g(ModeTir::Libre, &[1])]), "la consigne par défaut ne s'envoie pas");
    assert!(!lu(vec![g(ModeTir::Riposte, &[])]), "personne");
    let trop = vec![g(ModeTir::Riposte, &[1]); MAX_CONSIGNES_TIR + 1];
    assert!(lu(trop[1..].to_vec()) && !lu(trop));
}

#[test]
fn paroles_strictes() {
    use beta1_common::protocol::{MAX_PAROLES, MAX_TEXTE, Parole};
    let parler =
        |auteur: &str, texte: &str, lieu| ClientMessage::Parler { auteur: auteur.into(), texte: texte.into(), lieu };
    for m in
        [parler("Marin", "On débarque où ?", None), parler("Marin", "", Some(BREST)), parler("É", "là", Some(BREST))]
    {
        let b = m.encode();
        assert_eq!(ClientMessage::decode(&b), Ok(m));
        assert!((0..b.len()).all(|n| ClientMessage::decode(&b[..n]).is_err()));
    }
    // Un message forgé : rien à dire, sans auteur, plusieurs lignes, sens d'écriture retourné, trop long.
    let long = "a".repeat(MAX_TEXTE + 1);
    for (auteur, texte) in
        [("Marin", ""), ("", "bonjour"), ("Marin", "a\nb"), ("Ma\u{202e}rin", "a"), ("Marin", &*long)]
    {
        assert!(ClientMessage::decode(&parler(auteur, texte, None).encode()).is_err(), "{auteur:?} {texte:?}");
    }
    let dite =
        |numero| Parole { numero, tick: 7, auteur: "Marin".into(), couleur: 3, texte: "là".into(), lieu: Some(BREST) };
    let lu = |numeros: Vec<u32>| {
        let m = ServerMessage::Paroles { paroles: numeros.into_iter().map(dite).collect() };
        ServerMessage::decode(&m.encode()).is_ok_and(|x| x == m)
    };
    assert!(lu(vec![]) && lu(vec![0, 1, 9]) && lu((0..MAX_PAROLES as u32).collect()));
    assert!(!lu(vec![3, 3]) && !lu((0..=MAX_PAROLES as u32).collect()));
}

#[test]
fn pistes_strictes() {
    use beta1_common::piste::{Piste, Rang, RefPiste};
    use beta1_common::protocol::{MAX_PISTES, PisteVue, RefusVol};
    let vue = |rang, utile| PisteVue {
        reference: RefPiste { tile: BREST.tile, rang },
        piste: Piste { centre: [3.0, -4.0], axe: [0.6, -0.8], longueur: 900.0, largeur: 30.0 },
        utile,
        libres: [2, 0],
        tenue: true,
    };
    let lu = |pistes: Vec<PisteVue>| {
        let m = ServerMessage::Pistes { pistes };
        ServerMessage::decode(&m.encode()).is_ok_and(|x| x == m)
    };
    let (a, b) = (vue(Rang::Dur(1), 900.0), vue(Rang::Sommaire(7), 0.0));
    assert!(lu(vec![]) && lu(vec![a, b]));
    assert!(!lu(vec![b, a]) && !lu(vec![a, a]), "dans l'ordre, une fois");
    assert!(!lu(vec![vue(Rang::Dur(0), 901.0)]), "plus longue qu'elle-même");
    assert!(!lu(vec![PisteVue { piste: Piste { axe: [1.0, 1.0], ..a.piste }, ..a }]), "axe non unitaire");
    let toutes = |n: usize| (0..n).map(|k| vue(Rang::Dur(k as u16), 900.0)).collect();
    assert!(lu(toutes(MAX_PISTES)) && !lu(toutes(MAX_PISTES + 1)));
    for refus in RefusVol::TOUS {
        let m = ServerMessage::VolRefuse { aeronef: 21_343, refus };
        let b = m.encode();
        assert_eq!(ServerMessage::decode(&b), Ok(m));
        assert!((0..b.len()).all(|n| ServerMessage::decode(&b[..n]).is_err()));
    }
}

#[test]
fn meteo_stricte() {
    let b = ServerMessage::Meteo { tick: 1, meteo: MeteoLocale::CALME }.encode();
    assert_eq!(b.len(), 1 + 8 + MeteoLocale::TAILLE);
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    // Humidité, puis nébulosité totale et de chaque étage au-delà de 100 % : refusées.
    for k in [13, 14, 17, 18, 19] {
        let mut x = b.clone();
        x[k] = 101;
        assert!(ServerMessage::decode(&x).is_err(), "{k}");
    }
}

#[test]
fn visibilite_estimee() {
    let c = MeteoLocale::CALME;
    assert_eq!(c.visibilite(), 30_000.0);
    let brouillard = MeteoLocale { humidite: 100, ..c };
    assert!(brouillard.visibilite() <= 250.0);
    let averse = MeteoLocale { pluie: 100, ..c };
    assert!((4_000.0..6_000.0).contains(&averse.visibilite()), "{}", averse.visibilite());
    let neige = MeteoLocale { neige: 20, ..c };
    assert!(neige.visibilite() < 6_000.0);
    assert_eq!(c.vent_ms(), [1.0, 0.5]);
}

#[test]
fn sol_detrempe_et_chaussee_glissante() {
    let c = MeteoLocale::CALME;
    assert_eq!((c.boue(), c.glissance()), (0.0, 0.0));
    // 2 mm/h : à mi-chemin de la forte pluie ; au-delà, pas davantage.
    assert_eq!([20, 40, 200].map(|pluie| MeteoLocale { pluie, ..c }.boue()), [0.5, 1.0, 1.0]);
    assert_eq!([5, 10, 30].map(|neige| MeteoLocale { neige, ..c }.glissance()), [0.5, 1.0, 1.0]);
    // Verglas : la moindre pluie sur un sol gelé.
    assert_eq!(MeteoLocale { pluie: 1, temperature: 0, ..c }.glissance(), 1.0);
    assert_eq!(MeteoLocale { temperature: -5, ..c }.glissance(), 0.0);
}

#[test]
fn regression_fuzzing_numero_d_aeronef_au_bout_de_u64() {
    // Trouvé par le fuzzing (2026-12-01) : un écart de numéro qui atteint u64::MAX faisait
    // déborder le numéro suivant au lieu d'être refusé.
    let b = [7, 0, 2, 255, 239, 1, 0, 1, 1, 0, 1, 255, 255, 255, 255, 255, 255, 255, 255, 255, 1, 0];
    assert!(ServerMessage::decode(&b).is_err());
}

#[test]
fn regression_fuzzing_comptes_ecart_de_ligne_enorme() {
    // Trouvé par le fuzzing différentiel du codec (2026-12-20) : dans la même colonne, un écart
    // de ligne proche de i64::MAX faisait déborder l'addition (panique en débogage).
    let mut w = Writer::default();
    w.u8(6);
    w.u64(1);
    w.varint(2);
    w.tile(TileId { ix: 146, iy: 6839 });
    w.u8(1);
    w.varint(0);
    w.varint(i64::MAX as u64);
    w.u8(1);
    assert!(ServerMessage::decode(&w.buf).is_err());
    // Écart de colonne aussi : refusé sans paniquer.
    let mut w = Writer::default();
    w.u8(6);
    w.u64(1);
    w.varint(2);
    w.tile(TileId { ix: 146, iy: 6839 });
    w.u8(1);
    w.varint(i64::MAX as u64);
    w.svarint(6840);
    w.u8(1);
    assert!(ServerMessage::decode(&w.buf).is_err());
}

fn huit() -> beta1_common::protocol::Patrouille {
    use beta1_common::protocol::{Forme, Patrouille};
    Patrouille { centre: BREST, rayon: 1500, axe: 32, forme: Forme::Huit }
}

fn cercle() -> beta1_common::protocol::Patrouille {
    use beta1_common::protocol::{Forme, Patrouille};
    Patrouille { centre: BREST.offset([300.0, -200.0]), rayon: 200, axe: 0, forme: Forme::Cercle }
}

/// Parcours de `n` points vers l'est, tous les 200 m.
fn parcours(n: usize, boucle: bool) -> beta1_common::protocol::Parcours {
    let points = (0..n).map(|k| BREST.offset([200.0 * k as f32, 0.0])).collect();
    beta1_common::protocol::Parcours { points, boucle }
}

#[test]
fn parcours_strict() {
    use beta1_common::protocol::{Consigne, MAX_POINTS_PARCOURS};
    let ordre =
        |n, boucle| ClientMessage::Ordre { unites: vec![8], consigne: Consigne::Parcourir(parcours(n, boucle)) };
    let refuse = |b: &[u8]| assert!(ClientMessage::decode(b).is_err(), "{b:?}");
    // Un point est un ordre de rejoindre ; au-delà du plus long, refusé.
    for n in [0, 1, MAX_POINTS_PARCOURS + 1] {
        refuse(&ordre(n, false).encode());
        refuse(&ordre(n, true).encode());
    }
    let b = ordre(3, true).encode();
    for n in 0..b.len() {
        refuse(&b[..n]);
    }
    let Ok(ClientMessage::Ordre { consigne, .. }) = ClientMessage::decode(&b) else { panic!("ordre attendu") };
    assert_eq!(consigne.but(), Some(BREST), "le premier point");
}

#[test]
fn patrouille_stricte() {
    use beta1_common::protocol::{Consigne, Forme, Patrouille};
    let ordre = |p: Patrouille| ClientMessage::Ordre { unites: vec![8], consigne: Consigne::Patrouiller(p) }.encode();
    let refuse = |b: Vec<u8>| assert!(ClientMessage::decode(&b).is_err(), "{b:?}");
    // Rayon hors des bornes, forme inconnue, cercle avec un axe : refusés.
    refuse(ordre(Patrouille { rayon: 199, ..cercle() }));
    refuse(ordre(Patrouille { rayon: 20_001, ..huit() }));
    let mut b = ordre(huit());
    *b.last_mut().unwrap() = 2;
    refuse(b);
    refuse(ordre(Patrouille { axe: 1, forme: Forme::Cercle, ..huit() }));
    let b = ordre(huit());
    for n in 0..b.len() {
        refuse(b[..n].to_vec());
    }
}

#[test]
fn geometrie_des_circuits() {
    let h = huit();
    // Le huit part du croisement, y repasse à mi-parcours, et ses boucles sont de part et d'autre.
    assert!(h.point(0.0).distance(BREST) < 0.01);
    assert!(h.point(0.5).distance(BREST) < 0.01);
    let r = f32::from(h.rayon);
    assert!((h.point(0.25).distance(BREST) - 2.0 * r).abs() < 0.5);
    assert!((h.point(0.75).distance(BREST) - 2.0 * r).abs() < 0.5);
    assert!(h.point(0.25).distance(h.point(0.75)) > 3.9 * r);
    // Vitesse constante : des pas égaux du paramètre font des pas égaux sur le terrain.
    let n = 400;
    for c in [h, cercle()] {
        let pas = c.longueur() / n as f32;
        for k in 0..n {
            let d = c.point(k as f32 / n as f32).distance(c.point((k + 1) as f32 / n as f32));
            assert!((d - pas).abs() < 0.02 * pas, "{c:?} au pas {k} : {d} au lieu de {pas}");
        }
        // Le circuit se referme.
        assert!(c.point(1.0).distance(c.point(0.0)) < 0.01);
    }
    let c = cercle();
    assert!((c.point(0.3).distance(c.centre) - 200.0).abs() < 0.05);
}

#[test]
fn plages() {
    use beta1_common::protocol::Plages;
    let p = Plages::depuis([3, 4, 5, 5, 9, 10, 499, 500, 249_999]);
    assert_eq!(p.0, vec![(3, 6), (9, 11), (499, 501), (249_999, 250_000)]);
    assert_eq!(p.len(), 8);
    assert!(p.contient(3) && p.contient(5) && p.contient(500) && p.contient(249_999));
    assert!(!p.contient(2) && !p.contient(6) && !p.contient(8) && !p.contient(11));
    assert_eq!(p.cases().collect::<Vec<_>>(), vec![3, 4, 5, 9, 10, 499, 500, 249_999]);
    assert!(Plages::depuis([]).is_empty());
}

#[test]
fn feux() {
    use beta1_common::protocol::{FeuTile, MAX_TILES_FEUX, ObjetEnFeu, Plages};
    let t = |ix| FeuTile {
        tile: TileId { ix, iy: 6825 },
        en_feu: Plages::depuis([0, 1, 2, 700, 701]),
        brulees: Plages::depuis(1000..3000),
        mouillees: Plages::depuis([3, 4]),
        retardant: Plages::depuis(5000..5020),
        objets: vec![ObjetEnFeu { case: 40, rayon: 4 }, ObjetEnFeu { case: 249_999, rayon: 9 }],
    };
    let m =
        ServerMessage::Feux { tick: 12, tiles: vec![t(174), t(175), FeuTile { en_feu: Plages::default(), ..t(176) }] };
    let b = m.encode();
    // La taille annoncée borne la vraie, de peu.
    let ecart = (1 + 8 + 1 + m_taille(&m)).checked_sub(b.len());
    assert!(ecart.is_some_and(|e| e <= 3 * 3), "{ecart:?}");
    assert_eq!(ServerMessage::decode(&b), Ok(m.clone()));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    // Tiles non croissantes, trop de tiles, plage ou objet hors de la tile : refusés.
    let hors = vec![ObjetEnFeu { case: 250_000, rayon: 4 }];
    let refuse = |m: ServerMessage| assert!(ServerMessage::decode(&m.encode()).is_err());
    refuse(ServerMessage::Feux { tick: 1, tiles: vec![t(175), t(174)] });
    refuse(ServerMessage::Feux { tick: 1, tiles: (0..MAX_TILES_FEUX as i32 + 1).map(t).collect() });
    refuse(ServerMessage::Feux { tick: 1, tiles: vec![FeuTile { en_feu: Plages(vec![(249_999, 250_001)]), ..t(1) }] });
    refuse(ServerMessage::Feux { tick: 1, tiles: vec![FeuTile { objets: hors, ..t(1) }] });

    fn m_taille(m: &ServerMessage) -> usize {
        match m {
            ServerMessage::Feux { tiles, .. } => tiles.iter().map(FeuTile::taille).sum(),
            _ => 0,
        }
    }
}

#[test]
fn corps() {
    use beta1_common::protocol::{CASES_CORPS, CorpsTile, MAX_TILES_CORPS};
    let t = |ix| CorpsTile { tile: TileId { ix, iy: 6825 }, cases: vec![(0, 1), (1, 300), (128, 65_535), (9_999, 2)] };
    let m = ServerMessage::Corps { tick: 40, tiles: vec![t(174), CorpsTile { cases: Vec::new(), ..t(175) }] };
    let b = m.encode();
    let taille: usize = match &m {
        ServerMessage::Corps { tiles, .. } => tiles.iter().map(CorpsTile::taille).sum(),
        _ => 0,
    };
    assert_eq!(b.len(), 1 + 8 + 1 + taille);
    assert_eq!(ServerMessage::decode(&b), Ok(m.clone()));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    // Tiles non croissantes, trop de tiles, case hors de la tile, nombre trop grand : refusés.
    // (Cases croissantes et nombres d'au moins 1 : par construction de l'encodage, en écarts.)
    let refuse = |m: ServerMessage| assert!(ServerMessage::decode(&m.encode()).is_err());
    refuse(ServerMessage::Corps { tick: 1, tiles: vec![t(175), t(174)] });
    refuse(ServerMessage::Corps { tick: 1, tiles: (0..MAX_TILES_CORPS as i32 + 1).map(t).collect() });
    refuse(ServerMessage::Corps {
        tick: 1,
        tiles: vec![CorpsTile { cases: vec![((CASES_CORPS * CASES_CORPS) as u16, 1)], ..t(1) }],
    });
    // Nombre encodé moins 1 : 65 535 encodé donne 65 536, hors d'un u16.
    let mut b = ServerMessage::Corps { tick: 1, tiles: vec![CorpsTile { cases: vec![(0, 1)], ..t(1) }] }.encode();
    let fin = b.len() - 1;
    b[fin] = 0xff;
    b.extend_from_slice(&[0xff, 0x03]);
    assert!(ServerMessage::decode(&b).is_err());
}

#[test]
fn constructions_et_depots() {
    use beta1_common::protocol::{
        BATIE, C_A_SEC, C_BATISSEURS, C_BLOQUE, C_DEMONTAGE, C_EN_SERVICE, C_MATERIAUX, C_SANS_COURANT,
        ConstructionVue, ConstructionsTile, ConteneurVue, DepotVue, EmballeVue, FosseVue, INTACTE, MAX_CONTENEURS_VUS,
        MAX_DEPOTS_VUS, MAX_LOTS_CONTENEUR, MAX_TILES_CONSTRUCTIONS, ManqueChantier,
    };
    let c = |numero, avancement, drapeaux| ConstructionVue {
        numero,
        genre: 1,
        local: [-500.0, 31_999.0 / 64.0],
        cap: 77,
        niveau: 1,
        avancement,
        drapeaux,
        vie: INTACTE,
    };
    let abimee = |numero, drapeaux| ConstructionVue { vie: 90, ..c(numero, BATIE, drapeaux) };
    let t = |ix, liste| ConstructionsTile { tile: TileId { ix, iy: 6839 }, liste, manques: vec![] };
    let manque = |numero, ressource, quantite| ManqueChantier { numero, ressource, quantite };
    let m = ServerMessage::Constructions {
        tick: 80,
        tiles: vec![
            ConstructionsTile {
                manques: vec![manque(4, 2, 1.0), manque(4, 7, 40.5), manque(u32::MAX, 0, 3.0)],
                ..t(145, vec![c(3, BATIE, 0), c(4, 12, C_MATERIAUX | C_BATISSEURS | C_BLOQUE), c(u32::MAX, 0, 0)])
            },
            // Installations électriques : l'une sert, l'autre pas ; la troisième sert encore, endommagée.
            t(146, vec![c(5, BATIE, C_EN_SERVICE), c(6, BATIE, C_A_SEC), abimee(10, C_MATERIAUX | C_EN_SERVICE)]),
            t(147, vec![]),
            // En réparation, à démonter, démontage commencé.
            ConstructionsTile {
                manques: vec![manque(7, 2, 0.5)],
                ..t(148, vec![abimee(7, C_MATERIAUX), c(8, BATIE, C_DEMONTAGE), c(9, 200, C_DEMONTAGE)])
            },
        ],
    };
    let b = m.encode();
    assert!(b.len() <= 1 + 8 + 1 + 4 * 14 + 9 * 16 + 4 * 11);
    assert!(
        m.clone().encode().len()
            <= 1 + 8
                + 1
                + if let ServerMessage::Constructions { tiles, .. } = &m {
                    tiles.iter().map(|t| t.taille()).sum::<usize>()
                } else {
                    0
                }
    );
    assert_eq!(ServerMessage::decode(&b), Ok(m.clone()));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    // Tiles non croissantes, trop de tiles, drapeaux inconnus,
    // construction bâtie avec drapeaux, niveau au-delà du dernier : refusés.
    let refuse = |m: ServerMessage| assert!(ServerMessage::decode(&m.encode()).is_err(), "{m:?}");
    refuse(ServerMessage::Constructions { tick: 1, tiles: vec![t(146, vec![]), t(145, vec![])] });
    refuse(ServerMessage::Constructions {
        tick: 1,
        tiles: (0..MAX_TILES_CONSTRUCTIONS as i32 + 1).map(|ix| t(ix, vec![])).collect(),
    });
    refuse(ServerMessage::Constructions { tick: 1, tiles: vec![t(1, vec![c(5, 0, 32)])] });
    // Barre de vie vide, ou celle d'un chantier entamée.
    refuse(ServerMessage::Constructions {
        tick: 1,
        tiles: vec![t(1, vec![ConstructionVue { vie: 0, ..c(5, BATIE, 0) }])],
    });
    refuse(ServerMessage::Constructions {
        tick: 1,
        tiles: vec![t(1, vec![ConstructionVue { vie: 9, ..c(5, 12, 0) }])],
    });
    // Manques : d'un chantier de la liste, pas bâti, (numéro, ressource) croissants, quantité positive.
    let avec = |manques| ServerMessage::Constructions {
        tick: 1,
        tiles: vec![ConstructionsTile { manques, ..t(1, vec![c(5, 0, C_MATERIAUX), c(6, BATIE, 0)]) }],
    };
    assert!(ServerMessage::decode(&avec(vec![manque(5, 1, 2.0)]).encode()).is_ok());
    refuse(avec(vec![manque(7, 1, 2.0)]));
    refuse(avec(vec![manque(6, 1, 2.0)]));
    refuse(avec(vec![manque(5, 1, 0.0)]));
    refuse(avec(vec![manque(5, 1, f32::NAN)]));
    refuse(avec(vec![manque(5, 2, 1.0), manque(5, 1, 1.0)]));
    refuse(avec(vec![manque(5, 1, 1.0), manque(5, 1, 1.0)]));
    refuse(ServerMessage::Constructions { tick: 1, tiles: vec![t(1, vec![c(5, BATIE, C_MATERIAUX)])] });
    // Un chantier ne sert pas encore ; une installation n'a qu'un état.
    for (avancement, drapeaux) in
        [(12, C_EN_SERVICE), (BATIE, C_EN_SERVICE | C_A_SEC), (BATIE, C_SANS_COURANT | C_A_SEC)]
    {
        refuse(ServerMessage::Constructions { tick: 1, tiles: vec![t(1, vec![c(5, avancement, drapeaux)])] });
    }
    refuse(ServerMessage::Constructions {
        tick: 1,
        tiles: vec![t(1, vec![ConstructionVue { niveau: beta1_common::catalogue::MAX_NIVEAUX, ..c(5, 0, 0) }])],
    });

    let k = |nombre, contenu: &[(u16, f32)]| ConteneurVue { nombre, contenu: contenu.to_vec() };
    let d = |numero| DepotVue {
        numero,
        pos: BREST,
        rayon: 600.0,
        stocks: vec![(3, 30_000.0), (12, 0.0)],
        emballes: vec![EmballeVue { ressource: 3, caisses: 500.0, palettes: 20_000.0 }],
        conteneurs: vec![k(1, &[(3, 9000.0), (12, 40.0)]), k(300, &[(3, 9000.0)])],
        mairie: false,
        ferme: false,
        ruine: None,
        navire: None,
        fosse: None,
    };
    let m = ServerMessage::Depots {
        tick: 81,
        depots: vec![
            d(0),
            d(7),
            DepotVue { stocks: vec![], emballes: vec![], conteneurs: vec![], mairie: true, ..d(8) },
            DepotVue { navire: Some(70_000), ..d(9) },
            DepotVue { fosse: Some(FosseVue { corps: 312, capacite: 800 }), ..d(10) },
            DepotVue { mairie: true, ruine: Some(BREST.offset([12.0, -4.0])), ferme: true, ..d(11) },
            DepotVue { ferme: true, ..d(12) },
        ],
    };
    let b = m.encode();
    assert_eq!(ServerMessage::decode(&b), Ok(m.clone()));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    refuse(ServerMessage::Depots { tick: 1, depots: (0..MAX_DEPOTS_VUS as u32 + 1).map(d).collect() });
    refuse(ServerMessage::Depots { tick: 1, depots: vec![DepotVue { rayon: -0.0, ..d(1) }] });
    refuse(ServerMessage::Depots { tick: 1, depots: vec![DepotVue { rayon: f32::NAN, ..d(1) }] });
    let fosse = Some(FosseVue { corps: 0, capacite: 0 });
    refuse(ServerMessage::Depots { tick: 1, depots: vec![DepotVue { fosse, ..d(1) }] });
    refuse(ServerMessage::Depots { tick: 1, depots: vec![DepotVue { stocks: vec![(2, 1.0), (1, 1.0)], ..d(1) }] });
    refuse(ServerMessage::Depots { tick: 1, depots: vec![DepotVue { stocks: vec![(1, -1.0)], ..d(1) }] });
    refuse(ServerMessage::Depots { tick: 1, depots: vec![DepotVue { stocks: vec![(1, 1.0), (1, 1.0)], ..d(1) }] });
    // Part emballée : ressources croissantes, jamais nulle ni négative.
    let e = |ressource, caisses, palettes| EmballeVue { ressource, caisses, palettes };
    for emballes in [vec![e(1, 0.0, 0.0)], vec![e(1, -1.0, 2.0)], vec![e(2, 1.0, 0.0), e(1, 1.0, 0.0)]] {
        refuse(ServerMessage::Depots { tick: 1, depots: vec![DepotVue { emballes, ..d(1) }] });
    }
    // Conteneurs : au moins un, jamais vides, ressources croissantes, en nombre borné.
    let trop: Vec<(u16, f32)> = (0..MAX_LOTS_CONTENEUR as u16 + 1).map(|r| (r, 1.0)).collect();
    for conteneurs in [
        vec![k(1, &[])],
        vec![k(1, &[(2, 1.0), (1, 1.0)])],
        vec![k(1, &[(1, -1.0)])],
        vec![k(1, &trop)],
        vec![k(0, &[(1, 1.0)])],
        vec![k(1, &[(1, 1.0)]); MAX_CONTENEURS_VUS + 1],
    ] {
        refuse(ServerMessage::Depots { tick: 1, depots: vec![DepotVue { conteneurs, ..d(1) }] });
    }
}

#[test]
fn actions_en_cours() {
    use beta1_common::protocol::{ActionVue, GenreAction, MAX_ACTIONS, ZoneActive};
    let refuse = |m: ServerMessage| assert!(ServerMessage::decode(&m.encode()).is_err(), "{m:?}");
    let a = |numero, part| ActionVue { numero, genre: GenreAction::Chargement, part };
    let z = |part| ZoneActive { pos: BREST, genre: GenreAction::Decontamination, part };
    let toutes: Vec<ActionVue> =
        GenreAction::TOUTES.iter().enumerate().map(|(k, &genre)| ActionVue { genre, ..a(3 * k as u32, 100) }).collect();
    for m in [
        ServerMessage::Actions { tick: 9, unites: toutes, zones: vec![z(0), z(42)] },
        ServerMessage::Actions { tick: 9, unites: vec![], zones: vec![] },
    ] {
        let b = m.encode();
        assert_eq!(ServerMessage::decode(&b), Ok(m));
        for n in 0..b.len() {
            assert!(ServerMessage::decode(&b[..n]).is_err());
        }
    }
    refuse(ServerMessage::Actions { tick: 1, unites: vec![a(3, 101)], zones: vec![] });
    refuse(ServerMessage::Actions { tick: 1, unites: vec![], zones: vec![z(101)] });
    refuse(ServerMessage::Actions {
        tick: 1,
        unites: (0..MAX_ACTIONS as u32 + 1).map(|n| a(n, 1)).collect(),
        zones: vec![],
    });
    refuse(ServerMessage::Actions { tick: 1, unites: vec![], zones: vec![z(1); MAX_ACTIONS + 1] });
}

#[test]
fn passagers_des_vehicules_suivis() {
    use beta1_common::protocol::{MAX_PASSAGERS_VUS, MAX_SUIVIES, PassagerVue, PassagersVue, S_BLESSE};
    let refuse = |m: ServerMessage| assert!(ServerMessage::decode(&m.encode()).is_err(), "{m:?}");
    let p = |numero, genre, etat| PassagerVue { numero, genre, etat };
    let v = |numero, unites: Vec<PassagerVue>| PassagersVue { numero, unites };
    let m = ServerMessage::Passagers {
        tick: 9,
        vehicules: vec![v(3, vec![p(7, 2, 0), p(8, 2, S_BLESSE), p(70_000, 5, 0)]), v(12, vec![])],
    };
    let b = m.encode();
    assert_eq!(ServerMessage::decode(&b), Ok(m.clone()));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    // Tailles bornées (les numéros sont croissants par construction : écarts au précédent).
    refuse(ServerMessage::Passagers {
        tick: 1,
        vehicules: vec![v(3, (0..MAX_PASSAGERS_VUS as u32 + 1).map(|n| p(n, 0, 0)).collect())],
    });
    refuse(ServerMessage::Passagers {
        tick: 1,
        vehicules: (0..MAX_SUIVIES as u32 + 1).map(|n| v(n, vec![])).collect(),
    });
}

#[test]
fn cargaisons_et_alertes() {
    use beta1_common::protocol::{
        AlerteVue, CargaisonVue, ConteneurVue, EmballeVue, GenreAlerte, MAX_ALERTES, MAX_LOTS, MAX_SUIVIES,
    };
    let refuse = |m: ServerMessage| assert!(ServerMessage::decode(&m.encode()).is_err(), "{m:?}");
    let c = |numero, lots: Vec<(u16, f32)>| CargaisonVue { numero, lots, emballes: vec![], conteneurs: vec![] };
    let emballes = vec![EmballeVue { ressource: 7, caisses: 0.0, palettes: 1500.0 }];
    let conteneurs = vec![ConteneurVue { nombre: 1, contenu: vec![(7, 800.0), (9, 2.0)] }];
    let charge = CargaisonVue { emballes, conteneurs, ..c(3, vec![(1, 40.0), (7, 2000.0)]) };
    let m = ServerMessage::Cargaisons { tick: 9, cargaisons: vec![charge, c(12, vec![])] };
    let b = m.encode();
    assert_eq!(ServerMessage::decode(&b), Ok(m.clone()));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    refuse(ServerMessage::Cargaisons { tick: 1, cargaisons: vec![c(3, vec![(2, 1.0), (1, 1.0)])] });
    refuse(ServerMessage::Cargaisons { tick: 1, cargaisons: vec![c(3, vec![(1, -0.0)])] });
    refuse(ServerMessage::Cargaisons {
        tick: 1,
        cargaisons: vec![c(3, (0..MAX_LOTS as u16 + 1).map(|r| (r, 1.0)).collect())],
    });
    refuse(ServerMessage::Cargaisons {
        tick: 1,
        cargaisons: (0..MAX_SUIVIES as u32 + 1).map(|n| c(n, vec![])).collect(),
    });

    for (k, g) in GenreAlerte::TOUS.into_iter().enumerate() {
        assert_eq!(g as usize, k);
    }
    // Ce que désigne leur numéro : une unité, une construction, ou ni l'une ni l'autre.
    assert!(GenreAlerte::VehiculeImmobilise.d_unite() && !GenreAlerte::VehiculeImmobilise.de_construction());
    assert!(!GenreAlerte::ChantierBloque.d_unite() && GenreAlerte::ChantierBloque.de_construction());
    assert!(!GenreAlerte::Vote.d_unite() && !GenreAlerte::Vote.de_construction());
    assert!(!GenreAlerte::ColonieAffamee.d_unite() && !GenreAlerte::ColonieAffamee.de_construction());
    assert!(!GenreAlerte::PocheABout.d_unite() && !GenreAlerte::PocheABout.de_construction());
    assert!(GenreAlerte::EntretienDu.d_unite());
    assert!(!GenreAlerte::CommuneSure.d_unite() && !GenreAlerte::HordeTropForte.d_unite());
    assert!(!GenreAlerte::EnginNeuf.d_unite() && !GenreAlerte::EnginEnAttente.d_unite());
    assert!(!GenreAlerte::ColonieMalade.d_unite());
    assert!(!GenreAlerte::EquipageEjecte.d_unite() && !GenreAlerte::EquipageEjecte.de_construction());
    // Trop d'alertes : les plus pressantes restent (D-04).
    assert!(GenreAlerte::Vote.priorite() > GenreAlerte::PontDetruit.priorite());
    assert!(GenreAlerte::PontDetruit.priorite() > GenreAlerte::Releve.priorite());
    let a = |unite, genre| AlerteVue { unite, genre, pos: BREST, depuis: 4000 };
    let m = ServerMessage::Alertes {
        tick: 9,
        alertes: vec![
            a(3, GenreAlerte::MunitionsBasses),
            a(3, GenreAlerte::CarburantBas),
            a(40, GenreAlerte::MunitionsBasses),
            a(41, GenreAlerte::PisteBloquee),
            a(42, GenreAlerte::BlesseGrave),
            a(42, GenreAlerte::BlessePsychique),
            a(42, GenreAlerte::Debandade),
            a(42, GenreAlerte::Releve),
            a(42, GenreAlerte::Malade),
            a(42, GenreAlerte::Vivres),
            a(42, GenreAlerte::Attaquee),
            a(42, GenreAlerte::ConstructionDetruite),
            a(42, GenreAlerte::VehiculeImmobilise),
            a(42, GenreAlerte::PontDetruit),
            a(42, GenreAlerte::Vote),
            a(42, GenreAlerte::ExplosionNucleaire),
            a(42, GenreAlerte::FossePleine),
            a(42, GenreAlerte::Maree),
            a(42, GenreAlerte::Incendie),
            a(29_238, GenreAlerte::ColonieMenacee),
            a(29_238, GenreAlerte::ColonieAffamee),
            a(29_238, GenreAlerte::PocheABout),
        ],
    };
    let b = m.encode();
    assert_eq!(ServerMessage::decode(&b), Ok(m.clone()));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    refuse(ServerMessage::Alertes {
        tick: 1,
        alertes: vec![a(3, GenreAlerte::CarburantBas), a(3, GenreAlerte::MunitionsBasses)],
    });
    refuse(ServerMessage::Alertes {
        tick: 1,
        alertes: vec![a(3, GenreAlerte::CarburantBas), a(3, GenreAlerte::CarburantBas)],
    });
    refuse(ServerMessage::Alertes {
        tick: 1,
        alertes: (0..MAX_ALERTES as u32 + 1).map(|n| a(n, GenreAlerte::MunitionsBasses)).collect(),
    });
}

#[test]
fn munitions_en_vol() {
    use beta1_common::protocol::{MAX_MUNITIONS_VUES, MAX_PLATEFORMES_VUES, MunitionVue, PlateformeVue, SousVoile};
    let m = |numero| MunitionVue {
        numero,
        bombe: 1,
        pos: BREST,
        hauteur: 31_000,
        cap: 96,
        tireur: 12,
        but: BREST.offset([2400.0, -300.0]),
        reste: 260,
    };
    let x = ServerMessage::Unites {
        tick: 40,
        unites: Ecarts::default(),
        aeronefs: Ecarts::default(),
        navires: Ecarts::default(),
        trains: Ecarts::default(),
        tirs: vec![],
        explosions: vec![],
        munitions: vec![m(20), m(21), MunitionVue { tireur: u32::MAX, reste: 0, hauteur: 0, ..m(4000) }],
        plateformes: vec![
            PlateformeVue { numero: 30, pos: BREST, hauteur: 3000, charge: SousVoile::Fret(4), cap: 200 },
            PlateformeVue {
                numero: 4001,
                pos: BREST.offset([-20.0, 5.0]),
                hauteur: 0,
                charge: SousVoile::Parachutiste(70_000),
                cap: 0,
            },
            PlateformeVue { numero: 4002, pos: BREST, hauteur: 900, charge: SousVoile::Ejecte(12), cap: 0 },
        ],
        batiments: None,
    };
    let b = x.encode();
    assert_eq!(ServerMessage::decode(&b), Ok(x));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    // Trop de munitions : refusé.
    let trop = ServerMessage::Unites {
        tick: 1,
        unites: Ecarts::default(),
        aeronefs: Ecarts::default(),
        navires: Ecarts::default(),
        trains: Ecarts::default(),
        tirs: vec![],
        explosions: vec![],
        munitions: (0..MAX_MUNITIONS_VUES as u32 + 1).map(m).collect(),
        plateformes: vec![],
        batiments: None,
    };
    assert!(ServerMessage::decode(&trop.encode()).is_err());
    // Trop de plateformes : refusé.
    let p = |numero| PlateformeVue { numero, pos: BREST, hauteur: 10, charge: SousVoile::Fret(0), cap: 0 };
    let trop = ServerMessage::Unites {
        tick: 1,
        unites: Ecarts::default(),
        aeronefs: Ecarts::default(),
        navires: Ecarts::default(),
        trains: Ecarts::default(),
        tirs: vec![],
        explosions: vec![],
        munitions: vec![],
        plateformes: (0..MAX_PLATEFORMES_VUES as u32 + 1).map(p).collect(),
        batiments: None,
    };
    assert!(ServerMessage::decode(&trop.encode()).is_err());
}

#[test]
fn recherche_d_une_ressource() {
    use beta1_common::protocol::{DepotVue, EndroitVu, FosseVue, Garde, MAX_ENDROITS, Trouvailles};
    for ressource in [None, Some(0), Some(u16::MAX)] {
        let m = ClientMessage::Chercher { ressource };
        assert_eq!(ClientMessage::decode(&m.encode()), Ok(m));
    }
    // Un navire peut être en haute mer, hors de toute tile.
    let ou = |garde| (!matches!(garde, Garde::Cale(_))).then_some(BREST);
    let endroit = |garde, quantite, ferme| EndroitVu { garde, pos: ou(garde), quantite, ferme };
    let t = Trouvailles::nouvelles(
        12,
        vec![
            endroit(Garde::Mairie(40), 9000.0, true),
            endroit(Garde::Depot(3), 500.0, false),
            endroit(Garde::Vehicule(7), 0.0, false),
            endroit(Garde::Cale(9), 2500.0, false),
            endroit(Garde::Fosse(4), 500.0, false),
        ],
    );
    // Ceux où l'on peut en prendre d'abord, du plus gros au plus petit ; les vides ne comptent pas.
    let ordre: Vec<Garde> = t.gros.iter().map(|e| e.garde).collect();
    assert_eq!(ordre, [Garde::Cale(9), Garde::Depot(3), Garde::Fosse(4), Garde::Mairie(40)]);
    assert_eq!((t.ressource, t.total, t.ferme, t.endroits), (12, 3500.0, 9000.0, 4));
    let m = |trouvailles| ServerMessage::Trouvailles { tick: 9, trouvailles };
    let b = m(t.clone()).encode();
    assert_eq!(ServerMessage::decode(&b), Ok(m(t.clone())));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    // Plus d'endroits qu'il n'en tient : les plus gros, et le compte de tous.
    let beaucoup = |n: u32| (0..n).map(|k| endroit(Garde::Depot(k), 1.0 + k as f32, false)).collect();
    let n = MAX_ENDROITS as u32 + 10;
    let plein = Trouvailles::nouvelles(1, beaucoup(n));
    assert_eq!((plein.gros.len(), plein.endroits, plein.gros[0].garde), (MAX_ENDROITS, n, Garde::Depot(n - 1)));
    assert_eq!(ServerMessage::decode(&m(plein.clone()).encode()), Ok(m(plein.clone())));
    // Un endroit de trop, ou plus d'endroits montrés que comptés.
    let mut trop = plein.clone();
    trop.gros.push(plein.gros[0]);
    assert!(ServerMessage::decode(&m(trop).encode()).is_err());
    assert!(ServerMessage::decode(&m(Trouvailles { endroits: 1, ..t }).encode()).is_err());
    // Ce qui garde les stocks d'un dépôt.
    let depot = DepotVue {
        numero: 5,
        pos: BREST,
        rayon: 40.0,
        stocks: vec![],
        emballes: vec![],
        conteneurs: vec![],
        mairie: false,
        ferme: false,
        ruine: None,
        navire: None,
        fosse: None,
    };
    let fosse = Some(FosseVue { corps: 1, capacite: 500 });
    let gardes = [
        depot.clone(),
        DepotVue { mairie: true, ..depot.clone() },
        DepotVue { fosse, ..depot.clone() },
        DepotVue { navire: Some(9), ..depot },
    ];
    let attendues = [Garde::Depot(5), Garde::Mairie(5), Garde::Fosse(5), Garde::Cale(9)];
    assert_eq!(gardes.each_ref().map(Garde::du_depot), attendues);
    // Plus rien nulle part.
    let rien = m(Trouvailles::nouvelles(1, vec![]));
    assert_eq!(ServerMessage::decode(&rien.encode()), Ok(rien));
}

#[test]
fn transports_du_monde() {
    use beta1_common::protocol::{
        Bout, FluxVu, Garde, Libre, MAX_FLUX, MAX_LIBRES, Moyen, ParcVu, Port, Porte, TransportsVus,
    };
    for oui in [false, true] {
        let m = ClientMessage::VoirTransports { oui };
        assert_eq!(ClientMessage::decode(&m.encode()), Ok(m));
    }
    let parc = |moyen, genre, total, attente: u32| {
        let libres = (0..attente.min(MAX_LIBRES as u32)).map(|k| Libre { numero: 7 + 3 * k, pos: BREST }).collect();
        ParcVu { moyen, genre, total, attente, libres }
    };
    let depot = Bout::Stocks { garde: Garde::Depot(4), pos: Some(BREST) };
    let brest = Bout::Port(Port { categorie: 5, rang: 2 });
    let flux = |moyen, porte, de, vers, permanent| FluxVu { moyen, porte, de, vers, permanent, transports: 3 };
    let t = TransportsVus {
        parcs: vec![
            parc(Moyen::Vehicule, 2, 5, 0),
            parc(Moyen::Vehicule, 9, 40, 30),
            parc(Moyen::Aeronef, 1, 2, 2),
            parc(Moyen::Train, 0, 1, 1),
        ],
        flux: vec![
            flux(Moyen::Vehicule, Porte::Ressources(vec![3]), Some(depot), Some(Bout::Point(BREST)), false),
            flux(Moyen::Vehicule, Porte::Besoins, Some(depot), Some(Bout::Chantiers(BREST)), true),
            flux(Moyen::Vehicule, Porte::Besoins, Some(depot), Some(Bout::Formation(12)), true),
            flux(Moyen::Vehicule, Porte::Ressources(vec![3, 8]), Some(depot), Some(Bout::Unite(80)), false),
            flux(Moyen::Navire, Porte::Ressources(vec![]), Some(brest), None, false),
            flux(
                Moyen::Navire,
                Porte::Debarquement,
                Some(Bout::Stocks { garde: Garde::Cale(9), pos: None }),
                Some(Bout::Point(BREST)),
                true,
            ),
            flux(Moyen::Navire, Porte::Colons, None, Some(Bout::Point(BREST)), true),
        ],
        autres: 0,
    };
    let m = |transports: &TransportsVus| ServerMessage::Transports { tick: 9, transports: transports.clone() };
    let b = m(&t).encode();
    assert_eq!(ServerMessage::decode(&b), Ok(m(&t)));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    assert_eq!(ServerMessage::decode(&m(&TransportsVus::default()).encode()), Ok(m(&TransportsVus::default())));
    let refuse = |x: &TransportsVus| assert!(ServerMessage::decode(&m(x).encode()).is_err());
    // Deux fois le même type, plus de libres que de transports, ou moins de libres montrés que possible.
    let parcs = |parcs| TransportsVus { parcs, ..t.clone() };
    refuse(&parcs(vec![parc(Moyen::Vehicule, 2, 5, 0), parc(Moyen::Vehicule, 2, 5, 1)]));
    refuse(&parcs(vec![parc(Moyen::Vehicule, 2, 1, 2)]));
    refuse(&parcs(vec![ParcVu { libres: vec![], ..parc(Moyen::Vehicule, 2, 5, 1) }]));
    // Un flux sans transport, des ressources en désordre, d'autres flux alors qu'il y avait la place de les dire.
    let un = |f| TransportsVus { flux: vec![f], ..t.clone() };
    refuse(&un(FluxVu { transports: 0, ..t.flux[0].clone() }));
    refuse(&un(FluxVu { porte: Porte::Ressources(vec![8, 3]), ..t.flux[0].clone() }));
    refuse(&TransportsVus { autres: 1, ..t.clone() });
    let plein = TransportsVus { flux: vec![t.flux[0].clone(); MAX_FLUX], autres: 1, ..t.clone() };
    assert_eq!(ServerMessage::decode(&m(&plein).encode()), Ok(m(&plein)));
}

#[test]
fn charger_et_garder_a_bord() {
    use beta1_common::protocol::Consigne;
    let ordre = |navette| ClientMessage::Ordre {
        unites: vec![7],
        consigne: Consigne::Charger { depot: 1, ressource: 12, quantite: 0.0, vers: Destination::ABord, navette },
    };
    assert_eq!(ClientMessage::decode(&ordre(false).encode()), Ok(ordre(false)));
    // En navette, il faut bien décharger quelque part.
    assert_eq!(ClientMessage::decode(&ordre(true).encode()), Err(Invalid));
}

#[test]
fn suivre_et_itineraires() {
    use beta1_common::protocol::{
        EtatItineraire, ItineraireVue, MAX_POINTS_ITINERAIRE, MAX_POINTS_PARCOURS, MAX_SUIVIES, Parcours,
        PointItineraire, au_decimetre,
    };
    // Suivre : vide permis, borné, strictement croissant.
    for unites in [vec![], vec![0, 7, 8, u32::MAX]] {
        let m = ClientMessage::Suivre { unites };
        assert_eq!(ClientMessage::decode(&m.encode()), Ok(m));
    }
    assert!(
        ClientMessage::decode(&ClientMessage::Suivre { unites: (0..MAX_SUIVIES as u32 + 1).collect() }.encode())
            .is_err()
    );
    assert!(ClientMessage::decode(&[4, 2, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F, 0]).is_err());

    // Points au décimètre, d'une tile à l'autre, d'une vitesse à l'autre.
    let p = |x: f32, y: f32, v: f32| PointItineraire::new(BREST.offset([x, y]), v);
    let points = vec![p(3.33, -1.07, 1.5), p(480.0, 260.0, 1.5), p(1520.4, 260.0, 25.0), p(-90_000.0, 3.0, 99.0)];
    assert_eq!(points[3].vitesse, 255);
    assert_eq!(points[2].vitesse_ms(), 25.0);
    assert!(points[1].pos.distance(BREST.offset([480.0, 260.0])) < 0.06);
    assert_eq!(au_decimetre(points[2].pos), points[2].pos);
    let it = |numero, etat, points| ItineraireVue { numero, etat, points, suite: Parcours::default() };
    let m = ServerMessage::Itineraires {
        tick: 90,
        itineraires: vec![
            it(3, EtatItineraire::Aucun, vec![]),
            it(4, EtatItineraire::Calcul, vec![]),
            it(9, EtatItineraire::Pret, points.clone()),
            it(10, EtatItineraire::Echec, vec![]),
            // Le reste d'un parcours : un point, ou une boucle qui y ramène.
            ItineraireVue { suite: parcours(1, false), ..it(11, EtatItineraire::Pret, points.clone()) },
            ItineraireVue { suite: parcours(MAX_POINTS_PARCOURS - 1, true), ..it(12, EtatItineraire::Calcul, vec![]) },
        ],
    };
    let b = m.encode();
    assert_eq!(ServerMessage::decode(&b), Ok(m.clone()));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    // Les points se recalent sur le décimètre sans dériver, même loin.
    let long: Vec<_> = (0..MAX_POINTS_ITINERAIRE).map(|k| p(k as f32 * 37.77, (k % 7) as f32 * 0.31, 1.0)).collect();
    let m = ServerMessage::Itineraires { tick: 1, itineraires: vec![it(1, EtatItineraire::Pret, long)] };
    assert_eq!(ServerMessage::decode(&m.encode()), Ok(m));

    let refuse = |m: ServerMessage| assert!(ServerMessage::decode(&m.encode()).is_err(), "{m:?}");
    refuse(ServerMessage::Itineraires { tick: 1, itineraires: vec![it(1, EtatItineraire::Pret, vec![])] });
    refuse(ServerMessage::Itineraires {
        tick: 1,
        itineraires: vec![it(1, EtatItineraire::Pret, vec![points[0]; MAX_POINTS_ITINERAIRE + 1])],
    });
    refuse(ServerMessage::Itineraires {
        tick: 1,
        itineraires: vec![it(1, EtatItineraire::Pret, vec![points[0], p(100_010.0, 0.0, 1.0)])],
    });
    refuse(ServerMessage::Itineraires {
        tick: 1,
        itineraires: (0..MAX_SUIVIES as u32 + 1).map(|n| it(n, EtatItineraire::Aucun, vec![])).collect(),
    });
    for suite in [parcours(MAX_POINTS_PARCOURS, false), parcours(0, true)] {
        let it = ItineraireVue { suite, ..it(1, EtatItineraire::Aucun, vec![]) };
        refuse(ServerMessage::Itineraires { tick: 1, itineraires: vec![it] });
    }
    // État inconnu.
    assert!(ServerMessage::decode(&[12, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 4]).is_err());
}

#[test]
fn positions_de_toutes_les_unites() {
    use beta1_common::protocol::{CASES_POSITION, MAX_POSITIONS, PositionVue, Sorte};
    let p = |numero, sorte, pos| PositionVue::new(numero, 7, sorte, pos);
    // Case de 3,9 m : le centre de la case est à moins de 2,8 m de la position.
    let x = p(3, Sorte::Unite, BREST);
    assert!(x.pos().distance(BREST) < 2.8, "{:?}", x.pos());
    assert_eq!(PositionVue::new(1, 0, Sorte::Unite, Pos::new(146, 6839, -500.0, 499.99)).case, [0, 255]);
    assert_eq!(
        PositionVue::new(1, 0, Sorte::Unite, Pos::new(146, 6839, 500.0, 0.0)).tile,
        TileId { ix: 147, iy: 6839 }
    );
    assert_eq!(
        PositionVue::new(1, 0, Sorte::Unite, Pos::new(146, 6839, 500.0, 0.0)).case,
        [0, (CASES_POSITION / 2) as u8]
    );

    let loin = BREST.offset([3000.0, 0.0]);
    let m = ServerMessage::Positions {
        tick: 80,
        positions: vec![
            p(3, Sorte::Unite, BREST),
            p(9, Sorte::Aeronef, BREST.offset([10.0, 10.0])),
            p(12, Sorte::Navire, BREST.offset([20.0, 10.0])),
            p(13, Sorte::Train, BREST.offset([20.0, 30.0])),
            PositionVue { genre: u16::MAX, ..p(u32::MAX, Sorte::Unite, BREST) },
            p(4, Sorte::Unite, loin),
        ],
    };
    let b = m.encode();
    assert_eq!(ServerMessage::decode(&b), Ok(m.clone()));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    let vide = ServerMessage::Positions { tick: 1, positions: vec![] };
    assert_eq!(ServerMessage::decode(&vide.encode()), Ok(vide));
    // Compact : une tile, puis 5 octets par unité de numéro proche.
    let n = 1000;
    let m = ServerMessage::Positions { tick: 1, positions: (0..n).map(|k| p(k, Sorte::Unite, BREST)).collect() };
    assert!(m.encode().len() <= 1 + 8 + 1 + 8 + 2 + 5 * n as usize);

    let refuse = |m: ServerMessage| assert!(ServerMessage::decode(&m.encode()).is_err(), "{m:?}");
    // Numéros d'une tile croissants par construction (écarts) ; tiles non croissantes : refusées.
    refuse(ServerMessage::Positions { tick: 1, positions: vec![p(5, Sorte::Unite, loin), p(6, Sorte::Unite, BREST)] });
    refuse(ServerMessage::Positions {
        tick: 1,
        positions: vec![p(5, Sorte::Unite, BREST), p(6, Sorte::Unite, loin), p(7, Sorte::Unite, BREST)],
    });
    // Trop d'unités : refusé.
    refuse(ServerMessage::Positions {
        tick: 1,
        positions: (0..MAX_POSITIONS as u32 + 1).map(|k| p(k, Sorte::Unite, BREST)).collect(),
    });
    let ok = ServerMessage::Positions {
        tick: 1,
        positions: (0..MAX_POSITIONS as u32).map(|k| p(k, Sorte::Unite, BREST)).collect(),
    };
    assert!(ServerMessage::decode(&ok.encode()).is_ok());
    // La sorte est dans les 2 bits bas du varint du genre, avant les deux octets de case.
    let b = ServerMessage::Positions { tick: 1, positions: vec![p(0, Sorte::Train, BREST)] }.encode();
    assert_eq!(b[b.len() - 3], 7 << 2 | 3);
}

#[test]
fn controle_des_communes() {
    use beta1_common::protocol::{Bilan, EtatCommune, Hygiene, MAX_COMMUNES_CONTROLE};
    let c = |code, zombies, corps, mairie| EtatCommune {
        code,
        zombies,
        corps,
        mairie,
        incinerateur: false,
        colons: 0,
        malades: 0,
        travaillent: 0,
        hygiene: Hygiene::default(),
    };
    let serres = Hygiene { eaux_usees: true, entasses: true, ..Hygiene::default() };
    let bilan = Bilan {
        elimines: 1_250_000,
        incineres: 3_400,
        restants: 41_000_000,
        refugies: [0, 3_000_000, 1, 0, 500_000, 0],
    };
    let m = ServerMessage::Controle {
        tick: 72_000,
        bilan,
        communes: vec![
            c(29_022, 0, 0, true),
            EtatCommune { incinerateur: true, ..c(29_238, 812, 35, false) },
            EtatCommune { colons: 12_400, malades: 31, hygiene: serres, travaillent: 800, ..c(35_288, 0, 0, true) },
            c(97_411, 0, 0, false),
        ],
    };
    let b = m.encode();
    assert_eq!(ServerMessage::decode(&b), Ok(m.clone()));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    // Sans commune : les totaux seuls.
    let seul = ServerMessage::Controle { tick: 1, bilan, communes: vec![] };
    assert_eq!(ServerMessage::decode(&seul.encode()), Ok(seul));
    // Des drapeaux inconnus ; trop de communes.
    let mut b = ServerMessage::Controle { tick: 1, bilan, communes: vec![c(1, 0, 0, true)] }.encode();
    *b.last_mut().unwrap() = 8;
    assert!(ServerMessage::decode(&b).is_err());
    // Plus de malades, ou de travailleurs, que de colons ; une hygiène inconnue.
    let colonie = |malades| EtatCommune { colons: 2, malades, ..c(1, 0, 0, true) };
    let un = |x| ServerMessage::Controle { tick: 1, bilan, communes: vec![x] }.encode();
    assert!(ServerMessage::decode(&un(colonie(2))).is_ok() && ServerMessage::decode(&un(colonie(3))).is_err());
    assert!(ServerMessage::decode(&un(EtatCommune { travaillent: 3, ..colonie(0) })).is_err());
    let mut b = un(colonie(1));
    let hygiene = b.len() - 2;
    b[hygiene] = 8;
    assert!(ServerMessage::decode(&b).is_err());
    assert!(!serres.saine() && Hygiene::default().avec(serres) == serres);
    let trop = (0..MAX_COMMUNES_CONTROLE as u32 + 1).map(|k| c(k, 1, 0, false)).collect();
    assert!(ServerMessage::decode(&ServerMessage::Controle { tick: 1, bilan, communes: trop }.encode()).is_err());
}

#[test]
fn accuses_de_pose() {
    use beta1_common::protocol::{MAX_ELEMENTS_POSE, RefusChantier};
    let m = ServerMessage::AccusePose {
        jeton: 7,
        elements: 20,
        refus: vec![(0, RefusChantier::Terrain), (3, RefusChantier::Occupee), (19, RefusChantier::Incinerateur)],
    };
    let b = m.encode();
    assert_eq!(ServerMessage::decode(&b), Ok(m));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    let tout = ServerMessage::AccusePose { jeton: 0, elements: MAX_ELEMENTS_POSE as u16, refus: vec![] };
    assert_eq!(ServerMessage::decode(&tout.encode()), Ok(tout));
    // Rang hors de la pose, rangs non croissants, pose vide ou trop grande, raison inconnue : refusés.
    let refuse = |m: ServerMessage| assert!(ServerMessage::decode(&m.encode()).is_err(), "{m:?}");
    refuse(ServerMessage::AccusePose { jeton: 0, elements: 3, refus: vec![(3, RefusChantier::Piste)] });
    refuse(ServerMessage::AccusePose {
        jeton: 0,
        elements: 3,
        refus: vec![(1, RefusChantier::Piste), (1, RefusChantier::Dessous)],
    });
    refuse(ServerMessage::AccusePose { jeton: 0, elements: 0, refus: vec![] });
    refuse(ServerMessage::AccusePose { jeton: 0, elements: MAX_ELEMENTS_POSE as u16 + 1, refus: vec![] });
    let mut b = ServerMessage::AccusePose { jeton: 0, elements: 2, refus: vec![(1, RefusChantier::Inconnu)] }.encode();
    *b.last_mut().unwrap() = RefusChantier::TOUS.len() as u8;
    assert!(ServerMessage::decode(&b).is_err());
}

fn navette_largage(ressources: Vec<u16>) -> beta1_common::protocol::Consigne {
    let a = BREST.offset([900.0, 0.0]);
    beta1_common::protocol::Consigne::NavetteLargage { depot: 3, ressources, de: BREST, a }
}

#[test]
fn ordres_aux_formations() {
    use beta1_common::protocol::{Consigne, ElementPose};
    for c in [
        ClientMessage::OrdreFormation { formation: 0, consigne: Consigne::Tenir },
        ClientMessage::OrdreFormation { formation: u32::MAX, consigne: Consigne::Rejoindre { but: BREST } },
        ClientMessage::OrdreFormation { formation: 3, consigne: Consigne::Detacher },
        ClientMessage::OrdreFormation { formation: 3, consigne: Consigne::Rattacher { formation: 9 } },
        ClientMessage::OrdreFormation {
            formation: 7,
            consigne: Consigne::Construire {
                elements: vec![ElementPose { construction: 2, pos: BREST, cap: 200, niveau: 0 }],
                zone: ZonePose { centre: BREST, rayon: RAYON_ZONE },
                jeton: 3,
            },
        },
        ClientMessage::Ordre { unites: vec![4, 5], consigne: Consigne::Detacher },
        ClientMessage::Ordre { unites: vec![4], consigne: Consigne::Rattacher { formation: u32::MAX } },
        ClientMessage::Ordre { unites: vec![4, 9], consigne: Consigne::Transborder { navire: 70_000, plage: BREST } },
        ClientMessage::Ordre { unites: vec![4, 9], consigne: Consigne::Rembarquer { navire: 70_000, plage: BREST } },
        ClientMessage::Ordre { unites: vec![4, 9], consigne: Consigne::Reprendre { navire: 70_000, depot: 300 } },
        ClientMessage::Ordre { unites: vec![4], consigne: navette_largage(vec![]) },
        ClientMessage::Ordre { unites: vec![4, 9], consigne: navette_largage(vec![2, 70, 65_535]) },
    ] {
        dans_l_organigramme(&c);
        let b = c.encode();
        assert_eq!(ClientMessage::decode(&b), Ok(c), "{b:?}");
        for n in 0..b.len() {
            assert!(ClientMessage::decode(&b[..n]).is_err());
        }
    }
    // Ressources à larguer en désordre, en double ou trop nombreuses : refusées.
    for r in [vec![3, 2], vec![2, 2], (0..beta1_common::protocol::MAX_LOTS as u16 + 1).collect()] {
        let b = ClientMessage::Ordre { unites: vec![4], consigne: navette_largage(r) }.encode();
        assert!(ClientMessage::decode(&b).is_err());
    }
    // Genre inconnu.
    let mut b = ClientMessage::OrdreFormation { formation: 1, consigne: Consigne::Detacher }.encode();
    *b.last_mut().unwrap() = 21;
    assert!(ClientMessage::decode(&b).is_err());
}

#[test]
fn genres_et_buts_des_consignes() {
    use beta1_common::protocol::{
        CONSIGNE_DETACHER, CONSIGNE_NAVETTE, CONSIGNE_REJOINDRE, CONSIGNE_REMBARQUER, CONSIGNE_REPRENDRE,
        CONSIGNE_TENIR, CONSIGNE_TRANSBORDER, Consigne,
    };
    assert_eq!(Consigne::Tenir.genre(), CONSIGNE_TENIR);
    assert_eq!(Consigne::Rejoindre { but: BREST }.genre(), CONSIGNE_REJOINDRE);
    assert_eq!(Consigne::Rejoindre { but: BREST }.but(), Some(BREST));
    assert_eq!(Consigne::Batir { zone: BREST }.but(), Some(BREST));
    assert_eq!(Consigne::Tenir.but(), None);
    assert_eq!(Consigne::Detacher.genre(), CONSIGNE_DETACHER);
    let navette =
        Consigne::Charger { depot: 0, ressource: 0, quantite: 0.0, vers: Destination::Depot(1), navette: true };
    assert_eq!(navette.genre(), CONSIGNE_NAVETTE);
    let transborder = Consigne::Transborder { navire: 7, plage: BREST };
    assert_eq!((transborder.genre(), transborder.but()), (CONSIGNE_TRANSBORDER, Some(BREST)));
    let rembarquer = Consigne::Rembarquer { navire: 7, plage: BREST };
    assert_eq!((rembarquer.genre(), rembarquer.but()), (CONSIGNE_REMBARQUER, Some(BREST)));
    let reprendre = Consigne::Reprendre { navire: 7, depot: 2 };
    assert_eq!((reprendre.genre(), reprendre.but()), (CONSIGNE_REPRENDRE, None));
}

#[test]
fn organigramme() {
    use beta1_common::protocol::{
        CONSIGNE_DERNIERE, CONSIGNE_REJOINDRE, CONSIGNE_TENIR, Echelon, FormationVue, MAX_FORMATIONS_VUES,
        MAX_PLAGES_MEMBRES, Plages,
    };
    let f = |numero: u32, parent: Option<u32>, echelon: Echelon, membres: Plages| FormationVue {
        numero,
        modele: Some(3),
        echelon,
        parent,
        ordinal: 2,
        regiment: Some(1),
        membres,
        consigne: CONSIGNE_REJOINDRE,
        but: Some(BREST),
        propre: true,
        dissoute: false,
        navire: Some(numero ^ 1),
    };
    let dissoute = FormationVue {
        numero: 40,
        modele: None,
        echelon: Echelon::Groupe,
        parent: None,
        ordinal: 0,
        regiment: None,
        membres: Plages::default(),
        consigne: CONSIGNE_TENIR,
        but: None,
        propre: false,
        dissoute: true,
        navire: None,
    };
    let m = ServerMessage::Organigramme {
        tick: 77,
        formations: vec![
            f(0, None, Echelon::Regiment, Plages::default()),
            f(1, Some(0), Echelon::Compagnie, Plages(vec![(100, 104)])),
            f(2, Some(1), Echelon::Groupe, Plages(vec![(0, 1), (5, 9), (u32::MAX - 1, u32::MAX)])),
            dissoute.clone(),
            f(u32::MAX, Some(u32::MAX - 1), Echelon::Equipe, Plages(vec![(7, 8)])),
        ],
    };
    let b = m.encode();
    assert_eq!(ServerMessage::decode(&b), Ok(m));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    let refuse = |formations: Vec<FormationVue>| {
        let m = ServerMessage::Organigramme { tick: 1, formations };
        assert!(ServerMessage::decode(&m.encode()).is_err(), "{m:?}");
    };
    // Sa propre supérieure ; une dissoute avec des membres ou une consigne.
    refuse(vec![f(4, Some(4), Echelon::Section, Plages::default())]);
    refuse(vec![FormationVue { membres: Plages(vec![(1, 2)]), ..dissoute.clone() }]);
    refuse(vec![FormationVue { consigne: CONSIGNE_REJOINDRE, ..dissoute.clone() }]);
    refuse(vec![FormationVue { propre: true, ..dissoute.clone() }]);
    refuse(vec![FormationVue { navire: Some(0), ..dissoute.clone() }]);
    // Trop de plages de membres, trop de formations.
    let plages = Plages((0..=MAX_PLAGES_MEMBRES as u32).map(|k| (2 * k, 2 * k + 1)).collect());
    refuse(vec![f(1, None, Echelon::Groupe, plages)]);
    refuse((0..=MAX_FORMATIONS_VUES as u32).map(|k| f(k, None, Echelon::Groupe, Plages::default())).collect());
    // Une formation peut avoir reçu n'importe quelle consigne ; un genre inconnu est refusé.
    let avec = |consigne| FormationVue { consigne, ..f(1, None, Echelon::Groupe, Plages::default()) };
    for consigne in CONSIGNE_TENIR..=CONSIGNE_DERNIERE {
        let m = ServerMessage::Organigramme { tick: 1, formations: vec![avec(consigne)] };
        assert_eq!(ServerMessage::decode(&m.encode()), Ok(m));
    }
    refuse(vec![avec(CONSIGNE_DERNIERE + 1)]);
    // Échelon inconnu ; genre de consigne inconnu.
    let un = |o: u8, consigne: u8| {
        let mut w = Writer::default();
        let m = ServerMessage::Organigramme { tick: 0, formations: vec![dissoute.clone()] };
        let mut b = m.encode();
        // Octet de l'échelon : après le tag, le tick (8), le compte (1) et le numéro (1).
        b[11] = o;
        let n = b.len();
        // Puis son but et son navire, absents.
        b[n - 3] = consigne;
        w.bytes(&b);
        ServerMessage::decode(&w.buf).is_ok()
    };
    assert!(un(Echelon::Groupe as u8 | 0x20, CONSIGNE_TENIR));
    assert!(un(Echelon::GroupeNaval as u8 | 0x20, CONSIGNE_TENIR));
    assert!(!un(7 | 0x20, CONSIGNE_TENIR));
    assert!(!un(Echelon::Groupe as u8 | 0x28, CONSIGNE_TENIR));
    assert!(!un(Echelon::Groupe as u8 | 0x20, 20));
}

#[test]
fn nucleaire_tir_et_degats() {
    use beta1_common::nucleaire::Explosion;
    use beta1_common::protocol::{
        DegatsTile, ExplosionNucleaire, MAX_SOUFFLES_TILE, MAX_TILES_DEGATS, Plages, SouffleArbres,
    };
    let m = ServerMessage::Nucleaire {
        explosions: vec![ExplosionNucleaire {
            pos: BREST,
            kt: 300.0,
            hauteur: 1500.0,
            tick: 601,
            graine: 7,
            humide: 1.45,
            visibilite: 30_000.0,
            z: 1620.0,
        }],
    };
    assert_eq!(ServerMessage::decode(&m.encode()), Ok(m));
    let souffle = |x| SouffleArbres::new(BREST.offset([x, 700.0]), &Explosion::chimique(10.0, 0.0));
    let t = |ix, n: usize| DegatsTile {
        tile: TileId { ix, iy: 6839 },
        etats: (0..n).map(|k| (k % 4) as u8).collect(),
        feux: (0..n).map(|k| (k % 3) as u8).collect(),
        deblayees: Plages::depuis((0..n as u32).filter(|k| k % 7 < 4)),
        souffles: (0..n % 9).map(|k| souffle(0.3 * k as f32)).collect(),
    };
    let m = ServerMessage::Degats { tick: 9, tiles: vec![t(146, 0), t(147, 5), t(148, 1000)] };
    let b = m.encode();
    let taille: usize = [t(146, 0), t(147, 5), t(148, 1000)].iter().map(DegatsTile::taille).sum();
    assert_eq!(b.len(), 1 + 8 + 1 + taille);
    assert_eq!(ServerMessage::decode(&b), Ok(m));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    let refuse = |m: ServerMessage| assert!(ServerMessage::decode(&m.encode()).is_err());
    refuse(ServerMessage::Degats { tick: 1, tiles: vec![] });
    refuse(ServerMessage::Degats { tick: 1, tiles: vec![t(147, 1), t(146, 1)] });
    refuse(ServerMessage::Degats { tick: 1, tiles: (0..MAX_TILES_DEGATS as i32 + 1).map(|i| t(i, 1)).collect() });
    refuse(ServerMessage::Degats { tick: 1, tiles: vec![DegatsTile { feux: vec![3, 0, 0, 0, 0], ..t(146, 5) }] });
    let avec = |souffles| ServerMessage::Degats { tick: 1, tiles: vec![DegatsTile { souffles, ..t(146, 5) }] };
    refuse(avec(vec![SouffleArbres { kt: 0.0, ..souffle(0.0) }]));
    refuse(avec(vec![SouffleArbres { hauteur: f32::NAN, ..souffle(0.0) }]));
    refuse(avec(vec![souffle(0.0); MAX_SOUFFLES_TILE + 1]));
}

#[test]
fn coupures_par_tile() {
    use beta1_common::protocol::{
        CoupuresTile, CratereVue, MAX_EPAVES_TILE, MAX_TABLIERS_PONT, MAX_TILES_COUPURES, PONT_DETRUIT, PONT_ENDOMMAGE,
        PontVue,
    };
    let pont = |local, etat, n: usize| PontVue { local, etat, tabliers: (0..n as u64).map(|k| 7 << 40 | k).collect() };
    let t = |ix, n: usize| CoupuresTile {
        tile: TileId { ix, iy: 6839 },
        crateres: (0..n).map(|k| CratereVue { local: [k as f32, -3.5], rayon: 1.7, coupe: k % 2 == 0 }).collect(),
        ponts: (0..n % 3).map(|k| pont([12.0, k as f32], PONT_ENDOMMAGE + (k % 2) as u8, 3 * k)).collect(),
        voies: (0..n % 4).map(|k| [k as f32, 7.25]).collect(),
        epaves_degagees: (0..n as u32).map(|k| 3 * k).collect(),
        barrages: (0..n % 5).map(|k| [-8.5, k as f32]).collect(),
    };
    let tiles = vec![t(146, 0), t(147, 5), t(148, 40)];
    let m = ServerMessage::Coupures { tick: 9, tiles: tiles.clone() };
    let b = m.encode();
    assert!(b.len() <= 1 + 8 + 1 + tiles.iter().map(CoupuresTile::taille).sum::<usize>());
    assert_eq!(ServerMessage::decode(&b), Ok(m));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    let refuse = |m: ServerMessage| assert!(ServerMessage::decode(&m.encode()).is_err());
    refuse(ServerMessage::Coupures { tick: 1, tiles: vec![] });
    refuse(ServerMessage::Coupures { tick: 1, tiles: vec![t(147, 1), t(146, 1)] });
    refuse(ServerMessage::Coupures { tick: 1, tiles: (0..MAX_TILES_COUPURES as i32 + 1).map(|i| t(i, 1)).collect() });
    let cratere = |local, rayon| CoupuresTile { crateres: vec![CratereVue { local, rayon, coupe: true }], ..t(146, 0) };
    refuse(ServerMessage::Coupures { tick: 1, tiles: vec![cratere([0.0, 0.0], 0.0)] });
    refuse(ServerMessage::Coupures { tick: 1, tiles: vec![cratere([0.0, f32::NAN], 2.0)] });
    refuse(ServerMessage::Coupures { tick: 1, tiles: vec![cratere([900.0, 0.0], 2.0)] });
    refuse(ServerMessage::Coupures { tick: 1, tiles: vec![CoupuresTile { voies: vec![[0.0, 502.0]], ..t(146, 0) }] });
    refuse(ServerMessage::Coupures {
        tick: 1,
        tiles: vec![CoupuresTile { barrages: vec![[0.0, 502.0]], ..t(146, 0) }],
    });
    let trop = (0..=MAX_EPAVES_TILE as u32).collect();
    refuse(ServerMessage::Coupures { tick: 1, tiles: vec![CoupuresTile { epaves_degagees: trop, ..t(146, 0) }] });
    let seul = |etat, n| {
        let tiles = vec![CoupuresTile { ponts: vec![pont([0.0, 0.0], etat, n)], ..t(146, 0) }];
        ServerMessage::Coupures { tick: 1, tiles }
    };
    let plein = seul(PONT_DETRUIT, MAX_TABLIERS_PONT);
    assert_eq!(ServerMessage::decode(&plein.encode()), Ok(plein));
    refuse(seul(0, 1));
    refuse(seul(3, 1));
    refuse(seul(PONT_DETRUIT, MAX_TABLIERS_PONT + 1));
}

#[test]
fn garnisons_des_lieux() {
    use beta1_common::protocol::{GarnisonVue, MAX_GARNISONS};
    let g = |categorie, rang, nombre| GarnisonVue { categorie, rang, nombre };
    let m = |lieux: Vec<GarnisonVue>| ServerMessage::Garnisons { tick: 9, lieux };
    for x in [m(vec![]), m(vec![g(4, 0, 12), g(4, 700, 1), g(6, 3, 100)])] {
        let b = x.encode();
        assert_eq!(ServerMessage::decode(&b), Ok(x));
        for n in 0..b.len() {
            assert!(ServerMessage::decode(&b[..n]).is_err());
        }
    }
    // Personne, catégorie inconnue, désordre, double, trop.
    let refuse = |x: Vec<GarnisonVue>| assert!(ServerMessage::decode(&m(x).encode()).is_err());
    refuse(vec![g(4, 0, 0)]);
    refuse(vec![g(SANS_CATEGORIE, 0, 1)]);
    refuse(vec![g(6, 0, 1), g(4, 0, 1)]);
    refuse(vec![g(4, 5, 1), g(4, 5, 1)]);
    refuse((0..=MAX_GARNISONS as u32).map(|k| g(4, k, 1)).collect());
}

#[test]
fn energie_et_secours() {
    use beta1_common::protocol::{EN_MARCHE, SecoursVue};
    let s = |categorie, rang, groupes| SecoursVue { categorie, rang, groupes };
    let m = |centrales: Vec<u8>, secours| ServerMessage::Energie { tick: 9, centrales, secours };
    let pleine = m(vec![0, 127, EN_MARCHE], vec![s(12, 40, true), s(12, 41, false), s(13, 0, true)]);
    for x in [m(vec![], vec![]), pleine] {
        let b = x.encode();
        assert_eq!(ServerMessage::decode(&b), Ok(x));
        for n in 0..b.len() {
            assert!(ServerMessage::decode(&b[..n]).is_err());
        }
    }
    // Catégorie inconnue, désordre, double, trop de centrales.
    let refuse = |centrales, secours| assert!(ServerMessage::decode(&m(centrales, secours).encode()).is_err());
    refuse(vec![], vec![s(SANS_CATEGORIE, 0, true)]);
    refuse(vec![], vec![s(13, 0, true), s(12, 0, true)]);
    refuse(vec![], vec![s(12, 5, true), s(12, 5, false)]);
    refuse(vec![0; beta1_common::communes::MAX_CENTRALES + 1], vec![]);
}

#[test]
fn production_des_sites() {
    use beta1_common::protocol::{Consigne, EtatProduction, MAX_LOTS_TACHE, ProductionVue, TacheVue};
    let tache = |recette, lots| TacheVue { recette, lots, avancement: 128 };
    let p = |categorie, rang, etat| ProductionVue {
        categorie,
        rang,
        etat,
        file: vec![tache(3, 2), tache(4, 0)],
        lots: 70_000,
        ouvriers: 240,
        qualifies: 31,
    };
    let m = |sites: Vec<ProductionVue>| ServerMessage::Production { tick: 9, sites };
    let etats = [
        p(10, 4, EtatProduction::Marche),
        p(10, 5, EtatProduction::SansGarnison),
        p(11, 0, EtatProduction::SansCourant),
        p(11, 900, EtatProduction::Manque(65_535)),
        p(11, 901, EtatProduction::SansEquipage),
        p(11, 902, EtatProduction::SansPlace),
    ];
    for x in [m(vec![]), m(etats.to_vec())] {
        let b = x.encode();
        assert_eq!(ServerMessage::decode(&b), Ok(x));
        for n in 0..b.len() {
            assert!(ServerMessage::decode(&b[..n]).is_err());
        }
    }
    // Catégorie inconnue, désordre, double.
    let marche = EtatProduction::Marche;
    let refuse = |sites: Vec<ProductionVue>| assert!(ServerMessage::decode(&m(sites).encode()).is_err());
    refuse(vec![p(SANS_CATEGORIE, 0, marche)]);
    // Plus de gens du métier que d'ouvriers.
    refuse(vec![ProductionVue { ouvriers: 30, ..p(11, 0, marche) }]);
    // Une file vide, une tâche sans fin qui n'est pas la dernière, trop de lots.
    for file in [vec![], vec![tache(3, 0), tache(4, 1)], vec![tache(3, MAX_LOTS_TACHE + 1)]] {
        refuse(vec![ProductionVue { file, ..p(11, 0, marche) }]);
    }
    refuse(vec![p(11, 0, marche), p(10, 0, marche)]);
    refuse(vec![p(11, 5, marche), p(11, 5, marche)]);
    // Un ordre à un site d'une catégorie inconnue.
    for (categorie, valide) in [(SANS_CATEGORIE - 1, true), (SANS_CATEGORIE, false)] {
        let consigne = Consigne::Produire { categorie, rang: 0, geste: GesteFile::Vider };
        let b = ClientMessage::Ordre { unites: vec![], consigne }.encode();
        assert_eq!(ClientMessage::decode(&b).is_ok(), valide);
    }
}

#[test]
fn cales_et_liaisons() {
    use beta1_common::protocol::{CaleVue, Consigne, ConteneurVue, EmballeVue, EtatFret, LiaisonVue};
    let port = |rang| Some(Port { categorie: 6, rang });
    let liaison = |de, vers, navette| Liaison { de, vers, ressources: vec![], navette };
    // Charger, décharger, l'un puis l'autre, sans fin.
    let ordres = [
        (liaison(port(1), None, false), true),
        (liaison(None, port(1), false), true),
        (liaison(port(1), port(2), false), true),
        (liaison(port(1), port(2), true), true),
        // Aucun port, deux fois le même, une navette à un seul port, une catégorie inconnue.
        (liaison(None, None, false), false),
        (liaison(port(1), port(1), false), false),
        (liaison(port(1), None, true), false),
        (liaison(Some(Port { categorie: SANS_CATEGORIE, rang: 0 }), None, false), false),
        // Les ressources, chacune une fois, dans l'ordre.
        (Liaison { ressources: vec![2, 7], ..liaison(port(1), None, false) }, true),
        (Liaison { ressources: vec![7, 7], ..liaison(port(1), None, false) }, false),
        (Liaison { ressources: vec![7, 2], ..liaison(port(1), None, false) }, false),
    ];
    for (l, valide) in ordres {
        let m = ClientMessage::Ordre { unites: vec![7], consigne: Consigne::Fret(l) };
        assert_eq!(ClientMessage::decode(&m.encode()), if valide { Ok(m) } else { Err(Invalid) });
    }
    let fret = |decharge, etat| LiaisonVue { liaison: liaison(port(1), port(2), true), decharge, etat };
    let cale = |numero, liaison| CaleVue { numero, lots: vec![(3, 1.5e6), (9, 20.0)], liaison, ..CaleVue::default() };
    let complete = liaison(port(1), port(2), true);
    assert_eq!((complete.port(false), complete.port(true)), (port(1), port(2)));
    let m = |navires| ServerMessage::Cales { tick: 9, navires };
    let mut navires = vec![cale(7, None)];
    navires.extend(EtatFret::TOUS.iter().zip(8..).map(|(&e, n)| cale(n, Some(fret(n % 2 == 0, e)))));
    // Le plein, des obus ; à sec, il attend de quoi traverser.
    navires.push(CaleVue { carburant: Some(255), obus: Some(80), munitions: Some(255), ..cale(20, None) });
    navires.push(CaleVue { carburant: Some(0), attend: true, ..cale(21, None) });
    // Des palettes et des conteneurs dans ses cales.
    let emballes = vec![EmballeVue { ressource: 3, caisses: 0.0, palettes: 1.2e6 }];
    let conteneurs = vec![ConteneurVue { nombre: 240, contenu: vec![(3, 9000.0), (9, 4.0)] }];
    navires.push(CaleVue { emballes, conteneurs, ..cale(22, None) });
    let complet = m(navires);
    let b = complet.encode();
    assert_eq!(ServerMessage::decode(&b), Ok(complet));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    let refuse = |navires| assert!(ServerMessage::decode(&m(navires).encode()).is_err());
    // Sans moteur à carburant, il n'en attend pas.
    refuse(vec![CaleVue { attend: true, ..cale(7, None) }]);
    // Désordre ; il décharge, sans port où décharger.
    refuse(vec![cale(8, None), cale(7, None)]);
    let sans_port = LiaisonVue { liaison: liaison(port(1), None, false), decharge: true, etat: EtatFret::EnRoute };
    refuse(vec![cale(7, Some(sans_port))]);
}

#[test]
fn logements_par_tile() {
    use beta1_common::protocol::{HabitantsTile, MAX_LOGEMENTS_TILE, MAX_TILES_HABITANTS};
    let t = |ix, n: u64| HabitantsTile {
        tile: TileId { ix, iy: 6839 },
        logements: (0..n).map(|k| (240_000_000 + k * 7, 1 + (k % 300) as u32)).collect(),
    };
    let tiles = vec![t(146, 0), t(147, 5), t(148, 900)];
    let m = ServerMessage::Habitants { tick: 9, tiles: tiles.clone() };
    let b = m.encode();
    assert!(b.len() <= 1 + 8 + 1 + tiles.iter().map(HabitantsTile::taille).sum::<usize>());
    assert_eq!(ServerMessage::decode(&b), Ok(m));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    let refuse = |tiles| assert!(ServerMessage::decode(&ServerMessage::Habitants { tick: 1, tiles }.encode()).is_err());
    refuse(vec![]);
    refuse(vec![t(147, 1), t(146, 1)]);
    refuse((0..MAX_TILES_HABITANTS as i32 + 1).map(|i| t(i, 1)).collect());
    refuse(vec![t(146, MAX_LOGEMENTS_TILE as u64 + 1)]);
}

#[test]
fn passants_par_tile() {
    use beta1_common::protocol::{MAX_PASSANTS_TILE, MAX_POINTS_TRAJET, MAX_TILES_PASSANTS};
    use beta1_common::protocol::{Passant, PassantsTile, Sortie, Trajet};
    let porte = Pos { tile: TileId { ix: 146, iy: 6839 }, local: [480.0, -20.0] };
    // Une rue qui passe d'une tile à l'autre, puis tourne.
    let trajet = Trajet::new([porte, porte.offset([60.0, 0.0]), porte.offset([60.0, 80.04])]).unwrap();
    assert_eq!(trajet.longueur().round(), 140.0);
    let (ici, vers) = trajet.a(100.0).unwrap();
    assert!(ici.distance(porte.offset([60.0, 40.0])) < 0.1 && vers == [0.0, 1.0], "{ici:?} {vers:?}");
    assert_eq!((trajet.a(-5.0).unwrap().0, trajet.a(141.0)), (trajet.points()[0], None));
    assert_eq!(trajet.retour().points()[0], trajet.points()[2]);
    // Un seul point, trop de points, un bond.
    assert_eq!(Trajet::new([porte]), None);
    assert_eq!(Trajet::new((0..=MAX_POINTS_TRAJET).map(|k| porte.offset([k as f32, 0.0]))), None);
    assert_eq!(Trajet::new([porte, porte.offset([6_000.0, 0.0])]), None);

    let p = |numero, sortie, metier| Passant {
        numero,
        sortie,
        retour: numero % 2 == 0,
        metier,
        depart: 90_000_000,
        trajet: trajet.clone(),
    };
    let qui = vec![p(70_000, Sortie::Travail, Some(3)), p(4, Sortie::Mairie, None), p(5, Sortie::Voisin, Some(0))];
    let t = |ix, passants: Vec<Passant>| PassantsTile { tile: TileId { ix, iy: 6839 }, passants };
    let tiles = vec![t(146, qui.clone()), t(147, vec![])];
    let m = ServerMessage::Passants { tick: 9, tiles: tiles.clone() };
    let b = m.encode();
    assert!(b.len() <= 1 + 8 + 1 + tiles.iter().map(PassantsTile::taille).sum::<usize>());
    assert_eq!(ServerMessage::decode(&b), Ok(m));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    let refuse = |tiles| assert!(ServerMessage::decode(&ServerMessage::Passants { tick: 1, tiles }.encode()).is_err());
    refuse(vec![]);
    refuse(vec![t(147, vec![]), t(146, vec![])]);
    refuse((0..MAX_TILES_PASSANTS as i32 + 1).map(|i| t(i, vec![])).collect());
    refuse(vec![t(146, vec![qui[1].clone(); MAX_PASSANTS_TILE + 1])]);
}

#[test]
fn poches_de_survivants() {
    use beta1_common::catalogue::MAX_POCHES;
    use beta1_common::protocol::{EtatPoche, PocheVue};
    let p = |etat, survivants| PocheVue { etat, survivants, jusqu_au: 9_000_000 };
    for (k, e) in EtatPoche::TOUS.into_iter().enumerate() {
        assert_eq!(e as usize, k);
    }
    let poches = EtatPoche::TOUS.map(|e| p(e, 300)).to_vec();
    let m = ServerMessage::Poches { tick: 9, poches };
    let b = m.encode();
    assert_eq!(ServerMessage::decode(&b), Ok(m));
    for n in 0..b.len() {
        assert!(ServerMessage::decode(&b[..n]).is_err());
    }
    let trop = ServerMessage::Poches { tick: 9, poches: vec![p(EtatPoche::Tient, 1); MAX_POCHES + 1] };
    assert!(ServerMessage::decode(&trop.encode()).is_err());
    assert!(ServerMessage::decode(&ServerMessage::Poches { tick: 9, poches: vec![] }.encode()).is_ok());
}

#[test]
fn taches_dans_l_ordre_de_leur_octet() {
    use beta1_common::protocol::Tache;
    for (k, t) in Tache::TOUTES.into_iter().enumerate() {
        assert_eq!(t as usize, k);
    }
}

#[test]
fn dissuasion_et_votes() {
    use beta1_common::protocol::{
        Consigne, Demande, EtatDissuasion, EtatVote, MAX_VOTES, RaisonPerdu, RefusDemande, TirBalistiqueVue, VoteVue,
    };
    let cibles: Vec<Pos> = (0..10).map(|k| BREST.offset([k as f32 * 5000.0, 0.0])).collect();
    let demandes = [
        Demande::FrappeNucleaire { avion: 42, cible: BREST },
        Demande::TirBalistique { snle: 2, cibles: cibles.clone() },
    ];
    for d in &demandes {
        let c = ClientMessage::Demander(d.clone());
        assert_eq!(ClientMessage::decode(&c.encode()), Ok(c));
    }
    // Ni zéro cible, ni plus que de têtes possibles.
    for k in [0, 17] {
        let c = ClientMessage::Demander(Demande::TirBalistique { snle: 0, cibles: vec![BREST; k] });
        assert!(ClientMessage::decode(&c.encode()).is_err());
    }
    for c in [ClientMessage::Voter { vote: 7, pour: true }, ClientMessage::Voter { vote: u32::MAX, pour: false }] {
        assert_eq!(ClientMessage::decode(&c.encode()), Ok(c));
    }
    let mut b = ClientMessage::Voter { vote: 7, pour: true }.encode();
    *b.last_mut().unwrap() = 2;
    assert!(ClientMessage::decode(&b).is_err());
    let c = ClientMessage::Ordre { unites: vec![3], consigne: Consigne::Armer { chargement: 1 } };
    assert_eq!(ClientMessage::decode(&c.encode()), Ok(c));
    let c = ClientMessage::Ordre { unites: vec![3], consigne: Consigne::Armer { chargement: 8 } };
    assert!(ClientMessage::decode(&c.encode()).is_err());

    let vote = |numero, etat, voix| VoteVue {
        numero,
        demande: demandes[numero as usize % 2].clone(),
        fin: 2400,
        pour: 3,
        contre: 1,
        votants: 5,
        etat,
        voix,
    };
    let m = ServerMessage::Votes {
        tick: 2000,
        votes: vec![
            vote(1, EtatVote::EnCours, None),
            vote(2, EtatVote::Acquis, Some(true)),
            vote(5, EtatVote::Annule, Some(false)),
        ],
    };
    assert_eq!(ServerMessage::decode(&m.encode()), Ok(m));
    // Numéros croissants, au plus MAX_VOTES.
    let m = ServerMessage::Votes {
        tick: 0,
        votes: vec![vote(2, EtatVote::EnCours, None), vote(2, EtatVote::Refuse, None)],
    };
    assert!(ServerMessage::decode(&m.encode()).is_err());
    let m = ServerMessage::Votes {
        tick: 0,
        votes: (0..MAX_VOTES as u32 + 1).map(|k| vote(k, EtatVote::EnCours, None)).collect(),
    };
    assert_eq!(
        ServerMessage::decode(&m.encode())
            .map(|x| matches!(x, ServerMessage::Votes { votes, .. } if votes.len() == MAX_VOTES)),
        Ok(true)
    );
    for reponse in [Ok(12), Err(RefusDemande::CtmSansCourant), Err(RefusDemande::SansArme)] {
        let m = ServerMessage::AccuseDemande { reponse };
        assert_eq!(ServerMessage::decode(&m.encode()), Ok(m));
    }
    for raison in RaisonPerdu::TOUS {
        let m = ServerMessage::OrdrePerdu { raison };
        assert_eq!(ServerMessage::decode(&m.encode()), Ok(m));
    }
    let mut b = ServerMessage::OrdrePerdu { raison: RaisonPerdu::Debit }.encode();
    *b.last_mut().unwrap() = RaisonPerdu::TOUS.len() as u8;
    assert!(ServerMessage::decode(&b).is_err());
    let mut b = ServerMessage::AccuseDemande { reponse: Err(RefusDemande::SansArme) }.encode();
    *b.last_mut().unwrap() = RefusDemande::TOUS.len() as u8;
    assert!(ServerMessage::decode(&b).is_err());
    let m = ServerMessage::Dissuasion(EtatDissuasion {
        ctm: Some(BREST),
        garnison: 12,
        courant: true,
        missiles: vec![16, 15, 0, 16],
        tirs: vec![TirBalistiqueVue { snle: 1, cibles, depart: 6000, arrivee: 30_000 }],
    });
    assert_eq!(ServerMessage::decode(&m.encode()), Ok(m));
    let m = ServerMessage::Dissuasion(EtatDissuasion::default());
    assert_eq!(ServerMessage::decode(&m.encode()), Ok(m));
}

#[test]
fn zone_d_une_pose() {
    let en =
        |x: f32, y: f32| ElementPose { construction: 0, pos: BREST.offset([x, y]).normalized(), cap: 0, niveau: 0 };
    assert_eq!(ZonePose::de(&[]), None);
    // Un seul élément : le rayon d'un ordre Bâtir.
    assert_eq!(ZonePose::de(&[en(3.0, 0.0)]).unwrap().rayon, RAYON_ZONE);
    // Une ligne : son milieu, où que se serrent ses éléments, et de quoi la couvrir toute.
    let ligne: Vec<ElementPose> = [0.0, 1.0, 2.0, 3.0, 300.0].map(|x| en(x, 0.0)).into();
    let z = ZonePose::de(&ligne).unwrap();
    assert!((BREST.vector_to(z.centre)[0] - 150.0).abs() < 1e-2);
    assert!((160..=161).contains(&z.rayon), "{} m", z.rayon);
    assert!(z.couvre(&ligne) && !z.couvre(&[en(400.0, 0.0)]));
    // Le plus grand des plans, de coin à coin.
    let d = beta1_common::catalogue::MAX_DECALAGE_PLAN;
    let z = ZonePose::de(&[en(-d, -d), en(d, d)]).unwrap();
    assert!(z.rayon < RAYON_POSE_MAX && f32::from(z.rayon) > d * std::f32::consts::SQRT_2);
}

#[test]
fn traversees() {
    use beta1_common::geodesie::{self, Geo};
    use beta1_common::protocol::{EtapeConvoi, EtapeMer, MAX_ETAPES, TraverseeVue};
    let iroise = Geo { lat: 48.35, lon: -5.9 };
    let (acores, desirade) = (Geo { lat: 41.0, lon: -30.5 }, Geo { lat: 16.7, lon: -60.4 });
    let etapes = vec![EtapeMer::new(iroise, 9.0), EtapeMer::new(acores, 9.0), EtapeMer::new(desirade, 4.5)];
    let t = |numero, au_large, but, etapes: Vec<EtapeMer>| TraverseeVue {
        numero,
        genre: 3,
        rang: 12,
        au_large,
        but,
        unites: 40,
        embarcations: 2,
        tonnes: 9000,
        colons: 0,
        convoi: au_large.then_some(EtapeConvoi::VersPort),
        etapes,
    };
    let m = |navires| ServerMessage::Traversees { tick: 9, navires };
    let bonnes = m(vec![
        t(4, false, Some(BREST), etapes.clone()),
        t(7, true, None, etapes[..1].to_vec()),
        t(900, true, Some(BREST), etapes.clone()),
    ]);
    for x in [m(vec![]), bonnes] {
        let b = x.encode();
        assert_eq!(ServerMessage::decode(&b), Ok(x));
        for n in 0..b.len() {
            assert!(ServerMessage::decode(&b[..n]).is_err());
        }
    }
    // Sans étape, à terre sans but, hors du globe, sans vitesse, en double, trop longue.
    let refuse = |navires| assert!(ServerMessage::decode(&m(navires).encode()).is_err());
    refuse(vec![t(4, true, None, vec![])]);
    refuse(vec![t(4, false, None, etapes.clone())]);
    refuse(vec![t(4, true, None, vec![EtapeMer { lat: 9_000_001, lon: 0, vitesse: 1 }])]);
    refuse(vec![t(4, true, None, vec![EtapeMer { lat: 0, lon: -18_000_001, vitesse: 1 }])]);
    refuse(vec![t(4, true, None, vec![EtapeMer { lat: 0, lon: 0, vitesse: 0 }])]);
    refuse(vec![t(4, true, None, etapes.clone()), t(4, true, None, etapes.clone())]);
    refuse(vec![t(4, true, None, vec![etapes[0]; MAX_ETAPES + 1])]);

    // Il avance d'une étape à l'autre, chacune à sa vitesse, et s'arrête à la dernière.
    let (l1, l2) = (geodesie::distance(iroise, acores), geodesie::distance(acores, desirade));
    let en_mer = t(4, true, Some(BREST), etapes.clone());
    let e = en_mer.apres(0.0);
    assert!((e.distance - l1 - l2).abs() < 10.0 && (e.duree - l1 / 9.0 - l2 / 4.5).abs() < 10.0, "{e:?}");
    let e = en_mer.apres(l1 / 9.0 + 1000.0);
    assert_eq!(e.suivante, 2);
    assert!((geodesie::distance(acores, e.pos) - 4500.0).abs() < 10.0, "{e:?}");
    assert!((e.distance - (l2 - 4500.0)).abs() < 10.0);
    let e = en_mer.apres(1e9);
    assert_eq!((e.suivante, e.distance, e.duree), (3, 0.0, 0.0));
    assert!(geodesie::distance(e.pos, desirade) < 2.0);
    // Pas encore parti, ou stoppé : le temps ne le déplace pas.
    for x in [t(4, false, Some(BREST), etapes.clone()), t(4, true, None, etapes)] {
        assert!(geodesie::distance(x.apres(1e6).pos, iroise) < 2.0);
    }
}

#[test]
fn niveaux_de_liaison() {
    use beta1_common::protocol::NiveauLiaison;
    for (k, niveau) in NiveauLiaison::TOUS.into_iter().enumerate() {
        assert_eq!(niveau as usize, k, "du plus libre au plus engorgé");
        let m = ServerMessage::Liaison { niveau };
        assert_eq!(ServerMessage::decode(&m.encode()), Ok(m));
    }
    let mut b = ServerMessage::Liaison { niveau: NiveauLiaison::Libre }.encode();
    *b.last_mut().unwrap() = NiveauLiaison::TOUS.len() as u8;
    assert!(ServerMessage::decode(&b).is_err());
}
