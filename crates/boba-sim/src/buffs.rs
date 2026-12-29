use crate::stats::StatModifiers;
use crate::world::UnitId;
use serde::{Deserialize, Serialize};

/// Bitmask of LoL crowd-control & combat status flags (compact u16 for network sync).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusFlags(pub u16);

impl StatusFlags {
    pub const NONE: u16 = 0;
    pub const STUNNED: u16 = 1 << 0;
    pub const ROOTED: u16 = 1 << 1;
    pub const SILENCED: u16 = 1 << 2;
    pub const SLOWED: u16 = 1 << 3;
    pub const AIRBORNE: u16 = 1 << 4;
    pub const GRIEVOUS_WOUNDS: u16 = 1 << 5;
    pub const UNSTOPPABLE: u16 = 1 << 6;
    pub const STEALTHED: u16 = 1 << 7;
    pub const UNTARGETABLE: u16 = 1 << 8;
    pub const INVULNERABLE: u16 = 1 << 9;
    /// Ignores unit-unit collision / minion-block (Fizz/Kassadin passive, Ghost spell, Phantom Dancer).
    pub const GHOSTED: u16 = 1 << 10;
    /// Forced to walk toward and basic-attack the taunt source (unable to cast spells).
    pub const TAUNTED: u16 = 1 << 11;

    #[inline]
    pub fn contains(self, bit: u16) -> bool {
        (self.0 & bit) != 0
    }

    #[inline]
    pub fn insert(&mut self, bit: u16) {
        self.0 |= bit;
    }

    #[inline]
    pub fn can_move(self) -> bool {
        !self.contains(Self::STUNNED | Self::ROOTED | Self::AIRBORNE)
    }

    #[inline]
    pub fn can_basic_attack(self) -> bool {
        !self.contains(Self::STUNNED | Self::AIRBORNE)
    }

