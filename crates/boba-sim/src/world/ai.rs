use super::*;

impl World {
    /// Enforces exact LoL structure invulnerability chain:
    /// OuterTurret -> Inhibitor -> NexusTurrets (x2) -> Nexus.
    pub(super) fn update_structure_invulnerability(&mut self) {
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

    pub(super) fn step_health_relics(&mut self, dt: f32) {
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

    pub(super) fn step_minion_spawner(&mut self, dt: f32) {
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
        self.wave_timer = self.rules.wave_interval_secs;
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

    pub(super) fn is_valid_turret_target(&self, tpos: Vec2, tteam: Team, cand: UnitId) -> bool {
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
    pub(super) fn step_turrets_ai(&mut self) {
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
    pub(super) fn step_minions_ai(&mut self) {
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
    pub(super) fn step_sparring_ai(&mut self) {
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
                    && champ == ChampionId::Kitena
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

pub(super) fn build_death_recap(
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

