use crate::ffi::{
    Camera3D, Color, DrawMesh, GetWorldToScreen, Material, Matrix, Mesh, RL_TRIANGLES, UiFonts,
    UnloadMesh, Vector3, rlBegin, rlColor4ub, rlDisableBackfaceCulling, rlDisableDepthMask,
    rlDrawRenderBatchActive, rlEnableBackfaceCulling, rlEnableDepthMask, rlEnd, rlVertex3f,
};
use crate::i18n::Locale;
use crate::mesh_builder::{LoftRing, MeshBuilder};
use crate::shader::{PASS_FLAME, PASS_NORMAL, WorldShader};
use boba_protocol::PingKind;
use boba_sim::{
    DamageType, IndicatorShape, ProjectileVisual, SimEvent, StatusPopupKind, ZoneVisual,
};
use glam::{Mat4, Vec2, Vec3};

/// Pre-built OSRS low-poly 3D meshes for all combat projectiles (zero per-frame allocs).
pub struct ProjectileMeshes {
    arrow: Mesh,
    frost_arrow: Mesh,
    crystal_arrow: Mesh,
    mongo_wave: Mesh,
    kitena_net: Mesh,
    rust_hook: Mesh,
    orb: Mesh,
    bullet: Mesh,
}

impl ProjectileMeshes {
    pub fn build_all() -> Self {
        Self {
            arrow: build_arrow_mesh(Color::rgb(168, 126, 72), Color::rgb(210, 214, 218), 1.0),
            frost_arrow: build_arrow_mesh(Color::rgb(98, 186, 232), Color::rgb(208, 242, 255), 1.08),
            crystal_arrow: build_crystal_arrow_mesh(),
            mongo_wave: build_mongo_wave_mesh(),
            kitena_net: build_net_mesh(),
            rust_hook: build_rust_hook_mesh(),
            orb: build_orb_mesh(),
            bullet: build_bullet_mesh(),
        }
    }

    pub fn draw(
        &self,
        visual: ProjectileVisual,
        pos: Vec2,
        ground_y: f32,
        facing: f32,
        time: f32,
        shader: &WorldShader,
        mat: Material,
    ) {
        let (mesh, tint, emissive, yaw_spin, roll_spin, scale) = match visual {
            ProjectileVisual::Arrow => (self.arrow, [1.0, 1.0, 1.0, 1.0], false, 0.0, 0.0, Vec3::splat(1.0)),
            ProjectileVisual::FrostArrow => (self.frost_arrow, [1.0, 1.0, 1.0, 1.0], true, 0.0, 0.0, Vec3::splat(1.0)),
            ProjectileVisual::CrystalArrow => (self.crystal_arrow, [0.95, 1.0, 1.1, 1.0], true, 0.0, 0.0, Vec3::splat(1.0)),
            ProjectileVisual::MongoWave => (self.mongo_wave, [1.0, 0.92, 0.62, 1.0], true, time * 14.0, 0.0, Vec3::splat(1.0)),
            ProjectileVisual::KitenaNet => (self.kitena_net, [0.85, 0.95, 1.0, 1.0], false, 0.0, 0.0, Vec3::splat(1.0)),
            ProjectileVisual::FireBolt => (self.orb, [1.0, 0.56, 0.20, 1.0], true, 0.0, time * 7.0, Vec3::new(1.15, 0.92, 0.92)),
            ProjectileVisual::StormOrb => (self.orb, [0.52, 0.84, 1.0, 1.0], true, 0.0, time * 9.0, Vec3::new(1.15, 0.92, 0.92)),
            ProjectileVisual::SunBolt => (self.orb, [1.0, 0.92, 0.48, 1.0], true, 0.0, time * 6.0, Vec3::new(1.10, 0.90, 0.90)),
            ProjectileVisual::Bullet => (self.bullet, [1.0, 0.88, 0.42, 1.0], true, 0.0, 0.0, Vec3::splat(1.0)),
            ProjectileVisual::TurretShot => {
                let pulse = 1.0 + (time * 15.0 + pos.x).sin() * 0.07;
                (self.orb, [1.0, 0.48, 0.20, 1.0], true, 0.0, time * 8.5, Vec3::new(1.65 * pulse, 1.22, 1.22))
            }
            ProjectileVisual::MinionBolt => (self.orb, [0.86, 0.93, 1.0, 1.0], true, 0.0, time * 6.0, Vec3::new(0.74, 0.54, 0.54)),
            ProjectileVisual::RustHook => (self.rust_hook, [1.0, 1.0, 1.0, 1.0], false, 0.0, 0.0, Vec3::splat(1.0)),
            ProjectileVisual::PowderShell => (self.bullet, [1.0, 0.58, 0.18, 1.0], true, 0.0, 0.0, Vec3::new(1.75, 1.45, 1.45)),
            ProjectileVisual::HeavyShell => (self.bullet, [1.0, 0.42, 0.14, 1.0], true, 0.0, 0.0, Vec3::new(2.55, 2.25, 2.25)),
            ProjectileVisual::Pyroclasm => {
                let pulse = 1.0 + (time * 16.0).sin() * 0.10;
                (self.orb, [1.0, 0.36, 0.12, 1.0], true, 0.0, time * 11.0, Vec3::new(1.85 * pulse, 1.55, 1.55))
            }
            ProjectileVisual::RickUlt => {
                let pulse = 1.0 + (time * 18.0).sin() * 0.12;
                (self.orb, [0.46, 0.72, 1.0, 1.0], true, 0.0, time * 14.0, Vec3::new(2.25 * pulse, 1.95, 1.95))
            }
            ProjectileVisual::WhiteBolt => {
                (self.orb, [0.95, 0.97, 1.0, 1.0], true, 0.0, 0.0, Vec3::new(0.82, 0.62, 0.62))
            }
            ProjectileVisual::JesterDagger => {
                (self.arrow, [0.95, 0.26, 0.44, 1.0], true, 0.0, time * 18.0, Vec3::new(0.95, 1.25, 1.25))
            }
            ProjectileVisual::ExecutionerAxe => {
                (self.rust_hook, [0.86, 0.30, 0.28, 1.0], false, time * 20.0, 0.0, Vec3::new(1.35, 1.35, 1.35))
            }
        };

        shader.set_pass_mode(if emissive { PASS_FLAME } else { PASS_NORMAL });
        shader.set_tint(tint);

        let y = if visual == ProjectileVisual::TurretShot {
            ground_y + 2.4
        } else {
            ground_y + 1.15
        };
        let m = Mat4::from_translation(Vec3::new(pos.x, y, pos.y))
            * Mat4::from_rotation_y(-facing + yaw_spin)
            * Mat4::from_rotation_x(roll_spin)
            * Mat4::from_scale(scale);
        unsafe {
            DrawMesh(mesh, mat, Matrix::from_glam(m));
        }
        shader.set_pass_mode(PASS_NORMAL);
        shader.set_tint([1.0, 1.0, 1.0, 1.0]);
    }

    /// Draws a small tumbling dark-iron smoke grenade/canister along a parabolic lob arc (Berso W!).
    pub fn draw_canister(
        &self,
        pos_3d: Vec3,
        spin: f32,
        shader: &WorldShader,
        mat: Material,
    ) {
        shader.set_pass_mode(PASS_NORMAL);
        shader.set_tint([0.36, 0.32, 0.28, 1.0]);
        let m = Mat4::from_translation(pos_3d)
            * Mat4::from_rotation_y(spin)
            * Mat4::from_rotation_x(spin * 1.4)
            * Mat4::from_scale(Vec3::new(0.55, 0.72, 0.72));
        unsafe {
            DrawMesh(self.orb, mat, Matrix::from_glam(m));
        }
        shader.set_tint([1.0, 1.0, 1.0, 1.0]);
    }

