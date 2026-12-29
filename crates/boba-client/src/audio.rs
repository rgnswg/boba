//! 100% Generative, Zero-Asset Audio Engine for BOBA (`docs/audio.md`).
//!
//! Synthesizes every sound effect, tactical ping, UI click, and Minecraft-villager-style
//! formant champion mumble into 16-bit mono PCM in RAM once at startup (< 10 ms, ~2.5 MB),
//! then plays them with 0% hot-path DSP via Raylib's built-in `raudio` alias pools.

use crate::ffi::{
    CloseAudioDevice, InitAudioDevice, IsAudioDeviceReady, IsSoundPlaying, LoadSoundAlias,
    LoadSoundFromWave, PlaySound, SetMasterVolume, SetSoundPan, SetSoundPitch, SetSoundVolume,
    Sound, StopSound, UnloadSound, UnloadSoundAlias, Wave,
};
use crate::settings::GameSettings;
use boba_protocol::PingKind;
use boba_sim::{
    ChampionId, DamageType, ProjectileVisual, SimEvent, SpellSlot, StatusPopupKind, Team,
    ZoneVisual,
};
use glam::Vec2;
use std::f32::consts::TAU;
use std::ffi::{c_uint, c_void};

const SAMPLE_RATE: u32 = 44_100;
const SR_F: f32 = SAMPLE_RATE as f32;
const MAX_AUDIBLE_DIST: f32 = 26.0;
const MINION_HIT_MIN_GAP_SECS: f32 = 0.14;
const MOVE_MUMBLE_COOLDOWN_SECS: f32 = 8.5;
const CAST_MUMBLE_COOLDOWN_SECS: f32 = 3.8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum SfxId {
    UiClick = 0,
    UiConfirm = 1,
    UiCancel = 2,
    MatchStart = 3,
    Victory = 4,
    Defeat = 5,
    PingMissing = 6,
    PingDanger = 7,
    PingOnMyWay = 8,
    PingAssist = 9,
    HitMeleeWood = 10,
    HitMeleeHeavy = 11,
    HitArrow = 12,
    HitMagic = 13,
    HitCrit = 14,
    ShieldAbsorb = 15,
    Heal = 16,
    RelicPickup = 17,
    BowRelease = 18,
    SpellWhoosh = 19,
    SpellFrostVolley = 20,
    SpellCrystalArrow = 21,
    SpellSnareNet = 22,
    SpellTempest = 23,
    SpellDash = 24,
    SpellIronWall = 25,
    SpellSeismicSlam = 26,
    SpellDragonKick = 27,
    WallSlam = 28,
    TurretFire = 29,
    StructureDestroy = 30,
    ChampionKill = 31,
    MinionHit = 32,
    CcStun = 33,
    CcRoot = 34,
    CcAirborne = 35,
    Footstep = 36,
    BushRustle = 37,
    AmbientBird = 38,
    AmbientEmber = 39,
    TurretLockWarning = 40,
    PlayerDeath = 41,
    PlayerRespawn = 42,
    RevolverShot = 43,
    SpellFireball = 44,
    SpellFlameBurst = 45,
    ConfettiPop = 46,
}

impl SfxId {
    const COUNT: usize = 47;

    const ALL: [SfxId; Self::COUNT] = [
        SfxId::UiClick,
        SfxId::UiConfirm,
        SfxId::UiCancel,
        SfxId::MatchStart,
        SfxId::Victory,
        SfxId::Defeat,
        SfxId::PingMissing,
        SfxId::PingDanger,
        SfxId::PingOnMyWay,
        SfxId::PingAssist,
        SfxId::HitMeleeWood,
        SfxId::HitMeleeHeavy,
        SfxId::HitArrow,
        SfxId::HitMagic,
        SfxId::HitCrit,
        SfxId::ShieldAbsorb,
        SfxId::Heal,
        SfxId::RelicPickup,
        SfxId::BowRelease,
        SfxId::SpellWhoosh,
        SfxId::SpellFrostVolley,
        SfxId::SpellCrystalArrow,
        SfxId::SpellSnareNet,
        SfxId::SpellTempest,
        SfxId::SpellDash,
        SfxId::SpellIronWall,
        SfxId::SpellSeismicSlam,
        SfxId::SpellDragonKick,
        SfxId::WallSlam,
        SfxId::TurretFire,
        SfxId::StructureDestroy,
        SfxId::ChampionKill,
        SfxId::MinionHit,
        SfxId::CcStun,
        SfxId::CcRoot,
        SfxId::CcAirborne,
        SfxId::Footstep,
        SfxId::BushRustle,
        SfxId::AmbientBird,
        SfxId::AmbientEmber,
        SfxId::TurretLockWarning,
        SfxId::PlayerDeath,
        SfxId::PlayerRespawn,
        SfxId::RevolverShot,
        SfxId::SpellFireball,
        SfxId::SpellFlameBurst,
        SfxId::ConfettiPop,
    ];

    fn alias_count(self) -> usize {
        match self {
            SfxId::HitMeleeWood
            | SfxId::HitMeleeHeavy
            | SfxId::HitArrow
            | SfxId::HitMagic
            | SfxId::BowRelease
            | SfxId::RevolverShot
            | SfxId::SpellFireball
            | SfxId::TurretFire
            | SfxId::MinionHit => 5,
            SfxId::UiClick
            | SfxId::HitCrit
            | SfxId::ShieldAbsorb
            | SfxId::Heal
            | SfxId::SpellDash
            | SfxId::SpellWhoosh
            | SfxId::Footstep => 3,
            _ => 2,
        }
    }

