use crate::buffs::BuffKind;
use crate::events::ProjectileVisual;
use crate::projectiles::{ProjectileEffect, ProjectileHitFilter};
use crate::spells::{
    ForcedMove, ForcedMoveArrival, ForcedMoveKind, IndicatorShape, SpellSlot, SpellSpec,
    SpellTargetRule,
};
use crate::world::{UnitId, World};
use glam::Vec2;

pub const SPELLS: [SpellSpec; 4] = [
    SpellSpec {
        name: "Concentración",
        mana_cost: 30.0,
        base_cd: 6.0,
        cast_time: 0.0,
        range: 0.0,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::None,
    },
    SpellSpec {
        name: "Descarga en Abanico",
        mana_cost: 45.0,
        base_cd: 6.5,
        cast_time: 0.14,
        range: 12.0,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::Cone {
            range: 12,
            half_angle_deg: 24,
        },
    },
    SpellSpec {
        name: "Red Evasiva",
        mana_cost: 50.0,
        base_cd: 10.5,
        cast_time: 0.08,
        range: 9.0,
        is_movement: true,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::Line {
            range: 9,
            width_cm: 120,
        },
    },
    SpellSpec {
        name: "Flecha de Cristal",
        mana_cost: 90.0,
        base_cd: 36.0,
        cast_time: 0.22,
        range: 55.0,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::Line {
            range: 24,
            width_cm: 190,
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
            // Consumes Focus stacks (1..4) for scaled Attack Speed + empowered frost bolts
            if let Some(u) = world.units.get_mut(caster) {
                let stacks = u.buffs.stacks(BuffKind::KitenaFocusStacks).max(1);
                u.buffs.remove_kind(BuffKind::KitenaFocusStacks);
                let as_bonus = 0.25 + (stacks as f32) * 0.06; // up to +49% AS at 4 stacks!
                u.buffs
                    .apply(BuffKind::KitenaFocusActive, Some(caster), 4.0, 1, 1, as_bonus, 0.0);
                u.spells.passive_stacks = 0;
            }
        }
        SpellSlot::W => {
            // 7-arrow cone volley sharing a single group_id (max 1 hit per enemy)
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let ad = u.stats.ad;
            let base_dir = (target_pos - origin).normalize_or_zero();
            let base_dir = if base_dir.length_squared() > 0.0 {
                base_dir
            } else {
                Vec2::from_angle(u.facing)
            };
            let base_ang = base_dir.y.atan2(base_dir.x);
            let group_id = world.alloc_group_id();
            let count = 7i32;
            let half_spread = 24.0_f32.to_radians();

            for i in 0..count {
                let t = (i as f32 / (count - 1) as f32) * 2.0 - 1.0;
                let dir = Vec2::from_angle(base_ang + t * half_spread);
                world.spawn_linear_projectile(
                    caster,
                    origin + dir * 0.55,
                    dir,
                    26.0,
                    SPELLS[1].range,
                    0.38,
                    ProjectileHitFilter::Enemies,
                    ProjectileVisual::FrostArrow,
                    ProjectileEffect::KitenaVolleyArrow {
                        damage: 65.0 + ad * 0.75,
                        slow: 0.30,
                    },
                    group_id,
                    0,
                );
            }
        }
        SpellSlot::E => {
            // Fires snare net forward while backflipping away for kiting!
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
                origin + dir * 0.5,
                dir,
                22.0,
                SPELLS[2].range,
                0.62,
                ProjectileHitFilter::Enemies,
                ProjectileVisual::KitenaNet,
                ProjectileEffect::KitenaSnareNet {
                    damage: 60.0 + u.stats.ap * 0.5,
                    root_duration: 1.1,
                },
                0,
                0,
            );

            // Recoil backstep dash (stops cleanly at walls)
            let back_dist = 4.2;
            let speed = 18.0;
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
                    arc_height: 0.55,
                    can_cross_walls: false,
                    follow_target: None,
                    source: Some(caster),
                    on_complete: ForcedMoveArrival::None,
                });
            }
        }
        SpellSlot::R => {
            // Giant Enchanted Crystal Arrow (champions only, distance-scaled stun + AoE splash)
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
                origin + dir * 0.8,
                dir,
                24.0,
                SPELLS[3].range,
                0.95,
                ProjectileHitFilter::EnemyChampions,
                ProjectileVisual::CrystalArrow,
                ProjectileEffect::KitenaCrystalArrow {
                    base_damage: 185.0 + ad * 0.80,
                    splash_radius: 3.3,
                },
                0,
                0,
            );
        }
    }
}