    /// Draws Jester's bobbing 3D wind-up chasing harlequin toy (W)!
    pub fn draw_jester_toy(
        &self,
        pos: Vec2,
        ground_y: f32,
        time: f32,
        shader: &WorldShader,
        mat: Material,
    ) {
        let hop = (time * 13.0).sin().abs() * 0.34;
        let tilt = (time * 13.0).cos() * 0.24;
        shader.set_pass_mode(PASS_NORMAL);
        // Bright crimson/purple toy body
        shader.set_tint([0.85, 0.22, 0.46, 1.0]);
        let body_m = Mat4::from_translation(Vec3::new(pos.x, ground_y + 0.36 + hop, pos.y))
            * Mat4::from_rotation_y(time * 5.0)
            * Mat4::from_rotation_z(tilt)
            * Mat4::from_scale(Vec3::new(1.15, 1.25, 1.15));
        unsafe {
            DrawMesh(self.orb, mat, Matrix::from_glam(body_m));
        }
        // Golden wind-up key spinning on top!
        shader.set_tint([1.0, 0.86, 0.32, 1.0]);
        let key_m = Mat4::from_translation(Vec3::new(pos.x, ground_y + 0.72 + hop, pos.y))
            * Mat4::from_rotation_y(time * 16.0)
            * Mat4::from_scale(Vec3::new(0.45, 0.55, 0.22));
        unsafe {
            DrawMesh(self.bullet, mat, Matrix::from_glam(key_m));
        }
        shader.set_tint([1.0, 1.0, 1.0, 1.0]);
    }
}

impl Drop for ProjectileMeshes {
    fn drop(&mut self) {
        unsafe {
            UnloadMesh(self.arrow);
            UnloadMesh(self.frost_arrow);
            UnloadMesh(self.crystal_arrow);
            UnloadMesh(self.mongo_wave);
            UnloadMesh(self.kitena_net);
            UnloadMesh(self.rust_hook);
            UnloadMesh(self.orb);
            UnloadMesh(self.bullet);
        }
    }
}

fn build_arrow_mesh(shaft: Color, tip: Color, scale: f32) -> Mesh {
    let mut b = MeshBuilder::with_capacity(32);
    // Oriented along +X
    b.push_oriented_box_solid(
        Mat4::IDENTITY,
        Vec3::new(0.42 * scale, 0.03 * scale, 0.03 * scale),
        Vec3::new(0.42 * scale, 0.03 * scale, 0.03 * scale),
        shaft,
    );
    let head = [
        Vec2::new(0.32 * scale, -0.10 * scale),
        Vec2::new(0.66 * scale, 0.0),
        Vec2::new(0.32 * scale, 0.10 * scale),
    ];
    let hm = Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2);
    b.push_beveled_plate(hm, &head, Vec2::new(0.42 * scale, 0.0), 0.04 * scale, 0.008, tip, tip);
    b.compute_osrs_normals(50.0);
    b.upload()
}

fn build_crystal_arrow_mesh() -> Mesh {
    let mut b = MeshBuilder::with_capacity(64);
    let core = Color::rgb(138, 224, 255);
    let tip = Color::rgb(224, 248, 255);
    let fin = Color::rgb(78, 168, 228);

    // Massive crystalline arrow shaft + faceted diamond arrowhead + frost wings
    let m = Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2);
    b.push_loft_solid_transformed(
        m,
        &[
            LoftRing { center: Vec3::new(0.0, -1.25, 0.0), rx: 0.06, rz: 0.06, color: fin },
            LoftRing { center: Vec3::new(0.0, -0.85, 0.0), rx: 0.16, rz: 0.16, color: core },
            LoftRing { center: Vec3::new(0.0, 0.55, 0.0), rx: 0.22, rz: 0.22, color: core },
            LoftRing { center: Vec3::new(0.0, 0.72, 0.0), rx: 0.44, rz: 0.36, color: tip },
            LoftRing { center: Vec3::new(0.0, 1.65, 0.0), rx: 0.02, rz: 0.02, color: tip },
        ],
        6,
        0.0,
        true,
        false,
    );
    // Side frost fins
    for sign in [-1.0_f32, 1.0] {
        let fm = Mat4::from_translation(Vec3::new(-0.65, 0.0, sign * 0.36))
            * Mat4::from_rotation_y(sign * -0.35);
        b.push_oriented_box_solid(fm, Vec3::new(0.45, 0.06, 0.24), Vec3::new(0.32, 0.04, 0.18), fin);
    }
    b.compute_osrs_normals(45.0);
    b.upload()
}

fn build_mongo_wave_mesh() -> Mesh {
    let mut b = MeshBuilder::with_capacity(32);
    let gold = Color::rgb(255, 214, 92);
    let outer = Color::rgb(245, 148, 42);
    let pts = [
        Vec2::new(0.48, 0.0),
        Vec2::new(0.12, 0.52),
        Vec2::new(-0.24, 0.38),
        Vec2::new(0.05, 0.0),
        Vec2::new(-0.24, -0.38),
        Vec2::new(0.12, -0.52),
    ];
    let hm = Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2);
    b.push_beveled_plate(hm, &pts, Vec2::new(0.18, 0.0), 0.12, 0.03, gold, outer);
    b.upload()
}

fn build_rust_hook_mesh() -> Mesh {
    let mut b = MeshBuilder::with_capacity(64);
    let steel = Color::rgb(194, 204, 216);
    let dark = Color::rgb(52, 74, 114);
    let tip_red = Color::rgb(212, 62, 56);

    // Chrome winch hub oriented along +X
    let hub_m = Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2);
    b.push_loft_solid_transformed(
        hub_m,
        &[
            LoftRing { center: Vec3::new(0.0, -0.22, 0.0), rx: 0.13, rz: 0.13, color: dark },
            LoftRing { center: Vec3::new(0.0, 0.06, 0.0), rx: 0.17, rz: 0.17, color: steel },
            LoftRing { center: Vec3::new(0.0, 0.14, 0.0), rx: 0.11, rz: 0.11, color: dark },
        ],
        6,
        0.0,
        true,
        true,
    );
    // Twin open mechanical grappling prongs pointing forward (+X)
    for sign in [-1.0_f32, 1.0] {
        let arm = Mat4::from_translation(Vec3::new(0.28, 0.0, sign * 0.18))
            * Mat4::from_rotation_y(sign * -0.34);
        b.push_oriented_box_solid(
            arm,
            Vec3::new(0.24, 0.065, 0.055),
            Vec3::new(0.20, 0.052, 0.044),
            steel,
        );
        let tip = arm
            * Mat4::from_translation(Vec3::new(0.22, 0.0, sign * -0.10))
            * Mat4::from_rotation_y(sign * 0.78);
        b.push_oriented_box_solid(
            tip,
            Vec3::new(0.18, 0.055, 0.045),
            Vec3::new(0.04, 0.025, 0.025),
            tip_red,
        );
    }
    b.compute_osrs_normals(55.0);
    b.upload()
}

