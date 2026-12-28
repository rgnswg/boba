use crate::buffs::BuffKind;
use crate::events::{DamageRequest, DamageType, ProjectileVisual, SimEvent, ZoneVisual};
use crate::projectiles::{ProjectileEffect, ProjectileHitFilter};
use crate::spells::{AreaZone, IndicatorShape, SpellSlot, SpellSpec, SpellTargetRule, ZoneEffect};
use crate::world::{Team, UnitId, World};
use glam::Vec2;

pub const SPELLS: [SpellSpec; 4] = [
    SpellSpec {
        name: "Lanza Ígnea",
        mana_cost: 50.0,
        base_cd: 6.5,
        cast_time: 0.14,
        range: 11.5,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::Line {
            range: 12,
            width_cm: 85,
        },
    },
    SpellSpec {
        name: "Pilar de Ceniza",
        mana_cost: 65.0,
        base_cd: 8.5,
        cast_time: 0.16,
        range: 9.5,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::CircleAoe {
            range: 10,
            radius_cm: 280,
        },
    },
    SpellSpec {
        name: "Avivar",
        mana_cost: 60.0,
        base_cd: 8.0,
        cast_time: 0.10,
        range: 7.5,
        is_movement: false,
        target_rule: SpellTargetRule::EnemyChampion,
        indicator: IndicatorShape::Targeted { range: 8 },
    },
    SpellSpec {
        name: "Esfera Incandescente",
        mana_cost: 100.0,
        base_cd: 36.0,
        cast_time: 0.18,
        range: 8.5,
        is_movement: false,
        target_rule: SpellTargetRule::EnemyChampion,
        indicator: IndicatorShape::Targeted { range: 9 },
    },
];

