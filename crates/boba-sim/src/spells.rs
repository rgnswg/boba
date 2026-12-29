use crate::events::ZoneVisual;
use crate::world::{Team, UnitId};
use glam::Vec2;
use serde::{Deserialize, Serialize};
use slotmap::new_key_type;

new_key_type! {
    pub struct ZoneId;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum SpellSlot {
    Q = 0,
    W = 1,
    E = 2,
    R = 3,
}

impl SpellSlot {
    pub const ALL: [SpellSlot; 4] = [SpellSlot::Q, SpellSlot::W, SpellSlot::E, SpellSlot::R];
    #[inline]
    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IndicatorShape {
    None,
    Line { range: u16, width_cm: u16 },
    Cone { range: u16, half_angle_deg: u16 },
    CircleAoe { range: u16, radius_cm: u16 },
    SelfCircle { radius_cm: u16 },
    Targeted { range: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpellTargetRule {
    /// Skillshots, AoEs, dashes, or instant self-buffs — no target unit required.
    Free,
    /// Must explicitly target a living allied champion, allied minion, or self (`Alt+Key` / hover self).
    AllyUnitOrSelf,
    /// Must explicitly target a living allied champion or self (excludes minions & structures).
    AllyChampionOrSelf,
    /// Must explicitly target a living enemy champion (or Practice Dummy in Sandbox) within range.
    EnemyChampion,
    /// Must explicitly target any living non-structure enemy unit (champion, minion, or dummy) within range.
    EnemyUnit,
}

/// Static metadata for a champion spell slot (used by both simulation and client UI/indicators).
#[derive(Debug, Clone, Copy)]
pub struct SpellSpec {
    pub name: &'static str,
    pub mana_cost: f32,
    pub base_cd: f32,
    pub cast_time: f32,
    pub range: f32,
    pub is_movement: bool,
    pub target_rule: SpellTargetRule,
    pub indicator: IndicatorShape,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SpellSlotState {
    pub cooldown: f32,
    pub max_cooldown: f32,
    /// Remaining window for a recast (e.g. Mongo Q2 after landing Q1).
    pub recast_timer: f32,
    pub recast_target: Option<UnitId>,
}

#[derive(Debug, Clone, Default)]
pub struct SpellBook {
    pub slots: [SpellSlotState; 4],
    pub passive_cd: f32,
    pub passive_max_cd: f32,
    /// Secondary counter shown on HUD (e.g. Kitena Q stacks 0..4, Mongo passive attacks 0..2).
    pub passive_stacks: u8,
}

impl SpellBook {
    pub fn tick(&mut self, dt: f32) {
        for s in &mut self.slots {
            if s.cooldown > 0.0 {
                s.cooldown = (s.cooldown - dt).max(0.0);
            }
            if s.recast_timer > 0.0 {
                s.recast_timer -= dt;
                if s.recast_timer <= 0.0 {
                    s.recast_timer = 0.0;
                    s.recast_target = None;
                }
            }
        }
        if self.passive_cd > 0.0 {
            self.passive_cd = (self.passive_cd - dt).max(0.0);
        }
    }
}

/// Active cast windup before spell effect triggers (interruptible by Stun/Silence/Airborne).
#[derive(Debug, Clone, Copy)]
pub struct CastState {
    pub slot: SpellSlot,
    pub target_pos: Vec2,
    pub target_unit: Option<UnitId>,
    pub remaining: f32,
    pub duration: f32,
    /// Saved movement destination so LoL-style Post-Cast Resume continues walking smoothly.
    pub resume_move: Option<Vec2>,
}

/// Input buffer (LoL-style ~180ms queue so fast combos never drop keypresses).
#[derive(Debug, Clone, Copy)]
pub struct BufferedInput {
    pub slot: SpellSlot,
    pub target_pos: Vec2,
    pub target_unit: Option<UnitId>,
    pub remaining: f32,
}

/// Forced movement: Dashes, parabolic Leaps and Knockbacks with wall & unit collision hooks.
#[derive(Debug, Clone, Copy)]
pub struct ForcedMove {
    pub kind: ForcedMoveKind,
    pub start: Vec2,
    pub dest: Vec2,
    pub speed: f32,
    pub elapsed: f32,
    pub duration: f32,
    pub arc_height: f32,
    pub can_cross_walls: bool,
    pub follow_target: Option<UnitId>,
    pub source: Option<UnitId>,
    pub on_complete: ForcedMoveArrival,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForcedMoveKind {
    Dash,
    Knockback,
}

#[derive(Debug, Clone, Copy)]
pub enum ForcedMoveArrival {
    None,
    MongoQ2Strike { target: UnitId },
    MongoWShield { ally: Option<UnitId> },
    WalldoECharge { hit_radius: f32, damage: f32 },
    WalldoRSlam { radius: f32, damage: f32 },
    MongoRKickTarget { kicker: UnitId, wall_stun: f32, splash_damage: f32 },
    PathovicWSlam { radius: f32, damage: f32, stun_duration: f32 },
}

/// Ground AoE zone with telegraph delay (e.g. Walldo R landing indicator, future Ziggs/Rick zones).
#[derive(Debug, Clone)]
pub struct AreaZone {
    pub net_id: u32,
    pub owner: UnitId,
    pub team: Team,
    pub pos: Vec2,
    pub radius: f32,
    pub elapsed: f32,
    pub duration: f32,
    pub visual: ZoneVisual,
    pub effect: ZoneEffect,
}

#[derive(Debug, Clone, Copy)]
pub enum ZoneEffect {
    VisualOnly,
    RelicHealPulse {
        heal_pct: f32,
        mana_pct: f32,
    },
    BersoPowderDetonate {
        owner: UnitId,
        team: Team,
        damage: f32,
    },
    BersoSmokeCloud {
        owner: UnitId,
        team: Team,
        damage: f32,
        slow: f32,
        silence_dur: f32,
    },
    PyraCinderPillar {
        owner: UnitId,
        team: Team,
        damage: f32,
    },
    RickArcaneDrop {
        owner: UnitId,
        team: Team,
        damage: f32,
    },
    RickHypnoPortal {
        owner: UnitId,
        team: Team,
        slow: f32,
    },
    JesterWindupToy {
        owner: UnitId,
        team: Team,
        arm_time: f32,
        damage: f32,
        slow: f32,
        chase_radius: f32,
    },
    JesterDecoyBlast {
        owner: UnitId,
        team: Team,
        damage: f32,
        stun_duration: f32,
    },
    SororaStarcall {
        owner: UnitId,
        team: Team,
        damage: f32,
        slow: f32,
        self_heal: f32,
    },
    SororaEquinox {
        owner: UnitId,
        team: Team,
        root_damage: f32,
        root_duration: f32,
    },
}
