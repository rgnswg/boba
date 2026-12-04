use crate::ffi::{
    Camera3D, Color, DrawCircle, DrawCircleLines, DrawLineEx, DrawRectangle, DrawRectangleLines,
    DrawTriangle, GetFPS, GetMousePosition, GetScreenHeight, GetScreenWidth, GetWorldToScreen,
    IsKeyDown, IsMouseButtonPressed, KEY_LEFT_SHIFT, KEY_RIGHT_SHIFT, MOUSE_BUTTON_LEFT, UiFonts,
    Vector2, Vector3,
};
use crate::i18n::Locale;
use crate::portraits::PortraitLibrary;
use crate::settings::{KeyBindings, key_name};
use crate::net_client::NetClient;
use crate::vfx::{ping_color, ping_glyph};
use crate::voice::VoiceChat;
use boba_protocol::PingKind;
use boba_sim::{ChampionId, DeathRecapData, DeathSourceKind, SpellSlot, StatusFlags, Team, UnitKind};
use glam::Vec2;
use std::collections::HashMap;

const STONE_BG: Color = Color::rgba(36, 31, 26, 236);
const STONE_INNER: Color = Color::rgba(22, 19, 16, 242);
const BRONZE: Color = Color::rgb(150, 124, 78);
const BRONZE_HI: Color = Color::rgb(232, 198, 108);
const GOLD_TEXT: Color = Color::rgb(255, 222, 96);
const PARCHMENT_BG: Color = Color::rgba(218, 202, 162, 248);
const PARCHMENT_EDGE: Color = Color::rgb(112, 86, 46);
const INK_DARK: Color = Color::rgb(34, 26, 18);
const INK_MUTED: Color = Color::rgb(82, 66, 44);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthBarStyle {
    Champion,
    Minion,
    Structure {
        invulnerable: bool,
        heat: u8,
        reinforced: bool,
    },
}

pub struct UnitHudData {
    pub net_id: u32,
    pub world_head: Vector3,
    pub name: String,
    pub hp: f32,
    pub max_hp: f32,
    pub shield: f32,
    pub mana: f32,
    pub max_mana: f32,
    pub team: Team,
    pub is_player: bool,
    pub status: StatusFlags,
    pub primary_cc: Option<(u16, f32, f32)>,
    pub style: HealthBarStyle,
}

pub struct TeamPortraitData {
    pub name: String,
    pub champ: ChampionId,
    pub hp: f32,
    pub max_hp: f32,
    pub mana: f32,
    pub max_mana: f32,
    pub alive: bool,
    pub respawn_timer: f32,
    pub ult_cd: f32,
}

pub struct TargetFrameData {
    pub name: String,
    pub kind: UnitKind,
    pub team: Team,
    pub hp: f32,
    pub max_hp: f32,
    pub shield: f32,
    pub mana: f32,
    pub max_mana: f32,
    pub ad: f32,
    pub ap: f32,
    pub armor: f32,
    pub mr: f32,
    pub move_speed: f32,
}

pub struct PlayerHudSnapshot {
    pub champ: ChampionId,
    pub hp: f32,
    pub max_hp: f32,
    pub shield: f32,
    pub mana: f32,
    pub max_mana: f32,
    pub ad: f32,
    pub ap: f32,
    pub armor: f32,
    pub mr: f32,
    pub attack_speed: f32,
    pub move_speed: f32,
    pub cooldowns: [f32; 4],
    pub max_cooldowns: [f32; 4],
    pub recasts: [f32; 4],
    pub buffered_slot: Option<SpellSlot>,
    pub cast_progress: f32,
    pub passive_stacks: u8,
    pub passive_cd: f32,
    pub in_bush: u8,
    pub alive: bool,
    pub respawn_timer: f32,
    pub kills: u16,
    pub deaths: u16,
    pub attack_move_mode: bool,
    pub tco_active: bool,
    pub sparring_ai: bool,
    pub ping_ms: Option<u32>,
}

/// Tracks smooth trailing-damage bars (LoL white/amber damage drop) per unit net_id.
pub struct HudState {
    trailing_hp: HashMap<u32, f32>,
}

impl HudState {
    pub fn new() -> Self {
        Self {
            trailing_hp: HashMap::with_capacity(48),
        }
    }

