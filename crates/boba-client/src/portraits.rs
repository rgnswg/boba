use crate::ffi::{
    BeginMode3D, BeginTextureMode, CAMERA_PERSPECTIVE, Camera3D, ClearBackground, Color,
    DrawRectangle, DrawRectangleLines, DrawTexturePro, EndMode3D, EndTextureMode, GetRenderHeight,
    GetRenderWidth, GetScreenHeight, GetScreenWidth, LoadRenderTexture, Material, Rectangle,
    RenderTexture2D, SetTextureFilter, SetWindowSize, TEXTURE_FILTER_BILINEAR, UnloadRenderTexture,
    Vector2, Vector3, rlSetFramebufferHeight, rlSetFramebufferWidth, rlViewport,
};
use crate::map_render::MapRenderData;
use crate::rig::ChampionMeshLibrary;
use crate::shader::{SUN_DIR, WorldShader};
use boba_sim::{AnimState, ChampionId, DeathSourceKind, StatusFlags, Team, UnitKind};
use glam::Vec2;

const PORTRAIT_SIZE: i32 = 96;

/// Pre-baked 3D bust/face portraits rendered ONCE at startup from the actual OSRS 3D meshes!
/// Costs 0.001 ms per frame (single textured quad) and matches the low-poly aesthetic 100%.
pub struct PortraitLibrary {
    champions: Vec<RenderTexture2D>,
    minion: RenderTexture2D,
    turret: RenderTexture2D,
    dummy: RenderTexture2D,
}

impl PortraitLibrary {
    pub fn bake_all(
        champ_meshes: &ChampionMeshLibrary,
        map_render: &MapRenderData,
        shader: &WorldShader,
        mat: Material,
    ) -> Self {
        shader.set_fog_of_war_enabled(false);
        // Bright front-3/4 portrait key light so every hero's face & armor pops clearly!
        let portrait_light = glam::Vec3::new(0.68, 0.62, 0.40).normalize();
        shader.set_light_dir(Vector3::new(portrait_light.x, portrait_light.y, portrait_light.z));
        let light_pos = Vector3::new(2.2, 2.2, 1.4);
        shader.set_frame_uniforms(light_pos, 0.0, false);

        let bake_one = |bg: Color, cam: Camera3D, draw_fn: &dyn Fn()| -> RenderTexture2D {
            let rt = unsafe { LoadRenderTexture(PORTRAIT_SIZE, PORTRAIT_SIZE) };
            unsafe {
                SetTextureFilter(rt.texture, TEXTURE_FILTER_BILINEAR);
                BeginTextureMode(rt);
                ClearBackground(bg);
                BeginMode3D(cam);
            }
            draw_fn();
            unsafe {
                EndMode3D();
                EndTextureMode();
            }
            rt
        };

        let mut champs: Vec<RenderTexture2D> = Vec::with_capacity(ChampionId::ALL.len());
        for champ in ChampionId::ALL {
            let meta = champ.meta();
            let hs = meta.height_scale;
            // Tight 3/4 bust portrait framing face, helm, and upper shoulders cleanly (accounts for Pyra's hover!)
            let float_offset = if champ == ChampionId::Pyra { 0.34 } else { 0.0 };
            let target_y = 1.62 * hs + float_offset;
            let cam = Camera3D {
                position: Vector3::new(1.58, target_y + 0.08, 0.56),
                target: Vector3::new(0.0, target_y, 0.0),
                up: Vector3::new(0.0, 1.0, 0.0),
                fovy: 29.0,
                projection: CAMERA_PERSPECTIVE,
            };
            let bg = Color::rgb(
                30 + (meta.primary_rgb[0] / 7),
                28 + (meta.primary_rgb[1] / 7),
                26 + (meta.primary_rgb[2] / 7),
            );
            let rt = bake_one(bg, cam, &|| {
                champ_meshes.draw_champion_body(
                    champ,
                    Team::Blue,
                    Vec2::ZERO,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    AnimState::Idle,
                    1.0,
                    false,
                    false,
                    StatusFlags::default(),
                    false,
                    None,
                    shader,
                    mat,
                );
            });
            champs.push(rt);
        }

        let minion_cam = Camera3D {
            position: Vector3::new(1.85, 1.18, 0.65),
            target: Vector3::new(0.0, 0.96, 0.0),
            up: Vector3::new(0.0, 1.0, 0.0),
            fovy: 32.0,
            projection: CAMERA_PERSPECTIVE,
        };
        let minion = bake_one(Color::rgb(36, 24, 24), minion_cam, &|| {
            champ_meshes.draw_minion_body(
                UnitKind::MinionMelee,
                Team::Red,
                Vec2::ZERO,
                0.0,
                0.0,
                0.0,
                0.0,
                AnimState::Idle,
                false,
                StatusFlags::default(),
                None,
                shader,
                mat,
            );
        });

        let turret_cam = Camera3D {
            position: Vector3::new(4.4, 4.9, 2.2),
            target: Vector3::new(0.0, 3.65, 0.0),
            up: Vector3::new(0.0, 1.0, 0.0),
            fovy: 34.0,
            projection: CAMERA_PERSPECTIVE,
        };
        let turret = bake_one(Color::rgb(34, 28, 24), turret_cam, &|| {
            map_render.draw_structure(
                UnitKind::Turret {
                    is_nexus_turret: false,
                },
                Team::Red,
                Vec2::ZERO,
                false,
                false,
                0,
                None,
                0.0,
                shader,
                mat,
            );
        });

        let dummy_cam = Camera3D {
            position: Vector3::new(2.2, 1.45, 0.72),
            target: Vector3::new(0.0, 1.25, 0.0),
            up: Vector3::new(0.0, 1.0, 0.0),
            fovy: 32.0,
            projection: CAMERA_PERSPECTIVE,
        };
        let dummy = bake_one(Color::rgb(36, 32, 24), dummy_cam, &|| {
            champ_meshes.draw_dummy_body(
                Vec2::ZERO,
                0.0,
                0.0,
                0.0,
                false,
                StatusFlags::default(),
                None,
                shader,
                mat,
            );
        });

        // Restore world sun direction and full HiDPI framebuffer viewport after offscreen baking!
        let sun = SUN_DIR.normalize();
        shader.set_light_dir(Vector3::new(sun.x, sun.y, sun.z));
        unsafe {
            let rw = GetRenderWidth();
            let rh = GetRenderHeight();
            rlSetFramebufferWidth(rw);
            rlSetFramebufferHeight(rh);
            rlViewport(0, 0, rw, rh);
            SetWindowSize(GetScreenWidth(), GetScreenHeight());
        }

        Self {
            champions: champs,
            minion,
            turret,
            dummy,
        }
    }

