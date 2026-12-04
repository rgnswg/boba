use crate::ffi::{
    Color, DrawCircle, DrawCircleLines, DrawRectangle, DrawRectangleLines, DrawTexturePro,
    GenImageColor, GetMousePosition, GetScreenHeight, GetScreenWidth, IsMouseButtonDown,
    IsMouseButtonPressed, LoadTextureFromImage, MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT, Rectangle,
    SetTextureFilter, SetTextureWrap, TEXTURE_FILTER_BILINEAR, TEXTURE_WRAP_CLAMP, Texture2D,
    UnloadImage, UnloadTexture, UpdateTexture, Vector2,
};
use crate::vfx::{ActivePing, ping_color};
use boba_sim::{GameMap, Team, TileKind, UnitKind};
use glam::Vec2;
use std::ffi::c_void;

pub struct MinimapUnit {
    pub pos: Vec2,
    pub team: Team,
    pub kind: UnitKind,
    pub is_player: bool,
    pub invulnerable: bool,
}

pub struct MinimapInteraction {
    pub hovered: bool,
    pub pan_world: Option<Vec2>,
    pub move_world: Option<Vec2>,
}

/// Tactical diagonal ARAM minimap (128x128 live terrain + Fog of War texture, 1 draw call for map).
pub struct MinimapRenderer {
    width: usize,
    height: usize,
    origin: Vec2,
    span_x: f32,
    span_z: f32,
    base_rgb: Vec<[u8; 3]>,
    rgba_buf: Vec<u8>,
    texture: Texture2D,
    dirty_timer: f32,
    dragging_cam: bool,
}

impl MinimapRenderer {
    pub fn new(map: &GameMap) -> Self {
        let w = map.width;
        let h = map.height;
        let len = w * h;
        let mut base_rgb = vec![[20u8, 36, 48]; len];
        let mut rgba_buf = vec![255u8; len * 4];

        // Bake screen-true orientation:
        // pixel x (u) -> world Z (gy: 0..h)
        // pixel y (v) -> world -X (gx: w-1..0)
        for py in 0..h {
            let gx = w - 1 - py;
            for px in 0..w {
                let gy = px;
                let tile = map.tiles[gy * w + gx];
                let rgb = match tile {
                    TileKind::Void => [18, 34, 46],
                    TileKind::LowWall => [46, 40, 34],
                    TileKind::HighWall => [32, 28, 24],
                    TileKind::Floor => [96, 86, 72],
                    TileKind::Bush => [36, 78, 40],
                    TileKind::FountainBlue => [48, 86, 134],
                    TileKind::FountainRed => [132, 52, 48],
                };
                let idx = py * w + px;
                base_rgb[idx] = rgb;
                rgba_buf[idx * 4] = rgb[0];
                rgba_buf[idx * 4 + 1] = rgb[1];
                rgba_buf[idx * 4 + 2] = rgb[2];
                rgba_buf[idx * 4 + 3] = 255;
            }
        }

        let texture = unsafe {
            let img = GenImageColor(w as i32, h as i32, Color::BLACK);
            let tex = LoadTextureFromImage(img);
            UnloadImage(img);
            SetTextureFilter(tex, TEXTURE_FILTER_BILINEAR);
            SetTextureWrap(tex, TEXTURE_WRAP_CLAMP);
            UpdateTexture(tex, rgba_buf.as_ptr() as *const c_void);
            tex
        };

        Self {
            width: w,
            height: h,
            origin: map.origin,
            span_x: w as f32 * map.cell_size,
            span_z: h as f32 * map.cell_size,
            base_rgb,
            rgba_buf,
            texture,
            dirty_timer: 1.0,
            dragging_cam: false,
        }
    }

    /// Updates Fog of War shading on the minimap texture at 15 Hz (zero upload when unchanged).
    pub fn update_fog(&mut self, fog_grid: Option<&[u8]>, dt: f32) {
        self.dirty_timer += dt;
        if self.dirty_timer < (1.0 / 15.0) {
            return;
        }
        self.dirty_timer = 0.0;

        let w = self.width;
        let h = self.height;
        let mut changed = false;

        for py in 0..h {
            let gx = w - 1 - py;
            for px in 0..w {
                let gy = px;
                let idx = py * w + px;
                let vis = fog_grid
                    .and_then(|g| g.get(gy * w + gx).copied())
                    .map_or(true, |v| v > 0);
                let base = self.base_rgb[idx];
                let (r, g, b) = if vis {
                    (base[0], base[1], base[2])
                } else {
                    (
                        (base[0] as u16 * 45 / 100) as u8,
                        (base[1] as u16 * 50 / 100) as u8,
                        (base[2] as u16 * 62 / 100) as u8,
                    )
                };
                let p = idx * 4;
                if self.rgba_buf[p] != r || self.rgba_buf[p + 1] != g || self.rgba_buf[p + 2] != b {
                    self.rgba_buf[p] = r;
                    self.rgba_buf[p + 1] = g;
                    self.rgba_buf[p + 2] = b;
                    self.rgba_buf[p + 3] = 255;
                    changed = true;
                }
            }
        }

        if changed {
            unsafe {
                UpdateTexture(self.texture, self.rgba_buf.as_ptr() as *const c_void);
            }
        }
    }

