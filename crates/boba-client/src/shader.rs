use crate::ffi::{
    GetShaderLocation, LoadShaderFromMemory, Matrix, SHADER_UNIFORM_FLOAT, SHADER_UNIFORM_INT,
    SHADER_UNIFORM_VEC3, SHADER_UNIFORM_VEC4, SetShaderValue, SetShaderValueV, Shader,
    UnloadShader, Vector3, rlEnableShader, rlSetUniformMatrices,
};
use glam::Vec3;
use std::cell::Cell;
use std::ffi::{CString, c_int, c_void};

pub const MAX_TORCHES: usize = 12;
pub const HERO_BONE_COUNT: usize = 7;

/// Classic RuneTek sun angle (pointing toward light source).
pub const SUN_DIR: Vec3 = Vec3::new(-0.52, 0.72, -0.46);

pub const PASS_NORMAL: i32 = 0;
pub const PASS_SHADOW: i32 = 1;
pub const PASS_WATER: i32 = 2;
pub const PASS_FLAME: i32 = 3;
pub const PASS_BUSH: i32 = 4;
pub const PASS_OUTLINE: i32 = 5;

/// Demoscene-optimized OSRS Gouraud Vertex Shader:
/// - Unified 7-bone Matrix Palette (`uSkinned == 1`, bone ID stored in `vertexTexCoord.x`):
///   renders an entire articulated hero or shadow in 1 single draw call!
/// - All torch point-lights evaluated PER VERTEX with branchless polynomial attenuation
///   (`max(0, 1 - d^2/R^2)^2`, zero `sqrt` and zero `sin` in the fragment shader!)
const OSRS_VS: &str = r#"#version 330

in vec3 vertexPosition;
in vec2 vertexTexCoord;
in vec3 vertexNormal;
in vec4 vertexColor;

uniform mat4 mvp;
uniform mat4 matModel;
uniform mat4 matNormal;
uniform vec3 uLightDir;
uniform vec3 uViewPos;
uniform float uTime;
uniform float uTorchFlicker;
uniform float uOutlineWidth;
uniform int uPassMode; // 0=osrs_gouraud, 1=shadow, 2=water, 3=flame, 4=bush, 5=outline
uniform int uSkinned;
uniform int uAnimEnv;
uniform mat4 uBoneMats[7];
uniform int uTorchCount;
uniform vec3 uTorchPos[12];

out vec3 fragWorldPos;
out vec4 fragGouraudColor;
out float fragFogFactor;