/// Draws a taut segmented steel chain/cable between Catch-o's right arm and his flying/retracting hook!
pub fn draw_hook_chain(from: Vec3, to: Vec3) {
    let delta = to - from;
    let dist = delta.length();
    if dist < 0.15 {
        return;
    }
    let dir = delta / dist;
    let side = Vec3::new(-dir.z, 0.0, dir.x).normalize_or_zero();
    let half_w = 0.075;
    let link_len = 0.42;
    let segs = ((dist / link_len).ceil() as usize).clamp(1, 48);

    unsafe {
        rlDisableBackfaceCulling();
        rlBegin(RL_TRIANGLES);
        for i in 0..segs {
            let t0 = i as f32 / segs as f32;
            let t1 = (i + 1) as f32 / segs as f32;
            let p0 = from.lerp(to, t0);
            let p1 = from.lerp(to, t1);
            let w = if i % 2 == 0 { half_w } else { half_w * 0.62 };
            let (r, g, b) = if i % 2 == 0 { (192, 204, 218) } else { (52, 66, 92) };
            rlColor4ub(r, g, b, 245);
            let a = p0 - side * w;
            let b_pt = p0 + side * w;
            let c = p1 + side * w;
            let d = p1 - side * w;
            // Upward-facing CCW quad
            rlVertex3f(a.x, a.y, a.z);
            rlVertex3f(c.x, c.y, c.z);
            rlVertex3f(b_pt.x, b_pt.y, b_pt.z);

            rlVertex3f(a.x, a.y, a.z);
            rlVertex3f(d.x, d.y, d.z);
            rlVertex3f(c.x, c.y, c.z);
        }
        rlEnd();
        rlDrawRenderBatchActive();
        rlEnableBackfaceCulling();
    }
}

fn build_net_mesh() -> Mesh {
    let mut b = MeshBuilder::with_capacity(40);
    let rope = Color::rgb(176, 224, 245);
    for z in [-0.36_f32, 0.0, 0.36] {
        b.push_oriented_box_solid(
            Mat4::from_translation(Vec3::new(0.0, 0.0, z)),
            Vec3::new(0.45, 0.04, 0.04),
            Vec3::new(0.45, 0.04, 0.04),
            rope,
        );
    }
    for x in [-0.32_f32, 0.0, 0.32] {
        b.push_oriented_box_solid(
            Mat4::from_translation(Vec3::new(x, 0.0, 0.0)),
            Vec3::new(0.04, 0.04, 0.48),
            Vec3::new(0.04, 0.04, 0.48),
            rope,
        );
    }
    b.upload()
}

/// Organic, elongated teardrop/comet magic bolt oriented along +X (flight direction).
/// Bright core at the nose tapering smoothly into a warm magical tail.
fn build_orb_mesh() -> Mesh {
    let mut b = MeshBuilder::with_capacity(48);
    let m = Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2);
    b.push_loft_solid_transformed(
        m,
        &[
            LoftRing { center: Vec3::new(0.0, -0.58, 0.0), rx: 0.015, rz: 0.015, color: Color::rgb(172, 158, 148) },
            LoftRing { center: Vec3::new(0.0, -0.32, 0.0), rx: 0.095, rz: 0.095, color: Color::rgb(212, 198, 186) },
            LoftRing { center: Vec3::new(0.0, -0.08, 0.0), rx: 0.195, rz: 0.195, color: Color::rgb(242, 236, 224) },
            LoftRing { center: Vec3::new(0.0, 0.14, 0.0), rx: 0.235, rz: 0.235, color: Color::WHITE },
            LoftRing { center: Vec3::new(0.0, 0.34, 0.0), rx: 0.165, rz: 0.165, color: Color::WHITE },
            LoftRing { center: Vec3::new(0.0, 0.44, 0.0), rx: 0.035, rz: 0.035, color: Color::WHITE },
        ],
        7,
        0.0,
        false,
        true,
    );
    b.compute_osrs_normals(65.0);
    b.upload()
}

fn build_bullet_mesh() -> Mesh {
    // Crisp glowing brass revolver tracer streak oriented along +X (highly readable from isometric camera!)
    let mut b = MeshBuilder::with_capacity(32);
    let m = Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2);
    b.push_loft_solid_transformed(
        m,
        &[
            LoftRing { center: Vec3::new(0.0, -0.58, 0.0), rx: 0.015, rz: 0.015, color: Color::rgb(176, 152, 128) },
            LoftRing { center: Vec3::new(0.0, -0.10, 0.0), rx: 0.075, rz: 0.075, color: Color::rgb(245, 196, 98) },
            LoftRing { center: Vec3::new(0.0, 0.26, 0.0), rx: 0.105, rz: 0.105, color: Color::WHITE },
            LoftRing { center: Vec3::new(0.0, 0.44, 0.0), rx: 0.025, rz: 0.025, color: Color::WHITE },
        ],
        6,
        0.0,
        false,
        true,
    );
    b.compute_osrs_normals(60.0);
    b.upload()
}

// =============================================================================
// TRANSIENT COMBAT VFX (Expanding Impact Rings + Floating Combat Text)
// =============================================================================

struct BurstFx {
    pos: Vec2,
    max_radius: f32,
    elapsed: f32,
    duration: f32,
    visual: ZoneVisual,
}

struct FloatingText {
    world_pos: Vec2,
    height: f32,
    text: String,
    color: Color,
    size: f32,
    elapsed: f32,
    duration: f32,
    drift_x: f32,
}

#[derive(Debug, Clone)]
pub struct ActivePing {
    pub pos: Vec2,
    pub kind: PingKind,
    pub sender: String,
    pub elapsed: f32,
    pub duration: f32,
}

pub fn ping_color(kind: PingKind) -> Color {
    match kind {
        PingKind::OnMyWay => Color::rgb(82, 224, 148),
        PingKind::Danger => Color::rgb(245, 76, 68),
        PingKind::Assist => Color::rgb(96, 188, 255),
        PingKind::Missing => Color::rgb(255, 214, 72),
    }
}

pub fn ping_glyph(kind: PingKind) -> &'static str {
    match kind {
        PingKind::OnMyWay => ">>",
        PingKind::Danger => "!",
        PingKind::Assist => "+",
        PingKind::Missing => "?",
    }
}

struct HookTrack {
    proj_net_id: u32,
    owner_net_id: u32,
    last_pos: Vec2,
    facing: f32,
    retract_elapsed: f32,
    seen_this_frame: bool,
}

struct CanisterTrack {
    target_pos: Vec2,
    start_pos: Vec2,
    seen_this_frame: bool,
}

struct ConfettiParticle {
    pos: Vec3,
    vel: Vec3,
    color: Color,
    spin: f32,
    spin_speed: f32,
    size: f32,
    elapsed: f32,
    duration: f32,
}

pub struct CombatVfx {
    bursts: Vec<BurstFx>,
    texts: Vec<FloatingText>,
    hooks: Vec<HookTrack>,
    canisters: Vec<CanisterTrack>,
    confetti: Vec<ConfettiParticle>,
    party_horn_timer: f32,
    party_horn_color: Color,
    pub active_pings: Vec<ActivePing>,
    rng: u32,
}

impl CombatVfx {
    pub fn new() -> Self {
        Self {
            bursts: Vec::with_capacity(24),
            texts: Vec::with_capacity(64),
            hooks: Vec::with_capacity(4),
            canisters: Vec::with_capacity(4),
            confetti: Vec::with_capacity(128),
            party_horn_timer: 0.0,
            party_horn_color: Color::rgb(255, 64, 152),
            active_pings: Vec::with_capacity(12),
            rng: 1337,
        }
    }

