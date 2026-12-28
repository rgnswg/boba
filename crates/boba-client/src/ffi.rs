//! Direct, zero-overhead FFI bindings to Raylib 6.0 and rlgl.

#![allow(dead_code)]

use std::ffi::{CString, c_char, c_int, c_uchar, c_uint, c_ushort, c_void};

// ---- Config Flags ----
pub const FLAG_VSYNC_HINT: u32 = 0x0000_0040;
pub const FLAG_WINDOW_RESIZABLE: u32 = 0x0000_0004;
pub const FLAG_MSAA_4X_HINT: u32 = 0x0000_0020;
pub const FLAG_WINDOW_HIGHDPI: u32 = 0x0000_2000;

// ---- Log Levels ----
pub const LOG_WARNING: c_int = 4;

// ---- Projections ----
pub const CAMERA_PERSPECTIVE: c_int = 0;
pub const CAMERA_ORTHOGRAPHIC: c_int = 1;

// ---- Texture Filters & Wraps ----
pub const TEXTURE_FILTER_BILINEAR: c_int = 1;
pub const TEXTURE_FILTER_TRILINEAR: c_int = 2;
pub const TEXTURE_WRAP_CLAMP: c_int = 1;

// ---- Shader Uniform Types ----
pub const SHADER_UNIFORM_FLOAT: c_int = 0;
pub const SHADER_UNIFORM_VEC2: c_int = 1;
pub const SHADER_UNIFORM_VEC3: c_int = 2;
pub const SHADER_UNIFORM_VEC4: c_int = 3;
pub const SHADER_UNIFORM_INT: c_int = 4;

// ---- rlgl Primitives ----
pub const RL_LINES: c_int = 0x0001;
pub const RL_TRIANGLES: c_int = 0x0004;
pub const RL_QUADS: c_int = 0x0007;

// ---- Keys ----
pub const KEY_NULL: c_int = 0;
pub const KEY_SPACE: c_int = 32;
pub const KEY_ZERO: c_int = 48;
pub const KEY_ONE: c_int = 49;
pub const KEY_TWO: c_int = 50;
pub const KEY_THREE: c_int = 51;
pub const KEY_FOUR: c_int = 52;
pub const KEY_FIVE: c_int = 53;
pub const KEY_SIX: c_int = 54;
pub const KEY_SEVEN: c_int = 55;
pub const KEY_EIGHT: c_int = 56;
pub const KEY_NINE: c_int = 57;
pub const KEY_A: c_int = 65;
pub const KEY_C: c_int = 67;
pub const KEY_E: c_int = 69;
pub const KEY_G: c_int = 71;
pub const KEY_Q: c_int = 81;
pub const KEY_R: c_int = 82;
pub const KEY_S: c_int = 83;
pub const KEY_V: c_int = 86;
pub const KEY_W: c_int = 87;
pub const KEY_X: c_int = 88;
pub const KEY_Y: c_int = 89;
pub const KEY_GRAVE: c_int = 96;
pub const KEY_ESCAPE: c_int = 256;
pub const KEY_ENTER: c_int = 257;
pub const KEY_TAB: c_int = 258;
pub const KEY_BACKSPACE: c_int = 259;
pub const KEY_INSERT: c_int = 260;
pub const KEY_DELETE: c_int = 261;
pub const KEY_RIGHT: c_int = 262;
pub const KEY_LEFT: c_int = 263;
pub const KEY_DOWN: c_int = 264;
pub const KEY_UP: c_int = 265;
pub const KEY_HOME: c_int = 268;
pub const KEY_END: c_int = 269;
pub const KEY_F2: c_int = 291;
pub const KEY_F3: c_int = 292;
pub const KEY_F4: c_int = 293;
pub const KEY_F11: c_int = 300;
pub const KEY_LEFT_SHIFT: c_int = 340;
pub const KEY_LEFT_CONTROL: c_int = 341;
pub const KEY_LEFT_ALT: c_int = 342;
pub const KEY_LEFT_SUPER: c_int = 343;
pub const KEY_RIGHT_SHIFT: c_int = 344;
pub const KEY_RIGHT_CONTROL: c_int = 345;
pub const KEY_RIGHT_ALT: c_int = 346;

