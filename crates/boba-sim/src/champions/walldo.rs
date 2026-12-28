use crate::buffs::BuffKind;
use crate::events::ZoneVisual;
use crate::spells::{
    AreaZone, ForcedMove, ForcedMoveArrival, ForcedMoveKind, IndicatorShape, SpellSlot, SpellSpec,
    SpellTargetRule, ZoneEffect,
};
use crate::world::{UnitId, World};
use glam::Vec2;

pub const SPELLS: [SpellSpec; 4] = [
    SpellSpec {
        name: "Mazo Aplastante",
        mana_cost: 30.0,
        base_cd: 6.0,
        cast_time: 0.0,
        range: 2.5,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::None,
    },
    SpellSpec {
        name: "Postura de Muralla",
        mana_cost: 40.0,
        base_cd: 11.0,
        cast_time: 0.0,
        range: 0.0,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::SelfCircle { radius_cm: 180 },
    },
    SpellSpec {
        name: "Carga Implacable",
        mana_cost: 45.0,
        base_cd: 9.0,
        cast_time: 0.08,
        range: 7.5,
        is_movement: true,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::Line { range: 8, width_cm: 140 },
    },
    SpellSpec {
        name: "Salto Sísmico",
        mana_cost: 80.0,
        base_cd: 34.0,
        cast_time: 0.12,
        range: 9.5,
        is_movement: true,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::CircleAoe { range: 10, radius_cm: 340 },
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
            // Instant Auto-Attack Reset + Empowered next basic attack (bonus dmg + Stun)
            if let Some(u) = world.units.get_mut(caster) {
                u.reset_attack_timer();
                u.buffs
                    .apply(BuffKind::WalldoEmpowerQ, Some(caster), 4.0, 1, 1, 55.0, 0.0);
            }
        }
        SpellSlot::W => {
            // Bodyblock Stance: widens physical bodyblock & skillshot-blocking radius (+55%),
            // grants +35 Armor/MR + reactive thorns for 3.5s.
            if let Some(u) = world.units.get_mut(caster) {
                u.buffs
                    .apply(BuffKind::WalldoIronWall, Some(caster), 3.5, 1, 1, 35.0, 0.0);
                u.recompute_stats();
            }
        }
        SpellSlot::E => {
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let ad = u.stats.ad;
            let dir = (target_pos - origin).normalize_or_zero();
            let dir = if dir.length_squared() > 0.0 {
                dir
            } else {
                Vec2::from_angle(u.facing)
            };
            let dist = SPELLS[2].range;
            let speed = 20.0;
            let dur = dist / speed;
            if let Some(me) = world.units.get_mut(caster) {
                me.facing = dir.y.atan2(dir.x);
                me.path.clear();
                me.path_index = 0;
                me.forced_move = Some(ForcedMove {
                    kind: ForcedMoveKind::Dash,
                    start: origin,
                    dest: origin + dir * dist,
                    speed,
                    elapsed: 0.0,
                    duration: dur,
                    arc_height: 0.2,
                    can_cross_walls: false,
                    follow_target: None,
                    source: Some(caster),
                    on_complete: ForcedMoveArrival::WalldoECharge {
                        hit_radius: 1.45,
                        damage: 85.0 + ad * 0.65,
                    },
                });
            }
        }
        SpellSlot::R => {
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let team = u.team;
            let ad = u.stats.ad;
            let mut delta = target_pos - origin;
            if delta.length() > SPELLS[3].range {
                delta = delta.normalize() * SPELLS[3].range;
            }
            let raw_dest = origin + delta;
            let dest = world
                .map
                .snap_to_walkable(raw_dest)
                .map(|(gx, gy)| world.map.grid_to_world(gx, gy))
                .unwrap_or(origin);
            let dur = (origin.distance(dest) / 16.0).clamp(0.32, 0.62);
            let slam_radius = 3.4;

            // Spawn ground telegraph ring showing the seismic impact zone filling up
            let zid_net = world.alloc_net_id();
            world.zones.insert(AreaZone {
                net_id: zid_net,
                owner: caster,
                team,
                pos: dest,
                radius: slam_radius,
                elapsed: 0.0,
                duration: dur,
                visual: ZoneVisual::WalldoSlam,
                effect: ZoneEffect::VisualOnly,
            });

            if let Some(me) = world.units.get_mut(caster) {
                if delta.length_squared() > 1e-4 {
                    me.facing = delta.y.atan2(delta.x);
                }
                me.path.clear();
                me.path_index = 0;
                me.forced_move = Some(ForcedMove {
                    kind: ForcedMoveKind::Dash,
                    start: origin,
                    dest,
                    speed: origin.distance(dest) / dur,
                    elapsed: 0.0,
                    duration: dur,
                    arc_height: 3.4,
                    can_cross_walls: true,
                    follow_target: None,
                    source: Some(caster),
                    on_complete: ForcedMoveArrival::WalldoRSlam {
                        radius: slam_radius,
                        damage: 175.0 + ad * 0.90,
                    },
                });
            }
        }
    }
}