/// Passive: Living Ember — applies a stack of `PyraBurn` (4.0s, max 3).
/// Reaching 3 stacks detonates a 2.8m AoE ember burst (`95 + 55% AP`) and resets stacks!
/// Returns `true` if the target was ALREADY burning before this hit (unlocking spell combo bonuses).
pub fn apply_ember_and_check_combo(world: &mut World, caster: UnitId, target: UnitId) -> bool {
    let was_burning = world
        .units
        .get(target)
        .is_some_and(|t| t.buffs.has(BuffKind::PyraBurn));

    let (caster_ap, caster_team) = world
        .units
        .get(caster)
        .map_or((0.0, Team::Neutral), |c| (c.stats.ap, c.team));

    let (detonate_pos, should_detonate) = if let Some(t) = world.units.get_mut(target) {
        if !t.alive || t.kind.is_structure() {
            return was_burning;
        }
        t.buffs
            .apply(BuffKind::PyraBurn, Some(caster), 4.0, 1, 3, 1.0, 0.0);
        if t.buffs.stacks(BuffKind::PyraBurn) >= 3 {
            t.buffs.remove_kind(BuffKind::PyraBurn);
            (t.pos, true)
        } else {
            (t.pos, false)
        }
    } else {
        return was_burning;
    };

    if should_detonate {
        let radius = 2.8;
        let dmg = 95.0 + caster_ap * 0.55;
        let victims = world.query_enemies_in_radius(detonate_pos, radius, caster_team);
        for vid in victims {
            world.queue_damage(DamageRequest {
                source: caster,
                target: vid,
                raw_amount: dmg,
                dmg_type: DamageType::Magic,
                is_basic_attack: false,
                is_crit: false,
            });
        }
        world.events.push(SimEvent::ImpactBurst {
            pos: detonate_pos,
            radius,
            visual: ZoneVisual::FlamePillar,
        });
    }

    was_burning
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
            // Ignition Bolt: fast linear fireball; Stuns for 1.35s if target is already Burning!
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let ap = u.stats.ap;
            let dir = (target_pos - origin).normalize_or_zero();
            let dir = if dir.length_squared() > 0.0 {
                dir
            } else {
                Vec2::from_angle(u.facing)
            };

            world.spawn_linear_projectile(
                caster,
                origin + dir * 0.55,
                dir,
                25.0,
                SPELLS[0].range,
                0.45,
                ProjectileHitFilter::Enemies,
                ProjectileVisual::FireBolt,
                ProjectileEffect::PyraIgnitionBolt {
                    damage: 75.0 + ap * 0.65,
                    stun_duration: 1.35,
                },
                0,
                0,
            );
        }
        SpellSlot::W => {
            // Cinder Pillar: delayed 0.48s AoE flame column; +25% damage & 30% Slow if target is Burning!
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let team = u.team;
            let dmg = 90.0 + u.stats.ap * 0.75;
            let delta = target_pos - origin;
            let dist = delta.length();
            let dest = if dist > SPELLS[1].range {
                origin + (delta / dist) * SPELLS[1].range
            } else {
                target_pos
            };
            let net_id = world.alloc_net_id();
            world.zones.insert(AreaZone {
                net_id,
                owner: caster,
                team,
                pos: dest,
                radius: 2.8,
                elapsed: 0.0,
                duration: 0.48,
                visual: ZoneVisual::FlamePillar,
                effect: ZoneEffect::PyraCinderPillar {
                    owner: caster,
                    team,
                    damage: dmg,
                },
            });
        }
        SpellSlot::E => {
            // Fan the Flames: targeted ignition; spreads Burning in 2.6m (or huge 5.0m if target is already Burning!)
            let Some(tid) = target_unit else { return };
            let Some(u) = world.units.get(caster) else { return };
            let my_team = u.team;
            let my_pos = u.pos;
            let dmg = 65.0 + u.stats.ap * 0.55;
            let Some(t) = world.units.get(tid) else { return };
            if !t.alive || t.team == my_team || t.team == Team::Neutral || t.kind.is_structure() {
                return;
            }
            if my_pos.distance(t.pos) > SPELLS[2].range + t.radius + 0.5 {
                return;
            }
            let t_pos = t.pos;
            let was_burning = apply_ember_and_check_combo(world, caster, tid);
            world.queue_damage(DamageRequest {
                source: caster,
                target: tid,
                raw_amount: dmg,
                dmg_type: DamageType::Magic,
                is_basic_attack: false,
                is_crit: false,
            });

            let spread_r = if was_burning { 5.0 } else { 2.6 };
            let nearby = world.query_enemies_in_radius(t_pos, spread_r, my_team);
            for nid in nearby {
                if nid == tid {
                    continue;
                }
                apply_ember_and_check_combo(world, caster, nid);
                world.queue_damage(DamageRequest {
                    source: caster,
                    target: nid,
                    raw_amount: dmg * 0.85,
                    dmg_type: DamageType::Magic,
                    is_basic_attack: false,
                    is_crit: false,
                });
            }
            world.events.push(SimEvent::ImpactBurst {
                pos: t_pos,
                radius: spread_r,
                visual: ZoneVisual::FlamePillar,
            });
        }
        SpellSlot::R => {
            // Pyroclasm Bounce: homing bouncing fireball (up to 4 extra bounces = 5 total hits!)
            let Some(tid) = target_unit else { return };
            let Some(u) = world.units.get(caster) else { return };
            let my_team = u.team;
            let origin = u.pos;
            let dmg = 145.0 + u.stats.ap * 0.55;
            let Some(t) = world.units.get(tid) else { return };
            if !t.alive || t.team == my_team || t.team == Team::Neutral || t.kind.is_structure() {
                return;
            }
            if origin.distance(t.pos) > SPELLS[3].range + t.radius + 0.5 {
                return;
            }
            world.spawn_homing_projectile(
                caster,
                tid,
                origin,
                19.0,
                ProjectileVisual::Pyroclasm,
                ProjectileEffect::PyraPyroclasm {
                    damage: dmg,
                    bounces_left: 4,
                },
            );
        }
    }
}