// ---- Mouse ----
pub const MOUSE_BUTTON_LEFT: c_int = 0;
pub const MOUSE_BUTTON_RIGHT: c_int = 1;
pub const MOUSE_BUTTON_MIDDLE: c_int = 2;

pub const MOUSE_CURSOR_DEFAULT: c_int = 0;
pub const MOUSE_CURSOR_CROSSHAIR: c_int = 3;
pub const MOUSE_CURSOR_POINTING_HAND: c_int = 4;

// ---- Core Structs (exact Raylib 6.0 ABI) ----

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Vector2 {
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vector3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Vector4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

/// Raylib 4x4 Matrix (stored in row-major field order as expected by `DrawMesh`,
/// which internally transposes to OpenGL column-major when uploading to shader).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Matrix {
    pub m0: f32,
    pub m4: f32,
    pub m8: f32,
    pub m12: f32,
    pub m1: f32,
    pub m5: f32,
    pub m9: f32,
    pub m13: f32,
    pub m2: f32,
    pub m6: f32,
    pub m10: f32,
    pub m14: f32,
    pub m3: f32,
    pub m7: f32,
    pub m11: f32,
    pub m15: f32,
}

impl Matrix {
    pub const IDENTITY: Self = Self {
        m0: 1.0, m4: 0.0, m8: 0.0, m12: 0.0,
        m1: 0.0, m5: 1.0, m9: 0.0, m13: 0.0,
        m2: 0.0, m6: 0.0, m10: 1.0, m14: 0.0,
        m3: 0.0, m7: 0.0, m11: 0.0, m15: 1.0,
    };

    /// Converts a `glam::Mat4` directly into Raylib's `Matrix` layout.
    #[inline]
    pub fn from_glam(m: glam::Mat4) -> Self {
        let c = m.to_cols_array_2d();
        // c[col][row]: m0=c[0][0], m4=c[1][0], m8=c[2][0], m12=c[3][0], ...
        Self {
            m0: c[0][0],  m4: c[1][0],  m8: c[2][0],  m12: c[3][0],
            m1: c[0][1],  m5: c[1][1],  m9: c[2][1],  m13: c[3][1],
            m2: c[0][2],  m6: c[1][2],  m10: c[2][2], m14: c[3][2],
            m3: c[0][3],  m7: c[1][3],  m11: c[2][3], m15: c[3][3],
        }
    }

    pub fn from_srt(pos: Vector3, yaw_rad: f32, scale: Vector3) -> Self {
        let mat = glam::Mat4::from_translation(glam::Vec3::new(pos.x, pos.y, pos.z))
            * glam::Mat4::from_rotation_y(yaw_rad)
            * glam::Mat4::from_scale(glam::Vec3::new(scale.x, scale.y, scale.z));
        Self::from_glam(mat)
    }

