use crate::buffs::{BuffKind, ShieldKind};
use crate::events::{DamageRequest, DamageType, HealRequest, SimEvent, ZoneVisual};
use crate::spells::{AreaZone, IndicatorShape, SpellSlot, SpellSpec, SpellTargetRule, ZoneEffect};
use crate::world::{UnitId, World};
use glam::Vec2;

pub const SPELLS: [SpellSpec; 4] = [
    SpellSpec {
        name: "Lluvia Estelar",
        mana_cost: 45.0,
        base_cd: 5.5,
        cast_time: 0.14,
        range: 8.5,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::CircleAoe {
            range: 9,
            radius_cm: 230,
        },
    },
    SpellSpec {
        name: "Infusión Astral",
        mana_cost: 35.0,
        base_cd: 3.2,
        cast_time: 0.08,
        range: 6.0,
        is_movement: false,
        target_rule: SpellTargetRule::AllyChampionOrSelf,
        indicator: IndicatorShape::Targeted { range: 6 },
    },
    SpellSpec {
        name: "Zona de Silencio",
        mana_cost: 65.0,
        base_cd: 14.0,
        cast_time: 0.10,
        range: 8.5,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::CircleAoe {
            range: 9,
            radius_cm: 280,
        },
    },
    SpellSpec {
        name: "Bendición Global",
        mana_cost: 100.0,
        base_cd: 48.0,
        cast_time: 0.14,
        range: 0.0,
        is_movement: false,
        target_rule: SpellTargetRule::Free,
        indicator: IndicatorShape::SelfCircle { radius_cm: 400 },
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
            // Starcall: delayed 0.42s starfall (2.3m); damages + slows enemies; hitting a champion
            // heals Sorora and grants Rejuvenation (+15% MS & empowers next W)!
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let team = u.team;
            let ap = u.stats.ap;
            let delta = target_pos - origin;
            let dist = delta.length();
            let dest = if dist > SPELLS[0].range {
                origin + (delta / dist) * SPELLS[0].range
            } else {
                target_pos
            };
            let net_id = world.alloc_net_id();
            world.zones.insert(AreaZone {
                net_id,
                owner: caster,
                team,
                pos: dest,
                radius: 2.3,
                elapsed: 0.0,
                duration: 0.42,
                visual: ZoneVisual::StarCall,
                effect: ZoneEffect::SororaStarcall {
                    owner: caster,
                    team,
                    damage: 75.0 + ap * 0.50,
                    slow: 0.30,
                    self_heal: 60.0 + ap * 0.35,
                },
            });
        }
        SpellSlot::W => {
            // Astral Heal: sacrifices 10% Max HP (5% if Rejuvenation active) to heal an allied champion!
            // If cast on self, grants a modest astral shield (prevents zero-risk infinite self-heal).
            let tid = target_unit.unwrap_or(caster);
            let Some(u) = world.units.get(caster) else { return };
            let ap = u.stats.ap;
            let my_max_hp = u.max_hp();
            let my_hp = u.hp;
            let has_rejuv = u.buffs.has(BuffKind::SororaRejuv);

            if tid == caster {
                if let Some(me) = world.units.get_mut(caster) {
                    me.shields.add(ShieldKind::All, 55.0 + ap * 0.30, 2.5);
                }
                return;
            }

            let Some(ally) = world.units.get(tid) else { return };
            if !ally.alive || ally.team != u.team || !ally.kind.is_champion() {
                return;
            }
            if u.pos.distance(ally.pos) > SPELLS[1].range + ally.radius + 0.6 {
                return;
            }
            let hp_cost = my_max_hp * if has_rejuv { 0.05 } else { 0.10 };
            if my_hp <= hp_cost + 15.0 {
                // Keep Sorora at minimum 15 HP so W never suicides her
                if let Some(me) = world.units.get_mut(caster) {
                    me.hp = (me.hp - hp_cost).max(15.0);
                }
            } else if let Some(me) = world.units.get_mut(caster) {
                me.hp -= hp_cost;
            }

            let heal_amt = 125.0 + ap * 0.65 + if has_rejuv { 45.0 + ap * 0.25 } else { 0.0 };
            world.queue_heal(HealRequest {
                source: caster,
                target: tid,
                raw_amount: heal_amt,
            });
            if has_rejuv {
                if let Some(me) = world.units.get_mut(caster) {
                    me.buffs.remove_kind(BuffKind::SororaRejuv);
                    me.recompute_stats();
                }
            }
        }
        SpellSlot::E => {
            // Equinox Snare: instant 2.8m silence zone for 1.5s; enemies still inside at 1.5s are Rooted (1.35s)!
            let Some(u) = world.units.get(caster) else { return };
            let origin = u.pos;
            let team = u.team;
            let ap = u.stats.ap;
            let delta = target_pos - origin;
            let dist = delta.length();
            let dest = if dist > SPELLS[2].range {
                origin + (delta / dist) * SPELLS[2].range
            } else {
                target_pos
            };

            // Initial impact damage + immediate Silence
            let initial_victims = world.query_enemies_in_radius(dest, 2.8, team);
            for vid in initial_victims {
                if world.units.get(vid).is_some_and(|e| e.alive && !e.kind.is_structure()) {
                    world.queue_damage(DamageRequest {
                        source: caster,
                        target: vid,
                        raw_amount: 60.0 + ap * 0.40,
                        dmg_type: DamageType::Magic,
                        is_basic_attack: false,
                        is_crit: false,
                    });
                    world.apply_cc_or_buff(vid, BuffKind::Silence, Some(caster), 0.40, 1, 1, 0.0);
                }
            }

            let net_id = world.alloc_net_id();
            world.zones.insert(AreaZone {
                net_id,
                owner: caster,
                team,
                pos: dest,
                radius: 2.8,
                elapsed: 0.0,
                duration: 1.5,
                visual: ZoneVisual::EquinoxSilence,
                effect: ZoneEffect::SororaEquinox {
                    owner: caster,
                    team,
                    root_damage: 70.0 + ap * 0.45,
                    root_duration: 1.35,
                },
            });
        }
        SpellSlot::R => {
            // Global Wish: heals EVERY living allied champion on the map (+50% stronger below 40% HP)!
            let Some(u) = world.units.get(caster) else { return };
            let my_team = u.team;
            let base_heal = 160.0 + u.stats.ap * 0.60;
            let allies: Vec<(UnitId, Vec2, bool)> = world
                .units
                .iter()
                .filter(|(_, a)| a.alive && a.team == my_team && a.kind.is_champion())
                .map(|(aid, a)| (aid, a.pos, a.hp <= a.max_hp() * 0.40))
                .collect();

            for (aid, apos, low_hp) in allies {
                let heal = if low_hp { base_heal * 1.50 } else { base_heal };
                world.queue_heal(HealRequest {
                    source: caster,
                    target: aid,
                    raw_amount: heal,
                });
                if let Some(a) = world.units.get_mut(aid) {
                    a.buffs.remove_kind(BuffKind::Slow);
                    a.buffs.remove_kind(BuffKind::Silence);
                    a.recompute_stats();
                }
                world.events.push(SimEvent::ImpactBurst {
                    pos: apos,
                    radius: 2.2,
                    visual: ZoneVisual::StarCall,
                });
            }
        }
    }
}
