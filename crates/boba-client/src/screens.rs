use crate::ffi::{
    Color, DrawRectangle, DrawRectangleLines, GetCharPressed, GetMousePosition, GetScreenHeight,
    GetScreenWidth, IsKeyPressed, IsMouseButtonPressed, KEY_BACKSPACE, KEY_ENTER,
    MOUSE_BUTTON_LEFT, UiFonts, Vector2,
};
use boba_protocol::{LobbyState, MatchPlayerInfo, NetUnit};
use boba_sim::{ChampionId, Team};

const STONE_BG: Color = Color::rgba(34, 30, 26, 236);
const STONE_INNER: Color = Color::rgba(22, 19, 16, 242);
const BRONZE: Color = Color::rgb(154, 126, 78);
const BRONZE_HI: Color = Color::rgb(232, 196, 108);
const GOLD_TEXT: Color = Color::rgb(255, 222, 96);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextFieldFocus {
    None,
    Name,
    Address,
}

pub struct MainMenuState {
    pub player_name: String,
    pub server_addr: String,
    pub focus: TextFieldFocus,
    pub status_error: Option<String>,
}

impl MainMenuState {
    pub fn new() -> Self {
        Self {
            player_name: "Aventurero".to_string(),
            server_addr: "127.0.0.1:7777".to_string(),
            focus: TextFieldFocus::None,
            status_error: None,
        }
    }