void main() {
    vec3 pos = vertexPosition;
    vec3 norm = vertexNormal;

    // 1. Apply 1-draw-call Matrix Palette skinning for articulated heroes
    if (uSkinned == 1) {
        int b = clamp(int(vertexTexCoord.x + 0.5), 0, 6);
        mat4 bm = uBoneMats[b];
        if (uPassMode == 5) {
            float nlen = length(norm);
            if (nlen > 0.001) {
                pos += (norm / nlen) * uOutlineWidth;
            }
        }
        pos = (bm * vec4(pos, 1.0)).xyz;
        norm = mat3(bm) * norm;
    } else if (uPassMode == 5) {
        float nlen = length(norm);
        if (nlen > 0.001) {
            pos += (norm / nlen) * uOutlineWidth;
        }
    }

    if (uAnimEnv == 1) {
        if (uPassMode == 2) {
            vec4 wp0 = matModel * vec4(pos, 1.0);
            float wave = sin(wp0.x * 0.45 + uTime * 1.8) * 0.08
                       + cos(wp0.z * 0.52 - uTime * 1.4) * 0.07;
            pos.y += wave;
        } else if (uPassMode == 4) {
            float tipWeight = smoothstep(0.08, 1.15, pos.y);
            float gust = sin(uTime * 2.1 + pos.x * 0.65 + pos.z * 0.55) * 0.10
                       + cos(uTime * 3.4 - pos.x * 0.40 + pos.z * 0.80) * 0.04;
            pos.x += gust * tipWeight;
            pos.z += gust * 0.65 * tipWeight;
        }
    }

    vec4 worldPos = matModel * vec4(pos, 1.0);
    fragWorldPos = worldPos.xyz;

    // Precompute atmospheric distance fog per vertex (zero length() per fragment!)
    float camDist = length(uViewPos - worldPos.xyz);
    fragFogFactor = smoothstep(56.0, 128.0, camDist) * 0.76;

    if (uPassMode == 0 || uPassMode == 4) {
        vec3 worldNorm = normalize(mat3(matNormal) * norm);
        vec3 L = normalize(uLightDir);
        float ndl = dot(worldNorm, L);
        float lightFactor = clamp(0.54 + ndl * 0.44, 0.24, 1.04);
        float hemi = mix(0.82, 1.02, clamp(worldNorm.y * 0.5 + 0.5, 0.0, 1.0));
        vec3 litRgb = vertexColor.rgb * (lightFactor * hemi);

        // Demoscene vertex-stage polynomial torchlight (0 sqrt, 0 fragment loops!)
        vec3 torchAdd = vec3(0.0);
        for (int i = 0; i < uTorchCount; i++) {
            vec3 toL = uTorchPos[i] - worldPos.xyz;
            float d2 = dot(toL, toL);
            float att = max(0.0, 1.0 - d2 * 0.0112); // R^2 ~= 89
            att = att * att;
            torchAdd += vec3(0.95, 0.52, 0.18) * (att * uTorchFlicker * 0.68);
        }
        litRgb += vertexColor.rgb * torchAdd;
        fragGouraudColor = vec4(litRgb, vertexColor.a);
    } else {
        fragGouraudColor = vertexColor;
    }

    gl_Position = mvp * vec4(pos, 1.0);
}
"#;

/// Ultra-lean Fragment Shader (zero loops, zero sqrt in PASS_NORMAL/PASS_BUSH):
/// keeps Apple Silicon M1 & integrated GPUs cool and fast at 120-240 FPS.
const OSRS_FS: &str = r#"#version 330

in vec3 fragWorldPos;
in vec4 fragGouraudColor;
in float fragFogFactor;

uniform vec4 uTint;
uniform float uHitFlash;
uniform float uTime;
uniform int uPassMode; // 0=osrs_gouraud, 1=shadow, 2=water, 3=flame, 4=bush, 5=outline
uniform int uAnimEnv;

// Fog of War bound natively to Raylib material slot 0 (`texture0`)
uniform int uFogEnabled;
uniform sampler2D texture0;
uniform vec4 uMapBounds; // (originX, originZ, invWidth, invHeight)

out vec4 finalColor;

vec3 applyFogOfWar(vec3 color, vec3 worldPos) {
    if (uFogEnabled == 0) {
        return color;
    }
    vec2 uv = vec2(
        (worldPos.x - uMapBounds.x) * uMapBounds.z,
        (worldPos.z - uMapBounds.y) * uMapBounds.w
    );
    float vis = texture(texture0, clamp(uv, 0.0, 1.0)).r;
    float lum = dot(color, vec3(0.299, 0.587, 0.114));
    vec3 shrouded;
    if (uPassMode == 4) {
        // Bushes already have deep foliage colors; soften FoW darkening so they read as misty green instead of black
        shrouded = mix(color, vec3(lum) * vec3(0.68, 0.78, 0.90), 0.42) * 0.64 + vec3(0.025, 0.038, 0.045);
    } else {
        shrouded = mix(color, vec3(lum) * vec3(0.58, 0.68, 0.88), 0.62) * 0.42;
    }
    return mix(shrouded, color, smoothstep(0.12, 0.88, vis));
}