    pub fn draw_unit_healthbar(
        &mut self,
        lbl: &UnitHudData,
        cam: Camera3D,
        fonts: &UiFonts,
        loc: &Locale,
        dt: f32,
        ui_scale: f32,
    ) {
        let sp = unsafe { GetWorldToScreen(lbl.world_head, cam) };
        let s = ui_scale.clamp(0.85, 2.2);
        let sc = |v: f32| (v * s).round() as i32;

        if lbl.style == HealthBarStyle::Minion {
            let bar_w = sc(44.0);
            let hp_h = sc(5.0).max(4);
            let x = sp.x as i32 - bar_w / 2;
            let y = sp.y as i32 - sc(8.0);
            let ratio = (lbl.hp / lbl.max_hp.max(1.0)).clamp(0.0, 1.0);
            let col = match lbl.team {
                Team::Blue => Color::rgb(78, 168, 248),
                Team::Red => Color::rgb(228, 72, 62),
                Team::Neutral => Color::rgb(218, 182, 62),
            };
            unsafe {
                DrawRectangle(x - 1, y - 1, bar_w + 2, hp_h + 2, Color::rgba(10, 10, 12, 215));
                DrawRectangle(x, y, bar_w, hp_h, Color::rgb(42, 16, 16));
                DrawRectangle(x, y, (bar_w as f32 * ratio) as i32, hp_h, col);
            }
            return;
        }

        if let HealthBarStyle::Structure {
            invulnerable,
            heat,
            reinforced,
        } = lbl.style
        {
            let bar_w = sc(116.0);
            let hp_h = sc(10.0).max(8);
            let x = sp.x as i32 - bar_w / 2;
            let y = sp.y as i32 - sc(14.0);
            let ratio = (lbl.hp / lbl.max_hp.max(1.0)).clamp(0.0, 1.0);
            let col = if invulnerable {
                Color::rgb(138, 142, 150)
            } else {
                match lbl.team {
                    Team::Blue => Color::rgb(64, 158, 245),
                    Team::Red => Color::rgb(224, 58, 50),
                    Team::Neutral => Color::rgb(216, 182, 58),
                }
            };
            let frame_col = if reinforced && !invulnerable {
                Color::rgb(184, 194, 212)
            } else {
                Color::rgba(12, 10, 8, 232)
            };
            unsafe {
                DrawRectangle(x - 2, y - 2, bar_w + 4, hp_h + 4, frame_col);
                DrawRectangle(x, y, bar_w, hp_h, Color::rgb(44, 18, 16));
                DrawRectangle(x, y, (bar_w as f32 * ratio) as i32, hp_h, col);
                let ticks = (lbl.max_hp / 500.0).floor() as i32;
                for t in 1..ticks {
                    let tx = x + ((t as f32 * 500.0 / lbl.max_hp) * bar_w as f32) as i32;
                    DrawRectangle(tx, y, 1, hp_h, Color::rgba(10, 10, 12, 200));
                }

                // Compact 3-segment Warming Up heat bar right under the turret HP bar!
                if heat > 0 {
                    let pip_h = sc(4.0).max(3);
                    let pip_gap = sc(3.0).max(2);
                    let pip_w = (bar_w - pip_gap * 2) / 3;
                    let py = y + hp_h + 3;
                    for p in 0..3u8 {
                        let px = x + (p as i32) * (pip_w + pip_gap);
                        let pcol = if p < heat {
                            match p {
                                0 => Color::rgb(255, 198, 72),
                                1 => Color::rgb(255, 118, 42),
                                _ => Color::rgb(245, 42, 36),
                            }
                        } else {
                            Color::rgba(28, 24, 22, 210)
                        };
                        DrawRectangle(px - 1, py - 1, pip_w + 2, pip_h + 2, Color::rgba(10, 10, 12, 220));
                        DrawRectangle(px, py, pip_w, pip_h, pcol);
                    }
                }
            }
            let title = if invulnerable {
                format!("{} ({})", lbl.name, loc.hud_invulnerable_tag)
            } else if reinforced {
                format!("{} [FORT]", lbl.name)
            } else {
                lbl.name.clone()
            };
            let fsz = 13.0 * s;
            let tw = fonts.measure_bold(&title, fsz);
            fonts.draw_bold(
                &title,
                x as f32 + (bar_w as f32 - tw) * 0.5,
                y as f32 - 16.0 * s,
                fsz,
                if invulnerable {
                    Color::rgb(186, 190, 198)
                } else {
                    Color::rgb(245, 234, 206)
                },
            );
            return;
        }

        // Champion & Dummy segmented healthbar
        let bar_w = sc(if lbl.is_player { 94.0 } else { 82.0 });
        let hp_h = sc(9.0).max(7);
        let mana_h = if lbl.max_mana > 0.0 { sc(4.0).max(3) } else { 0 };
        let x = sp.x as i32 - bar_w / 2;
        let y = sp.y as i32 - sc(14.0);

        let trail = self.trailing_hp.entry(lbl.net_id).or_insert(lbl.hp);
        if *trail < lbl.hp {
            *trail = lbl.hp;
        } else {
            *trail = (*trail - (lbl.max_hp * 0.55) * dt).max(lbl.hp);
        }

        let denom = lbl.max_hp.max(lbl.hp + lbl.shield).max(1.0);
        let hp_px = ((lbl.hp / denom).clamp(0.0, 1.0) * bar_w as f32) as i32;
        let trail_px = ((*trail / denom).clamp(0.0, 1.0) * bar_w as f32) as i32;
        let shield_px = (((lbl.hp + lbl.shield) / denom).clamp(0.0, 1.0) * bar_w as f32) as i32 - hp_px;

        let hp_color = if lbl.is_player {
            Color::rgb(52, 208, 82)
        } else {
            match lbl.team {
                Team::Blue => Color::rgb(64, 154, 238),
                Team::Red => Color::rgb(218, 56, 48),
                Team::Neutral => Color::rgb(218, 178, 58),
            }
        };

        unsafe {
            DrawRectangle(x - 2, y - 2, bar_w + 4, hp_h + mana_h + 4, Color::rgba(14, 12, 10, 232));
            DrawRectangle(x, y, bar_w, hp_h, Color::rgb(52, 18, 16));
            if trail_px > hp_px {
                DrawRectangle(x + hp_px, y, trail_px - hp_px, hp_h, Color::rgb(245, 212, 112));
            }
            DrawRectangle(x, y, hp_px, hp_h, hp_color);
            if shield_px > 0 {
                DrawRectangle(x + hp_px, y, shield_px, hp_h, Color::rgb(236, 240, 246));
            }

            let ticks = (denom / 100.0).floor() as i32;
            for t in 1..ticks {
                let tx = x + ((t as f32 * 100.0 / denom) * bar_w as f32) as i32;
                let thick = if t % 5 == 0 { 2 } else { 1 };
                DrawRectangle(tx, y, thick, hp_h, Color::rgba(10, 10, 10, 195));
            }

            if mana_h > 0 {
                let mana_ratio = (lbl.mana / lbl.max_mana).clamp(0.0, 1.0);
                DrawRectangle(x, y + hp_h + 1, bar_w, mana_h - 1, Color::rgb(20, 26, 40));
                DrawRectangle(
                    x,
                    y + hp_h + 1,
                    (bar_w as f32 * mana_ratio) as i32,
                    mana_h - 1,
                    Color::rgb(64, 144, 232),
                );
            }
        }

        let mut label_y = y as f32 - 18.0 * s;
        if let Some((flag, rem, dur)) = lbl.primary_cc {
            let cc_text = loc.cc_label(flag);
            let cc_sz = 13.0 * s;
            let cc_w = fonts.measure_bold(cc_text, cc_sz);
            fonts.draw_bold(
                cc_text,
                x as f32 + (bar_w as f32 - cc_w) * 0.5,
                label_y - 16.0 * s,
                cc_sz,
                Color::rgb(255, 224, 88),
            );
            let frac = (rem / dur.max(0.05)).clamp(0.0, 1.0);
            let pad = sc(6.0);
            unsafe {
                DrawRectangle(x + pad, y - sc(20.0), bar_w - pad * 2, sc(3.0).max(2), Color::rgba(12, 12, 14, 210));
                DrawRectangle(
                    x + pad,
                    y - sc(20.0),
                    ((bar_w - pad * 2) as f32 * frac) as i32,
                    sc(3.0).max(2),
                    Color::rgb(255, 214, 72),
                );
            }
            label_y -= 4.0 * s;
        } else if lbl.status.contains(StatusFlags::SLOWED) {
            let ssz = 11.0 * s;
            let sw = fonts.measure_medium(loc.cc_slowed, ssz);
            fonts.draw_medium(
                loc.cc_slowed,
                x as f32 + (bar_w as f32 - sw) * 0.5,
                label_y - 12.0 * s,
                ssz,
                Color::rgb(134, 216, 255),
            );
        }

        let font_sz = 15.0 * s;
        let nw = fonts.measure_bold(&lbl.name, font_sz);
        fonts.draw_bold(
            &lbl.name,
            x as f32 + (bar_w as f32 - nw) * 0.5,
            label_y,
            font_sz,
            if lbl.is_player {
                Color::rgb(255, 232, 92)
            } else {
                Color::rgb(242, 238, 226)
            },
        );
    }
}

