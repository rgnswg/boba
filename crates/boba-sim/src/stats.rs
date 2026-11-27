use serde::{Deserialize, Serialize};

/// Base character statistics (LoL-inspired tuning scaled to our meter-based arena).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct BaseStats {
    pub max_hp: f32,
    pub hp_regen: f32,
    pub max_mana: f32,
    pub mana_regen: f32,
    pub ad: f32,
    pub ap: f32,
    pub armor: f32,
    pub mr: f32,
    pub attack_speed: f32,
    /// Fraction of attack period spent in windup before projectile/hit fires (e.g. 0.22).
    pub attack_windup: f32,
    pub attack_range: f32,
    pub move_speed: f32,
    pub crit_chance: f32,
}

/// Additive & multiplicative stat deltas accumulated from buffs, passives & future items.
#[derive(Debug, Clone, Copy, Default)]
pub struct StatModifiers {
    pub flat_hp: f32,
    pub flat_mana: f32,
    pub flat_ad: f32,
    pub flat_ap: f32,
    pub flat_armor: f32,
    pub flat_mr: f32,
    pub bonus_as_pct: f32,      // e.g. +0.45 = +45% attack speed
    pub flat_attack_range: f32,
    pub ability_haste: f32,     // LoL formula: cd * 100 / (100 + haste)
    pub flat_move_speed: f32,
    pub pct_move_speed: f32,    // additive % MS boosts
    pub strongest_slow: f32,    // [0.0..0.95], only strongest active slow applies
    pub tenacity: f32,          // [0.0..0.70], reduces non-airborne CC durations
    pub crit_chance: f32,
    pub life_steal: f32,
    pub omnivamp: f32,
}

/// Effective computed stats for a unit during a simulation tick.
#[derive(Debug, Clone, Copy)]
pub struct StatBlock {
    pub max_hp: f32,
    pub hp_regen: f32,
    pub max_mana: f32,
    pub mana_regen: f32,
    pub ad: f32,
    pub ap: f32,
    pub armor: f32,
    pub mr: f32,
    pub attack_speed: f32,
    pub attack_windup: f32,
    pub attack_range: f32,
    pub ability_haste: f32,
    pub move_speed: f32,
    pub tenacity: f32,
    pub crit_chance: f32,
    pub life_steal: f32,
    pub omnivamp: f32,
}

impl StatBlock {
    pub fn compute(base: &BaseStats, mods: &StatModifiers) -> Self {
        let max_hp = (base.max_hp + mods.flat_hp).max(1.0);
        let max_mana = (base.max_mana + mods.flat_mana).max(0.0);
        let attack_speed = (base.attack_speed * (1.0 + mods.bonus_as_pct).max(0.25)).clamp(0.25, 2.50);
        let raw_ms = (base.move_speed + mods.flat_move_speed)
            * (1.0 + mods.pct_move_speed).max(0.1)
            * (1.0 - mods.strongest_slow.clamp(0.0, 0.90));
        let move_speed = raw_ms.clamp(1.2, 18.0);

        Self {
            max_hp,
            hp_regen: base.hp_regen,
            max_mana,
            mana_regen: base.mana_regen,
            ad: (base.ad + mods.flat_ad).max(0.0),
            ap: (base.ap + mods.flat_ap).max(0.0),
            armor: base.armor + mods.flat_armor,
            mr: base.mr + mods.flat_mr,
            attack_speed,
            attack_windup: base.attack_windup.clamp(0.08, 0.60),
            attack_range: (base.attack_range + mods.flat_attack_range).max(1.0),
            ability_haste: mods.ability_haste.max(0.0),
            move_speed,
            tenacity: mods.tenacity.clamp(0.0, 0.70),
            crit_chance: (base.crit_chance + mods.crit_chance).clamp(0.0, 1.0),
            life_steal: mods.life_steal.clamp(0.0, 0.80),
            omnivamp: mods.omnivamp.clamp(0.0, 0.80),
        }
    }

    #[inline]
    pub fn attack_period(&self) -> f32 {
        1.0 / self.attack_speed.max(0.25)
    }

    #[inline]
    pub fn windup_duration(&self) -> f32 {
        self.attack_period() * self.attack_windup
    }

    /// Official LoL Ability Haste cooldown scaling: `base_cd * 100 / (100 + haste)`.
    #[inline]
    pub fn effective_cooldown(&self, base_cd: f32) -> f32 {
        base_cd * (100.0 / (100.0 + self.ability_haste.max(0.0)))
    }
}

/// Official LoL armor/MR mitigation multiplier.
#[inline]
pub fn resistance_multiplier(resist: f32) -> f32 {
    if resist >= 0.0 {
        100.0 / (100.0 + resist)
    } else {
        2.0 - 100.0 / (100.0 - resist)
    }
}
