use crate::champions::ChampionId;
use crate::world::UnitId;
use glam::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeathSourceKind {
    Champion(ChampionId),
    Turret,
    Minions,
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct DeathRecapSource {
    pub source_net_id: u32,
    pub kind: DeathSourceKind,
    pub physical: f32,
    pub magic: f32,
    pub true_dmg: f32,
    pub is_killer: bool,
}

impl DeathRecapSource {
    #[inline]
    pub fn total(&self) -> f32 {
        self.physical + self.magic + self.true_dmg
    }
}

/// Accurate 12-second combat breakdown captured at the instant a champion dies.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeathRecapData {
    pub combat_duration: f32,
    pub cc_duration: f32,
    pub total_physical: f32,
    pub total_magic: f32,
    pub total_true: f32,
    pub killer_kind: Option<DeathSourceKind>,
    pub sources: Vec<DeathRecapSource>,
}

impl DeathRecapData {
    #[inline]
    pub fn total_damage(&self) -> f32 {
        self.total_physical + self.total_magic + self.total_true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum DamageType {
    Physical = 0,
    Magic = 1,
    True = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum AnimState {
    Idle = 0,
    Run = 1,
    AttackWindup = 2,
    AttackSwing = 3,
    SpellCast = 4,
    Dash = 5,
    Stunned = 6,
    Dead = 7,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ProjectileVisual {
    Arrow = 0,
    FrostArrow = 1,
    CrystalArrow = 2,
    MongoWave = 3,
    KitenaNet = 4,
    FireBolt = 5,
    StormOrb = 6,
    SunBolt = 7,
    Bullet = 8,
    TurretShot = 9,
    MinionBolt = 10,
    RustHook = 11,
    HeavyShell = 12,
    PowderShell = 13,
    Pyroclasm = 14,
    RickUlt = 15,
    WhiteBolt = 16,
    JesterDagger = 17,
    ExecutionerAxe = 18,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ZoneVisual {
    WalldoSlam = 0,
    MongoTempest = 1,
    FrostBurst = 2,
    RelicHeal = 3,
    StaticBurst = 4,
    PowderBlast = 5,
    SmokeCloud = 6,
    FlamePillar = 7,
    ArcaneDrop = 8,
    RuneCage = 9,
    ConfettiExplosion = 10,
    JesterToy = 11,
    JesterSmoke = 12,
    JesterDecoy = 13,
    StarCall = 14,
    EquinoxSilence = 15,
    ExecutionerSlam = 16,
    UnbreakableRoar = 17,
}

/// Simulation events emitted during a tick for VFX, floating combat text, hit-flashes & network.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum SimEvent {
    DamageDealt {
        target_net_id: u32,
        source_net_id: u32,
        pos: Vec2,
        amount: f32,
        dmg_type: DamageType,
        is_crit: bool,
    },
    ShieldAbsorbed {
        target_net_id: u32,
        pos: Vec2,
        amount: f32,
    },
    Healed {
        target_net_id: u32,
        pos: Vec2,
        amount: f32,
    },
    StatusApplied {
        target_net_id: u32,
        pos: Vec2,
        kind: StatusPopupKind,
    },
    ImpactBurst {
        pos: Vec2,
        radius: f32,
        visual: ZoneVisual,
    },
    UnitDied {
        victim_net_id: u32,
        killer_net_id: u32,
        pos: Vec2,
    },
    StructureDestroyed {
        team: crate::world::Team,
        pos: Vec2,
    },
    MatchEnded {
        winner: crate::world::Team,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum StatusPopupKind {
    Stun = 0,
    Root = 1,
    Airborne = 2,
    Silence = 3,
    Marked = 4,
    WallSlam = 5,
    Taunt = 6,
}

/// Internal queued combat requests processed deterministically inside `World::step`.
#[derive(Debug, Clone, Copy)]
pub struct DamageRequest {
    pub source: UnitId,
    pub target: UnitId,
    pub raw_amount: f32,
    pub dmg_type: DamageType,
    pub is_basic_attack: bool,
    pub is_crit: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct HealRequest {
    pub source: UnitId,
    pub target: UnitId,
    pub raw_amount: f32,
}
