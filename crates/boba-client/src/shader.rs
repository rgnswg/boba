use crate::ffi::{
    GetShaderLocation, LoadShaderFromMemory, SHADER_UNIFORM_FLOAT, SHADER_UNIFORM_INT,
    SHADER_UNIFORM_VEC3, SHADER_UNIFORM_VEC4, SetShaderValue, SetShaderValueV, Shader,
    UnloadShader, Vector3,
};
use glam::Vec3;
use std::ffi::{CString, c_int, c_void};

pub const MAX_TORCHES: usize = 12;

/// Classic RuneTek sun angle (pointing toward light source).
pub const SUN_DIR: Vec3 = Vec3::new(-0.52, 0.72, -0.46);

pub const PASS_NORMAL: i32 = 0;
pub const PASS_SHADOW: i32 = 1;
pub const PASS_WATER: i32 = 2;
pub const PASS_FLAME: i32 = 3;
pub const PASS_BUSH: i32 = 4;
pub const PASS_OUTLINE: i32 = 5;

/// True vertex-stage OSRS Gouraud shader with:
/// - Moodier, slightly darker arena lighting so champions & combat FX pop (LoL clarity)
/// - Stencil-ready single-tone flat shadow pass (PASS_SHADOW)
/// - Gentle wind sway on LoL-style tall grass bushes (PASS_BUSH)
/// - Crisp LoL-style inverted-hull hover/target selection outline (PASS_OUTLINE)
/// - Built-in Fog of War hook (`uFogEnabled`, `uFogTex`, `uMapBounds`) ready for Stage 4 vision!
const OSRS_VS: &str = r#"#version 330

in vec3 vertexPosition;
in vec2 vertexTexCoord;
in vec3 vertexNormal;
in vec4 vertexColor;

uniform mat4 mvp;
uniform mat4 matModel;
uniform mat4 matNormal;
uniform vec3 uLightDir;
uniform float uTime;
uniform float uOutlineWidth;
uniform int uPassMode; // 0=osrs_gouraud, 1=shadow, 2=water, 3=flame, 4=bush, 5=outline

out vec3 fragWorldPos;
out vec3 fragNormal;
out vec4 fragGouraudColor;

void main() {
    vec3 pos = vertexPosition;

    if (uPassMode == 2) {
        vec4 wp0 = matModel * vec4(pos, 1.0);
        float wave = sin(wp0.x * 0.45 + uTime * 1.8) * 0.08
                   + cos(wp0.z * 0.52 - uTime * 1.4) * 0.07;
        pos.y += wave;
    } else if (uPassMode == 4) {
        // Gentle LoL-style wind sway on tall grass tips (roots stay anchored at y <= 0.08)
        float tipWeight = smoothstep(0.08, 1.15, pos.y);
        float gust = sin(uTime * 2.1 + pos.x * 0.65 + pos.z * 0.55) * 0.10
                   + cos(uTime * 3.4 - pos.x * 0.40 + pos.z * 0.80) * 0.04;
        pos.x += gust * tipWeight;
        pos.z += gust * 0.65 * tipWeight;
    } else if (uPassMode == 5) {
        // Subtle LoL hover/target silhouette expansion along welded OSRS normals
        float nlen = length(vertexNormal);
        if (nlen > 0.001) {
            pos += (vertexNormal / nlen) * uOutlineWidth;
        }
    }

    vec4 worldPos = matModel * vec4(pos, 1.0);
    vec3 worldNorm = normalize(mat3(matNormal) * vertexNormal);
    fragWorldPos = worldPos.xyz;
    fragNormal = worldNorm;

    if (uPassMode == 0 || uPassMode == 4) {
        // Authentic RuneTek Gouraud lighting tuned slightly moodier for crisp MOBA readability
        vec3 L = normalize(uLightDir);
        float ndl = dot(worldNorm, L);
        float lightFactor = clamp(0.54 + ndl * 0.44, 0.24, 1.04);
        float hemi = mix(0.82, 1.02, clamp(worldNorm.y * 0.5 + 0.5, 0.0, 1.0));
        vec3 litRgb = vertexColor.rgb * lightFactor * hemi;
        fragGouraudColor = vec4(litRgb, vertexColor.a);
    } else {
        fragGouraudColor = vertexColor;
    }

    gl_Position = mvp * vec4(pos, 1.0);
}
"#;

const OSRS_FS: &str = r#"#version 330

in vec3 fragWorldPos;
in vec3 fragNormal;
in vec4 fragGouraudColor;

uniform vec3 uViewPos;
uniform vec4 uTint;
uniform float uHitFlash;
uniform float uTime;
uniform int uPassMode; // 0=osrs_gouraud, 1=shadow, 2=water, 3=flame, 4=bush
uniform int uTorchCount;
uniform vec3 uTorchPos[12];

// Fog of War hooks (inactive until Stage 4 team vision feeds uFogTex)
uniform int uFogEnabled;
uniform sampler2D uFogTex;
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
    float vis = texture(uFogTex, clamp(uv, 0.0, 1.0)).r;
    float lum = dot(color, vec3(0.299, 0.587, 0.114));
    vec3 shrouded = mix(color, vec3(lum) * vec3(0.55, 0.65, 0.85), 0.65) * 0.36;
    return mix(shrouded, color, smoothstep(0.15, 0.85, vis));
}

