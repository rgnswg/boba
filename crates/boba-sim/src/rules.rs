use crate::map::GameMap;
use serde::{Deserialize, Serialize};

/// Identifies a playable map layout. Single source of truth shared by `boba-sim`,
/// `boba-server`, and `boba-client` (`MapRenderData::build`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum MapId {
    #[default]
    AramBridge = 0,
}

impl MapId {
    pub const ALL: [MapId; 1] = [MapId::AramBridge];

    pub fn name(self) -> &'static str {
        match self {
            MapId::AramBridge => "The Bridge of Gielinor",
        }
    }

    pub fn build_map(self) -> GameMap {
        match self {
            MapId::AramBridge => GameMap::aram_bridge(),
        }
    }
}

/// How a match is decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum VictoryCondition {
    /// Destroy the enemy Nexus (classic ARAM / 5v5 MOBA).
    #[default]
    NexusDestroy,
    /// First team to reach `target` champion kills wins (Deathmatch / Arena).
    FirstToKills(u16),
}

/// Declarative, data-driven match ruleset (suckless `config.def.h` table style).
/// Adding 5v5, 1v1, URF, or Deathmatch is just a `const` preset — zero duplicated loops.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MatchRules {
    pub map_id: MapId,
    /// Players per team (`1..=5`).
    pub team_size: u8,
    pub enable_waves: bool,
    pub wave_first_spawn_secs: f32,
    pub wave_interval_secs: f32,
    /// Multiplier applied to effective spell cooldowns (`1.0` = standard, `0.25` = URF).
    pub cooldown_mult: f32,
    pub respawn_base_secs: f32,
    pub respawn_scale_start_secs: f32,
    pub respawn_scale_per_min: f32,
    pub respawn_max_secs: f32,
    pub victory: VictoryCondition,
}

impl MatchRules {
    pub const ARAM_3V3: Self = Self {
        map_id: MapId::AramBridge,
        team_size: 3,
        enable_waves: true,
        wave_first_spawn_secs: 4.0,
        wave_interval_secs: 22.0,
        cooldown_mult: 1.0,
        respawn_base_secs: 5.0,
        respawn_scale_start_secs: 180.0,
        respawn_scale_per_min: 2.0,
        respawn_max_secs: 30.0,
        victory: VictoryCondition::NexusDestroy,
    };

    pub const ARAM_5V5: Self = Self {
        team_size: 5,
        ..Self::ARAM_3V3
    };

    pub const URF_3V3: Self = Self {
        cooldown_mult: 0.25,
        ..Self::ARAM_3V3
    };

    pub const DEATHMATCH_3V3: Self = Self {
        enable_waves: false,
        respawn_base_secs: 4.0,
        respawn_max_secs: 12.0,
        victory: VictoryCondition::FirstToKills(15),
        ..Self::ARAM_3V3
    };

    #[inline]
    pub fn team_size_usize(&self) -> usize {
        (self.team_size as usize).clamp(1, 5)
    }

    #[inline]
    pub fn respawn_duration(&self, game_secs: f32) -> f32 {
        let over_min = (game_secs - self.respawn_scale_start_secs).max(0.0) / 60.0;
        (self.respawn_base_secs + over_min * self.respawn_scale_per_min).min(self.respawn_max_secs)
    }
}

impl Default for MatchRules {
    fn default() -> Self {
        Self::ARAM_3V3
    }
}
