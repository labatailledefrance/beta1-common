//! Format des tiles : allers-retours, entrées tronquées ou falsifiées refusées.

use beta1_common::codec::Writer;
use beta1_common::tile::codes::{
    EMPTY, JUNCTION_ROUNDABOUT, JUNCTION_SIGNALS, MARK_CROSSING, MARK_GIVE_WAY, ZONE_SOLID, ZONE_WARNING,
};
use beta1_common::tile::relief::{self, NONE, Nodes};
use beta1_common::tile::sections::{self, BITMAP_LEN, CELLS, Cycle, Deck, Geometry, LineZone, RoadEnd};
use beta1_common::tile::{self, Header, Section, SectionId};

/// Compression de test : un bloc zstd « brut » (non compressé), écrit à la
/// main pour ne pas dépendre de la bibliothèque zstd.
fn zstd_brut(d: &[u8]) -> Vec<u8> {
    let mut o = vec![0x28, 0xB5, 0x2F, 0xFD];
    // Descripteur : taille du contenu sur 4 octets, fenêtre unique.
    o.push(0b1010_0000);
    o.extend_from_slice(&(d.len() as u32).to_le_bytes());
    let mut morceaux = d.chunks(128 * 1024).peekable();
    if morceaux.peek().is_none() {
        o.extend_from_slice(&[1, 0, 0]);
    }
    while let Some(c) = morceaux.next() {
        let dernier = morceaux.peek().is_none() as u32;
        let h = dernier | (c.len() as u32) << 3;
        o.extend_from_slice(&h.to_le_bytes()[..3]);
        o.extend_from_slice(c);
    }
    o
}

fn section(id: SectionId, brut: &[u8]) -> Section {
    Section { id, raw_len: brut.len(), data: zstd_brut(brut) }
}

fn relief_test() -> Nodes {
    let mut g = Nodes::new(1);
    for j in 0..g.side {
        for i in 0..g.side {
            // Pente, colline et une zone de mer.
            let d = ((i as f64 - 400.0).powi(2) + (j as f64 - 600.0).powi(2)).sqrt();
            g.cm[j * g.side + i] =
                if i + j < 150 { NONE } else { (5000.0 + 3.0 * i as f64 + 2000.0 * (-d / 120.0).exp()) as i32 };
        }
    }
    g
}

#[test]
fn relief_aller_retour() {
    let g = relief_test();
    let (base, fin) = relief::encode_two(&g, 10);
    let b = relief::decode(&base, 2).unwrap();
    let f = relief::decode_two(&base, &fin).unwrap();
    for j in 0..g.side {
        for i in 0..g.side {
            let (v, w) = (g.get(i, j), f.get(i, j));
            assert_eq!(v == NONE, w == NONE, "({i}, {j})");
            if v != NONE {
                assert!((v - w).abs() <= 5, "({i}, {j}) : {v} contre {w}");
            }
            if i % 2 == 0 && j % 2 == 0 {
                assert_eq!(w, b.get(i / 2, j / 2));
            }
        }
    }
    // Tronqué, ou avec un octet en trop : refusé.
    assert!(relief::decode(&base[..base.len() - 1], 2).is_err());
    let mut plus = base.clone();
    plus.push(0);
    assert!(relief::decode(&plus, 2).is_err());
    assert!(relief::decode_two(&base, &fin[..fin.len() - 1]).is_err());
}

#[test]
fn relief_vide() {
    let g = Nodes::new(2);
    let b = relief::encode(&g, 10);
    assert_eq!(relief::decode(&b, 2).unwrap(), g);
}