    fn is_ui_or_ping(self) -> bool {
        matches!(
            self,
            SfxId::UiClick
                | SfxId::UiConfirm
                | SfxId::UiCancel
                | SfxId::MatchStart
                | SfxId::Victory
                | SfxId::Defeat
                | SfxId::PingMissing
                | SfxId::PingDanger
                | SfxId::PingOnMyWay
                | SfxId::PingAssist
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum MumbleIntent {
    Move = 0,
    Cast = 1,
    Ult = 2,
    Death = 3,
}

impl MumbleIntent {
    const COUNT: usize = 4;
    const ALL: [MumbleIntent; Self::COUNT] = [
        MumbleIntent::Move,
        MumbleIntent::Cast,
        MumbleIntent::Ult,
        MumbleIntent::Death,
    ];
}

struct SoundPool {
    base: Sound,
    aliases: Vec<Sound>,
    cursor: usize,
}

impl SoundPool {
    fn from_pcm(samples: &mut [i16], alias_count: usize) -> Self {
        let wave = Wave {
            frame_count: samples.len() as c_uint,
            sample_rate: SAMPLE_RATE as c_uint,
            sample_size: 16,
            channels: 1,
            data: samples.as_mut_ptr() as *mut c_void,
        };
        let base = unsafe { LoadSoundFromWave(wave) };
        let mut aliases = Vec::with_capacity(alias_count);
        for _ in 0..alias_count {
            aliases.push(unsafe { LoadSoundAlias(base) });
        }
        Self {
            base,
            aliases,
            cursor: 0,
        }
    }

    fn play(&mut self, volume: f32, pitch: f32, pan_lr: f32) {
        if volume <= 0.002 || self.aliases.is_empty() {
            return;
        }
        let n = self.aliases.len();
        let mut chosen = self.cursor % n;
        for step in 0..n {
            let idx = (self.cursor + step) % n;
            if unsafe { !IsSoundPlaying(self.aliases[idx]) } {
                chosen = idx;
                break;
            }
        }
        self.cursor = (chosen + 1) % n;
        let snd = self.aliases[chosen];
        unsafe {
            SetSoundVolume(snd, volume.clamp(0.0, 1.0));
            SetSoundPitch(snd, pitch.clamp(0.45, 2.2));
            SetSoundPan(snd, to_raylib_pan(pan_lr));
            PlaySound(snd);
        }
    }
}

impl Drop for SoundPool {
    fn drop(&mut self) {
        unsafe {
            for &alias in &self.aliases {
                UnloadSoundAlias(alias);
            }
            UnloadSound(self.base);
        }
    }
}

/// Maps normalized stereo pan `[-1.0 left, 0.0 center, +1.0 right]` to Raylib's version-specific convention.
/// Raylib 6.0 uses `[-1..+1]`; Raylib 5.0 / 5.5 (Linux distros & Windows static lib) uses `[1.0 left, 0.5 center, 0.0 right]`.
#[inline]
fn to_raylib_pan(pan_lr: f32) -> f32 {
    let p = pan_lr.clamp(-1.0, 1.0);
    #[cfg(raylib_mesh_v6)]
    {
        p
    }
    #[cfg(not(raylib_mesh_v6))]
    {
        0.5 - p * 0.5
    }
}

pub struct AudioEngine {
    ready: bool,
    sfx: Vec<SoundPool>,
    /// Flat `[ChampionId::ALL.len() * MumbleIntent::COUNT]` table of villager-style voice pools.
    mumbles: Vec<SoundPool>,
    /// Seamless warm river murmur loop (quiet spatialized background bed under the bridge).
    river_loop: Option<Sound>,
    master_vol: f32,
    sfx_vol: f32,
    ui_ping_vol: f32,
    mumble_vol: f32,
    rng: Rng,
    last_move_mumble: f32,
    last_cast_mumble: f32,
    last_minion_hit: f32,
    last_damage_sfx: f32,
    test_mumble_idx: usize,
    test_sfx_idx: usize,
    /// Tracks already-heard projectile `net_id`s so Local & Online share identical spawn audio with zero allocs.
    seen_projs: Vec<u32>,
    seen_projs_next: Vec<u32>,
    /// Tracks relic availability state transitions (`true -> false`) to play `RelicPickup`.
    prev_relic_avail: [bool; 8],
    prev_relic_init: bool,
    /// Authoritative local-player state transitions (real spell casts, bush rustles, footsteps).
    local_state_init: bool,
    prev_cooldowns: [f32; 4],
    prev_recasts: [f32; 4],
    prev_in_bush: u8,
    prev_alive: bool,
    prev_turret_lock: bool,
    last_turret_warn: f32,
    prev_player_pos: Vec2,
    step_dist_accum: f32,
    step_alt: bool,
    next_ambient_accent: f32,
}

impl AudioEngine {
    pub fn init(enabled: bool, settings: &GameSettings) -> Self {
        let mut engine = Self {
            ready: false,
            sfx: Vec::new(),
            mumbles: Vec::new(),
            river_loop: None,
            master_vol: 0.8,
            sfx_vol: 0.85,
            ui_ping_vol: 0.9,
            mumble_vol: 0.8,
            rng: Rng::new(0xB0BA_50AD),
            last_move_mumble: -10.0,
            last_cast_mumble: -10.0,
            last_minion_hit: -10.0,
            last_damage_sfx: -10.0,
            test_mumble_idx: 0,
            test_sfx_idx: 0,
            seen_projs: Vec::with_capacity(64),
            seen_projs_next: Vec::with_capacity(64),
            prev_relic_avail: [true; 8],
            prev_relic_init: false,
            local_state_init: false,
            prev_cooldowns: [0.0; 4],
            prev_recasts: [0.0; 4],
            prev_in_bush: 0,
            prev_alive: true,
            prev_turret_lock: false,
            last_turret_warn: -10.0,
            prev_player_pos: Vec2::ZERO,
            step_dist_accum: 0.0,
            step_alt: false,
            next_ambient_accent: 6.0,
        };
        engine.apply_settings(settings);
        if !enabled {
            return engine;
        }

        unsafe { InitAudioDevice() };
        if unsafe { !IsAudioDeviceReady() } {
            return engine;
        }

        engine.sfx = Vec::with_capacity(SfxId::COUNT);
        for &id in &SfxId::ALL {
            let mut pcm = synthesize_sfx(id);
            engine.sfx.push(SoundPool::from_pcm(&mut pcm, id.alias_count()));
        }

        engine.mumbles = Vec::with_capacity(ChampionId::ALL.len() * MumbleIntent::COUNT);
        for &champ in &ChampionId::ALL {
            for &intent in &MumbleIntent::ALL {
                let mut pcm = synthesize_mumble(champ, intent);
                engine.mumbles.push(SoundPool::from_pcm(&mut pcm, 2));
            }
        }

        let mut river_pcm = synth_river_ambience();
        let river_wave = Wave {
            frame_count: river_pcm.len() as c_uint,
            sample_rate: SAMPLE_RATE as c_uint,
            sample_size: 16,
            channels: 1,
            data: river_pcm.as_mut_ptr() as *mut c_void,
        };
        engine.river_loop = Some(unsafe { LoadSoundFromWave(river_wave) });

        engine.ready = true;
        engine.apply_settings(settings);
        engine
    }

    pub fn apply_settings(&mut self, settings: &GameSettings) {
        self.master_vol = (settings.master_volume_pct as f32 * 0.01).clamp(0.0, 1.0);
        self.sfx_vol = (settings.sfx_volume_pct as f32 * 0.01).clamp(0.0, 1.0);
        self.ui_ping_vol = (settings.ui_ping_volume_pct as f32 * 0.01).clamp(0.0, 1.0);
        self.mumble_vol = (settings.mumble_volume_pct as f32 * 0.01).clamp(0.0, 1.0);
        if self.ready {
            // Keep overall headroom relaxed & organic so effects never blast in the foreground
            unsafe { SetMasterVolume(self.master_vol * 0.62) };
        }
    }

    /// Resets match-scoped tracking (seen projectiles, relic states, cooldowns, ambience) when entering/leaving a match.
    pub fn reset_match_state(&mut self) {
        self.seen_projs.clear();
        self.seen_projs_next.clear();
        self.prev_relic_init = false;
        self.local_state_init = false;
        self.prev_cooldowns = [0.0; 4];
        self.prev_recasts = [0.0; 4];
        self.prev_in_bush = 0;
        self.prev_alive = true;
        self.prev_turret_lock = false;
        self.last_turret_warn = -10.0;
        self.step_dist_accum = 0.0;
        self.last_move_mumble = -10.0;
        self.last_cast_mumble = -10.0;
        self.last_minion_hit = -10.0;
        self.last_damage_sfx = -10.0;
        self.next_ambient_accent = 5.0;
        if let Some(snd) = self.river_loop {
            unsafe {
                if IsSoundPlaying(snd) {
                    StopSound(snd);
                }
            }
        }
    }

    #[inline]
    fn spatial_params(&self, world_pos: Vec2, cam_center: Vec2) -> Option<(f32, f32)> {
        let delta = world_pos - cam_center;
        let dist = delta.length();
        if dist >= MAX_AUDIBLE_DIST {
            return None;
        }
        let att = (1.0 - (dist / MAX_AUDIBLE_DIST)).powf(1.55);
        // Gentle screen-aligned stereo pan (-0.45 left .. +0.45 right, never hard-panned)
        let screen_x = (delta.x + delta.y) * 0.7071;
        let pan = (screen_x / 18.0).clamp(-0.45, 0.45);
        Some((att, pan))
    }

    pub fn play_ui(&mut self, id: SfxId) {
        if !self.ready {
            return;
        }
        let bus = if id.is_ui_or_ping() {
            self.ui_ping_vol
        } else {
            self.sfx_vol
        };
        let pitch = 1.0 + self.rng.range(-0.02, 0.02);
        self.sfx[id as usize].play(bus * 0.68, pitch, 0.0);
    }

    pub fn play_ping(&mut self, kind: PingKind, world_pos: Vec2, cam_center: Vec2) {
        if !self.ready {
            return;
        }
        let id = match kind {
            PingKind::Missing => SfxId::PingMissing,
            PingKind::Danger => SfxId::PingDanger,
            PingKind::OnMyWay => SfxId::PingOnMyWay,
            PingKind::Assist => SfxId::PingAssist,
        };
        // Pings are always clearly audible across the map, with mild stereo hint
        let delta = world_pos - cam_center;
        let pan = (((delta.x + delta.y) * 0.7071) / 28.0).clamp(-0.35, 0.35);
        self.sfx[id as usize].play(self.ui_ping_vol * 0.78, 1.0, pan);
    }

    pub fn play_world(
        &mut self,
        id: SfxId,
        world_pos: Vec2,
        cam_center: Vec2,
        gain: f32,
        base_pitch: f32,
    ) {
        if !self.ready {
            return;
        }
        let Some((att, pan)) = self.spatial_params(world_pos, cam_center) else {
            return;
        };
        let bus = if id.is_ui_or_ping() {
            self.ui_ping_vol
        } else {
            self.sfx_vol
        };
        let jitter = 1.0 + self.rng.range(-0.05, 0.05);
        self.sfx[id as usize].play(bus * gain * att, base_pitch * jitter, pan);
    }

    /// Plays a villager-style formant mumble for a champion with anti-spam rules.
    pub fn play_mumble(
        &mut self,
        champ: ChampionId,
        intent: MumbleIntent,
        now: f32,
        is_local: bool,
        world_pos: Vec2,
        cam_center: Vec2,
    ) {
        if !self.ready || self.mumble_vol <= 0.002 {
            return;
        }
        match intent {
            MumbleIntent::Move => {
                // Only local player mumbles on move/attack commands, subtle & rare so it never gets tiring
                if !is_local || (now - self.last_move_mumble) < MOVE_MUMBLE_COOLDOWN_SECS {
                    return;
                }
                if self.rng.next_f32() > 0.28 {
                    self.last_move_mumble = now - MOVE_MUMBLE_COOLDOWN_SECS * 0.70;
                    return;
                }
                self.last_move_mumble = now;
            }
            MumbleIntent::Cast => {
                if !is_local || (now - self.last_cast_mumble) < CAST_MUMBLE_COOLDOWN_SECS {
                    return;
                }
                self.last_cast_mumble = now;
            }
            MumbleIntent::Ult | MumbleIntent::Death => {}
        }

        let (att, pan) = if is_local {
            (1.0, 0.0)
        } else if let Some(sp) = self.spatial_params(world_pos, cam_center) {
            (sp.0 * 0.65, sp.1)
        } else {
            return;
        };

        let idx = (champ as usize) * MumbleIntent::COUNT + (intent as usize);
        if let Some(pool) = self.mumbles.get_mut(idx) {
            let pitch = 1.0 + self.rng.range(-0.035, 0.035);
            let gain = match intent {
                MumbleIntent::Ult => 0.48,
                MumbleIntent::Death => 0.44,
                MumbleIntent::Cast => 0.34,
                MumbleIntent::Move => 0.28,
            };
            pool.play(self.mumble_vol * gain * att, pitch, pan);
        }
    }

    /// Plays signature spell cast SFX + optional cast/ult mumble when the local player casts a spell.
    pub fn on_local_spell_cast(
        &mut self,
        champ: ChampionId,
        slot: SpellSlot,
        is_recast: bool,
        pos: Vec2,
        cam_center: Vec2,
        now: f32,
    ) {
        // Projectiles like Mongo Q1, Kitena E, and Kitena R play their launch SFX via `observe_projectiles`
        // so they never double-trigger/phase on the same frame.
        let (sfx, pitch) = match (champ, slot) {
            (ChampionId::Mongo, SpellSlot::Q) if is_recast => (Some(SfxId::SpellDash), 1.16),
            (ChampionId::Mongo, SpellSlot::Q) => (None, 1.0),
            (ChampionId::Mongo, SpellSlot::W) => (Some(SfxId::SpellDash), 1.0),
            (ChampionId::Mongo, SpellSlot::E) => (Some(SfxId::SpellTempest), 1.0),
            (ChampionId::Mongo, SpellSlot::R) => (Some(SfxId::SpellDragonKick), 1.0),
            (ChampionId::Walldo, SpellSlot::Q) => (Some(SfxId::HitMeleeHeavy), 1.0),
            (ChampionId::Walldo, SpellSlot::W) => (Some(SfxId::SpellIronWall), 1.0),
            (ChampionId::Walldo, SpellSlot::E) => (Some(SfxId::SpellDash), 0.88),
            (ChampionId::Walldo, SpellSlot::R) => (Some(SfxId::SpellSeismicSlam), 1.0),
            (ChampionId::Kitena, SpellSlot::Q) => (Some(SfxId::UiConfirm), 1.05),
            (ChampionId::Kitena, SpellSlot::W) => (Some(SfxId::SpellFrostVolley), 1.0),
            (ChampionId::Kitena, SpellSlot::E) => (None, 1.0),
            (ChampionId::Kitena, SpellSlot::R) => (None, 1.0),
            (ChampionId::Sorora, SpellSlot::Q) => (Some(SfxId::SpellCrystalArrow), 1.32),
            (ChampionId::Sorora, SpellSlot::W) => (Some(SfxId::Heal), 1.08),
            (ChampionId::Sorora, SpellSlot::E) => (Some(SfxId::SpellWhoosh), 0.92),
            (ChampionId::Sorora, SpellSlot::R) => (Some(SfxId::Heal), 0.88),
            (ChampionId::Pathovic, SpellSlot::Q) => (None, 1.0),
            (ChampionId::Pathovic, SpellSlot::W) => (Some(SfxId::SpellDash), 0.72),
            (ChampionId::Pathovic, SpellSlot::E) => (Some(SfxId::SpellSeismicSlam), 0.85),
            (ChampionId::Pathovic, SpellSlot::R) => (Some(SfxId::SpellIronWall), 0.68),
            (_, SpellSlot::R) => (Some(SfxId::SpellSeismicSlam), 1.0),
            _ => (Some(SfxId::SpellWhoosh), 1.0),
        };
        if let Some(id) = sfx {
            let gain = if slot == SpellSlot::R { 0.74 } else { 0.62 };
            self.play_world(id, pos, cam_center, gain, pitch);
        }
        let intent = if slot == SpellSlot::R {
            MumbleIntent::Ult
        } else {
            MumbleIntent::Cast
        };
        self.play_mumble(champ, intent, now, true, pos, cam_center);
    }

    /// Plays spatialized audio for all TeamVision-filtered combat events (never leaks Fog of War).
    pub fn ingest_events(
        &mut self,
        events: &[SimEvent],
        cam_center: Vec2,
        my_team: Team,
        my_net_id: Option<u32>,
        my_champ: ChampionId,
        now: f32,
    ) {
        if !self.ready {
            return;
        }
        for &ev in events {
            match ev {
                SimEvent::DamageDealt {
                    source_net_id,
                    target_net_id,
                    pos,
                    amount,
                    dmg_type,
                    is_crit,
                } => {
                    let involves_me =
                        my_net_id == Some(source_net_id) || my_net_id == Some(target_net_id);
                    // Rate-limit noisy minion-vs-minion ticks so teamfights stay crystal clear!
                    if !involves_me && amount < 30.0 {
                        if (now - self.last_minion_hit) < MINION_HIT_MIN_GAP_SECS {
                            continue;
                        }
                        self.last_minion_hit = now;
                        self.play_world(SfxId::MinionHit, pos, cam_center, 0.14, 1.0);
                        continue;
                    }
                    if !involves_me && (now - self.last_damage_sfx) < 0.035 {
                        continue;
                    }
                    self.last_damage_sfx = now;
                    let id = if is_crit {
                        SfxId::HitCrit
                    } else {
                        match dmg_type {
                            DamageType::Magic => SfxId::HitMagic,
                            DamageType::True => SfxId::HitMeleeHeavy,
                            DamageType::Physical => {
                                if amount >= 95.0 {
                                    SfxId::HitMeleeHeavy
                                } else if my_net_id == Some(source_net_id)
                                    && matches!(my_champ, ChampionId::Kitena | ChampionId::Berso)
                                {
                                    SfxId::HitArrow
                                } else {
                                    SfxId::HitMeleeWood
                                }
                            }
                        }
                    };
                    let gain = if involves_me { 0.62 } else { 0.40 };
                    self.play_world(id, pos, cam_center, gain, 1.0);
                }
                SimEvent::ShieldAbsorbed { pos, .. } => {
                    self.play_world(SfxId::ShieldAbsorb, pos, cam_center, 0.48, 1.0);
                }
                SimEvent::Healed { pos, amount, .. } => {
                    if amount >= 25.0 {
                        self.play_world(SfxId::Heal, pos, cam_center, 0.48, 1.0);
                    }
                }
                SimEvent::StatusApplied { pos, kind, .. } => {
                    let id = match kind {
                        StatusPopupKind::WallSlam => Some(SfxId::WallSlam),
                        StatusPopupKind::Stun => Some(SfxId::CcStun),
                        StatusPopupKind::Root => Some(SfxId::CcRoot),
                        StatusPopupKind::Airborne => Some(SfxId::CcAirborne),
                        StatusPopupKind::Taunt => Some(SfxId::CcStun),
                        _ => None,
                    };
                    if let Some(id) = id {
                        self.play_world(id, pos, cam_center, 0.68, 1.0);
                    }
                }
                SimEvent::ImpactBurst { pos, visual, .. } => {
                    let id = match visual {
                        ZoneVisual::WalldoSlam => SfxId::SpellSeismicSlam,
                        ZoneVisual::MongoTempest => SfxId::SpellTempest,
                        ZoneVisual::FrostBurst => SfxId::SpellCrystalArrow,
                        ZoneVisual::RelicHeal => SfxId::Heal,
                        ZoneVisual::StaticBurst => SfxId::SpellTempest,
                        ZoneVisual::PowderBlast => SfxId::SpellSeismicSlam,
                        ZoneVisual::SmokeCloud => SfxId::SpellSnareNet,
                        ZoneVisual::FlamePillar => SfxId::SpellFlameBurst,
                        ZoneVisual::ArcaneDrop => SfxId::SpellSeismicSlam,
                        ZoneVisual::RuneCage => SfxId::SpellWhoosh,
                        ZoneVisual::ConfettiExplosion => SfxId::ConfettiPop,
                        ZoneVisual::JesterToy => SfxId::SpellTempest,
                        ZoneVisual::JesterSmoke => SfxId::SpellTempest,
                        ZoneVisual::JesterDecoy => SfxId::SpellTempest,
                        ZoneVisual::StarCall => SfxId::SpellCrystalArrow,
                        ZoneVisual::EquinoxSilence => SfxId::CcRoot,
                        ZoneVisual::ExecutionerSlam => SfxId::SpellSeismicSlam,
                        ZoneVisual::UnbreakableRoar => SfxId::SpellIronWall,
                    };
                    self.play_world(id, pos, cam_center, 0.66, 1.0);
                }
                SimEvent::UnitDied {
                    victim_net_id,
                    killer_net_id,
                    pos,
                } => {
                    if my_net_id == Some(victim_net_id) {
                        self.play_mumble(my_champ, MumbleIntent::Death, now, true, pos, cam_center);
                        self.play_world(SfxId::PlayerDeath, pos, cam_center, 0.72, 1.0);
                    } else if my_net_id == Some(killer_net_id) {
                        // Heroic, unmistakable kill-confirm whenever YOU score the takedown!
                        let bus = self.sfx_vol.max(self.ui_ping_vol);
                        self.sfx[SfxId::ChampionKill as usize].play(bus * 0.84, 1.0, 0.0);
                    } else {
                        self.play_world(SfxId::ChampionKill, pos, cam_center, 0.56, 0.96);
                    }
                }
                SimEvent::StructureDestroyed { pos, .. } => {
                    self.play_world(SfxId::StructureDestroy, pos, cam_center, 0.95, 1.0);
                }
                SimEvent::MatchEnded { winner } => {
                    self.play_ui(if winner == my_team {
                        SfxId::Victory
                    } else {
                        SfxId::Defeat
                    });
                }
            }
        }
    }

    /// Detects newly spawned visible projectiles (in both Local & Online!) to play bow releases,
    /// skillshot launches, and heat-pitched turret shots without extra network traffic.
    pub fn observe_projectiles(
        &mut self,
        projs: &[(u32, Vec2, ProjectileVisual)],
        turret_heats: &[(Vec2, u8)],
        cam_center: Vec2,
    ) {
        if !self.ready {
            return;
        }
        self.seen_projs_next.clear();
        // Count newly spawned FrostArrows this frame so a 7-arrow Kitena W Volley lets
        // `SpellFrostVolley` shine cleanly instead of stacking BowRelease on top of it!
        let new_frost_arrows = projs
            .iter()
            .filter(|&&(nid, _, vis)| {
                vis == ProjectileVisual::FrostArrow && !self.seen_projs.contains(&nid)
            })
            .count();
        for &(nid, pos, visual) in projs {
            self.seen_projs_next.push(nid);
            if self.seen_projs.contains(&nid) {
                continue;
            }
            match visual {
                ProjectileVisual::Arrow | ProjectileVisual::FrostArrow => {
                    if !(visual == ProjectileVisual::FrostArrow && new_frost_arrows >= 3) {
                        self.play_world(SfxId::BowRelease, pos, cam_center, 0.58, 1.0);
                    }
                }
                ProjectileVisual::CrystalArrow => {
                    self.play_world(SfxId::SpellCrystalArrow, pos, cam_center, 0.92, 1.0);
                }
                ProjectileVisual::MongoWave => {
                    self.play_world(SfxId::SpellWhoosh, pos, cam_center, 0.66, 1.0);
                }
                ProjectileVisual::KitenaNet => {
                    self.play_world(SfxId::SpellSnareNet, pos, cam_center, 0.64, 1.0);
                }
                ProjectileVisual::RustHook => {
                    self.play_world(SfxId::SpellSnareNet, pos, cam_center, 0.78, 0.72);
                }
                ProjectileVisual::TurretShot => {
                    // Pitch ladder climbs with turret Warming Up heat (0..=3) so players HEAR the danger!
                    let heat = turret_heats
                        .iter()
                        .min_by(|a, b| {
                            a.0.distance_squared(pos)
                                .total_cmp(&b.0.distance_squared(pos))
                        })
                        .filter(|t| t.0.distance_squared(pos) < 36.0)
                        .map_or(0, |t| t.1.min(3));
                    let pitch = 1.0 + (heat as f32) * 0.13;
                    self.play_world(SfxId::TurretFire, pos, cam_center, 0.82, pitch);
                }
                ProjectileVisual::MinionBolt => {
                    // Intentionally silent or feather-light so waves never drown champion combat
                }
                ProjectileVisual::Bullet => {
                    self.play_world(SfxId::RevolverShot, pos, cam_center, 0.62, 1.0);
                }
                ProjectileVisual::PowderShell => {
                    self.play_world(SfxId::RevolverShot, pos, cam_center, 0.76, 0.86);
                }
                ProjectileVisual::HeavyShell => {
                    self.play_world(SfxId::RevolverShot, pos, cam_center, 0.88, 0.66);
                }
                ProjectileVisual::FireBolt => {
                    self.play_world(SfxId::SpellFireball, pos, cam_center, 0.62, 1.0);
                }
                ProjectileVisual::StormOrb | ProjectileVisual::SunBolt => {
                    self.play_world(SfxId::SpellWhoosh, pos, cam_center, 0.48, 1.15);
                }
                ProjectileVisual::WhiteBolt => {
                    self.play_world(SfxId::SpellWhoosh, pos, cam_center, 0.34, 1.28);
                }
                ProjectileVisual::JesterDagger => {
                    self.play_world(SfxId::HitMeleeWood, pos, cam_center, 0.56, 1.42);
                }
                ProjectileVisual::ExecutionerAxe => {
                    self.play_world(SfxId::HitMeleeHeavy, pos, cam_center, 0.68, 0.78);
                }
                ProjectileVisual::Pyroclasm => {
                    self.play_world(SfxId::SpellFlameBurst, pos, cam_center, 0.80, 1.14);
                }
                ProjectileVisual::RickUlt => {
                    self.play_world(SfxId::SpellCrystalArrow, pos, cam_center, 0.84, 0.88);
                }
            }
        }
        std::mem::swap(&mut self.seen_projs, &mut self.seen_projs_next);
    }

    /// Detects Health Relic pickups (`available: true -> false`) in both Local & Online modes.
    pub fn observe_relics(&mut self, relics: &[(Vec2, bool)], cam_center: Vec2) {
        if !self.ready {
            return;
        }
        let count = relics.len().min(self.prev_relic_avail.len());
        if !self.prev_relic_init {
            for i in 0..count {
                self.prev_relic_avail[i] = relics[i].1;
            }
            self.prev_relic_init = true;
            return;
        }
        for i in 0..count {
            let (pos, avail) = relics[i];
            if self.prev_relic_avail[i] && !avail {
                self.play_world(SfxId::RelicPickup, pos, cam_center, 0.85, 1.0);
            }
            self.prev_relic_avail[i] = avail;
        }
    }

    /// Observes authoritative local-player state transitions (works identically in Local & Online!):
    /// - Triggers spell cast audio ONLY when a spell actually fires (enters cooldown / recast),
    ///   eliminating false cast sounds when out of range, OOM, CC'd, or missing a target.
    /// - Adds subtle tactile footsteps and organic bush foliage rustles.
    #[allow(clippy::too_many_arguments)]
    pub fn observe_local_player(
        &mut self,
        champ: ChampionId,
        alive: bool,
        pos: Vec2,
        in_bush: u8,
        cooldowns: [f32; 4],
        recasts: [f32; 4],
        turret_targeting_me: bool,
        cam_center: Vec2,
        now: f32,
        paused: bool,
    ) {
        if !self.ready {
            return;
        }
        if !self.local_state_init {
            self.prev_cooldowns = cooldowns;
            self.prev_recasts = recasts;
            self.prev_in_bush = in_bush;
            self.prev_alive = alive;
            self.prev_turret_lock = turret_targeting_me;
            self.prev_player_pos = pos;
            self.local_state_init = true;
            return;
        }

        if alive && !paused {
            if !self.prev_alive {
                // Warm choral "ooohhh" swell upon respawning at the fountain!
                let bus = self.sfx_vol.max(self.ui_ping_vol);
                self.sfx[SfxId::PlayerRespawn as usize].play(bus * 0.72, 1.0, 0.0);
            }
            const SLOTS: [SpellSlot; 4] = [SpellSlot::Q, SpellSlot::W, SpellSlot::E, SpellSlot::R];
            for (i, &slot) in SLOTS.iter().enumerate() {
                let fired_cd = self.prev_cooldowns[i] <= 0.05 && cooldowns[i] > 0.12;
                let entered_recast = self.prev_recasts[i] <= 0.05 && recasts[i] > 0.08;
                let fired_recast =
                    self.prev_recasts[i] > 0.25 && recasts[i] <= 0.0 && cooldowns[i] > 0.12;
                if fired_cd || entered_recast || fired_recast {
                    self.on_local_spell_cast(champ, slot, fired_recast, pos, cam_center, now);
                }
            }

            // LoL-style immediate turret aggro warning when a tower locks onto you!
            if turret_targeting_me
                && !self.prev_turret_lock
                && (now - self.last_turret_warn) >= 1.1
            {
                self.last_turret_warn = now;
                self.sfx[SfxId::TurretLockWarning as usize].play(self.ui_ping_vol * 0.72, 1.0, 0.0);
            }

            if in_bush != self.prev_in_bush {
                let pitch = if in_bush != 0 { 0.94 } else { 1.08 };
                self.play_world(SfxId::BushRustle, pos, cam_center, 0.15, pitch);
            }

            let step_d = pos.distance(self.prev_player_pos);
            if step_d > 0.001 && step_d < 1.2 {
                self.step_dist_accum += step_d;
                if self.step_dist_accum >= 1.95 {
                    self.step_dist_accum = 0.0;
                    self.step_alt = !self.step_alt;
                    let pitch = if self.step_alt { 0.93 } else { 1.07 };
                    let gain = if in_bush != 0 { 0.08 } else { 0.14 };
                    self.play_world(SfxId::Footstep, pos, cam_center, gain, pitch);
                }
            }
        }

        self.prev_cooldowns = cooldowns;
        self.prev_recasts = recasts;
        self.prev_in_bush = in_bush;
        self.prev_alive = alive;
        self.prev_turret_lock = turret_targeting_me;
        self.prev_player_pos = pos;
    }

    /// Drives the subtle, organic Gielinor world soundscape:
    /// - Warm low-passed river murmur softly rising when the camera is near the bridge center
    /// - Rare, gentle valley bird chirps (Blue side) or distant hearth embers (Red side)
    pub fn update_ambience(&mut self, cam_center: Vec2, now: f32, paused: bool) {
        if !self.ready {
            return;
        }
        let u = (cam_center.x + cam_center.y) * 0.7071;
        let river_prox = (1.0 - (u.abs() / 34.0).clamp(0.0, 1.0)).powf(1.35);
        let pause_duck = if paused { 0.35 } else { 1.0 };

        if let Some(snd) = self.river_loop {
            let vol = (self.sfx_vol * (0.04 + 0.12 * river_prox) * pause_duck).clamp(0.0, 0.22);
            unsafe {
                if vol > 0.004 {
                    SetSoundVolume(snd, vol);
                    SetSoundPan(snd, to_raylib_pan(0.0));
                    if !IsSoundPlaying(snd) {
                        PlaySound(snd);
                    }
                } else if IsSoundPlaying(snd) {
                    StopSound(snd);
                }
            }
        }

        if !paused && self.sfx_vol > 0.05 && now >= self.next_ambient_accent {
            self.next_ambient_accent = now + self.rng.range(11.0, 21.0);
            let pan = self.rng.range(-0.42, 0.42);
            let pitch = self.rng.range(0.92, 1.12);
            if u < 6.0 {
                self.sfx[SfxId::AmbientBird as usize].play(self.sfx_vol * 0.16, pitch, pan);
            } else {
                self.sfx[SfxId::AmbientEmber as usize].play(self.sfx_vol * 0.16, pitch, pan);
            }
        }
    }

    /// Preview button in Settings -> Audio: cycles through Mongo / Walldo / Kitena villager mumbles.
    pub fn preview_mumble(&mut self) {
        if !self.ready {
            return;
        }
        const SHOWCASE: [(ChampionId, MumbleIntent); 6] = [
            (ChampionId::Mongo, MumbleIntent::Move),
            (ChampionId::Mongo, MumbleIntent::Ult),
            (ChampionId::Walldo, MumbleIntent::Move),
            (ChampionId::Walldo, MumbleIntent::Ult),
            (ChampionId::Kitena, MumbleIntent::Move),
            (ChampionId::Kitena, MumbleIntent::Ult),
        ];
        let (champ, intent) = SHOWCASE[self.test_mumble_idx % SHOWCASE.len()];
        self.test_mumble_idx = self.test_mumble_idx.wrapping_add(1);
        let idx = (champ as usize) * MumbleIntent::COUNT + (intent as usize);
        if let Some(pool) = self.mumbles.get_mut(idx) {
            pool.play(self.mumble_vol * 0.90, 1.0, 0.0);
        }
    }

    /// Preview button in Settings -> Audio: cycles through signature OSRS combat & ping SFX.
    pub fn preview_sfx(&mut self) {
        if !self.ready {
            return;
        }
        const SHOWCASE: [SfxId; 6] = [
            SfxId::BowRelease,
            SfxId::HitMeleeWood,
            SfxId::SpellIronWall,
            SfxId::WallSlam,
            SfxId::TurretFire,
            SfxId::PingMissing,
        ];
        let id = SHOWCASE[self.test_sfx_idx % SHOWCASE.len()];
        self.test_sfx_idx = self.test_sfx_idx.wrapping_add(1);
        let bus = if id.is_ui_or_ping() {
            self.ui_ping_vol
        } else {
            self.sfx_vol
        };
        self.sfx[id as usize].play(bus * 0.88, 1.0, 0.0);
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        if self.ready {
            if let Some(snd) = self.river_loop.take() {
                unsafe {
                    if IsSoundPlaying(snd) {
                        StopSound(snd);
                    }
                    UnloadSound(snd);
                }
            }
            self.sfx.clear();
            self.mumbles.clear();
            unsafe { CloseAudioDevice() };
            self.ready = false;
        }
    }
}

// =============================================================================
// PURE-RUST DETERMINISTIC DSP SYNTHESIZER (Formant Voices + OSRS Combat SFX)
// =============================================================================

#[derive(Clone, Copy)]
struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }

    #[inline]
    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    #[inline]
    fn next_f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 * (1.0 / 16_777_216.0)
    }

