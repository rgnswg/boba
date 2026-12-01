use crate::ffi::{
    Color, GenImageColor, LoadTextureFromImage, SetTextureFilter, SetTextureWrap,
    TEXTURE_FILTER_BILINEAR, TEXTURE_WRAP_CLAMP, Texture2D, UnloadImage, UnloadTexture,
    UpdateTexture,
};
use boba_protocol::NetUnit;
use boba_sim::{GameMap, Team, UnitKind};
use glam::Vec2;
use std::ffi::c_void;

/// Smooth GPU Fog of War texture (128x128 bilinear RGBA) throttled to 30 Hz with dirty-checking
/// so idle frames upload ZERO bytes to the GPU!
pub struct FogOfWarRenderer {
    width: usize,
    height: usize,
    texture: Texture2D,
    smoothed: Vec<f32>,
    target_buf: Vec<u8>,
    rgba_buf: Vec<u8>,
    upload_accum: f32,
}

impl FogOfWarRenderer {
    pub fn new(width: usize, height: usize) -> Self {
        let len = width * height;
        let texture = unsafe {
            let img = GenImageColor(width as i32, height as i32, Color::WHITE);
            let tex = LoadTextureFromImage(img);
            UnloadImage(img);
            SetTextureFilter(tex, TEXTURE_FILTER_BILINEAR);
            SetTextureWrap(tex, TEXTURE_WRAP_CLAMP);
            tex
        };

        Self {
            width,
            height,
            texture,
            smoothed: vec![1.0; len],
            target_buf: vec![255; len],
            rgba_buf: vec![255; len * 4],
            upload_accum: 1.0, // force immediate upload on first frame
        }
    }

    pub fn texture(&self) -> Texture2D {
        self.texture
    }

    pub fn grid_slice(&self) -> &[u8] {
        &self.target_buf
    }

    /// Updates the smooth Fog of War GPU texture directly from `boba_sim::TeamVision` (Offline/Local).
    pub fn update_from_grid(&mut self, grid: &[u8], dt: f32) {
        self.upload_accum += dt;
        if self.upload_accum < (1.0 / 30.0) {
            return;
        }
        let step_dt = self.upload_accum;
        self.upload_accum = 0.0;
        let len = grid.len().min(self.target_buf.len());
        self.target_buf[..len].copy_from_slice(&grid[..len]);
        self.blend_and_upload(step_dt);
    }

    fn blend_and_upload(&mut self, dt: f32) {
        let blend = (dt * 11.0).clamp(0.08, 1.0);
        let mut dirty = false;
        for i in 0..self.smoothed.len() {
            let target = if self.target_buf[i] > 0 { 1.0 } else { 0.0 };
            let mut s = self.smoothed[i] + (target - self.smoothed[i]) * blend;
            if (target - s).abs() < 0.004 {
                s = target;
            }
            self.smoothed[i] = s;
            let byte = (s * 255.0).clamp(0.0, 255.0) as u8;
            let p = i * 4;
            if self.rgba_buf[p] != byte {
                self.rgba_buf[p] = byte;
                self.rgba_buf[p + 1] = byte;
                self.rgba_buf[p + 2] = byte;
                self.rgba_buf[p + 3] = 255;
                dirty = true;
            }
        }
        if dirty {
            unsafe {
                UpdateTexture(self.texture, self.rgba_buf.as_ptr() as *const c_void);
            }
        }
    }

    /// Reconstructs allied Fog of War client-side from visible allied units/structures in an Online snapshot.
    pub fn update_from_online_units(
        &mut self,
        map: &GameMap,
        units: &[NetUnit],
        my_team: Team,
        dt: f32,
    ) {
        self.upload_accum += dt;
        if self.upload_accum < (1.0 / 30.0) {
            return;
        }
        let step_dt = self.upload_accum;
        self.upload_accum = 0.0;
        self.target_buf.fill(0);
        let mut occupied_bushes = 0u64;

        for u in units {
            if !u.alive() || u.team != my_team {
                continue;
            }
            if u.in_bush != 0 {
                occupied_bushes |= 1u64 << u.in_bush.min(63);
            }
        }

        for u in units {
            if !u.alive() || u.team != my_team {
                continue;
            }
            let r = match u.kind {
                UnitKind::Champion(_) => 14.5_f32,
                UnitKind::Turret { .. } | UnitKind::Nexus | UnitKind::Inhibitor => 13.5,
                k if k.is_minion() => 10.0,
                _ => continue,
            };
            let (ogx, ogy) = map.world_to_grid(u.pos());
            let rc = (r / map.cell_size).ceil() as i32;
            let r_sq = r * r;
            let min_x = (ogx - rc).max(0);
            let max_x = (ogx + rc).min(self.width as i32 - 1);
            let min_y = (ogy - rc).max(0);
            let max_y = (ogy + rc).min(self.height as i32 - 1);

            for gy in min_y..=max_y {
                for gx in min_x..=max_x {
                    let idx = gy as usize * self.width + gx as usize;
                    if self.target_buf[idx] == 255 {
                        continue;
                    }
                    let bid = map.bush_ids[idx];
                    if bid != 0 && (occupied_bushes & (1u64 << bid.min(63))) == 0 {
                        continue;
                    }
                    let wp = Vec2::new(
                        map.origin.x + (gx as f32 + 0.5) * map.cell_size,
                        map.origin.y + (gy as f32 + 0.5) * map.cell_size,
                    );
                    if wp.distance_squared(u.pos()) <= r_sq {
                        self.target_buf[idx] = 255;
                    }
                }
            }
        }

        if occupied_bushes != 0 {
            for (idx, &bid) in map.bush_ids.iter().enumerate() {
                if bid != 0 && (occupied_bushes & (1u64 << bid.min(63))) != 0 {
                    self.target_buf[idx] = 255;
                }
            }
        }

        self.blend_and_upload(step_dt);
    }
}

impl Drop for FogOfWarRenderer {
    fn drop(&mut self) {
        unsafe { UnloadTexture(self.texture) };
    }
}
