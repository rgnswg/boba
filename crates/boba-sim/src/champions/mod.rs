pub mod berso;
pub mod catcho;
pub mod jester;
pub mod kitena;
pub mod mongo;
pub mod pyra;
pub mod rick;
pub mod sorora;
pub mod walldo;

use crate::events::ProjectileVisual;
use crate::spells::{IndicatorShape, SpellSlot, SpellSpec, SpellTargetRule};
use crate::stats::BaseStats;
use crate::world::{UnitId, World};
use glam::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum ChampionId {
    Mongo = 0,
    Walldo = 1,
    Catcho = 2,
    Kitena = 3,
    Berso = 4,
    Pyra = 5,
    Rick = 6,
    Jester = 7,
    Sorora = 8,
    Pathovic = 9,
}

impl ChampionId {
    pub const ALL: [ChampionId; 10] = [
        ChampionId::Mongo,
        ChampionId::Walldo,
        ChampionId::Catcho,
        ChampionId::Kitena,
        ChampionId::Berso,
        ChampionId::Pyra,
        ChampionId::Rick,
        ChampionId::Jester,
        ChampionId::Sorora,
        ChampionId::Pathovic,
    ];

    pub fn from_index(idx: usize) -> Option<Self> {
        Self::ALL.get(idx).copied()
    }