    #[inline]
    fn bipolar(&mut self) -> f32 {
        self.next_f32() * 2.0 - 1.0
    }

    #[inline]
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }
}

/// Standard 2nd-order digital biquad filter (Bandpass / Lowpass / Highpass).
#[derive(Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn bandpass(freq: f32, q: f32) -> Self {
        let w0 = TAU * (freq.clamp(40.0, SR_F * 0.45) / SR_F);
        let alpha = w0.sin() / (2.0 * q.max(0.25));
        let cos_w0 = w0.cos();
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b1: 0.0,
            b2: -alpha / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn lowpass(freq: f32, q: f32) -> Self {
        let w0 = TAU * (freq.clamp(40.0, SR_F * 0.45) / SR_F);
        let alpha = w0.sin() / (2.0 * q.max(0.25));
        let cos_w0 = w0.cos();
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 - cos_w0) * 0.5) / a0,
            b1: (1.0 - cos_w0) / a0,
            b2: ((1.0 - cos_w0) * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn highpass(freq: f32, q: f32) -> Self {
        let w0 = TAU * (freq.clamp(40.0, SR_F * 0.45) / SR_F);
        let alpha = w0.sin() / (2.0 * q.max(0.25));
        let cos_w0 = w0.cos();
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cos_w0) * 0.5) / a0,
            b1: -(1.0 + cos_w0) / a0,
            b2: ((1.0 + cos_w0) * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[derive(Clone, Copy)]
struct VoiceProfile {
    f0: f32,
    /// Vocal tract formant frequencies (Hz): F1 (jaw/mouth), F2 (tongue), F3 (nasal/character).
    formants: [f32; 3],
    /// Extra nasal buzz for that unmistakable villager "hrmm" quality.
    nasal: f32,
    /// Breathiness / noise mix.
    breath: f32,
    /// Metallic Runite helm ring (Walldo).
    metallic: f32,
    /// Hollow crypt slapback echo (Pathovic).
    crypt_echo: f32,
}

fn voice_profile_for(champ: ChampionId) -> VoiceProfile {
    match champ {
        ChampionId::Mongo => VoiceProfile {
            f0: 136.0,
            formants: [460.0, 1180.0, 2450.0],
            nasal: 0.48,
            breath: 0.14,
            metallic: 0.0,
            crypt_echo: 0.0,
        },
        ChampionId::Walldo => VoiceProfile {
            f0: 92.0,
            formants: [360.0, 920.0, 2050.0],
            nasal: 0.40,
            breath: 0.10,
            metallic: 0.42, // Closed Runite helm resonance!
            crypt_echo: 0.0,
        },
        ChampionId::Kitena => VoiceProfile {
            f0: 238.0,
            formants: [540.0, 1680.0, 2850.0],
            nasal: 0.34,
            breath: 0.22,
            metallic: 0.0,
            crypt_echo: 0.0,
        },
        ChampionId::Catcho => VoiceProfile {
            f0: 82.0,
            formants: [340.0, 860.0, 1950.0],
            nasal: 0.52,
            breath: 0.16,
            metallic: 0.0,
            crypt_echo: 0.0,
        },
        ChampionId::Berso => VoiceProfile {
            f0: 168.0,
            formants: [520.0, 1420.0, 2600.0],
            nasal: 0.62,
            breath: 0.18,
            metallic: 0.0,
            crypt_echo: 0.0,
        },
        ChampionId::Pyra => VoiceProfile {
            f0: 262.0,
            formants: [620.0, 1820.0, 3000.0],
            nasal: 0.30,
            breath: 0.24,
            metallic: 0.0,
            crypt_echo: 0.0,
        },
        ChampionId::Rick => VoiceProfile {
            f0: 158.0,
            formants: [440.0, 1340.0, 2550.0],
            nasal: 0.38,
            breath: 0.20,
            metallic: 0.0,
            crypt_echo: 0.14,
        },
        ChampionId::Jester => VoiceProfile {
            f0: 215.0,
            formants: [490.0, 1550.0, 2750.0],
            nasal: 0.28,
            breath: 0.34,
            metallic: 0.0,
            crypt_echo: 0.0,
        },
        ChampionId::Sorora => VoiceProfile {
            f0: 248.0,
            formants: [560.0, 1620.0, 2780.0],
            nasal: 0.25,
            breath: 0.14,
            metallic: 0.0,
            crypt_echo: 0.10,
        },
        ChampionId::Pathovic => VoiceProfile {
            f0: 76.0,
            formants: [320.0, 820.0, 1850.0],
            nasal: 0.44,
            breath: 0.18,
            metallic: 0.12,
            crypt_echo: 0.38,
        },
    }
}

/// Synthesizes a cute, warm, organic cat "meow" for Sorora using a pitch contour +
/// gliding vowel formants (`m -> ee -> aa -> oo/w`) via two state-variable bandpass filters.
fn synthesize_cat_meow(intent: MumbleIntent) -> Vec<i16> {
    let dur = match intent {
        MumbleIntent::Move => 0.24,
        MumbleIntent::Cast => 0.20,
        MumbleIntent::Ult => 0.36,
        MumbleIntent::Death => 0.38,
    };
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut rng = Rng::new(0xC47_0E01 ^ (intent as u32).wrapping_mul(31337));
    let mut phase = 0.0f32;

    // Two smoothly-sweeping SVF vocal-tract formants (F1 jaw/mouth, F2 tongue)
    let mut f1_low = 0.0f32;
    let mut f1_band = 0.0f32;
    let mut f2_low = 0.0f32;
    let mut f2_band = 0.0f32;
    let mut lp_warm = Biquad::lowpass(2750.0, 0.72);

    for i in 0..n {
        let t = i as f32 / SR_F;
        let u = i as f32 / n as f32;

        // Expressive feline pitch contour per intent
        let (f0, vib_amp) = match intent {
            MumbleIntent::Move => {
                // Soft curious "mrrw?" (rises quickly, gentle warm dip)
                let rise = (u * std::f32::consts::PI).sin();
                (470.0 + 175.0 * rise - 45.0 * u * u, 4.0)
            }
            MumbleIntent::Cast => {
                // Quick bright "mya!"
                let peak = ((u * 1.15).min(1.0) * std::f32::consts::PI).sin();
                (520.0 + 210.0 * peak, 5.0)
            }
            MumbleIntent::Ult => {
                // Melodic joyful "meeeow~"
                let arc = (u.powf(0.75) * std::f32::consts::PI).sin();
                (460.0 + 275.0 * arc - 35.0 * u, 9.0)
            }
            MumbleIntent::Death => {
                // Sad descending "mrooow..."
                (550.0 - 220.0 * u.powf(0.85), 7.0)
            }
        };
        let f_inst = f0 + (TAU * 6.5 * t).sin() * vib_amp;
        phase += TAU * f_inst / SR_F;

        // Soft organic glottal voice (harmonic-rich but rounded, zero harsh buzz)
        let glottal = phase.sin() * 0.56
            + (2.0 * phase).sin() * 0.30
            + (3.0 * phase).sin() * 0.14
            + (4.0 * phase).sin() * 0.06
            + rng.bipolar() * 0.045;

        // Vowel formant glide: nasal 'm' -> bright 'ee/aa' -> closed 'oo/w'
        let (fc1, fc2) = if u < 0.16 {
            let k = u / 0.16;
            (320.0 + 380.0 * k, 1150.0 + 950.0 * k)
        } else if u < 0.58 {
            let k = (u - 0.16) / 0.42;
            (700.0 + 180.0 * k, 2100.0 - 650.0 * k)
        } else {
            let k = (u - 0.58) / 0.42;
            (880.0 - 460.0 * k, 1450.0 - 620.0 * k)
        };

        // Update SVF Formant 1 (Q ~ 3.2)
        let c1 = (2.0 * (std::f32::consts::PI * fc1 / SR_F).sin()).clamp(0.01, 0.85);
        let h1 = glottal - f1_low - 0.31 * f1_band;
        f1_band += c1 * h1;
        f1_low += c1 * f1_band;

        // Update SVF Formant 2 (Q ~ 4.0)
        let c2 = (2.0 * (std::f32::consts::PI * fc2 / SR_F).sin()).clamp(0.01, 0.85);
        let h2 = glottal - f2_low - 0.25 * f2_band;
        f2_band += c2 * h2;
        f2_low += c2 * f2_band;

        // Smooth feline envelope (soft 'm' swell -> open vowel -> gentle taper)
        let env = smooth_env(u, 0.18, 0.42);
        let voice = (f1_band * 0.72 + f2_band * 0.42 + glottal * 0.16) * env;
        buf[i] = lp_warm.process(voice);
    }
    finalize_pcm(&buf, 0.48)
}

/// Synthesizes a grounded, low-key vocal murmur (subtle dry hum / breathy exertion,
/// never cartoonish or piercing) tailored to each champion's VoiceProfile.
fn synthesize_mumble(champ: ChampionId, intent: MumbleIntent) -> Vec<i16> {
    if champ == ChampionId::Sorora {
        return synthesize_cat_meow(intent);
    }
    let vp = voice_profile_for(champ);
    let dur = match intent {
        MumbleIntent::Move => 0.16,
        MumbleIntent::Cast => 0.13,
        MumbleIntent::Ult => 0.25,
        MumbleIntent::Death => 0.28,
    };
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut rng = Rng::new(
        0x51A7_0001
            ^ (champ as u32).wrapping_mul(7919)
            ^ (intent as u32).wrapping_mul(104729),
    );

    // Broad, warm vocal-tract formants (low Q avoids kazoo/whistle artifacts!)
    let open = match intent {
        MumbleIntent::Move => 0.88,
        MumbleIntent::Cast => 1.05,
        MumbleIntent::Ult => 1.10,
        MumbleIntent::Death => 0.82,
    };
    let mut f1 = Biquad::bandpass(vp.formants[0] * open, 2.6);
    let mut f2 = Biquad::bandpass(vp.formants[1] * open, 3.4);
    let mut f3 = Biquad::bandpass(vp.formants[2], 4.0);
    let mut chest_lp = Biquad::lowpass(vp.f0 * 2.6, 0.9);
    let mut breath_bp = Biquad::bandpass(1350.0, 1.4);
    let mut helm_f = Biquad::bandpass(720.0, 4.5);
    let mut lp_out = Biquad::lowpass(1850.0, 0.75);

    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR_F;
        let u = i as f32 / (n.max(1) as f32);

        // Restrained, natural pitch curves (no cartoon swoops or yodeling!)
        let (pitch_mult, env, breath_gain) = match intent {
            // Short, calm acknowledgement hum ("hm.")
            MumbleIntent::Move => {
                let p = 1.01 - 0.06 * u;
                let e = smooth_env(u, 0.16, 0.42);
                (p, e, 0.14)
            }
            // Tight, grounded martial breath/grunt ("hgh.")
            MumbleIntent::Cast => {
                let p = 1.04 - 0.09 * u;
                let e = smooth_env(u, 0.08, 0.50);
                (p, e, 0.34)
            }
            // Firm, weighty battle focus ("hrrrm.")
            MumbleIntent::Ult => {
                let p = 1.05 - 0.08 * u;
                let e = smooth_env(u, 0.10, 0.38);
                (p, e, 0.24)
            }
            // Short muted low exhale on death
            MumbleIntent::Death => {
                let p = 0.98 - 0.16 * u;
                let e = smooth_env(u, 0.12, 0.55);
                (p, e, 0.32)
            }
        };

        let vibrato = 1.0 + 0.004 * (TAU * 5.2 * t).sin();
        let freq = vp.f0 * pitch_mult * vibrato;
        phase = (phase + freq / SR_F).fract();

        // Soft, warm glottal wave (rounded triangle-sine blend instead of harsh sawtooth)
        let tri = 1.0 - 4.0 * (phase - 0.5).abs();
        let glottal = (TAU * phase).sin() * 0.55
            + tri * 0.35
            + (TAU * 2.0 * phase).sin() * 0.10;
        let air = breath_bp.process(rng.bipolar()) * (vp.breath + breath_gain);

        let voiced = chest_lp.process(glottal) * (0.95 - vp.nasal * 0.25)
            + f1.process(glottal) * (1.05 + vp.nasal * 0.20)
            + f2.process(glottal) * 0.55
            + f3.process(glottal) * 0.18
            + air;

        let mut sample = voiced * env;
        if vp.metallic > 0.0 {
            sample += helm_f.process(sample) * (vp.metallic * 0.45);
        }
        buf[i] = lp_out.process(sample);
    }

    if vp.crypt_echo > 0.0 {
        let delay = (0.026 * SR_F) as usize;
        for i in delay..n {
            buf[i] += buf[i - delay] * (vp.crypt_echo * 0.65);
        }
    }

    finalize_pcm(&buf, 0.58)
}