    fn rand01(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.rng >> 8) as f32) / ((1u32 << 24) as f32)
    }

    /// Spawns a gloriously ridiculous fountain of 55 multicolored 3D confetti squares (Rick R execute!).
    fn spawn_confetti_fountain(&mut self, pos: Vec2) {
        let palette = [
            Color::rgb(255, 64, 148),  // Hot pink
            Color::rgb(255, 224, 52),  // Sunny yellow
            Color::rgb(64, 228, 255),  // Bright cyan
            Color::rgb(96, 242, 92),   // Lime green
            Color::rgb(255, 132, 42),  // Tangerine
            Color::rgb(178, 92, 255),  // Vivid violet
            Color::rgb(255, 72, 68),   // Party red
            Color::rgb(248, 248, 255), // Crisp white
        ];
        for i in 0..55 {
            if self.confetti.len() >= 192 {
                break;
            }
            let ang = self.rand01() * std::f32::consts::TAU;
            let spd = 1.6 + self.rand01() * 5.2;
            let up = 5.2 + self.rand01() * 5.6;
            let spin = self.rand01() * std::f32::consts::TAU;
            let spin_speed = (self.rand01() - 0.5) * 18.0;
            let size = 0.11 + self.rand01() * 0.09;
            let duration = 1.7 + self.rand01() * 0.9;
            self.confetti.push(ConfettiParticle {
                pos: Vec3::new(pos.x, 1.35, pos.y),
                vel: Vec3::new(ang.cos() * spd, up, ang.sin() * spd),
                color: palette[i % palette.len()],
                spin,
                spin_speed,
                size,
                elapsed: 0.0,
                duration,
            });
        }
        // Trigger Rick's celebratory party horn ("espantasuegras"): single random color, blows 1-3 times!
        let blows = 1 + ((self.rand01() * 3.0) as u32).min(2);
        let col_idx = ((self.rand01() * 7.0) as usize).min(6);
        self.party_horn_color = palette[col_idx];
        self.party_horn_timer = (blows as f32) * 0.62;
    }

    /// Draws a 3D curling/unrolling single-color party horn ("espantasuegras") in Rick's mouth!
    pub fn draw_rick_party_horns(&self, rick_mouths: &[(Vec3, f32)]) {
        if self.party_horn_timer <= 0.0 || rick_mouths.is_empty() {
            return;
        }
        let phase = (self.party_horn_timer / 0.62).fract();
        let extend = (phase * std::f32::consts::PI).sin().clamp(0.0, 1.0);
        let straight_len = 0.08 + extend * 0.54;
        let half_w = 0.042;
        let col = self.party_horn_color;
        let dark = Color::rgb(
            (col.r as f32 * 0.68) as u8,
            (col.g as f32 * 0.68) as u8,
            (col.b as f32 * 0.68) as u8,
        );

        unsafe {
            rlDisableBackfaceCulling();
            rlBegin(RL_TRIANGLES);
            for &(mouth, facing) in rick_mouths {
                let fwd = Vec3::new(facing.cos(), -0.04 + extend * 0.14, facing.sin()).normalize();
                let side = Vec3::new(-facing.sin(), 0.0, facing.cos());
                let up = side.cross(fwd).normalize();

                // Build a continuous 3D ribbon that stays straight along `straight_len`,
                // then curls tightly upward into a rolled paper spiral at the tip!
                let curl_amount = 1.0 - extend; // 1.0 = tightly rolled, 0.0 = fully unrolled straight!
                let total_segs = 10usize;
                let mut prev_pt = mouth;
                let mut prev_dir = fwd;
                let mut prev_up = up;

                for seg in 0..total_segs {
                    let u = (seg + 1) as f32 / total_segs as f32;
                    let (next_pt, next_dir, next_up) = if seg < 4 {
                        // Straight unrolled section from mouthpiece
                        let step = straight_len / 4.0;
                        (prev_pt + fwd * step, fwd, up)
                    } else {
                        // Curling spiral tip (rolls up tightly when curl_amount is high!)
                        let curl_t = (seg - 3) as f32 / 6.0;
                        let bend_angle = curl_t * curl_amount * std::f32::consts::TAU * 0.85;
                        let step = (0.075 - curl_amount * 0.025).max(0.032);
                        let dir = (fwd * bend_angle.cos() + up * bend_angle.sin()).normalize();
                        let seg_up = (-fwd * bend_angle.sin() + up * bend_angle.cos()).normalize();
                        (prev_pt + dir * step, dir, seg_up)
                    };

                    let w0 = half_w * (1.0 - u * 0.18);
                    let thick = 0.026;
                    // Top face of 3D paper tube
                    rlColor4ub(col.r, col.g, col.b, 255);
                    let a = prev_pt - side * w0 + prev_up * thick;
                    let b = prev_pt + side * w0 + prev_up * thick;
                    let c = next_pt + side * w0 + next_up * thick;
                    let d = next_pt - side * w0 + next_up * thick;
                    rlVertex3f(a.x, a.y, a.z);
                    rlVertex3f(c.x, c.y, c.z);
                    rlVertex3f(b.x, b.y, b.z);
                    rlVertex3f(a.x, a.y, a.z);
                    rlVertex3f(d.x, d.y, d.z);
                    rlVertex3f(c.x, c.y, c.z);

                    // Left & right side walls of the 3D tube (darker shade for clear 3D depth!)
                    rlColor4ub(dark.r, dark.g, dark.b, 255);
                    let a_bot = prev_pt - side * w0;
                    let b_bot = prev_pt + side * w0;
                    let c_bot = next_pt + side * w0;
                    let d_bot = next_pt - side * w0;
                    // Left wall
                    rlVertex3f(a_bot.x, a_bot.y, a_bot.z);
                    rlVertex3f(d.x, d.y, d.z);
                    rlVertex3f(a.x, a.y, a.z);
                    rlVertex3f(a_bot.x, a_bot.y, a_bot.z);
                    rlVertex3f(d_bot.x, d_bot.y, d_bot.z);
                    rlVertex3f(d.x, d.y, d.z);
                    // Right wall
                    rlVertex3f(b_bot.x, b_bot.y, b_bot.z);
                    rlVertex3f(b.x, b.y, b.z);
                    rlVertex3f(c.x, c.y, c.z);
                    rlVertex3f(b_bot.x, b_bot.y, b_bot.z);
                    rlVertex3f(c.x, c.y, c.z);
                    rlVertex3f(c_bot.x, c_bot.y, c_bot.z);

                    prev_pt = next_pt;
                    let _ = prev_dir;
                    prev_dir = next_dir;
                    prev_up = next_up;
                }
            }
            rlEnd();
            rlDrawRenderBatchActive();
            rlEnableBackfaceCulling();
        }
    }

    /// Draws all active 3D spinning confetti squares inside `BeginMode3D`.
    pub fn draw_confetti_3d(&self) {
        if self.confetti.is_empty() {
            return;
        }
        unsafe {
            rlDisableBackfaceCulling();
            rlBegin(RL_TRIANGLES);
            for p in &self.confetti {
                let fade = (1.0 - (p.elapsed / p.duration).powi(3)).clamp(0.0, 1.0);
                let alpha = (fade * 255.0) as u8;
                rlColor4ub(p.color.r, p.color.g, p.color.b, alpha);
                let c = p.spin.cos();
                let s = p.spin.sin();
                let u = Vec3::new(c, s * 0.65, -s * 0.75) * p.size;
                let v = Vec3::new(-s * 0.55, c, c * 0.65) * (p.size * 0.68);
                let a = p.pos - u - v;
                let b = p.pos + u - v;
                let cc = p.pos + u + v;
                let d = p.pos - u + v;
                rlVertex3f(a.x, a.y, a.z);
                rlVertex3f(cc.x, cc.y, cc.z);
                rlVertex3f(b.x, b.y, b.z);
                rlVertex3f(a.x, a.y, a.z);
                rlVertex3f(d.x, d.y, d.z);
                rlVertex3f(cc.x, cc.y, cc.z);
            }
            rlEnd();
            rlDrawRenderBatchActive();
            rlEnableBackfaceCulling();
        }
    }

    /// Draws a parabolic lobbed smoke canister from Berso's hand to the center of each active W Dust Cloud!
    #[allow(clippy::too_many_arguments)]
    pub fn sync_and_draw_canisters(
        &mut self,
        active_smoke_zones: &[(Vec2, f32)],
        berso_hands: &[Vec2],
        proj_meshes: &ProjectileMeshes,
        height_at: impl Fn(Vec2) -> f32,
        now: f32,
        shader: &WorldShader,
        mat: Material,
    ) {
        for c in &mut self.canisters {
            c.seen_this_frame = false;
        }
        for &(target_pos, progress) in active_smoke_zones {
            let start_pos = if let Some(c) = self
                .canisters
                .iter_mut()
                .find(|c| c.target_pos.distance_squared(target_pos) < 0.04)
            {
                c.seen_this_frame = true;
                c.start_pos
            } else {
                let s = berso_hands
                    .iter()
                    .copied()
                    .min_by(|a, b| a.distance_squared(target_pos).total_cmp(&b.distance_squared(target_pos)))
                    .unwrap_or(target_pos);
                self.canisters.push(CanisterTrack {
                    target_pos,
                    start_pos: s,
                    seen_this_frame: true,
                });
                s
            };
            let t = progress.clamp(0.0, 1.0);
            let horiz = start_pos.lerp(target_pos, t);
            let gy = height_at(horiz);
            let arc_y = gy + 1.15 * (1.0 - t) + 2.35 * (t * std::f32::consts::PI).sin();
            proj_meshes.draw_canister(
                Vec3::new(horiz.x, arc_y, horiz.y),
                now * 16.0 + t * 9.0,
                shader,
                mat,
            );
        }
        self.canisters.retain(|c| c.seen_this_frame);
    }

    /// Draws taut steel chains for active Catch-o Q hooks AND animates the claw reeling back into his arm!
    #[allow(clippy::too_many_arguments)]
    pub fn sync_and_draw_hooks(
        &mut self,
        dt: f32,
        active_hooks: &[(u32, Vec2, f32)],
        catcho_arms: &[(u32, Vec2, f32)],
        proj_meshes: &ProjectileMeshes,
        height_at: impl Fn(Vec2) -> f32,
        now: f32,
        shader: &WorldShader,
        mat: Material,
    ) {
        for h in &mut self.hooks {
            h.seen_this_frame = false;
        }
        for &(pid, pos, facing) in active_hooks {
            if let Some(h) = self.hooks.iter_mut().find(|h| h.proj_net_id == pid) {
                h.last_pos = pos;
                h.facing = facing;
                h.retract_elapsed = 0.0;
                h.seen_this_frame = true;
            } else if let Some(&(owner_id, _, _)) = catcho_arms
                .iter()
                .min_by(|a, b| a.1.distance_squared(pos).total_cmp(&b.1.distance_squared(pos)))
            {
                self.hooks.push(HookTrack {
                    proj_net_id: pid,
                    owner_net_id: owner_id,
                    last_pos: pos,
                    facing,
                    retract_elapsed: 0.0,
                    seen_this_frame: true,
                });
            }
        }

        let retract_dur = 0.18;
        for h in &mut self.hooks {
            let Some(&(_, arm_2d, arm_y)) = catcho_arms.iter().find(|c| c.0 == h.owner_net_id) else {
                h.retract_elapsed = retract_dur;
                continue;
            };
            let arm_3d = Vec3::new(arm_2d.x, arm_y, arm_2d.y);
            if h.seen_this_frame {
                let gy = height_at(h.last_pos);
                let tip_3d = Vec3::new(h.last_pos.x, gy + 1.15, h.last_pos.y);
                draw_hook_chain(arm_3d, tip_3d);
            } else {
                h.retract_elapsed += dt;
                let t = (h.retract_elapsed / retract_dur).clamp(0.0, 1.0);
                let tip_2d = h.last_pos.lerp(arm_2d, t);
                let gy = height_at(tip_2d);
                let tip_3d = Vec3::new(tip_2d.x, gy + 1.12, tip_2d.y);
                draw_hook_chain(arm_3d, tip_3d);
                proj_meshes.draw(
                    ProjectileVisual::RustHook,
                    tip_2d,
                    gy,
                    h.facing,
                    now,
                    shader,
                    mat,
                );
            }
        }
        self.hooks.retain(|h| h.seen_this_frame || h.retract_elapsed < retract_dur);
    }

    pub fn push_smoke_puff(&mut self, pos: Vec2, max_radius: f32, duration: f32, visual: ZoneVisual) {
        if self.bursts.len() < 96 {
            self.bursts.push(BurstFx {
                pos,
                max_radius,
                elapsed: 0.0,
                duration,
                visual,
            });
        }
    }

    pub fn push_ping(&mut self, pos: Vec2, kind: PingKind, sender: String) {
        self.active_pings.push(ActivePing {
            pos,
            kind,
            sender,
            elapsed: 0.0,
            duration: 3.2,
        });
        if self.active_pings.len() > 16 {
            self.active_pings.remove(0);
        }
    }

    fn jitter_x(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((self.rng >> 24) as f32 / 255.0 - 0.5) * 36.0
    }

    pub fn ingest_events(&mut self, events: &[SimEvent], loc: &Locale) {
        for &ev in events {
            match ev {
                SimEvent::DamageDealt {
                    pos,
                    amount,
                    dmg_type,
                    is_crit,
                    ..
                } => {
                    let color = if is_crit {
                        Color::rgb(255, 224, 72)
                    } else {
                        match dmg_type {
                            DamageType::Physical => Color::rgb(245, 148, 66),
                            DamageType::Magic => Color::rgb(108, 198, 255),
                            DamageType::True => Color::WHITE,
                        }
                    };
                    let text = if is_crit {
                        format!("{}!", amount.round() as i32)
                    } else {
                        format!("{}", amount.round() as i32)
                    };
                    let drift = self.jitter_x();
                    self.texts.push(FloatingText {
                        world_pos: pos,
                        height: 2.35,
                        text,
                        color,
                        size: if is_crit { 22.0 } else { 17.0 },
                        elapsed: 0.0,
                        duration: 0.85,
                        drift_x: drift,
                    });
                }
                SimEvent::ShieldAbsorbed { pos, amount, .. } => {
                    let drift = self.jitter_x();
                    self.texts.push(FloatingText {
                        world_pos: pos,
                        height: 2.25,
                        text: format!("({})", amount.round() as i32),
                        color: Color::rgb(225, 232, 240),
                        size: 15.0,
                        elapsed: 0.0,
                        duration: 0.72,
                        drift_x: drift,
                    });
                }
                SimEvent::Healed { pos, amount, .. } => {
                    let drift = self.jitter_x();
                    self.texts.push(FloatingText {
                        world_pos: pos,
                        height: 2.4,
                        text: format!("+{}", amount.round() as i32),
                        color: Color::rgb(98, 236, 118),
                        size: 16.0,
                        elapsed: 0.0,
                        duration: 0.8,
                        drift_x: drift,
                    });
                }
                SimEvent::StatusApplied { pos, kind, .. } => {
                    let (label, col) = match kind {
                        StatusPopupKind::Stun => (loc.cc_stunned, Color::rgb(255, 220, 82)),
                        StatusPopupKind::Root => (loc.cc_rooted, Color::rgb(132, 228, 255)),
                        StatusPopupKind::Airborne => (loc.cc_airborne, Color::rgb(255, 178, 86)),
                        StatusPopupKind::Silence => (loc.cc_silenced, Color::rgb(206, 146, 255)),
                        StatusPopupKind::Marked => (loc.cc_marked, Color::rgb(255, 212, 92)),
                        StatusPopupKind::WallSlam => (loc.cc_wall_slam, Color::rgb(255, 112, 72)),
                        StatusPopupKind::Taunt => (loc.cc_taunted, Color::rgb(255, 138, 76)),
                    };
                    self.texts.push(FloatingText {
                        world_pos: pos,
                        height: 2.85,
                        text: label.to_string(),
                        color: col,
                        size: 17.0,
                        elapsed: 0.0,
                        duration: 1.0,
                        drift_x: 0.0,
                    });
                }
                SimEvent::ImpactBurst {
                    pos,
                    radius,
                    visual,
                } => {
                    if visual == ZoneVisual::ConfettiExplosion {
                        self.spawn_confetti_fountain(pos);
                    }
                    self.bursts.push(BurstFx {
                        pos,
                        max_radius: radius,
                        elapsed: 0.0,
                        duration: 0.42,
                        visual,
                    });
                }
                SimEvent::UnitDied { pos, .. } => {
                    self.texts.push(FloatingText {
                        world_pos: pos,
                        height: 2.6,
                        text: loc.popup_slain.to_string(),
                        color: Color::rgb(245, 76, 68),
                        size: 20.0,
                        elapsed: 0.0,
                        duration: 1.35,
                        drift_x: 0.0,
                    });
                }
                SimEvent::StructureDestroyed { pos, .. } => {
                    self.bursts.push(BurstFx {
                        pos,
                        max_radius: 5.0,
                        elapsed: 0.0,
                        duration: 0.65,
                        visual: ZoneVisual::WalldoSlam,
                    });
                    self.texts.push(FloatingText {
                        world_pos: pos,
                        height: 3.6,
                        text: loc.popup_structure_destroyed.to_string(),
                        color: Color::rgb(255, 212, 72),
                        size: 22.0,
                        elapsed: 0.0,
                        duration: 1.8,
                        drift_x: 0.0,
                    });
                }
                SimEvent::MatchEnded { .. } => {}
            }
        }
    }

    pub fn update(&mut self, dt: f32) {
        for b in &mut self.bursts {
            b.elapsed += dt;
        }
        self.bursts.retain(|b| b.elapsed < b.duration);

        for t in &mut self.texts {
            t.elapsed += dt;
        }
        self.texts.retain(|t| t.elapsed < t.duration);

        for p in &mut self.active_pings {
            p.elapsed += dt;
        }
        self.active_pings.retain(|p| p.elapsed < p.duration);
        for c in &mut self.confetti {
            c.elapsed += dt;
            // Air drag + gentle gravity + flutter sway
            c.vel.x *= (1.0 - dt * 1.45).max(0.0);
            c.vel.z *= (1.0 - dt * 1.45).max(0.0);
            c.vel.y = (c.vel.y - 9.2 * dt).max(-2.4);
            c.pos += c.vel * dt;
            c.pos.x += (c.elapsed * 6.5 + c.spin).sin() * dt * 0.7;
            c.pos.y = c.pos.y.max(0.08);
            c.spin += c.spin_speed * dt;
        }
        self.confetti.retain(|c| c.elapsed < c.duration);
        self.party_horn_timer = (self.party_horn_timer - dt).max(0.0);
    }

    pub fn draw_ground_bursts(&self) {
        for b in &self.bursts {
            let t = (b.elapsed / b.duration).clamp(0.0, 1.0);
            let r = b.max_radius * (0.25 + 0.75 * t.sqrt());
            let alpha = ((1.0 - t) * 185.0) as u8;
            let col = match b.visual {
                ZoneVisual::WalldoSlam => Color::rgba(242, 182, 72, alpha),
                ZoneVisual::MongoTempest => Color::rgba(255, 206, 86, alpha),
                ZoneVisual::FrostBurst => Color::rgba(116, 214, 255, alpha),
                ZoneVisual::RelicHeal => Color::rgba(92, 242, 142, alpha),
                ZoneVisual::StaticBurst => Color::rgba(232, 186, 82, alpha),
                ZoneVisual::PowderBlast => Color::rgba(248, 142, 48, alpha),
                ZoneVisual::SmokeCloud => Color::rgba(148, 138, 126, alpha),
                ZoneVisual::FlamePillar => Color::rgba(255, 108, 34, alpha),
                ZoneVisual::ArcaneDrop => Color::rgba(92, 146, 255, alpha),
                ZoneVisual::RuneCage => Color::rgba(128, 96, 255, alpha),
                ZoneVisual::ConfettiExplosion => Color::rgba(255, 224, 82, alpha),
                ZoneVisual::JesterToy => Color::rgba(216, 58, 128, alpha),
                ZoneVisual::JesterSmoke => Color::rgba(196, 52, 118, alpha),
                ZoneVisual::JesterDecoy => Color::rgba(196, 52, 118, alpha),
                ZoneVisual::StarCall => Color::rgba(255, 224, 104, alpha),
                ZoneVisual::EquinoxSilence => Color::rgba(182, 114, 248, alpha),
                ZoneVisual::ExecutionerSlam => Color::rgba(196, 62, 54, alpha),
                ZoneVisual::UnbreakableRoar => Color::rgba(242, 112, 68, alpha),
            };
            draw_ground_ring(b.pos, 0.08, (r - 0.35).max(0.05), r, col);
            draw_ground_disc(b.pos, 0.07, r, Color::rgba(col.r, col.g, col.b, alpha / 4));
        }
        for p in &self.active_pings {
            let pulse = (p.elapsed * 2.2).fract();
            let fade = (1.0 - (p.elapsed / p.duration)).clamp(0.0, 1.0);
            let base = ping_color(p.kind);
            let r = 0.55 + pulse * 2.1;
            let a = (fade * (1.0 - pulse) * 230.0) as u8;
            draw_ground_ring(p.pos, 0.10, (r - 0.16).max(0.05), r, Color::rgba(base.r, base.g, base.b, a));
            draw_ground_ring(
                p.pos,
                0.105,
                0.42,
                0.62,
                Color::rgba(base.r, base.g, base.b, (fade * 220.0) as u8),
            );
        }
    }

    pub fn draw_floating_texts(&self, cam: Camera3D, fonts: &UiFonts, loc: &Locale, ui_scale: f32) {
        let s = ui_scale.clamp(0.85, 2.0);
        for t in &self.texts {
            let p = (t.elapsed / t.duration).clamp(0.0, 1.0);
            let sp = unsafe {
                GetWorldToScreen(Vector3::new(t.world_pos.x, t.height, t.world_pos.y), cam)
            };
            let alpha = ((1.0 - p * p) * 255.0).clamp(0.0, 255.0) as u8;
            let col = Color::rgba(t.color.r, t.color.g, t.color.b, alpha);
            let fsz = t.size * s;
            let w = fonts.measure_bold(&t.text, fsz);
            let x = sp.x - w * 0.5 + t.drift_x * p;
            let y = sp.y - p * 44.0 * s;
            fonts.draw_bold(&t.text, x, y, fsz, col);
        }

        // Crisp 3D-anchored Ping glyphs (`?`, `!`, `>>`, `+`) + label
        for p in &self.active_pings {
            let fade = (1.0 - (p.elapsed / p.duration).powi(3)).clamp(0.0, 1.0);
            let bob = (p.elapsed * 6.5).sin() * 0.16;
            let sp = unsafe {
                GetWorldToScreen(Vector3::new(p.pos.x, 2.15 + bob, p.pos.y), cam)
            };
            let base = ping_color(p.kind);
            let col = Color::rgba(base.r, base.g, base.b, (fade * 255.0) as u8);
            let glyph = ping_glyph(p.kind);
            let gsz = 34.0 * s;
            let gw = fonts.measure_bold(glyph, gsz);
            fonts.draw_bold(glyph, sp.x - gw * 0.5, sp.y - 26.0 * s, gsz, col);

    let lbl = if p.sender.is_empty() {
                loc.ping_label(p.kind).to_string()
            } else {
                format!("{}: {}", p.sender, loc.ping_label(p.kind))
            };
            let lsz = 13.0 * s;
            let lw = fonts.measure_bold(&lbl, lsz);
            fonts.draw_bold(
                &lbl,
                sp.x - lw * 0.5,
                sp.y + 8.0 * s,
                lsz,
                Color::rgba(246, 240, 224, (fade * 235.0) as u8),
            );
        }
    }
}