    /// Minimap rect `(x, y, w, h)` in the bottom-left or bottom-right corner.
    pub fn rect(&self, scale: f32, left: bool) -> (i32, i32, i32, i32) {
        let sw = unsafe { GetScreenWidth() };
        let sh = unsafe { GetScreenHeight() };
        let s = scale.clamp(0.5, 4.0);
        let margin = (10.0 * s.min(2.0)).round() as i32;
        // Never cover more than ~45% of the shorter screen side.
        let max_size = ((sw.min(sh) as f32) * 0.45) as i32;
        let size = ((182.0 * s).round() as i32).min(max_size);
        let x = if left { margin } else { sw - size - margin };
        (x, sh - size - margin, size, size)
    }

    fn world_to_map(&self, pos: Vec2, rx: i32, ry: i32, rw: i32, rh: i32) -> (f32, f32) {
        let u = ((pos.y - self.origin.y) / self.span_z).clamp(0.0, 1.0);
        let v = (1.0 - (pos.x - self.origin.x) / self.span_x).clamp(0.0, 1.0);
        (rx as f32 + u * rw as f32, ry as f32 + v * rh as f32)
    }

    fn map_to_world(&self, mx: f32, my: f32, rx: i32, ry: i32, rw: i32, rh: i32) -> Vec2 {
        let u = ((mx - rx as f32) / rw as f32).clamp(0.0, 1.0);
        let v = ((my - ry as f32) / rh as f32).clamp(0.0, 1.0);
        let wx = self.origin.x + (1.0 - v) * self.span_x;
        let wz = self.origin.y + u * self.span_z;
        Vec2::new(wx, wz)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_and_interact(
        &mut self,
        units: &[MinimapUnit],
        relics: &[(Vec2, bool)],
        pings: &[ActivePing],
        cam_target: Vec2,
        cam_dist: f32,
        allow_rmb_move: bool,
        paused: bool,
        scale: f32,
        left: bool,
    ) -> MinimapInteraction {
        let (rx, ry, rw, rh) = self.rect(scale, left);
        let s = rw as f32 / 182.0;
        let mouse = unsafe { GetMousePosition() };
        let hovered = mouse.x >= rx as f32
            && mouse.x <= (rx + rw) as f32
            && mouse.y >= ry as f32
            && mouse.y <= (ry + rh) as f32;

        let mut pan_world = None;
        let mut move_world = None;

        if !paused {
            unsafe {
                if hovered && IsMouseButtonPressed(MOUSE_BUTTON_LEFT) {
                    self.dragging_cam = true;
                }
                if !IsMouseButtonDown(MOUSE_BUTTON_LEFT) {
                    self.dragging_cam = false;
                }
                if self.dragging_cam {
                    pan_world = Some(self.map_to_world(mouse.x, mouse.y, rx, ry, rw, rh));
                }
                if hovered && allow_rmb_move && IsMouseButtonPressed(MOUSE_BUTTON_RIGHT) {
                    move_world = Some(self.map_to_world(mouse.x, mouse.y, rx, ry, rw, rh));
                }
            }
        } else {
            self.dragging_cam = false;
        }

        // OSRS stone bezel frame
        let pad = (4.0 * s).round() as i32;
        unsafe {
            DrawRectangle(
                rx - pad,
                ry - pad,
                rw + pad * 2,
                rh + pad * 2,
                Color::rgba(34, 30, 26, 240),
            );
            DrawTexturePro(
                self.texture,
                Rectangle {
                    x: 0.0,
                    y: 0.0,
                    width: self.width as f32,
                    height: self.height as f32,
                },
                Rectangle {
                    x: rx as f32,
                    y: ry as f32,
                    width: rw as f32,
                    height: rh as f32,
                },
                Vector2 { x: 0.0, y: 0.0 },
                0.0,
                Color::WHITE,
            );
            DrawRectangleLines(
                rx - pad,
                ry - pad,
                rw + pad * 2,
                rh + pad * 2,
                Color::rgb(154, 126, 78),
            );
            DrawRectangleLines(rx, ry, rw, rh, Color::rgb(78, 66, 48));
        }

        // Health Relics (subtle emerald dots when active)
        for &(rpos, avail) in relics {
            if !avail {
                continue;
            }
            let (mx, my) = self.world_to_map(rpos, rx, ry, rw, rh);
            unsafe {
                DrawCircle(mx as i32, my as i32, 2.6 * s, Color::rgb(82, 238, 132));
            }
        }

        // Structures first
        for u in units {
            if !u.kind.is_structure() {
                continue;
            }
            let (mx, my) = self.world_to_map(u.pos, rx, ry, rw, rh);
            let col = if u.invulnerable {
                Color::rgb(138, 142, 150)
            } else {
                match u.team {
                    Team::Blue => Color::rgb(72, 168, 252),
                    Team::Red => Color::rgb(236, 72, 66),
                    Team::Neutral => Color::rgb(218, 186, 76),
                }
            };
            let sz = match u.kind {
                UnitKind::Nexus => (7.0 * s).round() as i32,
                UnitKind::Inhibitor => (5.5 * s).round() as i32,
                _ => (4.5 * s).round() as i32,
            };
            unsafe {
                DrawRectangle(mx as i32 - sz / 2 - 1, my as i32 - sz / 2 - 1, sz + 2, sz + 2, Color::rgb(14, 12, 10));
                DrawRectangle(mx as i32 - sz / 2, my as i32 - sz / 2, sz, sz, col);
            }
        }

        // Minions
        for u in units {
            if !u.kind.is_minion() {
                continue;
            }
            let (mx, my) = self.world_to_map(u.pos, rx, ry, rw, rh);
            let col = match u.team {
                Team::Blue => Color::rgb(112, 194, 255),
                Team::Red => Color::rgb(245, 108, 98),
                Team::Neutral => Color::rgb(220, 200, 120),
            };
            unsafe {
                DrawCircle(mx as i32, my as i32, 1.8 * s, col);
            }
        }

        // Champions & Dummies
        for u in units {
            if u.kind.is_structure() || u.kind.is_minion() {
                continue;
            }
            let (mx, my) = self.world_to_map(u.pos, rx, ry, rw, rh);
            let r = if u.is_player { 5.2 * s } else { 4.2 * s };
            let fill = if u.is_player {
                Color::rgb(255, 224, 86)
            } else {
                match u.team {
                    Team::Blue => Color::rgb(78, 178, 255),
                    Team::Red => Color::rgb(245, 72, 66),
                    Team::Neutral => Color::rgb(222, 184, 72),
                }
            };
            unsafe {
                DrawCircle(mx as i32, my as i32, r + 1.2 * s, Color::rgb(12, 10, 10));
                DrawCircle(mx as i32, my as i32, r, fill);
            }
        }

        // Active Team Pings pulsing on minimap
        for p in pings {
            let (mx, my) = self.world_to_map(p.pos, rx, ry, rw, rh);
            let pulse = (p.elapsed * 2.5).fract();
            let base = ping_color(p.kind);
            let rad = (4.0 + pulse * 14.0) * s;
            let alpha = ((1.0 - pulse) * 240.0) as u8;
            unsafe {
                DrawCircleLines(
                    mx as i32,
                    my as i32,
                    rad,
                    Color::rgba(base.r, base.g, base.b, alpha),
                );
            }
        }

        // White camera frustum box
        let (cx, cy) = self.world_to_map(cam_target, rx, ry, rw, rh);
        let box_w = ((cam_dist * 0.92 / self.span_z) * rw as f32).clamp(14.0, rw as f32 * 0.7);
        let box_h = ((cam_dist * 0.62 / self.span_x) * rh as f32).clamp(10.0, rh as f32 * 0.7);
        let bx = (cx - box_w * 0.5).clamp(rx as f32, (rx + rw) as f32 - box_w);
        let by = (cy - box_h * 0.5).clamp(ry as f32, (ry + rh) as f32 - box_h);
        unsafe {
            DrawRectangleLines(
                bx as i32,
                by as i32,
                box_w as i32,
                box_h as i32,
                Color::rgba(248, 246, 236, 225),
            );
        }

        MinimapInteraction {
            hovered,
            pan_world,
            move_world,
        }
    }
}

impl Drop for MinimapRenderer {
    fn drop(&mut self) {
        unsafe { UnloadTexture(self.texture) };
    }
}