fn synthesize_sfx(id: SfxId) -> Vec<i16> {
    let mut rng = Rng::new(0x05A5_1337 ^ (id as u32 + 1).wrapping_mul(2654435761));
    match id {
        SfxId::UiClick => synth_stone_click(&mut rng, 580.0, 0.032, 0.36),
        SfxId::UiConfirm => synth_soft_chime(&[440.0, 554.37], 0.05, 0.18, 0.45),
        SfxId::UiCancel => synth_stone_click(&mut rng, 360.0, 0.045, 0.34),
        SfxId::MatchStart => synth_gong(&mut rng, 130.81, 0.68),
        SfxId::Victory => synth_soft_chime(&[392.0, 493.88, 587.33, 783.99], 0.085, 0.62, 0.60),
        SfxId::Defeat => synth_soft_chime(&[329.63, 293.66, 261.63, 220.0], 0.11, 0.62, 0.56),

        // Clean, calm, unmistakable competitive MOBA pings (no cartoon slide whistles!)
        SfxId::PingMissing => synth_soft_chime(&[659.25, 880.0], 0.085, 0.22, 0.58),
        SfxId::PingDanger => synth_ping_danger(),
        SfxId::PingOnMyWay => synth_soft_chime(&[523.25, 659.25, 783.99], 0.055, 0.24, 0.56),
        SfxId::PingAssist => synth_soft_chime(&[587.33, 880.0], 0.075, 0.26, 0.56),

        // Tactile, crisp LoL-style blade/weapon impacts + OSRS weight
        SfxId::HitMeleeWood => synth_blade_slash(&mut rng, 170.0, 2350.0, 0.105, 0.56),
        SfxId::HitMeleeHeavy => synth_blade_slash(&mut rng, 110.0, 1850.0, 0.145, 0.64),
        SfxId::HitArrow => synth_arrow_hit(&mut rng),
        SfxId::HitMagic => synth_magic_hit(&mut rng),
        SfxId::HitCrit => synth_crit_hit(&mut rng),
        SfxId::ShieldAbsorb => synth_damped_plate(&mut rng, 340.0, 620.0, 0.14, 0.48),
        SfxId::Heal => synth_soft_chime(&[523.25, 659.25, 987.77], 0.045, 0.26, 0.42),
        SfxId::RelicPickup => synth_soft_chime(&[440.0, 659.25, 880.0], 0.05, 0.38, 0.56),

        // Spells & projectiles (warm, tactile, zero harsh wind hiss)
        SfxId::BowRelease => synth_arrow_shot(&mut rng),
        SfxId::SpellWhoosh => synth_staff_wave(&mut rng),
        SfxId::SpellFrostVolley => synth_frost_volley(&mut rng),
        SfxId::SpellCrystalArrow => synth_crystal_arrow(&mut rng),
        SfxId::SpellSnareNet => synth_cord_snare(&mut rng),
        SfxId::SpellTempest => synth_heavy_thump(&mut rng, 145.0, 48.0, 0.22, 0.50),
        SfxId::SpellDash => synth_agile_dash(&mut rng),
        SfxId::SpellIronWall => synth_damped_plate(&mut rng, 260.0, 520.0, 0.28, 0.58),
        SfxId::SpellSeismicSlam => synth_seismic_slam(&mut rng),
        SfxId::SpellDragonKick => synth_dragon_kick(&mut rng),
        SfxId::WallSlam => synth_wall_slam(&mut rng),
        SfxId::TurretFire => synth_turret_fire(&mut rng),
        SfxId::StructureDestroy => synth_structure_crumble(&mut rng),
        SfxId::ChampionKill => synth_champion_kill(&mut rng),
        SfxId::MinionHit => synth_melee_impact(&mut rng, 210.0, 720.0, 0.065, 0.36),
        SfxId::CcStun => synth_damped_plate(&mut rng, 480.0, 760.0, 0.16, 0.44),
        SfxId::CcRoot => synth_melee_impact(&mut rng, 140.0, 620.0, 0.12, 0.48),
        SfxId::CcAirborne => synth_airborne_lift(&mut rng),
        SfxId::Footstep => synth_footstep(&mut rng),
        SfxId::BushRustle => synth_bush_rustle(&mut rng),
        SfxId::AmbientBird => synth_ambient_bird(&mut rng),
        SfxId::AmbientEmber => synth_ambient_ember(&mut rng),
        SfxId::TurretLockWarning => synth_turret_lock_warning(),
        SfxId::PlayerDeath => synth_player_death(),
        SfxId::PlayerRespawn => synth_player_respawn(),
        SfxId::RevolverShot => synth_revolver_shot(&mut rng),
        SfxId::SpellFireball => synth_fire_whoosh(&mut rng),
        SfxId::SpellFlameBurst => synth_flame_burst(&mut rng),
        SfxId::ConfettiPop => synth_confetti_pop(&mut rng),
    }
}

