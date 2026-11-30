use crate::buffs::{BuffKind, ShieldKind};
use crate::events::{DamageRequest, DamageType, ProjectileVisual, SimEvent, ZoneVisual};
use crate::projectiles::{ProjectileEffect, ProjectileHitFilter};
use crate::spells::{
    ForcedMove, ForcedMoveArrival, ForcedMoveKind, IndicatorShape, SpellSlot, SpellSpec,
    SpellTargetRule,
};
use crate::world::{UnitId, UnitKind, World};
use glam::Vec2;

/// Maximum recast dash range for Mongo Q2 (Resonating Strike style, slightly wider than Q1's 11.5m).
pub const Q2_RECAST_RANGE: f32 = 14.0;

pub const SPELLS: [SpellSpec; 4] = [
    SpellSpec {
        name: "Onda Resonante",
        mana_cost: 40.0,
        base_cd: 6.0,
        cast_time: 0.14,
        range: 11.5,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::Line { range: 12, width_cm: 110 },
    },
    SpellSpec {
        name: "Salvaguarda",
        mana_cost: 35.0,
        base_cd: 8.5,
        cast_time: 0.0,
        range: 8.5,
        is_movement: true,
        target_rule: SpellTargetRule::AllyUnitOrSelf,
        indicator: IndicatorShape::Targeted { range: 9 },
    },
    SpellSpec {
        name: "Tempestad",
        mana_cost: 35.0,
        base_cd: 7.0,
        cast_time: 0.08,
        range: 3.8,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::SelfCircle { radius_cm: 380 },
    },
    SpellSpec {
        name: "Patada del Dragón",
        mana_cost: 0.0,
        base_cd: 32.0,
        cast_time: 0.16,
        range: 3.4,
        is_movement: false,
        target_rule: SpellTargetRule::EnemyChampion,
        indicator: IndicatorShape::Targeted { range: 4 },
    },
];

/// Grants Mongo's Passive (Flujo Marcial): next 2 basic attacks gain +40% AS & restore energy.
fn trigger_passive_flurry(world: &mut World, caster: UnitId) {
    if let Some(u) = world.units.get_mut(caster) {
        u.buffs
            .apply(BuffKind::MongoFlurry, Some(caster), 4.0, 2, 2, 0.40, 0.0);
        // Always refresh back to 2 charges on spell cast
        if let Some(b) = u.buffs.buffs.iter_mut().find(|b| b.kind == BuffKind::MongoFlurry) {
            b.stacks = 2;
            b.remaining = 4.0;
        }
        u.spells.passive_stacks = 2;
    }
}

pub fn cast(
    world: &mut World,
    caster: UnitId,
    slot: SpellSlot,
    target_pos: Vec2,
    target_unit: Option<UnitId>,
) {
    trigger_passive_flurry(world, caster);

    match slot {
        SpellSlot::Q => cast_q(world, caster, target_pos),
        SpellSlot::W => cast_w(world, caster, target_pos, target_unit),
        SpellSlot::E => cast_e(world, caster),
        SpellSlot::R => cast_r(world, caster, target_pos, target_unit),
    }
}

fn cast_q(world: &mut World, caster: UnitId, target_pos: Vec2) {
    let Some(u) = world.units.get(caster) else { return };
    let origin = u.pos;
    let ad = u.stats.ad;
    let q_slot = u.spells.slots[SpellSlot::Q.index()];
    let was_recast_window = q_slot.recast_timer > 0.0;

    // Check if Q2 recast is active, marked target is still alive, and within Q2 max range!
    let recast_target = q_slot.recast_target.filter(|&tid| {
        world.units.get(tid).is_some_and(|t| {
            t.alive
                && t.buffs.find_by_source(BuffKind::MongoQMark, caster)
                && origin.distance(t.pos) <= Q2_RECAST_RANGE
        })
    });

    if let Some(tid) = recast_target {
        let dest = world.units[tid].pos;
        let dist = origin.distance(dest).max(0.1);
        let speed = 28.0;
        let dur = (dist / speed).clamp(0.08, 0.75);
        if let Some(me) = world.units.get_mut(caster) {
            me.spells.slots[SpellSlot::Q.index()].recast_timer = 0.0;
            me.spells.slots[SpellSlot::Q.index()].recast_target = None;
            me.path.clear();
            me.path_index = 0;
            me.forced_move = Some(ForcedMove {
                kind: ForcedMoveKind::Dash,
                start: origin,
                dest,
                speed,
                elapsed: 0.0,
                duration: dur,
                arc_height: 0.45,
                can_cross_walls: true,
                follow_target: Some(tid),
                source: Some(caster),
                on_complete: ForcedMoveArrival::MongoQ2Strike { target: tid },
            });
        }
        return;
    }

    // Defense-in-depth: if Q was invoked as a recast but the marked target already died,
    // clear the stale recast window and NEVER fall through into firing a free Q1!
    if was_recast_window {
        if let Some(me) = world.units.get_mut(caster) {
            me.spells.slots[SpellSlot::Q.index()].recast_timer = 0.0;
            me.spells.slots[SpellSlot::Q.index()].recast_target = None;
        }
        return;
    }

    // Q1: Sonic Wave linear skillshot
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
        ProjectileVisual::MongoWave,
        ProjectileEffect::MongoSonicWave {
            damage: 75.0 + ad * 0.65,
        },
        0,
        0,
    );
}

