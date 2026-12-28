use crate::events::{ProjectileVisual, ZoneVisual};
use crate::projectiles::{ProjectileEffect, ProjectileHitFilter};
use crate::spells::{AreaZone, IndicatorShape, SpellSlot, SpellSpec, SpellTargetRule, ZoneEffect};
use crate::world::{Team, UnitId, World};
use glam::Vec2;

pub const SPELLS: [SpellSpec; 4] = [
    SpellSpec {
        name: "Rayo Arcano",
        mana_cost: 45.0,
        base_cd: 5.5,
        cast_time: 0.14,
        range: 11.5,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::Line {
            range: 12,
            width_cm: 90,
        },
    },
    SpellSpec {
        name: "Meteorito de Sombrero",
        mana_cost: 65.0,
        base_cd: 8.5,
        cast_time: 0.14,
        range: 10.5,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::CircleAoe {
            range: 11,
            radius_cm: 240,
        },
    },
    SpellSpec {
        name: "Portal Hipnótico",
        mana_cost: 65.0,
        base_cd: 12.0,
        cast_time: 0.16,
        range: 9.0,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::CircleAoe {
            range: 9,
            radius_cm: 360,
        },
    },
    SpellSpec {
        name: "El Gran Final",
        mana_cost: 100.0,
        base_cd: 36.0,
        cast_time: 0.18,
        range: 8.0,
        is_movement: false,
        target_rule: SpellTargetRule::EnemyChampion,
        indicator: IndicatorShape::Targeted { range: 8 },
    },
];

/// Grants permanent AP scaling to Rick in half-AP units (`1` = +0.5 AP, `2` = +1.0 AP).
pub fn grant_half_ap_stacks(world: &mut World, caster: UnitId, half_ap_units: u16) {
    if half_ap_units == 0 {
        return;
    }
    if let Some(u) = world.units.get_mut(caster) {
        u.rick_stacks = u.rick_stacks.saturating_add(half_ap_units);
        u.recompute_stats();
    }
}

/// Records an R execution (secretly grows Rick's wizard hat!).
pub fn record_r_execute(world: &mut World, caster: UnitId) {
    if let Some(u) = world.units.get_mut(caster) {
        u.rick_r_executes = u.rick_r_executes.saturating_add(1);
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
            // Arcane Bolt: pierces up to 2 targets; grants infinite AP stacks on champion hit or kill!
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
                ProjectileVisual::StormOrb,
                ProjectileEffect::RickArcaneBolt {
                    damage: 80.0 + ap * 0.65,
                },
                0,
                1, // Pierces 1st enemy to hit up to 2 targets!
            );
        }
        SpellSlot::W => {
            // Arcane Drop: heavy 0.95s delayed sky-meteor with massive 100% AP scaling!
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let team = u.team;
            let dmg = 115.0 + u.stats.ap * 1.00;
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
                radius: 2.4,
                elapsed: 0.0,
                duration: 0.95,
                visual: ZoneVisual::ArcaneDrop,
                effect: ZoneEffect::RickArcaneDrop {
                    owner: caster,
                    team,
                    damage: dmg,
                },
            });
        }
        SpellSlot::E => {
            // Hypnotic Portal: opens a 3.6m swirling violet hypnosis portal for 3.5s applying a heavy 55% Slow (no stun!).
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let team = u.team;
            let delta = target_pos - origin;
            let dist = delta.length();
            let dest = if dist > SPELLS[2].range {
                origin + (delta / dist) * SPELLS[2].range
            } else {
                target_pos
            };
            let net_id = world.alloc_net_id();
            world.zones.insert(AreaZone {
                net_id,
                owner: caster,
                team,
                pos: dest,
                radius: 3.6,
                elapsed: 0.0,
                duration: 3.5,
                visual: ZoneVisual::RuneCage,
                effect: ZoneEffect::RickHypnoPortal {
                    owner: caster,
                    team,
                    slow: 0.55,
                },
            });
        }
        SpellSlot::R => {
            // Confetti Execution: massive point-and-click execution scaling up to 2x with missing HP!
            // Killing an enemy champion explodes them in multicolored confetti!
            let Some(tid) = target_unit else { return };
            let Some(u) = world.units.get(caster) else { return };
            let my_team = u.team;
            let origin = u.pos;
            let ap = u.stats.ap;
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
                20.0,
                ProjectileVisual::RickUlt,
                ProjectileEffect::RickConfettiUlt {
                    base_damage: 175.0 + ap * 0.75,
                },
            );
        }
    }
}