#[inline]
fn smooth_env(u: f32, attack: f32, release: f32) -> f32 {
    let a = if attack > 0.0 && u < attack {
        u / attack
    } else {
        1.0
    };
    let r = if release > 0.0 && u > (1.0 - release) {
        ((1.0 - u) / release).max(0.0)
    } else {
        1.0
    };
    a * r
}

fn finalize_pcm(buf: &[f32], peak_target: f32) -> Vec<i16> {
    let mut peak = 1e-6f32;
    for &s in buf {
        let a = s.abs();
        if a > peak {
            peak = a;
        }
    }
    let scale = (peak_target / peak).min(3.5);
    let mut out = Vec::with_capacity(buf.len());
    let fade = 56usize.min(buf.len() / 4);
    for (i, &s) in buf.iter().enumerate() {
        let mut v = (s * scale).tanh();
        if i < fade {
            v *= i as f32 / fade as f32;
        } else if i + fade >= buf.len() {
            v *= (buf.len() - 1 - i) as f32 / fade as f32;
        }
        out.push((v.clamp(-1.0, 1.0) * 32760.0) as i16);
    }
    out
}

fn synth_stone_click(rng: &mut Rng, freq: f32, dur: f32, peak: f32) -> Vec<i16> {
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut lp = Biquad::lowpass(freq * 1.8, 0.9);
    for i in 0..n {
        let t = i as f32 / SR_F;
        let env = (-t * 120.0).exp();
        let body = (TAU * freq * 0.45 * t).sin() * 0.45 + lp.process(rng.bipolar()) * 0.75;
        buf[i] = body * env;
    }
    finalize_pcm(&buf, peak)
}

fn synth_soft_chime(notes: &[f32], step_secs: f32, tail_secs: f32, peak: f32) -> Vec<i16> {
    let total = step_secs * (notes.len().saturating_sub(1) as f32) + tail_secs;
    let n = (total * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut lp = Biquad::lowpass(2600.0, 0.7);
    for (ni, &freq) in notes.iter().enumerate() {
        let start = (ni as f32 * step_secs * SR_F) as usize;
        for i in start..n {
            let t = (i - start) as f32 / SR_F;
            let env = (t / 0.010).min(1.0) * (-t * 8.5).exp();
            let tone = (TAU * freq * t).sin() * 0.80 + (TAU * freq * 2.0 * t).sin() * 0.16;
            buf[i] += tone * env;
        }
    }
    for s in &mut buf {
        *s = lp.process(*s);
    }
    finalize_pcm(&buf, peak)
}

fn synth_ping_danger() -> Vec<i16> {
    // Firm, warm double pulse (clear urgency without piercing alarm harshness)
    let dur = 0.28;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut lp = Biquad::lowpass(1900.0, 0.8);
    for &t0 in &[0.0f32, 0.115] {
        let start = (t0 * SR_F) as usize;
        let len = (0.095 * SR_F) as usize;
        for j in 0..len {
            let idx = start + j;
            if idx >= n {
                break;
            }
            let u = j as f32 / len as f32;
            let t = j as f32 / SR_F;
            let env = smooth_env(u, 0.08, 0.55);
            let s = (TAU * 587.33 * t).sin() * 0.65 + (TAU * 880.0 * t).sin() * 0.28;
            buf[idx] += s * env;
        }
    }
    for s in &mut buf {
        *s = lp.process(*s);
    }
    finalize_pcm(&buf, 0.60)
}

/// Crisp LoL-style blade / weapon slash impact:
/// sharp steel-cut transient + fast downward blade bite + grounded low body.
fn synth_blade_slash(
    rng: &mut Rng,
    body_hz: f32,
    edge_hz: f32,
    dur: f32,
    peak: f32,
) -> Vec<i16> {
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut bp_slice = Biquad::bandpass(edge_hz, 2.2);
    let mut hp_cut = Biquad::highpass(1200.0, 0.8);
    let mut lp_out = Biquad::lowpass(4200.0, 0.78);
    let mut phase = 0.0f32;
    let mut bite_phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR_F;
        // 1. Tight low impact body (weight)
        let f_body = body_hz * 0.55 + body_hz * 0.75 * (-t * 48.0).exp();
        phase += TAU * f_body / SR_F;
        let body = phase.sin() * (-t * 42.0).exp() * 0.55;
        // 2. Crisp downward metallic blade-bite (the "slash" cue)
        let f_bite = 340.0 + 780.0 * (-t * 58.0).exp();
        bite_phase += TAU * f_bite / SR_F;
        let bite = (bite_phase.sin() * 0.6 + (bite_phase * 2.0).sin() * 0.25)
            * (-t * 55.0).exp()
            * 0.48;
        // 3. Sharp high-frequency cut transient (first ~14ms)
        let slice = hp_cut.process(bp_slice.process(rng.bipolar())) * (-t * 115.0).exp() * 0.95;
        buf[i] = lp_out.process(body + bite + slice);
    }
    finalize_pcm(&buf, peak)
}

/// Crisp, dry organic impact (padded wood/leather thwack, used for minion hits & roots).
fn synth_melee_impact(
    rng: &mut Rng,
    body_hz: f32,
    snap_hz: f32,
    dur: f32,
    peak: f32,
) -> Vec<i16> {
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut bp = Biquad::bandpass(snap_hz, 1.3);
    let mut lp = Biquad::lowpass(2200.0, 0.75);
    for i in 0..n {
        let t = i as f32 / SR_F;
        let thump = (TAU * body_hz * t).sin() * (-t * 68.0).exp() * 0.75;
        let slap = bp.process(rng.bipolar()) * (-t * 95.0).exp() * 0.90;
        buf[i] = lp.process(thump + slap);
    }
    finalize_pcm(&buf, peak)
}

fn synth_heavy_thump(
    rng: &mut Rng,
    f_start: f32,
    f_end: f32,
    dur: f32,
    grit: f32,
) -> Vec<i16> {
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut lp = Biquad::lowpass(520.0, 0.9);
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR_F;
        let u = i as f32 / n as f32;
        let f = f_end + (f_start - f_end) * (-u * 10.0).exp();
        phase += TAU * f / SR_F;
        let body = (phase.sin() * 1.25).tanh() * (-t * 20.0).exp();
        let crunch = lp.process(rng.bipolar()) * (-t * 36.0).exp() * grit;
        buf[i] = body + crunch;
    }
    finalize_pcm(&buf, 0.68)
}

