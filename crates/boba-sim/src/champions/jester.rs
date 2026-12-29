use crate::buffs::BuffKind;
use crate::events::{ProjectileVisual, SimEvent, ZoneVisual};
use crate::projectiles::ProjectileEffect;
use crate::spells::{AreaZone, IndicatorShape, SpellSlot, SpellSpec, SpellTargetRule, ZoneEffect};
use crate::world::{Team, UnitId, World};
use glam::Vec2;

pub const SPELLS: [SpellSpec; 4] = [
    SpellSpec {
        name: "Engaño",
        mana_cost: 45.0,
        base_cd: 9.5,
        cast_time: 0.0,
        range: 6.2,
        is_movement: true,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::Line {
            range: 6,
            width_cm: 75,
        },
    },
    SpellSpec {
        name: "Juguete a Cuerda",
        mana_cost: 45.0,
        base_cd: 11.0,
        cast_time: 0.12,
        range: 7.5,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::CircleAoe {
            range: 8,
            radius_cm: 260,
        },
    },
    SpellSpec {
        name: "Daga Venenosa",
        mana_cost: 40.0,
        base_cd: 7.0,
        cast_time: 0.12,
        range: 7.5,
        is_movement: false,
        target_rule: SpellTargetRule::EnemyUnit,
        indicator: IndicatorShape::Targeted { range: 8 },
    },
    SpellSpec {
        name: "Doble Acto",
        mana_cost: 60.0,
        base_cd: 34.0,
        cast_time: 0.0,
        range: 5.0,
        is_movement: true,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::SelfCircle { radius_cm: 360 },
    },
];

pub fn cast(
    world: &mut World,
    caster: UnitId,
    slot: SpellSlot,
    target_pos: Vec2,
    target_unit: Option<UnitId>,
) {
    match slot {
        SpellSlot::Q => {
            // Deceive: instant blink up to 6.2m + 2.2s Stealth + empowered ambush basic attack!
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let radius = u.radius;
            let delta = target_pos - origin;
            let dist = delta.length();
            let dir = if dist > 0.01 {
                delta / dist
            } else {
                Vec2::from_angle(u.facing)
            };
            let blink_dist = dist.min(SPELLS[0].range);
            let raw_dest = origin + dir * blink_dist;
            let dest = world.map.resolve_wall_collision(raw_dest, radius);

            // Smoke puff left at origin so enemies see the trick!
            world.events.push(SimEvent::ImpactBurst {
                pos: origin,
                radius: 1.6,
                visual: ZoneVisual::JesterSmoke,
            });

            if let Some(me) = world.units.get_mut(caster) {
                me.pos = dest;
                me.facing = dir.y.atan2(dir.x);
                me.path.clear();
                me.path_index = 0;
                me.forced_move = None;
                me.buffs
                    .apply(BuffKind::JesterStealth, Some(caster), 2.2, 1, 1, 0.20, 0.0);
                me.buffs
                    .apply(BuffKind::JesterAmbush, Some(caster), 3.5, 1, 1, 55.0, 0.0);
                me.recompute_stats();
            }
        }
        SpellSlot::W => {
            // Wind-Up Toy (Maokai-sapling style): tosses a wind-up jester toy that chases the nearest
            // enemy within 5.5m, then explodes in 2.6m AoE magic damage + heavy 45% Slow!
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let team = u.team;
            let dmg = 105.0 + u.stats.ap * 0.65 + u.stats.ad * 0.45;
            let delta = target_pos - origin;
            let dist = delta.length();
            let dest = if dist > SPELLS[1].range {
                origin + (delta / dist) * SPELLS[1].range
            } else {
                target_pos
            };
            let dest = world.map.resolve_wall_collision(dest, 0.45);
            let net_id = world.alloc_net_id();
            world.zones.insert(AreaZone {
                net_id,
                owner: caster,
                team,
                pos: dest,
                radius: 2.6,
                elapsed: 0.0,
                duration: 5.5,
                visual: ZoneVisual::JesterToy,
                effect: ZoneEffect::JesterWindupToy {
                    owner: caster,
                    team,
                    arm_time: 0.30,
                    damage: dmg,
                    slow: 0.45,
                    chase_radius: 5.8,
                },
            });
        }
        SpellSlot::E => {
            // Two-Shiv: point-and-click poisoned dagger; slows 35% and deals +50% execute damage below 35% HP!
            let Some(tid) = target_unit else { return };
            let Some(u) = world.units.get(caster) else { return };
            let my_team = u.team;
            let origin = u.pos;
            let base_dmg = 75.0 + u.stats.ad * 0.70 + u.stats.ap * 0.50;
            let Some(t) = world.units.get(tid) else { return };
            if !t.alive || t.team == my_team || t.team == Team::Neutral || t.kind.is_structure() {
                return;
            }
            if origin.distance(t.pos) > SPELLS[2].range + t.radius + 0.5 {
                return;
            }
            // Casting E breaks stealth cleanly
            if let Some(me) = world.units.get_mut(caster) {
                me.buffs.remove_kind(BuffKind::JesterStealth);
                me.recompute_stats();
            }
            world.spawn_homing_projectile(
                caster,
                tid,
                origin,
                24.0,
                ProjectileVisual::JesterDagger,
                ProjectileEffect::JesterShiv {
                    base_damage: base_dmg,
                    slow: 0.35,
                },
            );
        }
        SpellSlot::R => {
            // Hallucinate (Double Act): Jester vanishes into stealth + sidestep blink while leaving
            // an explosive harlequin decoy at his old spot that detonates in 1.4s for heavy AoE + Stun!
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let team = u.team;
            let radius = u.radius;
            let dmg = 185.0 + u.stats.ad * 0.85 + u.stats.ap * 0.80;
            let dir = (target_pos - origin).normalize_or_zero();
            let dir = if dir.length_squared() > 0.0 {
                dir
            } else {
                Vec2::from_angle(u.facing)
            };
            let dest = world.map.resolve_wall_collision(origin + dir * 3.0, radius);

            // Visible 3D explosive decoy clone left behind at Jester's original position!
            let net_id = world.alloc_net_id();
            world.zones.insert(AreaZone {
                net_id,
                owner: caster,
                team,
                pos: origin,
                radius: 3.6,
                elapsed: 0.0,
                duration: 1.4,
                visual: ZoneVisual::JesterDecoy,
                effect: ZoneEffect::JesterDecoyBlast {
                    owner: caster,
                    team,
                    damage: dmg,
                    stun_duration: 1.1,
                },
            });

            if let Some(me) = world.units.get_mut(caster) {
                me.pos = dest;
                me.facing = dir.y.atan2(dir.x);
                me.path.clear();
                me.path_index = 0;
                me.forced_move = None;
                me.buffs
                    .apply(BuffKind::JesterStealth, Some(caster), 1.6, 1, 1, 0.25, 0.0);
                me.buffs
                    .apply(BuffKind::JesterAmbush, Some(caster), 3.0, 1, 1, 55.0, 0.0);
                me.recompute_stats();
            }
        }
    }
}
