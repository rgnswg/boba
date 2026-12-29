use crate::buffs::{BuffKind, ShieldKind};
use crate::events::{DamageRequest, DamageType, ProjectileVisual, SimEvent, ZoneVisual};
use crate::projectiles::{ProjectileEffect, ProjectileHitFilter};
use crate::spells::{
    ForcedMove, ForcedMoveArrival, ForcedMoveKind, IndicatorShape, SpellSlot, SpellSpec,
    SpellTargetRule,
};
use crate::world::{UnitId, World};
use glam::Vec2;

pub const SPELLS: [SpellSpec; 4] = [
    SpellSpec {
        name: "Hacha de Verdugo",
        mana_cost: 0.0,
        base_cd: 4.5,
        cast_time: 0.14,
        range: 10.5,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::Line {
            range: 11,
            width_cm: 95,
        },
    },
    SpellSpec {
        name: "Salto del Verdugo",
        mana_cost: 0.0,
        base_cd: 9.5,
        cast_time: 0.06,
        range: 6.2,
        is_movement: true,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::CircleAoe {
            range: 6,
            radius_cm: 230,
        },
    },
    SpellSpec {
        name: "Golpe Sísmico",
        mana_cost: 0.0,
        base_cd: 10.0,
        cast_time: 0.10,
        range: 0.0,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::SelfCircle { radius_cm: 400 },
    },
    SpellSpec {
        name: "Voluntad Inquebrantable",
        mana_cost: 0.0,
        base_cd: 52.0,
        cast_time: 0.0,
        range: 0.0,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::SelfCircle { radius_cm: 260 },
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
            // Executioner's Cleaver: heavy chasing cleaver dealing % current HP magic damage + 40% Slow!
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let dir = (target_pos - origin).normalize_or_zero();
            let dir = if dir.length_squared() > 0.0 {
                dir
            } else {
                Vec2::from_angle(u.facing)
            };
            world.spawn_linear_projectile(
                caster,
                origin + dir * 0.6,
                dir,
                23.0,
                SPELLS[0].range,
                0.55,
                ProjectileHitFilter::Enemies,
                ProjectileVisual::ExecutionerAxe,
                ProjectileEffect::PathovicCleaver {
                    base_damage: 55.0,
                    current_hp_pct: 0.16,
                    slow: 0.40,
                },
                0,
                0,
            );
        }
        SpellSlot::W => {
            // Brutal Lunge: short heavy leap (6.2m) that slams on landing (2.3m) and Stuns for 0.85s!
            let Some(u) = world.units.get(caster) else { return };
            let start = u.pos;
            let ad = u.stats.ad;
            let delta = target_pos - start;
            let dist = delta.length().min(SPELLS[1].range).max(1.2);
            let dir = if delta.length_squared() > 1e-4 {
                delta.normalize()
            } else {
                Vec2::from_angle(u.facing)
            };
            let dest = world.map.resolve_wall_collision(start + dir * dist, u.radius);
            let speed = 17.5;
            let duration = (start.distance(dest) / speed).max(0.16);
            if let Some(me) = world.units.get_mut(caster) {
                me.path.clear();
                me.path_index = 0;
                me.facing = dir.y.atan2(dir.x);
                me.forced_move = Some(ForcedMove {
                    kind: ForcedMoveKind::Dash,
                    start,
                    dest,
                    speed,
                    elapsed: 0.0,
                    duration,
                    arc_height: 0.85,
                    can_cross_walls: false,
                    follow_target: None,
                    source: Some(caster),
                    on_complete: ForcedMoveArrival::PathovicWSlam {
                        radius: 2.3,
                        damage: 80.0 + ad * 0.55,
                        stun_duration: 0.85,
                    },
                });
            }
        }
        SpellSlot::E => {
            // Iron Tremor (Malphite E style): AoE physical slam + self Shield & Armor + -35% Attack Speed Slow!
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let team = u.team;
            let dmg = 75.0 + u.stats.ad * 0.45 + u.stats.armor * 0.35;
            let shield_amt = 85.0 + u.max_hp() * 0.08;
            let radius = 4.0;

            if let Some(me) = world.units.get_mut(caster) {
                me.shields.add(ShieldKind::All, shield_amt, 3.0);
                me.buffs
                    .apply(BuffKind::PathovicArmor, Some(caster), 3.5, 1, 1, 25.0, 0.0);
                me.recompute_stats();
            }

            let victims = world.query_enemies_in_radius(origin, radius, team);
            for vid in victims {
                if world.units.get(vid).is_some_and(|e| e.alive && !e.kind.is_structure()) {
                    world.queue_damage(DamageRequest {
                        source: caster,
                        target: vid,
                        raw_amount: dmg,
                        dmg_type: DamageType::Physical,
                        is_basic_attack: false,
                        is_crit: false,
                    });
                    world.apply_cc_or_buff(
                        vid,
                        BuffKind::AttackSpeedSlow,
                        Some(caster),
                        3.0,
                        1,
                        1,
                        0.35,
                    );
                }
            }
            world.events.push(SimEvent::ImpactBurst {
                pos: origin,
                radius,
                visual: ZoneVisual::ExecutionerSlam,
            });
        }
        SpellSlot::R => {
            // Unbreakable Will (Alistar R style): instant CC Cleanse + 55% Damage Reduction for 6.0s!
            let Some(u) = world.units.get(caster) else { return };
            let pos = u.pos;
            if let Some(me) = world.units.get_mut(caster) {
                me.buffs.remove_kind(BuffKind::Stun);
                me.buffs.remove_kind(BuffKind::Root);
                me.buffs.remove_kind(BuffKind::Silence);
                me.buffs.remove_kind(BuffKind::Slow);
                me.buffs.remove_kind(BuffKind::Taunt);
                me.buffs.apply(
                    BuffKind::PathovicUnbreakable,
                    Some(caster),
                    6.0,
                    1,
                    1,
                    0.55,
                    0.0,
                );
                me.recompute_stats();
            }
            world.events.push(SimEvent::ImpactBurst {
                pos,
                radius: 2.8,
                visual: ZoneVisual::UnbreakableRoar,
            });
        }
    }
}