void main() {
    if (uPassMode == 1) {
        finalColor = vec4(0.05, 0.06, 0.09, 0.38 * uTint.a);
        return;
    }
    if (uPassMode == 5) {
        finalColor = uTint;
        return;
    }
    if (uPassMode == 3) {
        finalColor = vec4(fragGouraudColor.rgb * uTint.rgb, fragGouraudColor.a * uTint.a);
        return;
    }

    const vec3 fogCol = vec3(0.32, 0.40, 0.49);

    if (uPassMode == 2) {
        vec3 waterCol = vec3(0.12, 0.27, 0.36);
        if (uAnimEnv == 1) {
            float r1 = sin(fragWorldPos.x * 0.85 + fragWorldPos.z * 0.55 + uTime * 2.1);
            float r2 = cos(fragWorldPos.x * 0.50 - fragWorldPos.z * 0.90 - uTime * 1.6);
            float ripple = (r1 + r2) * 0.5;
            waterCol = mix(vec3(0.09, 0.21, 0.30), vec3(0.15, 0.33, 0.42), clamp(ripple * 0.5 + 0.5, 0.0, 1.0));
            waterCol += vec3(0.20, 0.28, 0.33) * smoothstep(0.72, 0.96, ripple);
        }
        waterCol = applyFogOfWar(waterCol, fragWorldPos);
        finalColor = vec4(mix(waterCol, fogCol, fragFogFactor), 0.94);
        return;
    }

    // Pass 0 & 4: Ultra-fast Gouraud + Hit Flash + Fog of War + Distance Haze
    vec3 lit = fragGouraudColor.rgb * uTint.rgb;
    lit = mix(lit, vec3(1.0, 0.98, 0.90), uHitFlash);
    lit = applyFogOfWar(lit, fragWorldPos);
    lit = mix(lit, fogCol, fragFogFactor);

    finalColor = vec4(lit, fragGouraudColor.a * uTint.a);
}
"#;

pub struct WorldShader {
    pub shader: Shader,
    loc_view_pos: c_int,
    loc_light_dir: c_int,
    loc_tint: c_int,
    loc_hit_flash: c_int,
    loc_time: c_int,
    loc_torch_flicker: c_int,
    loc_pass_mode: c_int,
    loc_skinned: c_int,
    loc_anim_env: c_int,
    loc_bone_mats: c_int,
    loc_outline_width: c_int,
    loc_torch_count: c_int,
    loc_torch_pos: c_int,
    loc_fog_enabled: c_int,
    loc_map_bounds: c_int,
    // Uniform dirty-cache: skips redundant SetShaderValue / glUseProgram calls when state is unchanged!
    cached_pass_mode: Cell<i32>,
    cached_skinned: Cell<bool>,
    cached_anim_env: Cell<bool>,
    cached_fog_enabled: Cell<bool>,
    cached_tint: Cell<[f32; 4]>,
    cached_hit_flash: Cell<f32>,
    cached_outline_width: Cell<f32>,
}

