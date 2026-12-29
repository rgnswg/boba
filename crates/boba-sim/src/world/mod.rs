use crate::buffs::{BuffContainer, BuffKind, ShieldKind, ShieldPool, StatusFlags};
use crate::champions::{ChampionId, execute_spell};
use crate::events::{
    AnimState, DamageRequest, DamageType, DeathRecapData, DeathRecapSource, DeathSourceKind,
    HealRequest, ProjectileVisual, SimEvent, StatusPopupKind, ZoneVisual,
};
use crate::map::{GameMap, StructureType};
use crate::pathfinding::{Pathfinder, has_line_of_sight};
use crate::projectiles::{
    Projectile, ProjectileEffect, ProjectileHitFilter, ProjectileId, ProjectileKind,
};
use crate::rules::{MatchRules, VictoryCondition};
use crate::spatial::SpatialHash;
use crate::spells::{
    AreaZone, BufferedInput, CastState, ForcedMove, ForcedMoveArrival, ForcedMoveKind, SpellBook,
    SpellSlot, SpellSpec, SpellTargetRule, ZoneEffect, ZoneId,
};
use crate::stats::{BaseStats, StatBlock, StatModifiers, resistance_multiplier};
use crate::vision::TeamVision;
use glam::Vec2;
use serde::{Deserialize, Serialize};
use slotmap::{SlotMap, new_key_type};

new_key_type! {
    pub struct UnitId;
}

const INPUT_BUFFER_WINDOW: f32 = 0.18;
/// Base champion respawn time (early game).
const RESPAWN_DURATION: f32 = 5.0;
/// Game time (seconds) after which champion respawn time starts scaling up.
const RESPAWN_SCALE_START_SECS: f32 = 180.0;
/// Extra respawn seconds added per game minute past `RESPAWN_SCALE_START_SECS`.
const RESPAWN_SCALE_PER_MIN: f32 = 2.0;
/// Hard cap on champion respawn time.
const RESPAWN_DURATION_MAX: f32 = 30.0;
const INHIBITOR_RESPAWN_DURATION: f32 = 90.0;
/// Champion respawn duration for a death at `game_secs` of game time:
/// flat `RESPAWN_DURATION` until `RESPAWN_SCALE_START_SECS`, then linear growth
/// of `RESPAWN_SCALE_PER_MIN` per minute, clamped to `RESPAWN_DURATION_MAX`.
pub fn champion_respawn_duration(game_secs: f32) -> f32 {
    let over_min = (game_secs - RESPAWN_SCALE_START_SECS).max(0.0) / 60.0;
    (RESPAWN_DURATION + over_min * RESPAWN_SCALE_PER_MIN).min(RESPAWN_DURATION_MAX)
}

/// Unified turret attack & True Sight range (center-to-edge: `pos.distance(turret) <= TURRET_RANGE + target.radius`).
pub const TURRET_RANGE: f32 = 10.5;
const TURRET_PROTECT_RANGE: f32 = 14.0;
const TURRET_HEAT_DECAY_SECS: f32 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Team {
    Neutral = 0,
    Blue = 1,
    Red = 2,
}