#[test]
fn tile_aller_retour_et_falsification() {
    let mut w = Writer::default();
    w.varint(1); // un bâtiment
    w.varint(300_445_226);
    w.bytes(&[0, 0, 255, 1 | 2 | 64]); // nature, usages, léger + hauteur + porte
    w.varint(95); // hauteur 9,5 m
    w.varint(0); // porte : anneau 0
    w.varint(2); // segment 2
    w.varint(1); // un polygone
    w.varint(1); // un anneau
    w.varint(3);
    for (x, y) in [(-16, -16), (32, 0), (-16, 48)] {
        w.svarint(x);
        w.svarint(y);
    }
    let bati = w.buf;
    let occ = vec![3u8; CELLS];
    let h =
        Header { zone: 0, ix: 146, iy: 6838, flags: 1 | 4 | 2 << 4, built_share: 1234, inhabitants: 42, buildings: 1 };
    let t = tile::encode(&h, &[section(SectionId::Buildings, &bati), section(SectionId::Occupation, &occ)]);

    // En-tête seul : ses premiers octets suffisent.
    assert_eq!(tile::decode_header(&t[..tile::HEADER]).unwrap(), h);
    assert!(tile::decode_header(&t[..tile::HEADER - 1]).is_err());
    let l = tile::decode(&t, true).unwrap();
    assert_eq!(l.header, h);
    assert_eq!(l.header.tile().map(|t| (t.ix, t.iy)), Some((146, 6838)));
    assert_eq!(l.header.relief_source(), tile::ReliefSource::RgeAlti1m);
    let b = sections::buildings(&l.section(SectionId::Buildings).unwrap().unwrap()).unwrap();
    assert_eq!(b.len(), 1);
    assert_eq!(
        (b[0].id, b[0].light, b[0].height_dm, b[0].door, b[0].usage2),
        (300_445_226, true, Some(95), Some((0, 2)), 255)
    );
    assert_eq!(b[0].polygons, vec![vec![vec![[-1.0, -1.0], [1.0, -1.0], [0.0, 2.0]]]]);
    assert_eq!(sections::occupation(&l.section(SectionId::Occupation).unwrap().unwrap()).unwrap().len(), CELLS);
    assert!(l.section(SectionId::Relief).unwrap().is_none());

    // Un octet changé : empreinte fausse.
    let mut f = t.clone();
    f[30] ^= 1;
    assert!(tile::decode(&f, true).is_err());
    // Tronquée : refusée même sans vérifier l'empreinte.
    assert!(tile::decode(&t[..t.len() - 40], false).is_err());
    // Taille annoncée fausse : la section ne se décompresse pas.
    let mut s = section(SectionId::Buildings, &bati);
    s.raw_len += 1;
    let t2 = tile::encode(&h, &[s]);
    assert!(tile::decode(&t2, true).unwrap().section(SectionId::Buildings).is_err());
}

#[test]
fn bombe_zstd_refusee() {
    // Annonce 1 octet, en contient 1 Mo.
    let gros = vec![0u8; 1 << 20];
    let s = Section { id: SectionId::Occupation, raw_len: 1, data: zstd_brut(&gros) };
    let t = tile::encode(&Header::default(), &[s]);
    assert!(tile::decode(&t, true).unwrap().section(SectionId::Occupation).is_err());
    // Taille annoncée au-delà de la borne : refusée dès l'en-tête.
    let s = Section { id: SectionId::Occupation, raw_len: tile::MAX_SECTION + 1, data: vec![] };
    assert!(tile::decode(&tile::encode(&Header::default(), &[s]), true).is_err());
}

#[test]
fn paquet() {
    let a = tile::encode(&Header { ix: 144, iy: 6836, ..Header::default() }, &[]);
    let b = tile::encode(&Header { ix: 145, iy: 6836, ..Header::default() }, &[]);
    let p = tile::encode_pack(&[(144, 6836, &a), (145, 6836, &b)]);
    let idx = tile::decode_pack_index(&p).unwrap();
    assert_eq!(idx.len(), 2);
    let e = idx[1];
    let t = &p[e.offset as usize..e.offset as usize + e.len as usize];
    assert_eq!(tile::decode(t, true).unwrap().header.ix, 145);
    assert_eq!(tile::pack_of(144, 6836), (9, 427));
    assert!(tile::decode_pack_index(&p[..20]).is_err());
}

