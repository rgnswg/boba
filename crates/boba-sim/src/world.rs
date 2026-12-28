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

const WAVE_FIRST_SPAWN_SECS: f32 = 4.0;
const WAVE_INTERVAL_SECS: f32 = 22.0;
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

    /// Resets basic attack timer immediately (e.g. Valkor Q auto-attack reset).
    pub fn reset_attack_timer(&mut self) {
        self.attack_cooldown = 0.0;
        self.windup_remaining = 0.0;
        self.windup_target = None;
        self.swing_visual_timer = 0.0;
    }

    pub fn recompute_stats(&mut self) {
        let (mut status, mods, primary_cc) = self.buffs.evaluate();
        if let UnitKind::Champion(c) = self.kind {
            if c.meta().ghosted_passive {
                status.insert(StatusFlags::GHOSTED);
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
            map,
            units: SlotMap::with_capacity_and_key(128),
            projectiles: SlotMap::with_capacity_and_key(160),
            zones: SlotMap::with_capacity_and_key(32),
            events: Vec::with_capacity(64),
            vision,
            relics: Vec::with_capacity(4),
            enable_waves: false,
            wave_timer: WAVE_FIRST_SPAWN_SECS,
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
        world.spawn_champion(ChampionId::Valkor, Team::Blue, Vec2::new(-18.0, -14.0));
        world.spawn_champion(ChampionId::Sylva, Team::Blue, Vec2::new(-14.0, -18.0));

        // Enemy champions on Red side of center
        world.spawn_champion(ChampionId::Valkor, Team::Red, Vec2::new(10.0, 9.0));
        world.spawn_champion(ChampionId::Sylva, Team::Red, Vec2::new(13.0, 11.0));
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

        let can_cast_now = cd_ready && mana_ok && !busy && status.can_cast_spell(is_movement);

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
            let Some(u) = self.units.get_mut(id) else { return };
            let is_recast = valid_recast;
            if !is_recast {
                u.spells.slots[slot.index()].recast_timer = 0.0;
                u.spells.slots[slot.index()].recast_target = None;
                u.mana = (u.mana - spec.mana_cost).max(0.0);
                let eff_cd = u.stats.effective_cooldown(spec.base_cd);
                u.spells.slots[slot.index()].cooldown = eff_cd;
                u.spells.slots[slot.index()].max_cooldown = eff_cd;
            }
            // Instant turn toward target on cast (except self-cast buffs like Valkor Q/W or Sylva Q)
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
        if matches!(kind, BuffKind::Stun | BuffKind::Airborne | BuffKind::Root | BuffKind::Silence)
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
            BuffKind::MongoQMark => Some(StatusPopupKind::Marked),
            _ => None,
        };
        if let Some(pk) = popup {
            self.events.push(SimEvent::StatusApplied {
                target_net_id: net_id,
                pos,
                kind: pk,
            });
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

        // 2. Tick timers, buffs, shields, regen, Valkor passive, respawn & stat recomputation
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
                UnitKind::Champion(ChampionId::Sylva) => {
                    u.spells.passive_stacks = u.buffs.stacks(BuffKind::SylvaFocusStacks);
                }
                UnitKind::Champion(ChampionId::Valkor) => {
                    // Valkor Passive: automatic 10% Max HP shield after 7s out of combat damage
                    if u.time_since_damaged >= 7.0 && u.spells.passive_cd <= 0.0 {
                        let sh = u.stats.max_hp * 0.10;
                        u.shields.add(ShieldKind::All, sh, 4.5);
                        u.spells.passive_cd = 10.0;
                        u.spells.passive_max_cd = 10.0;
                    }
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

    fn step_forced_moves(&mut self, dt: f32) {
        self.unit_ids_scratch.clear();
        self.unit_ids_scratch.extend(self.units.keys());
        for i in 0..self.unit_ids_scratch.len() {
            let id = self.unit_ids_scratch[i];
            let Some(mut fm) = self.units.get(id).and_then(|u| u.forced_move) else {
                continue;
            };
            if !self.units[id].alive {
                self.units[id].forced_move = None;
                self.units[id].height = 0.0;
                continue;
            }

            let my_radius = self.units[id].radius;

            // Homing dashes track moving targets (Mongo Q2 / W), stopping cleanly at contact edge
            if let Some(follow_id) = fm.follow_target {
                if let Some(ft) = self.units.get(follow_id) {
                    if ft.alive {
                        let away = (self.units[id].pos - ft.pos).normalize_or_zero();
                        let contact_gap = (my_radius + ft.radius) * 0.95;
                        fm.dest = ft.pos + away * contact_gap;
                    }
                }
            }

            fm.elapsed += dt;
            let cur_pos = self.units[id].pos;
            let my_team = self.units[id].team;
            let to_dest = fm.dest - cur_pos;
            let dist = to_dest.length();
            let step_dist = fm.speed * dt;

            let mut arrived = false;
            let mut hit_wall = false;
            let mut next_pos = if dist <= step_dist || fm.elapsed >= fm.duration {
                arrived = true;
                fm.dest
            } else {
                cur_pos + (to_dest / dist) * step_dist
            };

            if dist > 1e-4 && fm.kind == ForcedMoveKind::Dash {
                self.units[id].facing = to_dest.y.atan2(to_dest.x);
            }

            if !fm.can_cross_walls {
                if !self.map.is_world_walkable(next_pos) {
                    next_pos = self.map.resolve_wall_collision(cur_pos, my_radius);
                    arrived = true;
                    hit_wall = true;
                } else {
                    let resolved = self.map.resolve_wall_collision(next_pos, my_radius);
                    if resolved.distance(next_pos) > 0.12 {
                        next_pos = resolved;
                        arrived = true;
                        hit_wall = true;
                    }
                }
            } else if arrived {
                next_pos = self.map.resolve_wall_collision(next_pos, my_radius);
            }

            let t = (fm.elapsed / fm.duration.max(0.01)).clamp(0.0, 1.0);
            let height = 4.0 * fm.arc_height * t * (1.0 - t);

            if let Some(u) = self.units.get_mut(id) {
                u.vel = (next_pos - u.pos) / dt.max(1e-6);
                u.pos = next_pos;
                u.height = if arrived { 0.0 } else { height };
            }

            // Mid-flight collisions for Valkor E (stops at first enemy champion) & Mongo R bowling!
            match fm.on_complete {
                ForcedMoveArrival::ValkorECharge { hit_radius, damage } => {
                    let enemies = self.query_enemies_in_radius(next_pos, hit_radius, my_team);
                    if let Some(hit_id) = enemies.into_iter().find(|&eid| {
                        matches!(self.units[eid].kind, UnitKind::Champion(_) | UnitKind::Dummy)
                    }) {
                        self.queue_damage(DamageRequest {
                            source: id,
                            target: hit_id,
                            raw_amount: damage,
                            dmg_type: DamageType::Physical,
                            is_basic_attack: false,
                            is_crit: false,
                        });
                        self.apply_cc_or_buff(hit_id, BuffKind::Slow, Some(id), 2.0, 1, 1, 0.35);
                        arrived = true;
                    }
                }
                ForcedMoveArrival::MongoRKickTarget {
                    kicker,
                    wall_stun,
                    splash_damage,
                } => {
                    // Bowling collision with teammates of the kicked victim!
                    let kicker_team = self.units.get(kicker).map_or(Team::Neutral, |k| k.team);
                    let nearby = self.query_enemies_in_radius(next_pos, my_radius + 0.85, kicker_team);
                    for oid in nearby {
                        if oid == id {
                            continue;
                        }
                        if !self.units[id].forced_move_hits.contains(&oid) {
                            self.units[id].forced_move_hits.push(oid);
                            self.queue_damage(DamageRequest {
                                source: kicker,
                                target: oid,
                                raw_amount: splash_damage,
                                dmg_type: DamageType::Physical,
                                is_basic_attack: false,
                                is_crit: false,
                            });
                            self.apply_cc_or_buff(oid, BuffKind::Airborne, Some(kicker), 0.80, 1, 1, 0.0);
                        }
                    }

                    // Wall-Slam bonus stun!
                    if hit_wall {
                        self.queue_damage(DamageRequest {
                            source: kicker,
                            target: id,
                            raw_amount: 75.0,
                            dmg_type: DamageType::Physical,
                            is_basic_attack: false,
                            is_crit: false,
                        });
                        self.apply_cc_or_buff(id, BuffKind::Stun, Some(kicker), wall_stun, 1, 1, 0.0);
                        self.events.push(SimEvent::StatusApplied {
                            target_net_id: self.units[id].net_id,
                            pos: next_pos,
                            kind: StatusPopupKind::WallSlam,
                        });
                    }
                }
                _ => {}
            }

            if arrived {
                let is_voluntary_dash = matches!(fm.kind, ForcedMoveKind::Dash);
                let is_q2_strike =
                    matches!(fm.on_complete, ForcedMoveArrival::MongoQ2Strike { .. });
                let clear_atk_lock = if is_voluntary_dash && !is_q2_strike {
                    self.units[id].attack_target.is_some_and(|tid| {
                        self.units.get(tid).is_none_or(|t| {
                            let moved_away =
                                next_pos.distance(t.pos) > fm.start.distance(t.pos) + 0.20;
                            let out_of_range = next_pos.distance(t.pos)
                                > self.units[id].stats.attack_range
                                    + self.units[id].radius
                                    + t.radius;
                            moved_away || out_of_range
                        })
                    })
                } else {
                    false
                };
                self.units[id].forced_move = None;
                self.units[id].forced_move_hits.clear();
                self.units[id].height = 0.0;
                if clear_atk_lock {
                    self.units[id].attack_target = None;
                    self.units[id].attack_move_dest = None;
                }
                self.resolve_forced_move_arrival(id, next_pos, fm.on_complete);
            } else {
                self.units[id].forced_move = Some(fm);
            }
        }
    }

    fn resolve_forced_move_arrival(&mut self, mover: UnitId, pos: Vec2, arrival: ForcedMoveArrival) {
        match arrival {
            ForcedMoveArrival::None
            | ForcedMoveArrival::ValkorECharge { .. }
            | ForcedMoveArrival::MongoRKickTarget { .. } => {}
            ForcedMoveArrival::MongoQ2Strike { target } => {
                let Some(me) = self.units.get(mover) else { return };
                let ad = me.stats.ad;
                if let Some(t) = self.units.get_mut(target) {
                    if t.alive {
                        t.buffs.remove_kind(BuffKind::MongoQMark);
                        let missing_hp = (t.stats.max_hp - t.hp).max(0.0);
                        let dmg = 70.0 + ad * 0.65 + missing_hp * 0.10;
                        self.queue_damage(DamageRequest {
                            source: mover,
                            target,
                            raw_amount: dmg,
                            dmg_type: DamageType::Physical,
                            is_basic_attack: false,
                            is_crit: false,
                        });
                    }
                }
            }
            ForcedMoveArrival::MongoWShield { ally } => {
                if let Some(ally_id) = ally {
                    let sh = self
                        .units
                        .get(mover)
                        .map_or(100.0, |u| 105.0 + u.stats.ap * 0.5 + u.stats.max_hp * 0.06);
                    if let Some(a) = self.units.get_mut(ally_id) {
                        if a.alive {
                            a.shields.add(ShieldKind::All, sh, 2.5);
                        }
                    }
                }
            }
            ForcedMoveArrival::ValkorRSlam { radius, damage } => {
                let team = self.units.get(mover).map_or(Team::Neutral, |u| u.team);
                let victims = self.query_enemies_in_radius(pos, radius, team);
                for vid in victims {
                    self.queue_damage(DamageRequest {
                        source: mover,
                        target: vid,
                        raw_amount: damage,
                        dmg_type: DamageType::Magic,
                        is_basic_attack: false,
                        is_crit: false,
                    });
                    self.apply_cc_or_buff(vid, BuffKind::Airborne, Some(mover), 1.0, 1, 1, 0.0);
                }
                self.events.push(SimEvent::ImpactBurst {
                    pos,
                    radius,
                    visual: ZoneVisual::ValkorSlam,
                });
            }
        }
    }

    fn step_basic_attacks(&mut self, dt: f32) {
        self.unit_ids_scratch.clear();
        self.unit_ids_scratch.extend(self.units.keys());
        for i in 0..self.unit_ids_scratch.len() {
            let id = self.unit_ids_scratch[i];
            let Some(u) = self.units.get(id) else { continue };
            if !u.alive || u.forced_move.is_some() || u.cast_state.is_some() {
                continue;
            }
            if !u.status.can_basic_attack() {
                if let Some(me) = self.units.get_mut(id) {
                    me.windup_remaining = 0.0;
                    me.windup_target = None;
                }
                continue;
            }

            // 1. If currently in AttackWindup, advance timer and fire when ready!
            if u.windup_remaining > 0.0 {
                let target_id = u.windup_target;
                let is_turret = matches!(u.kind, UnitKind::Turret { .. });
                let my_pos = u.pos;
                let target_valid = target_id.is_some_and(|tid| {
                    self.units.get(tid).is_some_and(|t| {
                        let in_tether = !is_turret || t.pos.distance(my_pos) <= TURRET_RANGE + t.radius;
                        t.alive && !t.status.contains(StatusFlags::UNTARGETABLE) && in_tether
                    })
                });
                if !target_valid {
                    if let Some(me) = self.units.get_mut(id) {
                        me.windup_remaining = 0.0;
                        me.windup_target = None;
                    }
                    continue;
                }

                let mut fired = false;
                if let Some(me) = self.units.get_mut(id) {
                    me.windup_remaining -= dt;
                    if me.windup_remaining <= 0.0 {
                        me.windup_remaining = 0.0;
                        me.windup_target = None;
                        let remaining_cd = (me.stats.attack_period() - me.windup_duration).max(0.05);
                        me.attack_cooldown = remaining_cd;
                        me.swing_visual_timer = 0.16;
                        me.no_hit_timer = 0.0;
                        fired = true;
                    }
                }
                if fired {
                    if let Some(tid) = target_id {
                        self.fire_basic_attack(id, tid);
                    }
                }
                continue;
            }

            // 2. Attack-Move auto-acquisition (Attack-Move on Cursor vs Classic Nearest to Champion!)
            let mut target_id = u.attack_target;
            if target_id.is_none() {
                if let Some((dest, on_cursor)) = u.attack_move_dest {
                    let scan_r = u.stats.attack_range + 2.5;
                    let my_pos = u.pos;
                    let my_team = u.team;
                    let enemies = self.query_enemies_in_radius(my_pos, scan_r, my_team);
                    let anchor = if on_cursor { dest } else { my_pos };
                    target_id = enemies.into_iter().min_by(|&a, &b| {
                        self.units[a]
                            .pos
                            .distance_squared(anchor)
                            .total_cmp(&self.units[b].pos.distance_squared(anchor))
                    });
                    if target_id.is_some() {
                        self.units[id].attack_target = target_id;
                    }
                }
            }

            let Some(tid) = target_id else { continue };
            let Some(target) = self.units.get(tid) else {
                self.units[id].attack_target = None;
                continue;
            };
            if !target.alive
                || target.structure_invulnerable
                || target.status.contains(StatusFlags::UNTARGETABLE)
            {
                self.units[id].attack_target = None;
                continue;
            }

            let my_pos = self.units[id].pos;
            let my_kind = self.units[id].kind;
            let my_team = self.units[id].team;
            let my_slot = self.units[id].formation_slot;
            let target_pos = target.pos;
            let target_r = target.radius;
            // Unified range formula: turrets measure center-to-edge (`TURRET_RANGE + target.radius`),
            // matching `is_valid_turret_target`, Call-for-Help, and visual practice rings!
            let edge_range = if matches!(my_kind, UnitKind::Turret { .. }) {
                TURRET_RANGE + target_r
            } else {
                self.units[id].stats.attack_range + self.units[id].radius + target_r
            };
            let dist = my_pos.distance(target_pos);

            // Lane basis for structured minion concave & backline arc
            let lane_fwd = if my_team == Team::Blue {
                Vec2::new(1.0, 1.0).normalize()
            } else {
                Vec2::new(-1.0, -1.0).normalize()
            };
            let lane_perp = Vec2::new(-lane_fwd.y, lane_fwd.x);

            if dist <= edge_range {
                // In range: check if a ranged minion is crowded on top of an allied caster between shots
                let mut lateral_step: Option<Vec2> = None;
                if matches!(my_kind, UnitKind::MinionCaster | UnitKind::MinionCannon)
                    && self.units[id].attack_cooldown > 0.12
                    && self.units[id].repath_timer <= 0.0
                {
                    let crowded = self.units.iter().any(|(oid, o)| {
                        oid != id
                            && o.alive
                            && o.team == my_team
                            && matches!(o.kind, UnitKind::MinionCaster | UnitKind::MinionCannon)
                            && o.pos.distance_squared(my_pos) < (1.45_f32).powi(2)
                    });
                    if crowded {
                        // Slide softly toward our assigned backline slot (-1 / 0 / +1) while staying in range!
                        let cur_lat = my_pos.dot(lane_perp);
                        let desired_lat = (my_slot as f32) * 2.15;
                        let shift = (desired_lat - cur_lat).clamp(-1.4, 1.4);
                        let cand = my_pos + lane_perp * shift;
                        if shift.abs() > 0.18
                            && cand.distance(target_pos) <= edge_range * 0.98
                            && self.map.is_world_walkable(cand)
                        {
                            lateral_step = Some(cand);
                        }
                    }
                }

                if let Some(step_pt) = lateral_step {
                    let me = &mut self.units[id];
                    me.path.clear();
                    me.path.push(step_pt);
                    me.path_index = 0;
                    me.repath_timer = 0.28;
                } else if let Some(me) = self.units.get_mut(id) {
                    me.path.clear();
                    me.path_index = 0;
                    let dir = target_pos - me.pos;
                    if dir.length_squared() > 1e-6 {
                        me.facing = dir.y.atan2(dir.x);
                    }
                    if me.attack_cooldown <= 0.0 {
                        let windup = me.stats.windup_duration();
                        me.windup_duration = windup;
                        me.windup_remaining = windup;
                        me.windup_target = Some(tid);
                        me.no_hit_timer = 0.0;
                    }
                }
            } else {
                if my_kind.is_minion() {
                    self.units[id].no_hit_timer += dt;
                }
                if self.units[id].status.can_move() && self.units[id].repath_timer <= 0.0 {
                    // Concave surround slot for melee minions & spaced backline arc for casters!
                    let chase_goal = if my_kind.is_minion() {
                        if matches!(my_kind, UnitKind::MinionCaster | UnitKind::MinionCannon) {
                            let ideal = target_pos - lane_fwd * (edge_range * 0.86)
                                + lane_perp * (my_slot as f32 * 2.15);
                            if self.map.is_world_walkable(ideal) {
                                ideal
                            } else {
                                target_pos
                            }
                        } else {
                            // Melee concave arc around the enemy toward our base side (+/- 42 deg by slot)
                            let back_ang = (-lane_fwd).y.atan2((-lane_fwd).x);
                            let arc_ang = back_ang + (my_slot as f32) * 0.72;
                            let slot_r = (edge_range * 0.86).max(self.units[id].radius + target_r + 0.12);
                            let ideal = target_pos + Vec2::from_angle(arc_ang) * slot_r;
                            if self.map.is_world_walkable(ideal) {
                                ideal
                            } else {
                                target_pos
                            }
                        }
                    } else {
                        target_pos
                    };

                    let direct = has_line_of_sight(&self.map, my_pos, chase_goal);
                    if direct {
                        let me = &mut self.units[id];
                        me.path.clear();
                        me.path.push(chase_goal);
                        me.path_index = 0;
                        me.repath_timer = 0.10;
                    } else {
                        let mut path = std::mem::take(&mut self.units[id].path);
                        self.pathfinder
                            .find_path(&self.map, my_pos, chase_goal, &mut path);
                        let me = &mut self.units[id];
                        me.path = path;
                        me.path_index = 0;
                        me.repath_timer = 0.22;
                    }
                }
            }
        }
    }

    fn fire_basic_attack(&mut self, attacker: UnitId, target: UnitId) {
        let (mut damage, crit_chance, kind, origin, has_valkor_q, has_sylva_q, target_frosted) = {
            let Some(u) = self.units.get(attacker) else { return };
            let Some(t) = self.units.get(target) else { return };
            if !t.alive {
                return;
            }
            (
                u.stats.ad,
                u.stats.crit_chance,
                u.kind,
                u.pos,
                u.buffs.has(BuffKind::ValkorEmpowerQ),
                u.buffs.has(BuffKind::SylvaFocusActive),
                t.buffs.has(BuffKind::SylvaFrost),
            )
        };

        let is_crit = crit_chance > 0.0 && self.next_rand_f32() < crit_chance;
        if is_crit {
            damage *= 1.75;
        }

        // LoL AP-to-Structure conversion: mages deal `base_ad + max(bonus_ad, 60% AP)` to turrets/inhibs/nexus!
        if kind.is_champion() && self.units[target].kind.is_structure() {
            let u = &self.units[attacker];
            let base_ad = u.base_stats.ad;
            let bonus_ad = (u.stats.ad - base_ad).max(0.0);
            damage = base_ad + bonus_ad.max(u.stats.ap * 0.60);
        }

        // Champion-specific On-Attack / Passive hooks
        match kind {
            UnitKind::Champion(ChampionId::Mongo) => {
                if let Some(me) = self.units.get_mut(attacker) {
                    if me.buffs.consume_stack(BuffKind::MongoFlurry) {
                        me.mana = (me.mana + 18.0).min(me.stats.max_mana);
                        me.spells.passive_stacks = me.buffs.stacks(BuffKind::MongoFlurry);
                    }
                }
            }
            UnitKind::Champion(ChampionId::Sylva) => {
                if target_frosted {
                    damage *= 1.15; // Passive: +15% damage vs Frosted targets!
                }
                if has_sylva_q {
                    damage += self.units[attacker].stats.ad * 0.18;
                } else if let Some(me) = self.units.get_mut(attacker) {
                    me.buffs
                        .apply(BuffKind::SylvaFocusStacks, Some(attacker), 5.0, 1, 4, 1.0, 0.0);
                    me.spells.passive_stacks = me.buffs.stacks(BuffKind::SylvaFocusStacks);
                }
            }
            UnitKind::Champion(ChampionId::Valkor) => {
                if has_valkor_q {
                    let bonus = self.units[attacker].buffs.value(BuffKind::ValkorEmpowerQ)
                        + self.units[attacker].stats.ad * 0.35;
                    damage += bonus;
                    self.units[attacker].buffs.remove_kind(BuffKind::ValkorEmpowerQ);
                    self.apply_cc_or_buff(target, BuffKind::Stun, Some(attacker), 0.75, 1, 1, 0.0);
                }
            }
            UnitKind::Turret { is_nexus_turret } => {
                let target_kind = self.units[target].kind;
                if target_kind.is_champion() {
                    // LoL Warming Up: +40% per shot on champions (max +120% = 220%), persists across
                    // target switches during dives and cools after 5.0s without hitting a champion!
                    let r = self.units[attacker].turret_ramp.min(3);
                    self.units[attacker].turret_ramp = (r + 1).min(3);
                    self.units[attacker].turret_heat_timer = TURRET_HEAT_DECAY_SECS;
                    damage *= 1.0 + (r as f32) * 0.40;
                } else if target_kind.is_minion() {
                    // LoL calibrated % Max HP turret damage for crisp under-tower last-hitting:
                    // Melee = 45% (2 shots + 1 auto), Caster = 70% (1 auto + 1 shot + 1 auto),
                    // Cannon = 14% Outer / 11% Nexus, Super = 5%!
                    let pct = match target_kind {
                        UnitKind::MinionMelee => 0.45,
                        UnitKind::MinionCaster => 0.70,
                        UnitKind::MinionCannon => if is_nexus_turret { 0.11 } else { 0.14 },
                        UnitKind::MinionSuper => 0.05,
                        _ => 0.45,
                    };
                    let t_max_hp = self.units[target].max_hp();
                    let t_armor = self.units[target].stats.armor;
                    let mult = resistance_multiplier(t_armor).max(0.01);
                    damage = (t_max_hp * pct) / mult;
                }
            }
            _ => {}
        }

        let proj_spec = match kind {
            UnitKind::Champion(c) => c.meta().attack_projectile,
            UnitKind::Turret { .. } => Some((24.0, ProjectileVisual::TurretShot)),
            UnitKind::MinionCaster | UnitKind::MinionCannon => {
                Some((19.0, ProjectileVisual::MinionBolt))
            }
            _ => None,
        };

        if let Some((speed, visual)) = proj_spec {
            let frost_slow = if kind == UnitKind::Champion(ChampionId::Sylva) {
                0.18
            } else {
                0.0
            };
            self.spawn_homing_projectile(
                attacker,
                target,
                origin,
                speed,
                visual,
                ProjectileEffect::BasicAttack {
                    damage,
                    is_crit,
                    frost_slow,
                },
            );
        } else {
            // Instant melee impact
            self.queue_damage(DamageRequest {
                source: attacker,
                target,
                raw_amount: damage,
                dmg_type: DamageType::Physical,
                is_basic_attack: true,
                is_crit,
            });
        }
    }

    fn step_normal_movement(&mut self, dt: f32) {
        // 1. Solid LoL-style movement using dual-radius (`pathing_radius` for bodyblock so minions
        //    leave crisp walkable gaps while champions remain 100% solid and never get pushed!)
        self.rebuild_spatial_hash();
        self.unit_ids_scratch.clear();
        self.unit_ids_scratch.extend(self.units.keys());
        self.next_states_scratch.clear();

        // LoL-calibrated bodyblock distance:
        // - Champion vs Champion / Structure: full solid radius (zero visual clipping, tactical bodyblock)
        // - Champion vs Minion: LoL ~58% champion pathing footprint + slim minion radius so waves never
        //   feel like brick walls while still preserving physical presence & Ghosted value!
        let body_dist = |a: &Unit, b: &Unit| -> f32 {
            if a.kind.is_champion() && b.kind.is_minion() {
                a.radius * 0.58 + b.pathing_radius()
            } else if a.kind.is_minion() && b.kind.is_champion() {
                b.radius * 0.58 + a.pathing_radius()
            } else {
                a.pathing_radius() + b.pathing_radius()
            }
        };

        for ui in 0..self.unit_ids_scratch.len() {
            let id = self.unit_ids_scratch[ui];
            let Some(u) = self.units.get(id) else { continue };
            if !u.alive || u.kind.is_structure() {
                self.next_states_scratch
                    .push((id, u.pos, Vec2::ZERO, None, u.path_index, false, 0.0));
                continue;
            }
            if u.forced_move.is_some() {
                continue;
            }
            if !u.status.can_move()
                || u.cast_state.is_some()
                || u.windup_remaining > 0.0
                || u.path_index >= u.path.len()
            {
                self.next_states_scratch
                    .push((id, u.pos, Vec2::ZERO, None, u.path_index, false, 0.0));
                continue;
            }

            let start_pos = u.pos;
            let mut pos = u.pos;
            let my_r = u.radius;
            let my_kind = u.kind;
            let my_net = u.net_id;
            let my_ghosted = u.status.contains(StatusFlags::GHOSTED);
            let mut path_idx = u.path_index;
            let mut remaining = u.stats.move_speed * dt;
            let intended_step = remaining;
            let mut clear_path = false;
            let mut new_facing: Option<f32> = None;
            let mut stuck_timer = u.stuck_timer;
            let final_goal = u.path.last().copied().unwrap_or(pos);

            self.spatial
                .query_radius(pos, my_r + remaining + 0.85, &mut self.query_scratch);

            let mut substeps = 0;
            while remaining > 1e-5 && path_idx < u.path.len() && substeps < 3 {
                substeps += 1;
                let target = u.path[path_idx];
                let diff = target - pos;
                let dist = diff.length();

                if dist <= 1e-4 {
                    path_idx += 1;
                    continue;
                }

                let des_dir = diff / dist;
                let step = remaining.min(dist);

                // Tangential steering around solid bodies (consistent side choice prevents oscillation!)
                let mut steer_dir = des_dir;
                let mut blocked_dest_stop = false;

                for &other_id in &self.query_scratch {
                    if other_id == id {
                        continue;
                    }
                    let Some(other) = self.units.get(other_id) else { continue };
                    if !other.alive || other.forced_move.is_some() {
                        continue;
                    }
                    let solid = other.kind.is_structure()
                        || (!my_ghosted && !other.status.contains(StatusFlags::GHOSTED));
                    if !solid {
                        continue;
                    }

                    let min_d = body_dist(u, other);
                    let to_other = other.pos - pos;
                    let d = to_other.length();

                    // If final click destination lies directly inside a stationary blocker we're already touching, stop cleanly
                    let other_stationary = other.kind.is_structure()
                        || other.kind == UnitKind::Dummy
                        || other.vel.length_squared() <= 0.04;
                    if path_idx + 1 == u.path.len()
                        && other_stationary
                        && other.pos.distance(target) < min_d + 0.06
                        && d <= min_d + 0.16
                    {
                        blocked_dest_stop = true;
                        break;
                    }

                    let look_pad = if other.kind.is_minion() && !my_kind.is_minion() {
                        0.14
                    } else if other.kind.is_minion() {
                        0.26
                    } else {
                        0.52
                    };
                    let lookahead = min_d + look_pad;
                    if d < lookahead && d > 1e-4 {
                        let n = to_other / d;
                        let approach = steer_dir.dot(n);
                        if approach > 0.0 {
                            let t_left = Vec2::new(-n.y, n.x);
                            let t_right = Vec2::new(n.y, -n.x);
                            let left_ok = self.map.is_world_walkable(pos + t_left * (my_r + 0.45));
                            let right_ok = self.map.is_world_walkable(pos + t_right * (my_r + 0.45));
                            let goal_dir = (final_goal - pos).normalize_or_zero();
                            let dl = goal_dir.dot(t_left);
                            let dr = goal_dir.dot(t_right);
                            let tangent = if left_ok && !right_ok {
                                t_left
                            } else if right_ok && !left_ok {
                                t_right
                            } else if (dl - dr).abs() > 0.08 {
                                if dl > dr { t_left } else { t_right }
                            } else if ((my_net ^ other.net_id) & 1) == 0 {
                                t_left
                            } else {
                                t_right
                            };

                            let urgency = ((lookahead - d) / look_pad).clamp(0.0, 1.0);
                            let blend_cap = if other.kind.is_minion() && !my_kind.is_minion() {
                                0.32 // Light, fluid LoL-style weave past minions
                            } else {
                                0.90
                            };
                            if d <= min_d + 0.05 {
                                steer_dir =
                                    (steer_dir - n * (approach * blend_cap)) + tangent * (approach * blend_cap);
                            } else {
                                steer_dir = steer_dir.lerp(tangent, urgency * approach * blend_cap);
                            }
                            let sl = steer_dir.length();
                            if sl > 1e-4 {
                                steer_dir /= sl;
                            }
                        }
                    }
                }

                if blocked_dest_stop {
                    clear_path = true;
                    break;
                }

                let mut candidate = pos + steer_dir * step;

                // Hard solid projection against champions/structures/dummies; softer partial slide against minions!
                for _ in 0..2 {
                    for &other_id in &self.query_scratch {
                        if other_id == id {
                            continue;
                        }
                        let Some(other) = self.units.get(other_id) else { continue };
                        if !other.alive || other.forced_move.is_some() {
                            continue;
                        }
                        let solid = other.kind.is_structure()
                            || (!my_ghosted && !other.status.contains(StatusFlags::GHOSTED));
                        if !solid {
                            continue;
                        }
                        let delta = candidate - other.pos;
                        let dist_sq = delta.length_squared();
                        let min_d = body_dist(u, other);
                        if dist_sq < min_d * min_d {
                            let d = dist_sq.sqrt();
                            let push_dir = if d > 1e-4 {
                                delta / d
                            } else {
                                Vec2::new(-steer_dir.y, steer_dir.x)
                            };
                            let pen = min_d - d;
                            let factor = if other.kind.is_minion() && !my_kind.is_minion() {
                                0.30 // Minion gives way smoothly rather than pinning the champion
                            } else {
                                1.0
                            };
                            candidate += push_dir * (pen * factor);
                        }
                    }
                }

                // Resolve map wall bounds before measuring progress so stuck_timer catches wall blocking!
                candidate = self.map.resolve_wall_collision(candidate, my_r);

                let actual = candidate - pos;
                let moved = actual.length();
                pos = candidate;
                remaining = (remaining - step).max(0.0);

                if moved > 1e-4 {
                    new_facing = Some(actual.y.atan2(actual.x));
                }
                if pos.distance_squared(target) <= (step * 0.75).max(0.12).powi(2) {
                    path_idx += 1;
                } else {
                    break;
                }
            }

            // Anti-stuck safeguard: stop cleanly instead of infinitely running into a wall or blocked goal!
            let total_moved = pos.distance(start_pos);
            if total_moved < intended_step * 0.28 {
                stuck_timer += dt;
                if (stuck_timer >= 0.20 && pos.distance(final_goal) <= 2.4) || stuck_timer >= 0.45 {
                    clear_path = true;
                    stuck_timer = 0.0;
                }
            } else {
                stuck_timer = 0.0;
            }

            if path_idx >= u.path.len() {
                clear_path = true;
                stuck_timer = 0.0;
            }
            let vel = (pos - start_pos) / dt.max(1e-6);
            self.next_states_scratch
                .push((id, pos, vel, new_facing, path_idx, clear_path, stuck_timer));
        }

        for si in 0..self.next_states_scratch.len() {
            let (id, pos, vel, facing, path_idx, clear_path, stuck_timer) =
                self.next_states_scratch[si];
            if let Some(u) = self.units.get_mut(id) {
                u.pos = pos;
                u.vel = vel;
                u.stuck_timer = stuck_timer;
                if let Some(f) = facing {
                    u.facing = f;
                }
                if clear_path {
                    u.path.clear();
                    u.path_index = 0;
                    u.attack_move_dest = None;
                } else {
                    u.path_index = path_idx;
                }
            }
        }

        // 2. Solid depenetration pass: stationary champions are NEVER pushed; minions yield softly to champions!
        self.rebuild_spatial_hash();
        self.separation_scratch.clear();
        for (id, u) in &self.units {
            if !u.alive
                || u.forced_move.is_some()
                || u.kind == UnitKind::Dummy
                || u.kind.is_structure()
            {
                continue;
            }
            let my_ghosted = u.status.contains(StatusFlags::GHOSTED);
            let my_moving = u.vel.length_squared() > 0.04;
            self.spatial
                .query_radius(u.pos, u.radius, &mut self.query_scratch);
            let mut push = Vec2::ZERO;
            for &other_id in &self.query_scratch {
                if other_id == id {
                    continue;
                }
                if let Some(other) = self.units.get(other_id) {
                    if !other.alive || other.forced_move.is_some() {
                        continue;
                    }
                    let solid = other.kind.is_structure()
                        || (!my_ghosted && !other.status.contains(StatusFlags::GHOSTED));
                    if !solid {
                        continue;
                    }
                    let delta = u.pos - other.pos;
                    let dist_sq = delta.length_squared();
                    let min_dist = body_dist(u, other);
                    if dist_sq < min_dist * min_dist {
                        let dist = dist_sq.sqrt();
                        let overlap = min_dist - dist;
                        let other_immovable = other.kind.is_structure()
                            || other.kind == UnitKind::Dummy
                            || (other.kind.is_champion() && other.vel.length_squared() <= 0.04);

                        let weight = if u.kind.is_champion() && !my_moving && !other_immovable {
                            0.0 // Stationary champions are SOLID and NEVER pushed!
                        } else if u.kind.is_minion() && other.kind.is_champion() {
                            0.72 // Minions part readily when a champion brushes past (LoL feel)
                        } else if my_moving && other_immovable {
                            0.95
                        } else if my_moving && !other_immovable {
                            0.45
                        } else if other.kind.is_structure() || other.kind == UnitKind::Dummy {
                            0.95
                        } else {
                            0.35
                        };

                        if weight <= 0.0 {
                            continue;
                        }
                        let dir = if dist > 1e-4 {
                            delta / dist
                        } else if u.net_id < other.net_id {
                            Vec2::new(-1.0, 0.0)
                        } else {
                            Vec2::new(1.0, 0.0)
                        };
                        push += dir * (overlap * weight);
                    }
                }
            }
            if push.length_squared() > 1e-8 {
                self.separation_scratch.push((id, push));
            }
        }

        for &(id, push) in &self.separation_scratch {
            if let Some(u) = self.units.get_mut(id) {
                u.pos += push;
            }
        }

        // 3. Wall collision & bush occupancy (structures remain anchored on their pedestals)
        for (_, u) in &mut self.units {
            if !u.alive || u.kind.is_structure() {
                continue;
            }
            if u.forced_move.as_ref().is_none_or(|f| !f.can_cross_walls) {
                u.pos = self.map.resolve_wall_collision(u.pos, u.radius);
            }
            u.in_bush = self.map.bush_at_world(u.pos);
        }
    }

    fn step_projectiles(&mut self, dt: f32) {
        self.proj_ids_scratch.clear();
        self.proj_ids_scratch.extend(self.projectiles.keys());
        self.proj_remove_scratch.clear();

        for pi in 0..self.proj_ids_scratch.len() {
            let pid = self.proj_ids_scratch[pi];
            let Some(p) = self.projectiles.get(pid) else { continue };
            let owner = p.owner;
            let team = p.team;
            let speed = p.speed;
            let radius = p.radius;
            let filter = p.filter;
            let effect = p.effect;
            let group_id = p.group_id;

            match p.kind {
                ProjectileKind::Homing { target } => {
                    // Clutch Fizzle (LoL rule): if a turret is destroyed mid-flight, its shot dissipates!
                    if p.visual == ProjectileVisual::TurretShot
                        && !self.units.get(owner).is_some_and(|o| o.alive)
                    {
                        self.proj_remove_scratch.push(pid);
                        continue;
                    }
                    let Some(t) = self.units.get(target) else {
                        self.proj_remove_scratch.push(pid);
                        continue;
                    };
                    if !t.alive || t.status.contains(StatusFlags::UNTARGETABLE) {
                        self.proj_remove_scratch.push(pid);
                        continue;
                    }
                    let tpos = t.pos;
                    let tr = t.radius;
                    let cur = self.projectiles[pid].pos;
                    let diff = tpos - cur;
                    let dist = diff.length();
                    let step = speed * dt;
                    if dist <= step + tr * 0.65 {
                        self.apply_projectile_effect(owner, target, tpos, 0.0, effect);
                        self.proj_remove_scratch.push(pid);
                    } else {
                        self.projectiles[pid].pos = cur + (diff / dist) * step;
                    }
                }
                ProjectileKind::Linear {
                    dir,
                    max_range,
                    traveled,
                } => {
                    let step = speed * dt;
                    let next_pos = self.projectiles[pid].pos + dir * step;
                    let next_traveled = traveled + step;

                    // Query candidate victims in SpatialHash
                    self.spatial
                        .query_radius(next_pos, radius, &mut self.query_scratch);
                    let mut hit_victim: Option<UnitId> = None;
                    for &cand in &self.query_scratch {
                        if cand == owner {
                            continue;
                        }
                        if self.projectiles[pid].hit_targets.contains(&cand) {
                            continue;
                        }
                        if group_id != 0 && self.group_hits.contains(&(group_id, cand)) {
                            continue;
                        }
                        let Some(cu) = self.units.get(cand) else { continue };
                        if !cu.alive
                            || cu.team == team
                            || cu.structure_invulnerable
                            || cu.kind.is_structure()
                            || cu.status.contains(StatusFlags::UNTARGETABLE)
                        {
                            continue;
                        }
                        if filter == ProjectileHitFilter::EnemyChampions
                            && !matches!(cu.kind, UnitKind::Champion(_) | UnitKind::Dummy)
                        {
                            continue;
                        }
                        hit_victim = Some(cand);
                        break;
                    }

                    if let Some(vid) = hit_victim {
                        self.projectiles[pid].hit_targets.push(vid);
                        if group_id != 0 {
                            self.group_hits.push((group_id, vid));
                        }
                        self.apply_projectile_effect(owner, vid, next_pos, next_traveled, effect);
                        if self.projectiles[pid].pierce_left == 0 {
                            self.proj_remove_scratch.push(pid);
                            continue;
                        } else {
                            self.projectiles[pid].pierce_left -= 1;
                        }
                    }

                    if next_traveled >= max_range {
                        self.proj_remove_scratch.push(pid);
                    } else {
                        let pr = &mut self.projectiles[pid];
                        pr.pos = next_pos;
                        pr.kind = ProjectileKind::Linear {
                            dir,
                            max_range,
                            traveled: next_traveled,
                        };
                    }
                }
            }
        }

        for ri in 0..self.proj_remove_scratch.len() {
            self.projectiles.remove(self.proj_remove_scratch[ri]);
        }

        // Prune group_hits once no active projectile references that group_id
        if !self.group_hits.is_empty() {
            self.group_hits.retain(|&(gid, _)| {
                self.projectiles.values().any(|p| p.group_id == gid)
            });
        }
    }

    fn apply_projectile_effect(
        &mut self,
        owner: UnitId,
        target: UnitId,
        hit_pos: Vec2,
        traveled: f32,
        effect: ProjectileEffect,
    ) {
        match effect {
            ProjectileEffect::BasicAttack {
                damage,
                is_crit,
                frost_slow,
            } => {
                self.queue_damage(DamageRequest {
                    source: owner,
                    target,
                    raw_amount: damage,
                    dmg_type: DamageType::Physical,
                    is_basic_attack: true,
                    is_crit,
                });
                if frost_slow > 0.0 {
                    self.apply_cc_or_buff(
                        target,
                        BuffKind::SylvaFrost,
                        Some(owner),
                        2.0,
                        1,
                        1,
                        frost_slow,
                    );
                }
            }
            ProjectileEffect::MongoSonicWave { damage } => {
                self.queue_damage(DamageRequest {
                    source: owner,
                    target,
                    raw_amount: damage,
                    dmg_type: DamageType::Physical,
                    is_basic_attack: false,
                    is_crit: false,
                });
                self.apply_cc_or_buff(
                    target,
                    BuffKind::MongoQMark,
                    Some(owner),
                    3.5,
                    1,
                    1,
                    1.0,
                );
                // Unlock Mongo Q2 recast window!
                if let Some(me) = self.units.get_mut(owner) {
                    me.spells.slots[SpellSlot::Q.index()].recast_timer = 3.5;
                    me.spells.slots[SpellSlot::Q.index()].recast_target = Some(target);
                }
            }
            ProjectileEffect::SylvaVolleyArrow { damage, slow } => {
                self.queue_damage(DamageRequest {
                    source: owner,
                    target,
                    raw_amount: damage,
                    dmg_type: DamageType::Physical,
                    is_basic_attack: false,
                    is_crit: false,
                });
                self.apply_cc_or_buff(target, BuffKind::SylvaFrost, Some(owner), 2.0, 1, 1, slow);
            }
            ProjectileEffect::SylvaSnareNet {
                damage,
                root_duration,
            } => {
                self.queue_damage(DamageRequest {
                    source: owner,
                    target,
                    raw_amount: damage,
                    dmg_type: DamageType::Magic,
                    is_basic_attack: false,
                    is_crit: false,
                });
                self.apply_cc_or_buff(target, BuffKind::Root, Some(owner), root_duration, 1, 1, 0.0);
            }
            ProjectileEffect::SylvaCrystalArrow {
                base_damage,
                splash_radius,
            } => {
                let stun_dur = (0.8 + (traveled / 35.0) * 1.6).clamp(0.8, 2.4);
                self.queue_damage(DamageRequest {
                    source: owner,
                    target,
                    raw_amount: base_damage,
                    dmg_type: DamageType::Magic,
                    is_basic_attack: false,
                    is_crit: false,
                });
                self.apply_cc_or_buff(target, BuffKind::Stun, Some(owner), stun_dur, 1, 1, 0.0);

                // Splash damage + Frost slow around the main crystal arrow impact
                let owner_team = self.units.get(owner).map_or(Team::Neutral, |u| u.team);
                let splash_victims = self.query_enemies_in_radius(hit_pos, splash_radius, owner_team);
                for sid in splash_victims {
                    if sid == target {
                        continue;
                    }
                    self.queue_damage(DamageRequest {
                        source: owner,
                        target: sid,
                        raw_amount: base_damage * 0.5,
                        dmg_type: DamageType::Magic,
                        is_basic_attack: false,
                        is_crit: false,
                    });
                    self.apply_cc_or_buff(sid, BuffKind::SylvaFrost, Some(owner), 2.5, 1, 1, 0.35);
                }
                self.events.push(SimEvent::ImpactBurst {
                    pos: hit_pos,
                    radius: splash_radius,
                    visual: ZoneVisual::FrostBurst,
                });
            }
            ProjectileEffect::GenericSpell { damage, dmg_type } => {
                self.queue_damage(DamageRequest {
                    source: owner,
                    target,
                    raw_amount: damage,
                    dmg_type,
                    is_basic_attack: false,
                    is_crit: false,
                });
            }
        }
    }

    fn step_zones(&mut self, dt: f32) {
        let mut finished: Vec<(Vec2, f32, ZoneEffect)> = Vec::new();
        self.zones.retain(|_, z| {
            z.elapsed += dt;
            if z.elapsed >= z.duration {
                finished.push((z.pos, z.radius, z.effect));
                false
            } else {
                true
            }
        });

        for (pos, radius, effect) in finished {
            if let ZoneEffect::RelicHealPulse { heal_pct, mana_pct } = effect {
                let ids: Vec<UnitId> = self
                    .units
                    .iter()
                    .filter(|(_, u)| u.alive && u.kind.is_champion() && u.pos.distance(pos) <= radius)
                    .map(|(id, _)| id)
                    .collect();
                for cid in ids {
                    let (max_hp, max_mana) = {
                        let u = &self.units[cid];
                        (u.stats.max_hp, u.stats.max_mana)
                    };
                    self.queue_heal(HealRequest {
                        source: cid,
                        target: cid,
                        raw_amount: max_hp * heal_pct,
                    });
                    if let Some(u) = self.units.get_mut(cid) {
                        u.mana = (u.mana + max_mana * mana_pct).min(u.stats.max_mana);
                    }
                }
                self.events.push(SimEvent::ImpactBurst {
                    pos,
                    radius,
                    visual: ZoneVisual::RelicHeal,
                });
            }
        }
    }

    fn flush_combat_queues(&mut self) {
        let mut idx = 0;
        while idx < self.damage_queue.len() {
            let req = self.damage_queue[idx];
            idx += 1;

            let Some(target) = self.units.get(req.target) else {
                continue;
            };
            if !target.alive
                || target.structure_invulnerable
                || target.status.contains(StatusFlags::INVULNERABLE)
            {
                continue;
            }

            let target_kind = target.kind;
            let target_team = target.team;
            let target_pos_now = target.pos;
            let source_is_turret = self
                .units
                .get(req.source)
                .is_some_and(|s| matches!(s.kind, UnitKind::Turret { .. }));
            let mut mult = match req.dmg_type {
                DamageType::Physical => {
                    // LoL Penetrating Bullets: turret shots ignore 30% of a champion's Armor!
                    let eff_armor = if source_is_turret && target_kind.is_champion() {
                        target.stats.armor * 0.70
                    } else {
                        target.stats.armor
                    };
                    resistance_multiplier(eff_armor)
                }
                DamageType::Magic => resistance_multiplier(target.stats.mr),
                DamageType::True => 1.0,
            };

            // LoL Reinforced Armor (Anti-Backdoor): turrets take 66.6% reduced damage (INCLUDING True Damage!)
            // whenever no living enemy minion is within turret range.
            if matches!(target_kind, UnitKind::Turret { .. }) {
                let has_enemy_minion = self.units.values().any(|m| {
                    m.alive
                        && m.kind.is_minion()
                        && m.team != target_team
                        && m.pos.distance(target_pos_now) <= TURRET_RANGE + 1.0
                });
                if !has_enemy_minion {
                    mult *= 1.0 / 3.0;
                }
            }

            let mitigated = (req.raw_amount * mult).max(0.0);
            let (source_net_id, source_is_champ, source_in_bush, source_pos, source_death_kind) =
                self.units.get(req.source).map_or(
                    (0, false, 0, Vec2::ZERO, DeathSourceKind::Unknown),
                    |s| {
                        let dk = match s.kind {
                            UnitKind::Champion(c) => DeathSourceKind::Champion(c),
                            UnitKind::Turret { .. } => DeathSourceKind::Turret,
                            k if k.is_minion() => DeathSourceKind::Minions,
                            _ => DeathSourceKind::Unknown,
                        };
                        (s.net_id, s.kind.is_champion(), s.in_bush, s.pos, dk)
                    },
                );
            let target_has_iron_wall = target.buffs.has(BuffKind::ValkorIronWall);
            let target_armor = target.stats.armor;

            // Bush combat reveal: attacking/damaging from inside a bush reveals you briefly (1.5s)
            if source_is_champ && source_in_bush != 0 && req.source != req.target {
                self.apply_cc_or_buff(req.source, BuffKind::Revealed, None, 1.5, 1, 1, 0.0);
            }

            // LoL "Call for Help":
            // - Turrets defend allied champions within TURRET_PROTECT_RANGE (14m) when attacker is in TURRET_RANGE + r.
            // - First Diver Locks: if the turret is ALREADY targeting a valid enemy champion, DO NOT steal aggro!
            // - If the turret was targeting/winding up a minion, cancel that windup and snap to the champion aggressor!
            if source_is_champ
                && target_kind.is_champion()
                && req.source != req.target
                && target_team != Team::Neutral
            {
                let source_r = self.units.get(req.source).map_or(0.65, |s| s.radius);
                self.query_scratch.clear();
                for (id, d) in &self.units {
                    if d.alive
                        && d.team == target_team
                        && ((matches!(d.kind, UnitKind::Turret { .. })
                            && d.pos.distance(target_pos_now) <= TURRET_PROTECT_RANGE
                            && d.pos.distance(source_pos) <= TURRET_RANGE + source_r)
                            || (d.kind.is_minion() && d.pos.distance(source_pos) <= 6.5))
                    {
                        self.query_scratch.push(id);
                    }
                }
                for di in 0..self.query_scratch.len() {
                    let did = self.query_scratch[di];
                    let is_turret = matches!(self.units[did].kind, UnitKind::Turret { .. });
                    if is_turret {
                        let tpos = self.units[did].pos;
                        let tteam = self.units[did].team;
                        let already_on_champ = self.units[did].attack_target.is_some_and(|ct| {
                            self.is_valid_turret_target(tpos, tteam, ct)
                                && self.units[ct].kind.is_champion()
                        });
                        if !already_on_champ {
                            if let Some(d) = self.units.get_mut(did) {
                                d.aggro_target = Some(req.source);
                                d.aggro_timer = 3.0;
                                d.attack_target = Some(req.source);
                                // Abort any in-progress minion windup so the aggressor gets punished right away!
                                d.windup_remaining = 0.0;
                                d.windup_target = None;
                            }
                        }
                    } else if let Some(d) = self.units.get_mut(did) {
                        d.aggro_target = Some(req.source);
                        d.aggro_timer = 3.0;
                    }
                }
            }

            // Reactive Thorns (Valkor W) when struck by a basic attack
            if req.is_basic_attack && target_has_iron_wall && req.source != req.target {
                self.damage_queue.push(DamageRequest {
                    source: req.target,
                    target: req.source,
                    raw_amount: 24.0 + target_armor * 0.25,
                    dmg_type: DamageType::Magic,
                    is_basic_attack: false,
                    is_crit: false,
                });
            }

            let mut hp_damage = mitigated;
            let mut absorbed = 0.0;
            let mut died = false;
            let (target_net_id, target_pos) = {
                let t = &mut self.units[req.target];
                t.time_since_damaged = 0.0;
                t.hit_flash_timer = 0.095;

                if req.dmg_type != DamageType::True {
                    let (abs, rem) = t.shields.absorb(
                        req.dmg_type == DamageType::Physical,
                        req.dmg_type == DamageType::Magic,
                        hp_damage,
                    );
                    absorbed = abs;
                    hp_damage = rem;
                }

                if hp_damage > 0.0 {
                    if t.kind.is_champion() {
                        let min_tick = self.tick.saturating_sub(crate::TICK_RATE as u64 * 12);
                        t.recent_hits.retain(|h| h.tick >= min_tick);
                        t.recent_hits.push(RecentDamageHit {
                            tick: self.tick,
                            source_net_id,
                            source_kind: source_death_kind,
                            dmg_type: req.dmg_type,
                            amount: hp_damage,
                        });
                    }
                    if t.kind == UnitKind::Dummy {
                        t.hp = (t.hp - hp_damage).max(1.0);
                    } else {
                        t.hp -= hp_damage;
                        if t.hp <= 0.0 {
                            t.hp = 0.0;
                            t.alive = false;
                            t.respawn_timer = match t.kind {
                                UnitKind::Champion(_) => {
                                    champion_respawn_duration(self.tick as f32 * crate::FIXED_DT)
                                }
                                UnitKind::Inhibitor => INHIBITOR_RESPAWN_DURATION,
                                _ => 0.0,
                            };
                            if t.kind.is_champion() {
                                t.deaths += 1;
                                t.last_death_recap = Some(build_death_recap(
                                    self.tick,
                                    &t.recent_hits,
                                    &t.recent_cc,
                                    source_net_id,
                                    source_death_kind,
                                ));
                            }
                            t.path.clear();
                            t.path_index = 0;
                            t.forced_move = None;
                            t.cast_state = None;
                            t.attack_target = None;
                            t.windup_remaining = 0.0;
                            t.buffs.clear();
                            t.shields.clear();
                            t.height = 0.0;
                            died = true;
                        }
                    }
                }
                (t.net_id, t.pos)
            };

            if absorbed > 0.5 {
                self.events.push(SimEvent::ShieldAbsorbed {
                    target_net_id,
                    pos: target_pos,
                    amount: absorbed,
                });
            }
            if hp_damage > 0.5 {
                self.events.push(SimEvent::DamageDealt {
                    target_net_id,
                    source_net_id,
                    pos: target_pos,
                    amount: hp_damage,
                    dmg_type: req.dmg_type,
                    is_crit: req.is_crit,
                });

                if let Some(src) = self.units.get(req.source) {
                    if src.alive {
                        let vamp = if req.is_basic_attack {
                            src.stats.life_steal + src.stats.omnivamp
                        } else {
                            src.stats.omnivamp
                        };
                        if vamp > 0.0 {
                            self.heal_queue.push(HealRequest {
                                source: req.source,
                                target: req.source,
                                raw_amount: hp_damage * vamp,
                            });
                        }
                    }
                }
            }

            if died {
                if target_kind.is_champion() {
                    if let Some(src) = self.units.get_mut(req.source) {
                        src.kills += 1;
                    }
                    self.events.push(SimEvent::UnitDied {
                        victim_net_id: target_net_id,
                        killer_net_id: source_net_id,
                        pos: target_pos,
                    });
                } else if target_kind.is_structure() {
                    self.events.push(SimEvent::StructureDestroyed {
                        team: target_team,
                        pos: target_pos,
                    });
                    if target_kind == UnitKind::Nexus && self.winner.is_none() {
                        let winner = target_team.enemy();
                        self.winner = Some(winner);
                        self.events.push(SimEvent::MatchEnded { winner });
                    }
                }
            }
        }
        self.damage_queue.clear();

        // Process Heal Queue
        for i in 0..self.heal_queue.len() {
            let req = self.heal_queue[i];
            if let Some(t) = self.units.get_mut(req.target) {
                if !t.alive {
                    continue;
                }
                let mut amt = req.raw_amount;
                if t.status.contains(StatusFlags::GRIEVOUS_WOUNDS) {
                    amt *= 0.60;
                }
                let before = t.hp;
                t.hp = (t.hp + amt).min(t.stats.max_hp);
                let actual = t.hp - before;
                if actual > 0.5 {
                    self.events.push(SimEvent::Healed {
                        target_net_id: t.net_id,
                        pos: t.pos,
                        amount: actual,
                    });
                }
            }
        }
        self.heal_queue.clear();
    }

    fn update_anim_states(&mut self) {
        for (_, u) in &mut self.units {
            if !u.alive {
                u.anim_state = AnimState::Dead;
                continue;
            }
            // Airborne bob height when knocked up without a ForcedMove arc
            if u.forced_move.is_none() {
                if let Some((StatusFlags::AIRBORNE, rem, dur)) = u.primary_cc {
                    let t = (1.0 - rem / dur.max(0.05)).clamp(0.0, 1.0);
                    u.height = 4.0 * 1.65 * t * (1.0 - t);
                } else {
                    u.height = 0.0;
                }
            }

            u.anim_state = if u.forced_move.is_some() {
                AnimState::Dash
            } else if u.status.contains(StatusFlags::STUNNED | StatusFlags::AIRBORNE) {
                AnimState::Stunned
            } else if u.cast_state.is_some() {
                AnimState::SpellCast
            } else if u.windup_remaining > 0.0 {
                AnimState::AttackWindup
            } else if u.swing_visual_timer > 0.0 {
                AnimState::AttackSwing
            } else if u.path_index < u.path.len() && u.status.can_move() {
                AnimState::Run
            } else {
                AnimState::Idle
            };
        }
    }

    /// Enforces exact LoL structure invulnerability chain:
    /// OuterTurret -> Inhibitor -> NexusTurrets (x2) -> Nexus.
    fn update_structure_invulnerability(&mut self) {
        for team in [Team::Blue, Team::Red] {
            let outer_alive = self.units.values().any(|u| {
                u.team == team
                    && u.alive
                    && matches!(
                        u.kind,
                        UnitKind::Turret {
                            is_nexus_turret: false
                        }
                    )
            });
            let inhib_alive = self
                .units
                .values()
                .any(|u| u.team == team && u.alive && u.kind == UnitKind::Inhibitor);
            let nexus_turret_alive = self.units.values().any(|u| {
                u.team == team
                    && u.alive
                    && matches!(
                        u.kind,
                        UnitKind::Turret {
                            is_nexus_turret: true
                        }
                    )
            });

            for u in self.units.values_mut() {
                if u.team != team {
                    continue;
                }
                u.structure_invulnerable = match u.kind {
                    UnitKind::Turret {
                        is_nexus_turret: false,
                    } => false,
                    UnitKind::Inhibitor => outer_alive,
                    UnitKind::Turret {
                        is_nexus_turret: true,
                    } => inhib_alive,
                    UnitKind::Nexus => inhib_alive || nexus_turret_alive,
                    _ => false,
                };
            }
        }
    }

    fn step_health_relics(&mut self, dt: f32) {
        let mut triggers: [(usize, UnitId); 8] = [(0, UnitId::default()); 8];
        let mut trig_count = 0usize;
        for (i, relic) in self.relics.iter_mut().enumerate() {
            if relic.cooldown > 0.0 {
                relic.cooldown = (relic.cooldown - dt).max(0.0);
                continue;
            }
            // Any alive champion stepping on the relic claims it
            if let Some((cid, _)) = self.units.iter().find(|(_, u)| {
                u.alive
                    && u.kind.is_champion()
                    && u.pos.distance(relic.pos) <= relic.radius + u.radius
            }) {
                relic.cooldown = relic.max_cooldown;
                if trig_count < triggers.len() {
                    triggers[trig_count] = (i, cid);
                    trig_count += 1;
                }
            }
        }

        for &(idx, cid) in &triggers[..trig_count] {
            let pos = self.relics[idx].pos;
            let team = self.units[cid].team;
            let (max_hp, max_mana) = (self.units[cid].stats.max_hp, self.units[cid].stats.max_mana);
            self.queue_heal(HealRequest {
                source: cid,
                target: cid,
                raw_amount: max_hp * 0.15,
            });
            if let Some(u) = self.units.get_mut(cid) {
                u.mana = (u.mana + max_mana * 0.15).min(u.stats.max_mana);
            }
            let zid = self.alloc_net_id();
            self.zones.insert(AreaZone {
                net_id: zid,
                owner: cid,
                team,
                pos,
                radius: 3.8,
                elapsed: 0.0,
                duration: 1.5,
                visual: ZoneVisual::RelicHeal,
                effect: ZoneEffect::RelicHealPulse {
                    heal_pct: 0.18,
                    mana_pct: 0.15,
                },
            });
        }
    }

    fn step_minion_spawner(&mut self, dt: f32) {
        // 1. Drain staggered single-file minion spawn queue (0.68s spacing like LoL!)
        if !self.pending_spawns.is_empty() {
            let mut idx = 0;
            while idx < self.pending_spawns.len() {
                self.pending_spawns[idx].delay -= dt;
                if self.pending_spawns[idx].delay <= 0.0 {
                    let sp = self.pending_spawns.swap_remove(idx);
                    self.spawn_minion_in_slot(sp.kind, sp.team, sp.pos, sp.formation_slot);
                } else {
                    idx += 1;
                }
            }
        }

        // 2. Enqueue next wave on interval
        self.wave_timer -= dt;
        if self.wave_timer > 0.0 {
            return;
        }
        self.wave_timer = WAVE_INTERVAL_SECS;
        self.wave_number += 1;

        let Some(lane) = self.map.lanes.first().cloned() else {
            return;
        };
        if lane.waypoints.len() < 2 {
            return;
        }

        let blue_inhib_down = !self
            .units
            .values()
            .any(|u| u.team == Team::Blue && u.alive && u.kind == UnitKind::Inhibitor);
        let red_inhib_down = !self
            .units
            .values()
            .any(|u| u.team == Team::Red && u.alive && u.kind == UnitKind::Inhibitor);

        let is_cannon = self.wave_number % 3 == 0;
        let blue_start = lane.waypoints[0];
        let red_start = *lane.waypoints.last().unwrap();
        let diag = (red_start - blue_start).normalize_or_zero();
        let perp = Vec2::new(-diag.y, diag.x);

        let enqueue_side =
            |queue: &mut Vec<PendingMinionSpawn>, team: Team, origin: Vec2, side_sign: f32, spawn_super: bool| {
                let mut order: Vec<(UnitKind, i8)> = Vec::with_capacity(8);
                if spawn_super {
                    order.push((UnitKind::MinionSuper, 0));
                }
                order.push((UnitKind::MinionMelee, -1));
                order.push((UnitKind::MinionMelee, 0));
                order.push((UnitKind::MinionMelee, 1));
                if is_cannon {
                    order.push((UnitKind::MinionCannon, 0));
                }
                order.push((UnitKind::MinionCaster, -1));
                order.push((UnitKind::MinionCaster, 0));
                order.push((UnitKind::MinionCaster, 1));

                for (i, (kind, slot)) in order.into_iter().enumerate() {
                    let lat = (slot as f32) * 0.35 * side_sign;
                    queue.push(PendingMinionSpawn {
                        delay: i as f32 * 0.68,
                        team,
                        kind,
                        pos: origin + perp * lat,
                        formation_slot: slot,
                    });
                }
            };

        enqueue_side(&mut self.pending_spawns, Team::Blue, blue_start, 1.0, red_inhib_down);
        enqueue_side(&mut self.pending_spawns, Team::Red, red_start, -1.0, blue_inhib_down);
    }

    fn is_valid_turret_target(&self, tpos: Vec2, tteam: Team, cand: UnitId) -> bool {
        self.units.get(cand).is_some_and(|e| {
            e.alive
                && e.team != tteam
                && e.team != Team::Neutral
                && !e.status.contains(StatusFlags::UNTARGETABLE)
                && e.pos.distance(tpos) <= TURRET_RANGE + e.radius
                && self.vision.is_unit_visible_to(&self.map, tteam, e)
        })
    }

    fn can_minion_see(&self, mteam: Team, eid: UnitId) -> bool {
        self.units.get(eid).is_some_and(|e| {
            e.alive
                && e.team != mteam
                && e.team != Team::Neutral
                && !e.structure_invulnerable
                && self.vision.is_unit_visible_to(&self.map, mteam, e)
        })
    }

    /// LoL Turret AI:
    /// 0. Update Reinforced Armor status (true when no living enemy minion is in range)
    /// 1. First Diver Locks: keep current valid enemy champion target; otherwise honor Call-for-Help
    /// 2. Keep current valid target in range (Warming Up heat persists across switches & decays after 5s!)
    /// 3. Priority: Super -> Cannon -> Melee -> Caster -> Champion (closest in tier)
    fn step_turrets_ai(&mut self) {
        self.unit_ids_scratch.clear();
        for (id, u) in &self.units {
            if u.alive && matches!(u.kind, UnitKind::Turret { .. }) {
                self.unit_ids_scratch.push(id);
            }
        }

        for ti in 0..self.unit_ids_scratch.len() {
            let tid = self.unit_ids_scratch[ti];
            let (tpos, tteam, cur_target, aggro_t) = {
                let u = &self.units[tid];
                (u.pos, u.team, u.attack_target, u.aggro_target)
            };

            let has_enemy_minion = self.units.values().any(|m| {
                m.alive
                    && m.kind.is_minion()
                    && m.team != tteam
                    && m.pos.distance(tpos) <= TURRET_RANGE + 1.0
            });
            self.units[tid].turret_reinforced = !has_enemy_minion;

            let cur_valid = cur_target.is_some_and(|ct| self.is_valid_turret_target(tpos, tteam, ct));
            let cur_is_champ = cur_valid
                && cur_target.is_some_and(|ct| self.units[ct].kind.is_champion());

            // 1. Call-for-Help override ONLY when not already locked onto a valid enemy champion!
            if !cur_is_champ {
                if let Some(ag) = aggro_t {
                    if self.is_valid_turret_target(tpos, tteam, ag) {
                        self.units[tid].attack_target = Some(ag);
                        continue;
                    } else {
                        self.units[tid].aggro_target = None;
                    }
                }
            }

            // 2. Keep locked target while valid in range (do NOT reset turret_ramp!)
            if cur_valid {
                continue;
            }
            self.units[tid].attack_target = None;

            // 3. Acquire highest-priority enemy in unified TURRET_RANGE (zero-alloc via query_scratch)
            self.spatial
                .query_radius(tpos, TURRET_RANGE, &mut self.query_scratch);
            let best = self
                .query_scratch
                .iter()
                .copied()
                .filter(|&cid| self.is_valid_turret_target(tpos, tteam, cid))
                .min_by(|&a, &b| {
                    let prio = |k: UnitKind| match k {
                        UnitKind::MinionSuper => 0,
                        UnitKind::MinionCannon => 1,
                        UnitKind::MinionMelee => 2,
                        UnitKind::MinionCaster => 3,
                        UnitKind::Champion(_) => 4,
                        _ => 5,
                    };
                    let pa = prio(self.units[a].kind);
                    let pb = prio(self.units[b].kind);
                    pa.cmp(&pb).then_with(|| {
                        self.units[a]
                            .pos
                            .distance_squared(tpos)
                            .total_cmp(&self.units[b].pos.distance_squared(tpos))
                    })
                });
            self.units[tid].attack_target = best;
        }
    }

    /// Riot-style Lane Minion AI (0.25s behavior sweep + immediate death/CfH interrupts):
    /// 1. Call-for-Help champion aggro with lane leash (drops if out of sight/bush or >7.0m)
    /// 2. Target Stickiness + 3.0s Frustration Rule (never endlessly chases an unreachable target)
    /// 3. Distribute Fire + Frontline Priority (Melee/Cannon > Caster > Structure > Champion)
    ///    + Formation Slot lateral alignment so waves spread into crisp front & back lines!
    fn step_minions_ai(&mut self) {
        let periodic_sweep = self.tick % 15 == 0;
        let wp_len = self.map.lanes.first().map_or(0, |l| l.waypoints.len());
        if wp_len < 2 {
            return;
        }
        let lane_start = self.map.lanes[0].waypoints[0];
        let lane_end = self.map.lanes[0].waypoints[wp_len - 1];
        let lane_diag = (lane_end - lane_start).normalize_or_zero();

        // Collect living minions and pre-count ally focus per target in O(N) (replaces O(N^2 log N) inner scan!)
        self.unit_ids_scratch.clear();
        self.ally_target_counts.clear();
        for (id, u) in &self.units {
            if u.alive && u.kind.is_minion() {
                self.unit_ids_scratch.push(id);
                if let Some(tid) = u.attack_target {
                    let is_blue = u.team == Team::Blue;
                    if let Some(entry) = self.ally_target_counts.iter_mut().find(|e| e.0 == tid) {
                        if is_blue {
                            entry.1 = entry.1.saturating_add(1);
                        } else {
                            entry.2 = entry.2.saturating_add(1);
                        }
                    } else {
                        self.ally_target_counts.push((
                            tid,
                            if is_blue { 1 } else { 0 },
                            if is_blue { 0 } else { 1 },
                        ));
                    }
                }
            }
        }

        for mi in 0..self.unit_ids_scratch.len() {
            let mid = self.unit_ids_scratch[mi];
            let (mpos, mteam, wp_idx, cur_target, aggro_t, my_slot, no_hit) = {
                let u = &self.units[mid];
                (
                    u.pos,
                    u.team,
                    u.lane_wp_idx,
                    u.attack_target,
                    u.aggro_target,
                    u.formation_slot,
                    u.no_hit_timer,
                )
            };

            let lane_fwd = if mteam == Team::Blue {
                lane_diag
            } else {
                -lane_diag
            };
            let lane_perp = Vec2::new(-lane_fwd.y, lane_fwd.x);

            // Fast-path skip between 0.25s sweeps if current target is valid and no CfH interrupt
            let target_still_valid = cur_target.is_some_and(|ct| {
                self.can_minion_see(mteam, ct)
                    && self.units[ct].pos.distance(mpos) <= 8.4
                    && no_hit < 3.0
            });
            if !periodic_sweep && aggro_t.is_none() && target_still_valid {
                continue;
            }

            // 1. Call-for-Help target if visible, within leash (7.0m), and minion isn't far off-lane
            if let Some(ag) = aggro_t {
                let off_lane = mpos.dot(lane_perp).abs();
                if self.can_minion_see(mteam, ag)
                    && self.units[ag].pos.distance(mpos) <= 7.0
                    && off_lane <= 8.5
                {
                    if cur_target != Some(ag) {
                        self.units[mid].attack_target = Some(ag);
                        self.units[mid].no_hit_timer = 0.0;
                    }
                    continue;
                } else {
                    self.units[mid].aggro_target = None;
                }
            }

            // 2. Target Stickiness: keep valid target until dead, out of leash, or 3.0s frustrated!
            if target_still_valid {
                continue;
            }
            let frustrated_target = if no_hit >= 3.0 { cur_target } else { None };
            if let Some(old_t) = cur_target {
                if let Some(entry) = self.ally_target_counts.iter_mut().find(|e| e.0 == old_t) {
                    if mteam == Team::Blue {
                        entry.1 = entry.1.saturating_sub(1);
                    } else {
                        entry.2 = entry.2.saturating_sub(1);
                    }
                }
            }
            self.units[mid].attack_target = None;
            self.units[mid].no_hit_timer = 0.0;

            // 3. Acquire new target in 8.0m with Frontline Priority + O(1) Distribute Fire + Slot Alignment
            self.spatial
                .query_radius(mpos, 8.0, &mut self.query_scratch);
            let desired_lat = (my_slot as f32) * 1.9;
            let is_blue = mteam == Team::Blue;

            let best = self
                .query_scratch
                .iter()
                .copied()
                .filter(|&eid| {
                    if Some(eid) == frustrated_target {
                        return false;
                    }
                    let Some(eu) = self.units.get(eid) else {
                        return false;
                    };
                    eu.alive
                        && eu.team != mteam
                        && !eu.structure_invulnerable
                        && !eu.status.contains(StatusFlags::UNTARGETABLE)
                        && self.can_minion_see(mteam, eid)
                })
                .min_by(|&a, &b| {
                    let prio = |k: UnitKind| match k {
                        UnitKind::MinionMelee | UnitKind::MinionCannon | UnitKind::MinionSuper => 0,
                        UnitKind::MinionCaster => 1,
                        k if k.is_structure() => 2,
                        UnitKind::Champion(_) => 3,
                        _ => 4,
                    };
                    let pa = prio(self.units[a].kind);
                    let pb = prio(self.units[b].kind);
                    pa.cmp(&pb).then_with(|| {
                        let score = |eid: UnitId| -> f32 {
                            let epos = self.units[eid].pos;
                            let dist = epos.distance(mpos);
                            let allies_on_target = self
                                .ally_target_counts
                                .iter()
                                .find(|e| e.0 == eid)
                                .map_or(0.0, |e| if is_blue { e.1 } else { e.2 } as f32);
                            let lat_mismatch = (epos.dot(lane_perp) - desired_lat).abs() * 0.55;
                            dist + allies_on_target * 2.4 + lat_mismatch
                        };
                        score(a).total_cmp(&score(b))
                    })
                });

            if let Some(tid) = best {
                self.units[mid].attack_target = Some(tid);
                self.units[mid].no_hit_timer = 0.0;
                if let Some(entry) = self.ally_target_counts.iter_mut().find(|e| e.0 == tid) {
                    if is_blue {
                        entry.1 = entry.1.saturating_add(1);
                    } else {
                        entry.2 = entry.2.saturating_add(1);
                    }
                } else {
                    self.ally_target_counts.push((
                        tid,
                        if is_blue { 1 } else { 0 },
                        if is_blue { 0 } else { 1 },
                    ));
                }
                continue;
            }

            // 4. Otherwise march cleanly in single-file-ish formation along lane waypoints
            let cur_wp = self.map.lanes[0].waypoints[wp_idx.min(wp_len - 1)];
            let mut next_idx = wp_idx;
            if mpos.distance(cur_wp) < 3.0 {
                if mteam == Team::Blue && next_idx + 1 < wp_len {
                    next_idx += 1;
                } else if mteam == Team::Red && next_idx > 0 {
                    next_idx -= 1;
                }
            }
            let dest = self.map.lanes[0].waypoints[next_idx.min(wp_len - 1)]
                + lane_perp * (my_slot as f32 * 0.45);
            let me = &mut self.units[mid];
            me.lane_wp_idx = next_idx;
            if me.path.is_empty() || me.path.last().is_none_or(|&p| p.distance(dest) > 0.8) {
                me.path.clear();
                me.path.push(dest);
                me.path_index = 0;
            }
        }
    }

    /// Wave- and turret-aware MOBA Bot AI (3v3 ARAM & Sandbox F2):
    /// - Retreats immediately when targeted by an enemy turret or stepping under turret without minions
    /// - Seeks nearby Health Relics or fountain when low HP (<32%)
    /// - Fights visible enemy champions, pushes minions, and sieges vulnerable structures!
    fn step_sparring_ai(&mut self) {
        if self.tick % 12 != 0 {
            return;
        }
        self.unit_ids_scratch.clear();
        self.unit_ids_scratch.extend(self.units.keys());
        for si in 0..self.unit_ids_scratch.len() {
            let id = self.unit_ids_scratch[si];
            if self.human_units.contains(&id) {
                continue;
            }
            let Some(u) = self.units.get(id) else { continue };
            let UnitKind::Champion(champ) = u.kind else { continue };
            if !u.alive || u.forced_move.is_some() || u.cast_state.is_some() {
                continue;
            }
            let my_pos = u.pos;
            let my_team = u.team;
            let hp_pct = u.hp / u.stats.max_hp.max(1.0);
            let home = u.spawn_pos;

            // 1. Turret safety check: am I targeted by an enemy turret or inside turret range without minions?
            let under_danger_turret = self.units.values().any(|t| {
                if !t.alive || t.team == my_team || !matches!(t.kind, UnitKind::Turret { .. }) {
                    return false;
                }
                if t.attack_target == Some(id) {
                    return true;
                }
                let in_turret = t.pos.distance(my_pos) <= TURRET_RANGE + 0.8;
                if !in_turret {
                    return false;
                }
                let ally_minion_tanking = self.units.values().any(|m| {
                    m.alive
                        && m.team == my_team
                        && m.kind.is_minion()
                        && m.pos.distance(t.pos) <= TURRET_RANGE - 0.5
                });
                !ally_minion_tanking
            });

            if under_danger_turret {
                let retreat = my_pos + (home - my_pos).normalize_or_zero() * 8.0;
                self.order_move(id, retreat);
                continue;
            }

            // 2. Low HP: grab an available Health Relic or retreat toward home fountain
            if hp_pct < 0.32 {
                if let Some(relic) = self
                    .relics
                    .iter()
                    .filter(|r| r.available() && r.pos.distance(my_pos) < 18.0)
                    .min_by(|a, b| {
                        a.pos
                            .distance_squared(my_pos)
                            .total_cmp(&b.pos.distance_squared(my_pos))
                    })
                {
                    self.order_move(id, relic.pos);
                } else {
                    let retreat = my_pos + (home - my_pos).normalize_or_zero() * 10.0;
                    self.order_move(id, retreat);
                }
                continue;
            }

            // 3. Look for visible enemies (champions first if close, otherwise minions / structures)
            let target = self
                .units
                .iter()
                .filter(|&(_, e)| {
                    e.alive
                        && e.team != my_team
                        && e.team != Team::Neutral
                        && !e.structure_invulnerable
                        && self.vision.is_unit_visible_to(&self.map, my_team, e)
                        && e.pos.distance(my_pos) <= 13.5
                })
                .min_by(|(_, a), (_, b)| {
                    let prio = |k: UnitKind| {
                        if k.is_champion() {
                            0
                        } else if k.is_minion() {
                            1
                        } else {
                            2
                        }
                    };
                    prio(a.kind)
                        .cmp(&prio(b.kind))
                        .then_with(|| {
                            a.pos
                                .distance_squared(my_pos)
                                .total_cmp(&b.pos.distance_squared(my_pos))
                        })
                })
                .map(|(eid, e)| (eid, e.pos, e.kind));

            if let Some((tid, tpos, tkind)) = target {
                let dist = my_pos.distance(tpos);
                if tkind.is_champion()
                    && dist <= 10.5
                    && self.units[id].spells.slots[0].cooldown <= 0.0
                    && champ.has_full_kit()
                {
                    self.order_cast_spell(id, SpellSlot::Q, tpos, Some(tid));
                } else if tkind.is_champion()
                    && dist <= 8.5
                    && self.units[id].spells.slots[1].cooldown <= 0.0
                    && champ == ChampionId::Sylva
                {
                    self.order_cast_spell(id, SpellSlot::W, tpos, Some(tid));
                } else {
                    self.order_attack_unit(id, tid);
                }
            } else {
                // Advance safely behind our front-most allied minion wave (or bridge center)
                let rally = self
                    .units
                    .values()
                    .filter(|m| m.alive && m.team == my_team && m.kind.is_minion())
                    .max_by(|a, b| {
                        a.pos
                            .distance_squared(home)
                            .total_cmp(&b.pos.distance_squared(home))
                    })
                    .map(|m| m.pos + (home - m.pos).normalize_or_zero() * 2.5)
                    .unwrap_or(Vec2::ZERO);
                if my_pos.distance(rally) > 3.5 {
                    self.order_move(id, rally);
                }
            }
        }
    }
}

fn build_death_recap(
    now_tick: u64,
    hits: &[RecentDamageHit],
    cc_log: &[(u64, f32)],
    killer_net_id: u32,
    killer_kind: DeathSourceKind,
) -> DeathRecapData {
    let min_tick = now_tick.saturating_sub(crate::TICK_RATE as u64 * 12);
    let mut earliest = now_tick;
    let mut total_phys = 0.0_f32;
    let mut total_magic = 0.0_f32;
    let mut total_true = 0.0_f32;
    let mut sources: Vec<DeathRecapSource> = Vec::with_capacity(6);

    for h in hits.iter().filter(|h| h.tick >= min_tick) {
        if h.tick < earliest {
            earliest = h.tick;
        }
        match h.dmg_type {
            DamageType::Physical => total_phys += h.amount,
            DamageType::Magic => total_magic += h.amount,
            DamageType::True => total_true += h.amount,
        }
        // Group all minions into one bucket and turrets into one bucket; keep each champion separate
        let bucket_id = match h.source_kind {
            DeathSourceKind::Champion(_) => h.source_net_id,
            DeathSourceKind::Turret => u32::MAX - 1,
            DeathSourceKind::Minions => u32::MAX - 2,
            DeathSourceKind::Unknown => u32::MAX - 3,
        };
        let is_killer = match (h.source_kind, killer_kind) {
            (DeathSourceKind::Champion(_), DeathSourceKind::Champion(_)) => {
                h.source_net_id == killer_net_id
            }
            (a, b) => a == b,
        };
        if let Some(existing) = sources.iter_mut().find(|s| {
            let sid = match s.kind {
                DeathSourceKind::Champion(_) => s.source_net_id,
                DeathSourceKind::Turret => u32::MAX - 1,
                DeathSourceKind::Minions => u32::MAX - 2,
                DeathSourceKind::Unknown => u32::MAX - 3,
            };
            sid == bucket_id
        }) {
            match h.dmg_type {
                DamageType::Physical => existing.physical += h.amount,
                DamageType::Magic => existing.magic += h.amount,
                DamageType::True => existing.true_dmg += h.amount,
            }
            existing.is_killer |= is_killer;
        } else {
            let mut s = DeathRecapSource {
                source_net_id: h.source_net_id,
                kind: h.source_kind,
                physical: 0.0,
                magic: 0.0,
                true_dmg: 0.0,
                is_killer,
            };
            match h.dmg_type {
                DamageType::Physical => s.physical = h.amount,
                DamageType::Magic => s.magic = h.amount,
                DamageType::True => s.true_dmg = h.amount,
            }
            sources.push(s);
        }
    }

    sources.sort_by(|a, b| b.total().total_cmp(&a.total()));
    sources.truncate(5);

    let cc_duration: f32 = cc_log
        .iter()
        .filter(|&&(tk, _)| tk >= min_tick)
        .map(|&(_, d)| d)
        .sum();
    let combat_duration = ((now_tick.saturating_sub(earliest)) as f32 * crate::FIXED_DT).max(0.2);

    DeathRecapData {
        combat_duration,
        cc_duration,
        total_physical: total_phys,
        total_magic: total_magic,
        total_true: total_true,
        killer_kind: Some(killer_kind),
        sources,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FIXED_DT;
    use std::time::Instant;

    #[test]
    fn swap_champion_keep_state_never_heals_or_revives() {
        let mut world = World::new(GameMap::aram_bridge());
        let id = world.spawn_champion(ChampionId::Mongo, Team::Blue, Vec2::new(-40.0, -40.0));

        // Alive at 50% HP: keeps 50% of the new champion's max HP.
        let max = world.units[id].stats.max_hp;
        world.units[id].hp = max * 0.5;
        world.swap_champion_keep_state(id, ChampionId::Valkor);
        let u = &world.units[id];
        assert_eq!(u.kind, UnitKind::Champion(ChampionId::Valkor));
        assert!(u.alive);
        assert!((u.hp / u.stats.max_hp - 0.5).abs() < 1e-3);

        // Dead with 7 s left: stays dead with the same timer.
        world.units[id].alive = false;
        world.units[id].hp = 0.0;
        world.units[id].respawn_timer = 7.0;
        world.swap_champion_keep_state(id, ChampionId::Sylva);
        let u = &world.units[id];
        assert_eq!(u.kind, UnitKind::Champion(ChampionId::Sylva));
        assert!(!u.alive);
        assert_eq!(u.hp, 0.0);
        assert_eq!(u.respawn_timer, 7.0);
    }

    #[test]
    fn surrender_gives_enemy_the_win_and_freezes_the_match() {
        let mut world = World::new(GameMap::aram_bridge());
        world.step(FIXED_DT);
        world.surrender(Team::Blue);
        assert_eq!(world.winner, Some(Team::Red));
        assert!(world.events.iter().any(|e| matches!(e, SimEvent::MatchEnded { winner: Team::Red })));
        // A second surrender (other team) cannot flip the result.
        world.surrender(Team::Red);
        assert_eq!(world.winner, Some(Team::Red));
    }

    #[test]
    fn champion_swap_only_allowed_in_own_base_or_while_dead() {
        let mut world = World::new(GameMap::aram_bridge());
        let blue_spawn = world.map.blue_spawns[0];
        let id = world.spawn_champion(ChampionId::Mongo, Team::Blue, blue_spawn);
        assert!(world.can_swap_champion(id), "alive on own fountain");

        world.units[id].pos = Vec2::ZERO; // mid lane
        assert!(!world.can_swap_champion(id), "alive mid lane");

        world.units[id].pos = world.map.red_spawns[0];
        assert!(!world.can_swap_champion(id), "alive on the enemy fountain");

        world.units[id].pos = Vec2::ZERO;
        world.units[id].alive = false;
        assert!(world.can_swap_champion(id), "dead anywhere");
    }

    #[test]
    fn releasing_a_human_unit_hands_it_to_the_bot_ai() {
        let mut world = World::new(GameMap::aram_bridge());
        world.spawn_map_objectives();
        world.sparring_ai = true;
        let spawn = world.map.blue_spawns[0];
        let id = world.spawn_champion(ChampionId::Mongo, Team::Blue, spawn);
        world.human_units.push(id);
        for _ in 0..120 {
            world.step(FIXED_DT);
        }
        assert!(world.units[id].pos.distance(spawn) < 0.01, "human-controlled unit must not move by itself");

        // Player leaves: removing it from human_units lets the AI drive it.
        world.human_units.retain(|&h| h != id);
        for _ in 0..600 {
            world.step(FIXED_DT);
        }
        assert!(world.units[id].pos.distance(spawn) > 1.0, "bot AI should take over the released unit");
    }

    #[test]
    fn champion_respawn_scales_with_game_time_and_caps() {
        assert_eq!(champion_respawn_duration(0.0), RESPAWN_DURATION);
        assert_eq!(champion_respawn_duration(RESPAWN_SCALE_START_SECS), RESPAWN_DURATION);
        let one_min_later = champion_respawn_duration(RESPAWN_SCALE_START_SECS + 60.0);
        assert!((one_min_later - (RESPAWN_DURATION + RESPAWN_SCALE_PER_MIN)).abs() < 1e-4);
        assert_eq!(champion_respawn_duration(60.0 * 60.0), RESPAWN_DURATION_MAX);
        let mut prev = 0.0;
        for m in 0..60 {
            let d = champion_respawn_duration(m as f32 * 60.0);
            assert!(d >= prev && d <= RESPAWN_DURATION_MAX);
            prev = d;
        }
    }

    #[test]
    fn aram_bridge_spawns_and_center_are_walkable() {
        let map = GameMap::aram_bridge();
        assert!(map.is_world_walkable(Vec2::ZERO));
        for p in map.blue_spawns {
            assert!(map.is_world_walkable(p), "blue spawn {p:?} not walkable");
        }
        for p in map.red_spawns {
            assert!(map.is_world_walkable(p), "red spawn {p:?} not walkable");
        }
        assert!(!map.is_world_walkable(Vec2::new(-50.0, 50.0)));
        assert!(!map.is_world_walkable(Vec2::new(50.0, -50.0)));
    }

    #[test]
    fn stats_haste_mitigation_slow_priority_and_cc_rules() {
        let base = ChampionId::Valkor.meta().base_stats;
        let mut mods = StatModifiers::default();
        mods.ability_haste = 100.0;
        let sb = StatBlock::compute(&base, &mods);
        assert!((sb.effective_cooldown(10.0) - 5.0).abs() < 1e-4);
        assert!((resistance_multiplier(100.0) - 0.5).abs() < 1e-4);

        let mut bc = BuffContainer::default();
        // Tenacity 50% reduces Stun, never Airborne!
        bc.apply(BuffKind::Stun, None, 2.0, 1, 1, 0.0, 0.50);
        assert!((bc.buffs[0].remaining - 1.0).abs() < 1e-4);
        bc.apply(BuffKind::Airborne, None, 1.0, 1, 1, 0.0, 0.50);
        assert!((bc.buffs[1].remaining - 1.0).abs() < 1e-4);

        // Root blocks movement spells (dashes), allows non-movement spells & basic attacks
        let mut root_bc = BuffContainer::default();
        root_bc.apply(BuffKind::Root, None, 1.5, 1, 1, 0.0, 0.0);
        let (flags, _, _) = root_bc.evaluate();
        assert!(!flags.can_move());
        assert!(flags.can_basic_attack());
        assert!(flags.can_cast_spell(false));
        assert!(!flags.can_cast_spell(true));
    }

    #[test]
    fn basic_attack_windup_cancel_and_orb_walking_and_shields() {
        let mut world = World::new(GameMap::aram_bridge());
        let sylva = world.spawn_champion(ChampionId::Sylva, Team::Blue, Vec2::new(-2.0, 0.0));
        let dummy = world.spawn_dummy(Vec2::new(3.0, 0.0));
        world.units[dummy].shields.add(ShieldKind::All, 50.0, 3.0);

        // Start basic attack, then cancel BEFORE windup finishes -> 0 projectiles!
        world.order_attack_unit(sylva, dummy);
        world.step(FIXED_DT);
        world.step(FIXED_DT);
        assert!(world.units[sylva].windup_remaining > 0.0);
        world.order_move(sylva, Vec2::new(-4.0, 0.0));
        world.step(FIXED_DT);
        assert_eq!(world.projectiles.len(), 0);

        // Now complete windup -> fires arrow, hits shield first, then damages HP!
        world.order_attack_unit(sylva, dummy);
        for _ in 0..45 {
            world.step(FIXED_DT);
        }
        assert!(world.units[dummy].shields.total() < 50.0);
    }

    #[test]
    fn mongo_full_combo_q1_q2_w_e_r() {
        let mut world = World::new(GameMap::aram_bridge());
        let mongo = world.spawn_champion(ChampionId::Mongo, Team::Blue, Vec2::new(-4.0, -4.0));
        let ally = world.spawn_champion(ChampionId::Valkor, Team::Blue, Vec2::new(-6.0, -6.0));
        let enemy = world.spawn_champion(ChampionId::Sylva, Team::Red, Vec2::new(0.0, 0.0));
        let start_hp = world.units[enemy].hp;

        // Q1 skillshot marks enemy
        assert!(world.order_cast_spell(mongo, SpellSlot::Q, Vec2::ZERO, None));
        for _ in 0..35 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].hp < start_hp);
        assert!(world.units[mongo].spells.slots[0].recast_timer > 0.0);

        // Q2 recast dashes to enemy & strikes!
        let hp_before_q2 = world.units[enemy].hp;
        assert!(world.order_cast_spell(mongo, SpellSlot::Q, Vec2::ZERO, None));
        for _ in 0..30 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].hp < hp_before_q2);

        // E slows & damages around Mongo
        assert!(world.order_cast_spell(mongo, SpellSlot::E, Vec2::ZERO, None));
        for _ in 0..10 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].status.contains(StatusFlags::SLOWED));

        // R kicks enemy away!
        let pos_before_r = world.units[enemy].pos;
        assert!(world.order_cast_spell(mongo, SpellSlot::R, world.units[enemy].pos, Some(enemy)));
        for _ in 0..40 {
            world.step(FIXED_DT);
        }
        let d_r = world.units[enemy].pos.distance(pos_before_r);
        assert!(
            d_r > 4.0,
            "expected knockback > 4.0m, got {d_r:.2}m (mongo={:?}, enemy={:?}, alive={}, hp={:.1}, cd_r={:.2})",
            world.units[mongo].pos,
            world.units[enemy].pos,
            world.units[enemy].alive,
            world.units[enemy].hp,
            world.units[mongo].spells.slots[3].cooldown,
        );

        // W dashes to ally and shields both!
        assert!(world.order_cast_spell(mongo, SpellSlot::W, world.units[ally].pos, Some(ally)));
        for _ in 0..35 {
            world.step(FIXED_DT);
        }
        assert!(world.units[mongo].shields.total() > 0.0);
        assert!(world.units[ally].shields.total() > 0.0);
    }

    #[test]
    fn valkor_full_combo_q_reset_w_thorns_e_charge_r_knockup() {
        let mut world = World::new(GameMap::aram_bridge());
        let valkor = world.spawn_champion(ChampionId::Valkor, Team::Blue, Vec2::new(-3.0, -3.0));
        let enemy = world.spawn_champion(ChampionId::Mongo, Team::Red, Vec2::new(2.0, 2.0));

        // E charges into enemy and slows
        assert!(world.order_cast_spell(valkor, SpellSlot::E, Vec2::new(2.0, 2.0), None));
        for _ in 0..35 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].status.contains(StatusFlags::SLOWED));

        // Q resets attack timer and empowers next hit with stun
        world.units[valkor].attack_cooldown = 1.0;
        assert!(world.order_cast_spell(valkor, SpellSlot::Q, Vec2::ZERO, None));
        assert_eq!(world.units[valkor].attack_cooldown, 0.0);
        world.order_attack_unit(valkor, enemy);
        for _ in 0..30 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].status.contains(StatusFlags::STUNNED));

        // R seismic leap applies Airborne knockup in AoE
        assert!(world.order_cast_spell(valkor, SpellSlot::R, world.units[enemy].pos, None));
        for _ in 0..50 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].status.contains(StatusFlags::AIRBORNE));
    }

    #[test]
    fn sylva_w_volley_hits_once_per_target_and_e_roots_and_r_stuns() {
        let mut world = World::new(GameMap::aram_bridge());
        let sylva = world.spawn_champion(ChampionId::Sylva, Team::Blue, Vec2::new(-5.0, -5.0));
        let dummy = world.spawn_dummy(Vec2::new(0.0, 0.0));

        // W fires 7 arrows; dummy right in front must only take 1 hit (group_id deduplication!)
        assert!(world.order_cast_spell(sylva, SpellSlot::W, Vec2::ZERO, None));
        let mut dmg_hits = 0;
        for _ in 0..45 {
            world.step(FIXED_DT);
            for ev in &world.events {
                if matches!(ev, SimEvent::DamageDealt { target_net_id, .. } if *target_net_id == world.units[dummy].net_id) {
                    dmg_hits += 1;
                }
            }
        }
        assert_eq!(dmg_hits, 1, "Sylva W multi-arrow volley must hit each enemy at most once");

        // E roots enemy while Sylva dashes backward
        let sylva_start = world.units[sylva].pos;
        assert!(world.order_cast_spell(sylva, SpellSlot::E, Vec2::ZERO, None));
        for _ in 0..40 {
            world.step(FIXED_DT);
        }
        assert!(world.units[dummy].status.contains(StatusFlags::ROOTED));
        assert!(world.units[sylva].pos.distance(sylva_start) > 2.5);

        // R giant crystal arrow stuns
        assert!(world.order_cast_spell(sylva, SpellSlot::R, Vec2::ZERO, None));
        for _ in 0..45 {
            world.step(FIXED_DT);
        }
        assert!(world.units[dummy].status.contains(StatusFlags::STUNNED));
    }

    #[test]
    fn sim_tick_performance_with_60_units() {
        let mut world = World::new(GameMap::aram_bridge());
        for i in 0..60 {
            let t = (i as f32 / 60.0) * 60.0 - 30.0;
            let team = if i % 2 == 0 { Team::Blue } else { Team::Red };
            let champ = ChampionId::ALL[i % ChampionId::ALL.len()];
            let id = world.spawn_champion(champ, team, Vec2::new(t, t));
            world.order_move(id, Vec2::new(-t * 0.5, -t * 0.5));
        }

        let start = Instant::now();
        for _ in 0..120 {
            world.step(FIXED_DT);
        }
        let avg_us = start.elapsed().as_micros() as f64 / 120.0;
        assert!(avg_us < 2000.0, "tick too slow: {avg_us:.1} us");
    }

    #[test]
    fn structure_invulnerability_chain_and_nexus_victory() {
        let mut world = World::new(GameMap::aram_bridge());
        world.spawn_map_objectives();
        let attacker = world.spawn_champion(ChampionId::Mongo, Team::Blue, Vec2::ZERO);

        let red_outer = world
            .units
            .iter()
            .find(|(_, u)| u.team == Team::Red && matches!(u.kind, UnitKind::Turret { is_nexus_turret: false }))
            .unwrap()
            .0;
        let red_inhib = world
            .units
            .iter()
            .find(|(_, u)| u.team == Team::Red && u.kind == UnitKind::Inhibitor)
            .unwrap()
            .0;
        let red_nexus_turrets: Vec<UnitId> = world
            .units
            .iter()
            .filter(|(_, u)| u.team == Team::Red && matches!(u.kind, UnitKind::Turret { is_nexus_turret: true }))
            .map(|(id, _)| id)
            .collect();
        let red_nexus = world
            .units
            .iter()
            .find(|(_, u)| u.team == Team::Red && u.kind == UnitKind::Nexus)
            .unwrap()
            .0;

        // Initially only OuterTurret is vulnerable
        assert!(!world.units[red_outer].structure_invulnerable);
        assert!(world.units[red_inhib].structure_invulnerable);
        assert!(world.units[red_nexus].structure_invulnerable);

        // Destroy Outer -> Inhibitor becomes vulnerable
        world.queue_damage(DamageRequest {
            source: attacker,
            target: red_outer,
            raw_amount: 100_000.0,
            dmg_type: DamageType::True,
            is_basic_attack: false,
            is_crit: false,
        });
        world.step(FIXED_DT);
        assert!(!world.units[red_outer].alive);
        world.step(FIXED_DT);
        assert!(!world.units[red_inhib].structure_invulnerable);
        assert!(world.units[red_nexus].structure_invulnerable);

        // Destroy Inhibitor -> NexusTurrets become vulnerable, Nexus still protected
        world.queue_damage(DamageRequest {
            source: attacker,
            target: red_inhib,
            raw_amount: 100_000.0,
            dmg_type: DamageType::True,
            is_basic_attack: false,
            is_crit: false,
        });
        world.step(FIXED_DT);
        world.step(FIXED_DT);
        assert!(!world.units[red_inhib].alive);
        assert!(world.units[red_inhib].respawn_timer > 80.0);
        for &nt in &red_nexus_turrets {
            assert!(!world.units[nt].structure_invulnerable);
            world.queue_damage(DamageRequest {
                source: attacker,
                target: nt,
                raw_amount: 100_000.0,
                dmg_type: DamageType::True,
                is_basic_attack: false,
                is_crit: false,
            });
        }
        world.step(FIXED_DT);
        world.step(FIXED_DT);
        assert!(!world.units[red_nexus].structure_invulnerable);

        // Destroy Nexus -> Blue Team wins!
        world.queue_damage(DamageRequest {
            source: attacker,
            target: red_nexus,
            raw_amount: 100_000.0,
            dmg_type: DamageType::True,
            is_basic_attack: false,
            is_crit: false,
        });
        world.step(FIXED_DT);
        assert_eq!(world.winner, Some(Team::Blue));
    }

    #[test]
    fn turret_switches_aggro_when_champion_hits_ally_under_turret() {
        let mut world = World::new(GameMap::aram_bridge());
        world.spawn_map_objectives();
        let blue_outer = world
            .units
            .iter()
            .find(|(_, u)| u.team == Team::Blue && matches!(u.kind, UnitKind::Turret { is_nexus_turret: false }))
            .unwrap()
            .0;
        let tpos = world.units[blue_outer].pos;

        // Red minion enters first -> turret locks minion
        let red_minion = world.spawn_minion(UnitKind::MinionMelee, Team::Red, tpos + Vec2::new(4.0, 4.0));
        let blue_ally = world.spawn_champion(ChampionId::Sylva, Team::Blue, tpos + Vec2::new(2.0, 2.0));
        let red_champ = world.spawn_champion(ChampionId::Mongo, Team::Red, tpos + Vec2::new(5.0, 5.0));

        world.step(FIXED_DT);
        assert_eq!(world.units[blue_outer].attack_target, Some(red_minion));

        // Red champion damages Blue ally under turret -> turret immediately swaps aggro to Red champ!
        world.queue_damage(DamageRequest {
            source: red_champ,
            target: blue_ally,
            raw_amount: 40.0,
            dmg_type: DamageType::Physical,
            is_basic_attack: true,
            is_crit: false,
        });
        world.step(FIXED_DT);
        assert_eq!(world.units[blue_outer].attack_target, Some(red_champ));
    }

    #[test]
    fn minion_waves_spawn_and_produce_super_minions_when_inhib_falls() {
        let mut world = World::new(GameMap::aram_bridge());
        world.spawn_map_objectives();
        world.enable_waves = true;
        world.wave_timer = 0.05;

        // Destroy Red Inhibitor directly so Blue spawns a Super Minion!
        let red_inhib = world
            .units
            .iter()
            .find(|(_, u)| u.team == Team::Red && u.kind == UnitKind::Inhibitor)
            .unwrap()
            .0;
        world.units[red_inhib].alive = false;

        // Waves spawn staggered in single-file (0.68s apart like LoL) -> 280 ticks spawns full wave!
        for _ in 0..280 {
            world.step(FIXED_DT);
        }
        let blue_supers = world
            .units
            .values()
            .filter(|u| u.team == Team::Blue && u.kind == UnitKind::MinionSuper)
            .count();
        let red_minions = world
            .units
            .values()
            .filter(|u| u.team == Team::Red && u.kind.is_minion())
            .count();
        assert_eq!(blue_supers, 1, "Blue should spawn 1 Super Minion when Red Inhibitor is down");
        assert_eq!(red_minions, 6, "Standard wave should spawn 3 melee + 3 caster minions");
    }

    #[test]
    fn vision_bush_hiding_shared_bush_and_combat_reveal() {
        let mut world = World::new(GameMap::aram_bridge());
        let diag = Vec2::new(1.0, 1.0).normalize();
        let perp = Vec2::new(-1.0, 1.0).normalize();
        // Bush #1 center is at u = -7.0, v = 6.4
        let bush_pos = diag * -7.0 + perp * 6.4;
        let outside_pos = diag * -7.0 + perp * 1.0;

        let blue = world.spawn_champion(ChampionId::Mongo, Team::Blue, outside_pos);
        let red = world.spawn_champion(ChampionId::Sylva, Team::Red, bush_pos);
        assert!(world.units[red].in_bush != 0, "Red should be inside flank bush");

        world.vision.recompute(&world.map, &world.units);
        // 1. Blue outside cannot see Red inside the bush!
        assert!(!world.vision.is_unit_visible_to(&world.map, Team::Blue, &world.units[red]));

        // 2. Red attacks Blue from inside bush -> Red is briefly Revealed!
        world.queue_damage(DamageRequest {
            source: red,
            target: blue,
            raw_amount: 30.0,
            dmg_type: DamageType::Physical,
            is_basic_attack: true,
            is_crit: false,
        });
        world.step(FIXED_DT);
        assert!(world.vision.is_unit_visible_to(&world.map, Team::Blue, &world.units[red]));

        // 3. Remove Revealed and move Blue into the same bush -> Blue sees Red!
        world.units[red].buffs.remove_kind(BuffKind::Revealed);
        world.units[blue].pos = bush_pos + diag * 1.0;
        world.units[blue].in_bush = world.map.bush_at_world(world.units[blue].pos);
        world.vision.recompute(&world.map, &world.units);
        assert!(world.vision.is_unit_visible_to(&world.map, Team::Blue, &world.units[red]));
    }

    #[test]
    fn melee_attack_range_is_tight_and_isotropic() {
        let dirs = [
            Vec2::new(1.0, 1.0).normalize(),   // Top-right
            Vec2::new(-1.0, -1.0).normalize(), // Bottom-left
            Vec2::new(1.0, -1.0).normalize(),  // Top-left
            Vec2::new(-1.0, 1.0).normalize(),  // Bottom-right
        ];
        let mut engage_dists = Vec::new();
        for dir in dirs {
            let mut world = World::new(GameMap::aram_bridge());
            let dummy = world.spawn_dummy(Vec2::ZERO);
            let mongo = world.spawn_champion(ChampionId::Mongo, Team::Blue, dir * 5.0);
            world.order_attack_unit(mongo, dummy);
            for _ in 0..90 {
                world.step(FIXED_DT);
                if world.units[mongo].windup_remaining > 0.0 {
                    engage_dists.push(world.units[mongo].pos.distance(world.units[dummy].pos));
                    break;
                }
            }
        }
        assert_eq!(engage_dists.len(), 4);
        let max_d = engage_dists.iter().copied().fold(0.0_f32, f32::max);
        let min_d = engage_dists.iter().copied().fold(f32::INFINITY, f32::min);
        assert!(
            max_d <= 2.55,
            "melee center-to-center engage should be tight (<=2.55m), got {max_d:.3}m"
        );
        assert!(
            (max_d - min_d) < 0.05,
            "melee engage distance must be isotropic across all quadrants: {engage_dists:?}"
        );
    }

    #[test]
    fn mongo_q_kill_clears_recast_and_prevents_cd_reset_spam() {
        let mut world = World::new(GameMap::aram_bridge());
        let mongo = world.spawn_champion(ChampionId::Mongo, Team::Blue, Vec2::new(-4.0, -4.0));
        let low_minion = world.spawn_minion(UnitKind::MinionCaster, Team::Red, Vec2::ZERO);
        world.units[low_minion].hp = 10.0;

        // 1. Q1 kills the low-HP minion on impact -> recast window MUST be cleared immediately!
        assert!(world.order_cast_spell(mongo, SpellSlot::Q, Vec2::ZERO, None));
        for _ in 0..30 {
            world.step(FIXED_DT);
        }
        assert!(world.units.get(low_minion).is_none(), "killed minion should be pruned");
        assert_eq!(world.units[mongo].spells.slots[0].recast_timer, 0.0);
        assert!(world.units[mongo].spells.slots[0].recast_target.is_none());
        assert!(world.units[mongo].spells.slots[0].cooldown > 1.0);

        // Spamming Q while on CD must be rejected and spawn ZERO extra projectiles!
        assert!(!world.order_cast_spell(mongo, SpellSlot::Q, Vec2::ZERO, None));
        world.step(FIXED_DT);
        assert_eq!(world.projectiles.len(), 0);

        // 2. Q1 hits a healthy enemy (unlocking Q2 recast), then enemy dies -> recast clears!
        world.units[mongo].spells.slots[0].cooldown = 0.0;
        let enemy = world.spawn_champion(ChampionId::Sylva, Team::Red, Vec2::ZERO);
        assert!(world.order_cast_spell(mongo, SpellSlot::Q, Vec2::ZERO, None));
        for _ in 0..30 {
            world.step(FIXED_DT);
        }
        assert!(world.units[mongo].spells.slots[0].recast_timer > 0.0);
        world.units[enemy].alive = false;
        world.step(FIXED_DT);
        assert_eq!(world.units[mongo].spells.slots[0].recast_timer, 0.0);
        assert!(!world.order_cast_spell(mongo, SpellSlot::Q, Vec2::ZERO, None));
    }

    #[test]
    fn mongo_q2_recast_respects_max_range() {
        let mut world = World::new(GameMap::aram_bridge());
        let mongo = world.spawn_champion(ChampionId::Mongo, Team::Blue, Vec2::new(-4.0, -4.0));
        let _enemy = world.spawn_champion(ChampionId::Sylva, Team::Red, Vec2::ZERO);

        assert!(world.order_cast_spell(mongo, SpellSlot::Q, Vec2::ZERO, None));
        for _ in 0..30 {
            world.step(FIXED_DT);
        }
        assert!(world.units[mongo].spells.slots[0].recast_timer > 0.0);

        // Move Mongo outside Q2_RECAST_RANGE (14.0m) -> recast rejected, mark preserved!
        world.units[mongo].pos = Vec2::new(-14.0, -14.0); // ~19.8m away
        assert!(!world.order_cast_spell(mongo, SpellSlot::Q, Vec2::ZERO, None));
        assert!(world.units[mongo].spells.slots[0].recast_timer > 0.0);
        assert!(world.units[mongo].forced_move.is_none());

        // Move back inside Q2_RECAST_RANGE -> recast dash succeeds!
        world.units[mongo].pos = Vec2::new(-8.0, -8.0); // ~11.3m away
        assert!(world.order_cast_spell(mongo, SpellSlot::Q, Vec2::ZERO, None));
        assert!(world.units[mongo].forced_move.is_some());
    }

    #[test]
    fn mongo_w_and_r_strict_targeting_rules() {
        let mut world = World::new(GameMap::aram_bridge());
        world.spawn_map_objectives();
        let mongo = world.spawn_champion(ChampionId::Mongo, Team::Blue, Vec2::new(0.0, 0.0));
        let ally_minion = world.spawn_minion(UnitKind::MinionMelee, Team::Blue, Vec2::new(3.0, 0.0));
        let enemy_minion = world.spawn_minion(UnitKind::MinionMelee, Team::Red, Vec2::new(2.0, 0.0));
        let enemy_champ = world.spawn_champion(ChampionId::Sylva, Team::Red, Vec2::new(2.2, 0.0));
        let blue_turret = world
            .units
            .iter()
            .find(|(_, u)| u.team == Team::Blue && matches!(u.kind, UnitKind::Turret { .. }))
            .unwrap()
            .0;

        let start_mana = world.units[mongo].mana;

        // 1. Mongo W at thin air, enemy, or allied turret MUST fail (0 mana, 0 CD!)
        assert!(!world.order_cast_spell(mongo, SpellSlot::W, Vec2::new(4.0, 0.0), None));
        assert!(!world.order_cast_spell(mongo, SpellSlot::W, Vec2::new(2.2, 0.0), Some(enemy_champ)));
        assert!(!world.order_cast_spell(mongo, SpellSlot::W, world.units[blue_turret].pos, Some(blue_turret)));
        assert_eq!(world.units[mongo].mana, start_mana);
        assert_eq!(world.units[mongo].spells.slots[1].cooldown, 0.0);

        // 2. Mongo W self-cast (Alt+W / hover self) succeeds with shield and no dash!
        assert!(world.order_cast_spell(mongo, SpellSlot::W, Vec2::ZERO, Some(mongo)));
        assert!(world.units[mongo].shields.total() > 0.0);
        assert!(world.units[mongo].forced_move.is_none());

        // 3. Mongo W on allied minion dashes & shields!
        world.units[mongo].spells.slots[1].cooldown = 0.0;
        assert!(world.order_cast_spell(mongo, SpellSlot::W, Vec2::new(3.0, 0.0), Some(ally_minion)));
        assert!(world.units[mongo].forced_move.is_some());
        world.units[mongo].forced_move = None;

        // 4. Mongo R at thin air or enemy minion MUST fail (0 CD!)
        assert!(!world.order_cast_spell(mongo, SpellSlot::R, Vec2::new(2.0, 0.0), None));
        assert!(!world.order_cast_spell(mongo, SpellSlot::R, Vec2::new(2.0, 0.0), Some(enemy_minion)));
        assert_eq!(world.units[mongo].spells.slots[3].cooldown, 0.0);

        // 5. Mongo R on enemy champion succeeds!
        assert!(world.order_cast_spell(mongo, SpellSlot::R, Vec2::new(2.2, 0.0), Some(enemy_champ)));
        assert!(world.units[mongo].spells.slots[3].cooldown > 0.0);
    }

    #[test]
    fn solid_bodyblock_steers_around_without_pushing_stationary_champion() {
        let mut world = World::new(GameMap::aram_bridge());
        let blocker = world.spawn_champion(ChampionId::Valkor, Team::Blue, Vec2::new(0.0, 0.0));
        let mover = world.spawn_champion(ChampionId::Mongo, Team::Blue, Vec2::new(-3.0, 0.0));
        let blocker_start = world.units[blocker].pos;

        // Walk straight through where Valkor is standing toward (+3, 0)
        assert!(world.order_move(mover, Vec2::new(3.0, 0.0)));
        let mut max_lateral = 0.0_f32;
        for _ in 0..90 {
            world.step(FIXED_DT);
            max_lateral = max_lateral.max(world.units[mover].pos.y.abs());
            let d = world.units[mover].pos.distance(world.units[blocker].pos);
            let min_d = world.units[mover].radius + world.units[blocker].radius;
            assert!(
                d >= min_d - 0.08,
                "mover penetrated solid champion! dist={d:.3} < min_d={min_d:.3}"
            );
        }

        // Stationary champion MUST NOT be pushed!
        assert!(
            world.units[blocker].pos.distance(blocker_start) < 0.01,
            "stationary champion was pushed to {:?}",
            world.units[blocker].pos
        );
        // Mover must have steered laterally around the blocker and reached the other side!
        assert!(max_lateral > 0.65, "mover should curve around blocker, max_y={max_lateral:.2}");
        assert!(
            world.units[mover].pos.x > 1.8,
            "mover should pass around blocker to goal, pos={:?}",
            world.units[mover].pos
        );
    }

    #[test]
    fn ghosted_buff_ignores_minion_and_champion_block() {
        let mut world = World::new(GameMap::aram_bridge());
        let minion = world.spawn_minion(UnitKind::MinionMelee, Team::Blue, Vec2::new(-0.8, 0.0));
        let champ = world.spawn_champion(ChampionId::Valkor, Team::Blue, Vec2::new(0.8, 0.0));
        // Root the minion in place so lane AI doesn't march it away during the test
        world.units[minion]
            .buffs
            .apply(BuffKind::Root, Some(minion), 5.0, 1, 1, 0.0, 0.0);
        let mover = world.spawn_champion(ChampionId::Mongo, Team::Blue, Vec2::new(-3.0, 0.0));
        world.units[mover]
            .buffs
            .apply(BuffKind::Ghosted, Some(mover), 5.0, 1, 1, 0.0, 0.0);
        world.units[mover].recompute_stats();
        assert!(world.units[mover].status.contains(StatusFlags::GHOSTED));

        assert!(world.order_move(mover, Vec2::new(3.0, 0.0)));
        let mut max_lateral = 0.0_f32;
        for _ in 0..70 {
            world.step(FIXED_DT);
            max_lateral = max_lateral.max(world.units[mover].pos.y.abs());
        }
        assert!(
            max_lateral < 0.05,
            "Ghosted champion should walk straight through minion & champion without detour, max_y={max_lateral:.3}"
        );
        assert!(world.units[mover].pos.x > 2.5);
        assert!(world.units[minion].pos.distance(Vec2::new(-0.8, 0.0)) < 0.01);
        assert!(world.units[champ].pos.distance(Vec2::new(0.8, 0.0)) < 0.01);
    }

    #[test]
    fn dash_away_clears_basic_attack_lock() {
        let mut world = World::new(GameMap::aram_bridge());
        let mongo = world.spawn_champion(ChampionId::Mongo, Team::Blue, Vec2::new(0.0, 0.0));
        let ally = world.spawn_champion(ChampionId::Valkor, Team::Blue, Vec2::new(-5.0, -5.0));
        let enemy = world.spawn_champion(ChampionId::Sylva, Team::Red, Vec2::new(1.8, 1.8));

        // Lock basic attack onto enemy
        assert!(world.order_attack_unit(mongo, enemy));
        world.step(FIXED_DT);
        assert_eq!(world.units[mongo].attack_target, Some(enemy));

        // Dash away to ally using Mongo W -> MUST unlock basic attack so Mongo doesn't walk back!
        assert!(world.order_cast_spell(mongo, SpellSlot::W, world.units[ally].pos, Some(ally)));
        for _ in 0..45 {
            world.step(FIXED_DT);
        }
        assert_eq!(world.units[mongo].attack_target, None);
        assert!(
            world.units[mongo].pos.distance(world.units[ally].pos) < 2.2,
            "Mongo should stay near ally after W disengage, pos={:?}",
            world.units[mongo].pos
        );
    }

    #[test]
    fn wave_spawns_staggered_and_forms_front_and_back_lines() {
        let mut world = World::new(GameMap::aram_bridge());
        world.spawn_map_objectives();
        world.enable_waves = true;
        world.wave_timer = 0.05;

        // 1. After 0.25s only the first minion per side should be spawned (staggered single-file!)
        for _ in 0..15 {
            world.step(FIXED_DT);
        }
        let early_blue = world
            .units
            .values()
            .filter(|u| u.team == Team::Blue && u.kind.is_minion())
            .count();
        assert_eq!(early_blue, 1, "wave should spawn staggered one-by-one, got {early_blue}");

        // 2. Let the two waves march to the center and engage (~13 seconds)
        for _ in 0..760 {
            world.step(FIXED_DT);
        }

        let diag = Vec2::new(1.0, 1.0).normalize();
        let perp = Vec2::new(-1.0, 1.0).normalize();

        let blue_melees: Vec<Vec2> = world
            .units
            .values()
            .filter(|u| u.alive && u.team == Team::Blue && u.kind == UnitKind::MinionMelee)
            .map(|u| u.pos)
            .collect();
        let blue_casters: Vec<Vec2> = world
            .units
            .values()
            .filter(|u| u.alive && u.team == Team::Blue && u.kind == UnitKind::MinionCaster)
            .map(|u| u.pos)
            .collect();

        assert!(!blue_melees.is_empty(), "Blue melees should be fighting at center");
        assert_eq!(blue_casters.len(), 3, "All 3 Blue casters should be alive in the backline");

        let avg_melee_u: f32 =
            blue_melees.iter().map(|p| p.dot(diag)).sum::<f32>() / blue_melees.len() as f32;
        let avg_caster_u: f32 =
            blue_casters.iter().map(|p| p.dot(diag)).sum::<f32>() / blue_casters.len() as f32;
        let wave_pocket = avg_melee_u - avg_caster_u;
        assert!(
            wave_pocket >= 3.0,
            "Expected clear Wave Pocket (>=3.0m) between melees and casters, got {wave_pocket:.2}m"
        );

        let caster_lats: Vec<f32> = blue_casters.iter().map(|p| p.dot(perp)).collect();
        let caster_spread = caster_lats.iter().copied().fold(f32::NEG_INFINITY, f32::max)
            - caster_lats.iter().copied().fold(f32::INFINITY, f32::min);
        assert!(
            caster_spread >= 2.2,
            "Casters should fan out laterally (>=2.2m spread), got {caster_spread:.2}m (lats={caster_lats:?})"
        );
    }

    #[test]
    fn champion_walks_cleanly_through_clashing_minion_wave() {
        let mut world = World::new(GameMap::aram_bridge());
        world.spawn_map_objectives();
        world.enable_waves = true;
        world.wave_timer = 0.05;

        // Let the two waves clash at the center of the bridge
        for _ in 0..760 {
            world.step(FIXED_DT);
        }

        let diag = Vec2::new(1.0, 1.0).normalize();
        let perp = Vec2::new(-1.0, 1.0).normalize();
        let start = diag * -2.0 - perp * 5.0;
        let goal = diag * -2.0 + perp * 5.0;

        let mongo = world.spawn_champion(ChampionId::Mongo, Team::Blue, start);
        assert!(world.order_move(mongo, goal));
        for _ in 0..150 {
            world.step(FIXED_DT);
        }
        let dist_to_goal = world.units[mongo].pos.distance(goal);
        assert!(
            dist_to_goal < 1.2,
            "Champion should walk cleanly across the clashing minion wave without getting trapped! dist={dist_to_goal:.2}m pos={:?}",
            world.units[mongo].pos
        );
    }

    #[test]
    fn turret_last_hit_math_on_melee_caster_and_cannon_minions() {
        let mut world = World::new(GameMap::aram_bridge());
        world.spawn_map_objectives();
        let blue_outer = world
            .units
            .iter()
            .find(|(_, u)| u.team == Team::Blue && matches!(u.kind, UnitKind::Turret { is_nexus_turret: false }))
            .unwrap()
            .0;
        let tpos = world.units[blue_outer].pos;

        // 1. Melee minion takes exactly 45% max HP per turret shot -> 2 shots leave ~10% HP!
        let melee = world.spawn_minion(UnitKind::MinionMelee, Team::Red, tpos + Vec2::new(3.5, 3.5));
        let melee_max = world.units[melee].max_hp();
        world.units[blue_outer].attack_cooldown = 10.0;
        world.fire_basic_attack(blue_outer, melee);
        for _ in 0..25 {
            world.step(FIXED_DT);
        }
        world.units[blue_outer].attack_cooldown = 10.0;
        world.fire_basic_attack(blue_outer, melee);
        for _ in 0..25 {
            world.step(FIXED_DT);
        }
        let melee_ratio = world.units[melee].hp / melee_max;
        assert!(
            (melee_ratio - 0.10).abs() < 0.03,
            "2 turret shots should leave Melee at ~10% HP for 1-auto last hit, got {:.1}%",
            melee_ratio * 100.0
        );

        // 2. Caster minion takes exactly 70% max HP per turret shot -> 1 shot leaves ~30% HP!
        let caster = world.spawn_minion(UnitKind::MinionCaster, Team::Red, tpos + Vec2::new(4.5, 4.5));
        let caster_max = world.units[caster].max_hp();
        world.units[blue_outer].attack_cooldown = 10.0;
        world.fire_basic_attack(blue_outer, caster);
        for _ in 0..25 {
            world.step(FIXED_DT);
        }
        let caster_ratio = world.units[caster].hp / caster_max;
        assert!(
            (caster_ratio - 0.30).abs() < 0.03,
            "1 turret shot should leave Caster at ~30% HP, got {:.1}%",
            caster_ratio * 100.0
        );
    }

    #[test]
    fn turret_dive_juggling_keeps_first_tank_and_preserves_heat() {
        let mut world = World::new(GameMap::aram_bridge());
        world.spawn_map_objectives();
        let blue_outer = world
            .units
            .iter()
            .find(|(_, u)| u.team == Team::Blue && matches!(u.kind, UnitKind::Turret { is_nexus_turret: false }))
            .unwrap()
            .0;
        let tpos = world.units[blue_outer].pos;

        let ally_def = world.spawn_champion(ChampionId::Sylva, Team::Blue, tpos + Vec2::new(-1.5, -1.5));
        let diver1 = world.spawn_champion(ChampionId::Valkor, Team::Red, tpos + Vec2::new(4.0, 4.0));
        let diver2 = world.spawn_champion(ChampionId::Mongo, Team::Red, tpos + Vec2::new(4.8, 3.5));

        // Diver 1 hits defender -> turret locks Diver 1
        world.queue_damage(DamageRequest {
            source: diver1,
            target: ally_def,
            raw_amount: 30.0,
            dmg_type: DamageType::Physical,
            is_basic_attack: true,
            is_crit: false,
        });
        world.step(FIXED_DT);
        assert_eq!(world.units[blue_outer].attack_target, Some(diver1));

        // Let turret fire 2 shots at Diver 1 so Warming Up reaches 2 stacks!
        for _ in 0..110 {
            world.step(FIXED_DT);
        }
        assert!(
            world.units[blue_outer].turret_ramp >= 2,
            "turret should warm up to >=2 stacks on Diver 1, got {}",
            world.units[blue_outer].turret_ramp
        );

        // Diver 2 hits defender while Diver 1 is STILL tanking -> turret MUST stay on Diver 1!
        world.queue_damage(DamageRequest {
            source: diver2,
            target: ally_def,
            raw_amount: 30.0,
            dmg_type: DamageType::Physical,
            is_basic_attack: true,
            is_crit: false,
        });
        world.step(FIXED_DT);
        assert_eq!(
            world.units[blue_outer].attack_target,
            Some(diver1),
            "First Diver Locks: Diver 2 must NOT steal turret aggro while Diver 1 is still in range"
        );

        // Now Diver 1 walks out of range -> turret switches to Diver 2 AND PRESERVES heat!
        let heat_before = world.units[blue_outer].turret_ramp;
        world.units[diver1].pos = tpos + Vec2::new(14.0, 14.0);
        world.step(FIXED_DT);
        assert_eq!(world.units[blue_outer].attack_target, Some(diver2));
        assert_eq!(
            world.units[blue_outer].turret_ramp, heat_before,
            "Warming Up heat MUST NOT reset when switching from Diver 1 to Diver 2!"
        );
    }

    #[test]
    fn turret_shot_fizzles_when_turret_is_destroyed_mid_flight() {
        let mut world = World::new(GameMap::aram_bridge());
        world.spawn_map_objectives();
        let blue_outer = world
            .units
            .iter()
            .find(|(_, u)| u.team == Team::Blue && matches!(u.kind, UnitKind::Turret { is_nexus_turret: false }))
            .unwrap()
            .0;
        let tpos = world.units[blue_outer].pos;
        let enemy = world.spawn_champion(ChampionId::Mongo, Team::Red, tpos + Vec2::new(6.0, 6.0));
        let start_hp = world.units[enemy].hp;

        // Turret fires shot at Mongo, then turret is immediately destroyed while shot is mid-flight!
        world.fire_basic_attack(blue_outer, enemy);
        assert_eq!(world.projectiles.len(), 1);
        world.units[blue_outer].alive = false;

        for _ in 0..30 {
            world.step(FIXED_DT);
        }
        assert_eq!(world.projectiles.len(), 0);
        assert_eq!(
            world.units[enemy].hp, start_hp,
            "Turret projectile MUST fizzle with 0 damage when turret dies mid-flight!"
        );
    }

    #[test]
    fn clicking_outside_map_walks_to_edge_and_stops_cleanly() {
        let mut world = World::new(GameMap::aram_bridge());
        let mongo = world.spawn_champion(ChampionId::Mongo, Team::Blue, Vec2::new(0.0, 0.0));

        // Click outside the walkable bridge deck (off the parapet into the valley)
        let outside_click = Vec2::new(-14.0, 14.0);
        assert!(!world.map.is_world_walkable(outside_click));
        assert!(world.order_move(mongo, outside_click));

        for _ in 0..200 {
            world.step(FIXED_DT);
        }

        let u = &world.units[mongo];
        assert!(
            u.pos.length() > 4.0,
            "Champion should walk toward the bridge edge, pos={:?}",
            u.pos
        );
        assert!(
            world.map.is_world_walkable(u.pos),
            "Champion must remain on walkable bridge terrain, pos={:?}",
            u.pos
        );
        assert!(
            !u.is_moving() && u.vel.length_squared() < 1e-4 && u.anim_state == AnimState::Idle,
            "Champion must stop cleanly at the edge instead of running against the wall forever! moving={} vel={:?} anim={:?}",
            u.is_moving(),
            u.vel,
            u.anim_state
        );

        // Clicking outside the map again while already at the edge must NOT run into the wall!
        world.order_move(mongo, outside_click);
        for _ in 0..40 {
            world.step(FIXED_DT);
        }
        let u2 = &world.units[mongo];
        assert!(
            !u2.is_moving() && u2.anim_state == AnimState::Idle,
            "Repeated off-bridge click at the edge should stay idle, moving={} anim={:?}",
            u2.is_moving(),
            u2.anim_state
        );
    }
}
