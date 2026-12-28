pub mod buffs;
pub mod champions;
pub mod events;
pub mod map;
pub mod pathfinding;
pub mod projectiles;
pub mod rules;
pub mod spatial;
pub mod spells;
pub mod stats;
pub mod vision;
pub mod world;

pub const TICK_RATE: u32 = 60;
pub const FIXED_DT: f32 = 1.0 / (TICK_RATE as f32);

pub use buffs::{BuffContainer, BuffKind, ShieldKind, ShieldPool, StatusFlags};
pub use champions::{ChampionId, ChampionMeta, ChampionRole, WeaponStyle};
pub use events::{
    AnimState, DamageRequest, DamageType, DeathRecapData, DeathRecapSource, DeathSourceKind,
    HealRequest, ProjectileVisual, SimEvent, StatusPopupKind, ZoneVisual,
};
pub use map::{GameMap, Lane, StructurePoint, StructureType, TileKind};
pub use pathfinding::Pathfinder;
pub use projectiles::{
    Projectile, ProjectileEffect, ProjectileHitFilter, ProjectileId, ProjectileKind,
};
pub use rules::{MapId, MatchRules, VictoryCondition};
pub use spatial::SpatialHash;
pub use spells::{
    AreaZone, IndicatorShape, SpellBook, SpellSlot, SpellSpec, SpellTargetRule, ZoneEffect, ZoneId,
};
pub use stats::{BaseStats, StatBlock, StatModifiers, resistance_multiplier};
pub use vision::TeamVision;
pub use world::{HealthRelicState, Team, Unit, UnitId, UnitKind, World};
