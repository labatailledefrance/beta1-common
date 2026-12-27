//! Listes d'unités envoyées en différences (H-05).

use beta1_common::geo::{Pos, TileId};
use beta1_common::protocol::{
    Attelage, EcartUnite, Ecarts, EtatVehicule, PartiesUnite, SanteVue, ServerMessage, Tache, UniteVue,
};
use beta1_common::rng::hash3;

/// Brest, position exacte au 1/64 m.
const BREST: Pos = Pos { tile: TileId { ix: 146, iy: 6839 }, local: [12.5, -250.25] };

/// Un message d'unités seules.
fn unites_seules(unites: Ecarts<EcartUnite>) -> ServerMessage {
    ServerMessage::Unites {
        tick: 5,
        unites,
        aeronefs: Ecarts::default(),
        navires: Ecarts::default(),
        trains: Ecarts::default(),
        tirs: vec![],
        explosions: vec![],
        munitions: vec![],
        plateformes: vec![],
        batiments: None,
    }
}

/// Unité d'essai, dont chaque part dépend de `h`.
fn unite_au_hasard(numero: u32, h: u64) -> UniteVue {
    let o = |k: u32| (h >> k) as u8;
    let vehicule = EtatVehicule {
        carburant: o(8),
        passagers: o(16) % 12,
        perte: o(24),
        attelage: Attelage::Libre,
        sans_conducteur: h & 1 != 0,
    };
    let sante =
        SanteVue { fatigue: o(8), soif: o(16), provisions: [255, o(24), 255, 0, 255, 255], ..SanteVue::default() };
    UniteVue {
        numero,
        genre: 3,
        // Hors de la grille du 1/64 m, à cheval sur deux tiles.
        pos: BREST.offset([480.0 + f32::from(o(32)) / 7.0, f32::from(o(40)) / 3.0]),
        cap: o(48),
        drapeaux: o(50) & 7,
        tache: if h & 2 != 0 { Tache::Rejoindre } else { Tache::Tenir },
        but: (h & 2 != 0).then(|| BREST.offset([f32::from(o(12)) / 9.0, 0.0])),
        vehicule: (h & 4 != 0).then_some(vehicule),
        munitions: [Some(o(20)), (h & 8 != 0).then_some(o(28)), None, None],
        secondee: h & 16 != 0,
        tourelle: (h & 32 != 0).then_some(o(36)),
        sante: (h & 64 != 0).then_some(sante),
    }
}

/// H-05 : après n'importe quelle suite d'états, ce que le client a reconstruit est ce que le serveur croit de lui, et
/// ce qu'une liste entière lui aurait donné.
#[test]
fn unites_en_differences() {
    let (mut serveur, mut client): (Vec<UniteVue>, Vec<UniteVue>) = Default::default();
    let mut vues: Vec<UniteVue> = Vec::new();
    for etat in 0..400u64 {
        // Chaque unité reste, change d'une part, change en entier, part ou arrive.
        vues = (0..24u32)
            .filter_map(|numero| {
                let h = hash3(etat, u64::from(numero), 7);
                let avant = vues.iter().find(|v| v.numero == numero).copied();
                let neuve = unite_au_hasard(numero, hash3(h, 1, 2));
                let Some(a) = avant else { return h.is_multiple_of(5).then_some(neuve) };
                match h % 12 {
                    0 => None,
                    1 => Some(neuve),
                    2 => Some(UniteVue { pos: a.pos.offset([0.137, -0.21]), cap: neuve.cap, ..a }),
                    3 => Some(UniteVue { munitions: neuve.munitions, ..a }),
                    4 => Some(UniteVue { sante: neuve.sante, vehicule: neuve.vehicule, ..a }),
                    5 => Some(UniteVue { tache: neuve.tache, but: neuve.but, drapeaux: neuve.drapeaux, ..a }),
                    6 => Some(UniteVue { tourelle: neuve.tourelle, ..a }),
                    7 => Some(UniteVue { pos: a.pos.offset([900.0, 0.0]), ..a }),
                    // Moins que le pas de la grille : rien ne part, mais rien ne dérive.
                    8 => Some(UniteVue { pos: a.pos.offset([0.003, 0.002]), ..a }),
                    _ => Some(a),
                }
            })
            .collect();
        let m = unites_seules(Ecarts::suivre(&mut serveur, &vues));
        let b = m.encode();
        assert_eq!(ServerMessage::decode(&b), Ok(m.clone()), "état {etat}");
        let Ok(ServerMessage::Unites { unites, .. }) = ServerMessage::decode(&b) else { panic!("illisible") };
        unites.recevoir(&mut client);
        assert_eq!(client, serveur, "état {etat}");
        let mut entiere = Vec::new();
        Ecarts::<EcartUnite>::entiers(&vues).recevoir(&mut entiere);
        assert_eq!(client, entiere, "état {etat}");
        assert!(client.iter().zip(&vues).all(|(c, v)| c.pos.distance(v.pos) < 0.02));
        // Rien n'a changé : rien ne part.
        assert_eq!(Ecarts::<EcartUnite>::suivre(&mut serveur, &vues), Ecarts::default());
    }
}

/// Ce que coûte une unité : rien immobile, cinq octets en marche.
#[test]
fn une_unite_immobile_ne_coute_rien() {
    let vide = unites_seules(Ecarts::default()).encode().len();
    let mut connues = Vec::new();
    let mut vues: Vec<UniteVue> = (0..100).map(|n| unite_au_hasard(n, 0)).collect();
    let mut cout = |vues: &[UniteVue]| unites_seules(Ecarts::suivre(&mut connues, vues)).encode().len() - vide;
    assert!(cout(&vues) > 2_000);
    assert_eq!(cout(&vues), 0);
    for u in &mut vues {
        u.pos = u.pos.offset([0.1, -0.1]);
        u.cap = 9;
    }
    assert_eq!(cout(&vues), 500);
    // Elles sortent de la vue.
    assert_eq!(cout(&[]), 100);
}

/// Une partie inconnue, un pas nul, aucune partie, un numéro de trop : refusés.
#[test]
fn differences_strictes() {
    let p = |p: PartiesUnite| unites_seules(Ecarts { partis: vec![], changes: vec![EcartUnite::Parties(p)] });
    let cap = PartiesUnite { numero: 3, cap: Some(7), ..PartiesUnite::default() };
    let b = p(cap).encode();
    assert_eq!(ServerMessage::decode(&b), Ok(p(cap)));
    // Les parties présentes, après le tick, l'absence de départ, le nombre et le numéro.
    let k = 1 + 8 + 1 + 1 + 1;
    assert_eq!(b[k], 2);
    for parties in [0, 0x82, 0xFF] {
        let mut x = b.clone();
        x[k] = parties;
        assert!(ServerMessage::decode(&x).is_err(), "{parties:#x}");
    }
    assert!(ServerMessage::decode(&p(PartiesUnite { pas: Some([0, 0]), ..cap }).encode()).is_err());
    assert!(
        ServerMessage::decode(&p(PartiesUnite { conduite: Some((8, Tache::Tenir, None)), ..cap }).encode()).is_err()
    );
    // Un changement d'une unité inconnue est ignoré.
    let mut connues = Vec::new();
    Ecarts { partis: vec![9], changes: vec![EcartUnite::Parties(cap)] }.recevoir(&mut connues);
    assert!(connues.is_empty());
}
