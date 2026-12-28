use crate::buffs::{BuffKind, ShieldKind};
use crate::events::{DamageRequest, DamageType, ProjectileVisual, SimEvent, ZoneVisual};
use crate::projectiles::{ProjectileEffect, ProjectileHitFilter};
use crate::spells::{IndicatorShape, SpellSlot, SpellSpec, SpellTargetRule};
use crate::world::{Team, UnitId, World};
use glam::Vec2;

pub const SPELLS: [SpellSpec; 4] = [
    SpellSpec {
        name: "Gancho de Taller",
        mana_cost: 65.0,
        base_cd: 11.0,
        cast_time: 0.16,
        range: 13.5,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::Line {
            range: 14,
            width_cm: 95,
        },
    },
    SpellSpec {
        name: "Cebo de Chatarra",
        mana_cost: 50.0,
        base_cd: 9.5,
        cast_time: 0.08,
        range: 5.5,
        is_movement: false,
        target_rule: SpellTargetRule::EnemyChampion,
        indicator: IndicatorShape::Targeted { range: 6 },
    },
    SpellSpec {
        name: "Golpe de Pistón",
        mana_cost: 40.0,
        base_cd: 7.0,
        cast_time: 0.0,
        range: 0.0,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::None,
    },
    SpellSpec {
        name: "Cortocircuito",
        mana_cost: 90.0,
        base_cd: 34.0,
        cast_time: 0.15,
        range: 0.0,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::SelfCircle { radius_cm: 520 },
    },
];

/// Passive: Scrap Plating — grants a scrap shield when Catch-o immobilizes an enemy champion (6s CD).
pub fn try_trigger_scrap_shield(world: &mut World, caster: UnitId, victim: UnitId) {
    let victim_is_champ = world
        .units
        .get(victim)
        .is_some_and(|v| v.kind.is_champion());
    if !victim_is_champ {
        return;
    }
    if let Some(u) = world.units.get_mut(caster) {
        if !u.alive || u.buffs.has(BuffKind::CatchoScrapCd) {
            return;
        }
        let shield_amt = 85.0 + u.max_hp() * 0.08;
        u.shields.add(ShieldKind::All, shield_amt, 3.2);
        u.buffs
            .apply(BuffKind::CatchoScrapCd, Some(caster), 6.0, 1, 1, 1.0, 0.0);
    }
}

pub fn cast(
    world: &mut World,
    caster: UnitId,
    slot: SpellSlot,
    target_pos: Vec2,
    target_unit: Option<UnitId>,
) {
    match slot {
        SpellSlot::Q => {
            // Long mechanical grappling hook: pulls the first enemy hit right in front of Catch-o!
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let ad = u.stats.ad;
            let dir = (target_pos - origin).normalize_or_zero();
            let dir = if dir.length_squared() > 0.0 {
                dir
            } else {
                Vec2::from_angle(u.facing)
            };

            world.spawn_linear_projectile(
                caster,
                origin + dir * 0.65,
                dir,
                25.0,
                SPELLS[0].range,
                0.50,
                ProjectileHitFilter::Enemies,
                ProjectileVisual::RustHook,
                ProjectileEffect::CatchoHook {
                    damage: 85.0 + ad * 0.75,
                    stun_duration: 0.55,
                },
                0,
                0,
            );
        }
        SpellSlot::W => {
            // Point-and-click Scrap Bait: taunts the target enemy to walk & attack Catch-o!
            let Some(tid) = target_unit else { return };
            let Some(u) = world.units.get(caster) else { return };
            let my_team = u.team;
            let my_pos = u.pos;
            let ad = u.stats.ad;
            let Some(t) = world.units.get(tid) else { return };
            if !t.alive || t.team == my_team || t.team == Team::Neutral || t.kind.is_structure() {
                return;
            }
            if my_pos.distance(t.pos) > SPELLS[1].range + t.radius + 0.5 {
                return;
            }
            world.queue_damage(DamageRequest {
                source: caster,
                target: tid,
                raw_amount: 50.0 + ad * 0.40,
                dmg_type: DamageType::Magic,
                is_basic_attack: false,
                is_crit: false,
            });
            world.apply_cc_or_buff(tid, BuffKind::Taunt, Some(caster), 1.35, 1, 1, 0.0);
            try_trigger_scrap_shield(world, caster, tid);
        }
        SpellSlot::E => {
            // Piston Slam: empowers next basic attack with bonus physical damage + Airborne knockup & resets AA!
            if let Some(u) = world.units.get_mut(caster) {
                u.buffs
                    .apply(BuffKind::CatchoPistonE, Some(caster), 4.5, 1, 1, 55.0, 0.0);
                u.attack_cooldown = 0.0;
                u.windup_remaining = 0.0;
                u.windup_target = None;
            }
        }
        SpellSlot::R => {
            // Static Overdrive: AoE electromagnetic burst around Catch-o, shatters shields & silences!
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let team = u.team;
            let dmg = 160.0 + u.stats.ap * 0.70 + u.stats.ad * 0.60;
            let radius = 5.2;

            let enemies = world.query_enemies_in_radius(origin, radius, team);
            for eid in enemies {
                if let Some(e) = world.units.get_mut(eid) {
                    if !e.kind.is_structure() {
                        e.shields.clear();
                    }
                }
                world.queue_damage(DamageRequest {
                    source: caster,
                    target: eid,
                    raw_amount: dmg,
                    dmg_type: DamageType::Magic,
                    is_basic_attack: false,
                    is_crit: false,
                });
                if world.units.get(eid).is_some_and(|e| !e.kind.is_structure()) {
                    world.apply_cc_or_buff(eid, BuffKind::Silence, Some(caster), 1.25, 1, 1, 0.0);
                }
            }
            let _ = team == Team::Neutral;
            world.events.push(SimEvent::ImpactBurst {
                pos: origin,
                radius,
                visual: ZoneVisual::StaticBurst,
            });
        }
    }
}
