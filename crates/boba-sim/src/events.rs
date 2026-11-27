use crate::world::UnitId;
use glam::Vec2;
use serde::{Deserialize, Serialize};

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
    SylvaNet = 4,
    FireBolt = 5,
    StormOrb = 6,
    SunBolt = 7,
    Bullet = 8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ZoneVisual {
    ValkorSlam = 0,
    MongoTempest = 1,
    FrostBurst = 2,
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