// =============================================================================
// TACTICAL GROUND INDICATORS (LoL Quick-Cast & Zone Telegraphs via rlgl)
// =============================================================================

static GROUND_OVERLAY_BATCH: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Starts a shared rlgl batch for all ground rings, discs, zones, pings & turret lasers
/// (merges 20-30 redundant state switches/flushes into 1 GPU draw call!).
pub fn begin_ground_overlay_batch() {
    if !GROUND_OVERLAY_BATCH.swap(true, std::sync::atomic::Ordering::Relaxed) {
        unsafe {
            rlDrawRenderBatchActive();
            rlDisableBackfaceCulling();
            rlDisableDepthMask();
        }
    }
}

pub fn end_ground_overlay_batch() {
    if GROUND_OVERLAY_BATCH.swap(false, std::sync::atomic::Ordering::Relaxed) {
        unsafe {
            rlDrawRenderBatchActive();
            rlEnableDepthMask();
            rlEnableBackfaceCulling();
        }
    }
}

#[inline]
fn with_overlay_state(f: impl FnOnce()) {
    if GROUND_OVERLAY_BATCH.load(std::sync::atomic::Ordering::Relaxed) {
        f();
    } else {
        unsafe {
            rlDrawRenderBatchActive();
            rlDisableBackfaceCulling();
            rlDisableDepthMask();
        }
        f();
        unsafe {
            rlDrawRenderBatchActive();
            rlEnableDepthMask();
            rlEnableBackfaceCulling();
        }
    }
}

