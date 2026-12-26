//! Combattre le feu (A-06) : ce que mouille un jet ou un largage d'eau, l'écopage d'un avion, et les
//! règles communes du feu (eau d'un bâtiment, tempête de feu, pente, fumée) ; leur encodage dans le catalogue.

use super::fini;
use crate::codec::{Invalid, Reader, Result, Writer};

/// Rayon mouillé au plus par un coup de lance ou un largage (m).
pub const RAYON_MOUILLE_MAX: f32 = 50.0;

/// Eau ou retardant au point d'impact (A-06) : les cases en feu s'éteignent, les autres ne prennent
/// plus feu tant qu'elles sont mouillées.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extinction {
    /// Rayon mouillé (m), dans ]0, [`RAYON_MOUILLE_MAX`]].
    pub rayon: f32,
    /// Durée pendant laquelle ce qui est mouillé ne prend plus feu (s).
    pub duree: f32,
    /// Retardant : il laisse une trace rouge.
    pub retardant: bool,
}

/// Une « bombe » d'eau ou de retardant (A-06) : au lieu d'exploser, elle mouille son point d'impact.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LargageEau {
    /// Ce qu'elle mouille.
    pub extinction: Extinction,
    /// Eau ou retardant qu'elle prend au dépôt et verse (L).
    pub litres: f32,
    /// Hauteur à laquelle l'avion la largue (m) : il descend sur l'axe.
    pub hauteur: f32,
}

/// Écopage (A-06) : un avion bombardier d'eau refait son plein en rasant un plan d'eau.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ecopage {
    /// Longueur d'eau libre, en ligne droite, qu'il lui faut (m).
    pub longueur: f32,
    /// Distance au plus entre son axe de largage et le plan d'eau (m).
    pub rayon: f32,
}

/// Règles communes du feu (A-06) : l'eau d'un bâtiment, la **tempête de feu** ([`crate::tempete`]), la pente, la
/// **fumée** ([`crate::fumee`]), les **objets** qui brûlent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReglesFeu {
    /// Eau qui éteint un bâtiment en feu (L par m² d'emprise).
    pub eau_batiment: f32,
    /// Part d'une maille en feu au-delà de laquelle elle compte pour une tempête, dans ]0, 1].
    pub densite: f32,
    /// Surface d'un seul tenant, à cette densité, à partir de laquelle la tempête se lève (m²).
    pub surface: f32,
    /// Air aspiré par une surface entièrement en feu (1/s) : au bord d'un incendie rond et uniforme de
    /// rayon R, un vent de `aspiration` × R / 2.
    pub aspiration: f32,
    /// Vent au plus que crée une tempête (m/s).
    pub vent_max: f32,
    /// Effet de la pente : en montée, la vitesse du feu est multipliée par exp(`pente` × pente) ; en
    /// descente, elle baisse, jamais de plus de moitié.
    pub pente: f32,
    /// Fumée au sol ([`crate::fumee`]) : surface d'extinction (m²) que donne chaque seconde un mètre
    /// carré en feu.
    pub fumee: f32,
    /// Chance, chaque seconde où des flammes le touchent, qu'un objet qui brûle prenne feu : une construction
    /// ([`super::Solidite::feu`]) ou un dépôt ([`super::TypeRessource::feu`]) ; dans [0, 1].
    pub prise: f32,
    /// Temps que des flammes mettent à détruire un véhicule intact qui s'y trouve (min) ; 0 : elles ne lui font rien.
    pub vehicule: f32,
}

impl Extinction {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.f32(self.rayon);
        w.f32(self.duree);
        w.u8(u8::from(self.retardant));
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<Extinction> {
        let x = Extinction { rayon: fini(r)?, duree: fini(r)?, retardant: booleen(r)? };
        let valide = x.rayon > 0.0 && x.rayon <= RAYON_MOUILLE_MAX && x.duree >= 0.0;
        if valide { Ok(x) } else { Err(Invalid) }
    }
}

impl LargageEau {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        self.extinction.ecrire(w);
        w.f32(self.litres);
        w.f32(self.hauteur);
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<LargageEau> {
        let x = LargageEau { extinction: Extinction::lire(r)?, litres: fini(r)?, hauteur: fini(r)? };
        if x.litres > 0.0 && x.hauteur > 0.0 { Ok(x) } else { Err(Invalid) }
    }
}

impl Ecopage {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        w.f32(self.longueur);
        w.f32(self.rayon);
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<Ecopage> {
        let x = Ecopage { longueur: fini(r)?, rayon: fini(r)? };
        if x.longueur > 0.0 && x.rayon > 0.0 { Ok(x) } else { Err(Invalid) }
    }
}

impl ReglesFeu {
    pub(super) fn ecrire(&self, w: &mut Writer) {
        let vents = [self.densite, self.surface, self.aspiration, self.vent_max, self.pente];
        for v in [self.eau_batiment].into_iter().chain(vents).chain([self.fumee, self.prise, self.vehicule]) {
            w.f32(v);
        }
    }

    pub(super) fn lire(r: &mut Reader<'_>) -> Result<ReglesFeu> {
        let x = ReglesFeu {
            eau_batiment: fini(r)?,
            densite: fini(r)?,
            surface: fini(r)?,
            aspiration: fini(r)?,
            vent_max: fini(r)?,
            pente: fini(r)?,
            fumee: fini(r)?,
            prise: fini(r)?,
            vehicule: fini(r)?,
        };
        let valide = x.eau_batiment > 0.0
            && x.densite > 0.0
            && x.densite <= 1.0
            && x.surface > 0.0
            && x.aspiration >= 0.0
            && x.vent_max >= 0.0
            && x.pente >= 0.0
            && x.fumee >= 0.0
            && (0.0..=1.0).contains(&x.prise)
            && x.vehicule >= 0.0;
        if valide { Ok(x) } else { Err(Invalid) }
    }
}

pub(super) fn booleen(r: &mut Reader<'_>) -> Result<bool> {
    match r.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(Invalid),
    }
}

/// Écrit ce qui peut manquer : un octet, puis `x` s'il y est.
pub(super) fn ecrire_option<T>(w: &mut Writer, x: Option<&T>, ecrire: impl FnOnce(&T, &mut Writer)) {
    w.u8(u8::from(x.is_some()));
    if let Some(x) = x {
        ecrire(x, w);
    }
}

/// Lit ce qu'écrit [`ecrire_option`].
pub(super) fn lire_option<T>(r: &mut Reader<'_>, lire: impl FnOnce(&mut Reader<'_>) -> Result<T>) -> Result<Option<T>> {
    if booleen(r)? { lire(r).map(Some) } else { Ok(None) }
}