void main() {
    // Pass 1: Single-tone crisp dark planar shadow (stencil ensures exact single-layer alpha!)
    if (uPassMode == 1) {
        finalColor = vec4(0.05, 0.06, 0.09, 0.38 * uTint.a);
        return;
    }

    // Pass 5: Crisp subtle LoL-style hover/target silhouette rim
    if (uPassMode == 5) {
        finalColor = uTint;
        return;
    }

    // Pass 3: Emissive brazier flames
    if (uPassMode == 3) {
        float pulse = 0.92 + 0.12 * sin(uTime * 11.0 + fragWorldPos.x * 2.0 + fragWorldPos.z * 2.0);
        finalColor = vec4(fragGouraudColor.rgb * uTint.rgb * pulse, fragGouraudColor.a * uTint.a);
        return;
    }

    vec3 fogCol = vec3(0.32, 0.40, 0.49);

    // Pass 2: Stylized OSRS HD river water (deeper moody teal-blue)
    if (uPassMode == 2) {
        float r1 = sin(fragWorldPos.x * 0.85 + fragWorldPos.z * 0.55 + uTime * 2.1);
        float r2 = cos(fragWorldPos.x * 0.50 - fragWorldPos.z * 0.90 - uTime * 1.6);
        float ripple = (r1 + r2) * 0.5;

        vec3 deepWater = vec3(0.09, 0.21, 0.30);
        vec3 shallowWater = vec3(0.15, 0.33, 0.42);
        vec3 waterCol = mix(deepWater, shallowWater, clamp(ripple * 0.5 + 0.5, 0.0, 1.0));
        float glint = smoothstep(0.72, 0.96, ripple);
        waterCol += vec3(0.20, 0.28, 0.33) * glint;
        waterCol = applyFogOfWar(waterCol, fragWorldPos);

        float camDist = length(uViewPos - fragWorldPos);
        float fog = smoothstep(54.0, 125.0, camDist) * 0.76;
        finalColor = vec4(mix(waterCol, fogCol, fog), 0.94);
        return;
    }

    // Pass 0 & 4: Pure OSRS Gouraud + subtle warm brazier glow
    vec3 lit = fragGouraudColor.rgb * uTint.rgb;

    vec3 N = normalize(fragNormal);
    vec3 torchLight = vec3(0.0);
    for (int i = 0; i < uTorchCount; i++) {
        vec3 toLight = uTorchPos[i] - fragWorldPos;
        float distSq = dot(toLight, toLight);
        if (distSq < 95.0) {
            float dist = sqrt(distSq);
            float atten = 1.0 / (1.0 + 0.13 * dist + 0.055 * distSq);
            float flicker = 0.92 + 0.08 * sin(uTime * 8.5 + float(i) * 2.3);
            float tNdl = max(dot(N, toLight / max(dist, 0.01)), 0.18);
            torchLight += vec3(1.05, 0.56, 0.20) * atten * tNdl * flicker * 0.62;
        }
    }
    lit += fragGouraudColor.rgb * torchLight;

    // Hit flash (for Stage 2 combat feedback)
    lit = mix(lit, vec3(1.0, 0.98, 0.90), clamp(uHitFlash, 0.0, 1.0));

    // Fog of War integration (active once team vision map is bound)
    lit = applyFogOfWar(lit, fragWorldPos);

    // Distance atmospheric horizon mist
    float camDist = length(uViewPos - fragWorldPos);
    float fog = smoothstep(56.0, 128.0, camDist) * 0.76;
    lit = mix(lit, fogCol, fog);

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
    loc_pass_mode: c_int,
    loc_outline_width: c_int,
    loc_torch_count: c_int,
    loc_torch_pos: c_int,
    loc_fog_enabled: c_int,
    loc_map_bounds: c_int,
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
            loc_pass_mode: loc("uPassMode"),
            loc_outline_width: loc("uOutlineWidth"),
            loc_torch_count: loc("uTorchCount"),
            loc_torch_pos: loc("uTorchPos"),
            loc_fog_enabled: loc("uFogEnabled"),
            loc_map_bounds: loc("uMapBounds"),
        };

        let sun = SUN_DIR.normalize();
        ws.set_light_dir(Vector3::new(sun.x, sun.y, sun.z));
        ws.set_tint([1.0, 1.0, 1.0, 1.0]);
        ws.set_hit_flash(0.0);
        ws.set_pass_mode(PASS_NORMAL);
        ws.set_outline_width(0.042);
        ws.set_torches(&[]);
        ws.set_fog_of_war_enabled(false);
        ws.set_map_bounds([-64.0, -64.0, 1.0 / 128.0, 1.0 / 128.0]);
        ws
    }

    pub fn set_frame_uniforms(&self, view_pos: Vector3, time: f32) {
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
        }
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

    pub fn set_pass_mode(&self, mode: i32) {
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

    pub fn set_outline_width(&self, width: f32) {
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

    pub fn set_fog_of_war_enabled(&self, enabled: bool) {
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

    pub fn set_tint(&self, rgba: [f32; 4]) {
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

    pub fn set_hit_flash(&self, flash: f32) {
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