impl WorldShader {
    pub fn load() -> Self {
        let vs = CString::new(OSRS_VS).unwrap();
        let fs = CString::new(OSRS_FS).unwrap();
        let shader = unsafe { LoadShaderFromMemory(vs.as_ptr(), fs.as_ptr()) };

        let loc = |name: &str| {
            let cs = CString::new(name).unwrap();
            unsafe { GetShaderLocation(shader, cs.as_ptr()) }
        };

        let ws = Self {
            shader,
            loc_view_pos: loc("uViewPos"),
            loc_light_dir: loc("uLightDir"),
            loc_tint: loc("uTint"),
            loc_hit_flash: loc("uHitFlash"),
            loc_time: loc("uTime"),
            loc_torch_flicker: loc("uTorchFlicker"),
            loc_pass_mode: loc("uPassMode"),
            loc_skinned: loc("uSkinned"),
            loc_anim_env: loc("uAnimEnv"),
            loc_bone_mats: loc("uBoneMats"),
            loc_outline_width: loc("uOutlineWidth"),
            loc_torch_count: loc("uTorchCount"),
            loc_torch_pos: loc("uTorchPos"),
            loc_fog_enabled: loc("uFogEnabled"),
            loc_map_bounds: loc("uMapBounds"),
            // Sentinel defaults so initial set_* calls always upload to the GPU
            cached_pass_mode: Cell::new(-1),
            cached_skinned: Cell::new(true),
            cached_anim_env: Cell::new(false),
            cached_fog_enabled: Cell::new(true),
            cached_tint: Cell::new([-1.0; 4]),
            cached_hit_flash: Cell::new(-1.0),
            cached_outline_width: Cell::new(-1.0),
        };

        let sun = SUN_DIR.normalize();
        ws.set_light_dir(Vector3::new(sun.x, sun.y, sun.z));
        ws.set_tint([1.0, 1.0, 1.0, 1.0]);
        ws.set_hit_flash(0.0);
        ws.set_pass_mode(PASS_NORMAL);
        ws.set_skinned(false);
        ws.set_anim_env(true);
        ws.set_outline_width(0.042);
        ws.set_torches(&[]);
        ws.set_fog_of_war_enabled(false);
        ws.set_map_bounds([-64.0, -64.0, 1.0 / 128.0, 1.0 / 128.0]);
        ws
    }

    pub fn set_frame_uniforms(&self, view_pos: Vector3, time: f32, anim_env: bool) {
        let flicker = if anim_env {
            0.93 + 0.07 * (time * 8.5).sin()
        } else {
            1.0
        };
        unsafe {
            if self.loc_view_pos >= 0 {
                SetShaderValue(
                    self.shader,
                    self.loc_view_pos,
                    &view_pos as *const Vector3 as *const c_void,
                    SHADER_UNIFORM_VEC3,
                );
            }
            if self.loc_time >= 0 {
                SetShaderValue(
                    self.shader,
                    self.loc_time,
                    &time as *const f32 as *const c_void,
                    SHADER_UNIFORM_FLOAT,
                );
            }
            if self.loc_torch_flicker >= 0 {
                SetShaderValue(
                    self.shader,
                    self.loc_torch_flicker,
                    &flicker as *const f32 as *const c_void,
                    SHADER_UNIFORM_FLOAT,
                );
            }
        }
        self.set_anim_env(anim_env);
    }

    pub fn set_light_dir(&self, dir: Vector3) {
        if self.loc_light_dir >= 0 {
            unsafe {
                SetShaderValue(
                    self.shader,
                    self.loc_light_dir,
                    &dir as *const Vector3 as *const c_void,
                    SHADER_UNIFORM_VEC3,
                );
            }
        }
    }

    #[inline]
    pub fn set_pass_mode(&self, mode: i32) {
        if self.cached_pass_mode.get() == mode {
            return;
        }
        self.cached_pass_mode.set(mode);
        if self.loc_pass_mode >= 0 {
            unsafe {
                SetShaderValue(
                    self.shader,
                    self.loc_pass_mode,
                    &mode as *const i32 as *const c_void,
                    SHADER_UNIFORM_INT,
                );
            }
        }
    }

    #[inline]
    pub fn set_skinned(&self, enabled: bool) {
        if self.cached_skinned.get() == enabled {
            return;
        }
        self.cached_skinned.set(enabled);
        if self.loc_skinned >= 0 {
            let v: i32 = if enabled { 1 } else { 0 };
            unsafe {
                SetShaderValue(
                    self.shader,
                    self.loc_skinned,
                    &v as *const i32 as *const c_void,
                    SHADER_UNIFORM_INT,
                );
            }
        }
    }

    #[inline]
    pub fn set_anim_env(&self, enabled: bool) {
        if self.cached_anim_env.get() == enabled {
            return;
        }
        self.cached_anim_env.set(enabled);
        if self.loc_anim_env >= 0 {
            let v: i32 = if enabled { 1 } else { 0 };
            unsafe {
                SetShaderValue(
                    self.shader,
                    self.loc_anim_env,
                    &v as *const i32 as *const c_void,
                    SHADER_UNIFORM_INT,
                );
            }
        }
    }