/// Draws the responsive OSRS-styled bottom combat HUD + Parchment tooltips on hover + cast bar.
/// Returns `true` if the cursor is over the interactive spell panel (prevents accidental clicks).
#[allow(clippy::too_many_arguments)]
pub fn draw_combat_hud(
    fonts: &UiFonts,
    loc: &'static Locale,
    portraits: &PortraitLibrary,
    snap: &PlayerHudSnapshot,
    cam_locked: bool,
    debug: bool,
    dt: f32,
    pos: Vec2,
    map_tris: usize,
    is_online: bool,
    keys: &KeyBindings,
    death_recap: Option<&DeathRecapData>,
    recap_expanded: &mut bool,
    ui_scale: f32,
    bottom_reserved: (i32, i32),
) -> bool {
    let sw = unsafe { GetScreenWidth() };
    let sh = unsafe { GetScreenHeight() };
    let fps = unsafe { GetFPS() };
    let mouse = unsafe { GetMousePosition() };
    let meta = snap.champ.meta();
    let specs = snap.champ.spell_specs();
    let champ_loc = loc.champion(snap.champ);
    let s = ui_scale;
    let sc = |v: f32| (v * s).round() as i32;

    // Top-right FPS + Ping + K/D
    let perf = if let Some(ms) = snap.ping_ms {
        format!("{fps} FPS  |  {ms} ms")
    } else {
        format!("{fps} FPS ({:.2} ms)", dt * 1000.0)
    };
    let score = if snap.ping_ms.is_some() {
        format!("K/D: {}/{}   |   {}", snap.kills, snap.deaths, loc.hud_tab_scoreboard)
    } else {
        format!(
            "K/D: {}/{}   |   {}: {}",
            snap.kills,
            snap.deaths,
            loc.hud_ai_toggle,
            if snap.sparring_ai { "ON" } else { "OFF" }
        )
    };
    let pw = fonts
        .measure_bold(&perf, 16.0 * s)
        .max(fonts.measure_medium(&score, 14.0 * s))
        .ceil() as i32;
    let box_pad = sc(16.0);
    let top_h = sc(46.0);
    let margin = sc(10.0);
    unsafe {
        DrawRectangle(sw - pw - box_pad - margin, margin, pw + box_pad, top_h, STONE_BG);
        DrawRectangleLines(sw - pw - box_pad - margin, margin, pw + box_pad, top_h, BRONZE);
    }
    fonts.draw_bold(
        &perf,
        (sw - pw - box_pad / 2 - margin) as f32,
        margin as f32 + 4.0 * s,
        16.0 * s,
        if fps >= 90 {
            Color::rgb(122, 238, 92)
        } else {
            Color::rgb(245, 212, 72)
        },
    );
    fonts.draw_medium(
        &score,
        (sw - pw - box_pad / 2 - margin) as f32,
        margin as f32 + 24.0 * s,
        14.0 * s,
        if snap.sparring_ai {
            Color::rgb(255, 194, 86)
        } else {
            Color::rgb(206, 198, 182)
        },
    );

    // =========================================================================
    // RESPONSIVE BOTTOM MOBA COMBAT BAR (with live 3D champion portrait!)
    // =========================================================================
    let panel_w = sc(688.0).min(sw - 16);
    let eff_s = panel_w as f32 / 688.0;
    let se = |v: f32| (v * eff_s).round() as i32;
    let panel_h = se(124.0);
    // Centered, but slid sideways to clear the minimap (`bottom_reserved` =
    // widths taken at the bottom-left / bottom-right) when there is room.
    let px = {
        let center = (sw - panel_w) / 2;
        let lo = bottom_reserved.0 + se(8.0);
        let hi = sw - bottom_reserved.1 - se(8.0) - panel_w;
        if lo <= hi {
            center.clamp(lo, hi)
        } else if bottom_reserved.0 > 0 {
            // No room: push as far from a left minimap as the screen allows.
            (sw - panel_w - se(8.0)).max(0)
        } else {
            se(8.0).min((sw - panel_w).max(0))
        }
    };
    let py = sh - panel_h - se(10.0);

    // Cast progress bar floating cleanly above combat bar during spell cast windup
    if snap.cast_progress > 0.01 && snap.cast_progress < 0.99 {
        let cbw = se(220.0);
        let cbh = se(10.0);
        let cbx = px + (panel_w - cbw) / 2;
        let cby = py - cbh - se(8.0);
        unsafe {
            DrawRectangle(cbx - 2, cby - 2, cbw + 4, cbh + 4, STONE_BG);
            DrawRectangle(cbx, cby, cbw, cbh, Color::rgb(28, 24, 20));
            DrawRectangle(
                cbx,
                cby,
                (cbw as f32 * snap.cast_progress.clamp(0.0, 1.0)) as i32,
                cbh,
                GOLD_TEXT,
            );
            DrawRectangleLines(cbx - 2, cby - 2, cbw + 4, cbh + 4, BRONZE_HI);
        }
    }

    unsafe {
        DrawRectangle(px, py, panel_w, panel_h, STONE_BG);
        DrawRectangle(px + 3, py + 3, panel_w - 6, panel_h - 6, STONE_INNER);
        DrawRectangleLines(px, py, panel_w, panel_h, BRONZE);
        DrawRectangleLines(px + 2, py + 2, panel_w - 4, panel_h - 4, Color::rgb(78, 66, 48));
    }

    // Real 3D baked face portrait on the left of the combat bar
    let port_sz = se(78.0);
    portraits.draw_champion(
        snap.champ,
        px + se(10.0),
        py + se(12.0),
        port_sz,
        snap.alive,
        BRONZE_HI,
    );
    if !snap.alive {
        let dead_t = format!("{:.0}", snap.respawn_timer.ceil().max(0.0));
        let dw = fonts.measure_bold(&dead_t, 28.0 * eff_s);
        fonts.draw_bold(
            &dead_t,
            (px + se(10.0)) as f32 + (port_sz as f32 - dw) * 0.5,
            (py + se(36.0)) as f32,
            28.0 * eff_s,
            Color::rgb(255, 86, 78),
        );
    }

    let left_x = (px + se(98.0)) as f32;
    fonts.draw_bold(meta.name, left_x, py as f32 + 8.0 * eff_s, 19.0 * eff_s, GOLD_TEXT);
    fonts.draw_medium(champ_loc.title, left_x, py as f32 + 27.0 * eff_s, 12.0 * eff_s, Color::rgb(188, 178, 158));

    let stat1 = format!("AD {:.0}  AP {:.0}", snap.ad, snap.ap);
    let stat2 = format!("ARM {:.0}  MR {:.0}", snap.armor, snap.mr);
    let stat3 = format!("AS {:.2}  MS {:.1}", snap.attack_speed, snap.move_speed);
    fonts.draw_medium(&stat1, left_x, py as f32 + 48.0 * eff_s, 13.5 * eff_s, Color::rgb(242, 196, 132));
    fonts.draw_medium(&stat2, left_x, py as f32 + 66.0 * eff_s, 13.5 * eff_s, Color::rgb(168, 206, 236));
    fonts.draw_medium(&stat3, left_x, py as f32 + 84.0 * eff_s, 13.5 * eff_s, Color::rgb(184, 224, 174));

    if snap.attack_move_mode {
        fonts.draw_bold(loc.hud_attack_move, (px + se(10.0)) as f32, py as f32 + 98.0 * eff_s, 12.0 * eff_s, Color::rgb(255, 112, 92));
    } else if snap.tco_active {
        fonts.draw_bold(loc.hud_tco_active, (px + se(10.0)) as f32, py as f32 + 98.0 * eff_s, 12.0 * eff_s, GOLD_TEXT);
    } else if snap.in_bush != 0 {
        fonts.draw_bold(loc.hud_in_bush, (px + se(10.0)) as f32, py as f32 + 98.0 * eff_s, 12.0 * eff_s, Color::rgb(112, 236, 118));
    }

    let slots_x = px + se(212.0);
    let slots_y = py + se(10.0);

    // Track hovered spell/passive for OSRS Parchment Tooltip
    let mut hovered_tooltip: Option<(Option<usize>, i32)> = None;

    // Passive box
    let pw_box = se(44.0);
    let ph_box = se(52.0);
    let passive_y = slots_y + se(4.0);
    let hover_p = mouse.x >= slots_x as f32
        && mouse.x <= (slots_x + pw_box) as f32
        && mouse.y >= passive_y as f32
        && mouse.y <= (passive_y + ph_box) as f32;
    if hover_p {
        hovered_tooltip = Some((None, slots_x + pw_box / 2));
    }
    unsafe {
        DrawRectangle(slots_x, passive_y, pw_box, ph_box, Color::rgb(34, 30, 26));
        DrawRectangleLines(
            slots_x,
            passive_y,
            pw_box,
            ph_box,
            if hover_p { BRONZE_HI } else { Color::rgb(132, 112, 74) },
        );
    }
    fonts.draw_bold("P", (slots_x + se(5.0)) as f32, (slots_y + se(6.0)) as f32, 13.0 * eff_s, Color::rgb(218, 196, 128));
    if snap.passive_stacks > 0 {
        let st = format!("{}", snap.passive_stacks);
        let tw = fonts.measure_bold(&st, 22.0 * eff_s);
        fonts.draw_bold(
            &st,
            slots_x as f32 + (pw_box as f32 - tw) * 0.5,
            (slots_y + se(24.0)) as f32,
            22.0 * eff_s,
            Color::rgb(116, 238, 186),
        );
    } else if snap.passive_cd > 0.0 {
        let st = format!("{:.0}s", snap.passive_cd.ceil());
        let tw = fonts.measure_bold(&st, 15.0 * eff_s);
        fonts.draw_bold(
            &st,
            slots_x as f32 + (pw_box as f32 - tw) * 0.5,
            (slots_y + se(28.0)) as f32,
            15.0 * eff_s,
            Color::rgb(196, 186, 168),
        );
    }

    let slot_w = se(96.0);
    let slot_h = se(60.0);
    let slot_gap = se(8.0);

    for i in 0..4 {
        let sx = slots_x + se(52.0) + (i as i32) * (slot_w + slot_gap);
        let sy = slots_y;
        let cd = snap.cooldowns[i];
        let max_cd = snap.max_cooldowns[i].max(0.01);
        let recast = snap.recasts[i];
        let spec = &specs[i];
        let spell_loc = &champ_loc.spells[i];
        let oom = recast <= 0.0 && snap.mana < spec.mana_cost;
        let ready = recast > 0.0 || (cd <= 0.0 && !oom);
        let is_buffered = snap.buffered_slot.is_some_and(|b| b.index() == i);
        let hover_s = mouse.x >= sx as f32
            && mouse.x <= (sx + slot_w) as f32
            && mouse.y >= sy as f32
            && mouse.y <= (sy + slot_h) as f32;
        if hover_s {
            hovered_tooltip = Some((Some(i), sx + slot_w / 2));
        }

        let bg = if recast > 0.0 {
            Color::rgb(74, 54, 22)
        } else if !ready {
            Color::rgb(26, 24, 24)
        } else if i == 3 {
            Color::rgb(58, 34, 28)
        } else {
            Color::rgb(42, 38, 34)
        };
        let border = if is_buffered || recast > 0.0 {
            GOLD_TEXT
        } else if hover_s {
            BRONZE_HI
        } else if oom {
            Color::rgb(68, 126, 212)
        } else if ready {
            Color::rgb(186, 156, 94)
        } else {
            Color::rgb(82, 74, 66)
        };

        unsafe {
            DrawRectangle(sx, sy, slot_w, slot_h, bg);
            if cd > 0.0 && recast <= 0.0 {
                let frac = (cd / max_cd).clamp(0.0, 1.0);
                let cov_h = (slot_h as f32 * frac) as i32;
                DrawRectangle(sx, sy + (slot_h - cov_h), slot_w, cov_h, Color::rgba(8, 8, 12, 165));
            }
            DrawRectangleLines(sx, sy, slot_w, slot_h, border);
            if is_buffered {
                DrawRectangleLines(sx - 1, sy - 1, slot_w + 2, slot_h + 2, GOLD_TEXT);
            }
        }

        let key_code = keys.spell_key(i);
        let key_lbl = if key_code == 0 {
            "-".to_string()
        } else {
            key_name(key_code, "-")
        };
        fonts.draw_bold(&key_lbl, (sx + se(6.0)) as f32, (sy + se(4.0)) as f32, 15.5 * eff_s, Color::rgb(255, 226, 118));
        if spec.mana_cost > 0.0 {
            let mc = format!("{:.0}", spec.mana_cost);
            let mw = fonts.measure_medium(&mc, 13.0 * eff_s);
            fonts.draw_medium(
                &mc,
                (sx + slot_w - se(5.0)) as f32 - mw,
                (sy + se(5.0)) as f32,
                13.0 * eff_s,
                if oom { Color::rgb(255, 108, 108) } else { Color::rgb(112, 186, 255) },
            );
        }
        let short_name = if recast > 0.0 {
            loc.hud_recast
        } else {
            spell_loc.name.split_whitespace().next().unwrap_or(spell_loc.name)
        };
        fonts.draw_medium(
            short_name,
            (sx + se(6.0)) as f32,
            (sy + slot_h - se(18.0)) as f32,
            13.0 * eff_s,
            if recast > 0.0 {
                Color::rgb(255, 232, 92)
            } else if ready {
                Color::rgb(228, 220, 204)
            } else {
                Color::rgb(138, 132, 124)
            },
        );

        if cd > 0.0 && recast <= 0.0 {
            let txt = if cd < 1.5 {
                format!("{cd:.1}")
            } else {
                format!("{:.0}", cd.ceil())
            };
            let tw = fonts.measure_bold(&txt, 24.0 * eff_s);
            fonts.draw_bold(
                &txt,
                sx as f32 + (slot_w as f32 - tw) * 0.5,
                (sy + se(17.0)) as f32,
                24.0 * eff_s,
                Color::WHITE,
            );
        }
    }

    // Large HP (+Shield) and Mana bars
    let bars_x = slots_x;
    let bars_w = se(460.0);
    let hp_y = py + se(76.0);
    let hp_h = se(18.0);
    let mana_y = py + se(97.0);
    let mana_h = se(15.0);

    let denom = snap.max_hp.max(snap.hp + snap.shield).max(1.0);
    let hp_w = ((snap.hp / denom).clamp(0.0, 1.0) * bars_w as f32) as i32;
    let sh_w = (((snap.hp + snap.shield) / denom).clamp(0.0, 1.0) * bars_w as f32) as i32 - hp_w;

    unsafe {
        DrawRectangle(bars_x, hp_y, bars_w, hp_h, Color::rgb(46, 18, 16));
        DrawRectangle(bars_x, hp_y, hp_w, hp_h, Color::rgb(46, 178, 72));
        if sh_w > 0 {
            DrawRectangle(bars_x + hp_w, hp_y, sh_w, hp_h, Color::rgb(232, 238, 246));
        }
        DrawRectangleLines(bars_x, hp_y, bars_w, hp_h, Color::rgb(18, 16, 14));
    }
    let hp_str = if snap.shield > 1.0 {
        format!("{:.0} (+{:.0}) / {:.0}", snap.hp, snap.shield, snap.max_hp)
    } else {
        format!("{:.0} / {:.0}", snap.hp, snap.max_hp)
    };
    let htw = fonts.measure_bold(&hp_str, 15.0 * eff_s);
    fonts.draw_bold(
        &hp_str,
        bars_x as f32 + (bars_w as f32 - htw) * 0.5,
        (hp_y + se(1.5)) as f32,
        15.0 * eff_s,
        Color::WHITE,
    );

    if snap.max_mana > 0.0 {
        let mw = ((snap.mana / snap.max_mana).clamp(0.0, 1.0) * bars_w as f32) as i32;
        unsafe {
            DrawRectangle(bars_x, mana_y, bars_w, mana_h, Color::rgb(18, 26, 44));
            DrawRectangle(bars_x, mana_y, mw, mana_h, Color::rgb(52, 132, 224));
            DrawRectangleLines(bars_x, mana_y, bars_w, mana_h, Color::rgb(18, 16, 14));
        }
        let m_str = format!("{:.0} / {:.0}", snap.mana, snap.max_mana);
        let mtw = fonts.measure_medium(&m_str, 13.0 * eff_s);
        fonts.draw_medium(
            &m_str,
            bars_x as f32 + (bars_w as f32 - mtw) * 0.5,
            (mana_y + se(1.0)) as f32,
            13.0 * eff_s,
            Color::rgb(228, 240, 255),
        );
    }

    // OSRS Parchment Tooltip on Passive/Spell hover
    if let Some((slot_opt, anchor_x)) = hovered_tooltip {
        let shift_held = unsafe { IsKeyDown(KEY_LEFT_SHIFT) || IsKeyDown(KEY_RIGHT_SHIFT) };
        let (tt_title, tt_meta, tt_body) = match slot_opt {
            None => (
                format!("{} (P)", champ_loc.passive_name),
                String::new(),
                champ_loc.passive_desc,
            ),
            Some(idx) => {
                let sp = &specs[idx];
                let sl = &champ_loc.spells[idx];
                let meta_line = if sp.mana_cost > 0.0 {
                    format!("CD: {:.1}s   |   Mana: {:.0}", sp.base_cd, sp.mana_cost)
                } else {
                    format!("CD: {:.1}s", sp.base_cd)
                };
                (
                    sl.name.to_string(),
                    meta_line,
                    if shift_held { sl.detail_desc } else { sl.short_desc },
                )
            }
        };
        draw_parchment_tooltip(
            fonts,
            anchor_x,
            py - se(10.0),
            &tt_title,
            &tt_meta,
            tt_body,
            if slot_opt.is_some() && !shift_held {
                Some(loc.hud_hold_shift)
            } else {
                None
            },
            s,
        );
    }

    if !debug {
        let mut parts: Vec<String> = Vec::with_capacity(6);
        if keys.attack_move != 0 {
            parts.push(format!("{}: A-Move", key_name(keys.attack_move, "-")));
        }
        if keys.attack_move_click != 0 {
            parts.push(format!("{}: A-Move Click", key_name(keys.attack_move_click, "-")));
        }
        if keys.target_champions_only != 0 {
            parts.push(format!("{}: {}", key_name(keys.target_champions_only, "-"), loc.hud_tco_active));
        }
        if keys.show_range != 0 {
            parts.push(format!("{}: Range", key_name(keys.show_range, "-")));
        }
        if keys.ping_wheel != 0 {
            parts.push(format!("{}: Ping", key_name(keys.ping_wheel, "-")));
        }
        if is_online && keys.push_to_talk != 0 {
            parts.push(format!("{}: {}", key_name(keys.push_to_talk, "-"), loc.voice_hint));
        }
        parts.push("ESC: Menu".to_string());
        let hint = parts.join("  |  ");
        fonts.draw_medium(&hint, 12.0 * s, 10.0 * s, 13.0 * s, Color::rgba(226, 218, 198, 210));
    } else {
        let mode_str = if is_online { "ONLINE (ENet)" } else { "OFFLINE SANDBOX" };
        let cam_str = if cam_locked { "LOCKED" } else { "FREE" };
        let dw = sc(356.0);
        let dh = sc(126.0);
        unsafe {
            DrawRectangle(10, 10, dw, dh, STONE_BG);
            DrawRectangleLines(10, 10, dw, dh, BRONZE);
        }
        fonts.draw_bold("[DEBUG F3 - DEMOSCENE OSRS]", 18.0, 16.0, 16.0 * s, GOLD_TEXT);
        fonts.draw_medium(&format!("Mode: {mode_str}  |  Res: {sw}x{sh}"), 18.0, 16.0 + 22.0 * s, 14.0 * s, Color::WHITE);
        fonts.draw_medium(
            &format!("Pos: ({:.2}, {:.2})   Bush: {}", pos.x, pos.y, snap.in_bush),
            18.0,
            16.0 + 42.0 * s,
            14.0 * s,
            Color::rgb(176, 224, 255),
        );
        fonts.draw_medium(
            &format!("Camera: {cam_str}  |  World Tris: {map_tris}"),
            18.0,
            16.0 + 62.0 * s,
            14.0 * s,
            Color::rgb(224, 214, 194),
        );
        fonts.draw_medium(
            &format!("UI Scale: {:.0}%  |  1-Draw-Call Matrix Palette", s * 100.0),
            18.0,
            16.0 + 82.0 * s,
            13.0 * s,
            Color::rgb(154, 232, 128),
        );
    }

    // Subtle non-blocking grey veil while dead + Freecam active + Minimalist collapsible Death Recap on right!
    let mut over_recap = false;
    if !snap.alive {
        unsafe {
            DrawRectangle(0, 0, sw, sh, Color::rgba(14, 16, 22, 62));
        }
        let pill_txt = format!("{} {:.1}s", loc.hud_respawning_in, snap.respawn_timer.max(0.0));
        let ptw = fonts.measure_bold(&pill_txt, 15.0 * s);
        let pill_w = ptw.ceil() as i32 + sc(26.0);
        let pill_h = sc(26.0);
        let pill_x = (sw - pill_w) / 2;
        let pill_y = sc(48.0);
        unsafe {
            DrawRectangle(pill_x, pill_y, pill_w, pill_h, Color::rgba(28, 16, 16, 225));
            DrawRectangleLines(pill_x, pill_y, pill_w, pill_h, Color::rgb(218, 72, 66));
        }
        fonts.draw_bold(
            &pill_txt,
            pill_x as f32 + (pill_w as f32 - ptw) * 0.5,
            (pill_y + sc(5.0)) as f32,
            15.0 * s,
            Color::rgb(252, 212, 206),
        );

        if let Some(recap) = death_recap {
            over_recap = draw_death_recap_drawer(
                fonts,
                loc,
                portraits,
                recap,
                recap_expanded,
                margin + top_h + sc(8.0),
                s,
            );
        }
    }

    // Only treat interactive spell/stat box or Death Recap drawer as blocking clicks (click-through outer bezel!)
    over_recap
        || (mouse.x >= (px + 4) as f32
            && mouse.x <= (px + panel_w - 4) as f32
            && mouse.y >= (py + 4) as f32
            && mouse.y <= (py + panel_h - 4) as f32)
}

