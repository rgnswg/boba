use super::ai::build_death_recap;
use super::*;

impl World {
    pub(super) fn step_basic_attacks(&mut self, dt: f32) {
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

            // 2. Taunt override & Attack-Move auto-acquisition
            let mut target_id = u.attack_target;
            let taunt_target = if u.status.contains(StatusFlags::TAUNTED) {
                u.buffs
                    .taunt_source()
                    .filter(|&tid| self.units.get(tid).is_some_and(|t| t.alive))
            } else {
                None
            };
            if let Some(taunter) = taunt_target {
                target_id = Some(taunter);
            }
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

    pub(super) fn fire_basic_attack(&mut self, attacker: UnitId, target: UnitId) {
        let (mut damage, crit_chance, kind, origin, has_walldo_q, has_kitena_q, target_frosted) = {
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
                u.buffs.has(BuffKind::WalldoEmpowerQ),
                u.buffs.has(BuffKind::KitenaFocusActive),
                t.buffs.has(BuffKind::KitenaFrost),
            )
        };

        let mut is_crit = crit_chance > 0.0 && self.next_rand_f32() < crit_chance;
        if kind == UnitKind::Champion(ChampionId::Berso) {
            // Passive: Six-Shooter — every 6th shot (when cylinder already has 5 stacks) is a guaranteed Crit + 15% AD!
            if let Some(me) = self.units.get_mut(attacker) {
                let stacks = me.buffs.stacks(BuffKind::BersoCylinder);
                if stacks >= 5 {
                    is_crit = true;
                    damage += me.stats.ad * 0.15;
                    me.buffs.remove_kind(BuffKind::BersoCylinder);
                    me.spells.passive_stacks = 0;
                } else {
                    me.buffs
                        .apply(BuffKind::BersoCylinder, Some(attacker), 8.0, 1, 5, 1.0, 0.0);
                    me.spells.passive_stacks = me.buffs.stacks(BuffKind::BersoCylinder);
                }
            }
        }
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
            UnitKind::Champion(ChampionId::Kitena) => {
                if target_frosted {
                    damage *= 1.15; // Passive: +15% damage vs Frosted targets!
                }
                if has_kitena_q {
                    damage += self.units[attacker].stats.ad * 0.18;
                } else if let Some(me) = self.units.get_mut(attacker) {
                    me.buffs
                        .apply(BuffKind::KitenaFocusStacks, Some(attacker), 5.0, 1, 4, 1.0, 0.0);
                    me.spells.passive_stacks = me.buffs.stacks(BuffKind::KitenaFocusStacks);
                }
            }
            UnitKind::Champion(ChampionId::Walldo) => {
                if has_walldo_q {
                    let bonus = self.units[attacker].buffs.value(BuffKind::WalldoEmpowerQ)
                        + self.units[attacker].stats.ad * 0.35;
                    damage += bonus;
                    self.units[attacker].buffs.remove_kind(BuffKind::WalldoEmpowerQ);
                    self.apply_cc_or_buff(target, BuffKind::Stun, Some(attacker), 0.75, 1, 1, 0.0);
                }
            }
            UnitKind::Champion(ChampionId::Catcho) => {
                if self.units[attacker].buffs.has(BuffKind::CatchoPistonE) {
                    let bonus = self.units[attacker].buffs.value(BuffKind::CatchoPistonE)
                        + self.units[attacker].stats.ad * 0.50;
                    damage += bonus;
                    self.units[attacker].buffs.remove_kind(BuffKind::CatchoPistonE);
                    self.apply_cc_or_buff(target, BuffKind::Airborne, Some(attacker), 0.85, 1, 1, 0.0);
                    crate::champions::catcho::try_trigger_scrap_shield(self, attacker, target);
                }
            }
            UnitKind::Champion(ChampionId::Jester) => {
                // Passive: Backstab (+25% damage when attacking from behind!) + Q/R Ambush bonus + break stealth
                let (t_pos, t_facing) = (self.units[target].pos, self.units[target].facing);
                let to_attacker = (origin - t_pos).normalize_or_zero();
                let target_fwd = Vec2::from_angle(t_facing);
                if target_fwd.dot(to_attacker) < -0.25 {
                    damage *= 1.25;
                    is_crit = true;
                }
                if self.units[attacker].buffs.has(BuffKind::JesterAmbush) {
                    let bonus = self.units[attacker].buffs.value(BuffKind::JesterAmbush)
                        + self.units[attacker].stats.ad * 0.45;
                    damage += bonus;
                    self.units[attacker].buffs.remove_kind(BuffKind::JesterAmbush);
                }
                if self.units[attacker].buffs.remove_kind(BuffKind::JesterStealth) {
                    self.units[attacker].recompute_stats();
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
            let frost_slow = if kind == UnitKind::Champion(ChampionId::Kitena) {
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


    pub(super) fn step_projectiles(&mut self, dt: f32) {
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

                    let hit_wall = matches!(effect, ProjectileEffect::BersoPowderShot { .. })
                        && !self.map.is_world_walkable(next_pos);
                    if next_traveled >= max_range || hit_wall {
                        match effect {
                            ProjectileEffect::BersoPowderShot {
                                detonate_damage,
                                detonate_radius,
                                ..
                            } => {
                                let blast_pos = if hit_wall {
                                    self.projectiles[pid].pos
                                } else {
                                    next_pos
                                };
                                let delay = if hit_wall { 0.18 } else { 0.45 };
                                let nid = self.alloc_net_id();
                                self.zones.insert(crate::spells::AreaZone {
                                    net_id: nid,
                                    owner,
                                    team,
                                    pos: blast_pos,
                                    radius: detonate_radius,
                                    elapsed: 0.0,
                                    duration: delay,
                                    visual: ZoneVisual::PowderBlast,
                                    effect: ZoneEffect::BersoPowderDetonate {
                                        owner,
                                        team,
                                        damage: detonate_damage,
                                    },
                                });
                            }
                            ProjectileEffect::BersoHighNoon {
                                cone_damage,
                                cone_range,
                                dir: r_dir,
                                ..
                            } => {
                                self.trigger_berso_high_noon_cone(
                                    owner,
                                    team,
                                    next_pos,
                                    r_dir,
                                    cone_range,
                                    cone_damage,
                                    None,
                                );
                            }
                            _ => {}
                        }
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
                        BuffKind::KitenaFrost,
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
            ProjectileEffect::KitenaVolleyArrow { damage, slow } => {
                self.queue_damage(DamageRequest {
                    source: owner,
                    target,
                    raw_amount: damage,
                    dmg_type: DamageType::Physical,
                    is_basic_attack: false,
                    is_crit: false,
                });
                self.apply_cc_or_buff(target, BuffKind::KitenaFrost, Some(owner), 2.0, 1, 1, slow);
            }
            ProjectileEffect::KitenaSnareNet {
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
            ProjectileEffect::KitenaCrystalArrow {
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
                    self.apply_cc_or_buff(sid, BuffKind::KitenaFrost, Some(owner), 2.5, 1, 1, 0.35);
                }
                self.events.push(SimEvent::ImpactBurst {
                    pos: hit_pos,
                    radius: splash_radius,
                    visual: ZoneVisual::FrostBurst,
                });
            }
            ProjectileEffect::CatchoHook {
                damage,
                stun_duration,
            } => {
                self.queue_damage(DamageRequest {
                    source: owner,
                    target,
                    raw_amount: damage,
                    dmg_type: DamageType::Magic,
                    is_basic_attack: false,
                    is_crit: false,
                });
                self.apply_cc_or_buff(target, BuffKind::Stun, Some(owner), stun_duration, 1, 1, 0.0);
                // Pull the hooked enemy right in front of Catch-o!
                if let (Some(c), Some(t)) = (self.units.get(owner), self.units.get(target)) {
                    if !t.kind.is_structure() && !t.status.contains(StatusFlags::UNSTOPPABLE) {
                        let start = t.pos;
                        let from_c = (start - c.pos).normalize_or_zero();
                        let offset = if from_c.length_squared() > 0.0 {
                            from_c * (c.radius + t.radius + 0.35)
                        } else {
                            Vec2::from_angle(c.facing) * (c.radius + t.radius + 0.35)
                        };
                        let dest = self.map.resolve_wall_collision(c.pos + offset, t.radius);
                        let pull_dist = start.distance(dest);
                        if pull_dist > 0.25 {
                            let speed = 26.0;
                            let dur = (pull_dist / speed).max(0.08);
                            if let Some(tm) = self.units.get_mut(target) {
                                tm.path.clear();
                                tm.path_index = 0;
                                tm.cast_state = None;
                                tm.forced_move = Some(crate::spells::ForcedMove {
                                    kind: crate::spells::ForcedMoveKind::Knockback,
                                    start,
                                    dest,
                                    speed,
                                    elapsed: 0.0,
                                    duration: dur,
                                    arc_height: 0.35,
                                    can_cross_walls: true,
                                    follow_target: None,
                                    source: Some(owner),
                                    on_complete: crate::spells::ForcedMoveArrival::None,
                                });
                            }
                        }
                    }
                }
                crate::champions::catcho::try_trigger_scrap_shield(self, owner, target);
            }
            ProjectileEffect::BersoPowderShot { damage, .. } => {
                self.queue_damage(DamageRequest {
                    source: owner,
                    target,
                    raw_amount: damage,
                    dmg_type: DamageType::Physical,
                    is_basic_attack: false,
                    is_crit: false,
                });
            }
            ProjectileEffect::BersoHighNoon {
                primary_damage,
                cone_damage,
                cone_range,
                dir,
            } => {
                self.queue_damage(DamageRequest {
                    source: owner,
                    target,
                    raw_amount: primary_damage,
                    dmg_type: DamageType::Physical,
                    is_basic_attack: false,
                    is_crit: false,
                });
                let owner_team = self.units.get(owner).map_or(Team::Neutral, |u| u.team);
                self.trigger_berso_high_noon_cone(
                    owner,
                    owner_team,
                    hit_pos,
                    dir,
                    cone_range,
                    cone_damage,
                    Some(target),
                );
            }
            ProjectileEffect::PyraIgnitionBolt {
                damage,
                stun_duration,
            } => {
                let was_burning = crate::champions::pyra::apply_ember_and_check_combo(
                    self, owner, target,
                );
                self.queue_damage(DamageRequest {
                    source: owner,
                    target,
                    raw_amount: damage,
                    dmg_type: DamageType::Magic,
                    is_basic_attack: false,
                    is_crit: false,
                });
                if was_burning {
                    self.apply_cc_or_buff(
                        target,
                        BuffKind::Stun,
                        Some(owner),
                        stun_duration,
                        1,
                        1,
                        0.0,
                    );
                }
            }
            ProjectileEffect::PyraPyroclasm {
                damage,
                bounces_left,
            } => {
                let owner_team = self.units.get(owner).map_or(Team::Neutral, |u| u.team);
                // If it bounced off Pyra herself in a 1v1, don't damage Pyra — just launch it back at an enemy!
                if target != owner {
                    crate::champions::pyra::apply_ember_and_check_combo(self, owner, target);
                    self.queue_damage(DamageRequest {
                        source: owner,
                        target,
                        raw_amount: damage,
                        dmg_type: DamageType::Magic,
                        is_basic_attack: false,
                        is_crit: false,
                    });
                    self.events.push(SimEvent::ImpactBurst {
                        pos: hit_pos,
                        radius: 1.65,
                        visual: ZoneVisual::FlamePillar,
                    });
                }
                if bounces_left > 0 {
                    let bounce_r = 5.8;
                    let enemies = self.query_enemies_in_radius(hit_pos, bounce_r, owner_team);
                    // Prefer nearest other enemy champion, then other enemy unit, then Pyra herself (1v1 bounce!)
                    let mut next_target: Option<UnitId> = enemies
                        .iter()
                        .copied()
                        .filter(|&eid| {
                            eid != target
                                && self.units.get(eid).is_some_and(|e| e.kind.is_champion())
                        })
                        .min_by(|&a, &b| {
                            self.units[a]
                                .pos
                                .distance_squared(hit_pos)
                                .total_cmp(&self.units[b].pos.distance_squared(hit_pos))
                        });
                    if next_target.is_none() {
                        next_target = enemies
                            .iter()
                            .copied()
                            .filter(|&eid| eid != target)
                            .min_by(|&a, &b| {
                                self.units[a]
                                    .pos
                                    .distance_squared(hit_pos)
                                    .total_cmp(&self.units[b].pos.distance_squared(hit_pos))
                            });
                    }
                    if next_target.is_none()
                        && target != owner
                        && self
                            .units
                            .get(owner)
                            .is_some_and(|c| c.alive && c.pos.distance(hit_pos) <= bounce_r)
                    {
                        next_target = Some(owner);
                    }
                    if let Some(nt) = next_target {
                        self.spawn_homing_projectile(
                            owner,
                            nt,
                            hit_pos,
                            19.0,
                            ProjectileVisual::Pyroclasm,
                            ProjectileEffect::PyraPyroclasm {
                                damage,
                                bounces_left: bounces_left - 1,
                            },
                        );
                    }
                }
            }
            ProjectileEffect::RickArcaneBolt { damage } => {
                let (is_champ, will_kill) = self.units.get(target).map_or((false, false), |t| {
                    let mult = resistance_multiplier(t.stats.mr);
                    (t.kind.is_champion(), damage * mult >= t.hp + t.shields.total())
                });
                self.queue_damage(DamageRequest {
                    source: owner,
                    target,
                    raw_amount: damage,
                    dmg_type: DamageType::Magic,
                    is_basic_attack: false,
                    is_crit: false,
                });
                // Balanced infinite scaling: +0.5 AP (1 unit) per minion Q execute, +1.0 AP (2 units) per champion!
                let half_ap = if is_champ {
                    2
                } else if will_kill {
                    1
                } else {
                    0
                };
                crate::champions::rick::grant_half_ap_stacks(self, owner, half_ap);
            }
            ProjectileEffect::RickConfettiUlt { base_damage } => {
                let (scaled_dmg, is_champ, will_kill) =
                    self.units.get(target).map_or((base_damage, false, false), |t| {
                        let missing_frac =
                            ((t.max_hp() - t.hp) / t.max_hp().max(1.0)).clamp(0.0, 0.67) / 0.67;
                        let dmg = base_damage * (1.0 + missing_frac);
                        let mult = resistance_multiplier(t.stats.mr);
                        (dmg, t.kind.is_champion(), dmg * mult >= t.hp + t.shields.total())
                    });
                self.queue_damage(DamageRequest {
                    source: owner,
                    target,
                    raw_amount: scaled_dmg,
                    dmg_type: DamageType::Magic,
                    is_basic_attack: false,
                    is_crit: false,
                });
                if will_kill {
                    if is_champ {
                        crate::champions::rick::grant_half_ap_stacks(self, owner, 2);
                        crate::champions::rick::record_r_execute(self, owner);
                    }
                    // Ridiculous multicolored confetti explosion + party horn on R execute!
                    self.events.push(SimEvent::ImpactBurst {
                        pos: hit_pos,
                        radius: 4.5,
                        visual: ZoneVisual::ConfettiExplosion,
                    });
                } else if is_champ {
                    crate::champions::rick::grant_half_ap_stacks(self, owner, 2);
                }
            }
            ProjectileEffect::JesterShiv { base_damage, slow } => {
                let low_hp = self
                    .units
                    .get(target)
                    .is_some_and(|t| t.hp <= t.max_hp() * 0.35);
                let final_dmg = if low_hp { base_damage * 1.50 } else { base_damage };
                self.queue_damage(DamageRequest {
                    source: owner,
                    target,
                    raw_amount: final_dmg,
                    dmg_type: DamageType::Magic,
                    is_basic_attack: false,
                    is_crit: low_hp,
                });
                self.apply_cc_or_buff(target, BuffKind::Slow, Some(owner), 2.2, 1, 1, slow);
            }
            ProjectileEffect::PathovicCleaver {
                base_damage,
                current_hp_pct,
                slow,
            } => {
                let dmg = self.units.get(target).map_or(base_damage, |t| {
                    let raw = (base_damage + t.hp * current_hp_pct).max(75.0);
                    if t.kind.is_minion() {
                        raw.min(240.0)
                    } else {
                        raw
                    }
                });
                self.queue_damage(DamageRequest {
                    source: owner,
                    target,
                    raw_amount: dmg,
                    dmg_type: DamageType::Magic,
                    is_basic_attack: false,
                    is_crit: false,
                });
                self.apply_cc_or_buff(target, BuffKind::Slow, Some(owner), 2.0, 1, 1, slow);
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

    pub(super) fn step_zones(&mut self, dt: f32) {
        let mut finished: Vec<(Vec2, f32, ZoneEffect)> = Vec::new();
        let mut active_portals: Vec<(Vec2, f32, UnitId, Team, f32)> = Vec::new();
        let mut active_equinox: Vec<(Vec2, f32, UnitId, Team)> = Vec::new();
        let mut armed_toys: Vec<(crate::world::ZoneId, Vec2, f32, UnitId, Team, f32, f32, f32)> = Vec::new();
        self.zones.retain(|zid, z| {
            z.elapsed += dt;
            match z.effect {
                ZoneEffect::RickHypnoPortal { owner, team, slow } => {
                    if z.elapsed < z.duration {
                        active_portals.push((z.pos, z.radius, owner, team, slow));
                    }
                }
                ZoneEffect::SororaEquinox { owner, team, .. } => {
                    if z.elapsed < z.duration {
                        active_equinox.push((z.pos, z.radius, owner, team));
                    }
                }
                ZoneEffect::JesterWindupToy {
                    owner,
                    team,
                    arm_time,
                    damage,
                    slow,
                    chase_radius,
                } => {
                    if z.elapsed >= arm_time && z.elapsed < z.duration {
                        armed_toys.push((zid, z.pos, z.radius, owner, team, damage, slow, chase_radius));
                    }
                }
                _ => {}
            }
            if z.elapsed >= z.duration {
                finished.push((z.pos, z.radius, z.effect));
                false
            } else {
                true
            }
        });

        // Jester W Wind-Up Toy: actively chases nearest enemy within chase_radius and explodes with Slow!
        for (zid, pos, blast_radius, owner, team, damage, slow, chase_radius) in armed_toys {
            let candidates = self.query_enemies_in_radius(pos, chase_radius, team);
            let nearest = candidates
                .iter()
                .copied()
                .filter(|&vid| self.units.get(vid).is_some_and(|e| e.alive && !e.kind.is_structure()))
                .min_by(|&a, &b| {
                    let ac = self.units[a].kind.is_champion();
                    let bc = self.units[b].kind.is_champion();
                    bc.cmp(&ac).then_with(|| {
                        self.units[a]
                            .pos
                            .distance_squared(pos)
                            .total_cmp(&self.units[b].pos.distance_squared(pos))
                    })
                });
            if let Some(tid) = nearest {
                let tpos = self.units[tid].pos;
                let dist = pos.distance(tpos);
                let mut cur_pos = pos;
                if dist > 1.25 {
                    let dir = (tpos - pos) / dist;
                    let step_pos = self.map.resolve_wall_collision(pos + dir * (7.8 * dt), 0.35);
                    if let Some(z) = self.zones.get_mut(zid) {
                        z.pos = step_pos;
                    }
                    cur_pos = step_pos;
                }
                if cur_pos.distance(tpos) <= 1.35 {
                    self.zones.remove(zid);
                    let victims = self.query_enemies_in_radius(cur_pos, blast_radius, team);
                    for vid in victims {
                        if self.units.get(vid).is_some_and(|e| e.alive && !e.kind.is_structure()) {
                            self.queue_damage(DamageRequest {
                                source: owner,
                                target: vid,
                                raw_amount: damage,
                                dmg_type: DamageType::Magic,
                                is_basic_attack: false,
                                is_crit: false,
                            });
                            self.apply_cc_or_buff(vid, BuffKind::Slow, Some(owner), 2.2, 1, 1, slow);
                        }
                    }
                    self.events.push(SimEvent::ImpactBurst {
                        pos: cur_pos,
                        radius: blast_radius,
                        visual: ZoneVisual::JesterSmoke,
                    });
                }
            }
        }

        for (pos, radius, owner, team, slow) in active_portals {
            let victims = self.query_enemies_in_radius(pos, radius, team);
            for eid in victims {
                if self.units.get(eid).is_some_and(|e| e.alive && !e.kind.is_structure()) {
                    self.apply_cc_or_buff(eid, BuffKind::Slow, Some(owner), 0.35, 1, 1, slow);
                }
            }
        }

        for (pos, radius, owner, team) in active_equinox {
            let victims = self.query_enemies_in_radius(pos, radius, team);
            for eid in victims {
                if self.units.get(eid).is_some_and(|e| e.alive && !e.kind.is_structure()) {
                    self.apply_cc_or_buff(eid, BuffKind::Silence, Some(owner), 0.25, 1, 1, 0.0);
                }
            }
        }

        for (pos, radius, effect) in finished {
            match effect {
                ZoneEffect::RelicHealPulse { heal_pct, mana_pct } => {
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
                ZoneEffect::BersoPowderDetonate {
                    owner,
                    team,
                    damage,
                } => {
                    let victims = self.query_enemies_in_radius(pos, radius, team);
                    for vid in victims {
                        self.queue_damage(DamageRequest {
                            source: owner,
                            target: vid,
                            raw_amount: damage,
                            dmg_type: DamageType::Physical,
                            is_basic_attack: false,
                            is_crit: false,
                        });
                    }
                    self.events.push(SimEvent::ImpactBurst {
                        pos,
                        radius,
                        visual: ZoneVisual::PowderBlast,
                    });
                }
                ZoneEffect::BersoSmokeCloud {
                    owner,
                    team,
                    damage,
                    slow,
                    silence_dur,
                } => {
                    let victims = self.query_enemies_in_radius(pos, radius, team);
                    for vid in victims {
                        self.queue_damage(DamageRequest {
                            source: owner,
                            target: vid,
                            raw_amount: damage,
                            dmg_type: DamageType::Magic,
                            is_basic_attack: false,
                            is_crit: false,
                        });
                        if self.units.get(vid).is_some_and(|e| !e.kind.is_structure()) {
                            self.apply_cc_or_buff(vid, BuffKind::Slow, Some(owner), 2.2, 1, 1, slow);
                            self.apply_cc_or_buff(
                                vid,
                                BuffKind::Silence,
                                Some(owner),
                                silence_dur,
                                1,
                                1,
                                0.0,
                            );
                        }
                    }
                    self.events.push(SimEvent::ImpactBurst {
                        pos,
                        radius,
                        visual: ZoneVisual::SmokeCloud,
                    });
                }
                ZoneEffect::PyraCinderPillar {
                    owner,
                    team,
                    damage,
                } => {
                    let victims = self.query_enemies_in_radius(pos, radius, team);
                    for vid in victims {
                        let was_burning = crate::champions::pyra::apply_ember_and_check_combo(
                            self, owner, vid,
                        );
                        let final_dmg = if was_burning { damage * 1.25 } else { damage };
                        self.queue_damage(DamageRequest {
                            source: owner,
                            target: vid,
                            raw_amount: final_dmg,
                            dmg_type: DamageType::Magic,
                            is_basic_attack: false,
                            is_crit: false,
                        });
                        if was_burning && self.units.get(vid).is_some_and(|e| !e.kind.is_structure())
                        {
                            self.apply_cc_or_buff(vid, BuffKind::Slow, Some(owner), 2.0, 1, 1, 0.30);
                        }
                    }
                    self.events.push(SimEvent::ImpactBurst {
                        pos,
                        radius,
                        visual: ZoneVisual::FlamePillar,
                    });
                }
                ZoneEffect::RickArcaneDrop {
                    owner,
                    team,
                    damage,
                } => {
                    let victims = self.query_enemies_in_radius(pos, radius, team);
                    let mut hit_champs = 0u16;
                    for vid in victims {
                        if self.units.get(vid).is_some_and(|e| e.kind.is_champion()) {
                            hit_champs += 1;
                        }
                        self.queue_damage(DamageRequest {
                            source: owner,
                            target: vid,
                            raw_amount: damage,
                            dmg_type: DamageType::Magic,
                            is_basic_attack: false,
                            is_crit: false,
                        });
                    }
                    if hit_champs > 0 {
                        crate::champions::rick::grant_half_ap_stacks(self, owner, hit_champs * 2);
                    }
                    self.events.push(SimEvent::ImpactBurst {
                        pos,
                        radius,
                        visual: ZoneVisual::ArcaneDrop,
                    });
                }
                ZoneEffect::JesterDecoyBlast {
                    owner,
                    team,
                    damage,
                    stun_duration,
                } => {
                    let victims = self.query_enemies_in_radius(pos, radius, team);
                    for vid in victims {
                        if self.units.get(vid).is_some_and(|e| e.alive && !e.kind.is_structure()) {
                            self.queue_damage(DamageRequest {
                                source: owner,
                                target: vid,
                                raw_amount: damage,
                                dmg_type: DamageType::Magic,
                                is_basic_attack: false,
                                is_crit: false,
                            });
                            self.apply_cc_or_buff(
                                vid,
                                BuffKind::Stun,
                                Some(owner),
                                stun_duration,
                                1,
                                1,
                                0.0,
                            );
                        }
                    }
                    self.events.push(SimEvent::ImpactBurst {
                        pos,
                        radius,
                        visual: ZoneVisual::JesterSmoke,
                    });
                }
                ZoneEffect::JesterWindupToy {
                    owner,
                    team,
                    damage,
                    slow,
                    ..
                } => {
                    let victims = self.query_enemies_in_radius(pos, radius, team);
                    for vid in victims {
                        if self.units.get(vid).is_some_and(|e| e.alive && !e.kind.is_structure()) {
                            self.queue_damage(DamageRequest {
                                source: owner,
                                target: vid,
                                raw_amount: damage,
                                dmg_type: DamageType::Magic,
                                is_basic_attack: false,
                                is_crit: false,
                            });
                            self.apply_cc_or_buff(vid, BuffKind::Slow, Some(owner), 2.2, 1, 1, slow);
                        }
                    }
                    self.events.push(SimEvent::ImpactBurst {
                        pos,
                        radius,
                        visual: ZoneVisual::JesterSmoke,
                    });
                }
                ZoneEffect::SororaStarcall {
                    owner,
                    team,
                    damage,
                    slow,
                    self_heal,
                } => {
                    let victims = self.query_enemies_in_radius(pos, radius, team);
                    let mut hit_champ = false;
                    for vid in victims {
                        if let Some(e) = self.units.get(vid) {
                            if !e.alive || e.kind.is_structure() {
                                continue;
                            }
                            if e.kind.is_champion() || e.kind == UnitKind::Dummy {
                                hit_champ = true;
                            }
                        }
                        self.queue_damage(DamageRequest {
                            source: owner,
                            target: vid,
                            raw_amount: damage,
                            dmg_type: DamageType::Magic,
                            is_basic_attack: false,
                            is_crit: false,
                        });
                        self.apply_cc_or_buff(vid, BuffKind::Slow, Some(owner), 1.8, 1, 1, slow);
                    }
                    if hit_champ && self.units.get(owner).is_some_and(|o| o.alive) {
                        self.queue_heal(HealRequest {
                            source: owner,
                            target: owner,
                            raw_amount: self_heal,
                        });
                        self.apply_cc_or_buff(
                            owner,
                            BuffKind::SororaRejuv,
                            Some(owner),
                            3.5,
                            1,
                            1,
                            0.15,
                        );
                    }
                    self.events.push(SimEvent::ImpactBurst {
                        pos,
                        radius,
                        visual: ZoneVisual::StarCall,
                    });
                }
                ZoneEffect::SororaEquinox {
                    owner,
                    team,
                    root_damage,
                    root_duration,
                } => {
                    let victims = self.query_enemies_in_radius(pos, radius, team);
                    for vid in victims {
                        if self.units.get(vid).is_some_and(|e| e.alive && !e.kind.is_structure()) {
                            self.queue_damage(DamageRequest {
                                source: owner,
                                target: vid,
                                raw_amount: root_damage,
                                dmg_type: DamageType::Magic,
                                is_basic_attack: false,
                                is_crit: false,
                            });
                            self.apply_cc_or_buff(
                                vid,
                                BuffKind::Root,
                                Some(owner),
                                root_duration,
                                1,
                                1,
                                0.0,
                            );
                        }
                    }
                    self.events.push(SimEvent::ImpactBurst {
                        pos,
                        radius,
                        visual: ZoneVisual::EquinoxSilence,
                    });
                }
                ZoneEffect::RickHypnoPortal { .. } | ZoneEffect::VisualOnly => {}
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger_berso_high_noon_cone(
        &mut self,
        owner: UnitId,
        owner_team: Team,
        origin: Vec2,
        dir: Vec2,
        cone_range: f32,
        cone_damage: f32,
        exclude: Option<UnitId>,
    ) {
        let dir = dir.normalize_or_zero();
        let victims = self.query_enemies_in_radius(origin, cone_range, owner_team);
        for vid in victims {
            if Some(vid) == exclude {
                continue;
            }
            let Some(v) = self.units.get(vid) else { continue };
            let to_v = (v.pos - origin).normalize_or_zero();
            if dir.dot(to_v) >= 0.45 {
                self.queue_damage(DamageRequest {
                    source: owner,
                    target: vid,
                    raw_amount: cone_damage,
                    dmg_type: DamageType::Physical,
                    is_basic_attack: false,
                    is_crit: false,
                });
            }
        }
        self.events.push(SimEvent::ImpactBurst {
            pos: origin + dir * (cone_range * 0.45),
            radius: cone_range * 0.65,
            visual: ZoneVisual::PowderBlast,
        });
    }

    pub(super) fn flush_combat_queues(&mut self) {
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

            // Pat'hovic R (Unbreakable Will): 55% flat damage reduction vs Physical & Magic damage!
            if req.dmg_type != DamageType::True && target.buffs.has(BuffKind::PathovicUnbreakable) {
                let dr = target
                    .buffs
                    .value(BuffKind::PathovicUnbreakable)
                    .clamp(0.0, 0.75);
                mult *= 1.0 - dr;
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
            let target_has_iron_wall = target.buffs.has(BuffKind::WalldoIronWall);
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

            // Reactive Thorns (Walldo W) when struck by a basic attack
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
                                    self.rules.respawn_duration(self.tick as f32 * crate::FIXED_DT)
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
                    if self.winner.is_none() {
                        if let VictoryCondition::FirstToKills(limit) = self.rules.victory {
                            let scoring_team = target_team.enemy();
                            let team_kills: u16 = self
                                .units
                                .values()
                                .filter(|u| u.kind.is_champion() && u.team == target_team)
                                .map(|u| u.deaths)
                                .sum();
                            if team_kills >= limit {
                                self.winner = Some(scoring_team);
                                self.events.push(SimEvent::MatchEnded {
                                    winner: scoring_team,
                                });
                            }
                        }
                    }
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

    pub(super) fn update_anim_states(&mut self) {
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
}
