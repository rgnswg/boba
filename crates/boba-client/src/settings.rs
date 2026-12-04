use crate::ffi::{
    KEY_A, KEY_C, KEY_E, KEY_G, KEY_Q, KEY_R, KEY_S, KEY_SPACE, KEY_V, KEY_W, KEY_X, KEY_Y,
};
use crate::i18n::{Language, Locale};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadowQuality {
    PlanarStencil,
    SimpleDisc,
    Off,
}

impl ShadowQuality {
    pub fn label(self, loc: &Locale) -> &'static str {
        match self {
            ShadowQuality::PlanarStencil => loc.set_shadow_planar,
            ShadowQuality::SimpleDisc => loc.set_shadow_disc,
            ShadowQuality::Off => loc.set_shadow_off,
        }
    }

    pub fn next(self) -> Self {
        match self {
            ShadowQuality::PlanarStencil => ShadowQuality::SimpleDisc,
            ShadowQuality::SimpleDisc => ShadowQuality::Off,
            ShadowQuality::Off => ShadowQuality::PlanarStencil,
        }
    }

    fn as_u8(self) -> u8 {
        match self {
            ShadowQuality::PlanarStencil => 2,
            ShadowQuality::SimpleDisc => 1,
            ShadowQuality::Off => 0,
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            0 => ShadowQuality::Off,
            1 => ShadowQuality::SimpleDisc,
            _ => ShadowQuality::PlanarStencil,
        }
    }
}

/// Ability casting behavior (configurable per-slot Q/W/E/R!).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastMode {
    SmartCast,
    QuickWithIndicator,
    NormalClick,
}