#[allow(clippy::too_many_arguments)]
fn draw_parchment_tooltip(
    fonts: &UiFonts,
    anchor_x: i32,
    bottom_y: i32,
    title: &str,
    meta: &str,
    body: &str,
    footer: Option<&str>,
    s: f32,
) {
    let sw = unsafe { GetScreenWidth() };
    let sc = |v: f32| (v * s).round() as i32;
    let w = sc(312.0).min(sw - 24);
    let pad = sc(12.0);
    let inner_w = (w - pad * 2) as f32;
    let body_fsz = 14.0 * s;
    let lines = wrap_text(fonts, body, body_fsz, inner_w);
    let line_h = sc(18.0);
    let has_meta = !meta.is_empty();
    let h = sc(34.0)
        + if has_meta { sc(18.0) } else { 0 }
        + (lines.len() as i32 * line_h)
        + if footer.is_some() { sc(22.0) } else { sc(10.0) };

    let x = (anchor_x - w / 2).clamp(12, sw - w - 12);
    let y = (bottom_y - h).max(12);

    unsafe {
        DrawRectangle(x, y, w, h, PARCHMENT_BG);
        DrawRectangleLines(x, y, w, h, PARCHMENT_EDGE);
        DrawRectangleLines(x + 2, y + 2, w - 4, h - 4, Color::rgba(156, 128, 78, 180));
    }

    let mut cy = (y + sc(9.0)) as f32;
    fonts.draw_bold(title, (x + pad) as f32, cy, 17.0 * s, INK_DARK);
    cy += 21.0 * s;

    if has_meta {
        fonts.draw_medium(meta, (x + pad) as f32, cy, 13.0 * s, Color::rgb(96, 62, 24));
        cy += 18.0 * s;
    }

    for line in &lines {
        fonts.draw_medium(line, (x + pad) as f32, cy, body_fsz, INK_DARK);
        cy += line_h as f32;
    }

    if let Some(foot) = footer {
        fonts.draw_medium(foot, (x + pad) as f32, cy + 4.0 * s, 12.0 * s, INK_MUTED);
    }
}