    pub fn meta(self) -> &'static ChampionMeta {
        &CHAMPION_ROSTER[self as usize]
    }

    pub fn spell_specs(self) -> &'static [SpellSpec; 4] {
        match self {
            ChampionId::Mongo => &mongo::SPELLS,
            ChampionId::Walldo => &walldo::SPELLS,
            ChampionId::Catcho => &catcho::SPELLS,
            ChampionId::Kitena => &kitena::SPELLS,
            ChampionId::Berso => &berso::SPELLS,
            ChampionId::Pyra => &pyra::SPELLS,
            ChampionId::Rick => &rick::SPELLS,
            ChampionId::Jester => &jester::SPELLS,
            ChampionId::Sorora => &sorora::SPELLS,
            _ => &PLACEHOLDER_SPELLS,
        }
    }

    pub fn passive_name(self) -> &'static str {
        match self {
            ChampionId::Mongo => "Flujo Marcial",
            ChampionId::Walldo => "Baluarte de Runita",
            ChampionId::Catcho => "Chatarra Remachada",
            ChampionId::Kitena => "Tiro Escarchado",
            ChampionId::Berso => "Tambor de Seis",
            ChampionId::Pyra => "Brasa Viva",
            ChampionId::Rick => "Sabiduría Sin Límites",
            ChampionId::Jester => "Puñalada Trapera",
            ChampionId::Sorora => "Instinto Felino",
            _ => "Pasiva (Etapa 5)",
        }
    }

    pub fn has_full_kit(self) -> bool {
        matches!(
            self,
            ChampionId::Mongo
                | ChampionId::Walldo
                | ChampionId::Catcho
                | ChampionId::Kitena
                | ChampionId::Berso
                | ChampionId::Pyra
                | ChampionId::Rick
                | ChampionId::Jester
                | ChampionId::Sorora
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChampionRole {
    Fighter,
    Tank,
    Catcher,
    Marksman,
    BurstMage,
    ControlMage,
    Assassin,
    Support,
    Juggernaut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeaponStyle {
    MonkStaff,
    WarhammerShield,
    CleaverHook,
    FrostBow,
    TwinPistols,
    FlameOrb,
    StormStaff,
    TwinDaggers,
    SunScepter,
    CryptMace,
}

#[derive(Debug, Clone, Copy)]
pub struct ChampionMeta {
    pub id: ChampionId,
    pub name: &'static str,
    pub title: &'static str,
    pub role: ChampionRole,
    pub weapon: WeaponStyle,
    pub base_stats: BaseStats,
    /// `None` for melee attacks; `Some((speed, visual))` for ranged basic attacks.
    pub attack_projectile: Option<(f32, ProjectileVisual)>,
    pub radius: f32,
    /// When true, this champion permanently ignores unit-unit collision / minion block (like Fizz/Kassadin).
    pub ghosted_passive: bool,
    pub height_scale: f32,
    pub body_width: f32,
    pub primary_rgb: [u8; 3],
    pub accent_rgb: [u8; 3],
}

impl ChampionMeta {
    #[inline]
    pub fn base_hp(&self) -> f32 {
        self.base_stats.max_hp
    }
    #[inline]
    pub fn base_mana(&self) -> f32 {
        self.base_stats.max_mana
    }
    #[inline]
    pub fn base_move_speed(&self) -> f32 {
        self.base_stats.move_speed
    }
    #[inline]
    pub fn base_attack_range(&self) -> f32 {
        self.base_stats.attack_range
    }
}

pub const PLACEHOLDER_SPELLS: [SpellSpec; 4] = [
    SpellSpec { name: "Q (Etapa 5)", mana_cost: 40.0, base_cd: 6.0, cast_time: 0.12, range: 9.0, is_movement: false, target_rule: SpellTargetRule::Free, indicator: IndicatorShape::Line { range: 9, width_cm: 60 } },
    SpellSpec { name: "W (Etapa 5)", mana_cost: 50.0, base_cd: 10.0, cast_time: 0.0, range: 6.0, is_movement: false, target_rule: SpellTargetRule::Free, indicator: IndicatorShape::SelfCircle { radius_cm: 320 } },
    SpellSpec { name: "E (Etapa 5)", mana_cost: 50.0, base_cd: 12.0, cast_time: 0.12, range: 8.0, is_movement: false, target_rule: SpellTargetRule::Free, indicator: IndicatorShape::Line { range: 8, width_cm: 70 } },
    SpellSpec { name: "R (Etapa 5)", mana_cost: 100.0, base_cd: 45.0, cast_time: 0.2, range: 10.0, is_movement: false, target_rule: SpellTargetRule::Free, indicator: IndicatorShape::CircleAoe { range: 10, radius_cm: 300 } },
];

/// Executes a completed spell cast on the authoritative world.
pub fn execute_spell(
    world: &mut World,
    caster: UnitId,
    champ: ChampionId,
    slot: SpellSlot,
    target_pos: Vec2,
    target_unit: Option<UnitId>,
) {
    match champ {
        ChampionId::Mongo => mongo::cast(world, caster, slot, target_pos, target_unit),
        ChampionId::Walldo => walldo::cast(world, caster, slot, target_pos, target_unit),
        ChampionId::Catcho => catcho::cast(world, caster, slot, target_pos, target_unit),
        ChampionId::Kitena => kitena::cast(world, caster, slot, target_pos, target_unit),
        ChampionId::Berso => berso::cast(world, caster, slot, target_pos, target_unit),
        ChampionId::Pyra => pyra::cast(world, caster, slot, target_pos, target_unit),
        ChampionId::Rick => rick::cast(world, caster, slot, target_pos, target_unit),
        ChampionId::Jester => jester::cast(world, caster, slot, target_pos, target_unit),
        ChampionId::Sorora => sorora::cast(world, caster, slot, target_pos, target_unit),
        _ => {
            // Simple energy bolt fallback for Stage 5 champions so every key feels responsive
            if slot == SpellSlot::Q {
                let Some(u) = world.units.get(caster) else { return };
                let dir = (target_pos - u.pos).normalize_or_zero();
                let dir = if dir.length_squared() > 0.0 { dir } else { Vec2::from_angle(u.facing) };
                world.spawn_linear_projectile(
                    caster,
                    u.pos + dir * 0.5,
                    dir,
                    22.0,
                    9.5,
                    0.5,
                    crate::projectiles::ProjectileHitFilter::Enemies,
                    ProjectileVisual::StormOrb,
                    crate::projectiles::ProjectileEffect::GenericSpell {
                        damage: 70.0 + u.stats.ad * 0.5,
                        dmg_type: crate::events::DamageType::Magic,
                    },
                    0,
                    0,
                );
            }
        }
    }
}

pub const CHAMPION_ROSTER: [ChampionMeta; 10] = [
    ChampionMeta {
        id: ChampionId::Mongo,
        name: "Mongo",
        title: "Monje del Puente",
        role: ChampionRole::Fighter,
        weapon: WeaponStyle::MonkStaff,
        base_stats: BaseStats {
            max_hp: 650.0,
            hp_regen: 1.8,
            max_mana: 200.0,
            mana_regen: 12.0, // Fast martial energy regen
            ad: 68.0,
            ap: 0.0,
            armor: 36.0,
            mr: 32.0,
            attack_speed: 0.85,
            attack_windup: 0.22,
            attack_range: 1.15,
            move_speed: 6.4,
            crit_chance: 0.0,
        },
        attack_projectile: None,
        radius: 0.65,
        ghosted_passive: false,
        height_scale: 1.0,
        body_width: 1.0,
        primary_rgb: [195, 58, 48],
        accent_rgb: [238, 185, 62],
    },
    ChampionMeta {
        id: ChampionId::Walldo,
        name: "Walldo",
        title: "Bastión Acorazado",
        role: ChampionRole::Tank,
        weapon: WeaponStyle::WarhammerShield,
        base_stats: BaseStats {
            max_hp: 780.0,
            hp_regen: 2.2,
            max_mana: 340.0,
            mana_regen: 3.5,
            ad: 64.0,
            ap: 0.0,
            armor: 46.0,
            mr: 38.0,
            attack_speed: 0.72,
            attack_windup: 0.25,
            attack_range: 1.10,
            move_speed: 6.0,
            crit_chance: 0.0,
        },
        attack_projectile: None,
        radius: 0.74,
        ghosted_passive: false,
        height_scale: 1.08,
        body_width: 1.08,
        primary_rgb: [82, 118, 168],
        accent_rgb: [224, 194, 94],
    },
    ChampionMeta {
        id: ChampionId::Catcho,
        name: "Catch-o",
        title: "El Ganchero",
        role: ChampionRole::Catcher,
        weapon: WeaponStyle::CleaverHook,
        base_stats: BaseStats {
            max_hp: 740.0,
            hp_regen: 2.0,
            max_mana: 320.0,
            mana_regen: 3.2,
            ad: 66.0,
            ap: 0.0,
            armor: 42.0,
            mr: 34.0,
            attack_speed: 0.70,
            attack_windup: 0.26,
            attack_range: 1.25,
            move_speed: 5.9,
            crit_chance: 0.0,
        },
        attack_projectile: None,
        radius: 0.76,
        ghosted_passive: false,
        height_scale: 1.12,
        body_width: 1.14,
        primary_rgb: [88, 112, 74],
        accent_rgb: [188, 92, 54],
    },
    ChampionMeta {
        id: ChampionId::Kitena,
        name: "Kitena",
        title: "Guardabosques Glacial",
        role: ChampionRole::Marksman,
        weapon: WeaponStyle::FrostBow,
        base_stats: BaseStats {
            max_hp: 560.0,
            hp_regen: 1.3,
            max_mana: 320.0,
            mana_regen: 3.8,
            ad: 62.0,
            ap: 0.0,
            armor: 26.0,
            mr: 30.0,
            attack_speed: 0.92,
            attack_windup: 0.20,
            attack_range: 8.6,
            move_speed: 6.1,
            crit_chance: 0.15,
        },
        attack_projectile: Some((26.0, ProjectileVisual::FrostArrow)),
        radius: 0.58,
        ghosted_passive: false,
        height_scale: 0.98,
        body_width: 0.90,
        primary_rgb: [64, 152, 212],
        accent_rgb: [215, 240, 255],
    },
    ChampionMeta {
        id: ChampionId::Berso,
        name: "Berso",
        title: "El Pistolero",
        role: ChampionRole::Marksman,
        weapon: WeaponStyle::TwinPistols,
        base_stats: BaseStats {
            max_hp: 600.0,
            hp_regen: 1.5,
            max_mana: 340.0,
            mana_regen: 3.6,
            ad: 68.0,
            ap: 0.0,
            armor: 32.0,
            mr: 30.0,
            attack_speed: 0.86,
            attack_windup: 0.19,
            attack_range: 5.6,
            move_speed: 6.2,
            crit_chance: 0.10,
        },
        attack_projectile: Some((30.0, ProjectileVisual::Bullet)),
        radius: 0.60,
        ghosted_passive: false,
        height_scale: 1.02,
        body_width: 0.94,
        primary_rgb: [176, 110, 56],
        accent_rgb: [242, 198, 72],
    },
    ChampionMeta {
        id: ChampionId::Pyra,
        name: "Pyra",
        title: "Demonia de la Brasa",
        role: ChampionRole::BurstMage,
        weapon: WeaponStyle::FlameOrb,
        base_stats: BaseStats {
            max_hp: 545.0,
            hp_regen: 1.2,
            max_mana: 440.0,
            mana_regen: 4.8,
            ad: 52.0,
            ap: 40.0,
            armor: 22.0,
            mr: 30.0,
            attack_speed: 0.72,
            attack_windup: 0.24,
            attack_range: 8.2,
            move_speed: 6.1,
            crit_chance: 0.0,
        },
        attack_projectile: Some((22.0, ProjectileVisual::FireBolt)),
        radius: 0.54,
        ghosted_passive: false,
        height_scale: 0.78,
        body_width: 0.84,
        primary_rgb: [154, 42, 48],
        accent_rgb: [242, 112, 38],
    },
    ChampionMeta {
        id: ChampionId::Rick,
        name: "Rick",
        title: "Mago Arcano",
        role: ChampionRole::ControlMage,
        weapon: WeaponStyle::StormStaff,
        base_stats: BaseStats {
            max_hp: 470.0,
            hp_regen: 1.1,
            max_mana: 460.0,
            mana_regen: 5.0,
            ad: 40.0,
            ap: 42.0,
            armor: 18.0,
            mr: 26.0,
            attack_speed: 0.72,
            attack_windup: 0.24,
            attack_range: 6.4,
            move_speed: 6.0,
            crit_chance: 0.0,
        },
        attack_projectile: Some((22.0, ProjectileVisual::WhiteBolt)),
        radius: 0.58,
        ghosted_passive: false,
        height_scale: 1.02,
        body_width: 0.94,
        primary_rgb: [92, 82, 198],
        accent_rgb: [122, 224, 255],
    },
    ChampionMeta {
        id: ChampionId::Jester,
        name: "Jester",
        title: "Sombra Carmesí",
        role: ChampionRole::Assassin,
        weapon: WeaponStyle::TwinDaggers,
        base_stats: BaseStats {
            max_hp: 590.0,
            hp_regen: 1.5,
            max_mana: 200.0,
            mana_regen: 10.0,
            ad: 66.0,
            ap: 0.0,
            armor: 28.0,
            mr: 32.0,
            attack_speed: 0.90,
            attack_windup: 0.18,
            attack_range: 1.00,
            move_speed: 6.6,
            crit_chance: 0.10,
        },
        attack_projectile: None,
        radius: 0.56,
        ghosted_passive: true,
        height_scale: 0.97,
        body_width: 0.88,
        primary_rgb: [112, 34, 72],
        accent_rgb: [232, 64, 118],
    },
    ChampionMeta {
        id: ChampionId::Sorora,
        name: "Sorora",
        title: "Clériga Solar",
        role: ChampionRole::Support,
        weapon: WeaponStyle::SunScepter,
        base_stats: BaseStats {
            max_hp: 565.0,
            hp_regen: 1.5,
            max_mana: 450.0,
            mana_regen: 5.2,
            ad: 50.0,
            ap: 35.0,
            armor: 26.0,
            mr: 32.0,
            attack_speed: 0.72,
            attack_windup: 0.24,
            attack_range: 8.0,
            move_speed: 6.1,
            crit_chance: 0.0,
        },
        attack_projectile: Some((22.0, ProjectileVisual::SunBolt)),
        radius: 0.58,
        ghosted_passive: false,
        height_scale: 1.00,
        body_width: 0.90,
        primary_rgb: [226, 184, 76],
        accent_rgb: [255, 246, 198],
    },
    ChampionMeta {
        id: ChampionId::Pathovic,
        name: "Pat'hovic",
        title: "Señor de la Cripta",
        role: ChampionRole::Juggernaut,
        weapon: WeaponStyle::CryptMace,
        base_stats: BaseStats {
            max_hp: 710.0,
            hp_regen: 1.9,
            max_mana: 0.0,
            mana_regen: 0.0,
            ad: 70.0,
            ap: 20.0,
            armor: 40.0,
            mr: 34.0,
            attack_speed: 0.72,
            attack_windup: 0.26,
            attack_range: 1.40,
            move_speed: 6.0,
            crit_chance: 0.0,
        },
        attack_projectile: None,
        radius: 0.74,
        ghosted_passive: false,
        height_scale: 1.12,
        body_width: 1.12,
        primary_rgb: [46, 118, 98],
        accent_rgb: [96, 244, 192],
    },
];
