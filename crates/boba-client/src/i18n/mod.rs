pub mod en;
pub mod es;

use boba_protocol::PingKind;
use boba_sim::{ChampionId, StatusFlags, UnitKind};

/// Supported UI languages. Add a new variant + locale file and the compiler guarantees
/// every string in the entire game is localized with zero missing keys at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    En,
    Es,
}

impl Language {
    pub const ALL: &'static [Language] = &[Language::En, Language::Es];

    pub fn code(self) -> &'static str {
        match self {
            Language::En => "en",
            Language::Es => "es",
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            Language::En => "EN",
            Language::Es => "ES",
        }
    }

    pub fn native_name(self) -> &'static str {
        match self {
            Language::En => "English",
            Language::Es => "Español",
        }
    }

    pub fn from_code(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "es" => Language::Es,
            _ => Language::En,
        }
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&l| l == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn locale(self) -> &'static Locale {
        match self {
            Language::En => &en::EN,
            Language::Es => &es::ES,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SpellLocale {
    pub name: &'static str,
    pub short_desc: &'static str,
    pub detail_desc: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct ChampionLocale {
    pub title: &'static str,
    pub passive_name: &'static str,
    pub passive_desc: &'static str,
    pub spells: [SpellLocale; 4],
}

#[allow(dead_code)]
pub struct Locale {
    // Window / Brand
    pub subtitle: &'static str,
    pub brand_tagline: &'static str,

    // Main Menu & Navigation
    pub nav_play: &'static str,
    pub nav_host: &'static str,
    pub nav_sandbox: &'static str,
    pub nav_settings: &'static str,
    pub nav_quit: &'static str,
    pub label_player_name: &'static str,
    pub label_server_name: &'static str,
    pub label_server_addr: &'static str,
    pub label_port: &'static str,
    pub default_player_name: &'static str,
    pub default_server_names: &'static [&'static str],

    // LAN Server Browser
    pub browser_title: &'static str,
    pub browser_scanning: &'static str,
    pub browser_no_servers: &'static str,
    pub browser_col_name: &'static str,
    pub browser_col_status: &'static str,
    pub browser_col_players: &'static str,
    pub browser_col_ping: &'static str,
    pub browser_status_lobby: &'static str,
    pub browser_status_ingame: &'static str,
    pub browser_join: &'static str,
    pub browser_direct_connect: &'static str,
    pub browser_recent: &'static str,
    pub browser_refresh: &'static str,
    pub browser_back: &'static str,
    pub host_title: &'static str,
    pub host_fill_bots: &'static str,
    pub host_champ_swap: &'static str,
    pub host_team_swap: &'static str,
    pub host_launch: &'static str,
    pub err_disconnected: &'static str,
    pub err_connection_lost: &'static str,

    // Lobby
    pub lobby_header_host: &'static str,
    pub lobby_header_client: &'static str,
    pub lobby_connecting: &'static str,
    pub err_unreachable: &'static str,
    pub lobby_starting_in: &'static str,
    pub lobby_leave: &'static str,
    pub lobby_team_blue: &'static str,
    pub lobby_team_red: &'static str,
    pub lobby_you_tag: &'static str,
    pub lobby_status_bot: &'static str,
    pub lobby_status_ready: &'static str,
    pub lobby_status_picking: &'static str,
    pub lobby_empty_slot: &'static str,
    pub lobby_switch_team: &'static str,
    pub lobby_bots_yes: &'static str,
    pub lobby_bots_no: &'static str,
    pub lobby_champ_swap_on: &'static str,
    pub lobby_champ_swap_off: &'static str,
    pub lobby_team_swap_on: &'static str,
    pub lobby_team_swap_off: &'static str,
    pub lobby_host_tag: &'static str,
    pub lobby_ready_btn: &'static str,
    pub lobby_cancel_ready: &'static str,
    pub lobby_kit_full: &'static str,
    pub lobby_kit_basic: &'static str,

    // Settings
    pub settings_title: &'static str,
    pub tab_graphics: &'static str,
    pub tab_ui: &'static str,
    pub tab_controls: &'static str,
    pub tab_gameplay: &'static str,
    pub tab_audio: &'static str,
    pub set_language: &'static str,
    pub set_fps_limit: &'static str,
    pub set_unlimited: &'static str,
    pub set_vsync: &'static str,
    pub set_display_mode: &'static str,
    pub set_windowed: &'static str,
    pub set_borderless: &'static str,
    pub set_ui_scale: &'static str,
    pub set_cursor_scale: &'static str,
    pub set_lock_mouse: &'static str,
    pub set_shadows: &'static str,
    pub set_shadow_planar: &'static str,
    pub set_shadow_disc: &'static str,
    pub set_shadow_off: &'static str,
    pub set_animated_env: &'static str,
    pub set_static_eco: &'static str,
    pub set_eco_unfocused: &'static str,
    pub set_on: &'static str,
    pub set_off: &'static str,
    pub set_on_cool: &'static str,
    pub set_cast_all: &'static str,
    pub set_cast_smart: &'static str,
    pub set_cast_quick_ind: &'static str,
    pub set_cast_normal: &'static str,
    pub set_cast_per_slot: &'static str,
    pub set_attack_move_cursor: &'static str,
    pub set_tco_toggle: &'static str,
    pub set_minimap_move: &'static str,
    pub set_minimap_scale: &'static str,
    pub set_minimap_side: &'static str,
    pub set_voice_volume: &'static str,
    pub set_mic_volume: &'static str,
    pub set_mic_device: &'static str,
    pub set_speaker_device: &'static str,
    pub set_device_default: &'static str,
    pub set_mic_test: &'static str,
    pub set_speaker_test: &'static str,
    pub set_test_recording: &'static str,
    pub set_test_playing: &'static str,
    pub set_test_help: &'static str,
    pub set_side_left: &'static str,
    pub set_side_right: &'static str,
    pub set_name_mode: &'static str,
    pub set_name_champ: &'static str,
    pub set_name_player: &'static str,
    pub set_name_both: &'static str,
    pub set_key_help: &'static str,
    pub set_press_key: &'static str,
    pub set_unbound: &'static str,
    pub set_reset_controls: &'static str,
    pub set_save_close: &'static str,

    // Keybind labels
    pub bind_spell_q: &'static str,
    pub bind_spell_w: &'static str,
    pub bind_spell_e: &'static str,
    pub bind_spell_r: &'static str,
    pub bind_attack_move: &'static str,
    pub bind_attack_move_click: &'static str,
    pub bind_target_champs_only: &'static str,
    pub bind_show_range: &'static str,
    pub bind_stop: &'static str,
    pub bind_ping_wheel: &'static str,
    pub bind_push_to_talk: &'static str,
    pub bind_center_cam: &'static str,
    pub bind_lock_cam: &'static str,

    // HUD / Gameplay
    pub hud_blue_short: &'static str,
    pub hud_red_short: &'static str,
    pub hud_attack_move: &'static str,
    pub hud_tco_active: &'static str,
    pub hud_in_bush: &'static str,
    pub hud_recast: &'static str,
    pub hud_hold_shift: &'static str,
    pub hud_tab_scoreboard: &'static str,
    pub hud_ai_toggle: &'static str,
    pub hud_target_frame_dummy: &'static str,
    pub hud_target_frame_minion: &'static str,
    pub hud_invulnerable_tag: &'static str,
    pub struct_outer_turret: &'static str,
    pub struct_nexus_turret: &'static str,
    pub struct_inhibitor: &'static str,
    pub struct_nexus: &'static str,
    pub hud_alive: &'static str,
    pub hud_scoreboard_title: &'static str,
    pub hud_dead_title: &'static str,
    pub hud_respawning_in: &'static str,

    // Status / CC
    pub cc_airborne: &'static str,
    pub cc_stunned: &'static str,
    pub cc_rooted: &'static str,
    pub cc_silenced: &'static str,
    pub cc_slowed: &'static str,
    pub cc_marked: &'static str,
    pub cc_wall_slam: &'static str,
    pub popup_slain: &'static str,
    pub popup_structure_destroyed: &'static str,

    // Pause & Match Outcome
    pub pause_title: &'static str,
    pub pause_resume: &'static str,
    pub pause_settings: &'static str,
    pub pause_main_menu: &'static str,
    pub pause_surrender: &'static str,
    pub surr_title: &'static str,
    pub surr_yes: &'static str,
    pub surr_no: &'static str,
    pub surr_of: &'static str,
    pub surr_needed: &'static str,
    pub surr_failed: &'static str,
    pub surr_available_in: &'static str,
    pub leave_title: &'static str,
    pub leave_body_online: &'static str,
    pub leave_body_local: &'static str,
    pub leave_confirm: &'static str,
    pub leave_cancel: &'static str,
    pub pause_switch_team: &'static str,
    pub pause_change_champion: &'static str,
    pub picker_title: &'static str,
    pub picker_locked: &'static str,
    pub picker_back: &'static str,
    pub outcome_victory: &'static str,
    pub outcome_defeat: &'static str,
    pub outcome_blue_wins: &'static str,
    pub outcome_red_wins: &'static str,
    pub outcome_finished: &'static str,
    pub outcome_back_menu: &'static str,

    // Ping Wheel
    pub ping_omw: &'static str,
    pub ping_danger: &'static str,
    pub ping_assist: &'static str,
    pub ping_missing: &'static str,
    pub ping_wheel_title: &'static str,
    pub voice_talking: &'static str,
    pub voice_no_mic: &'static str,
    pub voice_mic_silent: &'static str,
    pub voice_no_speaker: &'static str,
    pub voice_hint: &'static str,

    // Death Recap ("Scroll of the Fallen")
    pub recap_title: &'static str,
    pub recap_combat_time: &'static str,
    pub recap_cc_time: &'static str,
    pub recap_physical: &'static str,
    pub recap_magic: &'static str,
    pub recap_true: &'static str,
    pub recap_killer_tag: &'static str,
    pub recap_src_turret: &'static str,
    pub recap_src_minions: &'static str,
    pub recap_src_unknown: &'static str,
    pub recap_tip_turret: &'static str,
    pub recap_tip_minions: &'static str,
    pub recap_tip_cc: &'static str,
    pub recap_tip_magic: &'static str,
    pub recap_tip_physical: &'static str,
    pub recap_tip_generic: &'static str,

    // Champions & Spells
    pub champions: [ChampionLocale; 10],
}

impl Locale {
    pub fn champion(&self, id: ChampionId) -> &ChampionLocale {
        &self.champions[id as usize]
    }

    pub fn ping_label(&self, kind: PingKind) -> &'static str {
        match kind {
            PingKind::OnMyWay => self.ping_omw,
            PingKind::Danger => self.ping_danger,
            PingKind::Assist => self.ping_assist,
            PingKind::Missing => self.ping_missing,
        }
    }

    pub fn cc_label(&self, flag: u16) -> &'static str {
        match flag {
            StatusFlags::AIRBORNE => self.cc_airborne,
            StatusFlags::STUNNED => self.cc_stunned,
            StatusFlags::ROOTED => self.cc_rooted,
            StatusFlags::SILENCED => self.cc_silenced,
            _ => "CC",
        }
    }

    pub fn structure_name(&self, kind: UnitKind) -> &'static str {
        match kind {
            UnitKind::Turret {
                is_nexus_turret: false,
            } => self.struct_outer_turret,
            UnitKind::Turret {
                is_nexus_turret: true,
            } => self.struct_nexus_turret,
            UnitKind::Inhibitor => self.struct_inhibitor,
            UnitKind::Nexus => self.struct_nexus,
            _ => self.struct_outer_turret,
        }
    }
}