pub fn draw_ground_zone(pos: Vec2, radius: f32, progress: f32, visual: ZoneVisual) {
    let base_col = match visual {
        ZoneVisual::WalldoSlam => Color::rgba(242, 168, 56, 175),
        ZoneVisual::MongoTempest => Color::rgba(255, 208, 86, 165),
        ZoneVisual::FrostBurst => Color::rgba(104, 206, 255, 175),
        ZoneVisual::RelicHeal => Color::rgba(82, 236, 136, 185),
        ZoneVisual::StaticBurst => Color::rgba(232, 178, 74, 175),
        ZoneVisual::PowderBlast => Color::rgba(248, 134, 42, 185),
        ZoneVisual::SmokeCloud => Color::rgba(136, 126, 114, 175),
        ZoneVisual::FlamePillar => Color::rgba(255, 98, 28, 195),
        ZoneVisual::ArcaneDrop => Color::rgba(92, 148, 255, 185),
        ZoneVisual::RuneCage => Color::rgba(138, 92, 255, 205),
        ZoneVisual::ConfettiExplosion => Color::rgba(255, 220, 72, 200),
        ZoneVisual::JesterToy => Color::rgba(216, 62, 132, 135),
        ZoneVisual::JesterSmoke => Color::rgba(192, 48, 112, 195),
        ZoneVisual::JesterDecoy => Color::rgba(192, 48, 112, 125),
        ZoneVisual::StarCall => Color::rgba(255, 222, 98, 200),
        ZoneVisual::EquinoxSilence => Color::rgba(186, 118, 252, 210),
        ZoneVisual::ExecutionerSlam => Color::rgba(196, 62, 54, 195),
        ZoneVisual::UnbreakableRoar => Color::rgba(242, 112, 68, 205),
    };
    if visual == ZoneVisual::EquinoxSilence {
        // High-clarity Silence + impending Root telegraph: crisp violet-gold outer ring + filling root ring!
        draw_ground_disc(pos, 0.052, radius, Color::rgba(92, 44, 156, 95));
        draw_ground_ring(pos, 0.062, radius - 0.16, radius, Color::rgba(228, 186, 92, 225));
        let fill_r = (radius * progress.clamp(0.06, 1.0)).max(0.18);
        draw_ground_ring(pos, 0.060, (fill_r - 0.14).max(0.04), fill_r, Color::rgba(192, 118, 255, 215));
        return;
    }
    if visual == ZoneVisual::RuneCage {
        // Swirling hypnotic violet portal: deep portal disc + 4 inward-pulsing concentric rings!
        draw_ground_disc(pos, 0.052, radius, Color::rgba(62, 24, 128, 115));
        draw_ground_ring(pos, 0.062, radius - 0.16, radius, Color::rgba(176, 108, 255, 225));
        for k in 0..4 {
            let phase = 1.0 - ((progress * 6.5 + k as f32 * 0.25).fract());
            let r_out = (radius * phase).max(0.24);
            let r_in = (r_out - 0.16).max(0.05);
            let alpha = ((1.0 - (phase - 0.5).abs() * 1.6).clamp(0.25, 1.0) * 210.0) as u8;
            let col = if k % 2 == 0 {
                Color::rgba(196, 124, 255, alpha)
            } else {
                Color::rgba(112, 64, 232, alpha)
            };
            draw_ground_ring(pos, 0.060, r_in, r_out, col);
        }
        return;
    }
    draw_ground_ring(pos, 0.06, radius - 0.14, radius, base_col);
    draw_ground_disc(
        pos,
        0.055,
        radius * progress.clamp(0.05, 1.0),
        Color::rgba(base_col.r, base_col.g, base_col.b, 80),
    );
}

