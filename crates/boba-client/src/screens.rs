use crate::ffi::{
    Color, DrawCircle, DrawRectangle, DrawRectangleLines, GetCharPressed, GetFrameTime,
    GetKeyPressed, GetMousePosition, GetScreenHeight, GetScreenWidth, IsKeyDown, IsKeyPressed,
    IsMouseButtonDown, IsMouseButtonPressed, KEY_BACKSPACE, KEY_DELETE, KEY_ENTER, KEY_ESCAPE,
    KEY_LEFT_ALT, KEY_LEFT_CONTROL, KEY_LEFT_SHIFT, KEY_LEFT_SUPER, KEY_RIGHT_ALT,
    KEY_RIGHT_CONTROL, KEY_RIGHT_SHIFT, MOUSE_BUTTON_LEFT, UiFonts, Vector2,
};
use crate::ffi::{
    GetClipboardText, GetTime, KEY_A, KEY_C, KEY_END, KEY_HOME, KEY_INSERT, KEY_LEFT, KEY_RIGHT, KEY_V, KEY_X,
    SetClipboardText, with_stack_cstr,
};
use crate::text_edit::TextCursor;
use std::ffi::{CStr, c_int};
use crate::i18n::{Language, Locale};
use crate::lan_browser::DiscoveredServer;
use crate::voice::{TestStatus, VoiceChat};
use crate::settings::{BindAction, CastMode, GameSettings, KeyBindings, key_name};
use boba_protocol::{
    DEFAULT_PORT, LobbyState, MatchPlayerInfo, NetUnit, ServerOptions, SurrenderStatus, SurrenderVoteInfo,
};
use boba_sim::{ChampionId, Team};

const STONE_BG: Color = Color::rgba(34, 30, 26, 238);
const STONE_INNER: Color = Color::rgba(22, 19, 16, 244);
const BRONZE: Color = Color::rgb(154, 126, 78);
const BRONZE_HI: Color = Color::rgb(232, 196, 108);
const GOLD_TEXT: Color = Color::rgb(255, 222, 96);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Graphics,
    Ui,
    Controls,
    Gameplay,
    Audio,
}

#[derive(Debug, Clone)]
pub struct SettingsUiState {
    pub tab: SettingsTab,
    pub rebinding: Option<BindAction>,
    pub fps_dragging: bool,
    /// Percent slider being dragged: `(slider id, pending value)`. The value is
    /// committed to settings on release, so UI Scale does not resize the panel mid-drag.
    pub pct_drag: Option<(u8, u16)>,
}

impl SettingsUiState {
    pub fn new() -> Self {
        Self {
            tab: SettingsTab::Graphics,
            rebinding: None,
            fps_dragging: false,
            pct_drag: None,
        }
    }

    pub fn is_capturing_key(&self) -> bool {
        self.rebinding.is_some()
    }