    pub fn poll_text_input(&mut self) {
        let target = match self.focus {
            TextFieldFocus::Name => Some((&mut self.player_name, 16usize)),
            TextFieldFocus::Address => Some((&mut self.server_addr, 28usize)),
            TextFieldFocus::None => None,
        };
        let Some((buf, max_len)) = target else { return };

        unsafe {
            loop {
                let cp = GetCharPressed();
                if cp == 0 {
                    break;
                }
                if (32..=126).contains(&cp) && buf.len() < max_len {
                    if let Some(ch) = char::from_u32(cp as u32) {
                        buf.push(ch);
                    }
                }
            }
            if IsKeyPressed(KEY_BACKSPACE) {
                buf.pop();
            }
            if IsKeyPressed(KEY_ENTER) {
                self.focus = TextFieldFocus::None;
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainMenuAction {
    None,
    HostMatch,
    JoinMatch,
    StartSandbox,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LobbyAction {
    None,
    SelectChampion(ChampionId),
    SwitchTeam,
    ToggleReady,
    ToggleFillBots,
    LeaveLobby,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseAction {
    None,
    Resume,
    MainMenu,
    Quit,
}

fn rect_hit(x: i32, y: i32, w: i32, h: i32, m: Vector2) -> bool {
    m.x >= x as f32 && m.x <= (x + w) as f32 && m.y >= y as f32 && m.y <= (y + h) as f32
}

fn draw_button(
    fonts: &UiFonts,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    label: &str,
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
            242,
        )
    } else {
        accent
    };
    let border = if hovered { BRONZE_HI } else { BRONZE };
    unsafe {
        DrawRectangle(x, y, w, h, bg);
        DrawRectangleLines(x, y, w, h, border);
    }
    let tw = fonts.measure_bold(label, 18.0);
    fonts.draw_bold(
        label,
        x as f32 + (w as f32 - tw) * 0.5,
        y as f32 + (h as f32 - 18.0) * 0.5,
        18.0,
        if hovered { GOLD_TEXT } else { Color::rgb(242, 236, 222) },
    );
    hovered && clicked
}

pub fn draw_main_menu(fonts: &UiFonts, state: &mut MainMenuState) -> MainMenuAction {
    state.poll_text_input();

    let sw = unsafe { GetScreenWidth() };
    let sh = unsafe { GetScreenHeight() };
    let mouse = unsafe { GetMousePosition() };
    let clicked = unsafe { IsMouseButtonPressed(MOUSE_BUTTON_LEFT) };

    // Subtle dark vignette over the live rotating 3D bridge background
    unsafe {
        DrawRectangle(0, 0, sw, sh, Color::rgba(8, 10, 14, 115));
    }

    let pw = 450;
    let ph = 468;
    let px = (sw - pw) / 2;
    let py = (sh - ph) / 2;

    unsafe {
        DrawRectangle(px, py, pw, ph, STONE_BG);
        DrawRectangle(px + 4, py + 4, pw - 8, ph - 8, STONE_INNER);
        DrawRectangleLines(px, py, pw, ph, BRONZE_HI);
        DrawRectangleLines(px + 3, py + 3, pw - 6, ph - 6, Color::rgb(78, 66, 48));
    }

    let title = "BOBA";
    let tw = fonts.measure_bold(title, 48.0);
    fonts.draw_bold(title, px as f32 + (pw as f32 - tw) * 0.5, (py + 18) as f32, 48.0, GOLD_TEXT);

    let sub = "El Puente de Gielinor  —  MOBA 3v3 ARAM";
    let sw_t = fonts.measure_medium(sub, 16.0);
    fonts.draw_medium(
        sub,
        px as f32 + (pw as f32 - sw_t) * 0.5,
        (py + 68) as f32,
        16.0,
        Color::rgb(202, 192, 170),
    );

    // Editable fields
    let fx = px + 34;
    let fw = pw - 68;
    let name_y = py + 114;
    let addr_y = py + 174;

    fonts.draw_medium("Tu Nombre:", fx as f32, (name_y - 18) as f32, 14.0, Color::rgb(196, 186, 164));
    fonts.draw_medium("Servidor (IP:Puerto):", fx as f32, (addr_y - 18) as f32, 14.0, Color::rgb(196, 186, 164));

    if clicked {
        if rect_hit(fx, name_y, fw, 32, mouse) {
            state.focus = TextFieldFocus::Name;
        } else if rect_hit(fx, addr_y, fw, 32, mouse) {
            state.focus = TextFieldFocus::Address;
        } else {
            state.focus = TextFieldFocus::None;
        }
    }

    for (fy, val, focused) in [
        (name_y, &state.player_name, state.focus == TextFieldFocus::Name),
        (addr_y, &state.server_addr, state.focus == TextFieldFocus::Address),
    ] {
        unsafe {
            DrawRectangle(fx, fy, fw, 32, Color::rgb(16, 14, 12));
            DrawRectangleLines(fx, fy, fw, 32, if focused { BRONZE_HI } else { BRONZE });
        }
        let disp = if focused {
            format!("{val}_")
        } else {
            val.clone()
        };
        fonts.draw_medium(&disp, (fx + 10) as f32, (fy + 7) as f32, 17.0, Color::WHITE);
    }

    // Action buttons
    let mut action = MainMenuAction::None;
    let bx = px + 34;
    let bw = pw - 68;

    if draw_button(
        fonts,
        bx,
        py + 228,
        bw,
        42,
        "CREAR PARTIDA 3v3 (HOST)",
        Color::rgb(46, 84, 52),
        mouse,
        clicked,
    ) {
        action = MainMenuAction::HostMatch;
    }
    if draw_button(
        fonts,
        bx,
        py + 280,
        bw,
        42,
        "UNIRSE A SERVIDOR",
        Color::rgb(42, 66, 102),
        mouse,
        clicked,
    ) {
        action = MainMenuAction::JoinMatch;
    }
    if draw_button(
        fonts,
        bx,
        py + 332,
        bw,
        42,
        "SANDBOX DE PRÁCTICA (OFFLINE)",
        Color::rgb(68, 56, 42),
        mouse,
        clicked,
    ) {
        action = MainMenuAction::StartSandbox;
    }
    if draw_button(
        fonts,
        bx,
        py + 384,
        bw,
        36,
        "SALIR",
        Color::rgb(78, 34, 32),
        mouse,
        clicked,
    ) {
        action = MainMenuAction::Quit;
    }

    if let Some(ref err) = state.status_error {
        let ew = fonts.measure_medium(err, 14.0);
        fonts.draw_medium(
            err,
            px as f32 + (pw as f32 - ew) * 0.5,
            (py + ph - 32) as f32,
            14.0,
            Color::rgb(255, 112, 98),
        );
    }

    action
}

pub fn draw_lobby_screen(
    fonts: &UiFonts,
    lobby: Option<&LobbyState>,
    my_slot_id: Option<u32>,
    is_host: bool,
    host_port: u16,
    ping_ms: u32,
) -> LobbyAction {
    let sw = unsafe { GetScreenWidth() };
    let sh = unsafe { GetScreenHeight() };
    let mouse = unsafe { GetMousePosition() };
    let clicked = unsafe { IsMouseButtonPressed(MOUSE_BUTTON_LEFT) };
    let mut action = LobbyAction::None;

    // Top bar: Title + Host info + Countdown
    unsafe {
        DrawRectangle(0, 0, sw, 58, Color::rgba(22, 19, 16, 224));
        DrawRectangleLines(0, 57, sw, 1, BRONZE);
    }
    let header = if is_host {
        format!("SALA 3v3 ARAM  —  HOST UDP :{host_port}   |   Ping: {ping_ms} ms")
    } else {
        format!("SALA 3v3 ARAM  —  CONECTADO   |   Ping: {ping_ms} ms")
    };
    fonts.draw_bold(&header, 18.0, 17.0, 21.0, GOLD_TEXT);

    if let Some(l) = lobby {
        if let Some(cd) = l.countdown_secs {
            let msg = format!("¡INICIANDO EN {:.1}s!", cd.max(0.0));
            let mw = fonts.measure_bold(&msg, 24.0);
            fonts.draw_bold(&msg, (sw as f32 - mw) * 0.5, 15.0, 24.0, Color::rgb(112, 245, 138));
        }
    }

    if draw_button(
        fonts,
        sw - 134,
        12,
        118,
        34,
        "SALIR SALA",
        Color::rgb(82, 36, 34),
        mouse,
        clicked,
    ) {
        action = LobbyAction::LeaveLobby;
    }

    // Resolve my current champion & ready state from lobby
    let (my_champ, my_ready, fill_bots) = lobby
        .map(|l| {
            let mine = my_slot_id.and_then(|sid| l.slots.iter().find(|s| s.slot_id == sid));
            (
                mine.map_or(ChampionId::Mongo, |s| s.champion),
                mine.is_some_and(|s| s.ready),
                l.fill_bots,
            )
        })
        .unwrap_or((ChampionId::Mongo, false, true));

    // Left column: BLUE TEAM (3 slots) | Right column: RED TEAM (3 slots)
    let col_w = 270;
    let col_y = 78;
    let col_h = 266;
    draw_team_column(
        fonts,
        18,
        col_y,
        col_w,
        col_h,
        "EQUIPO AZUL",
        Team::Blue,
        Color::rgb(52, 128, 218),
        lobby,
        my_slot_id,
    );
    draw_team_column(
        fonts,
        sw - col_w - 18,
        col_y,
        col_w,
        col_h,
        "EQUIPO ROJO",
        Team::Red,
        Color::rgb(208, 56, 52),
        lobby,
        my_slot_id,
    );

    // Selected champion info card below Blue team column (leaves center clear for live 3D champion!)
    let info_y = col_y + col_h + 14;
    let info_h = (sh - info_y - 166).max(115);
    let meta = my_champ.meta();
    let specs = my_champ.spell_specs();
    unsafe {
        DrawRectangle(18, info_y, col_w, info_h, STONE_BG);
        DrawRectangleLines(18, info_y, col_w, info_h, BRONZE);
    }
    fonts.draw_bold(meta.name, 28.0, (info_y + 8) as f32, 20.0, GOLD_TEXT);
    fonts.draw_medium(
        meta.title,
        28.0,
        (info_y + 30) as f32,
        14.0,
        Color::rgb(196, 186, 166),
    );
    fonts.draw_medium(
        &format!("P: {}", my_champ.passive_name()),
        28.0,
        (info_y + 52) as f32,
        13.0,
        Color::rgb(142, 232, 168),
    );
    for (i, k) in ["Q", "W", "E", "R"].iter().enumerate() {
        let ly = info_y + 70 + (i as i32) * 18;
        if ly + 16 < info_y + info_h {
            fonts.draw_medium(
                &format!("{k}: {}", specs[i].name),
                28.0,
                ly as f32,
                13.0,
                Color::rgb(228, 222, 206),
            );
        }
    }

    // Bottom selector bar: 10 Champions + Lobby Controls
    let bar_h = 148;
    let bar_y = sh - bar_h - 10;
    let bar_x = 18;
    let bar_w = sw - 36;
    unsafe {
        DrawRectangle(bar_x, bar_y, bar_w, bar_h, STONE_BG);
        DrawRectangle(bar_x + 3, bar_y + 3, bar_w - 6, bar_h - 6, STONE_INNER);
        DrawRectangleLines(bar_x, bar_y, bar_w, bar_h, BRONZE_HI);
    }

    // Row of 10 champions
    let gap = 8;
    let card_w = ((bar_w - 28 - gap * 9) / 10).max(86);
    let card_h = 74;
    let cy = bar_y + 12;
    for (idx, champ) in ChampionId::ALL.iter().enumerate() {
        let cx = bar_x + 14 + (idx as i32) * (card_w + gap);
        let selected = *champ == my_champ;
        let hovered = rect_hit(cx, cy, card_w, card_h, mouse);
        let cmeta = champ.meta();

        let bg = if selected {
            Color::rgb(78, 62, 30)
        } else if hovered {
            Color::rgb(52, 46, 38)
        } else {
            Color::rgb(32, 28, 24)
        };
        let border = if selected {
            GOLD_TEXT
        } else if hovered {
            BRONZE_HI
        } else {
            Color::rgb(88, 76, 58)
        };

        unsafe {
            DrawRectangle(cx, cy, card_w, card_h, bg);
            // Color swatch bar at top matching hero palette
            DrawRectangle(
                cx + 2,
                cy + 2,
                card_w - 4,
                8,
                Color::rgb(cmeta.primary_rgb[0], cmeta.primary_rgb[1], cmeta.primary_rgb[2]),
            );
            DrawRectangleLines(cx, cy, card_w, card_h, border);
        }

        let nw = fonts.measure_bold(cmeta.name, 16.0);
        fonts.draw_bold(
            cmeta.name,
            cx as f32 + (card_w as f32 - nw) * 0.5,
            (cy + 18) as f32,
            16.0,
            if selected { GOLD_TEXT } else { Color::WHITE },
        );

        let tag = if champ.has_full_kit() { "QWER OK" } else { "Básico" };
        let tgw = fonts.measure_medium(tag, 12.0);
        fonts.draw_medium(
            tag,
            cx as f32 + (card_w as f32 - tgw) * 0.5,
            (cy + 44) as f32,
            12.0,
            if champ.has_full_kit() {
                Color::rgb(112, 238, 138)
            } else {
                Color::rgb(156, 148, 136)
            },
        );

        if hovered && clicked {
            action = LobbyAction::SelectChampion(*champ);
        }
    }

    // Bottom action row: Switch Team | Bots toggle | READY!
    let ctrl_y = bar_y + 96;
    if draw_button(
        fonts,
        bar_x + 14,
        ctrl_y,
        180,
        38,
        "CAMBIAR EQUIPO",
        Color::rgb(52, 62, 86),
        mouse,
        clicked,
    ) {
        action = LobbyAction::SwitchTeam;
    }

    let bots_lbl = if fill_bots {
        "BOTS 3v3: SÍ"
    } else {
        "BOTS 3v3: NO"
    };
    if draw_button(
        fonts,
        bar_x + 206,
        ctrl_y,
        170,
        38,
        bots_lbl,
        if fill_bots {
            Color::rgb(52, 74, 58)
        } else {
            Color::rgb(58, 50, 44)
        },
        mouse,
        clicked,
    ) {
        action = LobbyAction::ToggleFillBots;
    }

    let ready_lbl = if my_ready { "CANCELAR LISTO" } else { "¡LISTO PARA PELEAR!" };
    let ready_bg = if my_ready {
        Color::rgb(118, 68, 32)
    } else {
        Color::rgb(42, 108, 56)
    };
    if draw_button(
        fonts,
        bar_x + bar_w - 254,
        ctrl_y,
        240,
        38,
        ready_lbl,
        ready_bg,
        mouse,
        clicked,
    ) {
        action = LobbyAction::ToggleReady;
    }

    action
}

#[allow(clippy::too_many_arguments)]
fn draw_team_column(
    fonts: &UiFonts,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    title: &str,
    team: Team,
    team_col: Color,
    lobby: Option<&LobbyState>,
    my_slot_id: Option<u32>,
) {
    unsafe {
        DrawRectangle(x, y, w, h, STONE_BG);
        DrawRectangle(x + 2, y + 2, w - 4, 30, Color::rgba(team_col.r / 2, team_col.g / 2, team_col.b / 2, 220));
        DrawRectangleLines(x, y, w, h, BRONZE);
    }
    fonts.draw_bold(title, (x + 12) as f32, (y + 7) as f32, 18.0, Color::WHITE);

    let team_slots: Vec<_> = lobby
        .map(|l| l.slots.iter().filter(|s| s.team == team).collect())
        .unwrap_or_default();

    for i in 0..3 {
        let sy = y + 40 + (i as i32) * 72;
        unsafe {
            DrawRectangle(x + 10, sy, w - 20, 62, STONE_INNER);
            DrawRectangleLines(x + 10, sy, w - 20, 62, Color::rgb(82, 72, 58));
        }

        if let Some(slot) = team_slots.get(i) {
            let is_me = my_slot_id == Some(slot.slot_id);
            let name_col = if is_me {
                GOLD_TEXT
            } else if slot.is_bot {
                Color::rgb(174, 182, 194)
            } else {
                Color::WHITE
            };
            let label = if is_me {
                format!("{} (Vos)", slot.name)
            } else {
                slot.name.clone()
            };
            fonts.draw_bold(&label, (x + 20) as f32, (sy + 8) as f32, 16.0, name_col);
            fonts.draw_medium(
                slot.champion.meta().name,
                (x + 20) as f32,
                (sy + 32) as f32,
                14.0,
                Color::rgb(206, 196, 174),
            );
            let status = if slot.is_bot {
                "BOT IA"
            } else if slot.ready {
                "LISTO"
            } else {
                "ELIGIENDO"
            };
            let scol = if slot.ready {
                Color::rgb(106, 236, 132)
            } else {
                Color::rgb(214, 182, 92)
            };
            let sw = fonts.measure_bold(status, 13.0);
            fonts.draw_bold(status, (x + w - 20) as f32 - sw, (sy + 24) as f32, 13.0, scol);
        } else {
            fonts.draw_medium(
                "Espacio libre...",
                (x + 20) as f32,
                (sy + 22) as f32,
                14.0,
                Color::rgb(112, 106, 98),
            );
        }
    }
}

/// Top-center MOBA match scoreboard banner: `AZUL  3  |  01:42  |  2  ROJO`.
pub fn draw_top_match_banner(fonts: &UiFonts, blue_kills: u16, red_kills: u16, time_secs: f32) {
    let sw = unsafe { GetScreenWidth() };
    let bw = 240;
    let bh = 34;
    let bx = (sw - bw) / 2;
    let by = 8;

    let mins = (time_secs as u32) / 60;
    let secs = (time_secs as u32) % 60;
    let clock = format!("{mins:02}:{secs:02}");

    unsafe {
        DrawRectangle(bx, by, bw, bh, STONE_BG);
        DrawRectangleLines(bx, by, bw, bh, BRONZE);
    }

    let bk = format!("{blue_kills}");
    let rk = format!("{red_kills}");
    let cw = fonts.measure_bold(&clock, 18.0);
    fonts.draw_bold(&clock, bx as f32 + (bw as f32 - cw) * 0.5, (by + 7) as f32, 18.0, Color::rgb(236, 228, 208));

    fonts.draw_bold("AZUL", (bx + 12) as f32, (by + 9) as f32, 14.0, Color::rgb(82, 174, 255));
    fonts.draw_bold(&bk, (bx + 64) as f32, (by + 6) as f32, 20.0, Color::rgb(116, 198, 255));

    let rw = fonts.measure_bold(&rk, 20.0);
    fonts.draw_bold(&rk, (bx + bw - 64) as f32 - rw, (by + 6) as f32, 20.0, Color::rgb(252, 98, 88));
    let rl_w = fonts.measure_bold("ROJO", 14.0);
    fonts.draw_bold("ROJO", (bx + bw - 12) as f32 - rl_w, (by + 9) as f32, 14.0, Color::rgb(236, 78, 70));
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
                kills: u.map_or(0, |u| u.kills),
                deaths: u.map_or(0, |u| u.deaths),
                alive: u.is_some_and(|u| u.alive),
                respawn_timer: u.map_or(0.0, |u| u.respawn_timer),
                hp_ratio: u.map_or(0.0, |u| (u.hp / u.max_hp.max(1.0)).clamp(0.0, 1.0)),
                is_me: my_net_id == Some(r.net_id),
            }
        })
        .collect()
}

/// Hold-TAB MOBA scoreboard modal.
pub fn draw_scoreboard(fonts: &UiFonts, rows: &[ScoreboardRow]) {
    let sw = unsafe { GetScreenWidth() };
    let sh = unsafe { GetScreenHeight() };
    let pw = 660;
    let ph = 290;
    let px = (sw - pw) / 2;
    let py = (sh - ph) / 2 - 20;

    unsafe {
        DrawRectangle(px, py, pw, ph, Color::rgba(28, 24, 20, 242));
        DrawRectangleLines(px, py, pw, ph, BRONZE_HI);
    }

    let title = "TABLERO DE PARTIDA (TAB)";
    let tw = fonts.measure_bold(title, 20.0);
    fonts.draw_bold(title, px as f32 + (pw as f32 - tw) * 0.5, (py + 10) as f32, 20.0, GOLD_TEXT);

    let col_w = (pw - 36) / 2;
    for (ci, (team, label, col)) in [
        (Team::Blue, "EQUIPO AZUL", Color::rgb(78, 168, 248)),
        (Team::Red, "EQUIPO ROJO", Color::rgb(236, 78, 70)),
    ]
    .iter()
    .enumerate()
    {
        let cx = px + 12 + (ci as i32) * (col_w + 12);
        let cy = py + 44;
        fonts.draw_bold(label, (cx + 8) as f32, cy as f32, 16.0, *col);

        let mut ry = cy + 26;
        for r in rows.iter().filter(|r| r.team == *team) {
            unsafe {
                DrawRectangle(cx, ry, col_w, 56, STONE_INNER);
                DrawRectangleLines(cx, ry, col_w, 56, if r.is_me { GOLD_TEXT } else { Color::rgb(72, 64, 54) });
            }
            fonts.draw_bold(
                &r.name,
                (cx + 10) as f32,
                (ry + 6) as f32,
                16.0,
                if r.is_me { GOLD_TEXT } else { Color::WHITE },
            );
            fonts.draw_medium(
                r.champ_name,
                (cx + 10) as f32,
                (ry + 26) as f32,
                13.0,
                Color::rgb(196, 186, 166),
            );
            let kd = format!("{} / {}", r.kills, r.deaths);
            let kdw = fonts.measure_bold(&kd, 17.0);
            fonts.draw_bold(&kd, (cx + col_w - 12) as f32 - kdw, (ry + 8) as f32, 17.0, Color::rgb(245, 226, 152));

            let status = if r.alive {
                "VIVO".to_string()
            } else {
                format!("{:.0}s", r.respawn_timer.ceil())
            };
            let stw = fonts.measure_medium(&status, 13.0);
            fonts.draw_medium(
                &status,
                (cx + col_w - 12) as f32 - stw,
                (ry + 30) as f32,
                13.0,
                if r.alive { Color::rgb(106, 232, 128) } else { Color::rgb(242, 92, 82) },
            );

            // Mini HP bar
            unsafe {
                DrawRectangle(cx + 10, ry + 45, col_w - 20, 5, Color::rgb(46, 18, 16));
                DrawRectangle(
                    cx + 10,
                    ry + 45,
                    ((col_w - 20) as f32 * r.hp_ratio) as i32,
                    5,
                    *col,
                );
            }
            ry += 66;
        }
    }
}

pub fn draw_pause_menu(fonts: &UiFonts) -> PauseAction {
    let sw = unsafe { GetScreenWidth() };
    let sh = unsafe { GetScreenHeight() };
    let mouse = unsafe { GetMousePosition() };
    let clicked = unsafe { IsMouseButtonPressed(MOUSE_BUTTON_LEFT) };

    unsafe {
        DrawRectangle(0, 0, sw, sh, Color::rgba(6, 8, 12, 150));
    }
    let pw = 320;
    let ph = 240;
    let px = (sw - pw) / 2;
    let py = (sh - ph) / 2;
    unsafe {
        DrawRectangle(px, py, pw, ph, STONE_BG);
        DrawRectangleLines(px, py, pw, ph, BRONZE_HI);
    }

    let title = "PAUSA";
    let tw = fonts.measure_bold(title, 26.0);
    fonts.draw_bold(title, px as f32 + (pw as f32 - tw) * 0.5, (py + 16) as f32, 26.0, GOLD_TEXT);

    let bx = px + 26;
    let bw = pw - 52;
    if draw_button(fonts, bx, py + 66, bw, 40, "CONTINUAR", Color::rgb(46, 86, 54), mouse, clicked) {
        return PauseAction::Resume;
    }
    if draw_button(fonts, bx, py + 118, bw, 40, "MENÚ PRINCIPAL", Color::rgb(58, 62, 78), mouse, clicked) {
        return PauseAction::MainMenu;
    }
    if draw_button(fonts, bx, py + 170, bw, 40, "SALIR DEL JUEGO", Color::rgb(88, 36, 34), mouse, clicked) {
        return PauseAction::Quit;
    }
    PauseAction::None
}