/// Draws a sleek, razor-thin LoL-style Turret targeting guide thread that intensifies with Warming Up heat (0..=3).
pub fn draw_turret_laser(
    turret_pos: Vec2,
    target_pos: Vec2,
    targeting_me: bool,
    heat: u8,
    time: f32,
) {
    let from = Vec3::new(turret_pos.x, 4.95, turret_pos.y);
    let to = Vec3::new(target_pos.x, 1.15, target_pos.y);
    let dir = (to - from).normalize_or_zero();
    let side = dir.cross(Vec3::Y).normalize_or_zero();
    let pulse = 1.0 + (time * (14.0 + heat as f32 * 4.0)).sin() * 0.15;
    let heat_w = 1.0 + (heat.min(3) as f32) * 0.16;
    let w = if targeting_me {
        0.044 * heat_w * pulse
    } else {
        0.024 * heat_w
    };
    let col = if targeting_me || heat >= 2 {
        match heat {
            0 => Color::rgba(255, 118, 56, 205),
            1 => Color::rgba(255, 78, 42, 220),
            2 => Color::rgba(255, 42, 34, 232),
            _ => Color::rgba(255, 22, 28, 245),
        }
    } else if heat == 1 {
        Color::rgba(255, 124, 52, 165)
    } else {
        Color::rgba(245, 168, 72, 138)
    };

    let f0 = from - side * w;
    let f1 = from + side * w;
    let t0 = to - side * w;
    let t1 = to + side * w;

    with_overlay_state(|| unsafe {
        rlBegin(RL_TRIANGLES);
        rlColor4ub(col.r, col.g, col.b, col.a);
        rlVertex3f(f0.x, f0.y, f0.z);
        rlVertex3f(f1.x, f1.y, f1.z);
        rlVertex3f(t1.x, t1.y, t1.z);
        rlVertex3f(f0.x, f0.y, f0.z);
        rlVertex3f(t1.x, t1.y, t1.z);
        rlVertex3f(t0.x, t0.y, t0.z);
        rlEnd();
    });
}