impl CastMode {
    pub fn label(self, loc: &Locale) -> &'static str {
        match self {
            CastMode::SmartCast => loc.set_cast_smart,
            CastMode::QuickWithIndicator => loc.set_cast_quick_ind,
            CastMode::NormalClick => loc.set_cast_normal,
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            CastMode::SmartCast => "SMART",
            CastMode::QuickWithIndicator => "IND",
            CastMode::NormalClick => "CLICK",
        }
    }

    pub fn next(self) -> Self {
        match self {
            CastMode::SmartCast => CastMode::QuickWithIndicator,
            CastMode::QuickWithIndicator => CastMode::NormalClick,
            CastMode::NormalClick => CastMode::SmartCast,
        }
    }

    fn as_u8(self) -> u8 {
        match self {
            CastMode::SmartCast => 0,
            CastMode::QuickWithIndicator => 1,
            CastMode::NormalClick => 2,
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            0 => CastMode::SmartCast,
            2 => CastMode::NormalClick,
            _ => CastMode::QuickWithIndicator,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameDisplayMode {
    ChampionName,
    PlayerName,
    Both,
}

impl NameDisplayMode {
    pub fn label(self, loc: &Locale) -> &'static str {
        match self {
            NameDisplayMode::ChampionName => loc.set_name_champ,
            NameDisplayMode::PlayerName => loc.set_name_player,
            NameDisplayMode::Both => loc.set_name_both,
        }
    }

    pub fn next(self) -> Self {
        match self {
            NameDisplayMode::Both => NameDisplayMode::ChampionName,
            NameDisplayMode::ChampionName => NameDisplayMode::PlayerName,
            NameDisplayMode::PlayerName => NameDisplayMode::Both,
        }
    }

    fn as_u8(self) -> u8 {
        match self {
            NameDisplayMode::ChampionName => 0,
            NameDisplayMode::PlayerName => 1,
            NameDisplayMode::Both => 2,
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            1 => NameDisplayMode::PlayerName,
            2 => NameDisplayMode::Both,
            _ => NameDisplayMode::ChampionName,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindAction {
    SpellQ,
    SpellW,
    SpellE,
    SpellR,
    AttackMove,
    AttackMoveClick,
    TargetChampionsOnly,
    ShowRange,
    Stop,
    PingWheel,
    PushToTalk,
    CenterCamera,
    ToggleCameraLock,
}

impl BindAction {
    pub const ALL: [BindAction; 13] = [
        BindAction::SpellQ,
        BindAction::SpellW,
        BindAction::SpellE,
        BindAction::SpellR,
        BindAction::AttackMove,
        BindAction::AttackMoveClick,
        BindAction::TargetChampionsOnly,
        BindAction::ShowRange,
        BindAction::Stop,
        BindAction::PingWheel,
        BindAction::PushToTalk,
        BindAction::CenterCamera,
        BindAction::ToggleCameraLock,
    ];

    pub fn label(self, loc: &Locale) -> &'static str {
        match self {
            BindAction::SpellQ => loc.bind_spell_q,
            BindAction::SpellW => loc.bind_spell_w,
            BindAction::SpellE => loc.bind_spell_e,
            BindAction::SpellR => loc.bind_spell_r,
            BindAction::AttackMove => loc.bind_attack_move,
            BindAction::AttackMoveClick => loc.bind_attack_move_click,
            BindAction::TargetChampionsOnly => loc.bind_target_champs_only,
            BindAction::ShowRange => loc.bind_show_range,
            BindAction::Stop => loc.bind_stop,
            BindAction::PingWheel => loc.bind_ping_wheel,
            BindAction::PushToTalk => loc.bind_push_to_talk,
            BindAction::CenterCamera => loc.bind_center_cam,
            BindAction::ToggleCameraLock => loc.bind_lock_cam,
        }
    }
}

/// Rebindable Raylib keycodes (`0` means unbound).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyBindings {
    pub spell_q: i32,
    pub spell_w: i32,
    pub spell_e: i32,
    pub spell_r: i32,
    pub attack_move: i32,
    /// Instant Attack-Move without clicking (unbound by default!).
    pub attack_move_click: i32,
    /// Target Champions Only (default backtick / grave).
    pub target_champions_only: i32,
    pub show_range: i32,
    pub stop: i32,
    pub ping_wheel: i32,
    /// Voice chat, heard by both teams. The microphone is only open while held.
    pub push_to_talk: i32,
    pub center_camera: i32,
    pub toggle_camera_lock: i32,
}

impl Default for KeyBindings {
    fn default() -> Self {
        Self {
            spell_q: KEY_Q,
            spell_w: KEY_W,
            spell_e: KEY_E,
            spell_r: KEY_R,
            attack_move: KEY_A,
            attack_move_click: 0, // Unbound by default as requested
            target_champions_only: KEY_X, // Toggle switch on X by default!
            show_range: KEY_C,            // Hold C to inspect attack range (LoL standard)
            stop: KEY_S,
            ping_wheel: KEY_G,
            push_to_talk: KEY_V,
            center_camera: KEY_SPACE,
            toggle_camera_lock: KEY_Y,
        }
    }
}

impl KeyBindings {
    pub fn get(&self, action: BindAction) -> i32 {
        match action {
            BindAction::SpellQ => self.spell_q,
            BindAction::SpellW => self.spell_w,
            BindAction::SpellE => self.spell_e,
            BindAction::SpellR => self.spell_r,
            BindAction::AttackMove => self.attack_move,
            BindAction::AttackMoveClick => self.attack_move_click,
            BindAction::TargetChampionsOnly => self.target_champions_only,
            BindAction::ShowRange => self.show_range,
            BindAction::Stop => self.stop,
            BindAction::PingWheel => self.ping_wheel,
            BindAction::PushToTalk => self.push_to_talk,
            BindAction::CenterCamera => self.center_camera,
            BindAction::ToggleCameraLock => self.toggle_camera_lock,
        }
    }

    pub fn set(&mut self, action: BindAction, key: i32) {
        if key != 0 {
            for other in BindAction::ALL {
                if other != action && self.get(other) == key {
                    *self.get_mut(other) = 0;
                }
            }
        }
        *self.get_mut(action) = key;
    }

    fn get_mut(&mut self, action: BindAction) -> &mut i32 {
        match action {
            BindAction::SpellQ => &mut self.spell_q,
            BindAction::SpellW => &mut self.spell_w,
            BindAction::SpellE => &mut self.spell_e,
            BindAction::SpellR => &mut self.spell_r,
            BindAction::AttackMove => &mut self.attack_move,
            BindAction::AttackMoveClick => &mut self.attack_move_click,
            BindAction::TargetChampionsOnly => &mut self.target_champions_only,
            BindAction::ShowRange => &mut self.show_range,
            BindAction::Stop => &mut self.stop,
            BindAction::PingWheel => &mut self.ping_wheel,
            BindAction::PushToTalk => &mut self.push_to_talk,
            BindAction::CenterCamera => &mut self.center_camera,
            BindAction::ToggleCameraLock => &mut self.toggle_camera_lock,
        }
    }

    pub fn spell_key(&self, idx: usize) -> i32 {
        match idx {
            0 => self.spell_q,
            1 => self.spell_w,
            2 => self.spell_e,
            _ => self.spell_r,
        }
    }
}

pub fn key_name(code: i32, unbound_label: &str) -> String {
    match code {
        0 => unbound_label.to_string(),
        32 => "SPACE".to_string(),
        39 => "'".to_string(),
        44 => ",".to_string(),
        45 => "-".to_string(),
        46 => ".".to_string(),
        47 => "/".to_string(),
        48..=57 => ((code as u8) as char).to_string(),
        59 => ";".to_string(),
        61 => "=".to_string(),
        65..=90 => ((code as u8) as char).to_string(),
        91 => "[".to_string(),
        92 => "\\".to_string(),
        93 => "]".to_string(),
        96 => "`".to_string(),
        258 => "TAB".to_string(),
        262 => "RIGHT".to_string(),
        263 => "LEFT".to_string(),
        264 => "DOWN".to_string(),
        265 => "UP".to_string(),
        290..=301 => format!("F{}", code - 289),
        340 => "L-SHIFT".to_string(),
        341 => "L-CTRL".to_string(),
        342 => "L-ALT".to_string(),
        344 => "R-SHIFT".to_string(),
        345 => "R-CTRL".to_string(),
        346 => "R-ALT".to_string(),
        _ => format!("K{code}"),
    }
}

#[derive(Debug, Clone)]
pub struct GameSettings {
    pub language: Language,
    pub fps_limit: u16,
    pub fps_unlimited: bool,
    pub vsync: bool,
    pub borderless: bool,
    pub ui_scale_pct: u16,
    /// Minimap size multiplier in percent, independent of `ui_scale_pct`.
    pub minimap_scale_pct: u16,
    /// Minimap anchored bottom-left instead of bottom-right.
    pub minimap_left: bool,
    /// Cursor size multiplier in percent (65, 80, 100, 120, 140), default 80 (compact & agile).
    pub cursor_scale_pct: u16,
    /// Keep the mouse inside the window during matches (released in menus,
    /// pause and when the window loses focus).
    pub lock_mouse: bool,
    pub shadows: ShadowQuality,
    pub animated_env: bool,
    pub eco_unfocused: bool,
    /// Per-slot Q/W/E/R cast mode (so e.g. Q/W/E can be Smart Cast while R uses Indicator!).
    pub cast_modes: [CastMode; 4],
    pub attack_move_on_cursor: bool,
    pub target_champs_only_toggle: bool,
    pub minimap_right_click_move: bool,
    pub name_display: NameDisplayMode,
    pub keys: KeyBindings,
    pub recent_servers: Vec<String>,
    /// Last used player name; empty means "use the language's default name".
    pub player_name: String,
    /// Random per-install identity sent to servers so they can recognize this
    /// player on reconnect and as the host of a server they created. Never 0
    /// after `load()`.
    pub client_token: u64,
    /// Volume of other players' voices (0 = muted).
    pub voice_volume_pct: u16,
    pub mic_volume_pct: u16,
    /// Device names; empty means the system default.
    pub mic_device: String,
    pub speaker_device: String,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            language: Language::En, // English default, switchable live!
            fps_limit: 120,
            fps_unlimited: false,
            vsync: false,
            borderless: false,
            ui_scale_pct: 100,
            minimap_scale_pct: 100,
            minimap_left: false,
            cursor_scale_pct: 80,
            lock_mouse: true,
            shadows: ShadowQuality::PlanarStencil,
            animated_env: true,
            eco_unfocused: true,
            cast_modes: [CastMode::QuickWithIndicator; 4],
            attack_move_on_cursor: true,
            target_champs_only_toggle: true,
            minimap_right_click_move: true,
            name_display: NameDisplayMode::PlayerName,
            keys: KeyBindings::default(),
            recent_servers: Vec::new(),
            player_name: String::new(),
            client_token: 0,
            voice_volume_pct: 100,
            mic_volume_pct: 100,
            mic_device: String::new(),
            speaker_device: String::new(),
        }
    }
}