fn wrap_text(fonts: &UiFonts, text: &str, font_size: f32, max_w: f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let cand = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{cur} {word}")
        };
        if fonts.measure_medium(&cand, font_size) <= max_w || cur.is_empty() {
            cur = cand;
        } else {
            out.push(cur);
            cur = word.to_string();
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Voice chat status on the left edge: own microphone state, then who is speaking.
pub fn draw_voice_panel(fonts: &UiFonts, loc: &Locale, voice: &VoiceChat, net: &NetClient, ui_scale: f32) {
    let s = ui_scale.clamp(0.85, 2.0);
    let sc = |v: f32| (v * s).round() as i32;
    let x = sc(12.0);
    let mut y = sc(150.0);
    // The bar is the actual loudness: a name with an empty bar is sending silence.
    let mut row = |text: &str, dot: Color, level: f32| {
        let w = fonts.measure_bold(text, 14.0 * s) as i32 + sc(34.0);
        unsafe {
            DrawRectangle(x, y, w, sc(24.0), Color::rgba(22, 18, 16, 215));
            DrawRectangleLines(x, y, w, sc(24.0), BRONZE);
            DrawRectangle(x, y + sc(21.0), (w as f32 * level.sqrt()) as i32, sc(3.0), Color::rgb(86, 206, 108));
            DrawCircle(x + sc(13.0), y + sc(12.0), 5.0 * s, dot);
        }
        fonts.draw_bold(text, (x + sc(25.0)) as f32, (y + sc(4.0)) as f32, 14.0 * s, Color::WHITE);
        y += sc(28.0);
    };
    if voice.talking() {
        if voice.mic_failed() {
            row(loc.voice_no_mic, Color::rgb(150, 140, 130), 0.0);
        } else {
            row(loc.voice_talking, Color::rgb(240, 70, 60), voice.mic_level());
            if voice.mic_silent() {
                row(loc.voice_mic_silent, Color::rgb(240, 190, 70), 0.0);
            }
        }
    }
    if voice.speaker_failed() {
        row(loc.voice_no_speaker, Color::rgb(150, 140, 130), 0.0);
    }
    voice.for_each_speaking(|net_id, level| {
        if let Some(p) = net.roster.iter().find(|r| r.net_id == net_id) {
            let ally = p.team == net.player_team;
            row(&p.name, if ally { Color::rgb(86, 170, 255) } else { Color::rgb(240, 96, 80) }, level);
        }
    });
}

/// Allied team portraits stacked cleanly above the minimap with real 3D faces + R Ready emerald gem!
pub fn draw_team_portraits(
    fonts: &UiFonts,
    portraits_lib: &PortraitLibrary,
    portraits: &[TeamPortraitData],
    minimap_top_y: i32,
    minimap_left: bool,
    ui_scale: f32,
) {
    if portraits.is_empty() {
        return;
    }
    let sw = unsafe { GetScreenWidth() };
    let s = ui_scale.clamp(0.85, 2.0);
    let sc = |v: f32| (v * s).round() as i32;
    let card_w = sc(182.0);
    let card_h = sc(42.0);
    let gap = sc(6.0);
    let x = if minimap_left { sc(10.0) } else { sw - card_w - sc(10.0) };

    for (idx, p) in portraits.iter().enumerate() {
        let y = minimap_top_y - sc(12.0) - ((idx as i32 + 1) * (card_h + gap));
        if y < sc(64.0) {
            break;
        }
        unsafe {
            DrawRectangle(x, y, card_w, card_h, STONE_BG);
            DrawRectangleLines(x, y, card_w, card_h, BRONZE);
        }
        let csz = sc(30.0);
        portraits_lib.draw_champion(
            p.champ,
            x + sc(6.0),
            y + sc(6.0),
            csz,
            p.alive,
            if p.alive { BRONZE_HI } else { Color::rgb(96, 76, 72) },
        );

        let info_x = x + sc(42.0);
        let bar_w = card_w - sc(70.0);
        fonts.draw_bold(
            &p.name,
            info_x as f32,
            (y + sc(4.0)) as f32,
            13.0 * s,
            if p.alive { Color::WHITE } else { Color::rgb(160, 148, 140) },
        );

        let hp_r = (p.hp / p.max_hp.max(1.0)).clamp(0.0, 1.0);
        let mp_r = if p.max_mana > 0.0 {
            (p.mana / p.max_mana).clamp(0.0, 1.0)
        } else {
            0.0
        };
        unsafe {
            DrawRectangle(info_x, y + sc(22.0), bar_w, sc(7.0), Color::rgb(44, 18, 16));
            DrawRectangle(info_x, y + sc(22.0), (bar_w as f32 * hp_r) as i32, sc(7.0), Color::rgb(52, 198, 86));
            if p.max_mana > 0.0 {
                DrawRectangle(info_x, y + sc(31.0), bar_w, sc(4.0), Color::rgb(18, 26, 44));
                DrawRectangle(info_x, y + sc(31.0), (bar_w as f32 * mp_r) as i32, sc(4.0), Color::rgb(62, 142, 232));
            }
        }

        // Ultimate (R) Ready Gem on the right edge!
        let gem_x = x + card_w - sc(14.0);
        let gem_y = y + card_h / 2;
        let ult_ready = p.ult_cd <= 0.05;
        unsafe {
            DrawCircle(gem_x, gem_y, 7.5 * s, Color::rgb(16, 14, 12));
            DrawCircle(
                gem_x,
                gem_y,
                6.0 * s,
                if ult_ready {
                    Color::rgb(62, 236, 122)
                } else {
                    Color::rgb(58, 54, 52)
                },
            );
        }
        if !p.alive {
            let dead_s = format!("{:.0}", p.respawn_timer.ceil());
            let dw = fonts.measure_bold(&dead_s, 15.0 * s);
            fonts.draw_bold(
                &dead_s,
                (x + sc(6.0)) as f32 + (csz as f32 - dw) * 0.5,
                (y + sc(12.0)) as f32,
                15.0 * s,
                Color::rgb(255, 96, 86),
            );
        } else if !ult_ready {
            let cd_s = format!("{:.0}", p.ult_cd.ceil());
            let cw = fonts.measure_medium(&cd_s, 10.5 * s);
            fonts.draw_medium(
                &cd_s,
                gem_x as f32 - cw * 0.5,
                gem_y as f32 - 5.5 * s,
                10.5 * s,
                Color::rgb(218, 210, 196),
            );
        }
    }
}

/// Top-left Target Frame with real 3D face portrait + live stats & resistances.
pub fn draw_target_frame(
    fonts: &UiFonts,
    portraits_lib: &PortraitLibrary,
    target: &TargetFrameData,
    ui_scale: f32,
) {
    let s = ui_scale.clamp(0.85, 2.0);
    let sc = |v: f32| (v * s).round() as i32;
    let x = sc(12.0);
    let y = sc(34.0);
    let w = sc(258.0);
    let h = if target.max_mana > 0.0 { sc(86.0) } else { sc(78.0) };
    let accent = match target.team {
        Team::Blue => Color::rgb(72, 168, 248),
        Team::Red => Color::rgb(232, 68, 62),
        Team::Neutral => Color::rgb(218, 182, 64),
    };

    unsafe {
        DrawRectangle(x, y, w, h, STONE_BG);
        DrawRectangle(x + 2, y + 2, w - 4, h - 4, STONE_INNER);
        DrawRectangleLines(x, y, w, h, accent);
    }

    let psz = sc(46.0);
    portraits_lib.draw_unit_kind(target.kind, x + sc(8.0), y + sc(10.0), psz, accent);

    let bx = x + sc(62.0);
    let bw = w - sc(72.0);
    fonts.draw_bold(&target.name, bx as f32, (y + sc(6.0)) as f32, 15.0 * s, Color::WHITE);

    let hp_y = y + sc(26.0);
    let hp_h = sc(12.0);
    let denom = target.max_hp.max(target.hp + target.shield).max(1.0);
    let hp_w = ((target.hp / denom).clamp(0.0, 1.0) * bw as f32) as i32;
    let sh_w = (((target.hp + target.shield) / denom).clamp(0.0, 1.0) * bw as f32) as i32 - hp_w;

    unsafe {
        DrawRectangle(bx, hp_y, bw, hp_h, Color::rgb(46, 18, 16));
        DrawRectangle(bx, hp_y, hp_w, hp_h, accent);
        if sh_w > 0 {
            DrawRectangle(bx + hp_w, hp_y, sh_w, hp_h, Color::rgb(234, 238, 244));
        }
    }
    let hp_txt = format!("{:.0}/{:.0}", target.hp, target.max_hp);
    let htw = fonts.measure_medium(&hp_txt, 11.5 * s);
    fonts.draw_medium(
        &hp_txt,
        bx as f32 + (bw as f32 - htw) * 0.5,
        hp_y as f32,
        11.5 * s,
        Color::WHITE,
    );

    let mut stats_y = y + sc(43.0);
    if target.max_mana > 0.0 {
        let mp_y = hp_y + hp_h + sc(2.0);
        let mp_h = sc(5.0);
        let mp_w = ((target.mana / target.max_mana).clamp(0.0, 1.0) * bw as f32) as i32;
        unsafe {
            DrawRectangle(bx, mp_y, bw, mp_h, Color::rgb(18, 26, 44));
            DrawRectangle(bx, mp_y, mp_w, mp_h, Color::rgb(60, 142, 232));
        }
        stats_y = mp_y + mp_h + sc(4.0);
    }

    let line1 = format!("AD {:.0}  AP {:.0}  MS {:.1}", target.ad, target.ap, target.move_speed);
    let line2 = format!("ARM {:.0}  MR {:.0}", target.armor, target.mr);
    fonts.draw_medium(&line1, bx as f32, stats_y as f32, 12.5 * s, Color::rgb(228, 218, 198));
    fonts.draw_medium(&line2, bx as f32, (stats_y + sc(15.0)) as f32, 12.5 * s, Color::rgb(168, 206, 236));
}

/// Minimalist collapsible LoL-style Death Recap drawer on the right edge (with 3D face portraits
/// and deconstructed AD=red / AP=blue / True=white bars per source!).
fn draw_death_recap_drawer(
    fonts: &UiFonts,
    loc: &Locale,
    portraits: &PortraitLibrary,
    recap: &DeathRecapData,
    expanded: &mut bool,
    top_y: i32,
    s: f32,
) -> bool {
    let sw = unsafe { GetScreenWidth() };
    let mouse = unsafe { GetMousePosition() };
    let clicked = unsafe { IsMouseButtonPressed(MOUSE_BUTTON_LEFT) };
    let sc = |v: f32| (v * s).round() as i32;

    let margin = sc(10.0);
    let hdr_h = sc(28.0);

    if !*expanded {
        let cw = sc(158.0);
        let cx = sw - cw - margin;
        let hovered = mouse.x >= cx as f32
            && mouse.x <= (cx + cw) as f32
            && mouse.y >= top_y as f32
            && mouse.y <= (top_y + hdr_h) as f32;
        unsafe {
            DrawRectangle(cx, top_y, cw, hdr_h, STONE_BG);
            DrawRectangleLines(cx, top_y, cw, hdr_h, if hovered { BRONZE_HI } else { BRONZE });
        }
        let lbl = "DEATH RECAP [+]";
        let lw = fonts.measure_bold(lbl, 13.0 * s);
        fonts.draw_bold(
            lbl,
            cx as f32 + (cw as f32 - lw) * 0.5,
            (top_y + sc(7.0)) as f32,
            13.0 * s,
            if hovered { GOLD_TEXT } else { Color::rgb(236, 226, 206) },
        );
        if hovered && clicked {
            *expanded = true;
        }
        return hovered;
    }

    let w = sc(286.0).min(sw - 24);
    let x = sw - w - margin;
    let rows = recap.sources.len().min(4) as i32;
    let row_h = sc(34.0);
    let h = hdr_h + sc(42.0) + rows * row_h + sc(32.0);

    let hovered_all = mouse.x >= x as f32
        && mouse.x <= (x + w) as f32
        && mouse.y >= top_y as f32
        && mouse.y <= (top_y + h) as f32;
    let hovered_hdr = mouse.x >= x as f32
        && mouse.x <= (x + w) as f32
        && mouse.y >= top_y as f32
        && mouse.y <= (top_y + hdr_h) as f32;

    unsafe {
        DrawRectangle(x, top_y, w, h, Color::rgba(24, 21, 18, 236));
        DrawRectangle(x, top_y, w, hdr_h, Color::rgba(42, 34, 28, 245));
        DrawRectangleLines(x, top_y, w, h, BRONZE);
        DrawRectangleLines(x, top_y, w, hdr_h, if hovered_hdr { BRONZE_HI } else { BRONZE });
    }

    let hdr_txt = format!("DEATH RECAP ({:.1}s | {:.1}s CC)", recap.combat_duration, recap.cc_duration);
    fonts.draw_bold(&hdr_txt, (x + sc(8.0)) as f32, (top_y + sc(7.0)) as f32, 12.5 * s, GOLD_TEXT);
    let tog = "[-]";
    let tw = fonts.measure_bold(tog, 13.0 * s);
    fonts.draw_bold(tog, (x + w - sc(8.0)) as f32 - tw, (top_y + sc(6.0)) as f32, 13.0 * s, Color::rgb(218, 210, 194));
    if hovered_hdr && clicked {
        *expanded = false;
    }

    // Total deconstructed AD (Red) / AP (Blue) / True (White) bar
    let bx = x + sc(10.0);
    let bw = w - sc(20.0);
    let by = top_y + hdr_h + sc(8.0);
    let bh = sc(10.0);
    let total = recap.total_damage().max(1.0);
    let p_w = ((recap.total_physical / total) * bw as f32).round() as i32;
    let m_w = ((recap.total_magic / total) * bw as f32).round() as i32;
    let t_w = (bw - p_w - m_w).max(0);

    unsafe {
        DrawRectangle(bx, by, p_w, bh, Color::rgb(224, 68, 56)); // Red = AD / Physical
        DrawRectangle(bx + p_w, by, m_w, bh, Color::rgb(64, 144, 238)); // Blue = AP / Magic
        DrawRectangle(bx + p_w + m_w, by, t_w, bh, Color::rgb(242, 242, 240)); // White = True
        DrawRectangleLines(bx, by, bw, bh, Color::rgb(12, 10, 10));
    }

    let split_lbl = format!(
        "AD {:.0}  |  AP {:.0}  |  {:.0} total",
        recap.total_physical, recap.total_magic, total
    );
    fonts.draw_medium(&split_lbl, bx as f32, (by + bh + sc(4.0)) as f32, 11.5 * s, Color::rgb(196, 188, 174));

    // Left-aligned source rows: [3D Face Portrait] Name + AD/AP bar + dmg
    let mut ry = by + bh + sc(22.0);
    let psz = sc(28.0);
    let max_src = recap.sources.first().map_or(1.0, |s| s.total().max(1.0));
    for src in recap.sources.iter().take(4) {
        let border = if src.is_killer {
            Color::rgb(245, 72, 62)
        } else {
            BRONZE
        };
        portraits.draw_death_source(src.kind, bx, ry, psz, border);

        let rx = bx + psz + sc(8.0);
        let rw = bw - psz - sc(8.0);
        let src_name = match src.kind {
            DeathSourceKind::Champion(c) => c.meta().name,
            DeathSourceKind::Turret => loc.recap_src_turret,
            DeathSourceKind::Minions => loc.recap_src_minions,
            DeathSourceKind::Unknown => loc.recap_src_unknown,
        };
        fonts.draw_bold(
            src_name,
            rx as f32,
            ry as f32,
            13.0 * s,
            if src.is_killer { Color::rgb(255, 118, 106) } else { Color::rgb(236, 230, 218) },
        );
        let dmg_txt = format!("{:.0}", src.total());
        let dw = fonts.measure_bold(&dmg_txt, 13.0 * s);
        fonts.draw_bold(&dmg_txt, (rx + rw) as f32 - dw, ry as f32, 13.0 * s, Color::WHITE);

        // Per-source deconstructed bar (AD red + AP blue + True white)
        let sby = ry + sc(17.0);
        let sbh = sc(7.0);
        let bar_total_w = ((src.total() / max_src) * rw as f32).round() as i32;
        let stot = src.total().max(1.0);
        let sp_w = ((src.physical / stot) * bar_total_w as f32).round() as i32;
        let sm_w = ((src.magic / stot) * bar_total_w as f32).round() as i32;
        let st_w = (bar_total_w - sp_w - sm_w).max(0);
        unsafe {
            DrawRectangle(rx, sby, rw, sbh, Color::rgb(36, 32, 28));
            DrawRectangle(rx, sby, sp_w, sbh, Color::rgb(224, 68, 56));
            DrawRectangle(rx + sp_w, sby, sm_w, sbh, Color::rgb(64, 144, 238));
            DrawRectangle(rx + sp_w + sm_w, sby, st_w, sbh, Color::rgb(242, 242, 240));
        }

        ry += row_h;
    }

    // Subtle 1-line dry OSRS tip at footer
    let turret_dmg: f32 = recap
        .sources
        .iter()
        .filter(|s| s.kind == DeathSourceKind::Turret)
        .map(|s| s.total())
        .sum();
    let minion_dmg: f32 = recap
        .sources
        .iter()
        .filter(|s| s.kind == DeathSourceKind::Minions)
        .map(|s| s.total())
        .sum();
    let tip = if turret_dmg > total * 0.32 {
        loc.recap_tip_turret
    } else if minion_dmg > total * 0.25 {
        loc.recap_tip_minions
    } else if recap.cc_duration >= 2.2 {
        loc.recap_tip_cc
    } else if recap.total_magic > total * 0.60 {
        loc.recap_tip_magic
    } else if recap.total_physical > total * 0.65 {
        loc.recap_tip_physical
    } else {
        loc.recap_tip_generic
    };
    let lines = wrap_text(fonts, tip, 11.0 * s, bw as f32);
    let mut ty = (top_y + h - sc(28.0)) as f32;
    for l in lines.iter().take(2) {
        fonts.draw_medium(l, bx as f32, ty, 11.0 * s, Color::rgb(174, 166, 148));
        ty += 13.0 * s;
    }

    hovered_all
}

/// Evaluates which quadrant of the 4-way Ping Wheel is selected given wheel center and mouse pos.
pub fn pick_ping_wheel_selection(center: Vector2, mouse: Vector2, ui_scale: f32) -> Option<PingKind> {
    let dx = mouse.x - center.x;
    let dy = mouse.y - center.y;
    let deadzone = 20.0 * ui_scale.clamp(0.85, 1.8);
    if dx * dx + dy * dy < deadzone * deadzone {
        return None;
    }
    if dx.abs() > dy.abs() {
        if dx < 0.0 {
            Some(PingKind::Missing) // West = ?
        } else {
            Some(PingKind::Assist) // East = +
        }
    } else if dy < 0.0 {
        Some(PingKind::OnMyWay) // North = >>
    } else {
        Some(PingKind::Danger) // South = !
    }
}

/// Draws the 4-way Radial Ping Wheel (`On My Way`, `Danger`, `Assist`, `? Missing`).
pub fn draw_ping_wheel(
    fonts: &UiFonts,
    loc: &Locale,
    center: Vector2,
    selected: Option<PingKind>,
    ui_scale: f32,
) {
    let s = ui_scale.clamp(0.85, 1.8);
    let cx = center.x as i32;
    let cy = center.y as i32;
    let outer_r = 78.0 * s;
    let inner_r = 22.0 * s;

    unsafe {
        DrawCircle(cx, cy, outer_r, Color::rgba(22, 19, 16, 215));
        DrawCircleLines(cx, cy, outer_r, BRONZE_HI);
        DrawCircle(cx, cy, inner_r, STONE_BG);
        DrawCircleLines(cx, cy, inner_r, BRONZE);
    }

    let entries = [
        (PingKind::OnMyWay, 0.0, -50.0),
        (PingKind::Danger, 0.0, 50.0),
        (PingKind::Assist, 52.0, 0.0),
        (PingKind::Missing, -52.0, 0.0),
    ];

    for (kind, ox, oy) in entries {
        let px = center.x + ox * s;
        let py = center.y + oy * s;
        let active = selected == Some(kind);
        let col = ping_color(kind);
        if active {
            unsafe {
                DrawCircle(px as i32, py as i32, 22.0 * s, Color::rgba(col.r, col.g, col.b, 65));
                DrawCircleLines(px as i32, py as i32, 22.0 * s, col);
            }
        }
        let g = ping_glyph(kind);
        let gsz = if active { 24.0 * s } else { 20.0 * s };
        let gw = fonts.measure_bold(g, gsz);
        fonts.draw_bold(
            g,
            px - gw * 0.5,
            py - gsz * 0.55,
            gsz,
            if active { Color::WHITE } else { col },
        );
    }

    let center_lbl = match selected {
        Some(k) => loc.ping_label(k),
        None => loc.ping_wheel_title,
    };
    let lsz = 13.5 * s;
    let lw = fonts.measure_bold(center_lbl, lsz);
    fonts.draw_bold(
        center_lbl,
        center.x - lw * 0.5,
        center.y + outer_r + 8.0 * s,
        lsz,
        selected.map(ping_color).unwrap_or(GOLD_TEXT),
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorKind {
    Default,
    AttackSword,
    AllyShield,
    AttackMoveReticle,
}

/// Compact high-contrast LoL/OSRS vector cursor (user-scalable via `cursor_scale_pct`,
/// turns vivid crimson-red with red core detail when Target Champions Only is active!).
pub fn draw_custom_cursor(
    pos: Vector2,
    kind: CursorKind,
    tco_active: bool,
    ui_scale: f32,
    cursor_scale_pct: u16,
) {
    let x = pos.x;
    let y = pos.y;
    let user_mul = (cursor_scale_pct as f32 / 100.0).clamp(0.55, 1.6);
    let cs = (ui_scale.clamp(0.85, 1.7) * user_mul * 0.86).clamp(0.52, 2.0);
    let p = |dx: f32, dy: f32| Vector2 {
        x: x + dx * cs,
        y: y + dy * cs,
    };
    let outline = Color::rgba(8, 8, 12, 255);

    unsafe {
        match kind {
            CursorKind::Default => {
                let tip = p(0.0, 0.0);
                let left = p(0.0, 21.0);
                let notch = p(6.2, 15.2);
                let right = p(15.6, 13.8);

                // Crisp jet-black outer silhouette
                DrawTriangle(p(-2.0, -2.4), p(-2.0, 24.2), p(6.8, 16.8), outline);
                DrawTriangle(p(-2.0, -2.4), p(6.8, 16.8), p(18.6, 15.0), outline);
                DrawLineEx(p(-1.2, -1.4), p(-1.2, 22.8), 2.1 * cs, outline);
                DrawLineEx(p(-1.2, -1.4), p(17.4, 14.4), 2.1 * cs, outline);

                if tco_active {
                    // Target Champions Only active: distinct LoL-style crimson-red pointer + bright core!
                    DrawTriangle(tip, left, notch, Color::rgb(255, 198, 192));
                    DrawTriangle(tip, notch, right, Color::rgb(238, 46, 42));
                    DrawLineEx(tip, left, 1.5 * cs, Color::rgb(255, 58, 52));
                    DrawLineEx(tip, right, 1.5 * cs, Color::rgb(255, 58, 52));
                    DrawLineEx(tip, notch, 1.5 * cs, Color::rgb(172, 18, 18));
                    let gem = p(6.0, 11.4);
                    DrawCircle(gem.x as i32, gem.y as i32, 3.0 * cs, outline);
                    DrawCircle(gem.x as i32, gem.y as i32, 2.1 * cs, Color::rgb(255, 52, 46));
                } else {
                    DrawTriangle(tip, left, notch, Color::rgb(252, 252, 255));
                    DrawTriangle(tip, notch, right, Color::rgb(138, 206, 255));
                    DrawLineEx(tip, left, 1.3 * cs, Color::rgb(255, 224, 112));
                    DrawLineEx(tip, right, 1.3 * cs, Color::rgb(255, 224, 112));
                    DrawLineEx(tip, notch, 1.2 * cs, Color::rgb(34, 86, 154));
                }
            }
            CursorKind::AttackSword => {
                let tip = p(0.0, 0.0);
                let bl_l = p(4.0, 10.8);
                let bl_r = p(10.8, 4.0);
                let base_l = p(13.2, 17.6);
                let base_r = p(17.6, 13.2);
                let mid = p(15.4, 15.4);

                DrawTriangle(p(-2.1, -2.1), p(2.6, 12.4), p(12.4, 2.6), outline);
                DrawTriangle(p(2.6, 12.4), p(13.2, 19.8), p(19.8, 13.2), outline);
                DrawTriangle(p(2.6, 12.4), p(19.8, 13.2), p(12.4, 2.6), outline);

                let bright_edge = if tco_active {
                    Color::rgb(255, 118, 102)
                } else {
                    Color::rgb(255, 212, 198)
                };
                let crimson_edge = Color::rgb(248, 44, 38);
                DrawTriangle(tip, bl_l, mid, crimson_edge);
                DrawTriangle(tip, mid, bl_r, bright_edge);
                DrawTriangle(bl_l, base_l, mid, crimson_edge);
                DrawTriangle(bl_r, mid, base_r, bright_edge);
                DrawLineEx(tip, mid, 1.2 * cs, Color::rgb(255, 246, 240));

                let g1 = p(9.5, 20.8);
                let g2 = p(20.8, 9.5);
                DrawLineEx(g1, g2, 4.8 * cs, outline);
                DrawLineEx(
                    g1,
                    g2,
                    2.5 * cs,
                    if tco_active { Color::rgb(255, 58, 52) } else { Color::rgb(255, 218, 86) },
                );

                let grip_end = p(22.0, 22.0);
                DrawLineEx(mid, grip_end, 4.8 * cs, outline);
                DrawLineEx(mid, grip_end, 2.3 * cs, Color::rgb(112, 68, 36));
                let pom = p(20.2, 20.2);
                let ps = (4.2 * cs).round() as i32;
                DrawRectangle(pom.x as i32 - 1, pom.y as i32 - 1, ps + 2, ps + 2, outline);
                DrawRectangle(
                    pom.x as i32,
                    pom.y as i32,
                    ps,
                    ps,
                    if tco_active { Color::rgb(255, 58, 52) } else { Color::rgb(255, 218, 86) },
                );
            }
            CursorKind::AllyShield => {
                let tip = p(0.0, 0.0);
                let left = p(0.0, 21.0);
                let notch = p(6.2, 15.2);
                let right = p(15.6, 13.8);
                DrawTriangle(p(-2.0, -2.4), p(-2.0, 24.2), p(6.8, 16.8), outline);
                DrawTriangle(p(-2.0, -2.4), p(6.8, 16.8), p(18.6, 15.0), outline);
                DrawTriangle(tip, left, notch, Color::rgb(176, 242, 255));
                DrawTriangle(tip, notch, right, Color::rgb(46, 182, 255));
                DrawLineEx(
                    tip,
                    left,
                    1.3 * cs,
                    if tco_active { Color::rgb(255, 68, 62) } else { Color::WHITE },
                );
                DrawLineEx(
                    tip,
                    right,
                    1.3 * cs,
                    if tco_active { Color::rgb(255, 68, 62) } else { Color::WHITE },
                );
            }
            CursorKind::AttackMoveReticle => {
                let red = Color::rgb(255, 62, 54);
                DrawCircleLines(x as i32, y as i32, 10.2 * cs, outline);
                DrawCircleLines(x as i32, y as i32, 9.0 * cs, red);
                DrawCircleLines(x as i32, y as i32, 7.8 * cs, outline);
                for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                    DrawLineEx(p(dx * 4.5, dy * 4.5), p(dx * 13.0, dy * 13.0), 3.6 * cs, outline);
                    DrawLineEx(p(dx * 5.0, dy * 5.0), p(dx * 12.2, dy * 12.2), 1.8 * cs, red);
                }
                let d = (3.6 * cs).round() as i32;
                DrawRectangle(x as i32 - d / 2 - 1, y as i32 - d / 2 - 1, d + 2, d + 2, outline);
                DrawRectangle(x as i32 - d / 2, y as i32 - d / 2, d, d, Color::WHITE);
            }
        }
    }
}