pub fn draw_mark_indicator(pos: Vec2, ground_y: f32, time: f32) {
    let pulse = 1.0 + (time * 8.0).sin() * 0.12;
    draw_ground_ring(
        pos,
        ground_y + 0.09,
        0.85 * pulse,
        1.02 * pulse,
        Color::rgba(255, 212, 72, 225),
    );
}

pub fn draw_spell_indicator(origin: Vec2, ground_y: f32, cursor: Vec2, shape: IndicatorShape) {
    let fill = Color::rgba(82, 186, 255, 58);
    let edge = Color::rgba(148, 224, 255, 190);
    let dir = (cursor - origin).normalize_or_zero();
    let dir = if dir.length_squared() > 0.0 {
        dir
    } else {
        Vec2::X
    };
    let y0 = ground_y + 0.07;

    match shape {
        IndicatorShape::None => {}
        IndicatorShape::SelfCircle { radius_cm } => {
            let r = radius_cm as f32 * 0.01;
            draw_ground_disc(origin, y0, r, fill);
            draw_ground_ring(origin, y0 + 0.005, r - 0.12, r, edge);
        }
        IndicatorShape::Targeted { range } => {
            let r = range as f32;
            draw_ground_ring(origin, y0, r - 0.12, r, edge);
        }
        IndicatorShape::CircleAoe { range, radius_cm } => {
            let max_r = range as f32;
            let aoe_r = radius_cm as f32 * 0.01;
            draw_ground_ring(origin, y0, max_r - 0.10, max_r, Color::rgba(148, 224, 255, 110));
            let mut delta = cursor - origin;
            if delta.length() > max_r {
                delta = delta.normalize() * max_r;
            }
            let target = origin + delta;
            draw_ground_disc(target, y0 + 0.005, aoe_r, fill);
            draw_ground_ring(target, y0 + 0.01, aoe_r - 0.12, aoe_r, edge);
        }
        IndicatorShape::Line { range, width_cm } => {
            let len = range as f32;
            let hw = (width_cm as f32 * 0.01) * 0.5;
            let perp = Vec2::new(-dir.y, dir.x);
            let y = y0;
            let a = origin - perp * hw;
            let b = origin + perp * hw;
            let c = origin + dir * len + perp * hw;
            let d = origin + dir * len - perp * hw;
            let tip = origin + dir * (len + 0.65);

            with_overlay_state(|| unsafe {
                rlBegin(RL_TRIANGLES);
                rlColor4ub(fill.r, fill.g, fill.b, fill.a);
                rlVertex3f(a.x, y, a.y);
                rlVertex3f(b.x, y, b.y);
                rlVertex3f(c.x, y, c.y);
                rlVertex3f(a.x, y, a.y);
                rlVertex3f(c.x, y, c.y);
                rlVertex3f(d.x, y, d.y);
                // Arrowhead tip
                rlColor4ub(edge.r, edge.g, edge.b, 150);
                rlVertex3f(d.x, y + 0.005, d.y);
                rlVertex3f(c.x, y + 0.005, c.y);
                rlVertex3f(tip.x, y + 0.005, tip.y);
                rlEnd();
            });
        }
        IndicatorShape::Cone {
            range,
            half_angle_deg,
        } => {
            let r = range as f32;
            let half_a = (half_angle_deg as f32).to_radians();
            let base_ang = dir.y.atan2(dir.x);
            let segs = 14usize;
            let y = y0;

            with_overlay_state(|| unsafe {
                rlBegin(RL_TRIANGLES);
                rlColor4ub(fill.r, fill.g, fill.b, fill.a);
                for i in 0..segs {
                    let a0 = base_ang - half_a + (i as f32 / segs as f32) * (half_a * 2.0);
                    let a1 = base_ang - half_a + ((i + 1) as f32 / segs as f32) * (half_a * 2.0);
                    let p0 = origin + Vec2::from_angle(a0) * r;
                    let p1 = origin + Vec2::from_angle(a1) * r;
                    rlVertex3f(origin.x, y, origin.y);
                    rlVertex3f(p1.x, y, p1.y);
                    rlVertex3f(p0.x, y, p0.y);
                }
                // Crisp outer arc rim (CCW upward-facing +Y!)
                rlColor4ub(edge.r, edge.g, edge.b, edge.a);
                let ri = r - 0.14;
                for i in 0..segs {
                    let a0 = base_ang - half_a + (i as f32 / segs as f32) * (half_a * 2.0);
                    let a1 = base_ang - half_a + ((i + 1) as f32 / segs as f32) * (half_a * 2.0);
                    let i0 = origin + Vec2::from_angle(a0) * ri;
                    let i1 = origin + Vec2::from_angle(a1) * ri;
                    let o0 = origin + Vec2::from_angle(a0) * r;
                    let o1 = origin + Vec2::from_angle(a1) * r;
                    rlVertex3f(i0.x, y + 0.005, i0.y);
                    rlVertex3f(o1.x, y + 0.005, o1.y);
                    rlVertex3f(o0.x, y + 0.005, o0.y);
                    rlVertex3f(i0.x, y + 0.005, i0.y);
                    rlVertex3f(i1.x, y + 0.005, i1.y);
                    rlVertex3f(o1.x, y + 0.005, o1.y);
                }
                rlEnd();
            });
        }
    }
}

pub fn draw_ground_ring(pos: Vec2, y: f32, inner: f32, outer: f32, col: Color) {
    let segs = 40;
    let step = std::f32::consts::TAU / segs as f32;
    with_overlay_state(|| unsafe {
        rlBegin(RL_TRIANGLES);
        rlColor4ub(col.r, col.g, col.b, col.a);
        for i in 0..segs {
            let a0 = i as f32 * step;
            let a1 = (i + 1) as f32 * step;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();
            // CCW upward-facing (+Y normal)
            rlVertex3f(pos.x + c0 * inner, y, pos.y + s0 * inner);
            rlVertex3f(pos.x + c1 * outer, y, pos.y + s1 * outer);
            rlVertex3f(pos.x + c0 * outer, y, pos.y + s0 * outer);

            rlVertex3f(pos.x + c0 * inner, y, pos.y + s0 * inner);
            rlVertex3f(pos.x + c1 * inner, y, pos.y + s1 * inner);
            rlVertex3f(pos.x + c1 * outer, y, pos.y + s1 * outer);
        }
        rlEnd();
    });
}

pub fn draw_ground_disc(pos: Vec2, y: f32, radius: f32, col: Color) {
    let segs = 36;
    let step = std::f32::consts::TAU / segs as f32;
    with_overlay_state(|| unsafe {
        rlBegin(RL_TRIANGLES);
        rlColor4ub(col.r, col.g, col.b, col.a);
        for i in 0..segs {
            let a0 = i as f32 * step;
            let a1 = (i + 1) as f32 * step;
            // CCW upward-facing (+Y normal)
            rlVertex3f(pos.x, y, pos.y);
            rlVertex3f(pos.x + a1.cos() * radius, y, pos.y + a1.sin() * radius);
            rlVertex3f(pos.x + a0.cos() * radius, y, pos.y + a0.sin() * radius);
        }
        rlEnd();
    });
}