/// Ridiculously festive party-popper *POP!* + nasal buzzing party-horn ("espantasuegras" kazoo) + cheerful fanfare!
fn synth_confetti_pop(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.78;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut bp_pop = Biquad::bandpass(1650.0, 1.5);
    let mut bp_kazoo = Biquad::bandpass(1280.0, 2.4);
    let mut lp_out = Biquad::lowpass(5200.0, 0.78);
    let mut kazoo_phase = 0.0f32;
    let notes: [(f32, f32); 5] = [
        (0.02, 523.25),  // C5
        (0.07, 659.25),  // E5
        (0.12, 783.99),  // G5
        (0.17, 1046.50), // C6
        (0.23, 1318.51), // E6
    ];
    for i in 0..n {
        let t = i as f32 / SR_F;
        // Layer 1: crisp confetti cannon / party-popper cork POP!
        let pop_thump =
            (TAU * (260.0 - 150.0 * (t * 25.0).min(1.0)) * t).sin() * (-t * 52.0).exp() * 0.75;
        let pop_burst = bp_pop.process(rng.bipolar()) * (-t * 62.0).exp() * 0.85;

        // Layer 2: unmistakable buzzing paper party-horn ("espantasuegras" reed kazoo!)
        // Two playful honks: 0.05..0.34s and 0.40..0.70s!
        let kazoo_env = if (0.05..0.34).contains(&t) {
            smooth_env((t - 0.05) / 0.29, 0.12, 0.22)
        } else if (0.40..0.72).contains(&t) {
            smooth_env((t - 0.40) / 0.32, 0.12, 0.28) * 0.85
        } else {
            0.0
        };
        let f_reed = 415.0 + 75.0 * (t * 9.0).sin() + 18.0 * (TAU * 36.0 * t).sin();
        kazoo_phase += TAU * f_reed / SR_F;
        // Sawtooth-like buzz routed through nasal kazoo formant bandpass
        let saw = 2.0 * (kazoo_phase / TAU).fract() - 1.0;
        let buzz = (saw * 1.6).tanh();
        let kazoo = (bp_kazoo.process(buzz) * 1.4 + buzz * 0.22) * kazoo_env * 0.62;

        // Layer 3: sparkling celebratory confetti chime fanfare
        let mut chime = 0.0f32;
        for &(t0, freq) in &notes {
            if t >= t0 {
                let dt = t - t0;
                chime += ((TAU * freq * dt).sin() * 0.7 + (TAU * freq * 2.0 * dt).sin() * 0.25)
                    * (-dt * 8.5).exp()
                    * 0.24;
            }
        }
        buf[i] = lp_out.process(pop_thump + pop_burst + kazoo + chime);
    }
    finalize_pcm(&buf, 0.76)
}

/// Roaring fireball whoosh (warm low-mid flame body + crackling ember pops, Pyra AA/Q).
fn synth_fire_whoosh(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.20;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut lp_roar = Biquad::lowpass(620.0, 0.95);
    let mut bp_crackle = Biquad::bandpass(2400.0, 2.2);
    let mut lp_out = Biquad::lowpass(3600.0, 0.78);
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR_F;
        let u = i as f32 / n as f32;
        let noise = rng.bipolar();
        // Warm swelling flame roar (fwoosh!)
        let roar_env = smooth_env(u, 0.14, 0.72);
        let roar = (lp_roar.process(noise) * 1.8).tanh() * roar_env * 0.85;
        // Subtle sub-ignition puff
        let f = 78.0 + 115.0 * (-t * 24.0).exp();
        phase += TAU * f / SR_F;
        let puff = phase.sin() * (-t * 26.0).exp() * 0.38;
        // Sparse hot ember crackles
        let c = (-((t - 0.03) * 120.0).powi(2)).exp()
            + (-((t - 0.085) * 135.0).powi(2)).exp() * 0.8
            + (-((t - 0.14) * 110.0).powi(2)).exp() * 0.6;
        let crackle = bp_crackle.process(noise) * c * 0.65;
        buf[i] = lp_out.process(roar + puff + crackle);
    }
    finalize_pcm(&buf, 0.58)
}

/// Deep furnace flame pillar / pyroclasm eruption (heavy *FWOOMPH* + roaring blaze + hot sizzle, Pyra W/E/R).
fn synth_flame_burst(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.34;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut lp_roar = Biquad::lowpass(540.0, 1.05);
    let mut bp_blaze = Biquad::bandpass(1150.0, 1.1);
    let mut bp_sizzle = Biquad::bandpass(3200.0, 2.0);
    let mut lp_out = Biquad::lowpass(4200.0, 0.78);
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR_F;
        let u = i as f32 / n as f32;
        let noise = rng.bipolar();
        let f = 48.0 + 125.0 * (-t * 16.0).exp();
        phase += TAU * f / SR_F;
        let boom = (phase.sin() * 1.45).tanh() * (-t * 11.0).exp() * 0.62;
        let env = smooth_env(u, 0.08, 0.78);
        let roar = (lp_roar.process(noise) * 2.0).tanh() * env * 0.88;
        let blaze = bp_blaze.process(noise) * (-t * 9.5).exp() * 0.55;
        let sizzle = bp_sizzle.process(noise) * (-t * 16.0).exp() * 0.38;
        buf[i] = lp_out.process(boom + roar + blaze + sizzle);
    }
    finalize_pcm(&buf, 0.68)
}

/// Iconic Spaghetti Western revolver crack (hammer click + dry high-mid gunpowder whip + subtle canyon slapback).
fn synth_revolver_shot(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.21;
    let n = (dur * SR_F) as usize;
    let mut dry = vec![0.0f32; n];
    let mut bp_crack = Biquad::bandpass(2450.0, 1.45);
    let mut bp_body = Biquad::bandpass(780.0, 1.1);
    let mut lp_echo = Biquad::lowpass(1550.0, 0.78);
    let mut lp_out = Biquad::lowpass(4800.0, 0.75);
    let mut kick_phase = 0.0f32;
    let mut ric_phase = 0.0f32;

    for i in 0..n {
        let t = i as f32 / SR_F;
        let noise = rng.bipolar();

        // Layer 1: crisp metallic hammer-primer click (0..8ms)
        let hammer = (TAU * 3400.0 * t).sin() * (-t * 260.0).exp() * 0.26;

        // Layer 2: sharp dry gunpowder whip-crack (0..28ms)
        let crack = (bp_crack.process(noise) * 1.55).tanh() * (-t * 68.0).exp() * 0.92;

        // Layer 3: tight wooden/iron chamber kick (210 -> 72 Hz)
        let f_kick = 72.0 + 165.0 * (-t * 62.0).exp();
        kick_phase += TAU * f_kick / SR_F;
        let kick = (kick_phase.sin() * 1.3).tanh() * (-t * 36.0).exp() * 0.48
            + bp_body.process(noise) * (-t * 48.0).exp() * 0.36;

        // Layer 4: whisper-subtle Western steel ring / canyon twang tail
        let f_ric = 840.0 + 780.0 * (-t * 22.0).exp();
        ric_phase += TAU * f_ric / SR_F;
        let ring = ric_phase.sin() * (t / 0.012).min(1.0) * (-t * 28.0).exp() * 0.08;

        dry[i] = hammer + crack + kick + ring;
    }

    // Subtle 42ms desert canyon slapback echo (warm low-passed reflection for authentic Western space!)
    let delay = (0.042 * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    for i in 0..n {
        let echo = if i >= delay {
            lp_echo.process(dry[i - delay]) * 0.30
        } else {
            0.0
        };
        buf[i] = lp_out.process(dry[i] + echo);
    }
    finalize_pcm(&buf, 0.64)
}

/// Crisp LoL/OSRS arrow shot ("flechazo"):
/// 1. Tight 14ms bowstring release snap (dry wood/string transient, zero guitar twang)
/// 2. Aerodynamic feathered arrow *thwip/whiz* (downward-sweeping resonant bandpass noise 3900 -> 1350 Hz)
/// 3. Subtle frost crystal edge glint so Kitena's arrows feel razor-sharp and satisfying.
fn synth_arrow_shot(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.135;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut snap_phase = 0.0f32;
    let mut bp_snap = Biquad::bandpass(1900.0, 1.8);
    let mut lp_out = Biquad::lowpass(4600.0, 0.75);
    // One-pole state-variable bandpass for smooth downward arrow-whiz sweep
    let mut svf_low = 0.0f32;
    let mut svf_band = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR_F;
        let u = i as f32 / n as f32;

        // Layer 1: tight dry bowstring release thump + crisp string snap (0..18ms)
        let f_snap = 105.0 + 210.0 * (-t * 140.0).exp();
        snap_phase += TAU * f_snap / SR_F;
        let bow_thump = snap_phase.sin() * (-t * 95.0).exp() * 0.42;
        let string_click = bp_snap.process(rng.bipolar()) * (-t * 175.0).exp() * 0.55;

        // Layer 2: sweeping aerodynamic arrow flight *fwwip* (3900 -> 1350 Hz)
        let fc = 1350.0 + 2550.0 * (-t * 24.0).exp();
        let f_coeff = (2.0 * (std::f32::consts::PI * fc / SR_F).sin()).clamp(0.01, 0.85);
        let q_inv = 0.42; // focused whistle without harsh ringing
        let noise = rng.bipolar();
        let high = noise - svf_low - q_inv * svf_band;
        svf_band += f_coeff * high;
        svf_low += f_coeff * svf_band;
        let whiz_env = (u / 0.09).min(1.0) * (-t * 26.0).exp();
        let arrow_whiz = svf_band * whiz_env * 0.92;

        // Layer 3: chilly frost-crystal edge glint
        let frost = ((TAU * 2960.0 * t).sin() * 0.6 + (TAU * 4440.0 * t).sin() * 0.4)
            * (-t * 42.0).exp()
            * 0.14;

        buf[i] = lp_out.process(bow_thump + string_click + arrow_whiz + frost);
    }
    finalize_pcm(&buf, 0.58)
}

fn synth_arrow_hit(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.085;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut bp = Biquad::bandpass(1350.0, 1.6);
    let mut lp = Biquad::lowpass(2400.0, 0.8);
    for i in 0..n {
        let t = i as f32 / SR_F;
        let thud = (TAU * 165.0 * t).sin() * (-t * 72.0).exp() * 0.65;
        let snap = bp.process(rng.bipolar()) * (-t * 110.0).exp() * 0.85;
        buf[i] = lp.process(thud + snap);
    }
    finalize_pcm(&buf, 0.54)
}

fn synth_magic_hit(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.14;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut bp = Biquad::bandpass(1650.0, 2.2);
    let mut lp = Biquad::lowpass(2600.0, 0.8);
    for i in 0..n {
        let t = i as f32 / SR_F;
        let tone = (TAU * 480.0 * t).sin() * 0.50 + (TAU * 720.0 * t).sin() * 0.25;
        let crackle = bp.process(rng.bipolar()) * 0.70;
        buf[i] = lp.process((tone + crackle) * (-t * 28.0).exp());
    }
    finalize_pcm(&buf, 0.54)
}

fn synth_crit_hit(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.16;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut bp = Biquad::bandpass(1750.0, 1.5);
    let mut lp = Biquad::lowpass(2800.0, 0.8);
    for i in 0..n {
        let t = i as f32 / SR_F;
        let punch = (TAU * (120.0 * (-t * 14.0).exp() + 52.0) * t).sin() * (-t * 28.0).exp();
        let edge = (TAU * 880.0 * t).sin() * (-t * 24.0).exp() * 0.30;
        let crack = bp.process(rng.bipolar()) * (-t * 68.0).exp() * 0.80;
        buf[i] = lp.process(punch * 0.80 + edge + crack);
    }
    finalize_pcm(&buf, 0.66)
}

/// Tempered Runite steel / armor knock (warm, damped, zero tin-can clanging).
fn synth_damped_plate(
    rng: &mut Rng,
    f1: f32,
    f2: f32,
    dur: f32,
    peak: f32,
) -> Vec<i16> {
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut bp = Biquad::bandpass(1200.0, 1.5);
    let mut lp = Biquad::lowpass(2100.0, 0.75);
    for i in 0..n {
        let t = i as f32 / SR_F;
        let ring = (TAU * f1 * t).sin() * (-t * 14.0).exp() * 0.60
            + (TAU * f2 * t).sin() * (-t * 20.0).exp() * 0.32;
        let strike = bp.process(rng.bipolar()) * (-t * 85.0).exp() * 0.55;
        buf[i] = lp.process(ring + strike);
    }
    finalize_pcm(&buf, peak)
}

/// Agile martial dash / Safeguard step (warm wooden-step + soft protective harmonic lift, zero wind hiss).
fn synth_agile_dash(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.15;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut lp_step = Biquad::lowpass(640.0, 0.8);
    let mut lp_out = Biquad::lowpass(1450.0, 0.75);
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR_F;
        let u = i as f32 / n as f32;
        let f = 155.0 + 135.0 * (1.0 - (-u * 6.0).exp());
        phase += TAU * f / SR_F;
        let glide = phase.sin() * smooth_env(u, 0.12, 0.62) * 0.58;
        let ward_chime = (TAU * 392.0 * t).sin() * (-t * 20.0).exp() * 0.26
            + (TAU * 587.33 * t).sin() * (-t * 28.0).exp() * 0.14;
        let step = lp_step.process(rng.bipolar()) * (-t * 68.0).exp() * 0.45;
        buf[i] = lp_out.process(glide + ward_chime + step);
    }
    finalize_pcm(&buf, 0.46)
}

