use crate::buffs::BuffKind;
use crate::events::{ProjectileVisual, ZoneVisual};
use crate::projectiles::{ProjectileEffect, ProjectileHitFilter};
use crate::spells::{
    AreaZone, ForcedMove, ForcedMoveArrival, ForcedMoveKind, IndicatorShape, SpellSlot, SpellSpec,
    SpellTargetRule, ZoneEffect,
};
use crate::world::{UnitId, World};
use glam::Vec2;

pub const SPELLS: [SpellSpec; 4] = [
    SpellSpec {
        name: "Tiro de Pólvora",
        mana_cost: 55.0,
        base_cd: 7.5,
        cast_time: 0.14,
        range: 8.2,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::Line {
            range: 8,
            width_cm: 110,
        },
    },
    SpellSpec {
        name: "Polvareda",
        mana_cost: 55.0,
        base_cd: 11.0,
        cast_time: 0.12,
        range: 9.5,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::CircleAoe {
            range: 10,
            radius_cm: 290,
        },
    },
    SpellSpec {
        name: "Desenfunde Rápido",
        mana_cost: 40.0,
        base_cd: 9.0,
        cast_time: 0.0,
        range: 4.6,
        is_movement: true,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::Line {
            range: 5,
            width_cm: 75,
        },
    },
    SpellSpec {
        name: "Calibre Pesado",
        mana_cost: 90.0,
        base_cd: 34.0,
        cast_time: 0.18,
        range: 13.0,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::Line {
            range: 13,
            width_cm: 140,
        },
    },
];

pub fn cast(
    world: &mut World,
    caster: UnitId,
    slot: SpellSlot,
    target_pos: Vec2,
    _target_unit: Option<UnitId>,
) {
    match slot {
        SpellSlot::Q => {
            // Powder Shot: pierces enemies along a line, then detonates in a delayed powder blast
            // at the end of its path (or immediately upon striking a bridge wall!).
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
                origin + dir * 0.55,
                dir,
                26.0,
                SPELLS[0].range,
                0.55,
                ProjectileHitFilter::Enemies,
                ProjectileVisual::PowderShell,
                ProjectileEffect::BersoPowderShot {
                    damage: 65.0 + ad * 0.75,
                    detonate_damage: 95.0 + ad * 0.90,
                    detonate_radius: 2.5,
                },
                0,
                12,
            );
        }
        SpellSlot::W => {
            // Dust Cloud: lobs a powder canister creating a 2.9m smoke blast that slows heavily & silences briefly!
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let team = u.team;
            let dmg = 70.0 + u.stats.ap * 0.60 + u.stats.ad * 0.35;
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
                radius: 2.9,
                elapsed: 0.0,
                duration: 0.28,
                visual: ZoneVisual::SmokeCloud,
                effect: ZoneEffect::BersoSmokeCloud {
                    owner: caster,
                    team,
                    damage: dmg,
                    slow: 0.45,
                    silence_dur: 0.75,
                },
            });
        }
        SpellSlot::E => {
            // Quickdraw: tactical 4.6m dash, resets AA timer, loads +1 cylinder stack, and grants stacking Grit!
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let dir = (target_pos - origin).normalize_or_zero();
            let dir = if dir.length_squared() > 0.0 {
                dir
            } else {
                Vec2::from_angle(u.facing)
            };
            let dist = SPELLS[2].range;
            let speed = 18.5;
            let dur = dist / speed;

            if let Some(me) = world.units.get_mut(caster) {
                me.facing = dir.y.atan2(dir.x);
                me.path.clear();
                me.path_index = 0;
                me.attack_cooldown = 0.0;
                me.windup_remaining = 0.0;
                me.windup_target = None;
                // Stacking True Grit (+18 Armor / +12 MR per stack, up to 3 stacks)
                me.buffs
                    .apply(BuffKind::BersoGrit, Some(caster), 4.5, 1, 3, 18.0, 0.0);
                // Advance Six-Shooter cylinder by +1 toward guaranteed crit shot!
                me.buffs
                    .apply(BuffKind::BersoCylinder, Some(caster), 8.0, 1, 5, 1.0, 0.0);
                me.spells.passive_stacks = me.buffs.stacks(BuffKind::BersoCylinder);
                me.forced_move = Some(ForcedMove {
                    kind: ForcedMoveKind::Dash,
                    start: origin,
                    dest: origin + dir * dist,
                    speed,
                    elapsed: 0.0,
                    duration: dur,
                    arc_height: 0.22,
                    can_cross_walls: false,
                    follow_target: None,
                    source: Some(caster),
                    on_complete: ForcedMoveArrival::None,
                });
            }
        }
        SpellSlot::R => {
            // High Noon Blast: massive explosive revolver round that blasts a shrapnel cone behind impact
            // while recoiling Berso backward!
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
                origin + dir * 0.75,
                dir,
                32.0,
                SPELLS[3].range,
                0.70,
                ProjectileHitFilter::EnemyChampions,
                ProjectileVisual::HeavyShell,
                ProjectileEffect::BersoHighNoon {
                    primary_damage: 210.0 + ad * 1.15,
                    cone_damage: 155.0 + ad * 0.85,
                    cone_range: 5.5,
                    dir,
                },
                0,
                0,
            );

            // Signature revolver recoil kickback (stops cleanly at bridge walls)
            let back_dist = 2.6;
            let speed = 17.0;
            let dur = back_dist / speed;
            if let Some(me) = world.units.get_mut(caster) {
                me.facing = dir.y.atan2(dir.x);
                me.path.clear();
                me.path_index = 0;
                me.forced_move = Some(ForcedMove {
                    kind: ForcedMoveKind::Dash,
                    start: origin,
                    dest: origin - dir * back_dist,
                    speed,
                    elapsed: 0.0,
                    duration: dur,
                    arc_height: 0.25,
                    can_cross_walls: false,
                    follow_target: None,
                    source: Some(caster),
                    on_complete: ForcedMoveArrival::None,
                });
            }
        }
    }
}