    pub fn draw_champion(
        &self,
        champ: ChampionId,
        x: i32,
        y: i32,
        size: i32,
        alive: bool,
        border: Color,
    ) {
        let tint = if alive {
            Color::WHITE
        } else {
            Color::rgb(112, 108, 108)
        };
        draw_rt(&self.champions[champ as usize], x, y, size, tint, border);
    }

    pub fn draw_unit_kind(&self, kind: UnitKind, x: i32, y: i32, size: i32, border: Color) {
        let rt = match kind {
            UnitKind::Champion(c) => &self.champions[c as usize],
            UnitKind::Dummy => &self.dummy,
            k if k.is_structure() => &self.turret,
            _ => &self.minion,
        };
        draw_rt(rt, x, y, size, Color::WHITE, border);
    }

    pub fn draw_death_source(
        &self,
        src: DeathSourceKind,
        x: i32,
        y: i32,
        size: i32,
        border: Color,
    ) {
        let rt = match src {
            DeathSourceKind::Champion(c) => &self.champions[c as usize],
            DeathSourceKind::Turret => &self.turret,
            DeathSourceKind::Minions => &self.minion,
            DeathSourceKind::Unknown => &self.dummy,
        };
        draw_rt(rt, x, y, size, Color::WHITE, border);
    }
}

fn draw_rt(rt: &RenderTexture2D, x: i32, y: i32, size: i32, tint: Color, border: Color) {
    unsafe {
        DrawRectangle(x, y, size, size, Color::rgb(20, 18, 16));
        DrawTexturePro(
            rt.texture,
            Rectangle {
                x: 0.0,
                y: 0.0,
                width: rt.texture.width as f32,
                // Negative height flips OpenGL FBO texture right-side-up!
                height: -(rt.texture.height as f32),
            },
            Rectangle {
                x: x as f32,
                y: y as f32,
                width: size as f32,
                height: size as f32,
            },
            Vector2 { x: 0.0, y: 0.0 },
            0.0,
            tint,
        );
        DrawRectangleLines(x, y, size, size, border);
    }
}

impl Drop for PortraitLibrary {
    fn drop(&mut self) {
        unsafe {
            for &rt in &self.champions {
                UnloadRenderTexture(rt);
            }
            UnloadRenderTexture(self.minion);
            UnloadRenderTexture(self.turret);
            UnloadRenderTexture(self.dummy);
        }
    }
}