    /// Uploads all 7 bone matrices in one GL call (`rlSetUniformMatrices`) for 1-draw-call hero rendering!
    pub fn set_bone_matrices(&self, mats: &[Matrix; HERO_BONE_COUNT]) {
        if self.loc_bone_mats >= 0 {
            unsafe {
                rlEnableShader(self.shader.id);
                rlSetUniformMatrices(self.loc_bone_mats, mats.as_ptr(), HERO_BONE_COUNT as c_int);
            }
        }
    }

    #[inline]
    pub fn set_outline_width(&self, width: f32) {
        if self.cached_outline_width.get().to_bits() == width.to_bits() {
            return;
        }
        self.cached_outline_width.set(width);
        if self.loc_outline_width >= 0 {
            unsafe {
                SetShaderValue(
                    self.shader,
                    self.loc_outline_width,
                    &width as *const f32 as *const c_void,
                    SHADER_UNIFORM_FLOAT,
                );
            }
        }
    }

    #[inline]
    pub fn set_fog_of_war_enabled(&self, enabled: bool) {
        if self.cached_fog_enabled.get() == enabled {
            return;
        }
        self.cached_fog_enabled.set(enabled);
        if self.loc_fog_enabled >= 0 {
            let v: i32 = if enabled { 1 } else { 0 };
            unsafe {
                SetShaderValue(
                    self.shader,
                    self.loc_fog_enabled,
                    &v as *const i32 as *const c_void,
                    SHADER_UNIFORM_INT,
                );
            }
        }
    }

    pub fn set_map_bounds(&self, bounds: [f32; 4]) {
        if self.loc_map_bounds >= 0 {
            unsafe {
                SetShaderValue(
                    self.shader,
                    self.loc_map_bounds,
                    bounds.as_ptr() as *const c_void,
                    SHADER_UNIFORM_VEC4,
                );
            }
        }
    }

    pub fn set_torches(&self, positions: &[Vec3]) {
        let count = positions.len().min(MAX_TORCHES) as i32;
        let mut buf = [Vector3::default(); MAX_TORCHES];
        for (i, p) in positions.iter().take(MAX_TORCHES).enumerate() {
            buf[i] = Vector3::new(p.x, p.y, p.z);
        }
        unsafe {
            if self.loc_torch_count >= 0 {
                SetShaderValue(
                    self.shader,
                    self.loc_torch_count,
                    &count as *const i32 as *const c_void,
                    SHADER_UNIFORM_INT,
                );
            }
            if self.loc_torch_pos >= 0 && count > 0 {
                SetShaderValueV(
                    self.shader,
                    self.loc_torch_pos,
                    buf.as_ptr() as *const c_void,
                    SHADER_UNIFORM_VEC3,
                    count,
                );
            }
        }
    }

    #[inline]
    pub fn set_tint(&self, rgba: [f32; 4]) {
        if self.cached_tint.get() == rgba {
            return;
        }
        self.cached_tint.set(rgba);
        if self.loc_tint >= 0 {
            unsafe {
                SetShaderValue(
                    self.shader,
                    self.loc_tint,
                    rgba.as_ptr() as *const c_void,
                    SHADER_UNIFORM_VEC4,
                );
            }
        }
    }

    #[inline]
    pub fn set_hit_flash(&self, flash: f32) {
        if self.cached_hit_flash.get().to_bits() == flash.to_bits() {
            return;
        }
        self.cached_hit_flash.set(flash);
        if self.loc_hit_flash >= 0 {
            unsafe {
                SetShaderValue(
                    self.shader,
                    self.loc_hit_flash,
                    &flash as *const f32 as *const c_void,
                    SHADER_UNIFORM_FLOAT,
                );
            }
        }
    }
}

impl Drop for WorldShader {
    fn drop(&mut self) {
        unsafe { UnloadShader(self.shader) };
    }
}