/// OSRS JagFX-meets-LoL Sonic Ki Wave (Mongo Q1):
/// 1. Crisp 12ms martial palm/staff release transient (instant readability)
/// 2. Punchy downward sub-thump (145 -> 58 Hz, LoL weight)
/// 3. Clean downward OSRS-style ki glide (540 -> 285 Hz) + airy harmonic fifth tail (zero cuica wobble!)
fn synth_staff_wave(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.19;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut bp_snap = Biquad::bandpass(1750.0, 1.8);
    let mut lp_out = Biquad::lowpass(2700.0, 0.78);
    let mut sub_phase = 0.0f32;
    let mut ki_phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR_F;
        // Layer 1: crisp attack snap
        let snap = bp_snap.process(rng.bipolar()) * (-t * 150.0).exp() * 0.70;
        // Layer 2: tight downward sub-punch
        let f_sub = 58.0 + 88.0 * (-t * 32.0).exp();
        sub_phase += TAU * f_sub / SR_F;
        let sub = sub_phase.sin() * (-t * 26.0).exp() * 0.62;
        // Layer 3: OSRS JagFX downward resonant ki sweep + clean harmonic fifth shimmer
        let f_ki = 285.0 + 255.0 * (-t * 24.0).exp();
        ki_phase += TAU * f_ki / SR_F;
        let ki_tri = (ki_phase * 0.5 / std::f32::consts::PI).fract();
        let tri = 1.0 - 4.0 * (ki_tri - 0.5).abs();
        let ki_body = (ki_phase.sin() * 0.65 + tri * 0.35) * (-t * 17.0).exp() * 0.42;
        let shimmer = ((TAU * 587.33 * t).sin() * 0.18 + (TAU * 880.0 * t).sin() * 0.11)
            * (t / 0.008).min(1.0)
            * (-t * 15.0).exp();

        buf[i] = lp_out.process(snap + sub + ki_body + shimmer);
    }
    finalize_pcm(&buf, 0.54)
}

/// Taut cord / snare net release (crisp plucked twine + soft wooden flick).
fn synth_cord_snare(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.14;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut lp_snap = Biquad::lowpass(1100.0, 0.9);
    let mut lp_out = Biquad::lowpass(2000.0, 0.75);
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR_F;
        let f = 260.0 + 180.0 * (-t * 28.0).exp();
        phase += TAU * f / SR_F;
        let pluck = phase.sin() * (-t * 24.0).exp() * 0.65;
        let clack = lp_snap.process(rng.bipolar()) * (-t * 72.0).exp() * 0.42;
        buf[i] = lp_out.process(pluck + clack);
    }
    finalize_pcm(&buf, 0.48)
}

/// Soft upward hollow knock for airborne CC (warm, zero harsh wind rush).
fn synth_airborne_lift(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.16;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut lp = Biquad::lowpass(950.0, 0.8);
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR_F;
        let u = i as f32 / n as f32;
        let f = 92.0 + 150.0 * u;
        phase += TAU * f / SR_F;
        let lift = phase.sin() * smooth_env(u, 0.12, 0.55) * 0.78;
        let thud = lp.process(rng.bipolar()) * (-t * 50.0).exp() * 0.35;
        buf[i] = lift + thud;
    }
    finalize_pcm(&buf, 0.48)
}

/// Procedural glacial wind & crystalline frost volley ("fsssss" helado, Kitena W):
/// 1. Resonant sweeping bandpass frost-wind gust (1600 -> 4300 -> 2000 Hz) for biting cold air
/// 2. High-passed icy air shimmer (> 2.4 kHz)
/// 3. 7 staggered micro-crystal sparkles (glassy inharmonic glints matching the 7 frost arrows)
/// 4. Subtle sub-air launch weight + crisp brittle ice snaps.
fn synth_frost_volley(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.28;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut hp_clean = Biquad::highpass(1200.0, 0.72);
    let mut hp_air = Biquad::highpass(3200.0, 0.80);
    let mut lp_out = Biquad::lowpass(6200.0, 0.75);
    let mut svf_low = 0.0f32;
    let mut svf_band = 0.0f32;
    let mut sub_phase = 0.0f32;

    // 7 staggered crystalline micro-sparkles (time offset, frequency)
    let sparkles: [(f32, f32); 7] = [
        (0.004, 3120.0),
        (0.018, 4280.0),
        (0.032, 3640.0),
        (0.048, 4920.0),
        (0.064, 3420.0),
        (0.082, 4610.0),
        (0.102, 3980.0),
    ];

    for i in 0..n {
        let t = i as f32 / SR_F;
        let u = i as f32 / n as f32;
        let raw_n = rng.bipolar();

        // Layer 1: biting hollow frost wind ("fssss") — sweeping resonant bandpass
        let clean_n = hp_clean.process(raw_n);
        let sweep = (u * std::f32::consts::PI).sin(); // rises fast then cools down
        let fc = 1750.0 + 2550.0 * sweep;
        let f_coeff = (2.0 * (std::f32::consts::PI * fc / SR_F).sin()).clamp(0.02, 0.88);
        let high = clean_n - svf_low - 0.30 * svf_band;
        svf_band += f_coeff * high;
        svf_low += f_coeff * svf_band;
        let wind_env = smooth_env(u, 0.07, 0.72);
        let frost_wind = svf_band * wind_env * 0.95;

        // Layer 2: crisp high icy air sheen
        let icy_air = hp_air.process(raw_n) * wind_env * 0.32;

        // Layer 3: 7 staggered glassy ice-crystal micro-glints (fast 20ms decay each)
        let mut crystal = 0.0f32;
        for &(t0, freq) in &sparkles {
            if t >= t0 {
                let dt = t - t0;
                if dt < 0.075 {
                    crystal += (TAU * freq * dt).sin() * (-dt * 52.0).exp() * 0.16;
                }
            }
        }

        // Layer 4: subtle sub-air launch weight (keeps it punchy, never thin)
        let f_sub = 62.0 + 85.0 * (-t * 28.0).exp();
        sub_phase += TAU * f_sub / SR_F;
        let sub = sub_phase.sin() * (-t * 24.0).exp() * 0.28;

        buf[i] = lp_out.process(frost_wind + icy_air + crystal) + sub;
    }
    finalize_pcm(&buf, 0.56)
}

/// Feather-light stone/earth footstep tap for grounded movement feel.
fn synth_footstep(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.055;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut lp = Biquad::lowpass(580.0, 0.85);
    for i in 0..n {
        let t = i as f32 / SR_F;
        let tap = (TAU * 135.0 * t).sin() * (-t * 95.0).exp() * 0.55;
        let grit = lp.process(rng.bipolar()) * (-t * 115.0).exp() * 0.75;
        buf[i] = tap + grit;
    }
    finalize_pcm(&buf, 0.34)
}

/// Procedural foliage rustle using Velvet Noise (sparse random ±1 impulses, Välimäki et al.)
/// routed through dual papery leaf-baffle bandpass resonators (3.1 kHz + 5.2 kHz) and a 1.1 kHz
/// highpass to eliminate muddy "TV static / wind" rumble.
fn synth_bush_rustle(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.22;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut hp_clean = Biquad::highpass(1150.0, 0.75);
    let mut bp_leaf1 = Biquad::bandpass(2850.0, 2.4);
    let mut bp_leaf2 = Biquad::bandpass(4300.0, 2.8);
    let mut lp_soft = Biquad::lowpass(4800.0, 0.75);

    // Velvet noise grid: sparse impulses (~750 pulses/sec at peak) rather than dense white noise
    let grid_step = 58usize; // ~760 slots/sec at 44.1 kHz
    let mut next_pulse = 12usize;
    let mut grain_amp = 0.0f32;

    for i in 0..n {
        let u = i as f32 / n as f32;
        let env = smooth_env(u, 0.22, 0.55);

        // Emit a sparse velvet impulse with random timing jitter & polarity inside each grid slot
        let mut imp = 0.0f32;
        if i == next_pulse {
            if rng.next_f32() < (0.35 + 0.60 * env) {
                let sign = if rng.next_f32() < 0.5 { 1.0 } else { -1.0 };
                grain_amp = sign * rng.range(0.45, 1.0);
                imp = grain_amp;
            }
            let slot_base = ((i / grid_step) + 1) * grid_step;
            next_pulse = slot_base + (rng.next_f32() * (grid_step as f32 * 0.85)) as usize;
        } else {
            // Tiny 2.5ms micro-grain decay tail per leaf contact
            grain_amp *= 0.962;
            imp = grain_amp * 0.18;
        }

        let crisp = bp_leaf1.process(imp) * 0.85 + bp_leaf2.process(imp) * 0.35;
        buf[i] = lp_soft.process(hp_clean.process(crisp)) * env;
    }
    finalize_pcm(&buf, 0.30)
}

/// Soft distant woodland bird two-note chirp (subtle living-world accent on Blue valley side).
fn synth_ambient_bird(_rng: &mut Rng) -> Vec<i16> {
    let dur = 0.34;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut lp = Biquad::lowpass(2900.0, 0.8);
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR_F;
        let (f, env) = if t < 0.11 {
            let u = t / 0.11;
            (1760.0 + 360.0 * u, smooth_env(u, 0.25, 0.45))
        } else if t > 0.16 && t < 0.31 {
            let u = (t - 0.16) / 0.15;
            (2180.0 - 260.0 * u, smooth_env(u, 0.20, 0.55) * 0.85)
        } else {
            (1800.0, 0.0)
        };
        phase += TAU * f / SR_F;
        buf[i] = lp.process(phase.sin() * env);
    }
    finalize_pcm(&buf, 0.32)
}

/// Subtle warm brazier / hearth ember crackle (distant living-world accent on Red side).
fn synth_ambient_ember(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.24;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut bp = Biquad::bandpass(1400.0, 1.8);
    let mut lp = Biquad::lowpass(2100.0, 0.8);
    for i in 0..n {
        let t = i as f32 / SR_F;
        let c1 = (-((t - 0.04) * 95.0).powi(2)).exp();
        let c2 = (-((t - 0.13) * 110.0).powi(2)).exp() * 0.75;
        let c3 = (-((t - 0.19) * 85.0).powi(2)).exp() * 0.55;
        let crackle = bp.process(rng.bipolar()) * (c1 + c2 + c3);
        buf[i] = lp.process(crackle);
    }
    finalize_pcm(&buf, 0.34)
}

/// Seamless 4-second warm, heavily low-passed river murmur (zero harsh high-frequency hiss).
fn synth_river_ambience() -> Vec<i16> {
    let dur = 4.0;
    let n = (dur * SR_F) as usize;
    let mut rng = Rng::new(0xA1B2_C3D4);
    let mut raw = vec![0.0f32; n];
    let mut brown = 0.0f32;
    let mut lp_warm = Biquad::lowpass(460.0, 0.72);
    let mut bp_babble = Biquad::bandpass(620.0, 1.1);
    for i in 0..n {
        let t = i as f32 / SR_F;
        // Soft brownian water body + gentle slow harmonic ripple modulation (periodic at 4.0s!)
        brown = (brown + rng.bipolar() * 0.08).clamp(-1.0, 1.0) * 0.985;
        let lfo1 = 0.78 + 0.22 * (TAU * 0.25 * t).sin();
        let lfo2 = 0.82 + 0.18 * (TAU * 0.50 * t + 1.3).cos();
        let body = lp_warm.process(brown) * lfo1 * 1.25;
        let babble = bp_babble.process(rng.bipolar()) * lfo2 * 0.14;
        raw[i] = body + babble;
    }
    // Seamless 0.35s crossfade wrap so looping has zero click or seam
    let xfade = (0.35 * SR_F) as usize;
    let mut buf = vec![0.0f32; n - xfade];
    let len = buf.len();
    for i in 0..len {
        buf[i] = raw[i];
    }
    for i in 0..xfade {
        let w = i as f32 / xfade as f32;
        buf[i] = buf[i] * w + raw[len + i] * (1.0 - w);
    }
    finalize_pcm(&buf, 0.42)
}

fn synth_crystal_arrow(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.32;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut lp = Biquad::lowpass(4200.0, 0.78);
    let mut svf_low = 0.0f32;
    let mut svf_band = 0.0f32;
    let mut sub_phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR_F;
        let u = i as f32 / n as f32;
        // Heavy glacial bowstring release + sweeping ice-arrow whoosh (3000 -> 850 Hz)
        let f_sub = 64.0 + 110.0 * (-t * 26.0).exp();
        sub_phase += TAU * f_sub / SR_F;
        let sub = sub_phase.sin() * (-t * 16.0).exp() * 0.52;

        let fc = 850.0 + 2150.0 * (-t * 11.0).exp();
        let f_coeff = (2.0 * (std::f32::consts::PI * fc / SR_F).sin()).clamp(0.01, 0.82);
        let noise = rng.bipolar();
        let high = noise - svf_low - 0.38 * svf_band;
        svf_band += f_coeff * high;
        svf_low += f_coeff * svf_band;
        let whoosh = svf_band * (u / 0.07).min(1.0) * (-t * 10.5).exp() * 0.78;

        let crystal = (TAU * 1046.5 * t).sin() * (-t * 12.0).exp() * 0.24
            + (TAU * 1568.0 * t).sin() * (-t * 16.0).exp() * 0.16;
        buf[i] = lp.process(sub + whoosh + crystal);
    }
    finalize_pcm(&buf, 0.64)
}

fn synth_seismic_slam(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.38;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut lp = Biquad::lowpass(360.0, 0.9);
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR_F;
        let f = 36.0 + 95.0 * (-t * 14.0).exp();
        phase += TAU * f / SR_F;
        let quake = (phase.sin() * 1.4).tanh() * (-t * 8.0).exp();
        let rumble = lp.process(rng.bipolar()) * (-t * 10.0).exp() * 0.85;
        buf[i] = quake + rumble;
    }
    finalize_pcm(&buf, 0.72)
}

