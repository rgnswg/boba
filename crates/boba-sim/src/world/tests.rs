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
        world.swap_champion_keep_state(id, ChampionId::Walldo);
        let u = &world.units[id];
        assert_eq!(u.kind, UnitKind::Champion(ChampionId::Walldo));
        assert!(u.alive);
        assert!((u.hp / u.stats.max_hp - 0.5).abs() < 1e-3);

        // Dead with 7 s left: stays dead with the same timer.
        world.units[id].alive = false;
        world.units[id].hp = 0.0;
        world.units[id].respawn_timer = 7.0;
        world.swap_champion_keep_state(id, ChampionId::Kitena);
        let u = &world.units[id];
        assert_eq!(u.kind, UnitKind::Champion(ChampionId::Kitena));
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
        let base = ChampionId::Walldo.meta().base_stats;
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
        let kitena = world.spawn_champion(ChampionId::Kitena, Team::Blue, Vec2::new(-2.0, 0.0));
        let dummy = world.spawn_dummy(Vec2::new(3.0, 0.0));
        world.units[dummy].shields.add(ShieldKind::All, 50.0, 3.0);

        // Start basic attack, then cancel BEFORE windup finishes -> 0 projectiles!
        world.order_attack_unit(kitena, dummy);
        world.step(FIXED_DT);
        world.step(FIXED_DT);
        assert!(world.units[kitena].windup_remaining > 0.0);
        world.order_move(kitena, Vec2::new(-4.0, 0.0));
        world.step(FIXED_DT);
        assert_eq!(world.projectiles.len(), 0);

        // Now complete windup -> fires arrow, hits shield first, then damages HP!
        world.order_attack_unit(kitena, dummy);
        for _ in 0..45 {
            world.step(FIXED_DT);
        }
        assert!(world.units[dummy].shields.total() < 50.0);
    }

    #[test]
    fn mongo_full_combo_q1_q2_w_e_r() {
        let mut world = World::new(GameMap::aram_bridge());
        let mongo = world.spawn_champion(ChampionId::Mongo, Team::Blue, Vec2::new(-4.0, -4.0));
        let ally = world.spawn_champion(ChampionId::Walldo, Team::Blue, Vec2::new(-6.0, -6.0));
        let enemy = world.spawn_champion(ChampionId::Kitena, Team::Red, Vec2::new(0.0, 0.0));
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
    fn walldo_full_combo_q_reset_w_thorns_e_charge_r_knockup() {
        let mut world = World::new(GameMap::aram_bridge());
        let walldo = world.spawn_champion(ChampionId::Walldo, Team::Blue, Vec2::new(-3.0, -3.0));
        let enemy = world.spawn_champion(ChampionId::Mongo, Team::Red, Vec2::new(2.0, 2.0));

        // E charges into enemy and slows
        assert!(world.order_cast_spell(walldo, SpellSlot::E, Vec2::new(2.0, 2.0), None));
        for _ in 0..35 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].status.contains(StatusFlags::SLOWED));

        // Q resets attack timer and empowers next hit with stun
        world.units[walldo].attack_cooldown = 1.0;
        assert!(world.order_cast_spell(walldo, SpellSlot::Q, Vec2::ZERO, None));
        assert_eq!(world.units[walldo].attack_cooldown, 0.0);
        world.order_attack_unit(walldo, enemy);
        for _ in 0..30 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].status.contains(StatusFlags::STUNNED));

        // R seismic leap applies Airborne knockup in AoE
        assert!(world.order_cast_spell(walldo, SpellSlot::R, world.units[enemy].pos, None));
        for _ in 0..50 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].status.contains(StatusFlags::AIRBORNE));
    }

    #[test]
    fn kitena_w_volley_hits_once_per_target_and_e_roots_and_r_stuns() {
        let mut world = World::new(GameMap::aram_bridge());
        let kitena = world.spawn_champion(ChampionId::Kitena, Team::Blue, Vec2::new(-5.0, -5.0));
        let dummy = world.spawn_dummy(Vec2::new(0.0, 0.0));

        // W fires 7 arrows; dummy right in front must only take 1 hit (group_id deduplication!)
        assert!(world.order_cast_spell(kitena, SpellSlot::W, Vec2::ZERO, None));
        let mut dmg_hits = 0;
        for _ in 0..45 {
            world.step(FIXED_DT);
            for ev in &world.events {
                if matches!(ev, SimEvent::DamageDealt { target_net_id, .. } if *target_net_id == world.units[dummy].net_id) {
                    dmg_hits += 1;
                }
            }
        }
        assert_eq!(dmg_hits, 1, "Kitena W multi-arrow volley must hit each enemy at most once");

        // E roots enemy while Kitena dashes backward
        let kitena_start = world.units[kitena].pos;
        assert!(world.order_cast_spell(kitena, SpellSlot::E, Vec2::ZERO, None));
        for _ in 0..40 {
            world.step(FIXED_DT);
        }
        assert!(world.units[dummy].status.contains(StatusFlags::ROOTED));
        assert!(world.units[kitena].pos.distance(kitena_start) > 2.5);

        // R giant crystal arrow stuns
        assert!(world.order_cast_spell(kitena, SpellSlot::R, Vec2::ZERO, None));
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
        let blue_ally = world.spawn_champion(ChampionId::Kitena, Team::Blue, tpos + Vec2::new(2.0, 2.0));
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
        let red = world.spawn_champion(ChampionId::Kitena, Team::Red, bush_pos);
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
        let enemy = world.spawn_champion(ChampionId::Kitena, Team::Red, Vec2::ZERO);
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
        let _enemy = world.spawn_champion(ChampionId::Kitena, Team::Red, Vec2::ZERO);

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
        let enemy_champ = world.spawn_champion(ChampionId::Kitena, Team::Red, Vec2::new(2.2, 0.0));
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
        let blocker = world.spawn_champion(ChampionId::Walldo, Team::Blue, Vec2::new(0.0, 0.0));
        let mover = world.spawn_champion(ChampionId::Mongo, Team::Blue, Vec2::new(-3.0, 0.0));
        let blocker_start = world.units[blocker].pos;

        // Walk straight through where Walldo is standing toward (+3, 0)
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
        let champ = world.spawn_champion(ChampionId::Walldo, Team::Blue, Vec2::new(0.8, 0.0));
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
        let ally = world.spawn_champion(ChampionId::Walldo, Team::Blue, Vec2::new(-5.0, -5.0));
        let enemy = world.spawn_champion(ChampionId::Kitena, Team::Red, Vec2::new(1.8, 1.8));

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

        let ally_def = world.spawn_champion(ChampionId::Kitena, Team::Blue, tpos + Vec2::new(-1.5, -1.5));
        let diver1 = world.spawn_champion(ChampionId::Walldo, Team::Red, tpos + Vec2::new(4.0, 4.0));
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

    #[test]
    fn match_rules_urf_scales_cooldowns() {
        let mut std_world = World::with_rules(MatchRules::ARAM_3V3);
        let mut urf_world = World::with_rules(MatchRules::URF_3V3);

        let m_std = std_world.spawn_champion(ChampionId::Mongo, Team::Blue, Vec2::ZERO);
        let m_urf = urf_world.spawn_champion(ChampionId::Mongo, Team::Blue, Vec2::ZERO);

        assert!(std_world.order_cast_spell(m_std, SpellSlot::E, Vec2::ZERO, None));
        assert!(urf_world.order_cast_spell(m_urf, SpellSlot::E, Vec2::ZERO, None));

        let cd_std = std_world.units[m_std].spells.slots[SpellSlot::E.index()].cooldown;
        let cd_urf = urf_world.units[m_urf].spells.slots[SpellSlot::E.index()].cooldown;
        assert!(cd_std > 0.0);
        assert!(
            (cd_urf - cd_std * 0.25).abs() < 1e-4,
            "URF cooldown should be 25% of standard: urf={cd_urf} std={cd_std}"
        );
    }

    #[test]
    fn match_rules_first_to_kills_ends_match() {
        let rules = MatchRules {
            victory: VictoryCondition::FirstToKills(2),
            ..MatchRules::DEATHMATCH_3V3
        };
        let mut world = World::with_rules(rules);
        let killer = world.spawn_champion(ChampionId::Mongo, Team::Blue, Vec2::new(-2.0, 0.0));
        let victim = world.spawn_champion(ChampionId::Kitena, Team::Red, Vec2::new(2.0, 0.0));

        // Kill 1 -> match continues
        world.queue_damage(DamageRequest {
            source: killer,
            target: victim,
            raw_amount: 5000.0,
            dmg_type: DamageType::True,
            is_basic_attack: false,
            is_crit: false,
        });
        world.step(FIXED_DT);
        assert_eq!(world.winner, None);

        // Respawn victim and score Kill 2 -> Blue wins immediately!
        world.units[victim].alive = true;
        world.units[victim].hp = world.units[victim].max_hp();
        world.queue_damage(DamageRequest {
            source: killer,
            target: victim,
            raw_amount: 5000.0,
            dmg_type: DamageType::True,
            is_basic_attack: false,
            is_crit: false,
        });
        world.step(FIXED_DT);
        assert_eq!(world.winner, Some(Team::Blue));
        assert!(world.events.iter().any(|e| matches!(e, SimEvent::MatchEnded { winner: Team::Blue })));
    }

    #[test]
    fn walldo_w_expands_bodyblock_radius_and_restores() {
        let mut world = World::new(GameMap::aram_bridge());
        let walldo = world.spawn_champion(ChampionId::Walldo, Team::Blue, Vec2::ZERO);
        let base_r = ChampionId::Walldo.meta().radius;
        assert!((world.units[walldo].radius - base_r).abs() < 1e-4);

        // Activate W -> physical bodyblock radius widens immediately by +55%
        assert!(world.order_cast_spell(walldo, SpellSlot::W, Vec2::ZERO, None));
        assert!(
            world.units[walldo].radius > base_r * 1.50,
            "Walldo W should expand bodyblock radius: got {} vs base {}",
            world.units[walldo].radius,
            base_r
        );

        // After 3.6s (216 ticks), buff expires and radius restores cleanly
        for _ in 0..220 {
            world.step(FIXED_DT);
        }
        assert!(
            (world.units[walldo].radius - base_r).abs() < 1e-4,
            "Walldo radius should restore after W ends: got {}",
            world.units[walldo].radius
        );
    }

    #[test]
    fn catcho_full_combo_q_hook_w_taunt_e_airborne_r_shield_break() {
        let mut world = World::new(GameMap::aram_bridge());
        let catcho = world.spawn_champion(ChampionId::Catcho, Team::Blue, Vec2::new(-4.5, 0.0));
        let enemy = world.spawn_champion(ChampionId::Kitena, Team::Red, Vec2::new(4.5, 0.0));
        let start_dist = world.units[catcho].pos.distance(world.units[enemy].pos);

        // Q Hook pulls enemy right in front of Catch-o and triggers Passive Scrap Shield!
        assert!(world.order_cast_spell(catcho, SpellSlot::Q, world.units[enemy].pos, None));
        for _ in 0..55 {
            world.step(FIXED_DT);
        }
        let pulled_dist = world.units[catcho].pos.distance(world.units[enemy].pos);
        assert!(
            pulled_dist < start_dist * 0.45,
            "Catch-o Q should pull target in front of him: start={start_dist}, pulled={pulled_dist}"
        );
        assert!(
            world.units[catcho].shields.total() > 100.0,
            "Catch-o Passive should grant Scrap Shield on champion hook"
        );

        // W Scrap Bait point-and-click Taunts enemy and locks out spells
        assert!(world.order_cast_spell(catcho, SpellSlot::W, world.units[enemy].pos, Some(enemy)));
        for _ in 0..10 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].status.contains(StatusFlags::TAUNTED));
        assert!(!world.units[enemy].status.can_cast_spell(false));

        // E Piston Slam empowers next basic attack to knock target Airborne
        assert!(world.order_cast_spell(catcho, SpellSlot::E, world.units[enemy].pos, None));
        world.order_attack_unit(catcho, enemy);
        for _ in 0..30 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].status.contains(StatusFlags::AIRBORNE));

        // R Static Overdrive shatters enemy shields and Silences in AoE
        world.units[enemy]
            .shields
            .add(crate::buffs::ShieldKind::All, 250.0, 5.0);
        assert!(world.order_cast_spell(catcho, SpellSlot::R, world.units[catcho].pos, None));
        for _ in 0..15 {
            world.step(FIXED_DT);
        }
        assert!(
            world.units[enemy].shields.total() < 1.0,
            "Catch-o R should shatter enemy shields"
        );
        assert!(world.units[enemy].status.contains(StatusFlags::SILENCED));
    }

    #[test]
    fn berso_full_combo_passive_crit_q_detonate_w_smoke_e_grit_r_recoil() {
        let mut world = World::new(GameMap::aram_bridge());
        let berso = world.spawn_champion(ChampionId::Berso, Team::Blue, Vec2::new(-3.0, 0.0));
        let enemy = world.spawn_champion(ChampionId::Walldo, Team::Red, Vec2::new(2.5, 0.0));
        let base_armor = world.units[berso].stats.armor;

        // E Quickdraw dashes forward, grants True Grit (+Armor) and loads +1 cylinder stack
        assert!(world.order_cast_spell(berso, SpellSlot::E, Vec2::new(1.0, 0.0), None));
        for _ in 0..16 {
            world.step(FIXED_DT);
        }
        assert!(world.units[berso].stats.armor >= base_armor + 17.5);
        assert_eq!(world.units[berso].spells.passive_stacks, 1);

        // W Dust Cloud slows and briefly silences enemy after canister lands
        assert!(world.order_cast_spell(berso, SpellSlot::W, world.units[enemy].pos, None));
        for _ in 0..28 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].status.contains(StatusFlags::SLOWED));
        assert!(world.units[enemy].status.contains(StatusFlags::SILENCED));

        // Q Powder Shot hits on pass-through AND detonates at end of range for second hit
        let hp_before_q = world.units[enemy].hp;
        assert!(world.order_cast_spell(berso, SpellSlot::Q, world.units[enemy].pos, None));
        for _ in 0..65 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].hp < hp_before_q - 40.0);

        // R High Noon Blast deals heavy damage and recoils Berso backward
        let pos_before_r = world.units[berso].pos;
        let hp_before_r = world.units[enemy].hp;
        assert!(world.order_cast_spell(berso, SpellSlot::R, world.units[enemy].pos, None));
        for _ in 0..30 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].hp < hp_before_r - 120.0);
        assert!(
            world.units[berso].pos.x < pos_before_r.x - 1.5,
            "Berso R should recoil him backward"
        );
    }

    #[test]
    fn pyra_full_combo_e_q_stun_w_detonate_r_bounce() {
        let mut world = World::new(GameMap::aram_bridge());
        let pyra = world.spawn_champion(ChampionId::Pyra, Team::Blue, Vec2::new(-3.0, 0.0));
        let e1 = world.spawn_champion(ChampionId::Walldo, Team::Red, Vec2::new(1.5, 0.0));
        let e2 = world.spawn_champion(ChampionId::Kitena, Team::Red, Vec2::new(3.5, 0.5));

        // E applies PyraBurn (1 stack)
        assert!(world.order_cast_spell(pyra, SpellSlot::E, world.units[e1].pos, Some(e1)));
        for _ in 0..10 {
            world.step(FIXED_DT);
        }
        assert!(world.units[e1].buffs.has(BuffKind::PyraBurn));

        // Q on Burning target Stuns for 1.35s and adds 2nd PyraBurn stack!
        assert!(world.order_cast_spell(pyra, SpellSlot::Q, world.units[e1].pos, None));
        for _ in 0..25 {
            world.step(FIXED_DT);
        }
        assert!(world.units[e1].status.contains(StatusFlags::STUNNED));

        // W on Burning target triggers +25% bonus dmg, Slow, AND 3-stack Passive Detonation!
        let hp_before_w = world.units[e1].hp;
        assert!(world.order_cast_spell(pyra, SpellSlot::W, world.units[e1].pos, None));
        for _ in 0..45 {
            world.step(FIXED_DT);
        }
        assert!(world.units[e1].status.contains(StatusFlags::SLOWED));
        assert!(
            world.units[e1].hp < hp_before_w - 130.0,
            "Pyra W + 3-stack Living Ember detonation should chunk hard"
        );

        // R Pyroclasm bounces from e1 to e2!
        let e2_hp_before = world.units[e2].hp;
        assert!(world.order_cast_spell(pyra, SpellSlot::R, world.units[e1].pos, Some(e1)));
        for _ in 0..55 {
            world.step(FIXED_DT);
        }
        assert!(
            world.units[e2].hp < e2_hp_before - 80.0,
            "Pyra R should bounce to nearby enemy e2"
        );
    }

    #[test]
    fn rick_full_combo_infinite_stacks_q_w_e_cage_r_confetti_execute() {
        let mut world = World::new(GameMap::aram_bridge());
        let rick = world.spawn_champion(ChampionId::Rick, Team::Blue, Vec2::new(-3.0, 0.0));
        let enemy = world.spawn_champion(ChampionId::Kitena, Team::Red, Vec2::new(2.0, 0.0));
        let base_ap = world.units[rick].stats.ap;

        // Q Arcane Bolt hits enemy champion -> grants permanent AP stacks!
        assert!(world.order_cast_spell(rick, SpellSlot::Q, world.units[enemy].pos, None));
        for _ in 0..25 {
            world.step(FIXED_DT);
        }
        assert!(world.units[rick].rick_stacks >= 2);
        assert!(world.units[rick].stats.ap > base_ap);

        // E Hypnotic Portal slows enemies heavily (55% Slow, no stun!)
        assert!(world.order_cast_spell(rick, SpellSlot::E, world.units[enemy].pos, None));
        for _ in 0..15 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].status.contains(StatusFlags::SLOWED));
        assert!(!world.units[enemy].status.contains(StatusFlags::STUNNED));

        // R Confetti Execution on low-HP target kills them, increments R-execute count, and emits ConfettiExplosion!
        world.units[enemy].hp = 120.0;
        let mut saw_confetti = false;
        assert!(world.order_cast_spell(rick, SpellSlot::R, world.units[enemy].pos, Some(enemy)));
        for _ in 0..35 {
            world.step(FIXED_DT);
            if world.events.iter().any(|e| {
                matches!(
                    e,
                    SimEvent::ImpactBurst {
                        visual: ZoneVisual::ConfettiExplosion,
                        ..
                    }
                )
            }) {
                saw_confetti = true;
            }
        }
        assert!(!world.units[enemy].alive, "Rick R should execute low-HP enemy");
        assert_eq!(world.units[rick].rick_r_executes, 1);
        assert!(saw_confetti, "Rick R kill must trigger ConfettiExplosion!");
    }

    #[test]
    fn jester_full_combo_backstab_q_stealth_w_fake_relic_e_execute_r_decoy() {
        let mut world = World::new(GameMap::aram_bridge());
        let jester = world.spawn_champion(ChampionId::Jester, Team::Blue, Vec2::new(-3.0, 0.0));
        let enemy = world.spawn_champion(ChampionId::Kitena, Team::Red, Vec2::new(2.0, 0.0));

        // Q Deceive blinks forward and enters Stealth
        assert!(world.order_cast_spell(jester, SpellSlot::Q, Vec2::new(1.0, 0.0), None));
        assert!(world.units[jester].status.contains(StatusFlags::STEALTHED));
        assert!(world.units[jester].pos.x > 0.0);

        // W Wind-Up Toy chases enemy and explodes with magic damage + 45% Slow!
        let hp_before_w = world.units[enemy].hp;
        assert!(world.order_cast_spell(jester, SpellSlot::W, world.units[enemy].pos - Vec2::new(2.2, 0.0), None));
        for _ in 0..55 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].status.contains(StatusFlags::SLOWED));
        assert!(world.units[enemy].hp < hp_before_w - 60.0);

        // E Two-Shiv slows and deals +50% bonus execute damage on low HP target
        world.units[enemy].hp = world.units[enemy].max_hp() * 0.25;
        let hp_before_e = world.units[enemy].hp;
        assert!(world.order_cast_spell(jester, SpellSlot::E, world.units[enemy].pos, Some(enemy)));
        for _ in 0..25 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].status.contains(StatusFlags::SLOWED));
        assert!(world.units[enemy].hp < hp_before_e - 80.0);

        // R Hallucinate leaves an explosive decoy at Jester's position and blinks Jester away in Stealth
        world.units[enemy].hp = 500.0;
        world.units[jester].pos = world.units[enemy].pos + Vec2::new(0.5, 0.0);
        let hp_before_r = world.units[enemy].hp;
        assert!(world.order_cast_spell(jester, SpellSlot::R, Vec2::new(-4.0, 0.0), None));
        assert!(world.units[jester].status.contains(StatusFlags::STEALTHED));
        for _ in 0..95 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].hp < hp_before_r - 100.0);
    }

    #[test]
    fn sorora_full_combo_q_rejuv_w_heal_e_silence_root_r_global_wish() {
        let mut world = World::new(GameMap::aram_bridge());
        let sorora = world.spawn_champion(ChampionId::Sorora, Team::Blue, Vec2::new(-3.0, 0.0));
        let ally = world.spawn_champion(ChampionId::Walldo, Team::Blue, Vec2::new(-1.0, 0.0));
        let enemy = world.spawn_champion(ChampionId::Kitena, Team::Red, Vec2::new(2.0, 0.0));
        let base_ms = world.units[sorora].stats.move_speed;

        // Passive (Feline Instinct): +25% MS when an allied champion is below 45% HP
        world.units[ally].hp = world.units[ally].max_hp() * 0.30;
        world.step(FIXED_DT);
        assert!(world.units[sorora].buffs.has(BuffKind::SororaSprint));
        assert!(world.units[sorora].stats.move_speed > base_ms * 1.20);

        // Q Starcall: damages & slows enemy, heals Sorora, and grants Rejuvenation
        world.units[sorora].hp = world.units[sorora].max_hp() * 0.70;
        let sorora_hp_before_q = world.units[sorora].hp;
        let enemy_hp_before_q = world.units[enemy].hp;
        assert!(world.order_cast_spell(sorora, SpellSlot::Q, world.units[enemy].pos, None));
        for _ in 0..40 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].hp < enemy_hp_before_q - 40.0);
        assert!(world.units[enemy].status.contains(StatusFlags::SLOWED));
        assert!(world.units[sorora].hp > sorora_hp_before_q + 20.0);
        assert!(world.units[sorora].buffs.has(BuffKind::SororaRejuv));

        // W Astral Heal: heals ally with Rejuv bonus and consumes Rejuv
        let ally_hp_before_w = world.units[ally].hp;
        assert!(world.order_cast_spell(sorora, SpellSlot::W, world.units[ally].pos, Some(ally)));
        for _ in 0..15 {
            world.step(FIXED_DT);
        }
        assert!(world.units[ally].hp > ally_hp_before_w + 150.0);
        assert!(!world.units[sorora].buffs.has(BuffKind::SororaRejuv));

        // E Equinox Silence: silences immediately (popup emitted ONCE, never spammed!) and roots at 1.5s
        let mut silence_popups = 0usize;
        assert!(world.order_cast_spell(sorora, SpellSlot::E, world.units[enemy].pos, None));
        for _ in 0..12 {
            world.step(FIXED_DT);
            silence_popups += world
                .events
                .iter()
                .filter(|e| {
                    matches!(
                        e,
                        SimEvent::StatusApplied {
                            kind: StatusPopupKind::Silence,
                            ..
                        }
                    )
                })
                .count();
        }
        assert!(world.units[enemy].status.contains(StatusFlags::SILENCED));
        for _ in 0..95 {
            world.step(FIXED_DT);
            silence_popups += world
                .events
                .iter()
                .filter(|e| {
                    matches!(
                        e,
                        SimEvent::StatusApplied {
                            kind: StatusPopupKind::Silence,
                            ..
                        }
                    )
                })
                .count();
        }
        assert_eq!(silence_popups, 1, "Equinox Silence must only emit SILENCED popup once!");
        assert!(world.units[enemy].status.contains(StatusFlags::ROOTED));

        // R Global Wish: heals all living allied champions globally (+50% bonus below 40% HP)
        world.units[ally].hp = world.units[ally].max_hp() * 0.25;
        let ally_hp_before_r = world.units[ally].hp;
        assert!(world.order_cast_spell(sorora, SpellSlot::R, world.units[sorora].pos, None));
        for _ in 0..15 {
            world.step(FIXED_DT);
        }
        assert!(world.units[ally].hp > ally_hp_before_r + 220.0);
    }

    #[test]
    fn pathovic_full_combo_q_cleaver_w_stun_e_as_slow_r_cleanse_dr() {
        let mut world = World::new(GameMap::aram_bridge());
        let pat = world.spawn_champion(ChampionId::Pathovic, Team::Blue, Vec2::new(-3.0, 0.0));
        let enemy = world.spawn_champion(ChampionId::Kitena, Team::Red, Vec2::new(2.0, 0.0));
        let enemy_base_as = world.units[enemy].stats.attack_speed;

        // Passive (Unstoppable Grit): rapid missing-HP regen when wounded
        world.units[pat].hp = world.units[pat].max_hp() * 0.30;
        let hp_before_regen = world.units[pat].hp;
        for _ in 0..60 {
            world.step(FIXED_DT);
        }
        assert!(
            world.units[pat].hp > hp_before_regen + 12.0,
            "Pat'hovic passive should rapidly regen missing HP"
        );

        // Q Executioner's Cleaver: % current HP magic damage + 40% Slow
        let enemy_hp_before_q = world.units[enemy].hp;
        assert!(world.order_cast_spell(pat, SpellSlot::Q, world.units[enemy].pos, None));
        for _ in 0..25 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].hp < enemy_hp_before_q - 60.0);
        assert!(world.units[enemy].status.contains(StatusFlags::SLOWED));

        // W Brutal Lunge: gap-closer leap that Stuns enemy on landing
        assert!(world.order_cast_spell(pat, SpellSlot::W, world.units[enemy].pos, None));
        for _ in 0..35 {
            world.step(FIXED_DT);
        }
        assert!(world.units[enemy].status.contains(StatusFlags::STUNNED));

        // E Iron Tremor: AoE damage + self shield + -35% Attack Speed Slow on enemy
        assert!(world.order_cast_spell(pat, SpellSlot::E, world.units[pat].pos, None));
        for _ in 0..10 {
            world.step(FIXED_DT);
        }
        assert!(world.units[pat].shields.total() > 80.0);
        assert!(
            world.units[enemy].stats.attack_speed < enemy_base_as * 0.72,
            "Pat'hovic E should reduce enemy Attack Speed by 35%"
        );

        // R Unbreakable Will: usable WHILE Stunned to Cleanse CC & reduce incoming damage by 55%!
        world.apply_cc_or_buff(pat, BuffKind::Stun, Some(enemy), 2.0, 1, 1, 0.0);
        world.units[pat].recompute_stats();
        assert!(world.units[pat].status.contains(StatusFlags::STUNNED));
        assert!(
            world.order_cast_spell(pat, SpellSlot::R, world.units[pat].pos, None),
            "Pat'hovic R must be castable while Stunned to Cleanse CC"
        );
        assert!(!world.units[pat].status.contains(StatusFlags::STUNNED));
        assert!(world.units[pat].buffs.has(BuffKind::PathovicUnbreakable));

        world.units[pat].shields.clear();
        let hp_before_hit = world.units[pat].hp;
        world.queue_damage(DamageRequest {
            source: enemy,
            target: pat,
            raw_amount: 200.0,
            dmg_type: DamageType::Physical,
            is_basic_attack: false,
            is_crit: false,
        });
        world.step(FIXED_DT);
        let dmg_taken = hp_before_hit - world.units[pat].hp;
        assert!(
            dmg_taken < 70.0,
            "Pat'hovic R 55% DR + Armor should heavily mitigate 200 raw physical damage (took {dmg_taken})"
        );
    }