impl Team {
    #[inline]
    pub fn enemy(self) -> Team {
        match self {
            Team::Blue => Team::Red,
            Team::Red => Team::Blue,
            Team::Neutral => Team::Neutral,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitKind {
    Champion(ChampionId),
    Dummy,
    MinionMelee,
    MinionCaster,
    MinionCannon,
    MinionSuper,
    Turret { is_nexus_turret: bool },
    Inhibitor,
    Nexus,
}

impl UnitKind {
    #[inline]
    pub fn is_champion(self) -> bool {
        matches!(self, UnitKind::Champion(_))
    }

    #[inline]
    pub fn is_minion(self) -> bool {
        matches!(
            self,
            UnitKind::MinionMelee
                | UnitKind::MinionCaster
                | UnitKind::MinionCannon
                | UnitKind::MinionSuper
        )
    }

    #[inline]
    pub fn is_structure(self) -> bool {
        matches!(
            self,
            UnitKind::Turret { .. } | UnitKind::Inhibitor | UnitKind::Nexus
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HealthRelicState {
    pub pos: Vec2,
    pub radius: f32,
    pub cooldown: f32,
    pub max_cooldown: f32,
}

impl HealthRelicState {
    #[inline]
    pub fn available(&self) -> bool {
        self.cooldown <= 0.0
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RecentDamageHit {
    pub tick: u64,
    pub source_net_id: u32,
    pub source_kind: DeathSourceKind,
    pub dmg_type: DamageType,
    pub amount: f32,
}

#[derive(Debug, Clone)]
pub struct Unit {
    pub net_id: u32,
    pub team: Team,
    pub kind: UnitKind,
    pub pos: Vec2,
    pub vel: Vec2,
    /// Visual vertical offset (parabolic leaps, airborne knockups) — never alters 2D hitboxes.
    pub height: f32,
    /// Instantaneous LoL-style facing angle in radians (0 = +X, PI/2 = +Z).
    pub facing: f32,
    pub radius: f32,

    // Combat & Stats
    pub base_stats: BaseStats,
    pub stats: StatBlock,
    pub hp: f32,
    pub mana: f32,
    pub shields: ShieldPool,
    pub buffs: BuffContainer,
    pub status: StatusFlags,
    pub primary_cc: Option<(u16, f32, f32)>, // (flag, remaining, duration)
    pub spells: SpellBook,

    // Lifecycle
    pub alive: bool,
    pub respawn_timer: f32,
    pub spawn_pos: Vec2,
    pub time_since_damaged: f32,
    pub hit_flash_timer: f32,
    pub kills: u16,
    pub deaths: u16,
    /// Permanent infinite-scaling AP for Rick stored in half-AP units (`1` = +0.5 AP, `2` = +1.0 AP).
    pub rick_stacks: u16,
    /// Secret R-execution counter for Rick (subtly grows his wizard hat!).
    pub rick_r_executes: u8,

    // Movement & Pathing
    pub in_bush: u8,
    pub anim_time: f32,
    pub anim_state: AnimState,
    pub path: Vec<Vec2>,
    pub path_index: usize,
    pub forced_move: Option<ForcedMove>,
    pub forced_move_hits: Vec<UnitId>,

    // LoL Basic Attack State (Windup -> Fire -> Cooldown / Orb-walking)
    pub attack_target: Option<UnitId>,
    pub attack_move_dest: Option<(Vec2, bool)>,
    pub attack_cooldown: f32,
    pub windup_remaining: f32,
    pub windup_duration: f32,
    pub windup_target: Option<UnitId>,
    pub swing_visual_timer: f32,
    pub repath_timer: f32,
    pub stuck_timer: f32,

    // Spell Casting & Input Buffering
    pub cast_state: Option<CastState>,
    pub buffered_input: Option<BufferedInput>,

    // MOBA Objectives, Minions & Turret Aggro (Stage 4)
    pub structure_invulnerable: bool,
    pub lane_wp_idx: usize,
    /// Assigned wave formation column (`-1` = left flank, `0` = center, `+1` = right flank).
    pub formation_slot: i8,
    /// Seconds spent chasing an attack target without landing an attack (3.0s Riot frustration rule).
    pub no_hit_timer: f32,
    pub aggro_target: Option<UnitId>,
    pub aggro_timer: f32,
    pub turret_ramp: u8,
    /// Seconds until turret Warming Up stacks cool down to 0 (resets to 5.0s on each champion shot).
    pub turret_heat_timer: f32,
    /// True when no enemy minions are in range (Reinforced Armor: 66.6% all-damage reduction).
    pub turret_reinforced: bool,

    // 12-second Combat Ledger for Death Recap ("Scroll of the Fallen")
    pub recent_hits: Vec<RecentDamageHit>,
    pub recent_cc: Vec<(u64, f32)>,
    pub last_death_recap: Option<DeathRecapData>,
}

impl Unit {
    #[inline]
    pub fn max_hp(&self) -> f32 {
        self.stats.max_hp
    }

    #[inline]
    pub fn max_mana(&self) -> f32 {
        self.stats.max_mana
    }

    #[inline]
    pub fn move_speed(&self) -> f32 {
        self.stats.move_speed
    }

    /// Physical pathing/bodyblock radius (smaller than combat/selection `radius` on minions,
    /// matching LoL so waves form walkable gaps while staying generous to click and skillshot!).
    #[inline]
    pub fn pathing_radius(&self) -> f32 {
        match self.kind {
            UnitKind::MinionMelee | UnitKind::MinionCaster => 0.20,
            UnitKind::MinionCannon => 0.28,
            UnitKind::MinionSuper => 0.36,
            _ => self.radius,
        }
    }

    pub fn is_moving(&self) -> bool {
        self.path_index < self.path.len() || self.forced_move.is_some()
    }

    pub fn current_waypoints(&self) -> &[Vec2] {
        if self.path_index < self.path.len() {
            &self.path[self.path_index..]
        } else {
            &[]
        }
    }

    /// Resets basic attack timer immediately (e.g. Walldo Q auto-attack reset).
    pub fn reset_attack_timer(&mut self) {
        self.attack_cooldown = 0.0;
        self.windup_remaining = 0.0;
        self.windup_target = None;
        self.swing_visual_timer = 0.0;
    }

    pub fn recompute_stats(&mut self) {
        let (mut status, mut mods, primary_cc) = self.buffs.evaluate();
        if let UnitKind::Champion(c) = self.kind {
            if c.meta().ghosted_passive {
                status.insert(StatusFlags::GHOSTED);
            }
            // Walldo W (Bodyblock Stance) & Pat'hovic R (Unbreakable Will) dynamically widen footprint!
            let size_mult = if self.buffs.has(BuffKind::WalldoIronWall) {
                1.55
            } else if self.buffs.has(BuffKind::PathovicUnbreakable) {
                1.14
            } else {
                1.0
            };
            self.radius = c.meta().radius * size_mult;
            if c == ChampionId::Rick && self.rick_stacks > 0 {
                mods.flat_ap += self.rick_stacks as f32 * 0.5;
                self.spells.passive_stacks = (self.rick_stacks / 2).min(255) as u8;
            }
        }
        let old_max_hp = self.stats.max_hp;
        self.status = status;
        self.primary_cc = primary_cc;
        self.stats = StatBlock::compute(&self.base_stats, &mods);
        if self.stats.max_hp > old_max_hp && self.alive {
            self.hp += self.stats.max_hp - old_max_hp;
        }
        self.hp = self.hp.min(self.stats.max_hp);
        self.mana = self.mana.min(self.stats.max_mana);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PendingMinionSpawn {
    pub delay: f32,
    pub team: Team,
    pub kind: UnitKind,
    pub pos: Vec2,
    pub formation_slot: i8,
}

pub struct World {
    pub tick: u64,
    pub rules: MatchRules,
    pub map: GameMap,
    pub units: SlotMap<UnitId, Unit>,
    pub projectiles: SlotMap<ProjectileId, Projectile>,
    pub zones: SlotMap<ZoneId, AreaZone>,
    pub events: Vec<SimEvent>,
    pub vision: TeamVision,
    pub relics: Vec<HealthRelicState>,
    pub enable_waves: bool,
    pub wave_timer: f32,
    pub wave_number: u32,
    pub pending_spawns: Vec<PendingMinionSpawn>,
    pub winner: Option<Team>,
    pub sparring_ai: bool,
    pub human_units: Vec<UnitId>,

    next_net_id: u32,
    next_group_id: u32,
    pathfinder: Pathfinder,
    spatial: SpatialHash,
    query_scratch: Vec<UnitId>,
    separation_scratch: Vec<(UnitId, Vec2)>,
    unit_ids_scratch: Vec<UnitId>,
    proj_ids_scratch: Vec<ProjectileId>,
    proj_remove_scratch: Vec<ProjectileId>,
    next_states_scratch: Vec<(UnitId, Vec2, Vec2, Option<f32>, usize, bool, f32)>,
    recast_clear_scratch: Vec<(UnitId, usize)>,
    ally_target_counts: Vec<(UnitId, u8, u8)>,
    damage_queue: Vec<DamageRequest>,
    heal_queue: Vec<HealRequest>,
    group_hits: Vec<(u32, UnitId)>,
    rng_state: u64,
}

impl World {
    pub fn new(map: GameMap) -> Self {
        Self::new_with_map_and_rules(map, MatchRules::ARAM_3V3)
    }

    pub fn with_rules(rules: MatchRules) -> Self {
        let map = rules.map_id.build_map();
        let mut world = Self::new_with_map_and_rules(map, rules);
        world.enable_waves = rules.enable_waves;
        world
    }

    fn new_with_map_and_rules(map: GameMap, rules: MatchRules) -> Self {
        let pf = Pathfinder::new(map.width, map.height);
        let vision = TeamVision::new(map.width, map.height);
        let spatial = SpatialHash::new(
            map.origin,
            map.width as f32 * map.cell_size,
            map.height as f32 * map.cell_size,
            4.0,
        );
        Self {
            tick: 0,
            rules,
            map,
            units: SlotMap::with_capacity_and_key(128),
            projectiles: SlotMap::with_capacity_and_key(160),
            zones: SlotMap::with_capacity_and_key(32),
            events: Vec::with_capacity(64),
            vision,
            relics: Vec::with_capacity(4),
            enable_waves: false,
            wave_timer: rules.wave_first_spawn_secs,
            wave_number: 0,
            pending_spawns: Vec::with_capacity(16),
            winner: None,
            sparring_ai: false,
            human_units: Vec::with_capacity(10),
            next_net_id: 1,
            next_group_id: 1,
            pathfinder: pf,
            spatial,
            query_scratch: Vec::with_capacity(32),
            separation_scratch: Vec::with_capacity(64),
            unit_ids_scratch: Vec::with_capacity(128),
            proj_ids_scratch: Vec::with_capacity(64),
            proj_remove_scratch: Vec::with_capacity(32),
            next_states_scratch: Vec::with_capacity(128),
            recast_clear_scratch: Vec::with_capacity(8),
            ally_target_counts: Vec::with_capacity(32),
            damage_queue: Vec::with_capacity(64),
            heal_queue: Vec::with_capacity(32),
            group_hits: Vec::with_capacity(64),
            rng_state: 0xB0BA_C0DE_1234_5678,
        }
    }

    /// Spawns all interactive turrets, inhibitors, nexuses & health relics defined in `self.map`.
    pub fn spawn_map_objectives(&mut self) {
        let structs = self.map.structures.clone();
        self.relics.clear();
        for st in structs {
            match st.kind {
                StructureType::HealthRelic => {
                    self.relics.push(HealthRelicState {
                        pos: st.pos,
                        radius: st.radius,
                        cooldown: 15.0,
                        max_cooldown: 45.0,
                    });
                }
                StructureType::OuterTurret => {
                    self.spawn_structure(
                        UnitKind::Turret {
                            is_nexus_turret: false,
                        },
                        st.team,
                        st.pos,
                        st.radius,
                        2200.0,
                        50.0,
                        135.0,
                    );
                }
                StructureType::NexusTurret => {
                    self.spawn_structure(
                        UnitKind::Turret {
                            is_nexus_turret: true,
                        },
                        st.team,
                        st.pos,
                        st.radius,
                        2000.0,
                        55.0,
                        145.0,
                    );
                }
                StructureType::Inhibitor => {
                    self.spawn_structure(
                        UnitKind::Inhibitor,
                        st.team,
                        st.pos,
                        st.radius,
                        1800.0,
                        20.0,
                        0.0,
                    );
                }
                StructureType::Nexus => {
                    self.spawn_structure(
                        UnitKind::Nexus,
                        st.team,
                        st.pos,
                        st.radius,
                        3000.0,
                        25.0,
                        0.0,
                    );
                }
            }
        }
        self.update_structure_invulnerability();
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_structure(
        &mut self,
        kind: UnitKind,
        team: Team,
        pos: Vec2,
        radius: f32,
        max_hp: f32,
        resist: f32,
        ad: f32,
    ) -> UnitId {
        let net_id = self.alloc_net_id();
        let base_stats = BaseStats {
            max_hp,
            hp_regen: if kind == UnitKind::Inhibitor || kind == UnitKind::Nexus {
                4.0
            } else {
                0.0
            },
            max_mana: 0.0,
            mana_regen: 0.0,
            ad,
            ap: 0.0,
            armor: resist,
            mr: resist,
            attack_speed: 0.833,
            attack_windup: 0.32,
            attack_range: TURRET_RANGE,
            move_speed: 0.0,
            crit_chance: 0.0,
        };
        let stats = StatBlock::compute(&base_stats, &StatModifiers::default());
        self.units.insert(Unit {
            net_id,
            team,
            kind,
            pos,
            vel: Vec2::ZERO,
            height: 0.0,
            facing: if team == Team::Blue {
                std::f32::consts::FRAC_PI_4
            } else {
                -3.0 * std::f32::consts::FRAC_PI_4
            },
            radius,
            base_stats,
            stats,
            hp: max_hp,
            mana: 0.0,
            shields: ShieldPool::default(),
            buffs: BuffContainer::default(),
            status: StatusFlags::default(),
            primary_cc: None,
            spells: SpellBook::default(),
            alive: true,
            respawn_timer: 0.0,
            spawn_pos: pos,
            time_since_damaged: 10.0,
            hit_flash_timer: 0.0,
            kills: 0,
            deaths: 0,
            rick_stacks: 0,
            rick_r_executes: 0,
            in_bush: 0,
            anim_time: 0.0,
            anim_state: AnimState::Idle,
            path: Vec::new(),
            path_index: 0,
            forced_move: None,
            forced_move_hits: Vec::new(),
            attack_target: None,
            attack_move_dest: None,
            attack_cooldown: 0.0,
            windup_remaining: 0.0,
            windup_duration: 0.0,
            windup_target: None,
            swing_visual_timer: 0.0,
            repath_timer: 0.0,
            stuck_timer: 0.0,
            cast_state: None,
            buffered_input: None,
            structure_invulnerable: false,
            lane_wp_idx: 0,
            formation_slot: 0,
            no_hit_timer: 0.0,
            aggro_target: None,
            aggro_timer: 0.0,
            turret_ramp: 0,
            turret_heat_timer: 0.0,
            turret_reinforced: false,
            recent_hits: Vec::new(),
            recent_cc: Vec::new(),
            last_death_recap: None,
        })
    }

    pub fn spawn_minion(&mut self, kind: UnitKind, team: Team, pos: Vec2) -> UnitId {
        self.spawn_minion_in_slot(kind, team, pos, 0)
    }

    pub fn spawn_minion_in_slot(
        &mut self,
        kind: UnitKind,
        team: Team,
        pos: Vec2,
        formation_slot: i8,
    ) -> UnitId {
        let net_id = self.alloc_net_id();
        // Distinct melee (1.15m) vs cannon (4.6m) vs caster (6.0m) ranges create a crisp ~4m Wave Pocket!
        let (max_hp, ad, armor, mr, range, speed, radius) = match kind {
            UnitKind::MinionMelee => (360.0, 18.0, 12.0, 10.0, 1.15, 5.2, 0.44),
            UnitKind::MinionCaster => (240.0, 26.0, 6.0, 12.0, 6.0, 5.2, 0.40),
            UnitKind::MinionCannon => (680.0, 42.0, 22.0, 16.0, 4.6, 5.0, 0.56),
            UnitKind::MinionSuper => (1350.0, 95.0, 55.0, 35.0, 1.45, 5.4, 0.66),
            _ => (300.0, 18.0, 10.0, 10.0, 1.2, 5.2, 0.44),
        };
        let safe_pos = self.map.resolve_wall_collision(pos, radius);
        let base_stats = BaseStats {
            max_hp,
            hp_regen: 0.0,
            max_mana: 0.0,
            mana_regen: 0.0,
            ad,
            ap: 0.0,
            armor,
            mr,
            attack_speed: 0.80,
            attack_windup: 0.25,
            attack_range: range,
            move_speed: speed,
            crit_chance: 0.0,
        };
        let stats = StatBlock::compute(&base_stats, &StatModifiers::default());
        let wp_idx = match team {
            Team::Blue => 1,
            Team::Red => self
                .map
                .lanes
                .first()
                .map_or(0, |l| l.waypoints.len().saturating_sub(2)),
            Team::Neutral => 0,
        };
        self.units.insert(Unit {
            net_id,
            team,
            kind,
            pos: safe_pos,
            vel: Vec2::ZERO,
            height: 0.0,
            facing: if team == Team::Blue {
                std::f32::consts::FRAC_PI_4
            } else {
                -3.0 * std::f32::consts::FRAC_PI_4
            },
            radius,
            base_stats,
            stats,
            hp: max_hp,
            mana: 0.0,
            shields: ShieldPool::default(),
            buffs: BuffContainer::default(),
            status: StatusFlags::default(),
            primary_cc: None,
            spells: SpellBook::default(),
            alive: true,
            respawn_timer: 0.0,
            spawn_pos: safe_pos,
            time_since_damaged: 10.0,
            hit_flash_timer: 0.0,
            kills: 0,
            deaths: 0,
            rick_stacks: 0,
            rick_r_executes: 0,
            in_bush: self.map.bush_at_world(safe_pos),
            anim_time: 0.0,
            anim_state: AnimState::Idle,
            path: Vec::with_capacity(4),
            path_index: 0,
            forced_move: None,
            forced_move_hits: Vec::new(),
            attack_target: None,
            attack_move_dest: None,
            attack_cooldown: 0.0,
            windup_remaining: 0.0,
            windup_duration: 0.0,
            windup_target: None,
            swing_visual_timer: 0.0,
            repath_timer: 0.0,
            stuck_timer: 0.0,
            cast_state: None,
            buffered_input: None,
            structure_invulnerable: false,
            lane_wp_idx: wp_idx,
            formation_slot,
            no_hit_timer: 0.0,
            aggro_target: None,
            aggro_timer: 0.0,
            turret_ramp: 0,
            turret_heat_timer: 0.0,
            turret_reinforced: false,
            recent_hits: Vec::new(),
            recent_cc: Vec::new(),
            last_death_recap: None,
        })
    }

    pub fn new_aram_sandbox() -> (Self, UnitId) {
        let map = GameMap::aram_bridge();
        let mut world = Self::new(map);
        world.spawn_map_objectives();
        world.enable_waves = true;

        // Start near Blue outer turret ready for immediate action
        let player_id = world.spawn_champion(ChampionId::Mongo, Team::Blue, Vec2::new(-16.0, -16.0));
        world.human_units.push(player_id);

        // Allied champions (for Mongo W Safeguard dash + 3v3 ARAM feel!)
        world.spawn_champion(ChampionId::Walldo, Team::Blue, Vec2::new(-18.0, -14.0));
        world.spawn_champion(ChampionId::Kitena, Team::Blue, Vec2::new(-14.0, -18.0));

        // Enemy champions on Red side of center
        world.spawn_champion(ChampionId::Walldo, Team::Red, Vec2::new(10.0, 9.0));
        world.spawn_champion(ChampionId::Kitena, Team::Red, Vec2::new(13.0, 11.0));
        world.spawn_champion(ChampionId::Mongo, Team::Red, Vec2::new(11.0, 14.0));

        // 2 Immortal Target Dummies in center bridge for quick combo/DPS practice
        world.spawn_dummy(Vec2::new(-2.0, 3.0));
        world.spawn_dummy(Vec2::new(3.0, -2.0));

        world.vision.recompute(&world.map, &world.units);
        (world, player_id)
    }

    #[inline]
    pub fn alloc_net_id(&mut self) -> u32 {
        let id = self.next_net_id;
        self.next_net_id += 1;
        id
    }

    #[inline]
    pub fn alloc_group_id(&mut self) -> u32 {
        let id = self.next_group_id;
        self.next_group_id += 1;
        id
    }

    #[inline]
    fn next_rand_f32(&mut self) -> f32 {
        // Fast deterministic xorshift64*
        self.rng_state ^= self.rng_state >> 12;
        self.rng_state ^= self.rng_state << 25;
        self.rng_state ^= self.rng_state >> 27;
        let v = self.rng_state.wrapping_mul(0x2545_F491_4F6C_DD1D);
        ((v >> 40) as f32) / ((1u32 << 24) as f32)
    }

    pub fn spawn_champion(&mut self, champ: ChampionId, team: Team, pos: Vec2) -> UnitId {
        let meta = champ.meta();
        let net_id = self.alloc_net_id();
        let safe_pos = self.map.resolve_wall_collision(pos, meta.radius);
        let facing = match team {
            Team::Blue => std::f32::consts::FRAC_PI_4,
            Team::Red => -3.0 * std::f32::consts::FRAC_PI_4,
            Team::Neutral => 0.0,
        };
        let spawn_pos = match team {
            Team::Blue => self.map.blue_spawns[0],
            Team::Red => self.map.red_spawns[0],
            Team::Neutral => safe_pos,
        };
        let stats = StatBlock::compute(&meta.base_stats, &StatModifiers::default());
        let in_bush = self.map.bush_at_world(safe_pos);

        self.units.insert(Unit {
            net_id,
            team,
            kind: UnitKind::Champion(champ),
            pos: safe_pos,
            vel: Vec2::ZERO,
            height: 0.0,
            facing,
            radius: meta.radius,
            base_stats: meta.base_stats,
            stats,
            hp: stats.max_hp,
            mana: stats.max_mana,
            shields: ShieldPool::default(),
            buffs: BuffContainer::default(),
            status: StatusFlags::default(),
            primary_cc: None,
            spells: SpellBook::default(),
            alive: true,
            respawn_timer: 0.0,
            spawn_pos,
            time_since_damaged: 10.0,
            hit_flash_timer: 0.0,
            kills: 0,
            deaths: 0,
            rick_stacks: 0,
            rick_r_executes: 0,
            in_bush,
            anim_time: 0.0,
            anim_state: AnimState::Idle,
            path: Vec::with_capacity(32),
            path_index: 0,
            forced_move: None,
            forced_move_hits: Vec::with_capacity(8),
            attack_target: None,
            attack_move_dest: None,
            attack_cooldown: 0.0,
            windup_remaining: 0.0,
            windup_duration: 0.0,
            windup_target: None,
            swing_visual_timer: 0.0,
            repath_timer: 0.0,
            stuck_timer: 0.0,
            cast_state: None,
            buffered_input: None,
            structure_invulnerable: false,
            lane_wp_idx: 0,
            formation_slot: 0,
            no_hit_timer: 0.0,
            aggro_target: None,
            aggro_timer: 0.0,
            turret_ramp: 0,
            turret_heat_timer: 0.0,
            turret_reinforced: false,
            recent_hits: Vec::new(),
            recent_cc: Vec::new(),
            last_death_recap: None,
        })
    }

    pub fn spawn_dummy(&mut self, pos: Vec2) -> UnitId {
        let net_id = self.alloc_net_id();
        let radius = 0.65;
        let safe_pos = self.map.resolve_wall_collision(pos, radius);
        let base_stats = BaseStats {
            max_hp: 2000.0,
            hp_regen: 0.0,
            max_mana: 0.0,
            mana_regen: 0.0,
            ad: 0.0,
            ap: 0.0,
            armor: 40.0,
            mr: 40.0,
            attack_speed: 0.5,
            attack_windup: 0.3,
            attack_range: 1.5,
            move_speed: 0.0,
            crit_chance: 0.0,
        };
        let stats = StatBlock::compute(&base_stats, &StatModifiers::default());
        self.units.insert(Unit {
            net_id,
            team: Team::Neutral,
            kind: UnitKind::Dummy,
            pos: safe_pos,
            vel: Vec2::ZERO,
            height: 0.0,
            facing: -3.0 * std::f32::consts::FRAC_PI_4,
            radius,
            base_stats,
            stats,
            hp: stats.max_hp,
            mana: 0.0,
            shields: ShieldPool::default(),
            buffs: BuffContainer::default(),
            status: StatusFlags::default(),
            primary_cc: None,
            spells: SpellBook::default(),
            alive: true,
            respawn_timer: 0.0,
            spawn_pos: safe_pos,
            time_since_damaged: 10.0,
            hit_flash_timer: 0.0,
            kills: 0,
            deaths: 0,
            rick_stacks: 0,
            rick_r_executes: 0,
            in_bush: self.map.bush_at_world(safe_pos),
            anim_time: 0.0,
            anim_state: AnimState::Idle,
            path: Vec::new(),
            path_index: 0,
            forced_move: None,
            forced_move_hits: Vec::new(),
            attack_target: None,
            attack_move_dest: None,
            attack_cooldown: 0.0,
            windup_remaining: 0.0,
            windup_duration: 0.0,
            windup_target: None,
            swing_visual_timer: 0.0,
            repath_timer: 0.0,
            stuck_timer: 0.0,
            cast_state: None,
            buffered_input: None,
            structure_invulnerable: false,
            lane_wp_idx: 0,
            formation_slot: 0,
            no_hit_timer: 0.0,
            aggro_target: None,
            aggro_timer: 0.0,
            turret_ramp: 0,
            turret_heat_timer: 0.0,
            turret_reinforced: false,
            recent_hits: Vec::new(),
            recent_cc: Vec::new(),
            last_death_recap: None,
        })
    }

    pub fn set_champion(&mut self, id: UnitId, champ: ChampionId) {
        if let Some(u) = self.units.get_mut(id) {
            let meta = champ.meta();
            u.kind = UnitKind::Champion(champ);
            u.radius = meta.radius;
            u.base_stats = meta.base_stats;
            u.buffs.clear();
            u.shields.clear();
            u.spells = SpellBook::default();
            u.cast_state = None;
            u.buffered_input = None;
            u.forced_move = None;
            u.reset_attack_timer();
            u.recompute_stats();
            u.hp = u.stats.max_hp;
            u.mana = u.stats.max_mana;
            u.alive = true;
            u.respawn_timer = 0.0;
            u.pos = self.map.resolve_wall_collision(u.pos, u.radius);
        }
    }

    /// Ends the match with `team` surrendering: the enemy team wins. Call right
    /// after `step` so the `MatchEnded` event ships with that tick's events.
    pub fn surrender(&mut self, team: Team) {
        if self.winner.is_none() {
            let winner = team.enemy();
            self.winner = Some(winner);
            self.events.push(SimEvent::MatchEnded { winner });
        }
    }

    /// Overwatch-style swap rule: only while dead, or alive on your own fountain
    /// (spawn area). Never out on the lane.
    pub fn can_swap_champion(&self, id: UnitId) -> bool {
        self.units
            .get(id)
            .is_some_and(|u| u.kind.is_champion() && (!u.alive || self.map.on_own_fountain(u.team, u.pos)))
    }

    /// Mid-match champion swap for online play: unlike [`Self::set_champion`]
    /// (sandbox, full reset) this keeps the unit's HP/mana percentages, and a dead
    /// unit stays dead with its respawn timer, so swapping never heals or revives.
    pub fn swap_champion_keep_state(&mut self, id: UnitId, champ: ChampionId) {
        let Some(u) = self.units.get(id) else { return };
        if !u.kind.is_champion() {
            return;
        }
        let hp_pct = (u.hp / u.stats.max_hp.max(1.0)).clamp(0.0, 1.0);
        let mana_pct = (u.mana / u.stats.max_mana.max(1.0)).clamp(0.0, 1.0);
        let (alive, respawn_timer) = (u.alive, u.respawn_timer);
        self.set_champion(id, champ);
        if let Some(u) = self.units.get_mut(id) {
            u.hp = if alive { (u.stats.max_hp * hp_pct).max(1.0) } else { 0.0 };
            u.mana = u.stats.max_mana * mana_pct;
            u.alive = alive;
            u.respawn_timer = respawn_timer;
        }
    }

    pub fn find_by_net_id(&self, net_id: u32) -> Option<UnitId> {
        self.units
            .iter()
            .find(|(_, u)| u.net_id == net_id)
            .map(|(id, _)| id)
    }

    pub fn remove_unit(&mut self, id: UnitId) {
        self.units.remove(id);
    }

    // =========================================================================
    // PLAYER ORDERS (Move, Stop, AttackUnit, AttackMove, CastSpell)
    // =========================================================================

    pub fn order_move(&mut self, id: UnitId, target: Vec2) -> bool {
        let Some(unit) = self.units.get_mut(id) else {
            return false;
        };
        if !unit.alive {
            return false;
        }
        // Moving cancels chase, attack-move, post-attack swing AND pre-fire windup (LoL orb-walking!)
        unit.attack_target = None;
        unit.attack_move_dest = None;
        unit.windup_remaining = 0.0;
        unit.windup_target = None;
        unit.swing_visual_timer = 0.0;

        let start = unit.pos;
        let my_r = unit.radius;
        // Fast O(1) steering when direct line-of-sight is clear (makes RMB drag feel buttery smooth!)
        let mut ok = if self.map.is_world_walkable(target) && has_line_of_sight(&self.map, start, target)
        {
            unit.path.clear();
            if start.distance_squared(target) > 0.01 {
                unit.path.push(target);
            }
            unit.path_index = 0;
            !unit.path.is_empty()
        } else {
            let mut path = std::mem::take(&mut unit.path);
            let found = self.pathfinder.find_path(&self.map, start, target, &mut path);
            unit.path = path;
            unit.path_index = 0;
            found
        };

        // Clamp final waypoint to a wall-safe reachable point so clicking outside the map
        // walks cleanly to the bridge edge and stops instead of running into the parapet forever!
        if ok {
            if let Some(last) = unit.path.last_mut() {
                *last = self.map.resolve_wall_collision(*last, my_r);
            }
            if unit.path.len() == 1 && start.distance_squared(unit.path[0]) <= 0.025 {
                unit.path.clear();
                ok = false;
            }
        }

        if ok && unit.status.can_move() && unit.forced_move.is_none() && unit.cast_state.is_none() {
            let dir = unit.path[0] - unit.pos;
            if dir.length_squared() > 1e-6 {
                unit.facing = dir.y.atan2(dir.x);
            }
        }
        ok
    }

    pub fn order_stop(&mut self, id: UnitId) {
        if let Some(u) = self.units.get_mut(id) {
            u.path.clear();
            u.path_index = 0;
            u.vel = Vec2::ZERO;
            u.attack_target = None;
            u.attack_move_dest = None;
            u.windup_remaining = 0.0;
            u.windup_target = None;
            u.swing_visual_timer = 0.0;
        }
    }

    pub fn order_attack_unit(&mut self, id: UnitId, target: UnitId) -> bool {
        let Some(u) = self.units.get(id) else { return false };
        let Some(t) = self.units.get(target) else { return false };
        if !u.alive || !t.alive || id == target || t.team == u.team || t.structure_invulnerable {
            return false;
        }
        if let Some(me) = self.units.get_mut(id) {
            me.attack_target = Some(target);
            me.attack_move_dest = None;
            me.repath_timer = 0.0;
        }
        true
    }

    pub fn order_attack_move(&mut self, id: UnitId, dest: Vec2) -> bool {
        self.order_attack_move_with_mode(id, dest, true)
    }

    pub fn order_attack_move_with_mode(&mut self, id: UnitId, dest: Vec2, on_cursor: bool) -> bool {
        let ok = self.order_move(id, dest);
        if let Some(u) = self.units.get_mut(id) {
            u.attack_move_dest = Some((dest, on_cursor));
        }
        ok
    }

    /// Requests a spell cast; if currently casting/dashing or within 180ms of cooldown,
    /// stores it in `buffered_input` so combos feel ultra-crisp like LoL!
    pub fn order_cast_spell(
        &mut self,
        id: UnitId,
        slot: SpellSlot,
        target_pos: Vec2,
        target_unit: Option<UnitId>,
    ) -> bool {
        let Some(u) = self.units.get(id) else { return false };
        if !u.alive {
            return false;
        }
        let UnitKind::Champion(champ) = u.kind else {
            return false;
        };
        let spec = &champ.spell_specs()[slot.index()];
        let slot_state = u.spells.slots[slot.index()];
        let cur_mana = u.mana;
        let busy = u.cast_state.is_some() || u.forced_move.is_some();
        let status = u.status;

        let is_recast = self.is_slot_recast_valid(id, slot);
        if slot_state.recast_timer > 0.0 && !is_recast {
            if let Some(me) = self.units.get_mut(id) {
                me.spells.slots[slot.index()].recast_timer = 0.0;
                me.spells.slots[slot.index()].recast_target = None;
            }
        }
        // If Q2 recast window is active but marked target is out of range (Lee Sin Q2 rule),
        // reject without consuming the mark so walking back into range still allows recasting!
        if is_recast && !self.is_slot_recast_in_range(id, champ, slot) {
            return false;
        }
        // Strict target validation for point-and-click / shield spells (NEVER waste CD/mana on air!)
        if !is_recast && !self.is_spell_target_valid(id, spec, target_unit) {
            return false;
        }

        let cd_ready = is_recast || slot_state.cooldown <= 0.0;
        let cd_almost_ready = !is_recast && slot_state.cooldown <= INPUT_BUFFER_WINDOW;
        let mana_ok = is_recast || cur_mana >= spec.mana_cost;
        let is_movement = spec.is_movement || (champ == ChampionId::Mongo && slot == SpellSlot::Q && is_recast);
        let can_cleanse_cc = champ == ChampionId::Pathovic && slot == SpellSlot::R;

        let can_cast_now =
            cd_ready && mana_ok && !busy && (can_cleanse_cc || status.can_cast_spell(is_movement));

        if !can_cast_now {
            // Buffer the cast if busy or just shy of cooldown
            if mana_ok && (busy || cd_almost_ready || !status.can_cast_spell(is_movement)) {
                if let Some(me) = self.units.get_mut(id) {
                    me.buffered_input = Some(BufferedInput {
                        slot,
                        target_pos,
                        target_unit,
                        remaining: INPUT_BUFFER_WINDOW,
                    });
                }
            }
            return false;
        }

        self.start_spell_cast(id, champ, slot, target_pos, target_unit);
        true
    }

    fn start_spell_cast(
        &mut self,
        id: UnitId,
        champ: ChampionId,
        slot: SpellSlot,
        target_pos: Vec2,
        target_unit: Option<UnitId>,
    ) {
        let spec = &champ.spell_specs()[slot.index()];
        let valid_recast = self.is_slot_recast_valid(id, slot);
        if valid_recast && !self.is_slot_recast_in_range(id, champ, slot) {
            return;
        }
        if !valid_recast && !self.is_spell_target_valid(id, spec, target_unit) {
            return;
        }
        let (is_recast, cast_time) = {
            let cd_mult = self.rules.cooldown_mult.max(0.05);
            let Some(u) = self.units.get_mut(id) else { return };
            let is_recast = valid_recast;
            if !is_recast {
                u.spells.slots[slot.index()].recast_timer = 0.0;
                u.spells.slots[slot.index()].recast_target = None;
                u.mana = (u.mana - spec.mana_cost).max(0.0);
                let eff_cd = u.stats.effective_cooldown(spec.base_cd) * cd_mult;
                u.spells.slots[slot.index()].cooldown = eff_cd;
                u.spells.slots[slot.index()].max_cooldown = eff_cd;
            }
            // Instant turn toward target on cast (except self-cast buffs like Walldo Q/W or Kitena Q)
            if spec.range > 0.0 {
                let aim = target_unit
                    .and_then(|tid| Some(tid))
                    .map(|_| target_pos)
                    .unwrap_or(target_pos);
                let dir = aim - u.pos;
                if dir.length_squared() > 1e-5 {
                    u.facing = dir.y.atan2(dir.x);
                }
            }
            let ct = if is_recast { 0.0 } else { spec.cast_time };
            if ct > 0.0 {
                // Save destination so Post-Cast Resume continues smoothly after cast_time!
                let resume_move = u.path.last().copied();
                u.path.clear();
                u.path_index = 0;
                u.windup_remaining = 0.0;
                u.windup_target = None;
                u.cast_state = Some(CastState {
                    slot,
                    target_pos,
                    target_unit,
                    remaining: ct,
                    duration: ct,
                    resume_move,
                });
            }
            (is_recast, ct)
        };

        let _ = is_recast;
        if cast_time <= 0.0 {
            execute_spell(self, id, champ, slot, target_pos, target_unit);
        }
    }

    // =========================================================================
    // COMBAT PRIMITIVES (called by Champion Kits & Basic Attacks)
    // =========================================================================

    pub fn queue_damage(&mut self, req: DamageRequest) {
        self.damage_queue.push(req);
    }

    pub fn queue_heal(&mut self, req: HealRequest) {
        self.heal_queue.push(req);
    }

    pub fn apply_cc_or_buff(
        &mut self,
        target: UnitId,
        kind: BuffKind,
        source: Option<UnitId>,
        duration: f32,
        stacks: u8,
        max_stacks: u8,
        value: f32,
    ) {
        let Some(u) = self.units.get_mut(target) else { return };
        if !u.alive || u.kind.is_structure() {
            return;
        }
        let is_cc = matches!(
            kind,
            BuffKind::Stun | BuffKind::Root | BuffKind::Silence | BuffKind::Slow | BuffKind::Airborne
        );
        if is_cc && u.status.contains(StatusFlags::UNSTOPPABLE) {
            return;
        }
        let tenacity = u.stats.tenacity;
        let pos = u.pos;
        let net_id = u.net_id;
        let already_had = u.buffs.has(kind);
        u.buffs
            .apply(kind, source, duration, stacks, max_stacks, value, tenacity);

        // Hard CC interrupts active spell cast windup & attack windup
        if matches!(kind, BuffKind::Stun | BuffKind::Airborne | BuffKind::Silence) {
            u.cast_state = None;
        }
        if matches!(kind, BuffKind::Stun | BuffKind::Airborne) {
            u.windup_remaining = 0.0;
            u.windup_target = None;
        }
        if !already_had
            && matches!(
                kind,
                BuffKind::Stun | BuffKind::Airborne | BuffKind::Root | BuffKind::Silence | BuffKind::Taunt
            )
            && u.kind.is_champion()
        {
            let eff_dur = if matches!(kind, BuffKind::Airborne) {
                duration
            } else {
                (duration * (1.0 - tenacity.clamp(0.0, 0.7))).max(0.15)
            };
            u.recent_cc.push((self.tick, eff_dur));
            let min_tick = self.tick.saturating_sub(crate::TICK_RATE as u64 * 12);
            u.recent_cc.retain(|&(tk, _)| tk >= min_tick);
        }

        let popup = match kind {
            BuffKind::Stun => Some(StatusPopupKind::Stun),
            BuffKind::Root => Some(StatusPopupKind::Root),
            BuffKind::Airborne => Some(StatusPopupKind::Airborne),
            BuffKind::Silence => Some(StatusPopupKind::Silence),
            BuffKind::Taunt => Some(StatusPopupKind::Taunt),
            BuffKind::MongoQMark => Some(StatusPopupKind::Marked),
            _ => None,
        };
        if !already_had {
            if let Some(pk) = popup {
                self.events.push(SimEvent::StatusApplied {
                    target_net_id: net_id,
                    pos,
                    kind: pk,
                });
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn_linear_projectile(
        &mut self,
        owner: UnitId,
        pos: Vec2,
        dir: Vec2,
        speed: f32,
        max_range: f32,
        radius: f32,
        filter: ProjectileHitFilter,
        visual: ProjectileVisual,
        effect: ProjectileEffect,
        group_id: u32,
        pierce_left: u8,
    ) -> ProjectileId {
        let team = self.units.get(owner).map_or(Team::Neutral, |u| u.team);
        let net_id = self.alloc_net_id();
        self.projectiles.insert(Projectile {
            net_id,
            owner,
            team,
            pos,
            speed,
            radius,
            kind: ProjectileKind::Linear {
                dir: dir.normalize_or_zero(),
                max_range,
                traveled: 0.0,
            },
            filter,
            visual,
            effect,
            group_id,
            pierce_left,
            hit_targets: Vec::with_capacity(4),
        })
    }

    pub fn spawn_homing_projectile(
        &mut self,
        owner: UnitId,
        target: UnitId,
        pos: Vec2,
        speed: f32,
        visual: ProjectileVisual,
        effect: ProjectileEffect,
    ) -> ProjectileId {
        let team = self.units.get(owner).map_or(Team::Neutral, |u| u.team);
        let net_id = self.alloc_net_id();
        self.projectiles.insert(Projectile {
            net_id,
            owner,
            team,
            pos,
            speed,
            radius: 0.28,
            kind: ProjectileKind::Homing { target },
            filter: ProjectileHitFilter::Enemies,
            visual,
            effect,
            group_id: 0,
            pierce_left: 0,
            hit_targets: Vec::new(),
        })
    }

    pub fn query_enemies_in_radius(&mut self, center: Vec2, radius: f32, my_team: Team) -> Vec<UnitId> {
        self.spatial.query_radius(center, radius, &mut self.query_scratch);
        let mut out = Vec::with_capacity(self.query_scratch.len());
        for &id in &self.query_scratch {
            if let Some(u) = self.units.get(id) {
                if u.alive
                    && u.team != my_team
                    && !u.structure_invulnerable
                    && !u.status.contains(StatusFlags::UNTARGETABLE)
                {
                    out.push(id);
                }
            }
        }
        out
    }

    // =========================================================================
    // MAIN 60 HZ DETERMINISTIC SIMULATION TICK
    // =========================================================================

    pub fn step(&mut self, dt: f32) {
        self.tick += 1;
        self.events.clear();

        if self.winner.is_some() {
            return;
        }

        // 0. Rebuild spatial hash, update team vision (20 Hz) & structure invulnerability chain
        self.rebuild_spatial_hash();
        if self.tick == 1 || self.tick % 3 == 0 {
            self.vision.recompute(&self.map, &self.units);
        }
        self.update_structure_invulnerability();

        // 1. Spawners & MOBA AI (Waves, Minions, Turrets, Health Relics & Bots)
        if self.enable_waves {
            self.step_minion_spawner(dt);
        }
        self.step_health_relics(dt);
        self.step_turrets_ai();
        self.step_minions_ai();
        if self.sparring_ai {
            self.step_sparring_ai();
        }

        // 2. Tick timers, buffs, shields, regen, Walldo passive, respawn & stat recomputation
        self.step_units_timers_and_stats(dt);

        // 3. Process spell cast windups and buffered inputs
        self.step_casts_and_buffers(dt);

        // 4. Process forced movement (Dashes, Leaps, Knockbacks) with wall/unit collision
        self.step_forced_moves(dt);

        // 5. Process basic attacks (Attack-Move, Chase, Windup -> Fire -> Orb-walking)
        self.step_basic_attacks(dt);

        // 6. Advance normal path movement + unit separation + wall constraints
        self.step_normal_movement(dt);

        // 7. Advance projectiles & AoE zones
        self.rebuild_spatial_hash();
        self.step_projectiles(dt);
        self.step_zones(dt);

        // 8. Resolve queued damage & heals deterministically (Call for Help, Anti-Backdoor, Victory)
        self.flush_combat_queues();

        // 9. Prune permanently dead minions (champions & inhibitors respawn) and stale recast windows
        self.units
            .retain(|_, u| u.alive || !u.kind.is_minion());
        self.prune_invalid_recasts();

        // 10. Update animation state & visual heights
        self.update_anim_states();
    }

    fn is_spell_target_valid(
        &self,
        caster: UnitId,
        spec: &SpellSpec,
        target_unit: Option<UnitId>,
    ) -> bool {
        let Some(u) = self.units.get(caster) else {
            return false;
        };
        match spec.target_rule {
            SpellTargetRule::Free => true,
            SpellTargetRule::AllyUnitOrSelf => {
                let Some(tid) = target_unit else {
                    return false;
                };
                if tid == caster {
                    return true;
                }
                self.units.get(tid).is_some_and(|t| {
                    t.alive
                        && t.team == u.team
                        && !t.kind.is_structure()
                        && u.pos.distance(t.pos) <= spec.range + u.radius + t.radius
                })
            }
            SpellTargetRule::AllyChampionOrSelf => {
                let Some(tid) = target_unit else {
                    return false;
                };
                if tid == caster {
                    return true;
                }
                self.units.get(tid).is_some_and(|t| {
                    t.alive
                        && t.team == u.team
                        && t.kind.is_champion()
                        && u.pos.distance(t.pos) <= spec.range + u.radius + t.radius
                })
            }
            SpellTargetRule::EnemyChampion => {
                let Some(tid) = target_unit else {
                    return false;
                };
                self.units.get(tid).is_some_and(|t| {
                    t.alive
                        && t.team != u.team
                        && (t.kind.is_champion() || t.kind == UnitKind::Dummy)
                        && !t.status.contains(StatusFlags::UNTARGETABLE)
                        && u.pos.distance(t.pos) <= spec.range + u.radius + t.radius
                })
            }
            SpellTargetRule::EnemyUnit => {
                let Some(tid) = target_unit else {
                    return false;
                };
                self.units.get(tid).is_some_and(|t| {
                    t.alive
                        && t.team != u.team
                        && t.team != Team::Neutral
                        && !t.kind.is_structure()
                        && !t.status.contains(StatusFlags::UNTARGETABLE)
                        && u.pos.distance(t.pos) <= spec.range + u.radius + t.radius
                })
            }
        }
    }

    fn is_slot_recast_valid(&self, caster: UnitId, slot: SpellSlot) -> bool {
        let Some(u) = self.units.get(caster) else {
            return false;
        };
        let st = u.spells.slots[slot.index()];
        if st.recast_timer <= 0.0 {
            return false;
        }
        match st.recast_target {
            Some(tid) => self.units.get(tid).is_some_and(|t| {
                t.alive && t.buffs.find_by_source(BuffKind::MongoQMark, caster)
            }),
            None => true,
        }
    }

    fn is_slot_recast_in_range(&self, caster: UnitId, champ: ChampionId, slot: SpellSlot) -> bool {
        let Some(u) = self.units.get(caster) else {
            return false;
        };
        if champ == ChampionId::Mongo && slot == SpellSlot::Q {
            if let Some(tid) = u.spells.slots[slot.index()].recast_target {
                return self.units.get(tid).is_some_and(|t| {
                    t.alive && u.pos.distance(t.pos) <= crate::champions::mongo::Q2_RECAST_RANGE
                });
            }
        }
        true
    }

    /// Immediately clears any targeted recast window (such as Mongo Q2) the instant the marked
    /// target dies or loses the mark, so players never see a stale RECAST or get a free Q1!
    fn prune_invalid_recasts(&mut self) {
        self.recast_clear_scratch.clear();
        for (id, u) in &self.units {
            for (idx, st) in u.spells.slots.iter().enumerate() {
                if st.recast_timer > 0.0 {
                    if let Some(tid) = st.recast_target {
                        let valid = self.units.get(tid).is_some_and(|t| {
                            t.alive && t.buffs.find_by_source(BuffKind::MongoQMark, id)
                        });
                        if !valid {
                            self.recast_clear_scratch.push((id, idx));
                        }
                    }
                }
            }
        }
        for i in 0..self.recast_clear_scratch.len() {
            let (id, idx) = self.recast_clear_scratch[i];
            if let Some(u) = self.units.get_mut(id) {
                u.spells.slots[idx].recast_timer = 0.0;
                u.spells.slots[idx].recast_target = None;
            }
        }
    }

    fn rebuild_spatial_hash(&mut self) {
        self.spatial.clear();
        for (id, u) in &self.units {
            if u.alive {
                self.spatial.insert(id, u.pos, u.radius);
            }
        }
    }

    fn step_units_timers_and_stats(&mut self, dt: f32) {
        // Pre-count low-HP living champions (< 45% HP) per team for Sorora's Feline Instinct passive (0 heap allocs!)
        let mut low_hp_champs = [0u8; 3];
        for (_, u) in &self.units {
            if u.alive && u.kind.is_champion() && u.hp < u.stats.max_hp * 0.45 {
                let ti = match u.team {
                    Team::Blue => 0,
                    Team::Red => 1,
                    Team::Neutral => 2,
                };
                low_hp_champs[ti] = low_hp_champs[ti].saturating_add(1);
            }
        }

        self.unit_ids_scratch.clear();
        self.unit_ids_scratch.extend(self.units.keys());
        for i in 0..self.unit_ids_scratch.len() {
            let id = self.unit_ids_scratch[i];
            let Some(u) = self.units.get_mut(id) else { continue };
            u.anim_time += dt;
            if u.hit_flash_timer > 0.0 {
                u.hit_flash_timer = (u.hit_flash_timer - dt).max(0.0);
            }

            if !u.alive {
                u.vel = Vec2::ZERO;
                let can_respawn = u.kind.is_champion() || u.kind == UnitKind::Inhibitor;
                if can_respawn && u.respawn_timer > 0.0 {
                    u.respawn_timer -= dt;
                    if u.respawn_timer <= 0.0 {
                        u.alive = true;
                        u.respawn_timer = 0.0;
                        if !u.kind.is_structure() {
                            u.pos = self.map.resolve_wall_collision(u.spawn_pos, u.radius);
                        }
                        u.height = 0.0;
                        u.buffs.clear();
                        u.shields.clear();
                        u.recent_hits.clear();
                        u.recent_cc.clear();
                        u.last_death_recap = None;
                        u.forced_move = None;
                        u.cast_state = None;
                        u.attack_target = None;
                        u.recompute_stats();
                        u.hp = u.stats.max_hp;
                        u.mana = u.stats.max_mana;
                    }
                }
                continue;
            }

            u.time_since_damaged += dt;
            if u.aggro_timer > 0.0 {
                u.aggro_timer -= dt;
                if u.aggro_timer <= 0.0 {
                    u.aggro_target = None;
                }
            }
            if u.turret_heat_timer > 0.0 {
                u.turret_heat_timer -= dt;
                if u.turret_heat_timer <= 0.0 {
                    u.turret_heat_timer = 0.0;
                    u.turret_ramp = 0;
                }
            }
            u.buffs.tick(dt);
            u.shields.tick(dt);
            u.spells.tick(dt);
            if u.attack_cooldown > 0.0 {
                u.attack_cooldown = (u.attack_cooldown - dt).max(0.0);
            }
            if u.swing_visual_timer > 0.0 {
                u.swing_visual_timer = (u.swing_visual_timer - dt).max(0.0);
            }
            if u.repath_timer > 0.0 {
                u.repath_timer = (u.repath_timer - dt).max(0.0);
            }
            if let Some(buf) = &mut u.buffered_input {
                buf.remaining -= dt;
                if buf.remaining <= 0.0 {
                    u.buffered_input = None;
                }
            }

            // Recompute stats from active buffs
            u.recompute_stats();

            // Sync HUD passive stack counter
            match u.kind {
                UnitKind::Champion(ChampionId::Mongo) => {
                    u.spells.passive_stacks = u.buffs.stacks(BuffKind::MongoFlurry);
                }
                UnitKind::Champion(ChampionId::Kitena) => {
                    u.spells.passive_stacks = u.buffs.stacks(BuffKind::KitenaFocusStacks);
                }
                UnitKind::Champion(ChampionId::Walldo) => {
                    // Walldo Passive: automatic 10% Max HP shield after 7s out of combat damage
                    if u.time_since_damaged >= 7.0 && u.spells.passive_cd <= 0.0 {
                        let sh = u.stats.max_hp * 0.10;
                        u.shields.add(ShieldKind::All, sh, 4.5);
                        u.spells.passive_cd = 10.0;
                        u.spells.passive_max_cd = 10.0;
                    }
                }
                UnitKind::Champion(ChampionId::Sorora) => {
                    // Sorora Passive (Feline Instinct): +25% Move Speed whenever an allied champion is below 45% HP!
                    let ti = match u.team {
                        Team::Blue => 0,
                        Team::Red => 1,
                        Team::Neutral => 2,
                    };
                    let self_low = u.hp < u.stats.max_hp * 0.45;
                    let ally_low = low_hp_champs[ti] > u8::from(self_low);
                    if ally_low {
                        u.buffs.apply(BuffKind::SororaSprint, Some(id), 0.30, 1, 1, 0.25, 0.0);
                        u.recompute_stats();
                        u.spells.passive_stacks = 1;
                    } else {
                        u.spells.passive_stacks = u8::from(u.buffs.has(BuffKind::SororaRejuv));
                    }
                }
                UnitKind::Champion(ChampionId::Pathovic) => {
                    // Pat'hovic Passive (Unstoppable Grit): scales HP regen with missing HP (Dr. Mundo style!)
                    let missing_frac = ((u.stats.max_hp - u.hp) / u.stats.max_hp.max(1.0)).clamp(0.0, 1.0);
                    let bonus_regen = missing_frac * u.stats.max_hp * 0.024;
                    u.hp = (u.hp + bonus_regen * dt).min(u.stats.max_hp);
                    u.spells.passive_stacks = (missing_frac * 100.0).round() as u8;
                }
                UnitKind::Dummy => {
                    // Practice dummies regenerate back to 100% after 3s out of combat
                    if u.time_since_damaged >= 3.0 && u.hp < u.stats.max_hp {
                        u.hp = u.stats.max_hp;
                    }
                }
                _ => {}
            }

            // Base HP/Mana regen + rapid Fountain healing on home fountain!
            let on_own_fountain = self.map.on_own_fountain(u.team, u.pos);
            let hp_rate = if on_own_fountain {
                u.stats.max_hp * 0.18
            } else {
                u.stats.hp_regen
            };
            let mana_rate = if on_own_fountain {
                u.stats.max_mana * 0.25
            } else {
                u.stats.mana_regen
            };
            u.hp = (u.hp + hp_rate * dt).min(u.stats.max_hp);
            u.mana = (u.mana + mana_rate * dt).min(u.stats.max_mana);
        }
    }

    fn step_casts_and_buffers(&mut self, dt: f32) {
        self.unit_ids_scratch.clear();
        self.unit_ids_scratch.extend(self.units.keys());
        for i in 0..self.unit_ids_scratch.len() {
            let id = self.unit_ids_scratch[i];
            let mut completed: Option<(ChampionId, SpellSlot, Vec2, Option<UnitId>, Option<Vec2>)> =
                None;
            if let Some(u) = self.units.get_mut(id) {
                if !u.alive {
                    u.cast_state = None;
                    continue;
                }
                if let Some(cs) = &mut u.cast_state {
                    cs.remaining -= dt;
                    if cs.remaining <= 0.0 {
                        if let UnitKind::Champion(champ) = u.kind {
                            completed = Some((
                                champ,
                                cs.slot,
                                cs.target_pos,
                                cs.target_unit,
                                cs.resume_move,
                            ));
                        }
                        u.cast_state = None;
                    }
                }
            }

            if let Some((champ, slot, target_pos, target_unit, resume_move)) = completed {
                execute_spell(self, id, champ, slot, target_pos, target_unit);
                // Post-Cast Resume: if the spell wasn't a dash and player had a destination, keep walking!
                if let Some(dest) = resume_move {
                    let can_resume = self.units.get(id).is_some_and(|u| {
                        u.alive
                            && u.forced_move.is_none()
                            && u.attack_target.is_none()
                            && u.path.is_empty()
                    });
                    if can_resume {
                        self.order_move(id, dest);
                    }
                }
            }

            // Flush buffered input as soon as the unit becomes free
            let buffered = self.units.get(id).and_then(|u| {
                if u.alive && u.cast_state.is_none() && u.forced_move.is_none() {
                    u.buffered_input
                } else {
                    None
                }
            });
            if let Some(buf) = buffered {
                if self.order_cast_spell(id, buf.slot, buf.target_pos, buf.target_unit) {
                    if let Some(u) = self.units.get_mut(id) {
                        u.buffered_input = None;
                    }
                }
            }
        }
    }

}

mod ai;
mod combat;
mod movement;
#[cfg(test)]
mod tests;