    #[inline]
    pub fn can_cast_spell(self, is_movement_spell: bool) -> bool {
        if self.contains(Self::STUNNED | Self::AIRBORNE | Self::SILENCED | Self::TAUNTED) {
            return false;
        }
        if is_movement_spell && self.contains(Self::ROOTED) {
            return false;
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShieldKind {
    All,
    Physical,
    Magic,
}

#[derive(Debug, Clone, Copy)]
pub struct Shield {
    pub kind: ShieldKind,
    pub amount: f32,
    pub remaining: f32,
}

/// Ordered pool of temporary shields; consumes earliest-expiring compatible shield first (LoL rule).
#[derive(Debug, Clone, Default)]
pub struct ShieldPool {
    pub shields: Vec<Shield>,
}

impl ShieldPool {
    pub fn add(&mut self, kind: ShieldKind, amount: f32, duration: f32) {
        if amount <= 0.0 || duration <= 0.0 {
            return;
        }
        self.shields.push(Shield {
            kind,
            amount,
            remaining: duration,
        });
        // Keep earliest-expiring shields first
        self.shields
            .sort_by(|a, b| a.remaining.total_cmp(&b.remaining));
    }

    pub fn tick(&mut self, dt: f32) {
        for s in &mut self.shields {
            s.remaining -= dt;
        }
        self.shields.retain(|s| s.remaining > 0.0 && s.amount > 0.01);
    }

    pub fn total(&self) -> f32 {
        self.shields.iter().map(|s| s.amount).sum()
    }

    pub fn clear(&mut self) {
        self.shields.clear();
    }

    /// Absorbs compatible damage and returns `(absorbed, remaining_damage)`.
    pub fn absorb(&mut self, dmg_is_physical: bool, dmg_is_magic: bool, mut dmg: f32) -> (f32, f32) {
        if dmg <= 0.0 || self.shields.is_empty() {
            return (0.0, dmg);
        }
        let mut absorbed = 0.0;
        for s in &mut self.shields {
            if dmg <= 0.0 {
                break;
            }
            let matches = match s.kind {
                ShieldKind::All => true,
                ShieldKind::Physical => dmg_is_physical,
                ShieldKind::Magic => dmg_is_magic,
            };
            if !matches || s.amount <= 0.0 {
                continue;
            }
            let take = s.amount.min(dmg);
            s.amount -= take;
            dmg -= take;
            absorbed += take;
        }
        self.shields.retain(|s| s.amount > 0.01 && s.remaining > 0.0);
        (absorbed, dmg)
    }
}

/// Typed buff & debuff identifiers shared across champions, passives and future items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuffKind {
    // Generic CC & Vision
    Stun,
    Root,
    Silence,
    Slow,
    Airborne,
    Taunt,
    GrievousWounds,
    Revealed, // Temporarily reveals a champion who attacked from inside a bush
    Ghosted,  // Ignores unit-unit bodyblock / minion block (Ghost, Phantom Dancer, passives)

    // Mongo
    MongoFlurry,        // Passive: +40% AS for next 2 attacks
    MongoQMark,         // Marked by Mongo Q1 (enables Q2 dash)

    // Walldo
    WalldoEmpowerQ,     // Next basic attack deals bonus dmg + stuns
    WalldoIronWall,     // W: +Armor/+MR, +55% bodyblock radius, reflects magic damage when hit

    // Catch-o
    CatchoPistonE,      // E: Next basic attack deals bonus dmg + Airborne knockup
    CatchoScrapCd,      // Passive internal cooldown (6s) for Scrap Plating shield

    // Kitena
    KitenaFrost,         // Passive/W/R: slows & amplifies Kitena basic attacks by +15%
    KitenaFocusStacks,   // Passive stacks (0..4) built from basic attacks
    KitenaFocusActive,   // Q active: +45% AS + bonus physical on-hit damage

    // Berso
    BersoCylinder,       // Passive stacks (0..5); 6th shot is a guaranteed Crit + bonus physical damage
    BersoGrit,           // E: Stacking +18 Armor / +12 MR per stack (up to 3)

    // Pyra
    PyraBurn,            // Passive: Living Ember (stacks 1..3; at 3 stacks detonates AoE burst!)

    // Jester
    JesterStealth,       // Q/R: Short stealth + bonus move speed (breaks on attack/spell)
    JesterAmbush,        // Q/R: Next basic attack deals bonus physical ambush damage

    // Sorora
    SororaRejuv,         // Q hit on champion: +15% MS & empowers next W Astral Heal
    SororaSprint,        // Passive: +25% MS when an allied champion is below 45% HP

    // Pat'hovic
    AttackSpeedSlow,     // E (Iron Tremor): reduces enemy Attack Speed (-35% AS for 3.0s)
    PathovicArmor,       // E: +25 temporary Armor
    PathovicUnbreakable, // R: 55% damage reduction + +15 AD + +10% MS (Alistar-style)
}

#[derive(Debug, Clone, Copy)]
pub struct Buff {
    pub kind: BuffKind,
    pub source: Option<UnitId>,
    pub remaining: f32,
    pub duration: f32,
    pub stacks: u8,
    pub max_stacks: u8,
    /// Generic scalar (e.g. slow strength 0.35, bonus armor 35.0, reflect dmg 24.0).
    pub value: f32,
}

#[derive(Debug, Clone, Default)]
pub struct BuffContainer {
    pub buffs: Vec<Buff>,
}

impl BuffContainer {
    pub fn apply(
        &mut self,
        kind: BuffKind,
        source: Option<UnitId>,
        duration: f32,
        stacks_to_add: u8,
        max_stacks: u8,
        value: f32,
        tenacity: f32,
    ) {
        if duration <= 0.0 {
            return;
        }
        // Tenacity reduces Stun/Root/Silence/Slow/Taunt, NEVER Airborne (LoL rule)
        let eff_dur = match kind {
            BuffKind::Stun | BuffKind::Root | BuffKind::Silence | BuffKind::Slow | BuffKind::Taunt => {
                (duration * (1.0 - tenacity)).max(0.15)
            }
            _ => duration,
        };

        // Refresh or stack existing buff of same kind (and same source for marks)
        let match_same_source = matches!(kind, BuffKind::MongoQMark | BuffKind::KitenaFrost);
        if let Some(existing) = self.buffs.iter_mut().find(|b| {
            b.kind == kind && (!match_same_source || b.source == source)
        }) {
            existing.remaining = existing.remaining.max(eff_dur);
            existing.duration = existing.duration.max(eff_dur);
            existing.stacks = existing.stacks.saturating_add(stacks_to_add).min(max_stacks.max(1));
            existing.value = existing.value.max(value);
            return;
        }

        self.buffs.push(Buff {
            kind,
            source,
            remaining: eff_dur,
            duration: eff_dur,
            stacks: stacks_to_add.max(1).min(max_stacks.max(1)),
            max_stacks: max_stacks.max(1),
            value,
        });
    }

    pub fn tick(&mut self, dt: f32) {
        for b in &mut self.buffs {
            b.remaining -= dt;
        }
        self.buffs.retain(|b| b.remaining > 0.0);
    }

    pub fn remove_kind(&mut self, kind: BuffKind) -> bool {
        let before = self.buffs.len();
        self.buffs.retain(|b| b.kind != kind);
        self.buffs.len() != before
    }

    pub fn consume_stack(&mut self, kind: BuffKind) -> bool {
        if let Some(idx) = self.buffs.iter().position(|b| b.kind == kind) {
            if self.buffs[idx].stacks <= 1 {
                self.buffs.remove(idx);
            } else {
                self.buffs[idx].stacks -= 1;
            }
            return true;
        }
        false
    }

    pub fn has(&self, kind: BuffKind) -> bool {
        self.buffs.iter().any(|b| b.kind == kind)
    }

    pub fn stacks(&self, kind: BuffKind) -> u8 {
        self.buffs
            .iter()
            .find(|b| b.kind == kind)
            .map_or(0, |b| b.stacks)
    }

    pub fn value(&self, kind: BuffKind) -> f32 {
        self.buffs
            .iter()
            .find(|b| b.kind == kind)
            .map_or(0.0, |b| b.value)
    }

    pub fn find_by_source(&self, kind: BuffKind, source: UnitId) -> bool {
        self.buffs
            .iter()
            .any(|b| b.kind == kind && b.source == Some(source))
    }

    pub fn taunt_source(&self) -> Option<UnitId> {
        self.buffs
            .iter()
            .find(|b| b.kind == BuffKind::Taunt)
            .and_then(|b| b.source)
    }

    pub fn clear(&mut self) {
        self.buffs.clear();
    }

    /// Aggregates active buffs into `StatusFlags` and `StatModifiers`.
    pub fn evaluate(&self) -> (StatusFlags, StatModifiers, Option<(u16, f32, f32)>) {
        let mut flags = StatusFlags::default();
        let mut mods = StatModifiers::default();
        // Track highest-priority hard CC for UI bar: (flag, remaining, duration)
        let mut primary_cc: Option<(u16, f32, f32)> = None;

        let mut push_cc = |flag: u16, rem: f32, dur: f32| {
            let prio = |f: u16| match f {
                StatusFlags::AIRBORNE => 4,
                StatusFlags::STUNNED | StatusFlags::TAUNTED => 3,
                StatusFlags::ROOTED => 2,
                StatusFlags::SILENCED => 1,
                _ => 0,
            };
            let replace = match primary_cc {
                None => true,
                Some((pf, prem, _)) => prio(flag) > prio(pf) || (prio(flag) == prio(pf) && rem > prem),
            };
            if replace {
                primary_cc = Some((flag, rem, dur.max(0.05)));
            }
        };

        for b in &self.buffs {
            match b.kind {
                BuffKind::Stun => {
                    flags.insert(StatusFlags::STUNNED);
                    push_cc(StatusFlags::STUNNED, b.remaining, b.duration);
                }
                BuffKind::Root => {
                    flags.insert(StatusFlags::ROOTED);
                    push_cc(StatusFlags::ROOTED, b.remaining, b.duration);
                }
                BuffKind::Silence => {
                    flags.insert(StatusFlags::SILENCED);
                    push_cc(StatusFlags::SILENCED, b.remaining, b.duration);
                }
                BuffKind::Airborne => {
                    flags.insert(StatusFlags::AIRBORNE);
                    push_cc(StatusFlags::AIRBORNE, b.remaining, b.duration);
                }
                BuffKind::Taunt => {
                    flags.insert(StatusFlags::TAUNTED);
                    push_cc(StatusFlags::TAUNTED, b.remaining, b.duration);
                }
                BuffKind::Slow => {
                    flags.insert(StatusFlags::SLOWED);
                    mods.strongest_slow = mods.strongest_slow.max(b.value);
                }
                BuffKind::GrievousWounds => {
                    flags.insert(StatusFlags::GRIEVOUS_WOUNDS);
                }
                BuffKind::Revealed => {}
                BuffKind::Ghosted => {
                    flags.insert(StatusFlags::GHOSTED);
                }
                BuffKind::MongoFlurry => {
                    mods.bonus_as_pct += b.value;
                }
                BuffKind::MongoQMark => {}
                BuffKind::WalldoEmpowerQ => {
                    mods.flat_attack_range += 0.45;
                }
                BuffKind::WalldoIronWall => {
                    mods.flat_armor += b.value;
                    mods.flat_mr += b.value;
                }
                BuffKind::CatchoPistonE => {
                    mods.flat_attack_range += 0.35;
                }
                BuffKind::CatchoScrapCd => {}
                BuffKind::KitenaFrost => {
                    flags.insert(StatusFlags::SLOWED);
                    mods.strongest_slow = mods.strongest_slow.max(b.value);
                }
                BuffKind::KitenaFocusStacks => {}
                BuffKind::KitenaFocusActive => {
                    mods.bonus_as_pct += b.value;
                }
                BuffKind::BersoCylinder => {}
                BuffKind::BersoGrit => {
                    let s = b.stacks.max(1) as f32;
                    mods.flat_armor += b.value * s;
                    mods.flat_mr += (b.value * 0.67) * s;
                }
                BuffKind::PyraBurn => {}
                BuffKind::JesterStealth => {
                    flags.insert(StatusFlags::STEALTHED);
                    mods.pct_move_speed += b.value;
                }
                BuffKind::JesterAmbush => {}
                BuffKind::SororaRejuv => {
                    mods.pct_move_speed += b.value;
                }
                BuffKind::SororaSprint => {
                    mods.pct_move_speed += b.value;
                }
                BuffKind::AttackSpeedSlow => {
                    mods.bonus_as_pct -= b.value;
                }
                BuffKind::PathovicArmor => {
                    mods.flat_armor += b.value;
                }
                BuffKind::PathovicUnbreakable => {
                    mods.flat_ad += 15.0;
                    mods.pct_move_speed += 0.10;
                }
            }
        }

        (flags, mods, primary_cc)
    }
}