#[test]
fn sections_diverses() {
    // Réseau : une route au sol, une voie ferrée en viaduc.
    let mut w = Writer::default();
    w.varint(1);
    w.svarint(77);
    w.varint(0);
    w.bytes(&[2, 3, 0]);
    w.varint(60);
    w.bytes(&[2, 0, 0x40, 80]);
    w.varint(0);
    w.varint(0);
    w.varint(0);
    // Départementale D789, piste cyclable à droite dans les deux sens, sans voie de bus.
    w.u8(2);
    w.string("D789");
    w.bytes(&[EMPTY, EMPTY, 1, 0, EMPTY]);
    // Morceau à 120 m du début d'un tronçon de 300 m ; cédez-le-passage et passage piéton à
    // 6 m de la fin ; ligne continue de 150 à 200 m, annonce de 200 à 240 m.
    w.varint(1200);
    w.varint(3000);
    w.varint(0);
    w.u8(0);
    w.varint(60);
    w.u8(MARK_GIVE_WAY | MARK_CROSSING);
    w.varint(2);
    for (ecart, longueur, genre) in [(1500, 500, ZONE_SOLID), (0, 400, ZONE_WARNING)] {
        w.varint(ecart);
        w.varint(longueur);
        w.u8(genre);
    }
    let zones_route = w.buf.len();
    w.varint(2);
    for v in [0, 0, 160, 0] {
        w.svarint(v);
    }
    w.varint(1);
    w.svarint(9);
    w.varint(1);
    w.bytes(&[0, 1, 1, 2]);
    w.varint(40);
    w.varint(1);
    for v in [16, 16, 55] {
        w.svarint(v);
    }
    let n = sections::network(&w.buf).unwrap();
    let r = &n.roads[0];
    assert_eq!((r.id, r.fictive, r.points[1]), (77, true, [10.0, 0.0, 0.0]));
    assert_eq!((r.class, r.number.as_str(), r.cycle[1], r.bus), (2, "D789", Cycle { kind: 1, direction: 0 }, EMPTY));
    assert_eq!((r.offset_dm, r.length_dm, r.ends[0], r.ends[1].marks), (1200, 3000, RoadEnd::default(), 5));
    assert_eq!(
        r.zones,
        [
            LineZone { from_dm: 1500, to_dm: 2000, kind: ZONE_SOLID },
            LineZone { from_dm: 2000, to_dm: 2400, kind: ZONE_WARNING }
        ]
    );
    assert_eq!((n.railways[0].level, n.railways[0].offset_dm, n.railways[0].points[0]), (1, 40, [1.0, 1.0, 5.5]));
    // Une zone qui dépasse le tronçon, ou d'un genre inconnu, est refusée.
    let mut faux = w.buf.clone();
    faux[zones_route - 2] = 0x7F;
    assert!(sections::network(&faux).is_err());
    let mut faux = w.buf.clone();
    faux[zones_route - 1] = 3;
    assert!(sections::network(&faux).is_err());

    // Ponts : un tablier tiré d'un tronçon porté, deux cases d'eau dessous.
    let mut w = Writer::default();
    w.varint(1);
    w.varint(5);
    w.varint(1200);
    w.varint(90);
    w.bytes(&[2, 2]);
    w.varint(0);
    w.u8(1);
    w.varint(1);
    w.varint(0);
    w.string("Pont de l'Iroise");
    w.varint(1);
    w.varint(77);
    w.u8(0);
    w.varint(1);
    w.varint(77);
    w.u8(1);
    w.varint(90);
    w.varint(2);
    for v in [-9600, 0, 520, 19200, 0, 0] {
        w.svarint(v);
    }
    w.varint(2);
    w.varint(1000);
    w.varint(500);
    let p = sections::bridges(&w.buf).unwrap();
    assert_eq!((p[0].carried.as_slice(), p[0].geometry.clone()), (&[77][..], Geometry::Empty));
    assert_eq!(
        p[0].decks,
        [Deck { road: 77, nature: 1, width_dm: 90, points: vec![[-600.0, 0.0, 52.0], [600.0, 0.0, 52.0]] }]
    );
    assert_eq!(p[0].water, [1000, 1500]);
    assert!(sections::bridges(&w.buf[..w.buf.len() - 1]).is_err());

    // Carrefours : un giratoire au sol, un carrefour à feux ; contours hors de la tile permis.
    let mut w = Writer::default();
    w.varint(2);
    for (ecart, drapeaux) in [(41, JUNCTION_ROUNDABOUT), (3, JUNCTION_SIGNALS)] {
        w.varint(ecart);
        w.u8(drapeaux);
        w.u8(0);
        w.varint(3);
        for v in [8000, 0, 160, 0, -80, 160] {
            w.svarint(v);
        }
    }
    let c = sections::junctions(&w.buf).unwrap();
    assert_eq!((c[0].id, c[1].id, c[1].flags), (41, 44, JUNCTION_SIGNALS));
    assert_eq!(c[0].outline, [[500.0, 0.0], [510.0, 0.0], [505.0, 10.0]]);
    let mut faux = w.buf.clone();
    faux[2] = 4;
    assert!(sections::junctions(&faux).is_err(), "drapeau inconnu");

    // Communes : un fragment, cases hors commune.
    let mut w = Writer::default();
    w.varint(1);
    w.varint(29019);
    w.varint(240_000);
    w.varint(1200);
    w.bytes(&vec![0u8; BITMAP_LEN]);
    let c = sections::communes(&w.buf).unwrap();
    assert_eq!(c.fragments[0].code, 29019);
    assert_eq!(c.outside.as_ref().map(|b| b.count()), Some(0));
    assert_eq!(c.code_en([0.0, 0.0]), Some(29019));
    assert_eq!(c.code_en([-499.0, 499.9]), Some(29019), "bords de la tile");
    assert!(sections::communes(&w.buf[..w.buf.len() - 1]).is_err());

    // Communes : deux fragments, carte à 2 m (ouest : 29019, est : 29075, bande de mer).
    let mut w = Writer::default();
    w.varint(2);
    for (code, cases, habitants) in [(29019, 125_000, 900), (29075, 120_000, 300)] {
        w.varint(code);
        w.varint(cases);
        w.varint(habitants);
    }
    let carte: Vec<u8> = (0..CELLS)
        .map(|k| {
            if k % 500 < 250 {
                0
            } else if k % 500 < 490 {
                1
            } else {
                255
            }
        })
        .collect();
    w.bytes(&carte);
    let c = sections::communes(&w.buf).unwrap();
    assert_eq!(c.code_en([-100.0, 0.0]), Some(29019));
    assert_eq!(c.code_en([100.0, 0.0]), Some(29075));
    assert_eq!(c.code_en([495.0, 0.0]), None, "mer");
    // Case de 10 m : la commune de son centre.
    assert_eq!(c.code_10m([1.0, 0.0]), Some(29075));
    assert_eq!(c.code_10m([-1.0, 0.0]), Some(29019));
    assert_eq!(c.code_10m([478.0, 3.0]), Some(29075));
    assert_eq!(c.code_10m([481.0, 0.0]), None, "case de 10 m en mer");
    assert_eq!(c.code_10m([-600.0, 0.0]), Some(29019), "bornée à la tile");

    // Lieux.
    let mut w = Writer::default();
    w.varint(1);
    w.u8(0);
    w.varint(12);
    w.string("Mairie de Brest");
    w.string("");
    w.u8(1);
    w.svarint(-32);
    w.svarint(8);
    let p = sections::places(&w.buf).unwrap();
    assert_eq!((p[0].name.as_str(), &p[0].geometry), ("Mairie de Brest", &Geometry::Point([-2.0, 0.5])));

    // Zone : passages hors de la grille refusés.
    let mut w = Writer::default();
    w.u8(0);
    w.varint(1);
    w.varint(CELLS as u64);
    assert!(sections::zone(&w.buf).is_err());

    assert_eq!(tile::codes::commune_insee(tile::codes::commune_code("2B033")), "2B033");
    assert_eq!(tile::codes::commune_insee(tile::codes::commune_code("01004")), "01004");
    // Saint-Denis de La Réunion ; ni Lille, ni Ajaccio, ni Bastia.
    let outre_mer = |insee: &str| tile::codes::outre_mer(tile::codes::commune_code(insee));
    assert_eq!(["97411", "59350", "2A004", "2B033"].map(outre_mer), [true, false, false, false]);
}
