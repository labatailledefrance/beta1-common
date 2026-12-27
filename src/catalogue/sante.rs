//! Règles de santé, de moral et d'usure (A-16 à A-18) : un seul objet `sante`.

#[allow(unused_imports)]
use super::*;

/// Déclare [`ReglesSante`] : ressources, puis réels positifs, dans l'ordre de l'encodage.
macro_rules! regles_sante {
    (
        ressources { $( #[doc = $rdoc:literal] $r:ident, )* }
        reels { $( #[doc = $doc:literal] $champ:ident, )* }
    ) => {
        /// Règles de santé, de moral et d'usure des personnes (A-16 à A-18, SYSTEMES, soldats ;
        /// corps et maladies) : un seul objet `sante` dans le catalogue. Jauges dans [0, 1] ;
        /// taux par heure de jeu, durées en secondes, distances en mètres, quantités dans
        /// l'unité de compte de la ressource.
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct ReglesSante {
            $( #[doc = $rdoc] pub $r: IdRessource, )*
            $( #[doc = $doc] pub $champ: f32, )*
        }

        impl ReglesSante {
            /// Règles où toutes les ressources sont `r` et tous les réels `v` : pour les tests.
            pub fn uniformes(r: IdRessource, v: f32) -> ReglesSante {
                ReglesSante { $( $r: r, )* $( $champ: v, )* }
            }

            pub(super) fn ecrire(&self, w: &mut Writer) {
                $( w.u16(self.$r.0); )*
                $( w.f32(self.$champ); )*
            }

            pub(super) fn lire(r: &mut Reader<'_>, c: &Contenu) -> Result<ReglesSante> {
                let x = ReglesSante {
                    $( $r: ressource(r, c)?, )*
                    $( $champ: fini(r)?, )*
                };
                if [$( x.$champ, )*].iter().any(|v| *v < 0.0) {
                    return Err(Invalid);
                }
                Ok(x)
            }
        }
    };
}

regles_sante! {
    ressources {
        /// Ration consommée quand la faim passe le seuil (une à la fois).
        ration,
        /// Eau bue quand la soif passe le seuil.
        eau,
        /// Eau non potable, bue quand l'autre manque : elle rend malade.
        eau_douteuse,
        /// Médicaments : malades, chirurgie.
        medicaments,
        /// Matériel médical : chirurgie, blessures légères.
        materiel,
        /// Vêtements chauds : protègent du froid (un par personne).
        vetements,
        /// Couvertures : protègent du froid (une par personne).
        couvertures,
        /// Bois : chauffe un abri quand il fait froid.
        bois,
        /// Corps : ce que ramasse la décontamination.
        corps,
        /// Sang et produits sanguins : chirurgie.
        sang,
        /// Batteries et piles : optiques de nuit (A-11), drones d'un télépilote.
        piles,
        /// Sacs mortuaires : un par corps ramassé (A-16).
        sacs,
    }
    reels {
        /// Faim gagnée par heure.
        faim_par_heure,
        /// Soif gagnée par heure.
        soif_par_heure,
        /// Faim à laquelle une personne logée demande un repas chaud ; sous `seuil_vivres`, il passe avant la ration.
        faim_cuisine,
        /// Au-delà, la personne demande une ration ou de l'eau ; une prise remet la jauge à zéro.
        seuil_vivres,
        /// Eau bue par prise (L).
        eau_par_prise,
        /// Piles usées par heure de nuit par une optique.
        piles_par_heure,
        /// Piles usées par heure de vol par les drones d'un télépilote, de jour comme de nuit.
        piles_drone_par_heure,
        /// Piles rechargées par heure, à l'arrêt là où il y a du courant.
        recharge_par_heure,
        /// Fatigue gagnée par heure de marche.
        fatigue_marche_par_heure,
        /// Fatigue gagnée par heure de course (au-delà de la vitesse de marche).
        fatigue_course_par_heure,
        /// Fatigue gagnée par heure de travail (chantier, corps).
        fatigue_travail_par_heure,
        /// Fatigue gagnée par heure de combat.
        fatigue_combat_par_heure,
        /// Fatigue perdue par heure de repos (à l'arrêt, hors combat).
        repos_par_heure,
        /// Moral regagné par heure hors combat, besoins satisfaits.
        moral_repos_par_heure,
        /// Moral que rend un repas chaud.
        moral_repas_chaud,
        /// Moral regagné en plus par heure, chef de groupe vivant à portée.
        moral_chef_par_heure,
        /// Moral perdu par heure de combat.
        moral_combat_par_heure,
        /// Moral perdu par heure quand la faim, la soif ou la fatigue passe `seuil_besoins`.
        moral_besoins_par_heure,
        /// Seuil des besoins pressants (faim, soif, fatigue).
        seuil_besoins,
        /// Moral perdu à la mort d'un ami à portée (`rayon_pertes`).
        moral_perte_ami,
        /// Moral perdu par le groupe à la mort de son chef.
        moral_perte_chef,
        /// Moral perdu à la mort d'un civil à portée (`rayon_pertes`) ; pas plus, d'un coup, que pour un ami.
        moral_perte_civil,
        /// Moral perdu par heure de manipulation des corps (personne ne s'y habitue).
        moral_corps_par_heure,
        /// Part de cette perte, et de l'usure, qui reste à qui met les corps en sac (A-16), dans [0, 1].
        moral_en_sac,
        /// Portée où la mort d'un ami se ressent (m).
        rayon_pertes,
        /// Sous ce moral, la personne se débande.
        seuil_debandade,
        /// Moral à retrouver pour cesser la débandade.
        sortie_debandade,
        /// Distance de fuite d'une débandade, à l'opposé de la menace (m).
        distance_fuite,
        /// Portée du chef de groupe : moral et précision (m).
        rayon_chef,
        /// Précision en plus, chef de groupe vivant à portée (fraction).
        precision_chef,
        /// Usure gagnée par heure de combat.
        usure_combat_par_heure,
        /// Usure gagnée à la mort d'un ami à portée.
        usure_perte_ami,
        /// Usure gagnée par le groupe à la mort de son chef.
        usure_perte_chef,
        /// Usure gagnée par heure de manipulation des corps.
        usure_corps_par_heure,
        /// Usure perdue par heure de repos en tile sûre.
        usure_repos_par_heure,
        /// Usure de l'alerte « relève ».
        seuil_releve,
        /// Au-delà, la personne devient blessé psychique.
        seuil_psychique,
        /// Le blessé psychique revient avec cette usure de moins que le seuil.
        marge_retour,
        /// Inaptitude d'un blessé psychique, en tile sûre (s).
        duree_psychique,
        /// Chance d'accident par heure de travail sur un chantier.
        accident_chantier_par_heure,
        /// Chance d'accident par heure à bord d'un véhicule terrestre en marche.
        accident_vehicule_par_heure,
        /// Le risque d'accident est multiplié par (1 + ce facteur × fatigue).
        facteur_fatigue,
        /// Chance d'une blessure par un éclat d'obus ami, au point d'impact (décroît jusqu'au rayon).
        eclats,
        /// Part des blessures qui sont graves.
        part_grave,
        /// Délai où un blessé grave doit être opéré, sinon il meurt (s).
        delai_chirurgie,
        /// Durée d'une opération (s).
        duree_chirurgie,
        /// Inaptitude d'un blessé grave opéré (s).
        duree_convalescence,
        /// Part des blessés graves opérés qui sont amputés.
        part_amputation,
        /// Guérison d'une blessure légère soignée (s).
        duree_legere,
        /// Médicaments d'une opération.
        medicaments_chirurgie,
        /// Matériel médical d'une opération.
        materiel_chirurgie,
        /// Sang d'une opération.
        sang_chirurgie,
        /// Eau d'une opération, que l'hôpital n'ait pas au robinet (L).
        eau_chirurgie,
        /// Matériel médical d'une blessure légère.
        materiel_legere,
        /// Facteur de vitesse d'un blessé grave (porté par ses camarades).
        vitesse_grave,
        /// Facteur de précision et de vitesse d'un blessé léger ou d'un malade.
        malus,
        /// Lits d'un hôpital fixe (lieu « hopitaux »).
        lits_hopital,
        /// Rayon où un hôpital fixe prend les blessés (m).
        rayon_hopital,
        /// Lits que tient un soignant présent dans un hôpital fixe.
        lits_par_soignant,
        /// Un lieu est repris s'il n'a aucun zombie à moins de cette distance (m).
        rayon_tenu,
        /// Expérience gagnée par zombie abattu.
        xp_abattu,
        /// Expérience gagnée par heure de combat.
        xp_combat_par_heure,
        /// Expérience gagnée par heure de travail (ouvriers, sapeurs).
        xp_travail_par_heure,
        /// Précision en plus à expérience 1 (fraction).
        precision_xp,
        /// Usure gagnée en moins à expérience 1 (fraction).
        resistance_xp,
        /// Rendement en plus au travail à expérience 1 (fraction).
        rendement_xp,
        /// Risque sanitaire partout, sans source.
        risque_fond,
        /// Risque sanitaire par corps dans la case de 100 m.
        risque_corps,
        /// Risque sanitaire par colon logé dans la case de 100 m, là où il n'y a pas d'eau courante : ses eaux usées.
        risque_eaux_usees,
        /// Part du risque d'une case qui déborde sur chacune de ses voisines.
        flou,
        /// Chance de tomber malade par heure, à risque 1, sans froid, ni faim ni fatigue.
        maladie_par_heure,
        /// Chance de tomber malade en étanchant sa soif d'eau non potable.
        maladie_eau,
        /// Température ressentie (°C) sous laquelle on a froid.
        temperature_froid,
        /// Écart de température (°C) qui double la chance de tomber malade.
        echelle_froid,
        /// Part du froid qu'enlèvent les vêtements chauds.
        protection_vetements,
        /// Part du froid qu'enlèvent les couvertures.
        protection_couvertures,
        /// Part du froid et de la chaleur qu'enlève un abri (bâtiment, tente, abri modulaire).
        protection_abri,
        /// Part du froid qu'enlève un abri chauffé, au lieu de `protection_abri`.
        protection_chauffage,
        /// Bois brûlé par heure et par personne pour chauffer un abri.
        bois_par_heure,
        /// Chance par heure de froid qu'ils soient usés et à remplacer : vêtements chauds.
        usure_vetements_par_heure,
        /// Chance par heure de froid qu'elle soit usée et à remplacer : couverture.
        usure_couvertures_par_heure,
        /// Température ressentie (°C) au-dessus de laquelle on a chaud.
        temperature_chaude,
        /// Écart de température (°C) qui vaut une chaleur de 1.
        echelle_chaleur,
        /// Soif gagnée en plus à une chaleur de 1 (fraction).
        soif_chaleur,
        /// Fatigue gagnée en plus à une chaleur de 1 (fraction).
        fatigue_chaleur,
        /// Médicaments pour soigner un malade.
        medicaments_maladie,
        /// Guérison d'un malade soigné (s).
        duree_guerison,
        /// Chance de mourir par heure d'un malade sans médicaments.
        mortalite_par_heure,
        /// Risque sanitaire en plus en manipulant les corps sans sac (hors équipes sanitaires).
        risque_decontamination,
        /// Corps ramassés par minute et par personne qui décontamine.
        debit_decontamination,
        /// Portée des soins d'un infirmier (m).
        rayon_soins,
        /// Vitesse du délai avant la mort d'un blessé grave stabilisé par un infirmier, dans [0, 1].
        stabilisation,
        /// Matériel médical par heure pour stabiliser un blessé grave.
        materiel_stabilisation_par_heure,
        /// Explosion (G-05) : fluence (cal/cm²) qui tue un humain exposé (brûlures).
        brulure_mortelle,
        /// Fluence (cal/cm²) qui blesse un humain exposé (brûlures), sous la mortelle.
        brulure_blessure,
        /// Surpression de crête (psi) qui tue un humain (souffle).
        souffle_mortel,
        /// Surpression de crête (psi) qui blesse gravement un humain, sous la mortelle.
        souffle_blessure,
        /// Surpression de crête (psi) qui blesse légèrement un humain, sous la grave ; distance de sécurité.
        souffle_leger,
        /// Fluence (cal/cm²) qui enflamme un zombie exposé.
        brulure_zombie,
        /// Marée (A-11) : une unité sans ordre quitte l'estran ce temps avant que la mer n'y vienne (s).
        avance_maree,
        /// Profondeur d'eau où un humain à pied perd pied (m).
        profondeur_noyade,
        /// Temps qu'il y tient avant de se noyer (s).
        delai_noyade,
        /// Feu (A-06, A-18) : une unité sans ordre s'écarte d'un feu plus proche que cela (m).
        distance_feu,
        /// Chance par seconde qu'une personne prise dans une case en feu y soit brûlée, dans [0, 1].
        risque_brulure,
        /// Visibilité (m) sous laquelle une fumée d'incendie intoxique qui la respire.
        fumee_dense,
        /// Chance par minute d'y être intoxiqué, à pied, dans [0, 1].
        risque_fumee,
        /// Effondrement d'un bâtiment (B-02) : distance des murs où une personne dehors peut être blessée (m).
        rayon_effondrement,
        /// Chance d'y être blessé au pied des murs, dans [0, 1] ; nulle à `rayon_effondrement`.
        risque_effondrement,
    }
}
