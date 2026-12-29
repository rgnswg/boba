use super::*;

impl World {
    pub(super) fn step_forced_moves(&mut self, dt: f32) {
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

            // Mid-flight collisions for Walldo E (stops at first enemy champion) & Mongo R bowling!
            match fm.on_complete {
                ForcedMoveArrival::WalldoECharge { hit_radius, damage } => {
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
            | ForcedMoveArrival::WalldoECharge { .. }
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
            ForcedMoveArrival::WalldoRSlam { radius, damage } => {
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
                    visual: ZoneVisual::WalldoSlam,
                });
            }
            ForcedMoveArrival::PathovicWSlam {
                radius,
                damage,
                stun_duration,
            } => {
                let team = self.units.get(mover).map_or(Team::Neutral, |u| u.team);
                let victims = self.query_enemies_in_radius(pos, radius, team);
                for vid in victims {
                    if self.units.get(vid).is_some_and(|e| e.alive && !e.kind.is_structure()) {
                        self.queue_damage(DamageRequest {
                            source: mover,
                            target: vid,
                            raw_amount: damage,
                            dmg_type: DamageType::Physical,
                            is_basic_attack: false,
                            is_crit: false,
                        });
                        self.apply_cc_or_buff(
                            vid,
                            BuffKind::Stun,
                            Some(mover),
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
                    visual: ZoneVisual::ExecutionerSlam,
                });
            }
        }
    }


    pub(super) fn step_normal_movement(&mut self, dt: f32) {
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

}
