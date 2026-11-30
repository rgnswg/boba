use crate::ffi::{
    CAMERA_PERSPECTIVE, Camera3D, GetMousePosition, GetMouseWheelMove, GetScreenHeight,
    GetScreenToWorldRay, GetScreenWidth, IsKeyDown, IsKeyPressed, IsMouseButtonDown, KEY_DOWN,
    KEY_LEFT, KEY_RIGHT, KEY_UP, MOUSE_BUTTON_MIDDLE, Vector2, Vector3,
};
use crate::settings::KeyBindings;
use glam::Vec2;

pub struct MobaCamera {
    pub target: Vec2,
    pub distance: f32,
    pub pitch_deg: f32,
    pub locked: bool,
    last_mouse: Vector2,
    dragging: bool,
}

impl MobaCamera {
    pub fn new(initial_target: Vec2) -> Self {
        Self {
            target: initial_target,
            distance: 27.0,
            pitch_deg: 52.0,
            locked: true,
            last_mouse: Vector2::default(),
            dragging: false,
        }
    }

    pub fn update(&mut self, dt: f32, follow_target: Vec2, keys: &KeyBindings, force_free: bool) {
        unsafe {
            if keys.toggle_camera_lock != 0 && IsKeyPressed(keys.toggle_camera_lock) {
                self.locked = !self.locked;
            }

            // Smooth zoom with mouse wheel
            let wheel = GetMouseWheelMove();
            if wheel.abs() > 0.001 {
                self.distance = (self.distance - wheel * 2.4).clamp(16.0, 44.0);
            }

            let mouse = GetMousePosition();
            let sw = GetScreenWidth() as f32;
            let sh = GetScreenHeight() as f32;

            // Camera looks diagonally from (+X, +Y, -Z) toward (-X, 0, +Z) or classic LoL south-to-north
            // Let's use classic LoL/WC3 orientation: camera sits in (-X*0.2, +Y, +Z) looking toward -Z
            // Actually our bridge runs Blue(-X,-Z) -> Red(+X,+Z)!
            // Putting camera at (+offset_x_neg? Wait):
            // We want Blue Base (-46, -46) at BOTTOM-LEFT of screen and Red Base (+46, +46) at TOP-RIGHT!
            // Screen-right = cross(forward, up).
            // If camera is at target + (-cam_d, cam_h, +cam_d), then forward = (+1, -h, -1)...
            // Let's check exact cross product:
            // Suppose cam_offset = (0, H, +D_z) => forward = (0, -H, -D_z).
            // right = forward x (0,1,0) = (+D_z, 0, 0) => +X is RIGHT!
            // screen_up_on_ground = -Z => -Z is UP, +Z is DOWN!
            // Wait: if Blue is (-46, -46) and we want Blue at BOTTOM-LEFT, we want:
            //   -X = LEFT, +X = RIGHT
            //   -Z = DOWN, +Z = UP  => camera should look toward +Z, so camera is at (0, H, -D_z)?
            // Wait: if forward = (0, -H, +D_z), right = forward x up = (-D_z, 0, 0) -> -X is right!
            // Let's check: with offset = (0, +H, +D) looking toward -Z:
            //   right = +X, up_screen = -Z.
            //   So Blue at (-46, +46) would be bottom-left, Red at (+46, -46) would be top-right.
            //   Wait! In our map.rs, Blue is (-46, -46) and Red is (+46, +46).
            //   If camera sits at offset = (-0.707*D, +H, +0.707*D):
            //   forward_xz = (+1, -1) -> up_screen is (+X, -Z), right_screen = (+1, +1) -> Blue (-,-) is LEFT, Red (+,+) is RIGHT!
            //   Even better: if offset = (-0.32*D, +H, +0.95*D), forward_xz = (+0.32, -0.95),
            //   right = (+0.95, +0.32), up = (+0.32, -0.95).
            //   Let's check dot products for Red(+1,+1) vs Blue(-1,-1) with offset = (0.30*D, +H, -0.95*D)?
            //   Wait: let's solve cleanly for Blue(-1,-1) = bottom-left, Red(+1,+1) = top-right!
            //   We want: right_xz . (+1,+1) > 0 AND forward_xz . (+1,+1) > 0.
            //   Since right_xz = (-forward_z, forward_x) (Wait: (fx, 0, fz) x (0, 1, 0) = (-fz, 0, fx)):
            //   Check: forward=(0,0,-1) => right=(+1,0,0). Yes! right_xz = (-fz, fx).
            //   If forward_xz = (0, +1): right_xz = (-1, 0) -> Red(+1,+1) has right=-1 (top-left).
            //   If forward_xz = (+1, 0): right_xz = (0, +1) -> Red(+1,+1) has forward=+1 (up), right=+1 (right)!!
            //   WHOA! Check that again:
            //   forward = (+1, 0, 0) (looking +X) -> right = forward x (0,1,0) = (0, 0, +1) (+Z is right!).
            //   Then Blue(-46, -46) has forward = -46 (BOTTOM), right = -46 (LEFT)!!
            //   And Red(+46, +46) has forward = +46 (TOP), right = +46 (RIGHT)!!
            //   Pure genius! Let's verify:
            //   With camera offset = (-D, +H, 0) (camera at -X looking toward +X):
            //     Screen UP   = +X
            //     Screen RIGHT = +Z
            //     Blue (-46, -46) = BOTTOM-LEFT (exact Summoner's Rift / Howling Abyss framing!)
            //     Red  (+46, +46) = TOP-RIGHT!
            //   Or slightly rotated (e.g. forward = (0.85, 0, 0.52), wait no, (1,0,0) already puts the diagonal bridge at an exact 45-degree SW->NE angle on screen!).
            let screen_up = Vec2::new(1.0, 0.0);
            let screen_right = Vec2::new(0.0, 1.0);

            let center_held = keys.center_camera != 0 && IsKeyDown(keys.center_camera);
            if (!force_free && self.locked) || center_held {
                let blend = (1.0 - (-16.0 * dt).exp()).clamp(0.0, 1.0);
                self.target = self.target.lerp(follow_target, blend);
            } else {
                let pan_speed = self.distance * 1.25;
                let mut move_dir = Vec2::ZERO;

                // Keyboard arrow panning
                if IsKeyDown(KEY_UP) {
                    move_dir += screen_up;
                }
                if IsKeyDown(KEY_DOWN) {
                    move_dir -= screen_up;
                }
                if IsKeyDown(KEY_RIGHT) {
                    move_dir += screen_right;
                }
                if IsKeyDown(KEY_LEFT) {
                    move_dir -= screen_right;
                }

                // Classic MOBA edge panning
                let margin = 16.0;
                if mouse.x > 0.0 && mouse.x < sw && mouse.y > 0.0 && mouse.y < sh {
                    if mouse.x < margin {
                        move_dir -= screen_right;
                    } else if mouse.x > sw - margin {
                        move_dir += screen_right;
                    }
                    if mouse.y < margin {
                        move_dir += screen_up;
                    } else if mouse.y > sh - margin {
                        move_dir -= screen_up;
                    }
                }

                if move_dir.length_squared() > 0.0 {
                    self.target += move_dir.normalize() * pan_speed * dt;
                }

                // Middle-mouse drag panning
                if IsMouseButtonDown(MOUSE_BUTTON_MIDDLE) {
                    if self.dragging {
                        let dx = mouse.x - self.last_mouse.x;
                        let dy = mouse.y - self.last_mouse.y;
                        let scale = self.distance * 0.0016;
                        self.target -= screen_right * (dx * scale);
                        self.target += screen_up * (dy * scale);
                    }
                    self.dragging = true;
                } else {
                    self.dragging = false;
                }
            }

            self.last_mouse = mouse;
            self.target = self.target.clamp(Vec2::splat(-58.0), Vec2::splat(58.0));
        }
    }

    pub fn to_raylib(&self) -> Camera3D {
        let pitch = self.pitch_deg.to_radians();
        let horiz = self.distance * pitch.cos();
        let height = self.distance * pitch.sin();

        Camera3D {
            position: Vector3::new(self.target.x - horiz, height, self.target.y),
            target: Vector3::new(self.target.x, 0.9, self.target.y),
            up: Vector3::new(0.0, 1.0, 0.0),
            fovy: 30.0,
            projection: CAMERA_PERSPECTIVE,
        }
    }

    pub fn mouse_to_ground(&self) -> Option<Vec2> {
        let cam = self.to_raylib();
        let mouse = unsafe { GetMousePosition() };
        let ray = unsafe { GetScreenToWorldRay(mouse, cam) };
        if ray.direction.y.abs() < 1e-5 {
            return None;
        }
        let t = -ray.position.y / ray.direction.y;
        if t < 0.0 {
            return None;
        }
        Some(Vec2::new(
            ray.position.x + ray.direction.x * t,
            ray.position.z + ray.direction.z * t,
        ))
    }
}
