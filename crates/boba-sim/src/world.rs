use crate::buffs::{BuffContainer, BuffKind, ShieldKind, ShieldPool, StatusFlags};
use crate::champions::{ChampionId, execute_spell};
use crate::events::{
    AnimState, DamageRequest, DamageType, HealRequest, ProjectileVisual, SimEvent, StatusPopupKind,
    ZoneVisual,
};
use crate::map::{GameMap, TileKind};
use crate::pathfinding::{Pathfinder, has_line_of_sight};
use crate::projectiles::{
    Projectile, ProjectileEffect, ProjectileHitFilter, ProjectileId, ProjectileKind,
};
use crate::spatial::SpatialHash;
use crate::spells::{
    AreaZone, BufferedInput, CastState, ForcedMove, ForcedMoveArrival, ForcedMoveKind, SpellBook,
    SpellSlot, ZoneId,
};
use crate::stats::{BaseStats, StatBlock, StatModifiers, resistance_multiplier};
use glam::Vec2;
use serde::{Deserialize, Serialize};
use slotmap::{SlotMap, new_key_type};

new_key_type! {
    pub struct UnitId;
}

const INPUT_BUFFER_WINDOW: f32 = 0.18;
const RESPAWN_DURATION: f32 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Team {
    Neutral = 0,
    Blue = 1,
    Red = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitKind {
    Champion(ChampionId),
    Dummy,
    MinionMelee,
    MinionCaster,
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
    pub attack_move_dest: Option<Vec2>,
    pub attack_cooldown: f32,
    pub windup_remaining: f32,
    pub windup_duration: f32,
    pub windup_target: Option<UnitId>,
    pub swing_visual_timer: f32,
    pub repath_timer: f32,

    // Spell Casting & Input Buffering
    pub cast_state: Option<CastState>,
    pub buffered_input: Option<BufferedInput>,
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
        let (status, mods, primary_cc) = self.buffs.evaluate();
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

pub struct World {
    pub tick: u64,
    pub map: GameMap,
    pub units: SlotMap<UnitId, Unit>,
    pub projectiles: SlotMap<ProjectileId, Projectile>,
    pub zones: SlotMap<ZoneId, AreaZone>,
    pub events: Vec<SimEvent>,
    pub sparring_ai: bool,
    pub human_units: Vec<UnitId>,

    next_net_id: u32,
    next_group_id: u32,
    pathfinder: Pathfinder,
    spatial: SpatialHash,
    query_scratch: Vec<UnitId>,
    separation_scratch: Vec<(UnitId, Vec2)>,
    damage_queue: Vec<DamageRequest>,
    heal_queue: Vec<HealRequest>,
    group_hits: Vec<(u32, UnitId)>,
    rng_state: u64,
}

impl World {
    pub fn new(map: GameMap) -> Self {
        let pf = Pathfinder::new(map.width, map.height);
        let spatial = SpatialHash::new(
            map.origin,
            map.width as f32 * map.cell_size,
            map.height as f32 * map.cell_size,
            4.0,
        );
        Self {
            tick: 0,
            map,
            units: SlotMap::with_capacity_and_key(64),
            projectiles: SlotMap::with_capacity_and_key(128),
            zones: SlotMap::with_capacity_and_key(32),
            events: Vec::with_capacity(64),
            sparring_ai: false,
            human_units: Vec::with_capacity(10),
            next_net_id: 1,
            next_group_id: 1,
            pathfinder: pf,
            spatial,
            query_scratch: Vec::with_capacity(32),
            separation_scratch: Vec::with_capacity(64),
            damage_queue: Vec::with_capacity(64),
            heal_queue: Vec::with_capacity(32),
            group_hits: Vec::with_capacity(64),
            rng_state: 0xB0BA_C0DE_1234_5678,
        }
    }

    pub fn new_aram_sandbox() -> (Self, UnitId) {
        let map = GameMap::aram_bridge();
        let mut world = Self::new(map);

        // Start right near mid-bridge on Blue side for instant combat testing
        let player_id = world.spawn_champion(ChampionId::Mongo, Team::Blue, Vec2::new(-12.0, -12.0));
        world.human_units.push(player_id);

        // Allied champions (for Mongo W Safeguard dash + teamfight sparring!)
        world.spawn_champion(ChampionId::Valkor, Team::Blue, Vec2::new(-8.0, -13.0));
        world.spawn_champion(ChampionId::Sylva, Team::Blue, Vec2::new(-14.0, -8.0));

        // Enemy champions across the center medallion
        world.spawn_champion(ChampionId::Valkor, Team::Red, Vec2::new(6.0, 5.0));
        world.spawn_champion(ChampionId::Sylva, Team::Red, Vec2::new(11.0, 7.0));
        world.spawn_champion(ChampionId::Mongo, Team::Red, Vec2::new(8.0, 11.0));

        // 2 Immortal Target Dummies near mid-bridge for DPS & combo testing
        world.spawn_dummy(Vec2::new(-2.0, 3.0));
        world.spawn_dummy(Vec2::new(3.0, -2.0));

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
            cast_state: None,
            buffered_input: None,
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
            cast_state: None,
            buffered_input: None,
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
        let mut path = std::mem::take(&mut unit.path);
        let ok = self.pathfinder.find_path(&self.map, start, target, &mut path);
        unit.path = path;
        unit.path_index = 0;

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
        if !u.alive || !t.alive || id == target || t.team == u.team {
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
        let ok = self.order_move(id, dest);
        if let Some(u) = self.units.get_mut(id) {
            u.attack_move_dest = Some(dest);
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
        let is_recast = slot_state.recast_timer > 0.0;

        let cd_ready = is_recast || slot_state.cooldown <= 0.0;
        let cd_almost_ready = !is_recast && slot_state.cooldown <= INPUT_BUFFER_WINDOW;
        let mana_ok = is_recast || u.mana >= spec.mana_cost;
        let is_movement = spec.is_movement || (champ == ChampionId::Mongo && slot == SpellSlot::Q && is_recast);

        let busy = u.cast_state.is_some() || u.forced_move.is_some();
        let can_cast_now = cd_ready && mana_ok && !busy && u.status.can_cast_spell(is_movement);

        if !can_cast_now {
            // Buffer the cast if busy or just shy of cooldown
            if mana_ok && (busy || cd_almost_ready || !u.status.can_cast_spell(is_movement)) {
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
        let (is_recast, cast_time) = {
            let Some(u) = self.units.get_mut(id) else { return };
            let is_recast = u.spells.slots[slot.index()].recast_timer > 0.0;
            if !is_recast {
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
        if !u.alive {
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
                if u.alive && u.team != my_team && !u.status.contains(StatusFlags::UNTARGETABLE) {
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

        // 0. Rebuild spatial hash at tick start for accurate O(1) combat queries
        self.rebuild_spatial_hash();

        // 1. Optional sandbox sparring AI (toggle F2)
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

        // 8. Resolve queued damage & heals deterministically
        self.flush_combat_queues();

        // 9. Update animation state & visual heights
        self.update_anim_states();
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
        let unit_ids: Vec<UnitId> = self.units.keys().collect();
        for id in unit_ids {
            let Some(u) = self.units.get_mut(id) else { continue };
            u.anim_time += dt;
            if u.hit_flash_timer > 0.0 {
                u.hit_flash_timer = (u.hit_flash_timer - dt).max(0.0);
            }

            if !u.alive {
                u.vel = Vec2::ZERO;
                u.respawn_timer -= dt;
                if u.respawn_timer <= 0.0 {
                    u.alive = true;
                    u.respawn_timer = 0.0;
                    u.pos = self.map.resolve_wall_collision(u.spawn_pos, u.radius);
                    u.height = 0.0;
                    u.buffs.clear();
                    u.shields.clear();
                    u.forced_move = None;
                    u.cast_state = None;
                    u.attack_target = None;
                    u.recompute_stats();
                    u.hp = u.stats.max_hp;
                    u.mana = u.stats.max_mana;
                }
                continue;
            }

            u.time_since_damaged += dt;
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
            let (gx, gy) = self.map.world_to_grid(u.pos);
            let on_own_fountain = matches!(
                (u.team, self.map.tile_at(gx, gy)),
                (Team::Blue, TileKind::FountainBlue) | (Team::Red, TileKind::FountainRed)
            );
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
        let unit_ids: Vec<UnitId> = self.units.keys().collect();
        for id in unit_ids {
            let mut completed: Option<(ChampionId, SpellSlot, Vec2, Option<UnitId>)> = None;
            if let Some(u) = self.units.get_mut(id) {
                if !u.alive {
                    u.cast_state = None;
                    continue;
                }
                if let Some(cs) = &mut u.cast_state {
                    cs.remaining -= dt;
                    if cs.remaining <= 0.0 {
                        if let UnitKind::Champion(champ) = u.kind {
                            completed = Some((champ, cs.slot, cs.target_pos, cs.target_unit));
                        }
                        u.cast_state = None;
                    }
                }
            }

            if let Some((champ, slot, target_pos, target_unit)) = completed {
                execute_spell(self, id, champ, slot, target_pos, target_unit);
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
        let unit_ids: Vec<UnitId> = self.units.keys().collect();
        for id in unit_ids {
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
                self.units[id].forced_move = None;
                self.units[id].forced_move_hits.clear();
                self.units[id].height = 0.0;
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
        let unit_ids: Vec<UnitId> = self.units.keys().collect();
        for id in unit_ids {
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
                let target_valid = target_id.is_some_and(|tid| {
                    self.units.get(tid).is_some_and(|t| {
                        t.alive && !t.status.contains(StatusFlags::UNTARGETABLE)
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

            // 2. Attack-Move auto-acquisition of nearest enemy within attack_range + 2.5m
            let mut target_id = u.attack_target;
            if target_id.is_none() {
                if let Some(_dest) = u.attack_move_dest {
                    let scan_r = u.stats.attack_range + 2.5;
                    let my_pos = u.pos;
                    let my_team = u.team;
                    let enemies = self.query_enemies_in_radius(my_pos, scan_r, my_team);
                    target_id = enemies.into_iter().min_by(|&a, &b| {
                        self.units[a]
                            .pos
                            .distance_squared(my_pos)
                            .total_cmp(&self.units[b].pos.distance_squared(my_pos))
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
            if !target.alive || target.status.contains(StatusFlags::UNTARGETABLE) {
                self.units[id].attack_target = None;
                continue;
            }

            let my_pos = self.units[id].pos;
            let target_pos = target.pos;
            // LoL edge-to-edge attack range!
            let edge_range = self.units[id].stats.attack_range + self.units[id].radius + target.radius;
            let dist = my_pos.distance(target_pos);

            if dist <= edge_range {
                // In range: stop walking, face target immediately, start windup if cooldown ready
                if let Some(me) = self.units.get_mut(id) {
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
                    }
                }
            } else if self.units[id].status.can_move() && self.units[id].repath_timer <= 0.0 {
                // Out of range: smart chase (direct line-of-sight O(1) or throttled A*)
                let direct = has_line_of_sight(&self.map, my_pos, target_pos);
                if direct {
                    let me = &mut self.units[id];
                    me.path.clear();
                    me.path.push(target_pos);
                    me.path_index = 0;
                    me.repath_timer = 0.08;
                } else {
                    let mut path = std::mem::take(&mut self.units[id].path);
                    self.pathfinder
                        .find_path(&self.map, my_pos, target_pos, &mut path);
                    let me = &mut self.units[id];
                    me.path = path;
                    me.path_index = 0;
                    me.repath_timer = 0.20;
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
            _ => {}
        }

        let proj_spec = match kind {
            UnitKind::Champion(c) => c.meta().attack_projectile,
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
        // 1. Follow smoothed path (only when not casting, dashing, winding up, or hard-CCed)
        for (_, u) in &mut self.units {
            if !u.alive {
                u.vel = Vec2::ZERO;
                continue;
            }
            if u.forced_move.is_some() {
                continue;
            }
            if !u.status.can_move() || u.cast_state.is_some() || u.windup_remaining > 0.0 {
                u.vel = Vec2::ZERO;
                continue;
            }

            let mut remaining = u.stats.move_speed * dt;
            let start_pos = u.pos;

            while remaining > 1e-5 && u.path_index < u.path.len() {
                let target = u.path[u.path_index];
                let diff = target - u.pos;
                let dist = diff.length();

                if dist <= remaining {
                    u.pos = target;
                    remaining -= dist;
                    u.path_index += 1;
                    if dist > 1e-5 {
                        u.facing = diff.y.atan2(diff.x);
                    }
                } else {
                    let dir = diff / dist;
                    u.pos += dir * remaining;
                    u.facing = dir.y.atan2(dir.x);
                    remaining = 0.0;
                }
            }

            if u.path_index >= u.path.len() {
                u.path.clear();
                u.path_index = 0;
                u.attack_move_dest = None;
            }

            u.vel = (u.pos - start_pos) / dt.max(1e-6);
        }

        // 2. Soft unit-unit separation (skipping units mid-dash)
        self.rebuild_spatial_hash();
        self.separation_scratch.clear();
        for (id, u) in &self.units {
            if !u.alive || u.forced_move.is_some() || u.kind == UnitKind::Dummy {
                continue;
            }
            self.spatial
                .query_radius(u.pos, u.radius, &mut self.query_scratch);
            let mut push = Vec2::ZERO;
            for &other_id in &self.query_scratch {
                if other_id == id {
                    continue;
                }
                if let Some(other) = self.units.get(other_id) {
                    if other.forced_move.is_some() {
                        continue;
                    }
                    let delta = u.pos - other.pos;
                    let dist_sq = delta.length_squared();
                    let min_dist = u.radius + other.radius;
                    if dist_sq < min_dist * min_dist {
                        let dist = dist_sq.sqrt();
                        let overlap = min_dist - dist;
                        let dir = if dist > 1e-4 {
                            delta / dist
                        } else if u.net_id < other.net_id {
                            Vec2::new(-1.0, 0.0)
                        } else {
                            Vec2::new(1.0, 0.0)
                        };
                        push += dir * (overlap * 0.45);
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

        // 3. Wall collision & bush occupancy
        for (_, u) in &mut self.units {
            if !u.alive {
                continue;
            }
            if u.forced_move.as_ref().is_none_or(|f| !f.can_cross_walls) {
                u.pos = self.map.resolve_wall_collision(u.pos, u.radius);
            }
            u.in_bush = self.map.bush_at_world(u.pos);
        }
    }

    fn step_projectiles(&mut self, dt: f32) {
        let proj_ids: Vec<ProjectileId> = self.projectiles.keys().collect();
        let mut to_remove: Vec<ProjectileId> = Vec::new();

        for pid in proj_ids {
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
                    let Some(t) = self.units.get(target) else {
                        to_remove.push(pid);
                        continue;
                    };
                    if !t.alive || t.status.contains(StatusFlags::UNTARGETABLE) {
                        to_remove.push(pid);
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
                        to_remove.push(pid);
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
                            to_remove.push(pid);
                            continue;
                        } else {
                            self.projectiles[pid].pierce_left -= 1;
                        }
                    }

                    if next_traveled >= max_range {
                        to_remove.push(pid);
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

        for pid in to_remove {
            self.projectiles.remove(pid);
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
        self.zones.retain(|_, z| {
            z.elapsed += dt;
            z.elapsed < z.duration
        });
    }

    fn flush_combat_queues(&mut self) {
        // Process Damage Queue (supports reactive thorns queued during iteration!)
        let mut idx = 0;
        while idx < self.damage_queue.len() {
            let req = self.damage_queue[idx];
            idx += 1;

            let Some(target) = self.units.get(req.target) else {
                continue;
            };
            if !target.alive || target.status.contains(StatusFlags::INVULNERABLE) {
                continue;
            }

            let mult = match req.dmg_type {
                DamageType::Physical => resistance_multiplier(target.stats.armor),
                DamageType::Magic => resistance_multiplier(target.stats.mr),
                DamageType::True => 1.0,
            };
            let mitigated = (req.raw_amount * mult).max(0.0);
            let source_net_id = self.units.get(req.source).map_or(0, |s| s.net_id);
            let target_has_iron_wall = target.buffs.has(BuffKind::ValkorIronWall);
            let target_armor = target.stats.armor;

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
                    if t.kind == UnitKind::Dummy {
                        // Practice dummies never die (clamp at 1 HP)
                        t.hp = (t.hp - hp_damage).max(1.0);
                    } else {
                        t.hp -= hp_damage;
                        if t.hp <= 0.0 {
                            t.hp = 0.0;
                            t.alive = false;
                            t.respawn_timer = RESPAWN_DURATION;
                            t.deaths += 1;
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

                // Apply LifeSteal / Omnivamp to attacker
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
                if let Some(src) = self.units.get_mut(req.source) {
                    src.kills += 1;
                }
                self.events.push(SimEvent::UnitDied {
                    victim_net_id: target_net_id,
                    killer_net_id: source_net_id,
                    pos: target_pos,
                });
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

    /// Simple arena sparring AI (toggle F2 in sandbox) so you can practice combos, kiting & shields!
    fn step_sparring_ai(&mut self) {
        if self.tick % 12 != 0 {
            return;
        }
        let ids: Vec<UnitId> = self.units.keys().collect();
        for id in ids {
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

            // Find nearest enemy champion
            let target = self
                .units
                .iter()
                .filter(|&(_, e)| {
                    e.alive && e.team != my_team && matches!(e.kind, UnitKind::Champion(_))
                })
                .min_by(|(_, a), (_, b)| {
                    a.pos
                        .distance_squared(my_pos)
                        .total_cmp(&b.pos.distance_squared(my_pos))
                })
                .map(|(eid, e)| (eid, e.pos));

            if let Some((tid, tpos)) = target {
                let dist = my_pos.distance(tpos);
                // Cast Q or W occasionally when in range
                if dist <= 10.5 && self.units[id].spells.slots[0].cooldown <= 0.0 && champ.has_full_kit() {
                    self.order_cast_spell(id, SpellSlot::Q, tpos, Some(tid));
                } else if dist <= 8.0 && self.units[id].spells.slots[1].cooldown <= 0.0 && champ == ChampionId::Sylva {
                    self.order_cast_spell(id, SpellSlot::W, tpos, Some(tid));
                } else {
                    self.order_attack_unit(id, tid);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FIXED_DT;
    use std::time::Instant;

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
}
