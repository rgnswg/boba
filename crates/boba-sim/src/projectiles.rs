use crate::events::{DamageType, ProjectileVisual};
use crate::world::{Team, UnitId};
use glam::Vec2;
use slotmap::new_key_type;

new_key_type! {
    pub struct ProjectileId;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectileHitFilter {
    Enemies,
    EnemyChampions,
}

#[derive(Debug, Clone, Copy)]
pub enum ProjectileKind {
    Homing {
        target: UnitId,
    },
    Linear {
        dir: Vec2,
        max_range: f32,
        traveled: f32,
    },
}

/// Typed on-hit payloads executed cleanly inside `World` without raw callbacks or borrow clashes.
#[derive(Debug, Clone, Copy)]
pub enum ProjectileEffect {
    BasicAttack {
        damage: f32,
        is_crit: bool,
        frost_slow: f32,
    },
    MongoSonicWave {
        damage: f32,
    },
    KitenaVolleyArrow {
        damage: f32,
        slow: f32,
    },
    KitenaSnareNet {
        damage: f32,
        root_duration: f32,
    },
    KitenaCrystalArrow {
        base_damage: f32,
        splash_radius: f32,
    },
    CatchoHook {
        damage: f32,
        stun_duration: f32,
    },
    BersoPowderShot {
        damage: f32,
        detonate_damage: f32,
        detonate_radius: f32,
    },
    BersoHighNoon {
        primary_damage: f32,
        cone_damage: f32,
        cone_range: f32,
        dir: Vec2,
    },
    PyraIgnitionBolt {
        damage: f32,
        stun_duration: f32,
    },
    PyraPyroclasm {
        damage: f32,
        bounces_left: u8,
    },
    RickArcaneBolt {
        damage: f32,
    },
    RickConfettiUlt {
        base_damage: f32,
    },
    JesterShiv {
        base_damage: f32,
        slow: f32,
    },
    PathovicCleaver {
        base_damage: f32,
        current_hp_pct: f32,
        slow: f32,
    },
    GenericSpell {
        damage: f32,
        dmg_type: DamageType,
    },
}

#[derive(Debug, Clone)]
pub struct Projectile {
    pub net_id: u32,
    pub owner: UnitId,
    pub team: Team,
    pub pos: Vec2,
    pub speed: f32,
    pub radius: f32,
    pub kind: ProjectileKind,
    pub filter: ProjectileHitFilter,
    pub visual: ProjectileVisual,
    pub effect: ProjectileEffect,
    /// Shared group ID for multi-projectile volleys (e.g. Kitena W 7-arrow cone: max 1 hit/target).
    pub group_id: u32,
    pub pierce_left: u8,
    pub hit_targets: Vec<UnitId>,
}

impl Projectile {
    #[inline]
    pub fn facing(&self) -> f32 {
        match self.kind {
            ProjectileKind::Linear { dir, .. } => dir.y.atan2(dir.x),
            ProjectileKind::Homing { .. } => 0.0,
        }
    }
}
