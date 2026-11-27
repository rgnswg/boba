use crate::ffi::{
    Camera3D, Color, DrawCircleLines, DrawLineEx, DrawRectangle, DrawRectangleLines, DrawTriangle,
    GetFPS, GetScreenHeight, GetScreenWidth, GetWorldToScreen, UiFonts, Vector2, Vector3,
};
use boba_sim::{ChampionId, StatusFlags, Team};
use glam::Vec2;
use std::collections::HashMap;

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
    pub passive_stacks: u8,
    pub passive_cd: f32,
    pub in_bush: u8,
    pub alive: bool,
    pub respawn_timer: f32,
    pub kills: u16,
    pub deaths: u16,
    pub attack_move_mode: bool,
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
            trailing_hp: HashMap::with_capacity(32),
        }
    }

    pub fn draw_unit_healthbar(&mut self, lbl: &UnitHudData, cam: Camera3D, fonts: &UiFonts, dt: f32) {
        let sp = unsafe { GetWorldToScreen(lbl.world_head, cam) };
        let bar_w = if lbl.is_player { 94 } else { 82 };
        let hp_h = 9;
        let mana_h = if lbl.max_mana > 0.0 { 4 } else { 0 };
        let x = sp.x as i32 - bar_w / 2;
        let y = sp.y as i32 - 14;

        // Smoothly decay trailing damage bar toward current HP
        let trail = self.trailing_hp.entry(lbl.net_id).or_insert(lbl.hp);
        if *trail < lbl.hp {
            *trail = lbl.hp;
        } else {
            *trail = (*trail - (lbl.max_hp * 0.55) * dt).max(lbl.hp);
        }

        // LoL rule: if HP + Shield > MaxHP, scale bar to HP + Shield so shield always fits cleanly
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
            // Trailing damage drop bar
            if trail_px > hp_px {
                DrawRectangle(x + hp_px, y, trail_px - hp_px, hp_h, Color::rgb(245, 212, 112));
            }
            // Current HP
            DrawRectangle(x, y, hp_px, hp_h, hp_color);
            // Shield white bar segment
            if shield_px > 0 {
                DrawRectangle(x + hp_px, y, shield_px, hp_h, Color::rgb(236, 240, 246));
            }

            // 100 HP LoL tick marks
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

        // CC status bar above unit name (LoL-style)
        let mut label_y = y as f32 - 18.0;
        if let Some((flag, rem, dur)) = lbl.primary_cc {
            let cc_text = match flag {
                StatusFlags::AIRBORNE => "POR LOS AIRES",
                StatusFlags::STUNNED => "ATURDIDO",
                StatusFlags::ROOTED => "INMOVILIZADO",
                StatusFlags::SILENCED => "SILENCIADO",
                _ => "CC",
            };
            let cc_w = fonts.measure_bold(cc_text, 13.0);
            fonts.draw_bold(
                cc_text,
                x as f32 + (bar_w as f32 - cc_w) * 0.5,
                label_y - 16.0,
                13.0,
                Color::rgb(255, 224, 88),
            );
            let frac = (rem / dur.max(0.05)).clamp(0.0, 1.0);
            unsafe {
                DrawRectangle(x + 6, y - 20, bar_w - 12, 3, Color::rgba(12, 12, 14, 210));
                DrawRectangle(
                    x + 6,
                    y - 20,
                    ((bar_w - 12) as f32 * frac) as i32,
                    3,
                    Color::rgb(255, 214, 72),
                );
            }
            label_y -= 4.0;
        } else if lbl.status.contains(StatusFlags::SLOWED) {
            let sw = fonts.measure_medium("RALENTIZADO", 11.0);
            fonts.draw_medium(
                "RALENTIZADO",
                x as f32 + (bar_w as f32 - sw) * 0.5,
                label_y - 12.0,
                11.0,
                Color::rgb(134, 216, 255),
            );
        }

        let font_sz = 15.0;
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

#[allow(clippy::too_many_arguments)]
pub fn draw_combat_hud(
    fonts: &UiFonts,
    snap: &PlayerHudSnapshot,
    cam_locked: bool,
    debug: bool,
    dt: f32,
    pos: Vec2,
    map_tris: usize,
    is_online: bool,
) {
    let sw = unsafe { GetScreenWidth() };
    let sh = unsafe { GetScreenHeight() };
    let fps = unsafe { GetFPS() };
    let meta = snap.champ.meta();
    let specs = snap.champ.spell_specs();

    let stone_bg = Color::rgba(38, 33, 28, 236);
    let stone_inner = Color::rgba(24, 21, 18, 240);
    let bronze_border = Color::rgb(148, 122, 78);

    // Top-right FPS + Ping (when Online) + K/D
    let perf = if let Some(ms) = snap.ping_ms {
        format!("{fps} FPS  |  {ms} ms")
    } else {
        format!("{fps} FPS ({:.2} ms)", dt * 1000.0)
    };
    let score = if snap.ping_ms.is_some() {
        format!("K/D: {}/{}   |   TAB: Tablero", snap.kills, snap.deaths)
    } else {
        format!(
            "K/D: {}/{}   |   IA (F2): {}",
            snap.kills,
            snap.deaths,
            if snap.sparring_ai { "ON" } else { "OFF" }
        )
    };
    let pw = fonts.measure_bold(&perf, 16.0).max(fonts.measure_medium(&score, 14.0)).ceil() as i32;
    unsafe {
        DrawRectangle(sw - pw - 26, 10, pw + 16, 46, stone_bg);
        DrawRectangleLines(sw - pw - 26, 10, pw + 16, 46, bronze_border);
    }
    fonts.draw_bold(
        &perf,
        (sw - pw - 18) as f32,
        14.0,
        16.0,
        if fps >= 120 {
            Color::rgb(122, 238, 92)
        } else {
            Color::rgb(245, 212, 72)
        },
    );
    fonts.draw_medium(
        &score,
        (sw - pw - 18) as f32,
        34.0,
        14.0,
        if snap.sparring_ai {
            Color::rgb(255, 194, 86)
        } else {
            Color::rgb(206, 198, 182)
        },
    );

    // =========================================================================
    // BOTTOM MOBA COMBAT BAR (Stats | P + Q/W/E/R + Big HP/Mana Bars)
    // =========================================================================
    let panel_w = 640;
    let panel_h = 124;
    let px = (sw - panel_w) / 2;
    let py = sh - panel_h - 10;

    unsafe {
        DrawRectangle(px, py, panel_w, panel_h, stone_bg);
        DrawRectangle(px + 3, py + 3, panel_w - 6, panel_h - 6, stone_inner);
        DrawRectangleLines(px, py, panel_w, panel_h, bronze_border);
        DrawRectangleLines(px + 2, py + 2, panel_w - 4, panel_h - 4, Color::rgb(78, 66, 48));
    }

    // Left column: Champion title + live combat stats
    let left_x = (px + 12) as f32;
    fonts.draw_bold(meta.name, left_x, (py + 8) as f32, 21.0, Color::rgb(255, 220, 92));
    fonts.draw_medium(meta.title, left_x, (py + 29) as f32, 13.0, Color::rgb(188, 178, 158));

    let stat1 = format!("AD {:.0}   AP {:.0}", snap.ad, snap.ap);
    let stat2 = format!("ARM {:.0}   MR {:.0}", snap.armor, snap.mr);
    let stat3 = format!("AS {:.2}   MS {:.1}", snap.attack_speed, snap.move_speed);
    fonts.draw_medium(&stat1, left_x, (py + 50) as f32, 14.0, Color::rgb(242, 196, 132));
    fonts.draw_medium(&stat2, left_x, (py + 68) as f32, 14.0, Color::rgb(168, 206, 236));
    fonts.draw_medium(&stat3, left_x, (py + 86) as f32, 14.0, Color::rgb(184, 224, 174));

    if snap.attack_move_mode {
        fonts.draw_bold("ATTACK-MOVE [Click Izq]", left_x, (py + 104) as f32, 12.0, Color::rgb(255, 112, 92));
    } else if snap.in_bush != 0 {
        fonts.draw_bold("OCULTO EN ARBUSTO", left_x, (py + 104) as f32, 12.0, Color::rgb(112, 236, 118));
    }

    // Right section: Passive + Q / W / E / R spell slots
    let slots_x = px + 168;
    let slots_y = py + 10;

    // Passive box (44x56)
    unsafe {
        DrawRectangle(slots_x, slots_y + 4, 44, 52, Color::rgb(34, 30, 26));
        DrawRectangleLines(slots_x, slots_y + 4, 44, 52, Color::rgb(132, 112, 74));
    }
    fonts.draw_bold("P", (slots_x + 5) as f32, (slots_y + 6) as f32, 13.0, Color::rgb(218, 196, 128));
    if snap.passive_stacks > 0 {
        let st = format!("{}", snap.passive_stacks);
        let tw = fonts.measure_bold(&st, 22.0);
        fonts.draw_bold(&st, slots_x as f32 + (44.0 - tw) * 0.5, (slots_y + 24) as f32, 22.0, Color::rgb(116, 238, 186));
    } else if snap.passive_cd > 0.0 {
        let st = format!("{:.0}s", snap.passive_cd.ceil());
        let tw = fonts.measure_bold(&st, 15.0);
        fonts.draw_bold(&st, slots_x as f32 + (44.0 - tw) * 0.5, (slots_y + 28) as f32, 15.0, Color::rgb(196, 186, 168));
    }

    // Q, W, E, R boxes
    const KEYS: [&str; 4] = ["Q", "W", "E", "R"];
    let slot_w = 96;
    let slot_h = 60;
    let slot_gap = 8;

    for i in 0..4 {
        let sx = slots_x + 52 + (i as i32) * (slot_w + slot_gap);
        let sy = slots_y;
        let cd = snap.cooldowns[i];
        let max_cd = snap.max_cooldowns[i].max(0.01);
        let recast = snap.recasts[i];
        let spec = &specs[i];
        let oom = recast <= 0.0 && snap.mana < spec.mana_cost;
        let ready = recast > 0.0 || (cd <= 0.0 && !oom);

        let bg = if recast > 0.0 {
            Color::rgb(74, 54, 22)
        } else if !ready {
            Color::rgb(26, 24, 24)
        } else if i == 3 {
            Color::rgb(58, 34, 28)
        } else {
            Color::rgb(42, 38, 34)
        };
        let border = if recast > 0.0 {
            Color::rgb(255, 220, 76)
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
        }

        // Key badge
        fonts.draw_bold(KEYS[i], (sx + 6) as f32, (sy + 4) as f32, 16.0, Color::rgb(255, 226, 118));
        // Mana cost top-right
        if spec.mana_cost > 0.0 {
            let mc = format!("{:.0}", spec.mana_cost);
            let mw = fonts.measure_medium(&mc, 13.0);
            fonts.draw_medium(
                &mc,
                (sx + slot_w - 5) as f32 - mw,
                (sy + 5) as f32,
                13.0,
                if oom { Color::rgb(255, 108, 108) } else { Color::rgb(112, 186, 255) },
            );
        }
        // Short spell label
        let short_name = if recast > 0.0 {
            "RECAST!"
        } else {
            spec.name.split_whitespace().next().unwrap_or(spec.name)
        };
        fonts.draw_medium(
            short_name,
            (sx + 6) as f32,
            (sy + slot_h - 18) as f32,
            13.0,
            if recast > 0.0 {
                Color::rgb(255, 232, 92)
            } else if ready {
                Color::rgb(228, 220, 204)
            } else {
                Color::rgb(138, 132, 124)
            },
        );

        // Big cooldown number centered
        if cd > 0.0 && recast <= 0.0 {
            let txt = if cd < 1.0 {
                format!("{cd:.1}")
            } else {
                format!("{:.0}", cd.ceil())
            };
            let tw = fonts.measure_bold(&txt, 24.0);
            fonts.draw_bold(&txt, sx as f32 + (slot_w as f32 - tw) * 0.5, (sy + 17) as f32, 24.0, Color::WHITE);
        }
    }

    // Large HP (+Shield) and Mana bars below the spell row
    let bars_x = slots_x;
    let bars_w = 460;
    let hp_y = py + 76;
    let hp_h = 18;
    let mana_y = py + 97;
    let mana_h = 15;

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
    let htw = fonts.measure_bold(&hp_str, 15.0);
    fonts.draw_bold(&hp_str, bars_x as f32 + (bars_w as f32 - htw) * 0.5, (hp_y + 1) as f32, 15.0, Color::WHITE);

    if snap.max_mana > 0.0 {
        let mw = ((snap.mana / snap.max_mana).clamp(0.0, 1.0) * bars_w as f32) as i32;
        unsafe {
            DrawRectangle(bars_x, mana_y, bars_w, mana_h, Color::rgb(18, 26, 44));
            DrawRectangle(bars_x, mana_y, mw, mana_h, Color::rgb(52, 132, 224));
            DrawRectangleLines(bars_x, mana_y, bars_w, mana_h, Color::rgb(18, 16, 14));
        }
        let m_str = format!("{:.0} / {:.0}", snap.mana, snap.max_mana);
        let mtw = fonts.measure_medium(&m_str, 13.0);
        fonts.draw_medium(&m_str, bars_x as f32 + (bars_w as f32 - mtw) * 0.5, (mana_y + 1) as f32, 13.0, Color::rgb(228, 240, 255));
    }

    // Subtle control strip top-left when debug is off
    if !debug {
        let hint = "Click Der: Mover/Atacar  |  A: Attack-Move  |  Q W E R: Habilidades  |  1:Mongo 2:Valkor 4:Sylva  |  F2: IA";
        fonts.draw_medium(hint, 12.0, 10.0, 14.0, Color::rgba(226, 218, 198, 215));
    } else {
        let mode_str = if is_online { "ONLINE (ENet)" } else { "OFFLINE SANDBOX" };
        let cam_str = if cam_locked { "LOCKED" } else { "FREE" };
        unsafe {
            DrawRectangle(10, 10, 340, 120, stone_bg);
            DrawRectangleLines(10, 10, 340, 120, bronze_border);
        }
        fonts.draw_bold("[DEBUG F3 — OSRS HD]", 18.0, 16.0, 17.0, Color::rgb(255, 220, 92));
        fonts.draw_medium(&format!("Mode: {mode_str}"), 18.0, 38.0, 15.0, Color::WHITE);
        fonts.draw_medium(
            &format!("Pos: ({:.2}, {:.2})   Bush: {}", pos.x, pos.y, snap.in_bush),
            18.0,
            58.0,
            15.0,
            Color::rgb(176, 224, 255),
        );
        fonts.draw_medium(
            &format!("Camera: {cam_str}   |   World Tris: {map_tris}"),
            18.0,
            78.0,
            15.0,
            Color::rgb(224, 214, 194),
        );
        fonts.draw_medium(
            "1:Mongo 2:Valkor 4:Sylva (Kits QWER) | F2: Sparring IA",
            18.0,
            98.0,
            14.0,
            Color::rgb(154, 232, 128),
        );
    }

    // Death / Respawn Overlay
    if !snap.alive {
        unsafe {
            DrawRectangle(0, 0, sw, sh, Color::rgba(8, 10, 14, 145));
        }
        let title = "HAS MUERTO";
        let tw = fonts.measure_bold(title, 44.0);
        fonts.draw_bold(title, (sw as f32 - tw) * 0.5, sh as f32 * 0.38, 44.0, Color::rgb(238, 76, 68));

        let sub = format!("Reapareciendo en {:.1}s...", snap.respawn_timer.max(0.0));
        let sw_t = fonts.measure_bold(&sub, 24.0);
        fonts.draw_bold(&sub, (sw as f32 - sw_t) * 0.5, sh as f32 * 0.48, 24.0, Color::rgb(245, 236, 214));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorKind {
    Default,
    AttackSword,
    AllyShield,
    AttackMoveReticle,
}

/// Minimalist medieval/OSRS vector cursor drawn directly at the hotspot `(pos.x, pos.y)`:
/// - Default: crisp ivory & bronze dagger-arrow
/// - AttackSword: sleek diagonal OSRS sword pointing directly at the hovered target!
/// - AllyShield: soft sky-blue heraldic cursor for allied targeting (e.g. Mongo W)
/// - AttackMoveReticle: sharp crimson LoL attack-move crosshair
pub fn draw_custom_cursor(pos: Vector2, kind: CursorKind) {
    let x = pos.x;
    let y = pos.y;
    let p = |dx: f32, dy: f32| Vector2 { x: x + dx, y: y + dy };
    let outline = Color::rgba(14, 12, 10, 245);

    unsafe {
        match kind {
            CursorKind::Default => {
                // Subtle drop-shadow + crisp medieval bronze/ivory gauntlet pointer
                let tip = p(0.0, 0.0);
                let left = p(0.0, 21.0);
                let notch = p(6.0, 15.0);
                let right = p(15.0, 14.0);

                // Black border silhouette (CCW in screen space where +Y is down: tip -> left -> notch)
                let off = |dx: f32, dy: f32| Vector2 { x: x + dx, y: y + dy };
                DrawTriangle(off(-1.0, -1.5), off(-1.0, 23.0), off(6.5, 16.0), outline);
                DrawTriangle(off(-1.0, -1.5), off(6.5, 16.0), off(17.0, 14.8), outline);

                // Two-tone ivory/gold facets
                DrawTriangle(tip, left, notch, Color::rgb(232, 218, 178));
                DrawTriangle(tip, notch, right, Color::rgb(198, 174, 114));
                DrawLineEx(tip, notch, 1.2, Color::rgb(132, 106, 56));
            }
            CursorKind::AttackSword => {
                // Minimalist angled OSRS sword: blade tip sits right on the cursor hotspot (0, 0)!
                let tip = p(0.0, 0.0);
                let bl_l = p(4.0, 10.5);
                let bl_r = p(10.5, 4.0);
                let base_l = p(13.5, 18.0);
                let base_r = p(18.0, 13.5);

                // Crisp dark outer edge behind blade
                DrawTriangle(p(-1.5, -1.5), p(3.0, 12.0), p(12.0, 3.0), outline);
                DrawTriangle(p(3.0, 12.0), p(13.5, 19.8), p(19.8, 13.5), outline);
                DrawTriangle(p(3.0, 12.0), p(19.8, 13.5), p(12.0, 3.0), outline);

                // Two-tone razor blade (crimson-steel gleam for instant attack clarity!)
                let bright_edge = Color::rgb(252, 118, 96);
                let steel_edge = Color::rgb(218, 58, 52);
                let mid = p(15.8, 15.8);
                DrawTriangle(tip, bl_l, mid, steel_edge);
                DrawTriangle(tip, mid, bl_r, bright_edge);
                DrawTriangle(bl_l, base_l, mid, steel_edge);
                DrawTriangle(bl_r, mid, base_r, bright_edge);

                // Gold OSRS crossguard perpendicular to the blade
                let g1 = p(10.0, 21.5);
                let g2 = p(21.5, 10.0);
                DrawLineEx(g1, g2, 4.4, outline);
                DrawLineEx(g1, g2, 2.4, Color::rgb(234, 194, 78));

                // Dark leather grip + gold pommel
                let grip_end = p(22.5, 22.5);
                DrawLineEx(mid, grip_end, 4.6, outline);
                DrawLineEx(mid, grip_end, 2.4, Color::rgb(96, 62, 36));
                DrawRectangle((x + 21.0) as i32, (y + 21.0) as i32, 4, 4, Color::rgb(234, 194, 78));
            }
            CursorKind::AllyShield => {
                // Clean sky-blue pointer with subtle heraldic diamond accent
                let tip = p(0.0, 0.0);
                let left = p(0.0, 21.0);
                let notch = p(6.0, 15.0);
                let right = p(15.0, 14.0);
                DrawTriangle(p(-1.0, -1.5), p(-1.0, 23.0), p(6.5, 16.0), outline);
                DrawTriangle(p(-1.0, -1.5), p(6.5, 16.0), p(17.0, 14.8), outline);
                DrawTriangle(tip, left, notch, Color::rgb(112, 204, 255));
                DrawTriangle(tip, notch, right, Color::rgb(64, 154, 232));
            }
            CursorKind::AttackMoveReticle => {
                // Minimalist crimson LoL Attack-Move reticle
                let red = Color::rgb(245, 76, 68);
                DrawCircleLines(x as i32, y as i32, 9.5, outline);
                DrawCircleLines(x as i32, y as i32, 8.5, red);
                for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                    DrawLineEx(p(dx * 5.0, dy * 5.0), p(dx * 13.0, dy * 13.0), 3.0, outline);
                    DrawLineEx(p(dx * 5.5, dy * 5.5), p(dx * 12.5, dy * 12.5), 1.6, red);
                }
                DrawRectangle(x as i32 - 1, y as i32 - 1, 3, 3, red);
            }
        }
    }
}