    /// Builds a planar shadow projection matrix onto horizontal plane `y = plane_y`
    /// along sun direction `light_dir` (pointing toward the sun, with `light_dir.y > 0`).
    pub fn planar_shadow_glam(plane_y: f32, light_dir: glam::Vec3) -> glam::Mat4 {
        let ly = light_dir.y.max(0.25);
        let sx = -light_dir.x / ly;
        let sz = -light_dir.z / ly;
        // Maps (x, y, z) -> (x + sx*(y - plane_y), plane_y, z + sz*(y - plane_y))
        glam::Mat4::from_cols_array_2d(&[
            [1.0, 0.0, 0.0, 0.0],
            [sx, 0.0, sz, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [-sx * plane_y, plane_y, -sz * plane_y, 1.0],
        ])
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const BLACK: Self = Self::rgb(0, 0, 0);
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Rectangle {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Texture2D {
    pub id: c_uint,
    pub width: c_int,
    pub height: c_int,
    pub mipmaps: c_int,
    pub format: c_int,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct RenderTexture2D {
    pub id: c_uint,
    pub texture: Texture2D,
    pub depth: Texture2D,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Image {
    pub data: *mut c_void,
    pub width: c_int,
    pub height: c_int,
    pub mipmaps: c_int,
    pub format: c_int,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct GlyphInfo {
    pub value: c_int,
    pub offset_x: c_int,
    pub offset_y: c_int,
    pub advance_x: c_int,
    pub image: Image,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Font {
    pub base_size: c_int,
    pub glyph_count: c_int,
    pub glyph_padding: c_int,
    pub texture: Texture2D,
    pub recs: *mut Rectangle,
    pub glyphs: *mut GlyphInfo,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Camera3D {
    pub position: Vector3,
    pub target: Vector3,
    pub up: Vector3,
    pub fovy: f32,
    pub projection: c_int,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Ray {
    pub position: Vector3,
    pub direction: Vector3,
}

#[cfg(raylib_mesh_v6)]
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Mesh {
    pub vertex_count: c_int,
    pub triangle_count: c_int,
    pub vertices: *mut f32,
    pub texcoords: *mut f32,
    pub texcoords2: *mut f32,
    pub normals: *mut f32,
    pub tangents: *mut f32,
    pub colors: *mut c_uchar,
    pub indices: *mut c_ushort,
    pub bone_count: c_int,
    pub bone_indices: *mut c_uchar,
    pub bone_weights: *mut f32,
    pub anim_vertices: *mut f32,
    pub anim_normals: *mut f32,
    pub vao_id: c_uint,
    pub vbo_id: *mut c_uint,
}

#[cfg(raylib_mesh_v55)]
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Mesh {
    pub vertex_count: c_int,
    pub triangle_count: c_int,
    pub vertices: *mut f32,
    pub texcoords: *mut f32,
    pub texcoords2: *mut f32,
    pub normals: *mut f32,
    pub tangents: *mut f32,
    pub colors: *mut c_uchar,
    pub indices: *mut c_ushort,
    pub anim_vertices: *mut f32,
    pub anim_normals: *mut f32,
    pub bone_ids: *mut c_uchar,
    pub bone_weights: *mut f32,
    pub bone_matrices: *mut Matrix,
    pub bone_count: c_int,
    pub vao_id: c_uint,
    pub vbo_id: *mut c_uint,
}

#[cfg(not(any(raylib_mesh_v6, raylib_mesh_v55)))]
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Mesh {
    pub vertex_count: c_int,
    pub triangle_count: c_int,
    pub vertices: *mut f32,
    pub texcoords: *mut f32,
    pub texcoords2: *mut f32,
    pub normals: *mut f32,
    pub tangents: *mut f32,
    pub colors: *mut c_uchar,
    pub indices: *mut c_ushort,
    pub anim_vertices: *mut f32,
    pub anim_normals: *mut f32,
    pub bone_ids: *mut c_uchar,
    pub bone_weights: *mut f32,
    pub vao_id: c_uint,
    pub vbo_id: *mut c_uint,
}

impl Default for Mesh {
    fn default() -> Self {
        unsafe { std::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Shader {
    pub id: c_uint,
    pub locs: *mut c_int,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct MaterialMap {
    pub texture: Texture2D,
    pub color: Color,
    pub value: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Material {
    pub shader: Shader,
    pub maps: *mut MaterialMap,
    pub params: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Transform {
    pub translation: Vector3,
    pub rotation: Vector4,
    pub scale: Vector3,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct BoneInfo {
    pub name: [c_char; 32],
    pub parent: c_int,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct ModelSkeleton {
    pub bone_count: c_int,
    pub bones: *mut BoneInfo,
    pub bind_pose: *mut Transform,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Wave {
    pub frame_count: c_uint,
    pub sample_rate: c_uint,
    pub sample_size: c_uint,
    pub channels: c_uint,
    pub data: *mut c_void,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct AudioStream {
    pub buffer: *mut c_void,
    pub processor: *mut c_void,
    pub sample_rate: c_uint,
    pub sample_size: c_uint,
    pub channels: c_uint,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Sound {
    pub stream: AudioStream,
    pub frame_count: c_uint,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Model {
    pub transform: Matrix,
    pub mesh_count: c_int,
    pub material_count: c_int,
    pub meshes: *mut Mesh,
    pub materials: *mut Material,
    pub mesh_material: *mut c_int,
    pub skeleton: ModelSkeleton,
    pub current_pose: *mut Transform,
    pub bone_matrices: *mut Matrix,
}

unsafe extern "C" {
    pub fn SetConfigFlags(flags: c_uint);
    pub fn SetTraceLogLevel(log_level: c_int);
    pub fn InitWindow(width: c_int, height: c_int, title: *const c_char);
    pub fn CloseWindow();
    pub fn WindowShouldClose() -> bool;
    pub fn IsWindowFocused() -> bool;
    pub fn ToggleBorderlessWindowed();
    pub fn SetTargetFPS(fps: c_int);
    pub fn SetWindowState(flags: c_uint);
    pub fn SetWindowSize(width: c_int, height: c_int);
    pub fn ClearWindowState(flags: c_uint);
    pub fn IsWindowState(flag: c_uint) -> bool;
    pub fn GetScreenWidth() -> c_int;
    pub fn GetScreenHeight() -> c_int;
    pub fn GetRenderWidth() -> c_int;
    pub fn GetRenderHeight() -> c_int;
    pub fn SetExitKey(key: c_int);

    pub fn GetFrameTime() -> f32;
    pub fn GetTime() -> f64;
    pub fn GetFPS() -> c_int;
    pub fn TakeScreenshot(file_name: *const c_char);
    pub fn MemAlloc(size: c_uint) -> *mut c_void;

    pub fn BeginDrawing();
    pub fn EndDrawing();
    pub fn BeginTextureMode(target: RenderTexture2D);
    pub fn EndTextureMode();
    pub fn ClearBackground(color: Color);
    pub fn BeginMode3D(camera: Camera3D);
    pub fn EndMode3D();
    pub fn LoadRenderTexture(width: c_int, height: c_int) -> RenderTexture2D;
    pub fn UnloadRenderTexture(target: RenderTexture2D);
    pub fn GenTextureMipmaps(texture: *mut Texture2D);

    pub fn LoadShaderFromMemory(vs_code: *const c_char, fs_code: *const c_char) -> Shader;
    pub fn GetShaderLocation(shader: Shader, uniform_name: *const c_char) -> c_int;
    pub fn SetShaderValue(shader: Shader, loc_index: c_int, value: *const c_void, uniform_type: c_int);
    pub fn SetShaderValueV(
        shader: Shader,
        loc_index: c_int,
        value: *const c_void,
        uniform_type: c_int,
        count: c_int,
    );
    pub fn SetShaderValueTexture(shader: Shader, loc_index: c_int, texture: Texture2D);
    pub fn UnloadShader(shader: Shader);

    pub fn GenImageColor(width: c_int, height: c_int, color: Color) -> Image;
    pub fn UnloadImage(image: Image);
    pub fn LoadTextureFromImage(image: Image) -> Texture2D;
    pub fn UpdateTexture(texture: Texture2D, pixels: *const c_void);
    pub fn DrawTexturePro(
        texture: Texture2D,
        source: Rectangle,
        dest: Rectangle,
        origin: Vector2,
        rotation: f32,
        tint: Color,
    );
    pub fn UnloadTexture(texture: Texture2D);
    pub fn SetTextureWrap(texture: Texture2D, wrap: c_int);

    #[cfg_attr(raylib_legacy_mouse_ray, link_name = "GetMouseRay")]
    pub fn GetScreenToWorldRay(position: Vector2, camera: Camera3D) -> Ray;
    pub fn GetWorldToScreen(position: Vector3, camera: Camera3D) -> Vector2;

    pub fn IsKeyPressed(key: c_int) -> bool;
    pub fn IsKeyDown(key: c_int) -> bool;
    pub fn IsKeyReleased(key: c_int) -> bool;
    pub fn GetKeyPressed() -> c_int;
    pub fn GetCharPressed() -> c_int;
    pub fn GetClipboardText() -> *const c_char;
    pub fn SetClipboardText(text: *const c_char);
    pub fn IsMouseButtonPressed(button: c_int) -> bool;
    pub fn IsMouseButtonDown(button: c_int) -> bool;
    pub fn IsMouseButtonReleased(button: c_int) -> bool;
    pub fn GetMousePosition() -> Vector2;
    pub fn GetMouseWheelMove() -> f32;
    pub fn SetMouseCursor(cursor: c_int);
    pub fn HideCursor();
    pub fn ShowCursor();
    /// Captures the pointer (GLFW_CURSOR_DISABLED): it can no longer leave the
    /// window and `GetMousePosition` becomes a virtual, unbounded position.
    pub fn DisableCursor();
    pub fn EnableCursor();
    pub fn SetMousePosition(x: c_int, y: c_int);
    pub fn IsCursorOnScreen() -> bool;

    pub fn UploadMesh(mesh: *mut Mesh, dynamic: bool);
    pub fn UnloadMesh(mesh: Mesh);
    pub fn DrawMesh(mesh: Mesh, material: Material, transform: Matrix);
    pub fn LoadMaterialDefault() -> Material;
    pub fn UnloadMaterial(material: Material);

    pub fn DrawLine3D(start_pos: Vector3, end_pos: Vector3, color: Color);
    pub fn DrawRectangle(x: c_int, y: c_int, width: c_int, height: c_int, color: Color);
    pub fn DrawRectangleLines(x: c_int, y: c_int, width: c_int, height: c_int, color: Color);
    pub fn DrawLineEx(start_pos: Vector2, end_pos: Vector2, thick: f32, color: Color);
    pub fn DrawCircle(center_x: c_int, center_y: c_int, radius: f32, color: Color);
    pub fn DrawCircleLines(center_x: c_int, center_y: c_int, radius: f32, color: Color);
    pub fn DrawTriangle(v1: Vector2, v2: Vector2, v3: Vector2, color: Color);
    pub fn LoadFontFromMemory(
        file_type: *const c_char,
        file_data: *const c_uchar,
        data_size: c_int,
        font_size: c_int,
        codepoints: *const c_int,
        codepoint_count: c_int,
    ) -> Font;
    pub fn UnloadFont(font: Font);
    pub fn SetTextureFilter(texture: Texture2D, filter: c_int);
    pub fn DrawTextEx(
        font: Font,
        text: *const c_char,
        position: Vector2,
        font_size: f32,
        spacing: f32,
        tint: Color,
    );
    pub fn MeasureTextEx(font: Font, text: *const c_char, font_size: f32, spacing: f32) -> Vector2;

    pub fn rlBegin(mode: c_int);
    pub fn rlEnd();
    pub fn rlVertex3f(x: f32, y: f32, z: f32);
    pub fn rlColor4ub(r: u8, g: u8, b: u8, a: u8);
    pub fn rlDisableBackfaceCulling();
    pub fn rlEnableBackfaceCulling();
    pub fn rlDisableDepthMask();
    pub fn rlEnableDepthMask();
    pub fn rlDrawRenderBatchActive();
    pub fn rlViewport(x: c_int, y: c_int, width: c_int, height: c_int);
    pub fn rlSetFramebufferWidth(width: c_int);
    pub fn rlSetFramebufferHeight(height: c_int);
    pub fn rlEnableShader(id: c_uint);
    pub fn rlSetUniformMatrices(loc_index: c_int, mat: *const Matrix, count: c_int);

    // Raylib built-in raudio (miniaudio) — zero external DLLs on Windows/macOS/Linux
    pub fn InitAudioDevice();
    pub fn CloseAudioDevice();
    pub fn IsAudioDeviceReady() -> bool;
    pub fn SetMasterVolume(volume: f32);
    pub fn LoadSoundFromWave(wave: Wave) -> Sound;
    pub fn LoadSoundAlias(source: Sound) -> Sound;
    pub fn UnloadSound(sound: Sound);
    pub fn UnloadSoundAlias(alias: Sound);
    pub fn PlaySound(sound: Sound);
    pub fn StopSound(sound: Sound);
    pub fn IsSoundPlaying(sound: Sound) -> bool;
    pub fn SetSoundVolume(sound: Sound, volume: f32);
    pub fn SetSoundPitch(sound: Sound, pitch: f32);
    pub fn SetSoundPan(sound: Sound, pan: f32);
}

// OpenGL 1.1 core functions use `extern "system"` (stdcall on Win32 / Win64 ABI, C ABI on macOS/Linux)
unsafe extern "system" {
    pub fn glEnable(cap: c_uint);
    pub fn glDisable(cap: c_uint);
    pub fn glClear(mask: c_uint);
    pub fn glClearStencil(s: c_int);
    pub fn glStencilFunc(func: c_uint, ref_val: c_int, mask: c_uint);
    pub fn glStencilOp(sfail: c_uint, dpfail: c_uint, dppass: c_uint);
    pub fn glCullFace(mode: c_uint);
}

const GL_STENCIL_TEST: c_uint = 0x0B90;
const GL_STENCIL_BUFFER_BIT: c_uint = 0x0000_0400;
const GL_EQUAL: c_uint = 0x0202;
const GL_NOTEQUAL: c_uint = 0x0205;
const GL_ALWAYS: c_uint = 0x0207;
const GL_KEEP: c_uint = 0x1E00;
const GL_REPLACE: c_uint = 0x1E01;
const GL_INCR: c_uint = 0x1E02;
const GL_BACK: c_uint = 0x0405;

/// Demoscene zero-mid-frame-clear stencil initializer: called ONCE right after `ClearBackground`
/// (before any draw calls, so Apple Silicon M1 TBDR merges it into the single Render Pass LoadAction::Clear!).
/// ID 0 = background, ID 1 = planar shadow pass, IDs 2..250 = per-unit outline masks.
static NEXT_OUTLINE_ID: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(2);

pub fn reset_frame_stencil_ids() {
    NEXT_OUTLINE_ID.store(2, std::sync::atomic::Ordering::Relaxed);
    unsafe {
        glClearStencil(0);
        glClear(GL_STENCIL_BUFFER_BIT);
    }
}

/// Begins a stencil-masked planar shadow pass using the free start-of-frame stencil clear (value 0 -> 1).
pub fn begin_flat_shadow_pass() {
    unsafe {
        rlDrawRenderBatchActive();
        glEnable(GL_STENCIL_TEST);
        glStencilFunc(GL_EQUAL, 0, 0xFF);
        glStencilOp(GL_KEEP, GL_KEEP, GL_INCR);
        rlDisableDepthMask();
    }
}

pub fn end_flat_shadow_pass() {
    unsafe {
        rlDrawRenderBatchActive();
        rlEnableDepthMask();
        glDisable(GL_STENCIL_TEST);
    }
}

/// Allocates a unique stencil ref (2..250) and marks all visible pixels of an outlined unit WITHOUT clearing stencil!
pub fn begin_outline_mask_write() -> c_int {
    let ref_id = NEXT_OUTLINE_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let clamped = if ref_id >= 250 { 250 } else { ref_id };
    unsafe {
        rlDrawRenderBatchActive();
        glEnable(GL_STENCIL_TEST);
        glStencilFunc(GL_ALWAYS, clamped, 0xFF);
        glStencilOp(GL_KEEP, GL_KEEP, GL_REPLACE);
    }
    clamped
}

/// Switches stencil to draw ONLY pixels OUTSIDE the unit's full silhouette (`stencil != ref_id`).
pub fn begin_outline_exterior_draw(ref_id: c_int) {
    unsafe {
        rlDrawRenderBatchActive();
        glStencilFunc(GL_NOTEQUAL, ref_id, 0xFF);
        glStencilOp(GL_KEEP, GL_KEEP, GL_KEEP);
        rlDisableDepthMask();
    }
}

pub fn end_outline_stencil() {
    unsafe {
        rlDrawRenderBatchActive();
        rlEnableDepthMask();
        glDisable(GL_STENCIL_TEST);
        glCullFace(GL_BACK);
    }
}

const FONT_BOLD_TTF: &[u8] = include_bytes!("../assets/fonts/AlegreyaSans-Bold.ttf");
const FONT_MEDIUM_TTF: &[u8] = include_bytes!("../assets/fonts/AlegreyaSans-Medium.ttf");

/// Triple-resolution TrueType UI fonts (20px / 36px / 64px) with mipmaps + trilinear filtering
/// so 12-18px labels, 20-32px headers and 36-56px titles are always near 1:1 native sharpness!
pub struct UiFonts {
    pub bold_xs: Font,
    pub medium_xs: Font,
    pub bold_sm: Font,
    pub medium_sm: Font,
    pub bold_lg: Font,
    pub medium_lg: Font,
}

impl UiFonts {
    pub fn load() -> Self {
        // ASCII + Latin-1 + Latin Extended-A (supports EN, ES, PT-BR, FR, DE, PL, etc.)
        // Omit archaic 0x0149 / 0x017F absent from Alegreya Sans so startup logs 0 font warnings.
        let mut codepoints: Vec<c_int> = (32..=126)
            .chain(160..=383)
            .filter(|&cp| cp != 0x0149 && cp != 0x017F)
            .collect();
        codepoints.push(0x2013);
        codepoints.push(0x2014);
        codepoints.push(0x2022);
        let ext = CString::new(".ttf").unwrap();

        let load_one = |bytes: &[u8], px: c_int| unsafe {
            let mut font = LoadFontFromMemory(
                ext.as_ptr(),
                bytes.as_ptr(),
                bytes.len() as c_int,
                px,
                codepoints.as_ptr(),
                codepoints.len() as c_int,
            );
            GenTextureMipmaps(&mut font.texture);
            SetTextureFilter(font.texture, TEXTURE_FILTER_TRILINEAR);
            font
        };

        Self {
            bold_xs: load_one(FONT_BOLD_TTF, 20),
            medium_xs: load_one(FONT_MEDIUM_TTF, 20),
            bold_sm: load_one(FONT_BOLD_TTF, 36),
            medium_sm: load_one(FONT_MEDIUM_TTF, 36),
            bold_lg: load_one(FONT_BOLD_TTF, 64),
            medium_lg: load_one(FONT_MEDIUM_TTF, 64),
        }
    }

    #[inline]
    fn pick_bold(&self, size: f32) -> Font {
        if size <= 19.0 {
            self.bold_xs
        } else if size <= 34.0 {
            self.bold_sm
        } else {
            self.bold_lg
        }
    }

    #[inline]
    fn pick_medium(&self, size: f32) -> Font {
        if size <= 19.0 {
            self.medium_xs
        } else if size <= 34.0 {
            self.medium_sm
        } else {
            self.medium_lg
        }
    }

    pub fn draw_bold(&self, text: &str, x: f32, y: f32, size: f32, color: Color) {
        draw_font_shadowed(self.pick_bold(size), text, x, y, size, 0.5, color);
    }

    pub fn draw_medium(&self, text: &str, x: f32, y: f32, size: f32, color: Color) {
        draw_font_shadowed(self.pick_medium(size), text, x, y, size, 0.4, color);
    }

    pub fn measure_bold(&self, text: &str, size: f32) -> f32 {
        measure_font(self.pick_bold(size), text, size, 0.5)
    }

    pub fn measure_medium(&self, text: &str, size: f32) -> f32 {
        measure_font(self.pick_medium(size), text, size, 0.4)
    }
}

impl Drop for UiFonts {
    fn drop(&mut self) {
        unsafe {
            UnloadFont(self.bold_xs);
            UnloadFont(self.medium_xs);
            UnloadFont(self.bold_sm);
            UnloadFont(self.medium_sm);
            UnloadFont(self.bold_lg);
            UnloadFont(self.medium_lg);
        }
    }
}

/// Zero-allocation stack C-string helper for Raylib text rendering/measurement (384 B stack buffer).
#[inline]
pub fn with_stack_cstr<R>(text: &str, f: impl FnOnce(*const c_char) -> R) -> R {
    let bytes = text.as_bytes();
    if bytes.len() < 384 && !bytes.contains(&0) {
        let mut buf = [0u8; 384];
        buf[..bytes.len()].copy_from_slice(bytes);
        buf[bytes.len()] = 0;
        f(buf.as_ptr() as *const c_char)
    } else if let Ok(cs) = CString::new(text) {
        f(cs.as_ptr())
    } else {
        f(b"\0".as_ptr() as *const c_char)
    }
}

fn draw_font_shadowed(font: Font, text: &str, x: f32, y: f32, size: f32, spacing: f32, color: Color) {
    with_stack_cstr(text, |ptr| {
        let sx = x.round();
        let sy = y.round();
        unsafe {
            DrawTextEx(
                font,
                ptr,
                Vector2 { x: sx + 1.0, y: sy + 1.0 },
                size,
                spacing,
                Color::rgba(0, 0, 0, 215),
            );
            DrawTextEx(
                font,
                ptr,
                Vector2 { x: sx, y: sy },
                size,
                spacing,
                color,
            );
        }
    });
}

fn measure_font(font: Font, text: &str, size: f32, spacing: f32) -> f32 {
    with_stack_cstr(text, |ptr| unsafe {
        MeasureTextEx(font, ptr, size, spacing).x
    })
}