fn cast_w(world: &mut World, caster: UnitId, _target_pos: Vec2, target_unit: Option<UnitId>) {
    let Some(u) = world.units.get(caster) else { return };
    let origin = u.pos;
    let my_team = u.team;
    let my_radius = u.radius;
    let shield_amount = 105.0 + u.stats.ap * 0.5 + u.stats.max_hp * 0.06;

    // Must explicitly target self (hover self / Alt+W) or a living allied champion/minion in range!
    let Some(tid) = target_unit else { return };
    if tid == caster {
        if let Some(me) = world.units.get_mut(caster) {
            me.shields.add(ShieldKind::All, shield_amount, 2.5);
        }
        return;
    }

    let valid_ally = world.units.get(tid).is_some_and(|a| {
        a.alive
            && a.team == my_team
            && !a.kind.is_structure()
            && a.pos.distance(origin) <= SPELLS[1].range + my_radius + a.radius
    });
    if !valid_ally {
        return;
    }

    let dest = world.units[tid].pos;
    let dist = origin.distance(dest).max(0.1);
    let speed = 24.0;
    let dur = (dist / speed).clamp(0.08, 0.55);
    if let Some(me) = world.units.get_mut(caster) {
        me.shields.add(ShieldKind::All, shield_amount, 2.5);
        me.path.clear();
        me.path_index = 0;
        // Dashing to an ally via W releases any previous enemy auto-attack lock so Mongo doesn't turn back!
        me.attack_target = None;
        me.attack_move_dest = None;
        me.windup_remaining = 0.0;
        me.windup_target = None;
        me.forced_move = Some(ForcedMove {
            kind: ForcedMoveKind::Dash,
            start: origin,
            dest,
            speed,
            elapsed: 0.0,
            duration: dur,
            arc_height: 0.35,
            can_cross_walls: true,
            follow_target: Some(tid),
            source: Some(caster),
            on_complete: ForcedMoveArrival::MongoWShield { ally: Some(tid) },
        });
    }
}

fn cast_e(world: &mut World, caster: UnitId) {
    let Some(u) = world.units.get(caster) else { return };
    let origin = u.pos;
    let team = u.team;
    let dmg = 80.0 + u.stats.ad * 0.60;
    let radius = SPELLS[2].range;

    let victims = world.query_enemies_in_radius(origin, radius, team);
    for vid in victims {
        world.queue_damage(DamageRequest {
            source: caster,
            target: vid,
            raw_amount: dmg,
            dmg_type: DamageType::Magic,
            is_basic_attack: false,
            is_crit: false,
        });
        world.apply_cc_or_buff(vid, BuffKind::Slow, Some(caster), 2.5, 1, 1, 0.35);
    }

    world.events.push(SimEvent::ImpactBurst {
        pos: origin,
        radius,
        visual: ZoneVisual::MongoTempest,
    });
}

fn cast_r(world: &mut World, caster: UnitId, _target_pos: Vec2, target_unit: Option<UnitId>) {
    let Some(u) = world.units.get(caster) else { return };
    let origin = u.pos;
    let team = u.team;
    let ad = u.stats.ad;
    let max_range = SPELLS[3].range + u.radius;

    // Strictly target enemy champions (or Practice Dummy in Sandbox) — NEVER minions or structures!
    let victim = target_unit.filter(|&id| {
        world.units.get(id).is_some_and(|e| {
            e.alive
                && e.team != team
                && (e.kind.is_champion() || e.kind == UnitKind::Dummy)
                && e.pos.distance(origin) <= max_range + e.radius + 0.5
        })
    });

    let Some(vid) = victim else {
        // Refund cooldown if enemy blinked out of range during 0.16s cast windup
        if let Some(me) = world.units.get_mut(caster) {
            me.spells.slots[SpellSlot::R.index()].cooldown = 0.0;
        }
        return;
    };

    let vpos = world.units[vid].pos;
    let dir = (vpos - origin).normalize_or_zero();
    let dir = if dir.length_squared() > 0.0 {
        dir
    } else {
        Vec2::from_angle(u.facing)
    };
    let kick_dist = 8.5;
    let speed = 22.0;
    let dur = kick_dist / speed;

    world.queue_damage(DamageRequest {
        source: caster,
        target: vid,
        raw_amount: 165.0 + ad * 1.10,
        dmg_type: DamageType::Physical,
        is_basic_attack: false,
        is_crit: false,
    });

    world.apply_cc_or_buff(vid, BuffKind::Airborne, Some(caster), dur, 1, 1, 0.0);

    if let Some(v) = world.units.get_mut(vid) {
        v.path.clear();
        v.path_index = 0;
        v.cast_state = None;
        v.forced_move = Some(ForcedMove {
            kind: ForcedMoveKind::Knockback,
            start: vpos,
            dest: vpos + dir * kick_dist,
            speed,
            elapsed: 0.0,
            duration: dur,
            arc_height: 1.05,
            can_cross_walls: false,
            follow_target: None,
            source: Some(caster),
            on_complete: ForcedMoveArrival::MongoRKickTarget {
                kicker: caster,
                wall_stun: 1.1,
                splash_damage: 120.0 + ad * 0.80,
            },
        });
    }
}