fn synth_dragon_kick(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.24;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut bp = Biquad::bandpass(820.0, 1.3);
    let mut lp = Biquad::lowpass(2100.0, 0.8);
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR_F;
        let f = 48.0 + 135.0 * (-t * 22.0).exp();
        phase += TAU * f / SR_F;
        let boom = (phase.sin() * 1.4).tanh() * (-t * 14.0).exp();
        let whip = bp.process(rng.bipolar()) * (-t * 36.0).exp() * 0.85;
        buf[i] = lp.process(boom + whip);
    }
    finalize_pcm(&buf, 0.70)
}

fn synth_wall_slam(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.28;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut bp = Biquad::bandpass(1100.0, 1.2);
    let mut lp = Biquad::lowpass(280.0, 0.9);
    for i in 0..n {
        let t = i as f32 / SR_F;
        let hit1 = (TAU * 64.0 * t).sin() * (-t * 18.0).exp();
        let hit2 = if t > 0.042 {
            let t2 = t - 0.042;
            (TAU * 48.0 * t2).sin() * (-t2 * 16.0).exp() * 0.80
        } else {
            0.0
        };
        let gravel = bp.process(rng.bipolar()) * (-t * 28.0).exp() * 0.55
            + lp.process(rng.bipolar()) * (-t * 16.0).exp() * 0.70;
        buf[i] = hit1 + hit2 + gravel;
    }
    finalize_pcm(&buf, 0.72)
}

/// Urgent LoL-style turret arcane-blast shot (sharp energy discharge + warning bite + heavy pulse;
/// climbs sharply in pitch with turret Warming Up heat 0..3 so tanking feels unmistakably dangerous!).
fn synth_turret_fire(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.24;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut bp_zap = Biquad::bandpass(2200.0, 2.2);
    let mut lp_out = Biquad::lowpass(3600.0, 0.8);
    let mut sub_phase = 0.0f32;
    let mut beam_phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / SR_F;
        // 1. Sharp arcane-crystal crack & warning ping at launch
        let crack = bp_zap.process(rng.bipolar()) * (-t * 82.0).exp() * 0.75;
        // 2. Urgent downward arcane beam sweep (sounds like an energy cannon, not a drum!)
        let f_beam = 520.0 + 460.0 * (-t * 26.0).exp();
        beam_phase += TAU * f_beam / SR_F;
        let beam = (beam_phase.sin() * 0.58 + (beam_phase * 1.5).sin() * 0.30)
            * (-t * 16.0).exp()
            * 0.58;
        // 3. Heavy low-end cannon punch
        let f_sub = 66.0 + 96.0 * (-t * 28.0).exp();
        sub_phase += TAU * f_sub / SR_F;
        let punch = (sub_phase.sin() * 1.2).tanh() * (-t * 18.0).exp() * 0.65;

        buf[i] = lp_out.process(crack + beam + punch);
    }
    finalize_pcm(&buf, 0.66)
}

/// Tense, ominous LoL-style turret aggro lock-on warning ("you are out of position!"):
/// dry dissonant tritone pulse (F#4 + C5) with gritty metallic edge & downward tension.
fn synth_turret_lock_warning() -> Vec<i16> {
    let dur = 0.25;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut lp = Biquad::lowpass(2100.0, 1.0);
    // Two tight, urgent pulses with slight downward dread on the second hit
    const PULSES: [(f32, f32, f32); 2] = [(0.0, 0.085, 370.0), (0.100, 0.135, 349.23)];
    for &(t0, len, f_base) in &PULSES {
        let start = (t0 * SR_F) as usize;
        let count = (len * SR_F) as usize;
        for j in 0..count {
            let idx = start + j;
            if idx >= n {
                break;
            }
            let t = j as f32 / SR_F;
            let u = j as f32 / count as f32;
            let env = smooth_env(u, 0.05, 0.50);
            // Tritone (sqrt(2) ~= 1.414) + tight dissonant beating for instant danger reflex
            let p1 = (TAU * f_base * t).sin();
            let p2 = (TAU * (f_base * 1.4142) * t).sin();
            let p3 = (TAU * (f_base * 2.04) * t).sin();
            let gritty = ((p1 * 0.70 + p2 * 0.55 + p3 * 0.28) * 1.55).tanh();
            buf[idx] += gritty * env;
        }
    }
    for s in &mut buf {
        *s = lp.process(*s);
    }
    finalize_pcm(&buf, 0.58)
}

/// Bright, crisp, metallic kill-confirm flourish (steel ring + high ascending E6 chime).
fn synth_champion_kill(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.54;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut bp_clash = Biquad::bandpass(3200.0, 2.2);
    let mut lp_bright = Biquad::lowpass(5600.0, 0.78);
    // Crisp high metallic triad: E5 -> B5 -> E6 with inharmonic steel bell partial (2.756x)
    const HITS: [(f32, f32, f32); 3] = [
        (0.000, 659.25, 0.55),
        (0.048, 987.77, 0.72),
        (0.098, 1318.51, 1.00),
    ];
    for &(t0, freq, amp) in &HITS {
        let start = (t0 * SR_F) as usize;
        for i in start..n {
            let t = (i - start) as f32 / SR_F;
            let attack = (t / 0.004).min(1.0);
            let fund = (TAU * freq * t).sin() * (-t * 6.5).exp() * 0.62;
            let oct = (TAU * (freq * 2.0) * t).sin() * (-t * 10.5).exp() * 0.28;
            let steel = (TAU * (freq * 2.756) * t).sin() * (-t * 15.0).exp() * 0.22;
            buf[i] += (fund + oct + steel) * attack * amp;
        }
    }
    // Initial crisp steel-shing transient at t = 0
    for i in 0..n {
        let t = i as f32 / SR_F;
        let shing = bp_clash.process(rng.bipolar()) * (-t * 95.0).exp() * 0.55;
        buf[i] = lp_bright.process(buf[i] + shing);
    }
    finalize_pcm(&buf, 0.68)
}

/// Heavy, ominous descending doom toll when the local player dies (same gritty-tritone DNA as turret warning).
fn synth_player_death() -> Vec<i16> {
    let dur = 0.62;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut lp = Biquad::lowpass(1450.0, 0.9);
    let mut sub_phase = 0.0f32;
    // Two heavy descending beats: A3 (220 Hz) -> Eb3 (155.56 Hz, dark tritone drop)
    const NOTES: [(f32, f32, f32); 2] = [(0.0, 0.22, 220.0), (0.145, 0.46, 155.56)];
    for &(t0, len, f_base) in &NOTES {
        let start = (t0 * SR_F) as usize;
        let count = (len * SR_F) as usize;
        for j in 0..count {
            let idx = start + j;
            if idx >= n {
                break;
            }
            let t = j as f32 / SR_F;
            let u = j as f32 / count as f32;
            let env = smooth_env(u, 0.04, 0.65) * (-t * 3.8).exp();
            let p1 = (TAU * f_base * t).sin();
            let p2 = (TAU * (f_base * 1.4142) * t).sin(); // tense tritone harmonic
            let p3 = (TAU * (f_base * 0.5) * t).sin();    // deep sub octave
            let gritty = ((p1 * 0.58 + p2 * 0.34 + p3 * 0.48) * 1.5).tanh();
            buf[idx] += gritty * env;
        }
    }
    for i in 0..n {
        let t = i as f32 / SR_F;
        let f_sub = 46.0 + 72.0 * (-t * 14.0).exp();
        sub_phase += TAU * f_sub / SR_F;
        let thud = sub_phase.sin() * (-t * 9.5).exp() * 0.42;
        buf[i] = lp.process(buf[i] + thud);
    }
    finalize_pcm(&buf, 0.62)
}

/// Angelic, reverent choral "oooohhh" swell (C-major choir + /o/ vowel formants + cathedral echo)
/// played when the local player respawns at the fountain.
fn synth_player_respawn() -> Vec<i16> {
    let dur = 0.96;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    // Parallel vocal-tract formants tuned to a warm sacred "/o/" ("oooohhh") vowel
    let mut f1 = Biquad::bandpass(460.0, 4.0);
    let mut f2 = Biquad::bandpass(880.0, 4.6);
    let mut f3 = Biquad::bandpass(2450.0, 5.2);
    let mut lp_warm = Biquad::lowpass(2750.0, 0.75);

    // 5-voice sacred choir triad (C3, G3, C4, E4, G4) with gentle organic detune
    const VOICES: [(f32, f32, f32); 5] = [
        (130.81, 0.42, 0.0),
        (196.00, 0.52, 0.9),
        (261.63, 0.68, 1.8),
        (329.63, 0.62, 2.7),
        (392.00, 0.40, 3.6),
    ];
    let mut phases = [0.0f32; 5];

    for i in 0..n {
        let t = i as f32 / SR_F;
        let u = i as f32 / n as f32;
        let env = smooth_env(u, 0.24, 0.56);

        let mut glottal_sum = 0.0f32;
        for (vi, &(freq, amp, ph_off)) in VOICES.iter().enumerate() {
            let vib = 1.0 + 0.0055 * (TAU * (4.6 + vi as f32 * 0.25) * t + ph_off).sin();
            phases[vi] = (phases[vi] + (freq * vib) / SR_F).fract();
            let p = phases[vi];
            // Rich warm vocal pulse (rounded saw + fundamental + 2nd harmonic)
            let saw = (p * 2.0 - 1.0) * 0.40;
            let sine = (TAU * p).sin() * 0.45 + (TAU * 2.0 * p).sin() * 0.22;
            glottal_sum += (saw + sine) * amp;
        }

        let choir = f1.process(glottal_sum) * 1.15
            + f2.process(glottal_sum) * 0.78
            + f3.process(glottal_sum) * 0.24
            + glottal_sum * 0.16;

        buf[i] = lp_warm.process(choir * env);
    }

    // Subtle cathedral slapback reverb tail (44 ms + 92 ms)
    let d1 = (0.044 * SR_F) as usize;
    let d2 = (0.092 * SR_F) as usize;
    for i in d2..n {
        buf[i] += buf[i - d1] * 0.28 + buf[i - d2] * 0.16;
    }

    finalize_pcm(&buf, 0.58)
}

fn synth_structure_crumble(rng: &mut Rng) -> Vec<i16> {
    let dur = 0.68;
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut lp = Biquad::lowpass(280.0, 0.85);
    let mut bp = Biquad::bandpass(820.0, 1.3);
    for i in 0..n {
        let t = i as f32 / SR_F;
        let u = i as f32 / n as f32;
        let boom = (TAU * (42.0 + 36.0 * (-t * 8.0).exp()) * t).sin() * (-t * 5.0).exp();
        let rumble = lp.process(rng.bipolar()) * (-t * 4.5).exp() * 1.05;
        let debris = bp.process(rng.bipolar())
            * (0.4 + 0.6 * (TAU * 8.0 * t).sin().abs())
            * smooth_env(u, 0.05, 0.55)
            * 0.42;
        buf[i] = boom + rumble + debris;
    }
    finalize_pcm(&buf, 0.72)
}

fn synth_gong(rng: &mut Rng, f0: f32, dur: f32) -> Vec<i16> {
    let n = (dur * SR_F) as usize;
    let mut buf = vec![0.0f32; n];
    let mut lp = Biquad::lowpass(1400.0, 0.8);
    for i in 0..n {
        let t = i as f32 / SR_F;
        let partials = (TAU * f0 * t).sin() * (-t * 3.8).exp() * 0.65
            + (TAU * (f0 * 1.50) * t).sin() * (-t * 5.0).exp() * 0.35
            + (TAU * (f0 * 2.00) * t).sin() * (-t * 7.2).exp() * 0.20;
        let mallet = lp.process(rng.bipolar()) * (-t * 55.0).exp() * 0.28;
        buf[i] = partials + mallet;
    }
    finalize_pcm(&buf, 0.62)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_synthesized_sfx_are_valid_non_silent_pcm() {
        for &id in &SfxId::ALL {
            let pcm = synthesize_sfx(id);
            assert!(
                pcm.len() >= 1000,
                "SFX {id:?} too short: {} samples",
                pcm.len()
            );
            let max_abs = pcm.iter().map(|&s| (s as i32).abs()).max().unwrap_or(0);
            assert!(
                max_abs > 5000 && max_abs <= 32767,
                "SFX {id:?} unexpected peak amplitude {max_abs}"
            );
        }
    }

    #[test]
    fn all_champion_mumbles_are_valid_non_silent_pcm() {
        for &champ in &ChampionId::ALL {
            for &intent in &MumbleIntent::ALL {
                let pcm = synthesize_mumble(champ, intent);
                assert!(
                    pcm.len() >= 4000,
                    "Mumble {champ:?}/{intent:?} too short: {} samples",
                    pcm.len()
                );
                let max_abs = pcm.iter().map(|&s| (s as i32).abs()).max().unwrap_or(0);
                assert!(
                    max_abs > 5000 && max_abs <= 32767,
                    "Mumble {champ:?}/{intent:?} unexpected peak amplitude {max_abs}"
                );
            }
        }
    }
}