    pub fn reset_transient(&mut self) {
        self.rebinding = None;
        self.fps_dragging = false;
        self.pct_drag = None;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuSubView {
    Home,
    ServerBrowser,
    HostSetup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextFieldFocus {
    None,
    PlayerName,
    DirectAddr,
    HostName,
    HostPort,
}

impl TextFieldFocus {
    /// `(max_len, digits_only)` for the field's buffer.
    pub const fn limits(self) -> (usize, bool) {
        match self {
            TextFieldFocus::PlayerName => (GameSettings::PLAYER_NAME_MAX, false),
            TextFieldFocus::DirectAddr => (28, false),
            TextFieldFocus::HostName => (30, false),
            TextFieldFocus::HostPort => (5, true),
            TextFieldFocus::None => (0, false),
        }
    }
}

pub struct MainMenuState {
    pub view: MenuSubView,
    pub player_name: String,
    pub direct_addr: String,
    pub host_server_name: String,
    pub host_port_str: String,
    pub host_fill_bots: bool,
    /// Host rules picked on the Host screen (both off by default).
    pub host_options: ServerOptions,
    pub server_name_idx: usize,
    pub focus: TextFieldFocus,
    pub status_error: Option<String>,
    pub settings_open: bool,
    pub lang_dropdown_open: bool,
    /// Whether edits to `player_name` are saved to settings (off for `--name` overrides).
    pub persist_player_name: bool,
    cursor: TextCursor,
    drag_select: bool,
    last_click_t: f64,
    caret_focus: TextFieldFocus,
    caret_blink: f32,
    key_backspace: KeyRepeat,
    key_delete: KeyRepeat,
    key_left: KeyRepeat,
    key_right: KeyRepeat,
}

/// Hold-to-repeat for an editing key: fires once on press, then every
/// `REPEAT_EVERY` seconds after being held for `REPEAT_DELAY` seconds.
#[derive(Default)]
struct KeyRepeat {
    hold: f32,
    repeat: f32,
}

impl KeyRepeat {
    const REPEAT_DELAY: f32 = 0.30;
    const REPEAT_EVERY: f32 = 0.036;

    /// Number of times the key fires this frame.
    fn fires(&mut self, key: c_int, dt: f32) -> u32 {
        unsafe {
            if IsKeyPressed(key) {
                self.hold = 0.0;
                self.repeat = 0.0;
                return 1;
            }
            if !IsKeyDown(key) {
                self.hold = 0.0;
                self.repeat = 0.0;
                return 0;
            }
        }
        self.hold += dt;
        if self.hold < Self::REPEAT_DELAY {
            return 0;
        }
        self.repeat += dt;
        let mut n = 0;
        while self.repeat >= Self::REPEAT_EVERY {
            self.repeat -= Self::REPEAT_EVERY;
            n += 1;
        }
        n
    }
}

impl MainMenuState {
    pub fn new(loc: &Locale) -> Self {
        Self {
            view: MenuSubView::Home,
            player_name: loc.default_player_name.to_string(),
            direct_addr: format!("127.0.0.1:{DEFAULT_PORT}"),
            host_server_name: loc
                .default_server_names
                .first()
                .copied()
                .unwrap_or("Lumbridge Bridge")
                .to_string(),
            host_port_str: DEFAULT_PORT.to_string(),
            host_fill_bots: true,
            host_options: ServerOptions::default(),
            server_name_idx: 0,
            focus: TextFieldFocus::None,
            status_error: None,
            settings_open: false,
            lang_dropdown_open: false,
            persist_player_name: true,
            cursor: TextCursor::default(),
            drag_select: false,
            last_click_t: -1.0,
            caret_focus: TextFieldFocus::None,
            caret_blink: 0.0,
            key_backspace: KeyRepeat::default(),
            key_delete: KeyRepeat::default(),
            key_left: KeyRepeat::default(),
            key_right: KeyRepeat::default(),
        }
    }

    fn reset_key_repeat(&mut self) {
        self.key_backspace = KeyRepeat::default();
        self.key_delete = KeyRepeat::default();
        self.key_left = KeyRepeat::default();
        self.key_right = KeyRepeat::default();
    }

    pub fn poll_text_input(&mut self) {
        if self.settings_open {
            self.reset_key_repeat();
            return;
        }
        let (max_len, digits_only) = self.focus.limits();
        let target = match self.focus {
            TextFieldFocus::PlayerName => Some(&mut self.player_name),
            TextFieldFocus::DirectAddr => Some(&mut self.direct_addr),
            TextFieldFocus::HostName => Some(&mut self.host_server_name),
            TextFieldFocus::HostPort => Some(&mut self.host_port_str),
            TextFieldFocus::None => None,
        };
        let Some(buf) = target else {
            self.caret_focus = TextFieldFocus::None;
            self.reset_key_repeat();
            return;
        };

        // Newly focused field (keyboard/Enter path): caret starts at the end.
        if self.caret_focus != self.focus {
            self.caret_focus = self.focus;
            self.cursor = TextCursor::at(buf.len());
            self.caret_blink = 0.0;
        }
        // Buffer may have been replaced externally (e.g. server name "NEXT").
        self.cursor.clamp(buf);

        let dt = unsafe { GetFrameTime() }.min(0.05);
        let cursor_before = self.cursor;
        let len_before = buf.len();
        let (ctrl, shift) = unsafe {
            (
                IsKeyDown(KEY_LEFT_CONTROL) || IsKeyDown(KEY_RIGHT_CONTROL) || IsKeyDown(KEY_LEFT_SUPER),
                IsKeyDown(KEY_LEFT_SHIFT) || IsKeyDown(KEY_RIGHT_SHIFT),
            )
        };
        let cur = &mut self.cursor;

        unsafe {
            loop {
                let cp = GetCharPressed();
                if cp == 0 {
                    break;
                }
                if let Some(ch) = char::from_u32(cp as u32) {
                    let mut tmp = [0u8; 4];
                    cur.insert(buf, ch.encode_utf8(&mut tmp), max_len, digits_only);
                }
            }

            if ctrl && IsKeyPressed(KEY_A) {
                cur.select_all(buf);
            }
            // Copy / cut: Ctrl+C / Ctrl+X (Cmd on macOS).
            if ctrl && (IsKeyPressed(KEY_C) || IsKeyPressed(KEY_X)) {
                if let Some((start, end)) = cur.selection() {
                    with_stack_cstr(&buf[start..end], |ptr| SetClipboardText(ptr));
                    if IsKeyPressed(KEY_X) {
                        cur.delete_selection(buf);
                    }
                }
            }
            // Paste: Ctrl+V / Cmd+V / Shift+Insert (replaces the selection).
            if (ctrl && IsKeyPressed(KEY_V)) || (shift && IsKeyPressed(KEY_INSERT)) {
                let clip = GetClipboardText();
                if !clip.is_null() {
                    if let Ok(text) = CStr::from_ptr(clip).to_str() {
                        cur.insert(buf, text, max_len, digits_only);
                    }
                }
            }

            if IsKeyPressed(KEY_HOME) {
                cur.move_to(0, shift);
            }
            if IsKeyPressed(KEY_END) {
                cur.move_to(buf.len(), shift);
            }
        }

        for _ in 0..self.key_left.fires(KEY_LEFT, dt) {
            cur.left(buf, ctrl, shift);
        }
        for _ in 0..self.key_right.fires(KEY_RIGHT, dt) {
            cur.right(buf, ctrl, shift);
        }
        for _ in 0..self.key_backspace.fires(KEY_BACKSPACE, dt) {
            cur.backspace(buf, ctrl);
        }
        for _ in 0..self.key_delete.fires(KEY_DELETE, dt) {
            cur.delete(buf);
        }

        // Keep the caret solid while typing/moving; blink when idle.
        if self.cursor != cursor_before || buf.len() != len_before {
            self.caret_blink = 0.0;
        } else {
            self.caret_blink += dt;
        }

        if unsafe { IsKeyPressed(KEY_ENTER) } {
            self.focus = TextFieldFocus::None;
        }
    }

    /// Mouse editing for a text field: click places the caret, Shift+click
    /// extends the selection, drag selects, double-click selects all.
    /// Call after focus has been updated for this frame's click.
    #[allow(clippy::too_many_arguments)]
    fn field_mouse(
        &mut self,
        field: TextFieldFocus,
        fonts: &UiFonts,
        text_x: f32,
        size: f32,
        mouse: Vector2,
        pressed_in_field: bool,
        mouse_down: bool,
    ) {
        let buf = match field {
            TextFieldFocus::PlayerName => &self.player_name,
            TextFieldFocus::DirectAddr => &self.direct_addr,
            TextFieldFocus::HostName => &self.host_server_name,
            TextFieldFocus::HostPort => &self.host_port_str,
            TextFieldFocus::None => return,
        };
        if pressed_in_field {
            let idx = index_at_x(fonts, buf, size, mouse.x - text_x);
            let now = unsafe { GetTime() };
            let shift = unsafe { IsKeyDown(KEY_LEFT_SHIFT) || IsKeyDown(KEY_RIGHT_SHIFT) };
            let same_field = self.caret_focus == field;
            if same_field && now - self.last_click_t < 0.35 {
                self.cursor.select_all(buf);
                self.drag_select = false;
                self.last_click_t = -1.0;
            } else {
                if shift && same_field {
                    self.cursor.move_to(idx, true);
                } else {
                    self.cursor = TextCursor::at(idx);
                }
                self.drag_select = true;
                self.last_click_t = now;
            }
            self.caret_focus = field;
            self.caret_blink = 0.0;
        } else if self.drag_select && mouse_down && self.focus == field {
            let idx = index_at_x(fonts, buf, size, mouse.x - text_x);
            if idx != self.cursor.caret {
                self.cursor.move_to(idx, true);
                self.caret_blink = 0.0;
            }
        }
        if !mouse_down {
            self.drag_select = false;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MainMenuAction {
    None,
    HostMatch {
        server_name: String,
        port: u16,
        fill_bots: bool,
        options: ServerOptions,
    },
    JoinAddr(String),
    ScanLan,
    StartSandbox,
    OpenSettings,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LobbyAction {
    None,
    SelectChampion(ChampionId),
    SwitchTeam,
    ToggleReady,
    ToggleFillBots,
    SetOptions(ServerOptions),
    LeaveLobby,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseAction {
    None,
    Resume,
    OpenSettings,
    MainMenu,
    SwitchTeam,
    ChangeChampion,
    Surrender,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmAction {
    None,
    Confirm,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerAction {
    None,
    Pick(ChampionId),
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    Open,
    Changed,
    Closed,
}

const FIELD_FULL_RED: Color = Color::rgb(226, 72, 58);

/// Whether a field's buffer has reached its character limit.
fn field_full(field: TextFieldFocus, text: &str) -> bool {
    text.len() >= field.limits().0
}

/// Input box border: red when full, bright bronze when focused.
fn field_border(focused: bool, full: bool) -> Color {
    if full {
        FIELD_FULL_RED
    } else if focused {
        BRONZE_HI
    } else {
        BRONZE
    }
}

/// X offset of byte index `idx` within `text` as drawn by `draw_field_text`.
fn text_x_at(fonts: &UiFonts, text: &str, idx: usize, size: f32) -> f32 {
    let idx = idx.min(text.len());
    if idx == 0 { 0.0 } else { fonts.measure_medium(&text[..idx], size) }
}

/// Byte index in `text` whose caret position is closest to `rel_x`.
fn index_at_x(fonts: &UiFonts, text: &str, size: f32, rel_x: f32) -> usize {
    let mut best = 0;
    let mut best_d = f32::MAX;
    for i in 0..=text.len() {
        let d = (text_x_at(fonts, text, i, size) - rel_x).abs();
        if d < best_d {
            best_d = d;
            best = i;
        }
    }
    best
}

/// Draws a text field's value; when focused, `edit` is `(cursor, idle_secs)`:
/// the selection is highlighted and a blinking caret bar is drawn.
fn draw_field_text(fonts: &UiFonts, text: &str, edit: Option<(TextCursor, f32)>, x: f32, y: f32, size: f32) {
    let Some((cur, idle)) = edit else {
        fonts.draw_medium(text, x, y, size, Color::WHITE);
        return;
    };
    let top = (y + size * 0.02).round() as i32;
    let h = size.round() as i32;
    if let Some((start, end)) = cur.selection() {
        let x0 = x + text_x_at(fonts, text, start, size);
        let x1 = x + text_x_at(fonts, text, end, size);
        unsafe {
            DrawRectangle(x0.round() as i32, top, (x1 - x0).round().max(1.0) as i32, h, Color::rgba(154, 126, 78, 150));
        }
    }
    fonts.draw_medium(text, x, y, size, Color::WHITE);
    if idle % 1.0 >= 0.6 {
        return;
    }
    let cx = x + text_x_at(fonts, text, cur.caret, size);
    let w = (size * 0.11).round().max(2.0) as i32;
    unsafe {
        DrawRectangle(cx.round() as i32, top, w, h, BRONZE_HI);
    }
}

fn rect_hit(x: i32, y: i32, w: i32, h: i32, m: Vector2) -> bool {
    m.x >= x as f32 && m.x <= (x + w) as f32 && m.y >= y as f32 && m.y <= (y + h) as f32
}

#[allow(clippy::too_many_arguments)]
const PCT_SLIDER_UI_SCALE: u8 = 0;
const PCT_SLIDER_MINIMAP: u8 = 1;
const PCT_SLIDER_CURSOR: u8 = 2;
const PCT_SLIDER_VOICE: u8 = 3;
const PCT_SLIDER_MIC: u8 = 4;

/// Value a percent slider currently shows (its pending drag value, if dragging).
fn pct_slider_value(ui_state: &SettingsUiState, id: u8, value: u16) -> u16 {
    match ui_state.pct_drag {
        Some((drag_id, pending)) if drag_id == id => pending,
        _ => value,
    }
}

/// Horizontal percent slider (`min..=max` in 5% steps) with `label` drawn to its
/// right. Click or drag anywhere on the track; returns the new value on release.
#[allow(clippy::too_many_arguments)]
fn draw_pct_slider(
    fonts: &UiFonts,
    ui_state: &mut SettingsUiState,
    id: u8,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    value: u16,
    min: u16,
    max: u16,
    label: &str,
    mouse: Vector2,
    clicked: bool,
    mouse_down: bool,
    s: f32,
) -> Option<u16> {
    let sc = |v: f32| (v * s).round() as i32;
    let label_w = sc(96.0);
    let track_x = x + sc(8.0);
    let track_w = (w - label_w - sc(16.0)).max(sc(40.0));
    let cy = y + h / 2;
    let track_h = sc(6.0);
    let span = (max - min).max(1) as f32;
    let to_x = |v: u16| track_x + ((v.clamp(min, max) - min) as f32 / span * track_w as f32).round() as i32;
    let from_x = |mx: f32| -> u16 {
        let t = ((mx - track_x as f32) / track_w as f32).clamp(0.0, 1.0);
        let raw = min as f32 + t * span;
        (((raw / 5.0).round() * 5.0) as u16).clamp(min, max)
    };

    let hit = rect_hit(track_x - sc(10.0), y, track_w + sc(20.0), h, mouse);
    let dragging = matches!(ui_state.pct_drag, Some((d, _)) if d == id);
    let mut committed = None;
    if clicked && hit {
        ui_state.pct_drag = Some((id, from_x(mouse.x)));
    } else if dragging {
        if mouse_down {
            ui_state.pct_drag = Some((id, from_x(mouse.x)));
        } else {
            committed = ui_state.pct_drag.take().map(|(_, v)| v);
        }
    }

    let shown = pct_slider_value(ui_state, id, value);
    let active = dragging || hit;
    let cur_x = to_x(shown);
    unsafe {
        DrawRectangle(x, y, w, h, Color::rgb(28, 25, 22));
        DrawRectangleLines(x, y, w, h, if active { BRONZE_HI } else { BRONZE });
        DrawRectangle(track_x, cy - track_h / 2, track_w, track_h, Color::rgb(44, 40, 36));
        DrawRectangle(track_x, cy - track_h / 2, (cur_x - track_x).max(0), track_h, Color::rgb(198, 160, 74));
        let r = if active { 8.0 * s } else { 6.8 * s };
        DrawCircle(cur_x, cy, r + 1.5 * s, Color::rgb(18, 16, 14));
        DrawCircle(cur_x, cy, r, Color::rgb(242, 212, 118));
    }
    let size = 14.0 * s;
    let lw = fonts.measure_medium(label, size);
    let lx = (x + w - label_w) as f32 + (label_w as f32 - lw) * 0.5;
    fonts.draw_medium(label, lx, cy as f32 - size * 0.55, size, if dragging { GOLD_TEXT } else { Color::WHITE });
    committed
}

/// Shortens `text` with "..." until it fits `max_w`.
fn fit_text(fonts: &UiFonts, text: &str, size: f32, max_w: f32) -> String {
    let mut out = text.to_string();
    let mut keep = text.chars().count();
    while keep > 0 && fonts.measure_bold(&out, size) > max_w {
        keep -= 1;
        out = text.chars().take(keep).collect::<String>() + "...";
    }
    out
}

fn draw_button(
    fonts: &UiFonts,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    label: &str,
    font_size: f32,
    accent: Color,
    mouse: Vector2,
    clicked: bool,
) -> bool {
    let hovered = rect_hit(x, y, w, h, mouse);
    let bg = if hovered {
        Color::rgba(
            accent.r.saturating_add(24),
            accent.g.saturating_add(24),
            accent.b.saturating_add(24),
            244,
        )
    } else {
        accent
    };
    let border = if hovered { BRONZE_HI } else { BRONZE };
    unsafe {
        DrawRectangle(x, y, w, h, bg);
        DrawRectangleLines(x, y, w, h, border);
    }
    let tw = fonts.measure_bold(label, font_size);
    fonts.draw_bold(
        label,
        x as f32 + (w as f32 - tw) * 0.5,
        y as f32 + (h as f32 - font_size) * 0.5,
        font_size,
        if hovered { GOLD_TEXT } else { Color::rgb(242, 236, 222) },
    );
    hovered && clicked
}

pub fn draw_main_menu(
    fonts: &UiFonts,
    state: &mut MainMenuState,
    settings: &mut GameSettings,
    lan_servers: &[DiscoveredServer],
    ui_scale: f32,
) -> MainMenuAction {
    state.poll_text_input();

    let sw = unsafe { GetScreenWidth() };
    let sh = unsafe { GetScreenHeight() };
    let mouse = unsafe { GetMousePosition() };
    let clicked = !state.settings_open && unsafe { IsMouseButtonPressed(MOUSE_BUTTON_LEFT) };
    let mouse_down = !state.settings_open && unsafe { IsMouseButtonDown(MOUSE_BUTTON_LEFT) };

    let s = ui_scale.min((sh as f32 - 32.0) / 560.0).max(0.75);
    let sc = |v: f32| (v * s).round() as i32;

    unsafe {
        DrawRectangle(0, 0, sw, sh, Color::rgba(8, 10, 14, 118));
    }

    // Top-right instant Language Selector (scalable to N languages in Language::ALL!)
    let lang_w = sc(136.0);
    let lang_h = sc(32.0);
    let lang_x = sw - lang_w - sc(16.0);
    let lang_y = sc(14.0);
    let lang_lbl = format!(
        "{}  [{}]",
        settings.language.native_name(),
        settings.language.short_tag()
    );
    if draw_button(
        fonts,
        lang_x,
        lang_y,
        lang_w,
        lang_h,
        &lang_lbl,
        14.0 * s,
        Color::rgb(46, 42, 36),
        mouse,
        clicked,
    ) {
        if Language::ALL.len() <= 2 {
            let old_default = settings.loc().default_player_name;
            settings.language = settings.language.next();
            if state.player_name == old_default {
                state.player_name = settings.loc().default_player_name.to_string();
            }
            settings.save();
        } else {
            state.lang_dropdown_open = !state.lang_dropdown_open;
        }
    }
    if state.lang_dropdown_open {
        for (i, &lang) in Language::ALL.iter().enumerate() {
            let dy = lang_y + lang_h + sc(4.0) + (i as i32) * sc(32.0);
            let item_lbl = format!("{} [{}]", lang.native_name(), lang.short_tag());
            if draw_button(
                fonts,
                lang_x,
                dy,
                lang_w,
                sc(30.0),
                &item_lbl,
                13.5 * s,
                if lang == settings.language {
                    Color::rgb(78, 62, 34)
                } else {
                    STONE_BG
                },
                mouse,
                clicked,
            ) {
                settings.language = lang;
                settings.save();
                state.lang_dropdown_open = false;
            }
        }
    }

    let loc = settings.loc();
    let mut action = MainMenuAction::None;

    match state.view {
        MenuSubView::Home => {
            let pw = sc(476.0);
            let ph = sc(488.0);
            let px = (sw - pw) / 2;
            let py = (sh - ph) / 2;

            unsafe {
                DrawRectangle(px, py, pw, ph, STONE_BG);
                DrawRectangle(px + 4, py + 4, pw - 8, ph - 8, STONE_INNER);
                DrawRectangleLines(px, py, pw, ph, BRONZE_HI);
                DrawRectangleLines(px + 3, py + 3, pw - 6, ph - 6, Color::rgb(78, 66, 48));
            }

            let title = "BOBA";
            let tsz = 48.0 * s;
            let tw = fonts.measure_bold(title, tsz);
            fonts.draw_bold(title, px as f32 + (pw as f32 - tw) * 0.5, py as f32 + 16.0 * s, tsz, GOLD_TEXT);

            let sw_t = fonts.measure_medium(loc.subtitle, 16.0 * s);
            fonts.draw_medium(
                loc.subtitle,
                px as f32 + (pw as f32 - sw_t) * 0.5,
                py as f32 + 66.0 * s,
                16.0 * s,
                Color::rgb(206, 196, 174),
            );

            let tag_w = fonts.measure_medium(loc.brand_tagline, 12.0 * s);
            fonts.draw_medium(
                loc.brand_tagline,
                px as f32 + (pw as f32 - tag_w) * 0.5,
                py as f32 + 88.0 * s,
                12.0 * s,
                Color::rgb(154, 146, 128),
            );

            let fx = px + sc(34.0);
            let fw = pw - sc(68.0);
            let fh = sc(34.0);
            let name_y = py + sc(132.0);

            if clicked {
                if rect_hit(fx, name_y, fw, fh, mouse) {
                    state.focus = TextFieldFocus::PlayerName;
                } else {
                    state.focus = TextFieldFocus::None;
                }
            }
            let focused = state.focus == TextFieldFocus::PlayerName;
            let full = field_full(TextFieldFocus::PlayerName, &state.player_name);
            fonts.draw_medium(loc.label_player_name, fx as f32, name_y as f32 - 19.0 * s, 14.0 * s, Color::rgb(196, 186, 164));
            unsafe {
                DrawRectangle(fx, name_y, fw, fh, Color::rgb(16, 14, 12));
                DrawRectangleLines(fx, name_y, fw, fh, field_border(focused, full));
            }
            state.field_mouse(TextFieldFocus::PlayerName, fonts, (fx + sc(10.0)) as f32, 17.0 * s, mouse, clicked && rect_hit(fx, name_y, fw, fh, mouse), mouse_down);
            draw_field_text(fonts, &state.player_name, focused.then_some((state.cursor, state.caret_blink)), (fx + sc(10.0)) as f32, name_y as f32 + 7.0 * s, 17.0 * s);

            let bh = sc(44.0);
            let bfs = 17.5 * s;
            if draw_button(fonts, fx, py + sc(186.0), fw, bh, loc.nav_play, bfs, Color::rgb(42, 74, 110), mouse, clicked) {
                state.view = MenuSubView::ServerBrowser;
                state.focus = TextFieldFocus::None;
                state.status_error = None;
                action = MainMenuAction::ScanLan;
            }
            if draw_button(fonts, fx, py + sc(240.0), fw, bh, loc.nav_host, bfs, Color::rgb(46, 86, 54), mouse, clicked) {
                state.view = MenuSubView::HostSetup;
                state.focus = TextFieldFocus::None;
                state.status_error = None;
            }
            if draw_button(fonts, fx, py + sc(294.0), fw, bh, loc.nav_sandbox, bfs, Color::rgb(68, 56, 42), mouse, clicked) {
                action = MainMenuAction::StartSandbox;
            }

            let half_w = (fw - sc(10.0)) / 2;
            if draw_button(fonts, fx, py + sc(354.0), half_w, sc(40.0), loc.nav_settings, 16.5 * s, Color::rgb(52, 56, 68), mouse, clicked) {
                action = MainMenuAction::OpenSettings;
            }
            if draw_button(fonts, fx + half_w + sc(10.0), py + sc(354.0), fw - half_w - sc(10.0), sc(40.0), loc.nav_quit, 16.5 * s, Color::rgb(78, 34, 32), mouse, clicked) {
                action = MainMenuAction::Quit;
            }

            if let Some(ref err) = state.status_error {
                let ew = fonts.measure_medium(err, 14.0 * s);
                fonts.draw_medium(
                    err,
                    px as f32 + (pw as f32 - ew) * 0.5,
                    py as f32 + ph as f32 - 36.0 * s,
                    14.0 * s,
                    Color::rgb(255, 112, 98),
                );
            }
        }

        MenuSubView::ServerBrowser => {
            let pw = sc(680.0).min(sw - 28);
            let ph = sc(526.0);
            let px = (sw - pw) / 2;
            let py = (sh - ph) / 2;

            unsafe {
                DrawRectangle(px, py, pw, ph, STONE_BG);
                DrawRectangle(px + 4, py + 4, pw - 8, ph - 8, STONE_INNER);
                DrawRectangleLines(px, py, pw, ph, BRONZE_HI);
            }

            let tw = fonts.measure_bold(loc.browser_title, 22.0 * s);
            fonts.draw_bold(
                loc.browser_title,
                px as f32 + (pw as f32 - tw) * 0.5,
                py as f32 + 16.0 * s,
                22.0 * s,
                GOLD_TEXT,
            );
            fonts.draw_medium(
                loc.browser_scanning,
                (px + sc(24.0)) as f32,
                py as f32 + 46.0 * s,
                13.0 * s,
                Color::rgb(152, 214, 158),
            );

            // Table header
            let tx = px + sc(22.0);
            let tw_box = pw - sc(44.0);
            let th_y = py + sc(68.0);
            let col_status_x = tx + sc(268.0);
            let col_players_x = tx + sc(384.0);
            let col_ping_x = tx + sc(468.0);
            let col_btn_x = tx + tw_box - sc(98.0);

            unsafe {
                DrawRectangle(tx, th_y, tw_box, sc(26.0), Color::rgb(42, 37, 32));
                DrawRectangleLines(tx, th_y, tw_box, sc(26.0), BRONZE);
            }
            fonts.draw_bold(loc.browser_col_name, (tx + sc(10.0)) as f32, (th_y + sc(6.0)) as f32, 13.0 * s, GOLD_TEXT);
            fonts.draw_bold(loc.browser_col_status, col_status_x as f32, (th_y + sc(6.0)) as f32, 13.0 * s, GOLD_TEXT);
            fonts.draw_bold(loc.browser_col_players, col_players_x as f32, (th_y + sc(6.0)) as f32, 13.0 * s, GOLD_TEXT);
            fonts.draw_bold(loc.browser_col_ping, col_ping_x as f32, (th_y + sc(6.0)) as f32, 13.0 * s, GOLD_TEXT);

            // Server list area
            let list_y = th_y + sc(28.0);
            let list_h = sc(244.0);
            unsafe {
                DrawRectangle(tx, list_y, tw_box, list_h, Color::rgb(16, 14, 12));
                DrawRectangleLines(tx, list_y, tw_box, list_h, Color::rgb(78, 68, 52));
            }

            if lan_servers.is_empty() {
                let ew = fonts.measure_medium(loc.browser_no_servers, 14.5 * s);
                fonts.draw_medium(
                    loc.browser_no_servers,
                    tx as f32 + (tw_box as f32 - ew) * 0.5,
                    list_y as f32 + list_h as f32 * 0.45,
                    14.5 * s,
                    Color::rgb(154, 146, 132),
                );
            } else {
                for (i, srv) in lan_servers.iter().take(5).enumerate() {
                    let ry = list_y + sc(6.0) + (i as i32) * sc(46.0);
                    let rh = sc(40.0);
                    unsafe {
                        DrawRectangle(tx + sc(6.0), ry, tw_box - sc(12.0), rh, Color::rgb(30, 26, 22));
                        DrawRectangleLines(tx + sc(6.0), ry, tw_box - sc(12.0), rh, Color::rgb(82, 72, 56));
                    }
                    fonts.draw_bold(&srv.server_name, (tx + sc(14.0)) as f32, (ry + sc(5.0)) as f32, 15.5 * s, Color::WHITE);
                    fonts.draw_medium(
                        &srv.connect_addr(),
                        (tx + sc(14.0)) as f32,
                        (ry + sc(23.0)) as f32,
                        11.5 * s,
                        Color::rgb(156, 148, 134),
                    );

                    let st_txt = if srv.in_game {
                        let m = srv.match_time_secs / 60;
                        let sec = srv.match_time_secs % 60;
                        format!("{} ({m:02}:{sec:02})", loc.browser_status_ingame)
                    } else {
                        loc.browser_status_lobby.to_string()
                    };
                    fonts.draw_medium(
                        &st_txt,
                        col_status_x as f32,
                        (ry + sc(12.0)) as f32,
                        13.5 * s,
                        if srv.in_game {
                            Color::rgb(242, 188, 92)
                        } else {
                            Color::rgb(112, 236, 138)
                        },
                    );

                    let pl_txt = if srv.fill_bots {
                        format!("{}/{} (+AI)", srv.human_players, srv.max_players)
                    } else {
                        format!("{}/{}", srv.human_players, srv.max_players)
                    };
                    fonts.draw_medium(&pl_txt, col_players_x as f32, (ry + sc(12.0)) as f32, 13.5 * s, Color::rgb(224, 218, 204));

                    let ping_txt = format!("{} ms", srv.ping_ms);
                    fonts.draw_bold(&ping_txt, col_ping_x as f32, (ry + sc(12.0)) as f32, 13.5 * s, Color::rgb(122, 238, 128));

                    if draw_button(
                        fonts,
                        col_btn_x,
                        ry + sc(5.0),
                        sc(86.0),
                        sc(30.0),
                        loc.browser_join,
                        14.0 * s,
                        Color::rgb(44, 88, 56),
                        mouse,
                        clicked,
                    ) {
                        action = MainMenuAction::JoinAddr(srv.connect_addr());
                    }
                }
            }

            // Direct IP row + Recent servers chips
            let dir_y = list_y + list_h + sc(24.0);
            let ip_w = tw_box - sc(132.0);
            let ip_h = sc(34.0);
            if clicked {
                if rect_hit(tx, dir_y, ip_w, ip_h, mouse) {
                    state.focus = TextFieldFocus::DirectAddr;
                } else {
                    state.focus = TextFieldFocus::None;
                }
            }
            let focused = state.focus == TextFieldFocus::DirectAddr;
            let full = field_full(TextFieldFocus::DirectAddr, &state.direct_addr);
            fonts.draw_medium(loc.label_server_addr, tx as f32, dir_y as f32 - 18.0 * s, 13.5 * s, Color::rgb(196, 186, 164));
            unsafe {
                DrawRectangle(tx, dir_y, ip_w, ip_h, Color::rgb(16, 14, 12));
                DrawRectangleLines(tx, dir_y, ip_w, ip_h, field_border(focused, full));
            }
            state.field_mouse(TextFieldFocus::DirectAddr, fonts, (tx + sc(10.0)) as f32, 16.0 * s, mouse, clicked && rect_hit(tx, dir_y, ip_w, ip_h, mouse), mouse_down);
            draw_field_text(fonts, &state.direct_addr, focused.then_some((state.cursor, state.caret_blink)), (tx + sc(10.0)) as f32, dir_y as f32 + 7.0 * s, 16.0 * s);

            if draw_button(
                fonts,
                tx + ip_w + sc(10.0),
                dir_y,
                sc(122.0),
                ip_h,
                loc.browser_direct_connect,
                14.5 * s,
                Color::rgb(42, 72, 108),
                mouse,
                clicked,
            ) {
                action = MainMenuAction::JoinAddr(state.direct_addr.clone());
            }

            // Recent IPs row
            let rec_y = dir_y + sc(42.0);
            if !settings.recent_servers.is_empty() {
                fonts.draw_medium(loc.browser_recent, tx as f32, (rec_y + sc(5.0)) as f32, 13.0 * s, Color::rgb(176, 168, 152));
                let mut rx = tx + sc(72.0);
                for rec in &settings.recent_servers {
                    let chip_w = (fonts.measure_medium(rec, 12.5 * s) + 18.0 * s).round() as i32;
                    if rx + chip_w <= tx + tw_box {
                        if draw_button(fonts, rx, rec_y, chip_w, sc(26.0), rec, 12.5 * s, Color::rgb(44, 40, 36), mouse, clicked) {
                            state.direct_addr = rec.clone();
                            action = MainMenuAction::JoinAddr(rec.clone());
                        }
                        rx += chip_w + sc(6.0);
                    }
                }
            }

            if let Some(ref err) = state.status_error {
                let ew = fonts.measure_medium(err, 13.5 * s);
                fonts.draw_medium(err, px as f32 + (pw as f32 - ew) * 0.5, (py + ph - sc(74.0)) as f32, 13.5 * s, Color::rgb(255, 112, 98));
            }

            // Footer buttons
            let foot_y = py + ph - sc(50.0);
            if draw_button(fonts, tx, foot_y, sc(148.0), sc(36.0), loc.browser_back, 15.0 * s, Color::rgb(64, 54, 46), mouse, clicked) {
                state.view = MenuSubView::Home;
                state.focus = TextFieldFocus::None;
            }
            if draw_button(fonts, tx + tw_box - sc(158.0), foot_y, sc(158.0), sc(36.0), loc.browser_refresh, 15.0 * s, Color::rgb(48, 66, 86), mouse, clicked) {
                action = MainMenuAction::ScanLan;
            }
        }

        MenuSubView::HostSetup => {
            let pw = sc(486.0);
            let ph = sc(486.0);
            let px = (sw - pw) / 2;
            let py = (sh - ph) / 2;

            unsafe {
                DrawRectangle(px, py, pw, ph, STONE_BG);
                DrawRectangle(px + 4, py + 4, pw - 8, ph - 8, STONE_INNER);
                DrawRectangleLines(px, py, pw, ph, BRONZE_HI);
            }

            let tw = fonts.measure_bold(loc.host_title, 22.0 * s);
            fonts.draw_bold(loc.host_title, px as f32 + (pw as f32 - tw) * 0.5, py as f32 + 18.0 * s, 22.0 * s, GOLD_TEXT);

            let fx = px + sc(30.0);
            let fw = pw - sc(60.0);
            let fh = sc(34.0);

            let sname_y = py + sc(82.0);
            let port_y = py + sc(152.0);
            let bots_y = py + sc(212.0);


            let name_w = fw - sc(86.0);
            if clicked {
                if rect_hit(fx, sname_y, name_w, fh, mouse) {
                    state.focus = TextFieldFocus::HostName;
                } else if rect_hit(fx, port_y, sc(140.0), fh, mouse) {
                    state.focus = TextFieldFocus::HostPort;
                } else {
                    state.focus = TextFieldFocus::None;
                }
            }

            // Server Name field + Random name preset cycler
            let f_name = state.focus == TextFieldFocus::HostName;
            let full_name = field_full(TextFieldFocus::HostName, &state.host_server_name);
            fonts.draw_medium(loc.label_server_name, fx as f32, sname_y as f32 - 19.0 * s, 14.0 * s, Color::rgb(196, 186, 164));
            unsafe {
                DrawRectangle(fx, sname_y, name_w, fh, Color::rgb(16, 14, 12));
                DrawRectangleLines(fx, sname_y, name_w, fh, field_border(f_name, full_name));
            }
            state.field_mouse(TextFieldFocus::HostName, fonts, (fx + sc(10.0)) as f32, 16.5 * s, mouse, clicked && rect_hit(fx, sname_y, name_w, fh, mouse), mouse_down);
            draw_field_text(fonts, &state.host_server_name, f_name.then_some((state.cursor, state.caret_blink)), (fx + sc(10.0)) as f32, sname_y as f32 + 7.0 * s, 16.5 * s);

            if draw_button(fonts, fx + name_w + sc(8.0), sname_y, sc(78.0), fh, "NEXT", 13.5 * s, Color::rgb(58, 52, 44), mouse, clicked) {
                if !loc.default_server_names.is_empty() {
                    state.server_name_idx = (state.server_name_idx + 1) % loc.default_server_names.len();
                    state.host_server_name = loc.default_server_names[state.server_name_idx].to_string();
                }
            }

            // Port field
            let f_port = state.focus == TextFieldFocus::HostPort;
            let full_port = field_full(TextFieldFocus::HostPort, &state.host_port_str);
            fonts.draw_medium(loc.label_port, fx as f32, port_y as f32 - 19.0 * s, 14.0 * s, Color::rgb(196, 186, 164));
            unsafe {
                DrawRectangle(fx, port_y, sc(140.0), fh, Color::rgb(16, 14, 12));
                DrawRectangleLines(fx, port_y, sc(140.0), fh, field_border(f_port, full_port));
            }
            state.field_mouse(TextFieldFocus::HostPort, fonts, (fx + sc(10.0)) as f32, 16.5 * s, mouse, clicked && rect_hit(fx, port_y, sc(140.0), fh, mouse), mouse_down);
            draw_field_text(fonts, &state.host_port_str, f_port.then_some((state.cursor, state.caret_blink)), (fx + sc(10.0)) as f32, port_y as f32 + 7.0 * s, 16.5 * s);

            // Fill bots toggle
            fonts.draw_medium(loc.host_fill_bots, fx as f32, bots_y as f32 + 9.0 * s, 15.0 * s, Color::rgb(228, 220, 204));
            if draw_button(
                fonts,
                fx + fw - sc(130.0),
                bots_y,
                sc(130.0),
                sc(36.0),
                if state.host_fill_bots { loc.set_on } else { loc.set_off },
                15.0 * s,
                if state.host_fill_bots { Color::rgb(46, 86, 54) } else { Color::rgb(58, 52, 46) },
                mouse,
                clicked,
            ) {
                state.host_fill_bots = !state.host_fill_bots;
            }

            // Host rules: mid-game champion / team swaps (off by default)
            let toggles = [
                (loc.host_champ_swap, state.host_options.allow_champion_swap, 0),
                (loc.host_team_swap, state.host_options.allow_team_swap, 1),
            ];
            for (i, (label, on, which)) in toggles.into_iter().enumerate() {
                let ty = bots_y + sc(46.0) * (i as i32 + 1);
                fonts.draw_medium(label, fx as f32, ty as f32 + 9.0 * s, 15.0 * s, Color::rgb(228, 220, 204));
                if draw_button(
                    fonts,
                    fx + fw - sc(130.0),
                    ty,
                    sc(130.0),
                    sc(36.0),
                    if on { loc.set_on } else { loc.set_off },
                    15.0 * s,
                    if on { Color::rgb(46, 86, 54) } else { Color::rgb(58, 52, 46) },
                    mouse,
                    clicked,
                ) {
                    let o = &mut state.host_options;
                    if which == 0 {
                        o.allow_champion_swap = !o.allow_champion_swap;
                    } else {
                        o.allow_team_swap = !o.allow_team_swap;
                    }
                }
            }

            if let Some(ref err) = state.status_error {
                let ew = fonts.measure_medium(err, 13.5 * s);
                fonts.draw_medium(err, px as f32 + (pw as f32 - ew) * 0.5, (py + ph - sc(84.0)) as f32, 13.5 * s, Color::rgb(255, 112, 98));
            }

            let foot_y = py + ph - sc(56.0);
            if draw_button(fonts, fx, foot_y, sc(136.0), sc(40.0), loc.browser_back, 15.5 * s, Color::rgb(64, 54, 46), mouse, clicked) {
                state.view = MenuSubView::Home;
                state.focus = TextFieldFocus::None;
            }
            if draw_button(
                fonts,
                fx + sc(148.0),
                foot_y,
                fw - sc(148.0),
                sc(40.0),
                loc.host_launch,
                16.5 * s,
                Color::rgb(44, 96, 56),
                mouse,
                clicked,
            ) {
                let port = state.host_port_str.trim().parse::<u16>().unwrap_or(DEFAULT_PORT);
                action = MainMenuAction::HostMatch {
                    server_name: state.host_server_name.clone(),
                    port,
                    fill_bots: state.host_fill_bots,
                    options: state.host_options,
                };
            }
        }
    }

    // Persist the player name once the field is no longer being edited. The
    // language's default name is stored as "" so it keeps following the language.
    if state.persist_player_name && state.focus != TextFieldFocus::PlayerName {
        let name = state.player_name.trim();
        let stored = if name == settings.loc().default_player_name { "" } else { name };
        if !name.is_empty() && stored != settings.player_name {
            settings.player_name = stored.to_string();
            settings.save();
        }
    }

    action
}

pub fn draw_settings_modal(
    fonts: &UiFonts,
    settings: &mut GameSettings,
    ui_state: &mut SettingsUiState,
    voice: Option<&mut VoiceChat>,
    ui_scale: f32,
) -> SettingsAction {
    let sw = unsafe { GetScreenWidth() };
    let sh = unsafe { GetScreenHeight() };
    let mouse = unsafe { GetMousePosition() };
    let raw_clicked = unsafe { IsMouseButtonPressed(MOUSE_BUTTON_LEFT) };
    let mouse_down = unsafe { IsMouseButtonDown(MOUSE_BUTTON_LEFT) };

    let s = ui_scale.min((sh as f32 - 24.0) / 600.0).max(0.72);
    let sc = |v: f32| (v * s).round() as i32;

    unsafe {
        DrawRectangle(0, 0, sw, sh, Color::rgba(6, 8, 12, 180));
    }

    let pw = sc(604.0).min(sw - 20);
    let ph = sc(586.0).min(sh - 20);
    let px = (sw - pw) / 2;
    let py = (sh - ph) / 2;

    unsafe {
        DrawRectangle(px, py, pw, ph, STONE_BG);
        DrawRectangle(px + 4, py + 4, pw - 8, ph - 8, STONE_INNER);
        DrawRectangleLines(px, py, pw, ph, BRONZE_HI);
    }

    let mut changed = false;
    let mut should_save = false;

    // Active keybind capture
    if let Some(target_act) = ui_state.rebinding {
        unsafe {
            if IsKeyPressed(KEY_ESCAPE) {
                ui_state.rebinding = None;
            } else if IsKeyPressed(KEY_BACKSPACE) || IsKeyPressed(KEY_DELETE) {
                settings.keys.set(target_act, 0);
                ui_state.rebinding = None;
                changed = true;
                should_save = true;
            } else {
                let mut captured = GetKeyPressed();
                if captured == 0 {
                    for mod_k in [
                        KEY_LEFT_SHIFT,
                        KEY_LEFT_CONTROL,
                        KEY_LEFT_ALT,
                        KEY_RIGHT_SHIFT,
                        KEY_RIGHT_CONTROL,
                        KEY_RIGHT_ALT,
                    ] {
                        if IsKeyPressed(mod_k) {
                            captured = mod_k;
                            break;
                        }
                    }
                }
                if captured != 0 && captured != KEY_ESCAPE {
                    settings.keys.set(target_act, captured);
                    ui_state.rebinding = None;
                    changed = true;
                    should_save = true;
                }
            }
        }
    }
    let clicked = raw_clicked && ui_state.rebinding.is_none();
    let loc = settings.loc();

    let tw = fonts.measure_bold(loc.settings_title, 22.0 * s);
    fonts.draw_bold(loc.settings_title, px as f32 + (pw as f32 - tw) * 0.5, py as f32 + 12.0 * s, 22.0 * s, GOLD_TEXT);

    // 5 Tabs: GRAPHICS | UI | CONTROLS | GAMEPLAY | AUDIO
    let tab_y = py + sc(42.0);
    let tab_h = sc(32.0);
    let tab_gap = sc(8.0);
    let tab_x = px + sc(24.0);
    let tab_w = (pw - sc(48.0) - tab_gap * 4) / 5;

    for (idx, (tab, lbl)) in [
        (SettingsTab::Graphics, loc.tab_graphics),
        (SettingsTab::Ui, loc.tab_ui),
        (SettingsTab::Controls, loc.tab_controls),
        (SettingsTab::Gameplay, loc.tab_gameplay),
        (SettingsTab::Audio, loc.tab_audio),
    ]
    .iter()
    .enumerate()
    {
        let tx = tab_x + (idx as i32) * (tab_w + tab_gap);
        if draw_button(
            fonts,
            tx,
            tab_y,
            tab_w,
            tab_h,
            lbl,
            13.5 * s,
            if ui_state.tab == *tab {
                Color::rgb(82, 66, 36)
            } else {
                Color::rgb(36, 32, 28)
            },
            mouse,
            clicked,
        ) {
            ui_state.tab = *tab;
            ui_state.reset_transient();
        }
    }

    let lx = (px + sc(24.0)) as f32;
    let lfs = 15.0 * s;
    let bfs = 14.0 * s;

    match ui_state.tab {
        SettingsTab::Graphics => {
            let fps_y = tab_y + tab_h + sc(18.0);
            fonts.draw_medium(loc.set_fps_limit, lx, fps_y as f32, lfs, Color::rgb(228, 220, 204));
            let readout = if settings.fps_unlimited {
                loc.set_unlimited.to_string()
            } else {
                format!("{} FPS", settings.fps_limit)
            };
            let rw = fonts.measure_bold(&readout, 16.5 * s);
            fonts.draw_bold(
                &readout,
                (px + pw - sc(24.0)) as f32 - rw,
                fps_y as f32 - 1.0 * s,
                16.5 * s,
                if settings.fps_unlimited { Color::rgb(112, 236, 142) } else { GOLD_TEXT },
            );

            let unlim_w = sc(102.0);
            let unlim_h = sc(30.0);
            let unlim_x = px + pw - sc(24.0) - unlim_w;
            let unlim_y = fps_y + sc(24.0);

            let track_x = px + sc(32.0);
            let track_w = (unlim_x - sc(18.0) - track_x).max(sc(180.0));
            let track_cy = unlim_y + unlim_h / 2;
            let track_h = sc(6.0).max(4);
            let min_f = GameSettings::FPS_MIN as f32;
            let max_f = GameSettings::FPS_MAX as f32;
            let span_f = max_f - min_f;

            let fps_to_x = |fps: u16| -> i32 {
                let t = ((fps as f32 - min_f) / span_f).clamp(0.0, 1.0);
                track_x + (t * track_w as f32).round() as i32
            };
            let x_to_fps = |mx: f32| -> u16 {
                let t = ((mx - track_x as f32) / track_w as f32).clamp(0.0, 1.0);
                (min_f + t * span_f).round() as u16
            };

            let mut hit_cp = false;
            let cp_label_y = track_cy + sc(14.0);
            for &cp in &GameSettings::FPS_CHECKPOINTS {
                let cx = fps_to_x(cp);
                let hw = sc(16.0);
                if clicked && rect_hit(cx - hw, track_cy + sc(10.0), hw * 2, sc(26.0), mouse) {
                    settings.fps_limit = cp;
                    settings.fps_unlimited = false;
                    ui_state.fps_dragging = false;
                    changed = true;
                    should_save = true;
                    hit_cp = true;
                    break;
                }
            }

            let track_hitbox = rect_hit(track_x - sc(10.0), track_cy - sc(13.0), track_w + sc(20.0), sc(23.0), mouse);
            if !hit_cp && clicked && track_hitbox {
                ui_state.fps_dragging = true;
                let mut val = x_to_fps(mouse.x);
                for &cp in &GameSettings::FPS_CHECKPOINTS {
                    if (mouse.x - fps_to_x(cp) as f32).abs() <= 7.0 * s {
                        val = cp;
                        break;
                    }
                }
                settings.fps_limit = val;
                settings.fps_unlimited = false;
                changed = true;
            } else if ui_state.fps_dragging {
                if mouse_down {
                    let new_fps = x_to_fps(mouse.x);
                    if settings.fps_limit != new_fps || settings.fps_unlimited {
                        settings.fps_limit = new_fps;
                        settings.fps_unlimited = false;
                        changed = true;
                    }
                } else {
                    ui_state.fps_dragging = false;
                    should_save = true;
                }
            }

            let cur_x = fps_to_x(settings.fps_limit);
            let fill_col = if settings.fps_unlimited { Color::rgb(82, 76, 66) } else { Color::rgb(198, 160, 74) };
            unsafe {
                DrawRectangle(track_x, track_cy - track_h / 2, track_w, track_h, Color::rgb(44, 40, 36));
                DrawRectangle(track_x, track_cy - track_h / 2, (cur_x - track_x).max(0), track_h, fill_col);
                DrawRectangleLines(track_x, track_cy - track_h / 2, track_w, track_h, Color::rgb(96, 84, 62));
            }
            for &cp in &GameSettings::FPS_CHECKPOINTS {
                let cx = fps_to_x(cp);
                let sel = !settings.fps_unlimited && settings.fps_limit == cp;
                let hov = rect_hit(cx - sc(16.0), track_cy - sc(10.0), sc(32.0), sc(36.0), mouse);
                unsafe {
                    DrawCircle(cx, track_cy, if sel { 4.2 * s } else { 3.0 * s }, if sel { GOLD_TEXT } else if hov { BRONZE_HI } else { Color::rgb(138, 122, 92) });
                }
                let lbl = format!("{cp}");
                let lw = fonts.measure_medium(&lbl, 12.0 * s);
                fonts.draw_medium(&lbl, cx as f32 - lw * 0.5, cp_label_y as f32, 12.0 * s, if sel { GOLD_TEXT } else if hov { Color::WHITE } else { Color::rgb(168, 158, 140) });
            }
            let thumb_r = if ui_state.fps_dragging || track_hitbox { 8.5 * s } else { 7.2 * s };
            unsafe {
                DrawCircle(cur_x, track_cy, thumb_r + 1.5 * s, Color::rgb(18, 16, 14));
                DrawCircle(cur_x, track_cy, thumb_r, if settings.fps_unlimited { Color::rgb(122, 114, 102) } else { Color::rgb(242, 212, 118) });
            }
            if draw_button(
                fonts,
                unlim_x,
                unlim_y,
                unlim_w,
                unlim_h,
                loc.set_unlimited,
                13.0 * s,
                if settings.fps_unlimited { Color::rgb(46, 94, 58) } else { Color::rgb(52, 48, 44) },
                mouse,
                clicked,
            ) {
                settings.fps_unlimited = !settings.fps_unlimited;
                ui_state.fps_dragging = false;
                changed = true;
                should_save = true;
            }

            let bx = px + sc(290.0);
            let bw = pw - sc(314.0);
            let rh = sc(38.0);
            let step = sc(50.0);
            let mut ry = fps_y + sc(90.0);

            fonts.draw_medium(loc.set_vsync, lx, ry as f32 + 9.0 * s, lfs, Color::rgb(228, 220, 204));
            if draw_button(fonts, bx, ry, bw, rh, if settings.vsync { loc.set_on } else { loc.set_off }, bfs, if settings.vsync { Color::rgb(46, 82, 54) } else { Color::rgb(58, 52, 46) }, mouse, clicked) {
                settings.vsync = !settings.vsync;
                changed = true;
                should_save = true;
            }
            ry += step;

            fonts.draw_medium(loc.set_display_mode, lx, ry as f32 + 9.0 * s, lfs, Color::rgb(228, 220, 204));
            if draw_button(fonts, bx, ry, bw, rh, if settings.borderless { loc.set_borderless } else { loc.set_windowed }, bfs, Color::rgb(52, 58, 74), mouse, clicked) {
                settings.borderless = !settings.borderless;
                changed = true;
                should_save = true;
            }
            ry += step;

            fonts.draw_medium(loc.set_shadows, lx, ry as f32 + 9.0 * s, lfs, Color::rgb(228, 220, 204));
            if draw_button(fonts, bx, ry, bw, rh, settings.shadows.label(loc), bfs, Color::rgb(54, 52, 62), mouse, clicked) {
                settings.shadows = settings.shadows.next();
                changed = true;
                should_save = true;
            }
            ry += step;

            fonts.draw_medium(loc.set_animated_env, lx, ry as f32 + 9.0 * s, lfs, Color::rgb(228, 220, 204));
            if draw_button(fonts, bx, ry, bw, rh, if settings.animated_env { loc.set_on } else { loc.set_static_eco }, bfs, if settings.animated_env { Color::rgb(46, 82, 54) } else { Color::rgb(58, 52, 46) }, mouse, clicked) {
                settings.animated_env = !settings.animated_env;
                changed = true;
                should_save = true;
            }
            ry += step;

            fonts.draw_medium(loc.set_eco_unfocused, lx, ry as f32 + 9.0 * s, lfs, Color::rgb(228, 220, 204));
            if draw_button(fonts, bx, ry, bw, rh, if settings.eco_unfocused { loc.set_on_cool } else { loc.set_off }, bfs, if settings.eco_unfocused { Color::rgb(46, 82, 54) } else { Color::rgb(58, 52, 46) }, mouse, clicked) {
                settings.eco_unfocused = !settings.eco_unfocused;
                changed = true;
                should_save = true;
            }
        }

        SettingsTab::Controls => {
            let mut ry = tab_y + tab_h + sc(12.0);
            // Per-slot Cast Mode selector (Q / W / E / R individually!)
            fonts.draw_bold(loc.set_cast_per_slot, lx, ry as f32, 13.5 * s, GOLD_TEXT);
            ry += sc(20.0);

            let slot_gap = sc(8.0);
            let slot_bw = (pw - sc(48.0) - slot_gap * 3) / 4;
            const SLOT_NAMES: [&str; 4] = ["Q", "W", "E", "R"];
            for i in 0..4 {
                let sx = px + sc(24.0) + (i as i32) * (slot_bw + slot_gap);
                let mode = settings.cast_modes[i];
                let lbl = format!("{}: {}", SLOT_NAMES[i], mode.short_tag());
                let bg = match mode {
                    CastMode::SmartCast => Color::rgb(46, 82, 54),
                    CastMode::QuickWithIndicator => Color::rgb(46, 66, 94),
                    CastMode::NormalClick => Color::rgb(74, 56, 40),
                };
                if draw_button(fonts, sx, ry, slot_bw, sc(28.0), &lbl, 13.0 * s, bg, mouse, clicked) {
                    settings.cast_modes[i] = mode.next();
                    changed = true;
                    should_save = true;
                }
            }
            ry += sc(36.0);

            fonts.draw_medium(loc.set_key_help, lx, ry as f32, 12.0 * s, Color::rgb(174, 166, 148));
            ry += sc(18.0);

            // 13 rebindable actions in compact 2-column layout so everything fits effortlessly!
            let col_gap = sc(16.0);
            let col_w = (pw - sc(48.0) - col_gap) / 2;
            let kbh = sc(28.0);
            let kb_step = sc(36.0);
            let btn_w = sc(96.0);

            for (idx, &act) in BindAction::ALL.iter().enumerate() {
                let col = (idx / 7) as i32;
                let row = (idx % 7) as i32;
                let cx = px + sc(24.0) + col * (col_w + col_gap);
                let cy = ry + row * kb_step;
                let is_listening = ui_state.rebinding == Some(act);
                let code = settings.keys.get(act);

                fonts.draw_medium(
                    act.label(loc),
                    cx as f32,
                    (cy + sc(6.0)) as f32,
                    13.0 * s,
                    if is_listening { GOLD_TEXT } else { Color::rgb(224, 216, 200) },
                );
                let btn_lbl = if is_listening {
                    loc.set_press_key.to_string()
                } else {
                    key_name(code, loc.set_unbound)
                };
                let btn_bg = if is_listening {
                    Color::rgb(122, 92, 32)
                } else if code == 0 {
                    Color::rgb(42, 36, 34)
                } else {
                    Color::rgb(52, 50, 46)
                };
                if draw_button(
                    fonts,
                    cx + col_w - btn_w,
                    cy,
                    btn_w,
                    kbh,
                    &btn_lbl,
                    12.5 * s,
                    btn_bg,
                    mouse,
                    clicked,
                ) {
                    ui_state.rebinding = Some(act);
                }
            }
        }

        SettingsTab::Gameplay => {
            let bx = px + sc(296.0);
            let bw = pw - sc(320.0);
            let rh = sc(36.0);
            let step = sc(46.0);
            let mut ry = tab_y + tab_h + sc(18.0);

            // 1. Language selector (iterates Language::ALL!)
            fonts.draw_bold(loc.set_language, lx, ry as f32 + 9.0 * s, lfs, GOLD_TEXT);
            let lang_btn = format!(
                "{} [{}]",
                settings.language.native_name(),
                settings.language.short_tag()
            );
            if draw_button(fonts, bx, ry, bw, rh, &lang_btn, bfs, Color::rgb(64, 56, 40), mouse, clicked) {
                settings.language = settings.language.next();
                changed = true;
                should_save = true;
            }
            ry += step;

            let loc = settings.loc();

            // 2. Quick Set All Cast Modes
            fonts.draw_medium(loc.set_cast_all, lx, ry as f32 + 9.0 * s, lfs, Color::rgb(228, 220, 204));
            if draw_button(fonts, bx, ry, bw, rh, settings.cast_modes[0].label(loc), bfs, Color::rgb(48, 66, 94), mouse, clicked) {
                let next_m = settings.cast_modes[0].next();
                settings.cast_modes = [next_m; 4];
                changed = true;
                should_save = true;
            }
            ry += step;

            // 3. Attack-Move on Cursor
            fonts.draw_medium(loc.set_attack_move_cursor, lx, ry as f32 + 9.0 * s, lfs, Color::rgb(228, 220, 204));
            if draw_button(
                fonts,
                bx,
                ry,
                bw,
                rh,
                if settings.attack_move_on_cursor { loc.set_on } else { loc.set_off },
                bfs,
                if settings.attack_move_on_cursor { Color::rgb(46, 82, 54) } else { Color::rgb(58, 52, 46) },
                mouse,
                clicked,
            ) {
                settings.attack_move_on_cursor = !settings.attack_move_on_cursor;
                changed = true;
                should_save = true;
            }
            ry += step;

            // 4. Target Champions Only (Toggle vs Hold)
            fonts.draw_medium(loc.set_tco_toggle, lx, ry as f32 + 9.0 * s, lfs, Color::rgb(228, 220, 204));
            if draw_button(
                fonts,
                bx,
                ry,
                bw,
                rh,
                if settings.target_champs_only_toggle { "Toggle" } else { "Hold" },
                bfs,
                Color::rgb(54, 54, 68),
                mouse,
                clicked,
            ) {
                settings.target_champs_only_toggle = !settings.target_champs_only_toggle;
                changed = true;
                should_save = true;
            }
            ry += step;

            // 5. Right-Click Minimap Move
            fonts.draw_medium(loc.set_minimap_move, lx, ry as f32 + 9.0 * s, lfs, Color::rgb(228, 220, 204));
            if draw_button(
                fonts,
                bx,
                ry,
                bw,
                rh,
                if settings.minimap_right_click_move { loc.set_on } else { loc.set_off },
                bfs,
                if settings.minimap_right_click_move { Color::rgb(46, 82, 54) } else { Color::rgb(58, 52, 46) },
                mouse,
                clicked,
            ) {
                settings.minimap_right_click_move = !settings.minimap_right_click_move;
                changed = true;
                should_save = true;
            }
        }

        SettingsTab::Audio => {
            let bx = px + sc(216.0);
            let bw = pw - sc(240.0);
            let rh = sc(36.0);
            let step = sc(46.0);
            let mut ry = tab_y + tab_h + sc(18.0);
            let label_col = Color::rgb(228, 220, 204);
            let devices = voice.as_ref().map(|v| v.devices()).unwrap_or_default();

            // 1-2. Devices: click cycles through the system default and every device found
            for (label, list, chosen) in [
                (loc.set_mic_device, &devices.mics, &mut settings.mic_device),
                (loc.set_speaker_device, &devices.speakers, &mut settings.speaker_device),
            ] {
                fonts.draw_medium(label, lx, ry as f32 + 9.0 * s, lfs, label_col);
                let shown = if chosen.is_empty() { loc.set_device_default } else { chosen.as_str() };
                let shown = fit_text(fonts, shown, 13.0 * s, (bw - sc(16.0)) as f32);
                if draw_button(fonts, bx, ry, bw, rh, &shown, 13.0 * s, Color::rgb(52, 58, 74), mouse, clicked) {
                    let next = list.iter().position(|d| d == chosen).map_or(0, |i| i + 1);
                    *chosen = list.get(next).cloned().unwrap_or_default();
                    changed = true;
                    should_save = true;
                }
                ry += step;
            }

            // 3-4. Volumes
            for (id, label, value, max) in [
                (PCT_SLIDER_MIC, loc.set_mic_volume, &mut settings.mic_volume_pct, GameSettings::MIC_VOLUME_MAX),
                (PCT_SLIDER_VOICE, loc.set_voice_volume, &mut settings.voice_volume_pct, GameSettings::VOICE_VOLUME_MAX),
            ] {
                fonts.draw_medium(label, lx, ry as f32 + 8.0 * s, lfs, label_col);
                let lbl = format!("{}%", pct_slider_value(ui_state, id, *value));
                if let Some(v) = draw_pct_slider(
                    fonts, ui_state, id, bx, ry, bw, rh, *value, 0, max, &lbl, mouse, clicked, mouse_down, s,
                ) {
                    *value = v;
                    changed = true;
                    should_save = true;
                }
                ry += step;
            }

            // 5. Tests and live microphone level
            if let Some(v) = voice {
                ry += sc(8.0);
                let status = v.test_status();
                let half = (pw - sc(60.0)) / 2;
                let left = px + sc(24.0);
                let recording = matches!(status, TestStatus::Recording(_));
                let mic_col = if recording { Color::rgb(150, 48, 40) } else { Color::rgb(46, 82, 54) };
                if draw_button(fonts, left, ry, half, rh, loc.set_mic_test, bfs, mic_col, mouse, clicked)
                    && status == TestStatus::Idle
                {
                    v.start_mic_test();
                }
                if draw_button(fonts, left + half + sc(12.0), ry, half, rh, loc.set_speaker_test, bfs, Color::rgb(46, 66, 94), mouse, clicked)
                    && status == TestStatus::Idle
                {
                    v.start_speaker_test();
                }
                ry += step;

                let meter_w = pw - sc(48.0);
                let level = v.mic_level().sqrt();
                unsafe {
                    DrawRectangle(left, ry, meter_w, sc(16.0), Color::rgb(28, 25, 22));
                    DrawRectangle(left, ry, (meter_w as f32 * level) as i32, sc(16.0), Color::rgb(86, 206, 108));
                    DrawRectangleLines(left, ry, meter_w, sc(16.0), BRONZE);
                }
                ry += sc(24.0);

                let warn = Color::rgb(240, 120, 96);
                let (text, col) = if v.mic_failed() {
                    (loc.voice_no_mic.to_string(), warn)
                } else if v.speaker_failed() {
                    (loc.voice_no_speaker.to_string(), warn)
                } else if v.mic_silent() {
                    (loc.voice_mic_silent.to_string(), warn)
                } else {
                    match status {
                        TestStatus::Recording(left) => (format!("{} {:.0}", loc.set_test_recording, left.ceil()), GOLD_TEXT),
                        TestStatus::Playing => (loc.set_test_playing.to_string(), GOLD_TEXT),
                        TestStatus::Idle => (loc.set_test_help.to_string(), Color::rgb(174, 166, 148)),
                    }
                };
                fonts.draw_medium(&text, lx, ry as f32, 13.5 * s, col);
            }
        }

        SettingsTab::Ui => {
            let bx = px + sc(296.0);
            let bw = pw - sc(320.0);
            let rh = sc(36.0);
            let step = sc(46.0);
            let mut ry = tab_y + tab_h + sc(18.0);

            // 1. UI Scale
            fonts.draw_medium(loc.set_ui_scale, lx, ry as f32 + 9.0 * s, lfs, Color::rgb(228, 220, 204));
            let ui_pct = pct_slider_value(ui_state, PCT_SLIDER_UI_SCALE, settings.ui_scale_pct);
            let scale_lbl = format!("{}% ({:.0}%)", ui_pct, GameSettings::ui_scale_for_pct(ui_pct, sw, sh) * 100.0);
            if let Some(v) = draw_pct_slider(
                fonts, ui_state, PCT_SLIDER_UI_SCALE, bx, ry, bw, rh, settings.ui_scale_pct,
                GameSettings::UI_SCALE_MIN, GameSettings::UI_SCALE_MAX, &scale_lbl, mouse, clicked, mouse_down, s,
            ) {
                settings.ui_scale_pct = v;
                changed = true;
                should_save = true;
            }
            ry += step;

            // 2. Minimap Size (independent of UI scale)
            fonts.draw_medium(loc.set_minimap_scale, lx, ry as f32 + 9.0 * s, lfs, Color::rgb(228, 220, 204));
            let mm_lbl = format!("{}%", pct_slider_value(ui_state, PCT_SLIDER_MINIMAP, settings.minimap_scale_pct));
            if let Some(v) = draw_pct_slider(
                fonts, ui_state, PCT_SLIDER_MINIMAP, bx, ry, bw, rh, settings.minimap_scale_pct,
                GameSettings::MINIMAP_SCALE_MIN, GameSettings::MINIMAP_SCALE_MAX, &mm_lbl, mouse, clicked, mouse_down, s,
            ) {
                settings.minimap_scale_pct = v;
                changed = true;
                should_save = true;
            }
            ry += step;

            // 3. Minimap Side
            fonts.draw_medium(loc.set_minimap_side, lx, ry as f32 + 9.0 * s, lfs, Color::rgb(228, 220, 204));
            let side_lbl = if settings.minimap_left { loc.set_side_left } else { loc.set_side_right };
            if draw_button(fonts, bx, ry, bw, rh, side_lbl, bfs, Color::rgb(52, 58, 74), mouse, clicked) {
                settings.minimap_left = !settings.minimap_left;
                changed = true;
                should_save = true;
            }
            ry += step;

            // 4. Healthbar Label Mode
            fonts.draw_medium(loc.set_name_mode, lx, ry as f32 + 8.0 * s, lfs, Color::rgb(228, 220, 204));
            if draw_button(
                fonts,
                bx,
                ry,
                bw,
                rh,
                settings.name_display.label(loc),
                bfs,
                Color::rgb(62, 54, 44),
                mouse,
                clicked,
            ) {
                settings.name_display = settings.name_display.next();
                changed = true;
                should_save = true;
            }
            ry += step;

            // 5. Cursor Size
            fonts.draw_medium(loc.set_cursor_scale, lx, ry as f32 + 8.0 * s, lfs, Color::rgb(228, 220, 204));
            let cur_lbl = format!("{}%", pct_slider_value(ui_state, PCT_SLIDER_CURSOR, settings.cursor_scale_pct));
            if let Some(v) = draw_pct_slider(
                fonts, ui_state, PCT_SLIDER_CURSOR, bx, ry, bw, rh, settings.cursor_scale_pct,
                GameSettings::CURSOR_SCALE_MIN, GameSettings::CURSOR_SCALE_MAX, &cur_lbl, mouse, clicked, mouse_down, s,
            ) {
                settings.cursor_scale_pct = v;
                changed = true;
                should_save = true;
            }
            ry += step;

            // 6. Lock Mouse to Window (matches only)
            fonts.draw_medium(loc.set_lock_mouse, lx, ry as f32 + 8.0 * s, lfs, Color::rgb(228, 220, 204));
            let lock_lbl = if settings.lock_mouse { loc.set_on } else { loc.set_off };
            let lock_col = if settings.lock_mouse { Color::rgb(46, 86, 54) } else { Color::rgb(58, 52, 46) };
            if draw_button(fonts, bx, ry, bw, rh, lock_lbl, bfs, lock_col, mouse, clicked) {
                settings.lock_mouse = !settings.lock_mouse;
                changed = true;
                should_save = true;
            }
        }
    }

    let loc = settings.loc();
    let foot_y = py + ph - sc(50.0);
    let foot_h = sc(38.0);
    if ui_state.tab == SettingsTab::Controls {
        let half = (pw - sc(60.0)) / 2;
        if draw_button(fonts, px + sc(24.0), foot_y, half, foot_h, loc.set_reset_controls, 15.0 * s, Color::rgb(78, 52, 42), mouse, clicked) {
            settings.keys = KeyBindings::default();
            settings.cast_modes = [CastMode::QuickWithIndicator; 4];
            ui_state.rebinding = None;
            changed = true;
            should_save = true;
        }
        if draw_button(fonts, px + sc(36.0) + half, foot_y, half, foot_h, loc.set_save_close, 16.0 * s, Color::rgb(46, 92, 56), mouse, clicked) {
            ui_state.reset_transient();
            settings.save();
            return SettingsAction::Closed;
        }
    } else if draw_button(fonts, px + sc(140.0), foot_y, pw - sc(280.0), foot_h, loc.set_save_close, 16.0 * s, Color::rgb(46, 92, 56), mouse, clicked) {
        ui_state.reset_transient();
        settings.save();
        return SettingsAction::Closed;
    }

    if should_save {
        settings.save();
    }
    if changed {
        SettingsAction::Changed
    } else {
        SettingsAction::Open
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_lobby_screen(
    fonts: &UiFonts,
    loc: &'static Locale,
    lobby: Option<&LobbyState>,
    my_slot_id: Option<u32>,
    is_host: bool,
    host_port: u16,
    ping_ms: u32,
    connecting_to: Option<&str>,
    ui_scale: f32,
) -> LobbyAction {
    let sw = unsafe { GetScreenWidth() };
    let sh = unsafe { GetScreenHeight() };
    let mouse = unsafe { GetMousePosition() };
    let clicked = unsafe { IsMouseButtonPressed(MOUSE_BUTTON_LEFT) };
    let mut action = LobbyAction::None;

    let s = ui_scale.clamp(0.85, 1.85);
    let sc = |v: f32| (v * s).round() as i32;

    let top_h = sc(58.0);
    unsafe {
        DrawRectangle(0, 0, sw, top_h, Color::rgba(22, 19, 16, 224));
        DrawRectangleLines(0, top_h - 1, sw, 1, BRONZE);
    }
    let srv_title = lobby
        .map(|l| l.server_name.as_str())
        .filter(|n| !n.is_empty())
        .unwrap_or("BOBA 3v3 ARAM");
    let header = if let Some(addr) = connecting_to {
        format!("{} {addr}...", loc.lobby_connecting)
    } else if is_host {
        format!("{srv_title}  -  {} UDP :{host_port}   |   Ping: {ping_ms} ms", loc.lobby_header_host)
    } else {
        format!("{srv_title}  -  {}   |   Ping: {ping_ms} ms", loc.lobby_header_client)
    };
    fonts.draw_bold(&header, sc(18.0) as f32, sc(16.0) as f32, 19.0 * s, GOLD_TEXT);

    if let Some(l) = lobby {
        if let Some(cd) = l.countdown_secs {
            let msg = format!("{} {:.1}s", loc.lobby_starting_in, cd.max(0.0));
            let mw = fonts.measure_bold(&msg, 24.0 * s);
            fonts.draw_bold(&msg, (sw as f32 - mw) * 0.5, sc(14.0) as f32, 24.0 * s, Color::rgb(112, 245, 138));
        }
    }

    if draw_button(fonts, sw - sc(144.0), sc(11.0), sc(128.0), sc(36.0), loc.lobby_leave, 15.5 * s, Color::rgb(82, 36, 34), mouse, clicked) {
        action = LobbyAction::LeaveLobby;
    }

    let (my_champ, my_ready, fill_bots, options) = lobby
        .map(|l| {
            let mine = my_slot_id.and_then(|sid| l.slots.iter().find(|s| s.slot_id == sid));
            (
                mine.map_or(ChampionId::Mongo, |s| s.champion),
                mine.is_some_and(|s| s.ready),
                l.fill_bots,
                l.options,
            )
        })
        .unwrap_or((ChampionId::Mongo, false, true, ServerOptions::default()));
    // Only the player who created the server may change its settings.
    let settings_host = lobby.is_some_and(|l| l.host_slot_id.is_some() && l.host_slot_id == my_slot_id);

    let col_w = sc(276.0).min((sw / 3) - 24);
    let col_y = top_h + sc(16.0);
    let col_h = sc(264.0);
    draw_team_column(fonts, loc, sc(18.0), col_y, col_w, col_h, loc.lobby_team_blue, Team::Blue, Color::rgb(52, 128, 218), lobby, my_slot_id, s);
    draw_team_column(fonts, loc, sw - col_w - sc(18.0), col_y, col_w, col_h, loc.lobby_team_red, Team::Red, Color::rgb(208, 56, 52), lobby, my_slot_id, s);

    let bar_h = sc(148.0);
    let bar_y = sh - bar_h - sc(10.0);

    // Champion info card
    let info_y = col_y + col_h + sc(12.0);
    let info_h = (bar_y - info_y - sc(12.0)).max(sc(110.0));
    let meta = my_champ.meta();
    let cloc = loc.champion(my_champ);
    unsafe {
        DrawRectangle(sc(18.0), info_y, col_w, info_h, STONE_BG);
        DrawRectangleLines(sc(18.0), info_y, col_w, info_h, BRONZE);
    }
    fonts.draw_bold(meta.name, sc(28.0) as f32, (info_y + sc(8.0)) as f32, 20.0 * s, GOLD_TEXT);
    fonts.draw_medium(cloc.title, sc(28.0) as f32, (info_y + sc(30.0)) as f32, 14.0 * s, Color::rgb(196, 186, 166));
    fonts.draw_medium(&format!("P: {}", cloc.passive_name), sc(28.0) as f32, (info_y + sc(52.0)) as f32, 13.0 * s, Color::rgb(142, 232, 168));
    for (i, k) in ["Q", "W", "E", "R"].iter().enumerate() {
        let ly = info_y + sc(70.0) + (i as i32) * sc(18.0);
        if ly + sc(16.0) < info_y + info_h {
            fonts.draw_medium(&format!("{k}: {}", cloc.spells[i].name), sc(28.0) as f32, ly as f32, 13.0 * s, Color::rgb(228, 222, 206));
        }
    }

    // Bottom champion selector bar
    let bar_x = sc(18.0);
    let bar_w = sw - sc(36.0);
    unsafe {
        DrawRectangle(bar_x, bar_y, bar_w, bar_h, STONE_BG);
        DrawRectangle(bar_x + 3, bar_y + 3, bar_w - 6, bar_h - 6, STONE_INNER);
        DrawRectangleLines(bar_x, bar_y, bar_w, bar_h, BRONZE_HI);
    }

    let gap = sc(8.0);
    let card_w = ((bar_w - sc(28.0) - gap * 9) / 10).max(70);
    let card_h = sc(74.0);
    let cy = bar_y + sc(12.0);
    for (idx, champ) in ChampionId::ALL.iter().enumerate() {
        let cx = bar_x + sc(14.0) + (idx as i32) * (card_w + gap);
        if draw_champion_card(fonts, loc, *champ, cx, cy, card_w, card_h, *champ == my_champ, true, mouse, clicked, s) {
            action = LobbyAction::SelectChampion(*champ);
        }
    }

    let ctrl_y = bar_y + sc(96.0);
    let ctrl_h = sc(38.0);
    // Switch Team + three server-setting buttons share the space left of READY.
    // Settings buttons only react for the host; everyone else sees them read-only.
    let gap = sc(10.0);
    let left_w = bar_w - sc(258.0) - sc(14.0) - sc(14.0);
    let btn_w = ((left_w - gap * 3) / 4).min(sc(190.0));
    let btn_fs = (15.0 * s).min(btn_w as f32 * 0.085);
    let bx = |i: i32| bar_x + sc(14.0) + i * (btn_w + gap);
    if draw_button(fonts, bx(0), ctrl_y, btn_w, ctrl_h, loc.lobby_switch_team, btn_fs, Color::rgb(52, 62, 86), mouse, clicked) {
        action = LobbyAction::SwitchTeam;
    }
    let host_clicked = clicked && settings_host;
    let on_off = |on: bool| if on { Color::rgb(52, 74, 58) } else { Color::rgb(58, 50, 44) };
    let bots_lbl = if fill_bots { loc.lobby_bots_yes } else { loc.lobby_bots_no };
    if draw_button(fonts, bx(1), ctrl_y, btn_w, ctrl_h, bots_lbl, btn_fs, on_off(fill_bots), mouse, host_clicked) {
        action = LobbyAction::ToggleFillBots;
    }
    let champ_lbl = if options.allow_champion_swap { loc.lobby_champ_swap_on } else { loc.lobby_champ_swap_off };
    if draw_button(fonts, bx(2), ctrl_y, btn_w, ctrl_h, champ_lbl, btn_fs, on_off(options.allow_champion_swap), mouse, host_clicked) {
        action = LobbyAction::SetOptions(ServerOptions { allow_champion_swap: !options.allow_champion_swap, ..options });
    }
    let team_lbl = if options.allow_team_swap { loc.lobby_team_swap_on } else { loc.lobby_team_swap_off };
    if draw_button(fonts, bx(3), ctrl_y, btn_w, ctrl_h, team_lbl, btn_fs, on_off(options.allow_team_swap), mouse, host_clicked) {
        action = LobbyAction::SetOptions(ServerOptions { allow_team_swap: !options.allow_team_swap, ..options });
    }
    let ready_lbl = if my_ready { loc.lobby_cancel_ready } else { loc.lobby_ready_btn };
    let ready_bg = if my_ready { Color::rgb(118, 68, 32) } else { Color::rgb(42, 108, 56) };
    if draw_button(fonts, bar_x + bar_w - sc(258.0), ctrl_y, sc(244.0), ctrl_h, ready_lbl, 16.5 * s, ready_bg, mouse, clicked) {
        action = LobbyAction::ToggleReady;
    }

    action
}

#[allow(clippy::too_many_arguments)]
fn draw_team_column(
    fonts: &UiFonts,
    loc: &Locale,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    title: &str,
    team: Team,
    team_col: Color,
    lobby: Option<&LobbyState>,
    my_slot_id: Option<u32>,
    s: f32,
) {
    let sc = |v: f32| (v * s).round() as i32;
    unsafe {
        DrawRectangle(x, y, w, h, STONE_BG);
        DrawRectangle(x + 2, y + 2, w - 4, sc(30.0), Color::rgba(team_col.r / 2, team_col.g / 2, team_col.b / 2, 220));
        DrawRectangleLines(x, y, w, h, BRONZE);
    }
    fonts.draw_bold(title, (x + sc(12.0)) as f32, (y + sc(7.0)) as f32, 17.0 * s, Color::WHITE);

    let team_slots: Vec<_> = lobby
        .map(|l| l.slots.iter().filter(|s| s.team == team).collect())
        .unwrap_or_default();

    for i in 0..3 {
        let sy = y + sc(40.0) + (i as i32) * sc(72.0);
        let sh = sc(62.0);
        unsafe {
            DrawRectangle(x + sc(10.0), sy, w - sc(20.0), sh, STONE_INNER);
            DrawRectangleLines(x + sc(10.0), sy, w - sc(20.0), sh, Color::rgb(82, 72, 58));
        }
        if let Some(slot) = team_slots.get(i) {
            let is_me = my_slot_id == Some(slot.slot_id);
            let name_col = if is_me { GOLD_TEXT } else if slot.is_bot { Color::rgb(174, 182, 194) } else { Color::WHITE };
            let is_host = lobby.is_some_and(|l| l.host_slot_id == Some(slot.slot_id));
            let label = match (is_me, is_host) {
                (true, true) => format!("{} {} {}", slot.name, loc.lobby_host_tag, loc.lobby_you_tag),
                (true, false) => format!("{} {}", slot.name, loc.lobby_you_tag),
                (false, true) => format!("{} {}", slot.name, loc.lobby_host_tag),
                (false, false) => slot.name.clone(),
            };
            fonts.draw_bold(&label, (x + sc(18.0)) as f32, (sy + sc(8.0)) as f32, 15.0 * s, name_col);
            fonts.draw_medium(slot.champion.meta().name, (x + sc(18.0)) as f32, (sy + sc(32.0)) as f32, 14.0 * s, Color::rgb(206, 196, 174));
            let status = if slot.is_bot {
                loc.lobby_status_bot
            } else if slot.ready {
                loc.lobby_status_ready
            } else {
                loc.lobby_status_picking
            };
            let scol = if slot.ready { Color::rgb(106, 236, 132) } else { Color::rgb(214, 182, 92) };
            let sw = fonts.measure_bold(status, 13.0 * s);
            fonts.draw_bold(status, (x + w - sc(18.0)) as f32 - sw, (sy + sc(22.0)) as f32, 13.0 * s, scol);
        } else {
            fonts.draw_medium(loc.lobby_empty_slot, (x + sc(18.0)) as f32, (sy + sc(22.0)) as f32, 14.0 * s, Color::rgb(112, 106, 98));
        }
    }
}

pub fn draw_top_match_banner(
    fonts: &UiFonts,
    loc: &Locale,
    blue_kills: u16,
    red_kills: u16,
    time_secs: f32,
    ui_scale: f32,
) {
    let sw = unsafe { GetScreenWidth() };
    let s = ui_scale;
    let sc = |v: f32| (v * s).round() as i32;
    let bw = sc(244.0);
    let bh = sc(34.0);
    let bx = (sw - bw) / 2;
    let by = sc(8.0);

    let mins = (time_secs as u32) / 60;
    let secs = (time_secs as u32) % 60;
    let clock = format!("{mins:02}:{secs:02}");

    unsafe {
        DrawRectangle(bx, by, bw, bh, STONE_BG);
        DrawRectangleLines(bx, by, bw, bh, BRONZE);
    }

    let bk = format!("{blue_kills}");
    let rk = format!("{red_kills}");
    let cw = fonts.measure_bold(&clock, 18.0 * s);
    fonts.draw_bold(&clock, bx as f32 + (bw as f32 - cw) * 0.5, (by + sc(7.0)) as f32, 18.0 * s, Color::rgb(236, 228, 208));

    fonts.draw_bold(loc.hud_blue_short, (bx + sc(12.0)) as f32, (by + sc(9.0)) as f32, 14.0 * s, Color::rgb(82, 174, 255));
    fonts.draw_bold(&bk, (bx + sc(64.0)) as f32, (by + sc(6.0)) as f32, 20.0 * s, Color::rgb(116, 198, 255));

    let rw = fonts.measure_bold(&rk, 20.0 * s);
    fonts.draw_bold(&rk, (bx + bw - sc(64.0)) as f32 - rw, (by + sc(6.0)) as f32, 20.0 * s, Color::rgb(252, 98, 88));
    let rl_w = fonts.measure_bold(loc.hud_red_short, 14.0 * s);
    fonts.draw_bold(loc.hud_red_short, (bx + bw - sc(12.0)) as f32 - rl_w, (by + sc(9.0)) as f32, 14.0 * s, Color::rgb(236, 78, 70));
}

pub struct ScoreboardRow {
    pub name: String,
    pub champ_name: &'static str,
    pub team: Team,
    pub kills: u16,
    pub deaths: u16,
    pub alive: bool,
    pub respawn_timer: f32,
    pub hp_ratio: f32,
    pub is_me: bool,
}

pub fn build_online_scoreboard(
    roster: &[MatchPlayerInfo],
    units: &[NetUnit],
    my_net_id: Option<u32>,
) -> Vec<ScoreboardRow> {
    roster
        .iter()
        .map(|r| {
            let u = units.iter().find(|u| u.net_id == r.net_id);
            ScoreboardRow {
                name: r.name.clone(),
                champ_name: r.champion.meta().name,
                team: r.team,
                kills: u.map_or(0, |u| u.kills()),
                deaths: u.map_or(0, |u| u.deaths()),
                alive: u.is_some_and(|u| u.alive()),
                respawn_timer: u.map_or(0.0, |u| u.respawn_timer()),
                hp_ratio: u.map_or(0.0, |u| (u.hp() / u.max_hp().max(1.0)).clamp(0.0, 1.0)),
                is_me: my_net_id == Some(r.net_id),
            }
        })
        .collect()
}

pub fn draw_scoreboard(fonts: &UiFonts, loc: &Locale, rows: &[ScoreboardRow], ui_scale: f32) {
    let sw = unsafe { GetScreenWidth() };
    let sh = unsafe { GetScreenHeight() };
    let s = ui_scale.min((sw as f32 - 32.0) / 680.0);
    let sc = |v: f32| (v * s).round() as i32;
    let pw = sc(660.0);
    let ph = sc(290.0);
    let px = (sw - pw) / 2;
    let py = (sh - ph) / 2 - sc(20.0);

    unsafe {
        DrawRectangle(px, py, pw, ph, Color::rgba(28, 24, 20, 242));
        DrawRectangleLines(px, py, pw, ph, BRONZE_HI);
    }

    let tw = fonts.measure_bold(loc.hud_scoreboard_title, 20.0 * s);
    fonts.draw_bold(loc.hud_scoreboard_title, px as f32 + (pw as f32 - tw) * 0.5, (py + sc(10.0)) as f32, 20.0 * s, GOLD_TEXT);

    let col_w = (pw - sc(36.0)) / 2;
    for (ci, (team, label, col)) in [
        (Team::Blue, loc.lobby_team_blue, Color::rgb(78, 168, 248)),
        (Team::Red, loc.lobby_team_red, Color::rgb(236, 78, 70)),
    ]
    .iter()
    .enumerate()
    {
        let cx = px + sc(12.0) + (ci as i32) * (col_w + sc(12.0));
        let cy = py + sc(44.0);
        fonts.draw_bold(label, (cx + sc(8.0)) as f32, cy as f32, 16.0 * s, *col);

        let mut ry = cy + sc(26.0);
        for r in rows.iter().filter(|r| r.team == *team) {
            let rh = sc(56.0);
            unsafe {
                DrawRectangle(cx, ry, col_w, rh, STONE_INNER);
                DrawRectangleLines(cx, ry, col_w, rh, if r.is_me { GOLD_TEXT } else { Color::rgb(72, 64, 54) });
            }
            fonts.draw_bold(&r.name, (cx + sc(10.0)) as f32, (ry + sc(6.0)) as f32, 16.0 * s, if r.is_me { GOLD_TEXT } else { Color::WHITE });
            fonts.draw_medium(r.champ_name, (cx + sc(10.0)) as f32, (ry + sc(26.0)) as f32, 13.0 * s, Color::rgb(196, 186, 166));
            let kd = format!("{} / {}", r.kills, r.deaths);
            let kdw = fonts.measure_bold(&kd, 17.0 * s);
            fonts.draw_bold(&kd, (cx + col_w - sc(12.0)) as f32 - kdw, (ry + sc(8.0)) as f32, 17.0 * s, Color::rgb(245, 226, 152));

            let status = if r.alive { loc.hud_alive.to_string() } else { format!("{:.0}s", r.respawn_timer.ceil()) };
            let stw = fonts.measure_medium(&status, 13.0 * s);
            fonts.draw_medium(&status, (cx + col_w - sc(12.0)) as f32 - stw, (ry + sc(30.0)) as f32, 13.0 * s, if r.alive { Color::rgb(106, 232, 128) } else { Color::rgb(242, 92, 82) });

            unsafe {
                DrawRectangle(cx + sc(10.0), ry + sc(45.0), col_w - sc(20.0), sc(5.0), Color::rgb(46, 18, 16));
                DrawRectangle(cx + sc(10.0), ry + sc(45.0), ((col_w - sc(20.0)) as f32 * r.hp_ratio) as i32, sc(5.0), *col);
            }
            ry += sc(66.0);
        }
    }
}

/// `team_swap` / `champ_swap`: show "Switch Team" / "Change Champion" (online
/// match where the host allows it).
/// `surrender`: show "Surrender" (online matches only).
pub fn draw_pause_menu(fonts: &UiFonts, loc: &Locale, ui_scale: f32, team_swap: bool, champ_swap: bool, surrender: bool) -> PauseAction {
    let sw = unsafe { GetScreenWidth() };
    let sh = unsafe { GetScreenHeight() };
    let mouse = unsafe { GetMousePosition() };
    let clicked = unsafe { IsMouseButtonPressed(MOUSE_BUTTON_LEFT) };
    let s = ui_scale;
    let sc = |v: f32| (v * s).round() as i32;

    unsafe {
        DrawRectangle(0, 0, sw, sh, Color::rgba(6, 8, 12, 150));
    }
    let pw = sc(330.0);
    let row = sc(52.0);
    let extra = row * (i32::from(team_swap) + i32::from(champ_swap) + i32::from(surrender));
    let ph = sc(240.0) + extra;
    let px = (sw - pw) / 2;
    let py = (sh - ph) / 2;
    unsafe {
        DrawRectangle(px, py, pw, ph, STONE_BG);
        DrawRectangleLines(px, py, pw, ph, BRONZE_HI);
    }

    let tw = fonts.measure_bold(loc.pause_title, 26.0 * s);
    fonts.draw_bold(loc.pause_title, px as f32 + (pw as f32 - tw) * 0.5, (py + sc(16.0)) as f32, 26.0 * s, GOLD_TEXT);

    let bx = px + sc(26.0);
    let bw = pw - sc(52.0);
    let bh = sc(40.0);
    let bfs = 17.0 * s;

    if draw_button(fonts, bx, py + sc(64.0), bw, bh, loc.pause_resume, bfs, Color::rgb(46, 86, 54), mouse, clicked) {
        return PauseAction::Resume;
    }
    if draw_button(fonts, bx, py + sc(116.0), bw, bh, loc.pause_settings, bfs, Color::rgb(52, 60, 76), mouse, clicked) {
        return PauseAction::OpenSettings;
    }
    let mut oy = py + sc(168.0);
    if champ_swap {
        if draw_button(fonts, bx, oy, bw, bh, loc.pause_change_champion, bfs, Color::rgb(78, 62, 30), mouse, clicked) {
            return PauseAction::ChangeChampion;
        }
        oy += row;
    }
    if team_swap {
        if draw_button(fonts, bx, oy, bw, bh, loc.pause_switch_team, bfs, Color::rgb(52, 62, 86), mouse, clicked) {
            return PauseAction::SwitchTeam;
        }
        oy += row;
    }
    if surrender && draw_button(fonts, bx, oy, bw, bh, loc.pause_surrender, bfs, Color::rgb(70, 46, 70), mouse, clicked) {
        return PauseAction::Surrender;
    }
    if draw_button(fonts, bx, py + sc(168.0) + extra, bw, bh, loc.pause_main_menu, bfs, Color::rgb(88, 36, 34), mouse, clicked) {
        return PauseAction::MainMenu;
    }
    PauseAction::None
}

/// Team surrender vote panel (top center) plus short result notices.
/// `age_secs`: time since the update arrived. Returns `(vote, hovered)`;
/// `hovered` lets the caller keep clicks on the panel out of the world.
pub fn draw_surrender_panel(
    fonts: &UiFonts,
    loc: &Locale,
    info: &SurrenderVoteInfo,
    age_secs: f32,
    ui_scale: f32,
) -> (Option<bool>, bool) {
    const NOTICE_SECS: f32 = 4.0;
    let pending = info.status == SurrenderStatus::Pending;
    let left = info.time_ds as f32 / 10.0 - if pending { age_secs } else { 0.0 };
    if (pending && left <= 0.0) || (!pending && age_secs > NOTICE_SECS) || info.status == SurrenderStatus::Passed {
        return (None, false);
    }
    let sw = unsafe { GetScreenWidth() };
    let mouse = unsafe { GetMousePosition() };
    let clicked = unsafe { IsMouseButtonPressed(MOUSE_BUTTON_LEFT) };
    let s = ui_scale;
    let sc = |v: f32| (v * s).round() as i32;
    let pw = sc(380.0);
    let ph = if pending && !info.you_voted { sc(118.0) } else { sc(72.0) };
    let px = (sw - pw) / 2;
    let py = sc(58.0);
    unsafe {
        DrawRectangle(px, py, pw, ph, Color::rgba(22, 18, 16, 230));
        DrawRectangleLines(px, py, pw, ph, BRONZE_HI);
    }
    let center = |text: &str, y: i32, size: f32, color: Color, bold: bool| {
        let w = if bold { fonts.measure_bold(text, size) } else { fonts.measure_medium(text, size) };
        let x = px as f32 + (pw as f32 - w) * 0.5;
        if bold {
            fonts.draw_bold(text, x, y as f32, size, color);
        } else {
            fonts.draw_medium(text, x, y as f32, size, color);
        }
    };
    center(loc.surr_title, py + sc(10.0), 18.0 * s, GOLD_TEXT, true);
    let line = match info.status {
        SurrenderStatus::Pending => format!(
            "{} {}   {} {}   ({} {} {} {})   {}s",
            loc.surr_yes, info.yes, loc.surr_no, info.no, info.needed, loc.surr_of, info.voters, loc.surr_needed,
            left.ceil() as i32
        ),
        SurrenderStatus::Failed => loc.surr_failed.to_string(),
        _ => {
            let secs = left.ceil() as i32;
            format!("{} {}:{:02}", loc.surr_available_in, secs / 60, secs % 60)
        }
    };
    let col = if pending { Color::rgb(228, 220, 204) } else { Color::rgb(255, 140, 110) };
    center(&line, py + sc(40.0), 15.0 * s, col, false);

    let mut vote = None;
    if pending && !info.you_voted {
        let gap = sc(14.0);
        let bw = (pw - sc(40.0) - gap) / 2;
        let by = py + ph - sc(46.0);
        if draw_button(fonts, px + sc(20.0), by, bw, sc(34.0), loc.surr_yes, 16.0 * s, Color::rgb(88, 36, 34), mouse, clicked) {
            vote = Some(true);
        }
        if draw_button(fonts, px + sc(20.0) + bw + gap, by, bw, sc(34.0), loc.surr_no, 16.0 * s, Color::rgb(64, 58, 52), mouse, clicked) {
            vote = Some(false);
        }
    }
    (vote, rect_hit(px, py, pw, ph, mouse))
}

/// "Leave match?" confirmation shown before returning to the main menu.
pub fn draw_leave_confirm(fonts: &UiFonts, loc: &Locale, online: bool, ui_scale: f32) -> ConfirmAction {
    let sw = unsafe { GetScreenWidth() };
    let sh = unsafe { GetScreenHeight() };
    let mouse = unsafe { GetMousePosition() };
    let clicked = unsafe { IsMouseButtonPressed(MOUSE_BUTTON_LEFT) };
    let s = ui_scale.min((sw as f32 - 32.0) / 460.0);
    let sc = |v: f32| (v * s).round() as i32;

    unsafe {
        DrawRectangle(0, 0, sw, sh, Color::rgba(6, 8, 12, 170));
    }
    let pw = sc(440.0);
    let ph = sc(170.0);
    let px = (sw - pw) / 2;
    let py = (sh - ph) / 2;
    unsafe {
        DrawRectangle(px, py, pw, ph, STONE_BG);
        DrawRectangle(px + 4, py + 4, pw - 8, ph - 8, STONE_INNER);
        DrawRectangleLines(px, py, pw, ph, BRONZE_HI);
    }
    let tw = fonts.measure_bold(loc.leave_title, 24.0 * s);
    fonts.draw_bold(loc.leave_title, px as f32 + (pw as f32 - tw) * 0.5, (py + sc(16.0)) as f32, 24.0 * s, GOLD_TEXT);
    let body = if online { loc.leave_body_online } else { loc.leave_body_local };
    let bfs = 15.0 * s;
    let bw_txt = fonts.measure_medium(body, bfs);
    fonts.draw_medium(body, px as f32 + (pw as f32 - bw_txt) * 0.5, (py + sc(60.0)) as f32, bfs, Color::rgb(228, 220, 204));

    let gap = sc(16.0);
    let bw = (pw - sc(48.0) - gap) / 2;
    let by = py + ph - sc(60.0);
    let bh = sc(40.0);
    if draw_button(fonts, px + sc(24.0), by, bw, bh, loc.leave_cancel, 17.0 * s, Color::rgb(64, 58, 52), mouse, clicked) {
        return ConfirmAction::Cancel;
    }
    if draw_button(fonts, px + sc(24.0) + bw + gap, by, bw, bh, loc.leave_confirm, 17.0 * s, Color::rgb(88, 36, 34), mouse, clicked) {
        return ConfirmAction::Confirm;
    }
    ConfirmAction::None
}

/// Mid-match champion picker (Overwatch-style). `can_swap` is false while alive
/// outside your own base: cards are shown but locked, with an explanation.
pub fn draw_champion_picker(
    fonts: &UiFonts,
    loc: &'static Locale,
    current: Option<ChampionId>,
    can_swap: bool,
    ui_scale: f32,
) -> PickerAction {
    let sw = unsafe { GetScreenWidth() };
    let sh = unsafe { GetScreenHeight() };
    let mouse = unsafe { GetMousePosition() };
    let clicked = unsafe { IsMouseButtonPressed(MOUSE_BUTTON_LEFT) };
    let s = ui_scale.min((sw as f32 - 32.0) / 700.0);
    let sc = |v: f32| (v * s).round() as i32;

    unsafe {
        DrawRectangle(0, 0, sw, sh, Color::rgba(6, 8, 12, 170));
    }
    let pw = sc(680.0);
    let ph = sc(340.0);
    let px = (sw - pw) / 2;
    let py = (sh - ph) / 2;
    unsafe {
        DrawRectangle(px, py, pw, ph, STONE_BG);
        DrawRectangle(px + 4, py + 4, pw - 8, ph - 8, STONE_INNER);
        DrawRectangleLines(px, py, pw, ph, BRONZE_HI);
    }
    let tw = fonts.measure_bold(loc.picker_title, 24.0 * s);
    fonts.draw_bold(loc.picker_title, px as f32 + (pw as f32 - tw) * 0.5, (py + sc(14.0)) as f32, 24.0 * s, GOLD_TEXT);

    let mut action = PickerAction::None;
    let cols = 5;
    let gap = sc(10.0);
    let card_w = (pw - sc(40.0) - gap * (cols - 1)) / cols;
    let card_h = sc(86.0);
    let grid_y = py + sc(56.0);
    for (idx, champ) in ChampionId::ALL.iter().enumerate() {
        let (col, row) = (idx as i32 % cols, idx as i32 / cols);
        let cx = px + sc(20.0) + col * (card_w + gap);
        let cy = grid_y + row * (card_h + gap);
        if draw_champion_card(fonts, loc, *champ, cx, cy, card_w, card_h, current == Some(*champ), can_swap, mouse, clicked, s) {
            action = PickerAction::Pick(*champ);
        }
    }

    let foot_y = py + ph - sc(54.0);
    if !can_swap {
        let mw = fonts.measure_medium(loc.picker_locked, 14.0 * s);
        fonts.draw_medium(loc.picker_locked, px as f32 + (pw as f32 - mw) * 0.5, (foot_y - sc(26.0)) as f32, 14.0 * s, Color::rgb(255, 140, 110));
    }
    let bw = sc(180.0);
    if draw_button(fonts, px + (pw - bw) / 2, foot_y, bw, sc(38.0), loc.picker_back, 15.5 * s, Color::rgb(64, 54, 46), mouse, clicked) {
        action = PickerAction::Back;
    }
    action
}

/// One champion card (lobby bar and mid-match picker). Returns true when an
/// enabled card is clicked.
#[allow(clippy::too_many_arguments)]
fn draw_champion_card(
    fonts: &UiFonts,
    loc: &Locale,
    champ: ChampionId,
    cx: i32,
    cy: i32,
    card_w: i32,
    card_h: i32,
    selected: bool,
    enabled: bool,
    mouse: Vector2,
    clicked: bool,
    s: f32,
) -> bool {
    let sc = |v: f32| (v * s).round() as i32;
    let hovered = enabled && rect_hit(cx, cy, card_w, card_h, mouse);
    let cmeta = champ.meta();
    let bg = if selected {
        Color::rgb(78, 62, 30)
    } else if hovered {
        Color::rgb(52, 46, 38)
    } else {
        Color::rgb(32, 28, 24)
    };
    let border = if selected { GOLD_TEXT } else if hovered { BRONZE_HI } else { Color::rgb(88, 76, 58) };
    unsafe {
        DrawRectangle(cx, cy, card_w, card_h, bg);
        DrawRectangle(cx + 2, cy + 2, card_w - 4, sc(8.0), Color::rgb(cmeta.primary_rgb[0], cmeta.primary_rgb[1], cmeta.primary_rgb[2]));
        DrawRectangleLines(cx, cy, card_w, card_h, border);
    }
    let nsz = (16.0 * s).min(card_w as f32 * 0.22);
    let nw = fonts.measure_bold(cmeta.name, nsz);
    fonts.draw_bold(cmeta.name, cx as f32 + (card_w as f32 - nw) * 0.5, (cy + sc(18.0)) as f32, nsz, if selected { GOLD_TEXT } else { Color::WHITE });

    let tag = if champ.has_full_kit() { loc.lobby_kit_full } else { loc.lobby_kit_basic };
    let tsz = (12.0 * s).min(card_w as f32 * 0.16);
    let tgw = fonts.measure_medium(tag, tsz);
    fonts.draw_medium(
        tag,
        cx as f32 + (card_w as f32 - tgw) * 0.5,
        (cy + sc(44.0)) as f32,
        tsz,
        if champ.has_full_kit() { Color::rgb(112, 238, 138) } else { Color::rgb(156, 148, 136) },
    );
    if !enabled {
        unsafe {
            DrawRectangle(cx, cy, card_w, card_h, Color::rgba(10, 10, 12, 140));
        }
    }
    hovered && clicked
}

pub fn draw_match_outcome(
    fonts: &UiFonts,
    loc: &Locale,
    winner: Team,
    my_team: Team,
    blue_kills: u16,
    red_kills: u16,
    ui_scale: f32,
) -> bool {
    let sw = unsafe { GetScreenWidth() };
    let sh = unsafe { GetScreenHeight() };
    let mouse = unsafe { GetMousePosition() };
    let clicked = unsafe { IsMouseButtonPressed(MOUSE_BUTTON_LEFT) };
    let s = ui_scale;
    let sc = |v: f32| (v * s).round() as i32;

    let victory = winner == my_team;
    let accent = if victory { Color::rgb(255, 218, 76) } else { Color::rgb(236, 68, 62) };
    let title = if victory { loc.outcome_victory } else { loc.outcome_defeat };
    let subtitle = match winner {
        Team::Blue => loc.outcome_blue_wins,
        Team::Red => loc.outcome_red_wins,
        Team::Neutral => loc.outcome_finished,
    };

    unsafe {
        DrawRectangle(0, 0, sw, sh, Color::rgba(8, 10, 14, 172));
    }

    let pw = sc(510.0);
    let ph = sc(256.0);
    let px = (sw - pw) / 2;
    let py = (sh - ph) / 2;
    unsafe {
        DrawRectangle(px, py, pw, ph, STONE_BG);
        DrawRectangle(px + 4, py + 4, pw - 8, ph - 8, STONE_INNER);
        DrawRectangleLines(px, py, pw, ph, accent);
    }

    let tw = fonts.measure_bold(title, 52.0 * s);
    fonts.draw_bold(title, px as f32 + (pw as f32 - tw) * 0.5, (py + sc(20.0)) as f32, 52.0 * s, accent);

    let sub_w = fonts.measure_medium(subtitle, 17.0 * s);
    fonts.draw_medium(subtitle, px as f32 + (pw as f32 - sub_w) * 0.5, (py + sc(86.0)) as f32, 17.0 * s, Color::rgb(232, 224, 206));

    let score = format!("{}  {blue_kills}   -   {red_kills}  {}", loc.hud_blue_short, loc.hud_red_short);
    let scw = fonts.measure_bold(&score, 24.0 * s);
    fonts.draw_bold(&score, px as f32 + (pw as f32 - scw) * 0.5, (py + sc(126.0)) as f32, 24.0 * s, Color::WHITE);

    draw_button(
        fonts,
        px + sc(80.0),
        py + sc(182.0),
        pw - sc(160.0),
        sc(44.0),
        loc.outcome_back_menu,
        17.0 * s,
        if victory { Color::rgb(46, 92, 56) } else { Color::rgb(82, 42, 40) },
        mouse,
        clicked,
    )
}