impl GameSettings {
    pub const FPS_MIN: u16 = 30;
    pub const FPS_MAX: u16 = 300;
    pub const FPS_CHECKPOINTS: [u16; 6] = [30, 60, 120, 144, 240, 300];
    pub const PLAYER_NAME_MAX: usize = 18;
    pub const UI_SCALE_MIN: u16 = 75;
    pub const UI_SCALE_MAX: u16 = 160;
    pub const MINIMAP_SCALE_MIN: u16 = 60;
    pub const MINIMAP_SCALE_MAX: u16 = 200;
    pub const CURSOR_SCALE_MIN: u16 = 55;
    pub const CURSOR_SCALE_MAX: u16 = 160;
    pub const VOICE_VOLUME_MAX: u16 = 200;
    pub const MIC_VOLUME_MAX: u16 = 300;

    #[inline]
    pub fn loc(&self) -> &'static Locale {
        self.language.locale()
    }

    pub fn target_fps(&self) -> i32 {
        if self.fps_unlimited {
            0
        } else {
            self.fps_limit.clamp(Self::FPS_MIN, Self::FPS_MAX) as i32
        }
    }

    pub fn record_recent_server(&mut self, addr: &str) {
        let clean = addr.trim();
        if clean.is_empty() {
            return;
        }
        self.recent_servers.retain(|x| x != clean);
        self.recent_servers.insert(0, clean.to_string());
        self.recent_servers.truncate(4);
        self.save();
    }

    fn config_path() -> PathBuf {
        PathBuf::from("boba_settings.cfg")
    }

    pub fn load() -> Self {
        let mut s = match fs::read_to_string(Self::config_path()) {
            Ok(txt) => Self::parse(&txt),
            Err(_) => Self::default(),
        };
        if s.client_token == 0 {
            s.client_token = new_client_token();
            s.save();
        }
        s
    }

    /// Parses `key=value` config text; unknown keys and bad values are ignored.
    pub fn parse(txt: &str) -> Self {
        let mut s = Self::default();
        for line in txt.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let k = k.trim();
            let v = v.trim();
            match k {
                "lang" => s.language = Language::from_code(v),
                "fps_cap" => {
                    if let Ok(n) = v.parse::<i32>() {
                        if n <= 0 {
                            s.fps_unlimited = true;
                        } else {
                            s.fps_unlimited = false;
                            s.fps_limit = (n as u16).clamp(Self::FPS_MIN, Self::FPS_MAX);
                        }
                    }
                }
                "fps_limit" => {
                    if let Ok(n) = v.parse::<u16>() {
                        s.fps_limit = n.clamp(Self::FPS_MIN, Self::FPS_MAX);
                    }
                }
                "fps_unlimited" => s.fps_unlimited = v == "1" || v == "true",
                "vsync" => s.vsync = v == "1" || v == "true",
                "borderless" => s.borderless = v == "1" || v == "true",
                "ui_scale_pct" => {
                    if let Ok(p) = v.parse::<u16>() {
                        s.ui_scale_pct = p.clamp(Self::UI_SCALE_MIN, Self::UI_SCALE_MAX);
                    }
                }
                "minimap_scale_pct" => {
                    if let Ok(p) = v.parse::<u16>() {
                        s.minimap_scale_pct = p.clamp(Self::MINIMAP_SCALE_MIN, Self::MINIMAP_SCALE_MAX);
                    }
                }
                "minimap_left" => s.minimap_left = v == "1" || v == "true",
                "lock_mouse" => s.lock_mouse = v == "1" || v == "true",
                "cursor_scale_pct" => {
                    if let Ok(p) = v.parse::<u16>() {
                        s.cursor_scale_pct = p.clamp(Self::CURSOR_SCALE_MIN, Self::CURSOR_SCALE_MAX);
                    }
                }
                "shadows" => {
                    if let Ok(n) = v.parse::<u8>() {
                        s.shadows = ShadowQuality::from_u8(n);
                    }
                }
                "animated_env" => s.animated_env = v == "1" || v == "true",
                "eco_unfocused" => s.eco_unfocused = v == "1" || v == "true",
                "cast_mode" => {
                    if let Ok(n) = v.parse::<u8>() {
                        s.cast_modes = [CastMode::from_u8(n); 4];
                    }
                }
                "cast_q" => if let Ok(n) = v.parse::<u8>() { s.cast_modes[0] = CastMode::from_u8(n); },
                "cast_w" => if let Ok(n) = v.parse::<u8>() { s.cast_modes[1] = CastMode::from_u8(n); },
                "cast_e" => if let Ok(n) = v.parse::<u8>() { s.cast_modes[2] = CastMode::from_u8(n); },
                "cast_r" => if let Ok(n) = v.parse::<u8>() { s.cast_modes[3] = CastMode::from_u8(n); },
                "attack_move_cursor" => s.attack_move_on_cursor = v == "1" || v == "true",
                "tco_toggle" => s.target_champs_only_toggle = v == "1" || v == "true",
                "minimap_move" => s.minimap_right_click_move = v == "1" || v == "true",
                // Was `name_display`; renamed so configs saved with the old champion-name
                // default start showing player names.
                "name_label" => {
                    if let Ok(n) = v.parse::<u8>() {
                        s.name_display = NameDisplayMode::from_u8(n);
                    }
                }
                "key_q" => if let Ok(n) = v.parse::<i32>() { s.keys.spell_q = n.max(0); },
                "key_w" => if let Ok(n) = v.parse::<i32>() { s.keys.spell_w = n.max(0); },
                "key_e" => if let Ok(n) = v.parse::<i32>() { s.keys.spell_e = n.max(0); },
                "key_r" => if let Ok(n) = v.parse::<i32>() { s.keys.spell_r = n.max(0); },
                "key_attack_move" => if let Ok(n) = v.parse::<i32>() { s.keys.attack_move = n.max(0); },
                "key_attack_move_click" => if let Ok(n) = v.parse::<i32>() { s.keys.attack_move_click = n.max(0); },
                "key_tco" => if let Ok(n) = v.parse::<i32>() { s.keys.target_champions_only = n.max(0); },
                "key_show_range" => if let Ok(n) = v.parse::<i32>() { s.keys.show_range = n.max(0); },
                "key_stop" => if let Ok(n) = v.parse::<i32>() { s.keys.stop = n.max(0); },
                "key_push_to_talk" => if let Ok(n) = v.parse::<i32>() { s.keys.push_to_talk = n.max(0); },
                "mic_volume_pct" => {
                    if let Ok(p) = v.parse::<u16>() {
                        s.mic_volume_pct = p.min(Self::MIC_VOLUME_MAX);
                    }
                }
                "mic_device" => s.mic_device = v.to_string(),
                "speaker_device" => s.speaker_device = v.to_string(),
                "voice_volume_pct" => {
                    if let Ok(p) = v.parse::<u16>() {
                        s.voice_volume_pct = p.min(Self::VOICE_VOLUME_MAX);
                    }
                }
                "key_ping_wheel" => if let Ok(n) = v.parse::<i32>() { s.keys.ping_wheel = n.max(0); },
                "key_center_cam" => if let Ok(n) = v.parse::<i32>() { s.keys.center_camera = n.max(0); },
                "key_lock_cam" => if let Ok(n) = v.parse::<i32>() { s.keys.toggle_camera_lock = n.max(0); },
                "client_token" => {
                    if let Ok(t) = v.parse::<u64>() {
                        s.client_token = t;
                    }
                }
                "player_name" => {
                    s.player_name = v
                        .chars()
                        .filter(|c| (' '..='~').contains(c))
                        .take(Self::PLAYER_NAME_MAX)
                        .collect::<String>()
                        .trim()
                        .to_string();
                }
                "recent_servers" => {
                    s.recent_servers = v
                        .split(',')
                        .map(|x| x.trim().to_string())
                        .filter(|x| !x.is_empty())
                        .take(4)
                        .collect();
                }
                _ => {}
            }
        }
        s
    }

    pub fn save(&self) {
        let _ = fs::write(Self::config_path(), self.to_cfg_string());
    }

    /// Serializes to the `key=value` config format read by [`Self::parse`].
    pub fn to_cfg_string(&self) -> String {
        let recents = self.recent_servers.join(",");
        format!(
            "lang={}\nfps_limit={}\nfps_unlimited={}\nvsync={}\nborderless={}\nui_scale_pct={}\nminimap_scale_pct={}\nminimap_left={}\ncursor_scale_pct={}\nshadows={}\nanimated_env={}\neco_unfocused={}\ncast_q={}\ncast_w={}\ncast_e={}\ncast_r={}\nattack_move_cursor={}\ntco_toggle={}\nminimap_move={}\nname_label={}\nkey_q={}\nkey_w={}\nkey_e={}\nkey_r={}\nkey_attack_move={}\nkey_attack_move_click={}\nkey_tco={}\nkey_show_range={}\nkey_stop={}\nkey_ping_wheel={}\nkey_center_cam={}\nkey_lock_cam={}\nrecent_servers={}\nplayer_name={}\nclient_token={}\nkey_push_to_talk={}\nvoice_volume_pct={}\nmic_volume_pct={}\nmic_device={}\nspeaker_device={}\nlock_mouse={}\n",
            self.language.code(),
            self.fps_limit.clamp(Self::FPS_MIN, Self::FPS_MAX),
            u8::from(self.fps_unlimited),
            u8::from(self.vsync),
            u8::from(self.borderless),
            self.ui_scale_pct,
            self.minimap_scale_pct,
            u8::from(self.minimap_left),
            self.cursor_scale_pct,
            self.shadows.as_u8(),
            u8::from(self.animated_env),
            u8::from(self.eco_unfocused),
            self.cast_modes[0].as_u8(),
            self.cast_modes[1].as_u8(),
            self.cast_modes[2].as_u8(),
            self.cast_modes[3].as_u8(),
            u8::from(self.attack_move_on_cursor),
            u8::from(self.target_champs_only_toggle),
            u8::from(self.minimap_right_click_move),
            self.name_display.as_u8(),
            self.keys.spell_q,
            self.keys.spell_w,
            self.keys.spell_e,
            self.keys.spell_r,
            self.keys.attack_move,
            self.keys.attack_move_click,
            self.keys.target_champions_only,
            self.keys.show_range,
            self.keys.stop,
            self.keys.ping_wheel,
            self.keys.center_camera,
            self.keys.toggle_camera_lock,
            recents,
            self.player_name,
            self.client_token,
            self.keys.push_to_talk,
            self.voice_volume_pct,
            self.mic_volume_pct,
            self.mic_device,
            self.speaker_device,
            u8::from(self.lock_mouse),
        )
    }

    /// Resolution-derived scale shared by the UI and the minimap (1.0 at 1280x720).
    fn resolution_scale(screen_w: i32, screen_h: i32) -> f32 {
        let h_scale = (screen_h as f32 / 720.0).clamp(0.85, 2.25);
        let w_scale = (screen_w as f32 / 1280.0).clamp(0.85, 2.25);
        h_scale.min(w_scale)
    }

    pub fn effective_ui_scale(&self, screen_w: i32, screen_h: i32) -> f32 {
        Self::ui_scale_for_pct(self.ui_scale_pct, screen_w, screen_h)
    }

    /// Effective UI scale a given `ui_scale_pct` would produce (used for slider previews).
    pub fn ui_scale_for_pct(pct: u16, screen_w: i32, screen_h: i32) -> f32 {
        let base = Self::resolution_scale(screen_w, screen_h);
        (base * (pct as f32 / 100.0)).clamp(0.75, 2.6)
    }

    /// Minimap scale: resolution scale times `minimap_scale_pct` (ignores UI scale).
    pub fn effective_minimap_scale(&self, screen_w: i32, screen_h: i32) -> f32 {
        let base = Self::resolution_scale(screen_w, screen_h);
        (base * (self.minimap_scale_pct as f32 / 100.0)).clamp(0.5, 4.0)
    }
}

/// Random non-zero token from std's randomly seeded hasher (no extra crates).
fn new_client_token() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    h.write_u32(std::process::id());
    h.finish() | 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_name_and_ui_settings_round_trip() {
        let mut s = GameSettings::default();
        s.player_name = "Daffy =Main=".to_string();
        s.minimap_scale_pct = 135;
        s.voice_volume_pct = 40;
        s.mic_volume_pct = 150;
        s.mic_device = "USB Mic = Stereo".to_string();
        s.keys.push_to_talk = 66;
        s.minimap_left = true;
        s.lock_mouse = false;
        s.ui_scale_pct = 115;
        s.client_token = 0xDEAD_BEEF_1234;
        let back = GameSettings::parse(&s.to_cfg_string());
        assert_eq!(back.client_token, 0xDEAD_BEEF_1234);
        assert_eq!(back.player_name, "Daffy =Main=");
        assert_eq!(back.minimap_scale_pct, 135);
        assert_eq!(back.voice_volume_pct, 40);
        assert_eq!(back.mic_volume_pct, 150);
        assert_eq!(back.mic_device, "USB Mic = Stereo");
        assert_eq!(back.speaker_device, "");
        assert_eq!(back.keys.push_to_talk, 66);
        assert!(back.minimap_left);
        assert!(!back.lock_mouse);
        assert!(GameSettings::parse("").lock_mouse, "mouse lock defaults to on");
        assert_eq!(back.ui_scale_pct, 115);
    }

    #[test]
    fn healthbar_labels_default_to_player_name_and_cycle_through_all() {
        assert_eq!(GameSettings::default().name_display, NameDisplayMode::PlayerName);
        // A config without the key keeps the default; an explicit choice is respected.
        assert_eq!(GameSettings::parse("lang=en\n").name_display, NameDisplayMode::PlayerName);
        // The pre-rename key is ignored, so old saved defaults do not stick.
        assert_eq!(GameSettings::parse("name_display=0\n").name_display, NameDisplayMode::PlayerName);
        assert_eq!(GameSettings::parse("name_label=0\n").name_display, NameDisplayMode::ChampionName);
        let m = NameDisplayMode::Both;
        assert_eq!(m.next(), NameDisplayMode::ChampionName);
        assert_eq!(m.next().next(), NameDisplayMode::PlayerName);
        assert_eq!(m.next().next().next(), NameDisplayMode::Both);
    }

    #[test]
    fn player_name_is_sanitized_on_load() {
        let s = GameSettings::parse("player_name=  Ünicode\tName That Is Far Too Long  \n");
        assert!(s.player_name.len() <= GameSettings::PLAYER_NAME_MAX);
        assert!(s.player_name.chars().all(|c| (' '..='~').contains(&c)));
        assert_eq!(GameSettings::parse("lang=en\n").player_name, "");
    }
}
