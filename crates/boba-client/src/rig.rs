use crate::ffi::{
    Color, DrawMesh, Material, Matrix, Mesh, RL_TRIANGLES, UnloadMesh, begin_outline_exterior_draw,
    begin_outline_mask_write, end_outline_stencil, rlBegin, rlColor4ub, rlDisableDepthMask,
    rlEnableDepthMask, rlEnd, rlVertex3f,
};
use crate::mesh_builder::{LoftRing, MeshBuilder, shade_rgb};
use crate::shader::{PASS_NORMAL, PASS_OUTLINE, PASS_SHADOW, SUN_DIR, WorldShader};
use boba_sim::{AnimState, ChampionId, StatusFlags, Team, UnitKind};
use glam::{Mat4, Vec2, Vec3};

/// Authentic Old School RuneScape 7-part articulated character rig:
/// - Slender OSRS human proportions (long diamond-shaped legs, sculpted knees, folded boots,
///   convex platebody/robes with crisp per-face colors, visible neck, pentagonal head with eyes,
///   bent 2-segment arms with cuffs & fingerless fists, thin team cape)
/// - Welded OSRS Gouraud normals (`compute_osrs_normals`) for velvety low-poly shading
/// - Iconic OSRS idle stance (slight V-stride & signature weapon hold) + smooth running cycle
/// - Real planar projected silhouette shadow cast onto the bridge
pub struct ChampionRigMeshes {
    /// Unified single-VAO hero mesh containing all 7 articulated parts tagged by bone index (0..6).
    /// Renders an entire articulated champion (body, shadow or outline) in 1 single draw call!
    unified_mesh: Mesh,
    hip_y: f32,
    shoulder_y: f32,
    shoulder_z: f32,
    leg_z: f32,
    neck_y: f32,
    cape_y: f32,
    cape_x: f32,
    idle_right_arm_pitch: f32,
    idle_left_arm_pitch: f32,
}

impl Drop for ChampionRigMeshes {
    fn drop(&mut self) {
        unsafe {
            UnloadMesh(self.unified_mesh);
        }
    }
}

pub struct ChampionMeshLibrary {
    blue: Vec<ChampionRigMeshes>,
    red: Vec<ChampionRigMeshes>,
    dummy: Mesh,
    // 4 OSRS minion archetypes per team: [Melee, Caster, Cannon, Super]
    minions_blue: [Mesh; 4],
    minions_red: [Mesh; 4],
}

impl ChampionMeshLibrary {
    pub fn build_all() -> Self {
        let blue = ChampionId::ALL
            .iter()
            .map(|&c| build_osrs_rig(c, Team::Blue))
            .collect();
        let red = ChampionId::ALL
            .iter()
            .map(|&c| build_osrs_rig(c, Team::Red))
            .collect();
        let dummy = build_osrs_dummy();
        let kinds = [
            UnitKind::MinionMelee,
            UnitKind::MinionCaster,
            UnitKind::MinionCannon,
            UnitKind::MinionSuper,
        ];
        let minions_blue = std::array::from_fn(|i| build_osrs_minion(kinds[i], Team::Blue));
        let minions_red = std::array::from_fn(|i| build_osrs_minion(kinds[i], Team::Red));
        Self {
            blue,
            red,
            dummy,
            minions_blue,
            minions_red,
        }
    }

    /// Returns `(target_y, cam_dist, fovy)` calibrated to each champion's actual rig height,
    /// width, hover offset, and headgear so every 96x96 portrait frames face & shoulders cleanly!
    pub fn portrait_camera_params(&self, champ: ChampionId) -> (f32, f32, f32) {
        let st = style_for(champ);
        let hs = st.hs;
        let bw = st.bw;
        let float_offset = if champ == ChampionId::Pyra { 0.34 } else { 0.0 };
        let (head_bias, extra_dist, fovy) = match champ {
            ChampionId::Mongo => (1.76, 0.02, 29.0),
            ChampionId::Walldo => (1.76, 0.14, 30.0),
            ChampionId::Catcho => (1.74, 0.10, 30.0),
            ChampionId::Kitena => (1.78, 0.02, 29.0),
            ChampionId::Berso => (1.82, 0.22, 30.0),
            ChampionId::Pyra => (1.78, 0.08, 30.0),
            ChampionId::Rick => (1.88, 0.36, 31.0),
            ChampionId::Jester => (1.88, 0.28, 31.0),
            ChampionId::Sorora => (1.82, 0.12, 30.0),
            ChampionId::Pathovic => (1.78, 0.18, 30.0),
        };
        let target_y = head_bias * hs + float_offset;
        let base_dist = 1.50 * hs.max(bw * 0.90);
        (target_y, base_dist + extra_dist, fovy)
    }

    fn minion_mesh(&self, kind: UnitKind, team: Team) -> Mesh {
        let idx = match kind {
            UnitKind::MinionMelee => 0,
            UnitKind::MinionCaster => 1,
            UnitKind::MinionCannon => 2,
            UnitKind::MinionSuper => 3,
            _ => 0,
        };
        match team {
            Team::Red => self.minions_red[idx],
            _ => self.minions_blue[idx],
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_minion_shadow(
        &self,
        kind: UnitKind,
        team: Team,
        pos: Vec2,
        ground_y: f32,
        height: f32,
        facing: f32,
        anim_time: f32,
        anim_state: AnimState,
        shader: &WorldShader,
        mat: Material,
    ) {
        let bob = if anim_state == AnimState::Run {
            (anim_time * 12.0).sin().abs() * 0.08
        } else {
            0.0
        };
        let m = Mat4::from_translation(Vec3::new(pos.x, ground_y + height + bob, pos.y))
            * Mat4::from_rotation_y(-facing);
        let shadow_proj = Matrix::planar_shadow_glam(ground_y + 0.04, SUN_DIR.normalize());
        shader.set_pass_mode(PASS_SHADOW);
        shader.set_tint([1.0, 1.0, 1.0, 1.0]);
        unsafe {
            DrawMesh(self.minion_mesh(kind, team), mat, Matrix::from_glam(shadow_proj * m));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_minion_body(
        &self,
        kind: UnitKind,
        team: Team,
        pos: Vec2,
        ground_y: f32,
        height: f32,
        facing: f32,
        anim_time: f32,
        anim_state: AnimState,
        hit_flash: bool,
        status: StatusFlags,
        outline: Option<([f32; 4], f32)>,
        shader: &WorldShader,
        mat: Material,
    ) {
        let (bob, lean) = match anim_state {
            AnimState::Run => ((anim_time * 12.0).sin().abs() * 0.08, -0.10),
            AnimState::AttackSwing => (0.04, -0.24),
            AnimState::AttackWindup => (0.02, 0.14),
            _ => (0.0, 0.0),
        };
        let m = Mat4::from_translation(Vec3::new(pos.x, ground_y + height + bob, pos.y))
            * Mat4::from_rotation_y(-facing)
            * Mat4::from_rotation_z(lean);
        let mesh = self.minion_mesh(kind, team);

        let outline_ref = if outline.is_some() {
            Some(begin_outline_mask_write())
        } else {
            None
        };
        shader.set_pass_mode(PASS_NORMAL);
        shader.set_hit_flash(if hit_flash { 0.72 } else { 0.0 });
        shader.set_tint(if status.contains(StatusFlags::SLOWED) {
            [0.82, 1.02, 1.24, 1.0]
        } else {
            [1.12, 1.12, 1.12, 1.0]
        });
        unsafe {
            DrawMesh(mesh, mat, Matrix::from_glam(m));
        }
        shader.set_hit_flash(0.0);

        if let (Some((ocol, ow)), Some(ref_id)) = (outline, outline_ref) {
            begin_outline_exterior_draw(ref_id);
            shader.set_pass_mode(PASS_OUTLINE);
            shader.set_outline_width(ow);
            shader.set_tint(ocol);
            unsafe {
                DrawMesh(mesh, mat, Matrix::from_glam(m));
            }
            end_outline_stencil();
            shader.set_pass_mode(PASS_NORMAL);
        }
        shader.set_tint([1.0, 1.0, 1.0, 1.0]);
    }

    pub fn draw_dummy_shadow(
        &self,
        pos: Vec2,
        ground_y: f32,
        height: f32,
        facing: f32,
        shader: &WorldShader,
        mat: Material,
    ) {
        let m = Mat4::from_translation(Vec3::new(pos.x, ground_y + height, pos.y))
            * Mat4::from_rotation_y(-facing);
        let shadow_proj = Matrix::planar_shadow_glam(ground_y + 0.04, SUN_DIR.normalize());
        shader.set_pass_mode(PASS_SHADOW);
        shader.set_tint([1.0, 1.0, 1.0, 1.0]);
        unsafe {
            DrawMesh(self.dummy, mat, Matrix::from_glam(shadow_proj * m));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_dummy_body(
        &self,
        pos: Vec2,
        ground_y: f32,
        height: f32,
        facing: f32,
        hit_flash: bool,
        status: StatusFlags,
        outline: Option<([f32; 4], f32)>,
        shader: &WorldShader,
        mat: Material,
    ) {
        let wobble = if hit_flash { 0.14 } else { 0.0 };
        let m = Mat4::from_translation(Vec3::new(pos.x, ground_y + height, pos.y))
            * Mat4::from_rotation_y(-facing)
            * Mat4::from_rotation_z(wobble);

        let outline_ref = if outline.is_some() {
            Some(begin_outline_mask_write())
        } else {
            None
        };

        shader.set_pass_mode(PASS_NORMAL);
        shader.set_hit_flash(if hit_flash { 0.72 } else { 0.0 });
        if status.contains(StatusFlags::SLOWED) {
            shader.set_tint([0.82, 0.96, 1.18, 1.0]);
        } else {
            shader.set_tint([1.10, 1.10, 1.10, 1.0]);
        }
        unsafe {
            DrawMesh(self.dummy, mat, Matrix::from_glam(m));
        }
        shader.set_hit_flash(0.0);

        if let (Some((ocol, ow)), Some(ref_id)) = (outline, outline_ref) {
            begin_outline_exterior_draw(ref_id);
            shader.set_pass_mode(PASS_OUTLINE);
            shader.set_outline_width(ow);
            shader.set_tint(ocol);
            unsafe {
                DrawMesh(self.dummy, mat, Matrix::from_glam(m));
            }
            end_outline_stencil();
            shader.set_pass_mode(PASS_NORMAL);
        }

        shader.set_tint([1.0, 1.0, 1.0, 1.0]);
    }

    /// Computes local-space 7-bone Matrix Palette + world root matrix for 1-draw-call GPU skinning!
    #[allow(clippy::too_many_arguments)]
    fn compute_rig_pose(
        &self,
        champ: ChampionId,
        team: Team,
        pos: Vec2,
        ground_y: f32,
        height: f32,
        facing: f32,
        anim_time: f32,
        anim_state: AnimState,
        size_scale: f32,
    ) -> (Mesh, Mat4, [Matrix; 7]) {
        let rig = match team {
            Team::Red => &self.red[champ as usize],
            Team::Blue | Team::Neutral => &self.blue[champ as usize],
        };

        let (l_leg, r_leg, r_arm, l_arm, bob, torso_lean, torso_twist, cape_lift) =
            if champ == ChampionId::Pyra && anim_state != AnimState::Dead {
                // Floating little demon girl: gentle hover + dangling legs + rhythmic mini-wing flutter!
                let hover = (anim_time * 4.2).sin() * 0.08;
                let flap = (anim_time * 11.5).sin() * 0.28;
                let swing = (anim_time * 3.2).sin() * 0.10;
                match anim_state {
                    AnimState::Run => (
                        -0.28 + swing,
                        -0.42 - swing,
                        rig.idle_right_arm_pitch + 0.12,
                        rig.idle_left_arm_pitch - 0.10,
                        0.36 + hover,
                        0.16,
                        0.0,
                        0.20 + flap,
                    ),
                    AnimState::AttackWindup | AnimState::SpellCast => (
                        -0.22,
                        -0.32,
                        rig.idle_right_arm_pitch + 0.95,
                        rig.idle_left_arm_pitch + 0.65,
                        0.40 + hover,
                        0.05,
                        -0.18,
                        0.35 + flap * 1.2,
                    ),
                    AnimState::AttackSwing => (
                        -0.24,
                        -0.34,
                        rig.idle_right_arm_pitch - 0.25,
                        rig.idle_left_arm_pitch - 0.10,
                        0.38 + hover,
                        0.18,
                        0.28,
                        0.28 + flap,
                    ),
                    _ => (
                        -0.18 + swing * 0.6,
                        -0.28 - swing * 0.6,
                        rig.idle_right_arm_pitch + hover * 0.5,
                        rig.idle_left_arm_pitch - hover * 0.5,
                        0.34 + hover,
                        0.04,
                        0.0,
                        0.14 + flap * 0.85,
                    ),
                }
            } else {
                match anim_state {
            AnimState::Run => {
                let w = anim_time * 10.5;
                let s = w.sin();
                (
                    s * 0.58,
                    -s * 0.58,
                    rig.idle_right_arm_pitch - s * 0.42,
                    rig.idle_left_arm_pitch + s * 0.46,
                    (w * 2.0).cos().abs() * 0.065,
                    0.13,
                    s * 0.08,
                    0.34 + (w * 2.0).sin() * 0.07,
                )
            }
            AnimState::AttackWindup => (
                0.22,
                -0.24,
                rig.idle_right_arm_pitch + 1.45,
                rig.idle_left_arm_pitch + 0.42,
                0.02,
                -0.10,
                -0.40,
                0.18,
            ),
            AnimState::AttackSwing => (
                0.32,
                -0.30,
                rig.idle_right_arm_pitch - 0.22,
                rig.idle_left_arm_pitch - 0.10,
                0.01,
                0.24,
                0.48,
                0.42,
            ),
            AnimState::SpellCast => (
                0.16,
                -0.16,
                rig.idle_right_arm_pitch + 0.95,
                rig.idle_left_arm_pitch + 0.95,
                0.04,
                0.08,
                0.0,
                0.32,
            ),
            AnimState::Dash => {
                if champ == ChampionId::Berso {
                    // Tucked forward tactical combat roll (voltereta!)
                    (0.95, 0.95, 1.15, 1.15, 0.0, 0.45, 0.0, 0.65)
                } else {
                    (
                        -0.45,
                        0.45,
                        rig.idle_right_arm_pitch - 0.45,
                        rig.idle_left_arm_pitch - 0.45,
                        0.04,
                        0.34,
                        0.10,
                        0.78,
                    )
                }
            }
            AnimState::Stunned => {
                let daze = (anim_time * 9.0).sin();
                (
                    0.06,
                    -0.06,
                    rig.idle_right_arm_pitch + 0.35 + daze * 0.15,
                    rig.idle_left_arm_pitch + 0.35 - daze * 0.15,
                    0.0,
                    -0.12 + daze * 0.08,
                    daze * 0.22,
                    0.12,
                )
            }
            AnimState::Idle | AnimState::Dead => {
                let breath = (anim_time * 2.1).sin();
                (
                    0.11,
                    -0.09,
                    rig.idle_right_arm_pitch + breath * 0.025,
                    rig.idle_left_arm_pitch - breath * 0.02,
                    breath * 0.015,
                    0.02,
                    0.06,
                    0.08 + breath * 0.02,
                )
            }
        }
            };

        let melee_lunge = if anim_state == AnimState::AttackSwing
            && champ.meta().attack_projectile.is_none()
        {
            0.24
        } else {
            0.0
        };

        let s = if champ == ChampionId::Rick {
            1.0
        } else {
            size_scale.clamp(0.85, 1.85)
        };
        let hat_scale = if champ == ChampionId::Rick {
            size_scale.clamp(1.0, 4.5)
        } else {
            1.0
        };
        let scale_v = Vec3::new(1.0 + (s - 1.0) * 0.55, 1.0 + (s - 1.0) * 0.22, s);
        let roll_mat = if champ == ChampionId::Berso && anim_state == AnimState::Dash {
            let pivot = 0.88;
            let roll_ang = -(anim_time * 24.5);
            Mat4::from_translation(Vec3::new(0.0, pivot, 0.0))
                * Mat4::from_rotation_z(roll_ang)
                * Mat4::from_translation(Vec3::new(0.0, -pivot, 0.0))
        } else {
            Mat4::IDENTITY
        };
        let root = Mat4::from_translation(Vec3::new(pos.x, ground_y + height + bob, pos.y))
            * Mat4::from_rotation_y(-facing)
            * Mat4::from_translation(Vec3::new(melee_lunge, 0.0, 0.0))
            * roll_mat
            * Mat4::from_scale(scale_v);

        // Local bone hierarchy relative to hero root (so 1 single DrawMesh renders all 7 parts!)
        let torso_m = Mat4::from_translation(Vec3::new(0.0, rig.hip_y, 0.0))
            * Mat4::from_rotation_z(-torso_lean)
            * Mat4::from_rotation_y(torso_twist);

        let head_m = torso_m
            * Mat4::from_translation(Vec3::new(0.01, rig.neck_y - rig.hip_y, 0.0))
            * Mat4::from_rotation_z(torso_lean * 0.55)
            * Mat4::from_rotation_y(-torso_twist * 0.6);

        let cape_m = if champ == ChampionId::Rick {
            // Rick's pointed blue wizard hat sits on Bone 2 (parented to head_m) and grows taller with infinite AP stacks!
            head_m
                * Mat4::from_translation(Vec3::new(0.0, 0.34 * rig.hip_y, 0.0))
                * Mat4::from_scale(Vec3::new(1.0, hat_scale, 1.0))
        } else if champ == ChampionId::Sorora {
            // Sorora's playful kemonomimi cat tail swishes smoothly side-to-side from her lower back!
            let swish_y = (anim_time * 3.8).sin() * 0.42;
            let swish_z = (anim_time * 7.6).cos() * 0.08;
            torso_m
                * Mat4::from_translation(Vec3::new(-0.15, 0.06, 0.0))
                * Mat4::from_rotation_y(swish_y)
                * Mat4::from_rotation_z(swish_z)
        } else {
            torso_m
                * Mat4::from_translation(Vec3::new(rig.cape_x, rig.cape_y - rig.hip_y, 0.0))
                * Mat4::from_rotation_z(-cape_lift)
        };

        let left_leg_m = Mat4::from_translation(Vec3::new(0.0, rig.hip_y, -rig.leg_z))
            * Mat4::from_rotation_z(l_leg);

        let right_leg_m = Mat4::from_translation(Vec3::new(0.0, rig.hip_y, rig.leg_z))
            * Mat4::from_rotation_z(r_leg);

        let left_arm_m = torso_m
            * Mat4::from_translation(Vec3::new(0.0, rig.shoulder_y - rig.hip_y, -rig.shoulder_z))
            * Mat4::from_rotation_z(l_arm);

        let right_arm_m = torso_m
            * Mat4::from_translation(Vec3::new(0.0, rig.shoulder_y - rig.hip_y, rig.shoulder_z))
            * Mat4::from_rotation_z(r_arm);

        let bones = [
            Matrix::from_glam(torso_m),
            Matrix::from_glam(head_m),
            Matrix::from_glam(cape_m),
            Matrix::from_glam(left_leg_m),
            Matrix::from_glam(right_leg_m),
            Matrix::from_glam(left_arm_m),
            Matrix::from_glam(right_arm_m),
        ];

        (rig.unified_mesh, root, bones)
    }

    /// Draws the projected planar shadow of an entire hero in 1 SINGLE DrawMesh call!
    #[allow(clippy::too_many_arguments)]
    pub fn draw_champion_shadow(
        &self,
        champ: ChampionId,
        team: Team,
        pos: Vec2,
        ground_y: f32,
        height: f32,
        facing: f32,
        anim_time: f32,
        anim_state: AnimState,
        size_scale: f32,
        shader: &WorldShader,
        mat: Material,
    ) {
        let (mesh, root, bones) = self.compute_rig_pose(
            champ, team, pos, ground_y, height, facing, anim_time, anim_state, size_scale,
        );
        let shadow_proj = Matrix::planar_shadow_glam(ground_y + 0.04, SUN_DIR.normalize());
        shader.set_pass_mode(PASS_SHADOW);
        shader.set_skinned(true);
        shader.set_bone_matrices(&bones);
        shader.set_tint([1.0, 1.0, 1.0, 1.0]);
        unsafe {
            DrawMesh(mesh, mat, Matrix::from_glam(shadow_proj * root));
        }
        shader.set_skinned(false);
    }

    /// Draws the OSRS Gouraud champion body (all 7 parts in 1 SINGLE DrawMesh!) with zero-clear stencil outline.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_champion_body(
        &self,
        champ: ChampionId,
        team: Team,
        pos: Vec2,
        ground_y: f32,
        height: f32,
        facing: f32,
        anim_time: f32,
        anim_state: AnimState,
        size_scale: f32,
        in_bush: bool,
        hit_flash: bool,
        status: StatusFlags,
        has_shield: bool,
        outline: Option<([f32; 4], f32)>,
        shader: &WorldShader,
        mat: Material,
    ) {
        let (mesh, root, bones) = self.compute_rig_pose(
            champ, team, pos, ground_y, height, facing, anim_time, anim_state, size_scale,
        );

        let outline_ref = if outline.is_some() {
            Some(begin_outline_mask_write())
        } else {
            None
        };

        shader.set_pass_mode(PASS_NORMAL);
        shader.set_skinned(true);
        shader.set_bone_matrices(&bones);
        shader.set_hit_flash(if hit_flash { 0.72 } else { 0.0 });

        let tint = if status.contains(StatusFlags::STUNNED | StatusFlags::AIRBORNE) {
            [1.18, 1.12, 0.92, 1.0]
        } else if status.contains(StatusFlags::SLOWED) {
            [0.84, 1.04, 1.28, 1.0]
        } else if has_shield {
            [1.22, 1.18, 1.02, 1.0]
        } else if status.contains(StatusFlags::STEALTHED) {
            [0.52, 0.40, 0.74, 1.0]
        } else if in_bush {
            [0.82, 0.96, 0.84, 1.0]
        } else {
            [1.14, 1.14, 1.14, 1.0]
        };
        shader.set_tint(tint);

        let root_rl = Matrix::from_glam(root);
        unsafe {
            DrawMesh(mesh, mat, root_rl);
        }
        shader.set_hit_flash(0.0);

        if let (Some((ocol, ow)), Some(ref_id)) = (outline, outline_ref) {
            begin_outline_exterior_draw(ref_id);
            shader.set_pass_mode(PASS_OUTLINE);
            shader.set_outline_width(ow);
            shader.set_tint(ocol);
            unsafe {
                DrawMesh(mesh, mat, root_rl);
            }
            end_outline_stencil();
            shader.set_pass_mode(PASS_NORMAL);
        }

        shader.set_skinned(false);
        shader.set_tint([1.0, 1.0, 1.0, 1.0]);
    }
}

impl Drop for ChampionMeshLibrary {
    fn drop(&mut self) {
        unsafe {
            UnloadMesh(self.dummy);
            for m in self.minions_blue {
                UnloadMesh(m);
            }
            for m in self.minions_red {
                UnloadMesh(m);
            }
        }
    }
}

/// Compact OSRS-styled low-poly lane minions (Melee soldier, Hooded caster, Siege cannon, Super brute).
fn build_osrs_minion(kind: UnitKind, team: Team) -> Mesh {
    let mut b = MeshBuilder::with_capacity(96);
    let (team_col, team_dark, trim) = match team {
        Team::Blue => (
            Color::rgb(48, 114, 206),
            Color::rgb(32, 74, 138),
            Color::rgb(212, 182, 78),
        ),
        _ => (
            Color::rgb(184, 44, 38),
            Color::rgb(118, 28, 26),
            Color::rgb(212, 152, 62),
        ),
    };
    let steel = Color::rgb(122, 128, 136);
    let wood = Color::rgb(104, 72, 42);
    let dark = Color::rgb(46, 44, 42);

    match kind {
        UnitKind::MinionCannon => {
            // Medieval wooden siege cannon cart with iron barrel & team pennant!
            b.push_oriented_box_solid(
                Mat4::from_translation(Vec3::new(0.0, 0.34, 0.0)),
                Vec3::new(0.56, 0.16, 0.40),
                Vec3::new(0.50, 0.16, 0.36),
                wood,
            );
            for sign in [-1.0_f32, 1.0] {
                b.push_loft_solid_transformed(
                    Mat4::from_translation(Vec3::new(0.0, 0.28, sign * 0.44))
                        * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2),
                    &[
                        LoftRing { center: Vec3::new(0.0, -0.06, 0.0), rx: 0.28, rz: 0.28, color: dark },
                        LoftRing { center: Vec3::new(0.0, 0.06, 0.0), rx: 0.28, rz: 0.28, color: dark },
                    ],
                    8,
                    0.0,
                    true,
                    true,
                );
            }
            // Iron cannon barrel angled slightly upward (+X)
            let bm = Mat4::from_translation(Vec3::new(0.18, 0.68, 0.0))
                * Mat4::from_rotation_z(-1.32);
            b.push_loft_solid_transformed(
                bm,
                &[
                    LoftRing { center: Vec3::new(0.0, -0.42, 0.0), rx: 0.22, rz: 0.22, color: dark },
                    LoftRing { center: Vec3::new(0.0, 0.46, 0.0), rx: 0.16, rz: 0.16, color: steel },
                    LoftRing { center: Vec3::new(0.0, 0.56, 0.0), rx: 0.20, rz: 0.20, color: trim },
                ],
                7,
                0.0,
                true,
                true,
            );
            // Team banner shield plate
            b.push_oriented_box_solid(
                Mat4::from_translation(Vec3::new(-0.34, 0.72, 0.0)),
                Vec3::new(0.06, 0.34, 0.30),
                Vec3::new(0.06, 0.34, 0.30),
                team_col,
            );
        }
        _ => {
            let scale = match kind {
                UnitKind::MinionSuper => 1.38,
                UnitKind::MinionMelee => 0.86,
                _ => 0.80,
            };
            // Cloak/Body cone + steel/hooded head (classic crisp MOBA/OSRS minion silhouette!)
            b.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(0.0, 0.0, 0.0), rx: 0.34 * scale, rz: 0.34 * scale, color: team_dark },
                    LoftRing { center: Vec3::new(0.0, 0.52 * scale, 0.0), rx: 0.28 * scale, rz: 0.30 * scale, color: team_col },
                    LoftRing { center: Vec3::new(0.0, 0.92 * scale, 0.0), rx: 0.22 * scale, rz: 0.26 * scale, color: team_col },
                ],
                7,
                0.0,
                true,
                true,
            );
            if kind == UnitKind::MinionCaster {
                // Pointed mage hood + staff
                b.push_loft_solid(
                    &[
                        LoftRing { center: Vec3::new(0.0, 0.90 * scale, 0.0), rx: 0.24 * scale, rz: 0.24 * scale, color: team_col },
                        LoftRing { center: Vec3::new(-0.08 * scale, 1.36 * scale, 0.0), rx: 0.12 * scale, rz: 0.12 * scale, color: team_col },
                        LoftRing { center: Vec3::new(-0.22 * scale, 1.54 * scale, 0.0), rx: 0.02, rz: 0.02, color: trim },
                    ],
                    6,
                    0.0,
                    false,
                    false,
                );
                b.push_oriented_box_solid(
                    Mat4::from_translation(Vec3::new(0.28 * scale, 0.82 * scale, 0.26 * scale))
                        * Mat4::from_rotation_z(-0.22),
                    Vec3::new(0.035, 0.65 * scale, 0.035),
                    Vec3::new(0.035, 0.65 * scale, 0.035),
                    wood,
                );
            } else {
                // Armored helmet + glowing visor + shield & melee weapon
                b.push_loft_solid(
                    &[
                        LoftRing { center: Vec3::new(0.0, 0.92 * scale, 0.0), rx: 0.20 * scale, rz: 0.20 * scale, color: steel },
                        LoftRing { center: Vec3::new(0.0, 1.24 * scale, 0.0), rx: 0.21 * scale, rz: 0.21 * scale, color: steel },
                        LoftRing { center: Vec3::new(0.0, 1.36 * scale, 0.0), rx: 0.10 * scale, rz: 0.10 * scale, color: trim },
                    ],
                    6,
                    0.0,
                    true,
                    true,
                );
                // Visor slit
                b.push_oriented_box_solid(
                    Mat4::from_translation(Vec3::new(0.20 * scale, 1.12 * scale, 0.0)),
                    Vec3::new(0.03, 0.05 * scale, 0.14 * scale),
                    Vec3::new(0.03, 0.05 * scale, 0.14 * scale),
                    Color::rgb(255, 224, 92),
                );
                // Shield on left + sword/mace on right
                b.push_oriented_box_solid(
                    Mat4::from_translation(Vec3::new(0.20 * scale, 0.65 * scale, -0.34 * scale)),
                    Vec3::new(0.06, 0.30 * scale, 0.24 * scale),
                    Vec3::new(0.06, 0.28 * scale, 0.22 * scale),
                    trim,
                );
                b.push_oriented_box_solid(
                    Mat4::from_translation(Vec3::new(0.38 * scale, 0.72 * scale, 0.32 * scale))
                        * Mat4::from_rotation_z(-0.75),
                    Vec3::new(0.05 * scale, 0.48 * scale, 0.04 * scale),
                    Vec3::new(0.09 * scale, 0.48 * scale, 0.06 * scale),
                    if kind == UnitKind::MinionSuper { trim } else { steel },
                );
            }
        }
    }

    b.compute_osrs_normals(58.0);
    b.upload()
}

/// Classic OSRS Lumbridge / POH wooden & straw Combat Dummy!
fn build_osrs_dummy() -> Mesh {
    let mut b = MeshBuilder::with_capacity(96);
    let wood = Color::rgb(112, 78, 44);
    let wood_dark = Color::rgb(78, 52, 30);
    let straw = Color::rgb(194, 166, 98);
    let band = Color::rgb(156, 52, 42);

    // Cross wooden base + vertical post
    b.push_oriented_box_solid(
        Mat4::from_translation(Vec3::new(0.0, 0.06, 0.0)),
        Vec3::new(0.52, 0.06, 0.14),
        Vec3::new(0.48, 0.06, 0.12),
        wood_dark,
    );
    b.push_oriented_box_solid(
        Mat4::from_translation(Vec3::new(0.0, 0.06, 0.0)),
        Vec3::new(0.14, 0.06, 0.52),
        Vec3::new(0.12, 0.06, 0.48),
        wood_dark,
    );
    b.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(0.0, 0.08, 0.0), rx: 0.09, rz: 0.09, color: wood },
            LoftRing { center: Vec3::new(0.0, 1.65, 0.0), rx: 0.08, rz: 0.08, color: wood },
        ],
        6,
        0.0,
        false,
        true,
    );
    // Horizontal cross-beam arms
    b.push_oriented_box_solid(
        Mat4::from_translation(Vec3::new(0.0, 1.42, 0.0)),
        Vec3::new(0.07, 0.07, 0.68),
        Vec3::new(0.07, 0.07, 0.68),
        wood,
    );
    // Stuffed burlap torso + red target band
    b.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(0.0, 0.78, 0.0), rx: 0.22, rz: 0.26, color: straw },
            LoftRing { center: Vec3::new(0.0, 1.08, 0.0), rx: 0.25, rz: 0.30, color: band },
            LoftRing { center: Vec3::new(0.0, 1.24, 0.0), rx: 0.26, rz: 0.31, color: straw },
            LoftRing { center: Vec3::new(0.0, 1.54, 0.0), rx: 0.21, rz: 0.25, color: straw },
        ],
        7,
        0.0,
        true,
        true,
    );
    // Stuffed burlap head
    b.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(0.0, 1.62, 0.0), rx: 0.13, rz: 0.13, color: straw },
            LoftRing { center: Vec3::new(0.0, 1.82, 0.0), rx: 0.17, rz: 0.16, color: straw },
            LoftRing { center: Vec3::new(0.0, 2.02, 0.0), rx: 0.12, rz: 0.12, color: straw },
        ],
        7,
        0.0,
        true,
        true,
    );
    // Round wooden buckler hanging on one arm
    let sm = Mat4::from_translation(Vec3::new(0.08, 1.38, -0.58))
        * Mat4::from_rotation_y(0.25);
    b.push_oriented_box_solid(sm, Vec3::new(0.04, 0.26, 0.26), Vec3::new(0.04, 0.26, 0.26), wood_dark);

    b.compute_osrs_normals(62.0);
    b.upload()
}

#[derive(Clone, Copy)]
struct HeroStyle {
    hs: f32,
    bw: f32,
    body: Color,
    body_dark: Color,
    trim: Color,
    sleeve: Color,
    cuff: Color,
    leg: Color,
    knee: Option<Color>,
    boot: Color,
    boot_cuff: Color,
    skin: Color,
    pauldron: Option<Color>,
    skirt: SkirtStyle,
    chest_detail: ChestDetail,
    idle_r_arm: f32,
    idle_l_arm: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SkirtStyle {
    None,      // Platelegs / trousers
    LongRobe,  // Wizard / Ahrim / Cleric flared long robe
    MonkRobe,  // Loose Buddhist monk robe ending below knees (exposing bare ankles + sandals)
    MiniSkirt, // Short flared fantasy battle-skirt exposing thighs & high boots
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChestDetail {
    None,
    DragonScales, // Green/Blue d'hide diamond patches
    GoldTrimV,    // Rune (g) / Monk sash
    CrossStraps,  // Rogue / Executioner bandolier
}

fn style_for(champ: ChampionId) -> HeroStyle {
    match champ {
        ChampionId::Mongo => HeroStyle {
            hs: 1.00,
            bw: 1.02,
            body: Color::rgb(224, 126, 34),      // Loose Buddhist saffron-orange kasaya robe
            body_dark: Color::rgb(176, 78, 22),  // Deep saffron fold shadow
            trim: Color::rgb(154, 46, 24),       // Maroon monk waist/drape accent
            sleeve: Color::rgb(208, 166, 128),   // Bare right shoulder/arm (left arm gets loose saffron drape)
            cuff: Color::rgb(208, 166, 128),     // Bare forearms
            leg: Color::rgb(208, 166, 128),      // Bare ankles/shins visible below the knee-length robe
            knee: None,
            boot: Color::rgb(96, 68, 42),        // Simple brown monk sandals
            boot_cuff: Color::rgb(208, 166, 128), // Bare ankle above sandal
            skin: Color::rgb(208, 166, 128),
            pauldron: None,
            skirt: SkirtStyle::MonkRobe,
            chest_detail: ChestDetail::None,
            idle_r_arm: 0.16,
            idle_l_arm: -0.04,
        },
        ChampionId::Walldo => HeroStyle {
            hs: 1.12,
            bw: 1.28,
            // Massive muscular broad-backed gladiator/warrior (bare sculpted torso & arms + steel pauldrons/belt)
            body: Color::rgb(206, 164, 128),      // Bare muscular chest & huge back!
            body_dark: Color::rgb(72, 86, 102),   // Heavy steel-leather warrior belt
            trim: Color::rgb(104, 134, 156),      // Steel chest harness strap
            sleeve: Color::rgb(206, 164, 128),    // Huge bare muscular arms
            cuff: Color::rgb(78, 56, 38),         // Heavy leather warrior gauntlets
            leg: Color::rgb(74, 88, 106),         // Armored steel-blue warrior trousers
            knee: Some(Color::rgb(138, 158, 174)),
            boot: Color::rgb(74, 54, 38),
            boot_cuff: Color::rgb(118, 86, 48),
            skin: Color::rgb(206, 164, 128),
            pauldron: Some(Color::rgb(82, 114, 136)), // Heavy steel pauldrons accentuating his huge back
            skirt: SkirtStyle::None,
            chest_detail: ChestDetail::CrossStraps,
            idle_r_arm: 0.14,
            idle_l_arm: 0.22,
        },
        ChampionId::Catcho => HeroStyle {
            hs: 0.90, // Short, stout, chubby boxy retro-robot baseball catcher!
            bw: 1.24,
            body: Color::rgb(174, 184, 196),      // Clean brushed chrome/steel metallic chassis
            body_dark: Color::rgb(52, 74, 114),   // Classic baseball navy jersey/belt trim
            trim: Color::rgb(198, 56, 52),        // Classic baseball red accent
            sleeve: Color::rgb(162, 172, 186),    // Brushed metallic arms
            cuff: Color::rgb(52, 74, 114),        // Navy wristbands
            leg: Color::rgb(148, 158, 172),       // Short boxy steel legs
            knee: Some(Color::rgb(52, 74, 114)),  // Catcher shin/knee pads
            boot: Color::rgb(46, 52, 62),         // Dark cleats
            boot_cuff: Color::rgb(198, 56, 52),   // Red socks/cuffs
            skin: Color::rgb(112, 122, 134),      // Metallic neck joint
            pauldron: Some(Color::rgb(52, 74, 114)), // Navy catcher shoulder pads
            skirt: SkirtStyle::None,
            chest_detail: ChestDetail::None,
            idle_r_arm: 0.22,
            idle_l_arm: 0.30, // Holds giant baseball catcher's mitt forward!
        },
        ChampionId::Kitena => HeroStyle {
            hs: 0.98,
            bw: 0.84,
            // Classic stylized fantasy archer: frost-blue bodice, sleek pauldrons, bare midriff, mini-skirt & knee boots
            body: Color::rgb(52, 138, 198),      // Glacial blue fitted ranger bodice
            body_dark: Color::rgb(30, 88, 136),  // Deep frost-blue belt & skirt shadow
            trim: Color::rgb(214, 238, 255),     // Icy silver-white trim
            sleeve: Color::rgb(220, 184, 152),   // Bare graceful arms
            cuff: Color::rgb(46, 126, 184),      // Sleek frost-blue archer bracers
            leg: Color::rgb(220, 184, 152),      // Bare thighs between mini-skirt & high boots
            knee: None,
            boot: Color::rgb(36, 94, 142),       // Tall frost-leather ranger boots
            boot_cuff: Color::rgb(210, 236, 252), // Icy silver boot cuff
            skin: Color::rgb(220, 184, 152),
            pauldron: Some(Color::rgb(64, 152, 212)), // Sleek fitted ranger pauldrons framing shoulders cleanly
            skirt: SkirtStyle::MiniSkirt,
            chest_detail: ChestDetail::None,
            idle_r_arm: 0.04,
            idle_l_arm: 0.28, // Holds longbow forward
        },
        ChampionId::Berso => HeroStyle {
            hs: 1.02, // Tall, lean Clint Eastwood Spaghetti Western cowboy!
            bw: 0.94,
            body: Color::rgb(138, 102, 62),      // Dusty olive-ochre Western poncho
            body_dark: Color::rgb(78, 52, 34),   // Dark leather vest & poncho stripe
            trim: Color::rgb(214, 174, 68),      // Brass belt buckle & woven poncho trim
            sleeve: Color::rgb(164, 146, 122),   // Dusty tan frontier shirt sleeves
            cuff: Color::rgb(82, 56, 36),        // Leather gunfighter cuffs
            leg: Color::rgb(68, 62, 58),         // Dark dusty riding trousers
            knee: None,
            boot: Color::rgb(72, 46, 28),        // Worn leather cowboy boots
            boot_cuff: Color::rgb(122, 82, 46),  // Boot tops
            skin: Color::rgb(212, 172, 138),
            pauldron: None,
            skirt: SkirtStyle::None,
            chest_detail: ChestDetail::None,
            idle_r_arm: 0.28, // Right hand holds iconic long-barrel revolver ready!
            idle_l_arm: -0.06, // Left hand relaxed at hip (classic gunslinger stance)
        },
        ChampionId::Pyra => HeroStyle {
            hs: 0.78, // Petite floating violet demon girl (shorter than Catch-o!)
            bw: 0.84,
            body: Color::rgb(142, 34, 44),       // Simple cute dark-crimson dress
            body_dark: Color::rgb(44, 26, 36),   // Charcoal-plum dress shadow & ribbon
            trim: Color::rgb(242, 232, 224),     // Cute cream collar & dress trim
            sleeve: Color::rgb(142, 34, 44),     // Short dress sleeves
            cuff: Color::rgb(186, 152, 212),     // Little bare violet forearms
            leg: Color::rgb(46, 34, 42),         // Dark stockings
            knee: None,
            boot: Color::rgb(38, 24, 30),        // Cute dark Mary-Jane shoes
            boot_cuff: Color::rgb(238, 228, 220), // Little white sock cuffs
            skin: Color::rgb(186, 152, 212),     // Soft demonic lilac-violet skin
            pauldron: None,
            skirt: SkirtStyle::MiniSkirt,
            chest_detail: ChestDetail::None,
            idle_r_arm: 0.24, // Floating ember orb in right hand
            idle_l_arm: -0.06,
        },
        ChampionId::Rick => HeroStyle {
            hs: 1.02,
            bw: 0.94,
            // Classic Merlin / Gandalf Blue Wizard Robes + Starry Gold Trim!
            body: Color::rgb(46, 72, 178),       // Classic royal wizard blue robes
            body_dark: Color::rgb(28, 44, 122),  // Deep midnight-blue robe shadow
            trim: Color::rgb(232, 198, 78),      // Starry gold wizard trim
            sleeve: Color::rgb(42, 66, 166),
            cuff: Color::rgb(232, 198, 78),      // Gold wizard cuffs
            leg: Color::rgb(34, 48, 118),
            knee: None,
            boot: Color::rgb(78, 56, 38),
            boot_cuff: Color::rgb(58, 42, 28),
            skin: Color::rgb(214, 180, 148),
            pauldron: None,
            skirt: SkirtStyle::LongRobe,
            chest_detail: ChestDetail::GoldTrimV,
            idle_r_arm: 0.24, // Holds glowing Blue Arcane Scepter upright!
            idle_l_arm: -0.05,
        },
        ChampionId::Jester => HeroStyle {
            hs: 0.97,
            bw: 0.88,
            // Iconic Harlequin Assassin: deep royal purple + bright crimson + gold diamond motley!
            body: Color::rgb(78, 34, 92),        // Deep harlequin purple doublet
            body_dark: Color::rgb(42, 20, 52),   // Shadow-plum trim
            trim: Color::rgb(238, 204, 92),      // Golden bells & harlequin diamond patches
            sleeve: Color::rgb(192, 42, 72),     // Vibrant crimson harlequin sleeves
            cuff: Color::rgb(238, 204, 92),      // Golden ruffled cuffs
            leg: Color::rgb(52, 26, 62),         // Dark harlequin hose
            knee: Some(Color::rgb(192, 42, 72)), // Crimson diamond kneecaps
            boot: Color::rgb(42, 22, 48),        // Pointed jester boots
            boot_cuff: Color::rgb(238, 204, 92), // Golden boot collars
            skin: Color::rgb(236, 232, 238),     // Theatrical white harlequin mask/face
            pauldron: None,
            skirt: SkirtStyle::None,
            chest_detail: ChestDetail::DragonScales,
            idle_r_arm: 0.24,
            idle_l_arm: 0.20,
        },
        ChampionId::Sorora => HeroStyle {
            hs: 0.96,
            bw: 0.84,
            // Feminine Kemonomimi Enchanter: pearl-cream & soft lavender dress + warm chestnut-brown hair!
            body: Color::rgb(236, 226, 240),
            body_dark: Color::rgb(138, 98, 178),
            trim: Color::rgb(232, 192, 86),
            sleeve: Color::rgb(224, 188, 158),   // Graceful bare arms
            cuff: Color::rgb(148, 110, 188),     // Cute lavender-gold wristlets
            leg: Color::rgb(224, 188, 158),      // Exposed thighs above tall boots
            knee: None,
            boot: Color::rgb(108, 74, 52),       // Warm chestnut leather boots
            boot_cuff: Color::rgb(236, 226, 240), // Soft cream folded boot cuffs
            skin: Color::rgb(224, 188, 158),
            pauldron: Some(Color::rgb(138, 98, 178)), // Soft violet puffed dress-shoulder sleeves
            skirt: SkirtStyle::MiniSkirt,
            chest_detail: ChestDetail::None,
            idle_r_arm: 0.22,
            idle_l_arm: -0.04,
        },
        ChampionId::Pathovic => HeroStyle {
            hs: 1.14,
            bw: 1.24,
            // Massive muscular Executioner Colossus: bare scarred chest/arms + dark iron-leather harness + crimson trim!
            body: Color::rgb(178, 146, 126),     // Huge weathered muscular bare torso
            body_dark: Color::rgb(52, 48, 52),   // Heavy charcoal-iron executioner belt
            trim: Color::rgb(58, 54, 58),        // Dark iron-leather chest cross-strap
            sleeve: Color::rgb(178, 146, 126),   // Massive bare muscular arms
            cuff: Color::rgb(64, 68, 74),        // Riveted dark-iron executioner gauntlets
            leg: Color::rgb(48, 46, 52),         // Heavy charcoal executioner trousers
            knee: Some(Color::rgb(164, 46, 44)), // Crimson-iron executioner kneeguards
            boot: Color::rgb(44, 38, 38),        // Heavy iron-shod boots
            boot_cuff: Color::rgb(78, 82, 88),   // Steel boot collars
            skin: Color::rgb(178, 146, 126),
            pauldron: Some(Color::rgb(62, 66, 72)), // Brutal dark-iron shoulder plates
            skirt: SkirtStyle::None,
            chest_detail: ChestDetail::CrossStraps,
            idle_r_arm: 0.24, // Massive Executioner's Cleaver Greataxe held ready!
            idle_l_arm: -0.08,
        },
    }
}

fn build_osrs_rig(champ: ChampionId, team: Team) -> ChampionRigMeshes {
    let st = style_for(champ);
    let hs = st.hs;
    let bw = st.bw;

    // Team accent color (used for team plumes/details; team capes removed so silhouettes & backs stay crisp)
    let (cape_col, _cape_trim) = match team {
        Team::Blue => (Color::rgb(42, 102, 196), Color::rgb(218, 188, 84)),
        Team::Red => (Color::rgb(174, 38, 34), Color::rgb(52, 44, 44)),
        Team::Neutral => (Color::rgb(168, 144, 68), Color::rgb(212, 198, 144)),
    };

    // Authentic slender OSRS human proportions (total height ~2.12m * hs)
    let hip_y = 1.00 * hs;
    let shoulder_y = 1.56 * hs;
    let neck_y = 1.64 * hs;
    let shoulder_z = 0.275 * bw;
    let leg_z = 0.125 * bw;
    let cape_y = 1.60 * hs;
    let cape_x = -0.145 * bw;

    // =========================================================================
    // 1. TORSO + PELVIS + SKIRT/ROBE + PAULDRONS (origin at hip_y)
    // =========================================================================
    let mut tb = MeshBuilder::with_capacity(220);

    // Solid pelvis connecting both hips seamlessly
    tb.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(0.0, -0.09 * hs, 0.0), rx: 0.13 * bw, rz: 0.19 * bw, color: st.leg },
            LoftRing { center: Vec3::new(0.01, 0.03 * hs, 0.0), rx: 0.145 * bw, rz: 0.215 * bw, color: st.leg },
        ],
        6,
        0.0,
        true,
        true,
    );

    // Skirt / Robe / Platebody waist flare
    match st.skirt {
        SkirtStyle::LongRobe => {
            // Flared OSRS Wizard / Ahrim robe bottom down to ankles
            tb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(0.0, -0.78 * hs, 0.0), rx: 0.29 * bw, rz: 0.34 * bw, color: st.trim },
                    LoftRing { center: Vec3::new(0.0, -0.72 * hs, 0.0), rx: 0.28 * bw, rz: 0.33 * bw, color: st.body_dark },
                    LoftRing { center: Vec3::new(0.0, -0.36 * hs, 0.0), rx: 0.22 * bw, rz: 0.27 * bw, color: st.body },
                    LoftRing { center: Vec3::new(0.0, 0.02 * hs, 0.0), rx: 0.155 * bw, rz: 0.21 * bw, color: st.body },
                ],
                8,
                0.0,
                true,
                true,
            );
            if st.chest_detail == ChestDetail::DragonScales {
                // Ahrim-style geometric diamond patches on robe skirt
                for row in 0..2 {
                    let y = (-0.54 + row as f32 * 0.24) * hs;
                    let r = (0.26 - row as f32 * 0.04) * bw;
                    for k in [-0.55_f32, 0.0, 0.55] {
                        let m = Mat4::from_translation(Vec3::new(r * k.cos(), y, r * k.sin()))
                            * Mat4::from_rotation_y(-k + std::f32::consts::FRAC_PI_2);
                        push_diamond_patch(&mut tb, m, 0.065 * bw, 0.085 * hs, st.trim);
                    }
                }
            }
        }
        SkirtStyle::MonkRobe => {
            // Wide, loose Buddhist kasaya robe flaring generously down to below the knees
            // so bare ankles and sandals remain cleanly visible underneath!
            tb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(0.0, -0.58 * hs, 0.0), rx: 0.30 * bw, rz: 0.36 * bw, color: st.body_dark },
                    LoftRing { center: Vec3::new(0.0, -0.52 * hs, 0.0), rx: 0.29 * bw, rz: 0.35 * bw, color: st.body },
                    LoftRing { center: Vec3::new(0.0, -0.24 * hs, 0.0), rx: 0.24 * bw, rz: 0.30 * bw, color: st.body },
                    LoftRing { center: Vec3::new(0.0, 0.04 * hs, 0.0), rx: 0.19 * bw, rz: 0.25 * bw, color: st.body },
                ],
                8,
                0.0,
                true,
                true,
            );
        }
        SkirtStyle::MiniSkirt => {
            // Short flared fantasy battle-skirt with generous hip clearance so upper thighs never clip through!
            tb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(0.0, -0.27 * hs, 0.0), rx: 0.275 * bw, rz: 0.335 * bw, color: st.trim },
                    LoftRing { center: Vec3::new(0.0, -0.23 * hs, 0.0), rx: 0.270 * bw, rz: 0.330 * bw, color: st.body_dark },
                    LoftRing { center: Vec3::new(0.0, -0.09 * hs, 0.0), rx: 0.235 * bw, rz: 0.295 * bw, color: st.body },
                    LoftRing { center: Vec3::new(0.0, 0.05 * hs, 0.0), rx: 0.165 * bw, rz: 0.225 * bw, color: st.body },
                ],
                8,
                0.0,
                true,
                true,
            );
        }
        SkirtStyle::None => {}
    }

    // Belt / Waist seam
    tb.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(0.01, 0.04 * hs, 0.0), rx: 0.158 * bw, rz: 0.215 * bw, color: st.body_dark },
            LoftRing { center: Vec3::new(0.01, 0.10 * hs, 0.0), rx: 0.156 * bw, rz: 0.212 * bw, color: st.body_dark },
        ],
        6,
        0.0,
        false,
        false,
    );

    // Sculpted OSRS Chest (pinched waist -> convex sternum -> sloped shoulders -> collar)
    if champ == ChampionId::Mongo {
        // Asymmetric Buddhist monk kasaya: bare right shoulder/upper chest + wide loose saffron wrap over left shoulder!
        tb.push_loft_solid(
            &[
                LoftRing { center: Vec3::new(0.01 * bw, 0.10 * hs, 0.0), rx: 0.195 * bw, rz: 0.255 * bw, color: st.body },
                LoftRing { center: Vec3::new(0.03 * bw, 0.34 * hs, 0.0), rx: 0.215 * bw, rz: 0.285 * bw, color: st.body },
                LoftRing { center: Vec3::new(0.025 * bw, 0.54 * hs, 0.0), rx: 0.185 * bw, rz: 0.285 * bw, color: st.skin },
                LoftRing { center: Vec3::new(0.005 * bw, 0.64 * hs, 0.0), rx: 0.120 * bw, rz: 0.195 * bw, color: st.skin },
            ],
            8,
            0.0,
            false,
            true,
        );
        // Sleek, fitted saffron robe wrap sweeping over the LEFT shoulder (-Z) without protruding into the cape
        let drape = Mat4::from_translation(Vec3::new(0.03 * bw, 0.43 * hs, -0.09 * bw))
            * Mat4::from_rotation_x(-0.48);
        tb.push_oriented_box_solid(
            drape,
            Vec3::new(0.165 * bw, 0.22 * hs, 0.145 * bw),
            Vec3::new(0.145 * bw, 0.22 * hs, 0.125 * bw),
            st.body,
        );
        let fold = Mat4::from_translation(Vec3::new(0.02 * bw, 0.51 * hs, -0.175 * bw))
            * Mat4::from_rotation_x(-0.22);
        tb.push_oriented_box_solid(
            fold,
            Vec3::new(0.145 * bw, 0.11 * hs, 0.095 * bw),
            Vec3::new(0.125 * bw, 0.11 * hs, 0.075 * bw),
            st.body_dark,
        );
    } else if champ == ChampionId::Kitena {
        // Stylized feminine hourglass silhouette: cinched bare waist + sculpted frost-blue bodice + smooth neckline
        tb.push_loft_solid(
            &[
                LoftRing { center: Vec3::new(0.01 * bw, 0.08 * hs, 0.0), rx: 0.115 * bw, rz: 0.160 * bw, color: st.skin },
                LoftRing { center: Vec3::new(0.012 * bw, 0.19 * hs, 0.0), rx: 0.106 * bw, rz: 0.150 * bw, color: st.skin },
                LoftRing { center: Vec3::new(0.020 * bw, 0.22 * hs, 0.0), rx: 0.128 * bw, rz: 0.185 * bw, color: st.body_dark },
                LoftRing { center: Vec3::new(0.052 * bw, 0.37 * hs, 0.0), rx: 0.168 * bw, rz: 0.232 * bw, color: st.body },
                LoftRing { center: Vec3::new(0.025 * bw, 0.49 * hs, 0.0), rx: 0.142 * bw, rz: 0.232 * bw, color: st.body },
                LoftRing { center: Vec3::new(0.012 * bw, 0.56 * hs, 0.0), rx: 0.132 * bw, rz: 0.215 * bw, color: st.skin },
                LoftRing { center: Vec3::new(0.005 * bw, 0.63 * hs, 0.0), rx: 0.092 * bw, rz: 0.150 * bw, color: st.skin },
            ],
            8,
            0.0,
            false,
            true,
        );
        // Subtle natural bust contour integrated smoothly into the bodice
        for sign in [-1.0_f32, 1.0] {
            let bm = Mat4::from_translation(Vec3::new(0.145 * bw, 0.375 * hs, sign * 0.088 * bw))
                * Mat4::from_rotation_z(-0.22);
            tb.push_loft_solid_transformed(
                bm,
                &[
                    LoftRing { center: Vec3::new(-0.04 * bw, 0.0, 0.0), rx: 0.072 * bw, rz: 0.078 * bw, color: st.body },
                    LoftRing { center: Vec3::new(0.032 * bw, 0.0, 0.0), rx: 0.052 * bw, rz: 0.058 * bw, color: st.body },
                    LoftRing { center: Vec3::new(0.068 * bw, -0.006 * hs, 0.0), rx: 0.022 * bw, rz: 0.026 * bw, color: st.body },
                ],
                6,
                0.0,
                false,
                true,
            );
        }
    } else if champ == ChampionId::Berso {
        // Dedicated Clint Eastwood Spaghetti Western Poncho torso (single clean loft -> zero neck z-fighting!)
        // Lower shirt/waist below the poncho
        tb.push_loft_solid(
            &[
                LoftRing { center: Vec3::new(0.01 * bw, 0.08 * hs, 0.0), rx: 0.145 * bw, rz: 0.195 * bw, color: st.body_dark },
                LoftRing { center: Vec3::new(0.015 * bw, 0.22 * hs, 0.0), rx: 0.155 * bw, rz: 0.210 * bw, color: st.sleeve },
            ],
            8,
            0.0,
            false,
            false,
        );
        // Wide draped Western poncho flaring cleanly over shoulders & chest with woven stripe + gold trim
        tb.push_loft_solid(
            &[
                LoftRing { center: Vec3::new(0.015 * bw, 0.18 * hs, 0.0), rx: 0.245 * bw, rz: 0.345 * bw, color: st.trim },
                LoftRing { center: Vec3::new(0.018 * bw, 0.24 * hs, 0.0), rx: 0.242 * bw, rz: 0.340 * bw, color: st.body_dark },
                LoftRing { center: Vec3::new(0.020 * bw, 0.36 * hs, 0.0), rx: 0.228 * bw, rz: 0.330 * bw, color: st.body },
                LoftRing { center: Vec3::new(0.015 * bw, 0.52 * hs, 0.0), rx: 0.185 * bw, rz: 0.295 * bw, color: st.body },
                LoftRing { center: Vec3::new(0.005 * bw, 0.62 * hs, 0.0), rx: 0.118 * bw, rz: 0.175 * bw, color: st.body_dark },
            ],
            8,
            0.0,
            true,
            true,
        );
        // Signature pointed V-drape front & back flaps hanging below the poncho hem
        for sign in [-1.0_f32, 1.0] {
            let flap = Mat4::from_translation(Vec3::new(sign * 0.235 * bw, 0.13 * hs, 0.0))
                * Mat4::from_rotation_y(if sign > 0.0 {
                    std::f32::consts::FRAC_PI_2
                } else {
                    -std::f32::consts::FRAC_PI_2
                });
            let pts = [
                Vec2::new(-0.155 * bw, 0.09 * hs),
                Vec2::new(0.155 * bw, 0.09 * hs),
                Vec2::new(0.0, -0.14 * hs),
            ];
            tb.push_beveled_plate(flap, &pts, Vec2::new(0.0, 0.01 * hs), 0.022, 0.005, st.body, st.trim);
        }
        // Brass gunbelt buckle
        let bm = Mat4::from_translation(Vec3::new(0.165 * bw, 0.07 * hs, 0.0));
        tb.push_oriented_box_solid(
            bm,
            Vec3::new(0.024, 0.042 * hs, 0.062 * bw),
            Vec3::new(0.024, 0.042 * hs, 0.062 * bw),
            st.trim,
        );
    } else if champ == ChampionId::Pyra {
        // Simple cute A-line dark-crimson dress + cream collar + adorable bunny backpack on her back!
        tb.push_loft_solid(
            &[
                LoftRing { center: Vec3::new(0.01 * bw, 0.08 * hs, 0.0), rx: 0.145 * bw, rz: 0.195 * bw, color: st.body },
                LoftRing { center: Vec3::new(0.02 * bw, 0.34 * hs, 0.0), rx: 0.155 * bw, rz: 0.215 * bw, color: st.body },
                LoftRing { center: Vec3::new(0.015 * bw, 0.54 * hs, 0.0), rx: 0.145 * bw, rz: 0.220 * bw, color: st.body },
                LoftRing { center: Vec3::new(0.008 * bw, 0.62 * hs, 0.0), rx: 0.115 * bw, rz: 0.170 * bw, color: st.trim },
            ],
            8,
            0.0,
            false,
            true,
        );
        // Cute plush white/pastel-pink bunny backpack ("mochilita de conejo") on her back!
        let bunny_col = Color::rgb(242, 234, 238);
        let bunny_pink = Color::rgb(238, 146, 170);
        let bp_m = Mat4::from_translation(Vec3::new(-0.20 * bw, 0.30 * hs, 0.0));
        tb.push_loft_solid_transformed(
            bp_m,
            &[
                LoftRing { center: Vec3::new(0.0, -0.14 * hs, 0.0), rx: 0.085 * bw, rz: 0.115 * bw, color: bunny_col },
                LoftRing { center: Vec3::new(0.0, 0.0, 0.0), rx: 0.105 * bw, rz: 0.135 * bw, color: bunny_col },
                LoftRing { center: Vec3::new(0.0, 0.13 * hs, 0.0), rx: 0.075 * bw, rz: 0.095 * bw, color: bunny_col },
            ],
            7,
            0.0,
            true,
            true,
        );
        // Tiny pink bunny nose/ribbon button on backpack
        tb.push_oriented_box_solid(
            Mat4::from_translation(Vec3::new(-0.305 * bw, 0.32 * hs, 0.0)),
            Vec3::new(0.014, 0.024 * hs, 0.032 * bw),
            Vec3::new(0.014, 0.024 * hs, 0.032 * bw),
            bunny_pink,
        );
        // Twin tall adorable bunny ears peeking up behind her shoulders!
        for sign in [-1.0_f32, 1.0] {
            let em = Mat4::from_translation(Vec3::new(-0.20 * bw, 0.44 * hs, sign * 0.068 * bw))
                * Mat4::from_rotation_x(sign * -0.18)
                * Mat4::from_rotation_z(0.16);
            tb.push_loft_solid_transformed(
                em,
                &[
                    LoftRing { center: Vec3::ZERO, rx: 0.032 * bw, rz: 0.036 * bw, color: bunny_col },
                    LoftRing { center: Vec3::new(0.0, 0.14 * hs, 0.0), rx: 0.036 * bw, rz: 0.042 * bw, color: bunny_pink },
                    LoftRing { center: Vec3::new(0.0, 0.25 * hs, 0.0), rx: 0.018 * bw, rz: 0.022 * bw, color: bunny_col },
                ],
                6,
                0.0,
                false,
                true,
            );
        }
    } else if champ == ChampionId::Sorora {
        // Feminine fitted enchanter bodice: cinched lavender waist sash + pearl-cream dress + bare collarbone!
        tb.push_loft_solid(
            &[
                LoftRing { center: Vec3::new(0.01 * bw, 0.08 * hs, 0.0), rx: 0.118 * bw, rz: 0.165 * bw, color: st.body_dark },
                LoftRing { center: Vec3::new(0.015 * bw, 0.17 * hs, 0.0), rx: 0.116 * bw, rz: 0.162 * bw, color: st.body_dark },
                LoftRing { center: Vec3::new(0.022 * bw, 0.22 * hs, 0.0), rx: 0.128 * bw, rz: 0.184 * bw, color: st.body },
                LoftRing { center: Vec3::new(0.048 * bw, 0.37 * hs, 0.0), rx: 0.162 * bw, rz: 0.226 * bw, color: st.body },
                LoftRing { center: Vec3::new(0.024 * bw, 0.48 * hs, 0.0), rx: 0.140 * bw, rz: 0.224 * bw, color: st.body },
                LoftRing { center: Vec3::new(0.012 * bw, 0.55 * hs, 0.0), rx: 0.128 * bw, rz: 0.205 * bw, color: st.skin },
                LoftRing { center: Vec3::new(0.005 * bw, 0.63 * hs, 0.0), rx: 0.090 * bw, rz: 0.146 * bw, color: st.skin },
            ],
            8,
            0.0,
            false,
            true,
        );
        // Cute small golden celestial clasp at neckline + lavender ribbon bow at the back of her waist
        tb.push_oriented_box_solid(
            Mat4::from_translation(Vec3::new(0.155 * bw, 0.465 * hs, 0.0)),
            Vec3::new(0.016, 0.028 * hs, 0.028 * bw),
            Vec3::new(0.012, 0.022 * hs, 0.022 * bw),
            st.trim,
        );
        for sign in [-1.0_f32, 1.0] {
            let bow = Mat4::from_translation(Vec3::new(-0.135 * bw, 0.13 * hs, sign * 0.055 * bw))
                * Mat4::from_rotation_y(sign * 0.35)
                * Mat4::from_rotation_x(sign * 0.25);
            tb.push_oriented_box_solid(
                bow,
                Vec3::new(0.022, 0.044 * hs, 0.056 * bw),
                Vec3::new(0.018, 0.034 * hs, 0.046 * bw),
                st.body_dark,
            );
        }
    } else {
        tb.push_loft_solid(
            &[
                LoftRing { center: Vec3::new(0.01 * bw, 0.10 * hs, 0.0), rx: 0.15 * bw, rz: 0.205 * bw, color: st.body },
                LoftRing { center: Vec3::new(0.03 * bw, 0.34 * hs, 0.0), rx: 0.185 * bw, rz: 0.255 * bw, color: st.body },
                LoftRing { center: Vec3::new(0.025 * bw, 0.54 * hs, 0.0), rx: 0.175 * bw, rz: 0.275 * bw, color: st.body },
                LoftRing { center: Vec3::new(0.005 * bw, 0.64 * hs, 0.0), rx: 0.115 * bw, rz: 0.185 * bw, color: st.body },
            ],
            8,
            0.0,
            false,
            true,
        );
    }

    // Catch-o's stout, chubby beveled metallic baseball catcher torso + padded navy/red chest protector!
    if champ == ChampionId::Catcho {
        // Chunky rounded-bevel retro steel robot barrel-torso (softer OSRS silhouette, not a sharp cube!)
        tb.push_loft_solid(
            &[
                LoftRing { center: Vec3::new(0.01 * bw, 0.08 * hs, 0.0), rx: 0.175 * bw, rz: 0.235 * bw, color: Color::rgb(138, 148, 162) },
                LoftRing { center: Vec3::new(0.025 * bw, 0.24 * hs, 0.0), rx: 0.218 * bw, rz: 0.275 * bw, color: st.body },
                LoftRing { center: Vec3::new(0.020 * bw, 0.44 * hs, 0.0), rx: 0.208 * bw, rz: 0.268 * bw, color: Color::rgb(188, 198, 210) },
                LoftRing { center: Vec3::new(0.008 * bw, 0.59 * hs, 0.0), rx: 0.165 * bw, rz: 0.225 * bw, color: st.body },
            ],
            8,
            0.0,
            true,
            true,
        );
        // Classic padded baseball catcher chest protector (navy with red ribs)
        let pad_m = Mat4::from_translation(Vec3::new(0.220 * bw, 0.35 * hs, 0.0));
        tb.push_oriented_box_solid(
            pad_m,
            Vec3::new(0.028 * bw, 0.175 * hs, 0.155 * bw),
            Vec3::new(0.024 * bw, 0.175 * hs, 0.145 * bw),
            st.body_dark,
        );
        for dy in [0.27_f32, 0.35, 0.43] {
            let rib = Mat4::from_translation(Vec3::new(0.246 * bw, dy * hs, 0.0));
            tb.push_oriented_box_solid(
                rib,
                Vec3::new(0.012 * bw, 0.020 * hs, 0.128 * bw),
                Vec3::new(0.012 * bw, 0.020 * hs, 0.128 * bw),
                st.trim,
            );
        }
    }

    // Distinct OSRS flat geometric chest emblems (zero texture needed, 100% RuneScape charm!)
    match st.chest_detail {
        ChestDetail::None => {}
        ChestDetail::DragonScales => {
            // Exact Green/Blue d'hide diamond scales pattern from ref_range!
            let coords = [
                (0.0, 0.44),
                (-0.09, 0.48),
                (0.09, 0.48),
                (-0.08, 0.30),
                (0.08, 0.30),
                (0.0, 0.22),
            ];
            for (dz, dy) in coords {
                let m = Mat4::from_translation(Vec3::new(0.195 * bw, dy * hs, dz * bw))
                    * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2);
                push_diamond_patch(&mut tb, m, 0.048 * bw, 0.068 * hs, st.trim);
            }
        }
        ChestDetail::GoldTrimV => {
            // Rune (g) / Cleric / Monk golden V-trim & belt buckle
            for sign in [-1.0_f32, 1.0] {
                let m = Mat4::from_translation(Vec3::new(0.185 * bw, 0.44 * hs, sign * 0.075 * bw))
                    * Mat4::from_rotation_x(sign * 0.42);
                tb.push_oriented_box_solid(m, Vec3::new(0.022, 0.16 * hs, 0.024 * bw), Vec3::new(0.022, 0.16 * hs, 0.024 * bw), st.trim);
            }
            let bm = Mat4::from_translation(Vec3::new(0.168 * bw, 0.07 * hs, 0.0));
            tb.push_oriented_box_solid(bm, Vec3::new(0.022, 0.04 * hs, 0.055 * bw), Vec3::new(0.022, 0.04 * hs, 0.055 * bw), st.trim);
        }
        ChestDetail::CrossStraps => {
            // Raised cleanly outside chest loft (rx=0.185*bw) so it NEVER z-fights with bare skin!
            let m = Mat4::from_translation(Vec3::new(0.206 * bw, 0.36 * hs, 0.0))
                * Mat4::from_rotation_x(0.55);
            tb.push_oriented_box_solid(m, Vec3::new(0.016, 0.27 * hs, 0.036 * bw), Vec3::new(0.016, 0.27 * hs, 0.036 * bw), st.trim);
        }
    }

    // Rounded OSRS dome pauldrons OR sculpted natural shoulder caps/deltoids so EVERY hero's arm-to-torso seam looks seamless!
    if let Some(p_col) = st.pauldron {
        let ps = if st.skirt == SkirtStyle::MiniSkirt { 0.76 } else { 1.0 };
        for sign in [-1.0_f32, 1.0] {
            let pm = Mat4::from_translation(Vec3::new(0.0, 0.53 * hs, sign * 0.265 * bw))
                * Mat4::from_rotation_x(sign * -0.45);
            tb.push_loft_solid_transformed(
                pm,
                &[
                    LoftRing { center: Vec3::new(0.0, -0.14 * hs * ps, 0.0), rx: 0.155 * bw * ps, rz: 0.145 * bw * ps, color: p_col },
                    LoftRing { center: Vec3::new(0.0, 0.02 * hs * ps, 0.0), rx: 0.145 * bw * ps, rz: 0.135 * bw * ps, color: p_col },
                    LoftRing { center: Vec3::new(0.0, 0.11 * hs * ps, 0.0), rx: 0.075 * bw * ps, rz: 0.075 * bw * ps, color: p_col },
                ],
                6,
                0.0,
                true,
                true,
            );
        }
    } else {
        // Subtle rounded deltoid / sleeve shoulder cap wrapping cleanly OUTSIDE the arm top (zero z-fighting!)
        let ps = if champ == ChampionId::Pyra { 0.70 } else { 0.76 };
        for sign in [-1.0_f32, 1.0] {
            let cap_col = if champ == ChampionId::Mongo {
                if sign > 0.0 { st.skin } else { st.body }
            } else if champ == ChampionId::Berso {
                st.body
            } else {
                st.sleeve
            };
            let pm = Mat4::from_translation(Vec3::new(0.005 * bw, 0.548 * hs, sign * 0.270 * bw))
                * Mat4::from_rotation_x(sign * -0.42);
            tb.push_loft_solid_transformed(
                pm,
                &[
                    LoftRing { center: Vec3::new(0.0, -0.105 * hs * ps, 0.0), rx: 0.156 * bw * ps, rz: 0.150 * bw * ps, color: cap_col },
                    LoftRing { center: Vec3::new(0.0, 0.02 * hs * ps, 0.0), rx: 0.152 * bw * ps, rz: 0.145 * bw * ps, color: cap_col },
                    LoftRing { center: Vec3::new(0.0, 0.10 * hs * ps, 0.0), rx: 0.078 * bw * ps, rz: 0.078 * bw * ps, color: cap_col },
                ],
                6,
                0.0,
                true,
                true,
            );
        }
    }

    tb.compute_osrs_normals(65.0);

    // =========================================================================
    // 2. NECK + SCULPTED OSRS HEAD + EYES + AUTHENTIC HELMS/HATS (origin at neck)
    // =========================================================================
    let mut hb = MeshBuilder::with_capacity(140);

    // Visible neck (critical OSRS silhouette trait!)
    hb.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(0.0, -0.02 * hs, 0.0), rx: 0.078 * bw, rz: 0.078 * bw, color: st.skin },
            LoftRing { center: Vec3::new(0.01, 0.10 * hs, 0.0), rx: 0.068 * bw, rz: 0.068 * bw, color: st.skin },
        ],
        6,
        0.0,
        false,
        false,
    );

    // Sculpted OSRS head: pointed chin -> cheeks -> temples -> rounded cranium
    let show_face = !matches!(champ, ChampionId::Pathovic | ChampionId::Catcho | ChampionId::Jester);
    hb.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(0.04 * bw, 0.09 * hs, 0.0), rx: 0.085 * bw, rz: 0.075 * bw, color: st.skin },
            LoftRing { center: Vec3::new(0.025 * bw, 0.18 * hs, 0.0), rx: 0.125 * bw, rz: 0.118 * bw, color: st.skin },
            LoftRing { center: Vec3::new(0.015 * bw, 0.30 * hs, 0.0), rx: 0.132 * bw, rz: 0.125 * bw, color: st.skin },
            LoftRing { center: Vec3::new(0.0, 0.40 * hs, 0.0), rx: 0.095 * bw, rz: 0.095 * bw, color: st.skin },
        ],
        7,
        0.0,
        true,
        true,
    );

    // Classic OSRS twin dark slit eyes flush against the face (never bulging like goggles!)
    if show_face {
        for sign in [-1.0_f32, 1.0] {
            let em = Mat4::from_translation(Vec3::new(0.130 * bw, 0.245 * hs, sign * 0.044 * bw))
                * Mat4::from_rotation_y(sign * -0.28);
            hb.push_oriented_box_solid(
                em,
                Vec3::new(0.008, 0.011 * hs, 0.021 * bw),
                Vec3::new(0.008, 0.007 * hs, 0.018 * bw),
                Color::rgb(18, 16, 16),
            );
        }
    }

    match champ {
        ChampionId::Walldo => {
            // Rugged bare-headed muscular warrior: short dark-brown hair (raised cleanly above skull) + thick jaw beard
            let hair = Color::rgb(62, 44, 30);
            hb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(-0.012 * bw, 0.29 * hs, 0.0), rx: 0.148 * bw, rz: 0.144 * bw, color: hair },
                    LoftRing { center: Vec3::new(-0.008 * bw, 0.435 * hs, 0.0), rx: 0.126 * bw, rz: 0.124 * bw, color: hair },
                ],
                7,
                0.0,
                false,
                true,
            );
            // Heavy squared warrior jaw beard
            let bm = Mat4::from_translation(Vec3::new(0.085 * bw, 0.12 * hs, 0.0));
            hb.push_oriented_box_solid(
                bm,
                Vec3::new(0.055 * bw, 0.065 * hs, 0.085 * bw),
                Vec3::new(0.065 * bw, 0.065 * hs, 0.095 * bw),
                hair,
            );
            let _ = cape_col;
        }
        ChampionId::Catcho => {
            // Rounded-bevel retro steel robot head (8-sided chamfered shape) + glowing cyan visor + BACKWARDS baseball cap!
            hb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(0.01 * bw, 0.08 * hs, 0.0), rx: 0.132 * bw, rz: 0.138 * bw, color: Color::rgb(136, 146, 160) },
                    LoftRing { center: Vec3::new(0.015 * bw, 0.18 * hs, 0.0), rx: 0.162 * bw, rz: 0.168 * bw, color: st.body },
                    LoftRing { center: Vec3::new(0.012 * bw, 0.31 * hs, 0.0), rx: 0.160 * bw, rz: 0.166 * bw, color: Color::rgb(196, 206, 218) },
                    LoftRing { center: Vec3::new(0.008 * bw, 0.38 * hs, 0.0), rx: 0.138 * bw, rz: 0.144 * bw, color: st.body },
                ],
                8,
                0.0,
                true,
                true,
            );
            // Dark visor screen + twin bright cyan-blue LED eyes
            let vm = Mat4::from_translation(Vec3::new(0.162 * bw, 0.245 * hs, 0.0));
            hb.push_oriented_box_solid(
                vm,
                Vec3::new(0.016 * bw, 0.044 * hs, 0.112 * bw),
                Vec3::new(0.016 * bw, 0.044 * hs, 0.112 * bw),
                Color::rgb(20, 26, 36),
            );
            for sign in [-1.0_f32, 1.0] {
                let em = Mat4::from_translation(Vec3::new(0.176 * bw, 0.245 * hs, sign * 0.044 * bw));
                hb.push_oriented_box_solid(
                    em,
                    Vec3::new(0.010 * bw, 0.022 * hs, 0.024 * bw),
                    Vec3::new(0.010 * bw, 0.022 * hs, 0.024 * bw),
                    Color::rgb(82, 224, 255),
                );
            }
            // Classic baseball cap worn BACKWARDS (navy dome + red button + visor brim pointing to -X!)
            hb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(0.005 * bw, 0.345 * hs, 0.0), rx: 0.168 * bw, rz: 0.172 * bw, color: st.body_dark },
                    LoftRing { center: Vec3::new(0.005 * bw, 0.435 * hs, 0.0), rx: 0.148 * bw, rz: 0.152 * bw, color: st.body_dark },
                    LoftRing { center: Vec3::new(0.005 * bw, 0.475 * hs, 0.0), rx: 0.052 * bw, rz: 0.052 * bw, color: st.trim },
                ],
                8,
                0.0,
                true,
                true,
            );
            // Backwards cap brim sticking cleanly out behind his head (-X)
            let brim_m = Mat4::from_translation(Vec3::new(-0.200 * bw, 0.350 * hs, 0.0))
                * Mat4::from_rotation_z(0.12);
            hb.push_oriented_box_solid(
                brim_m,
                Vec3::new(0.112 * bw, 0.018 * hs, 0.130 * bw),
                Vec3::new(0.092 * bw, 0.018 * hs, 0.110 * bw),
                st.trim,
            );
        }
        ChampionId::Pathovic => {
            // Classic Medieval Executioner's Cloth Hood: dark charcoal burlap/cloth hood with draped
            // pointed tail sweeping back, subtle crimson stitch seam, and dark eye-holes!
            let hood = Color::rgb(42, 38, 44);
            let hood_dark = Color::rgb(26, 22, 28);
            let hood_hi = Color::rgb(58, 52, 62);
            let stitch = Color::rgb(156, 44, 42);
            // Fitted cloth hood draping over head & neck (cleanly outside skull, zero z-fighting!)
            hb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(0.004 * bw, -0.02 * hs, 0.0), rx: 0.172 * bw, rz: 0.176 * bw, color: hood_dark },
                    LoftRing { center: Vec3::new(0.012 * bw, 0.12 * hs, 0.0), rx: 0.164 * bw, rz: 0.162 * bw, color: hood },
                    LoftRing { center: Vec3::new(0.015 * bw, 0.28 * hs, 0.0), rx: 0.168 * bw, rz: 0.164 * bw, color: hood },
                    LoftRing { center: Vec3::new(0.004 * bw, 0.42 * hs, 0.0), rx: 0.146 * bw, rz: 0.142 * bw, color: hood_hi },
                    LoftRing { center: Vec3::new(-0.045 * bw, 0.50 * hs, 0.0), rx: 0.105 * bw, rz: 0.102 * bw, color: hood },
                ],
                8,
                0.0,
                true,
                true,
            );
            // Iconic drooping pointed cloth executioner tail hanging down the back of his head!
            hb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(-0.045 * bw, 0.49 * hs, 0.0), rx: 0.098 * bw, rz: 0.096 * bw, color: hood },
                    LoftRing { center: Vec3::new(-0.165 * bw, 0.47 * hs, 0.0), rx: 0.072 * bw, rz: 0.074 * bw, color: hood_hi },
                    LoftRing { center: Vec3::new(-0.245 * bw, 0.35 * hs, 0.0), rx: 0.044 * bw, rz: 0.046 * bw, color: hood },
                    LoftRing { center: Vec3::new(-0.265 * bw, 0.21 * hs, 0.0), rx: 0.016 * bw, rz: 0.018 * bw, color: hood_dark },
                ],
                6,
                0.0,
                false,
                true,
            );
            // Subtle crimson cloth collar trim at the bottom hem of the hood
            hb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(0.004 * bw, -0.025 * hs, 0.0), rx: 0.178 * bw, rz: 0.182 * bw, color: stitch },
                    LoftRing { center: Vec3::new(0.004 * bw, 0.015 * hs, 0.0), rx: 0.176 * bw, rz: 0.180 * bw, color: stitch },
                ],
                8,
                0.0,
                false,
                false,
            );
            // Twin dark cut-out eye holes on the front of the cloth hood
            for sign in [-1.0_f32, 1.0] {
                let em = Mat4::from_translation(Vec3::new(0.168 * bw, 0.262 * hs, sign * 0.052 * bw))
                    * Mat4::from_rotation_y(sign * -0.22);
                hb.push_oriented_box_solid(
                    em,
                    Vec3::new(0.014, 0.024 * hs, 0.032 * bw),
                    Vec3::new(0.014, 0.020 * hs, 0.028 * bw),
                    Color::rgb(10, 8, 10),
                );
            }
        }
        ChampionId::Pyra => {
            // Cute demon girl: dark obsidian-plum bob haircut ("carre") + thick bangs ("flequillo") shading eyes + twin little violet demon horns!
            let hair = Color::rgb(36, 26, 36);
            let horn_col = Color::rgb(138, 62, 188);
            let horn_tip = Color::rgb(64, 26, 98);
            // Smooth rounded bob haircut down to chin level
            hb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(-0.022 * bw, 0.08 * hs, 0.0), rx: 0.148 * bw, rz: 0.168 * bw, color: hair },
                    LoftRing { center: Vec3::new(-0.018 * bw, 0.23 * hs, 0.0), rx: 0.156 * bw, rz: 0.168 * bw, color: hair },
                    LoftRing { center: Vec3::new(-0.008 * bw, 0.36 * hs, 0.0), rx: 0.152 * bw, rz: 0.158 * bw, color: hair },
                    LoftRing { center: Vec3::new(-0.005 * bw, 0.44 * hs, 0.0), rx: 0.108 * bw, rz: 0.112 * bw, color: hair },
                ],
                8,
                0.0,
                true,
                true,
            );
            // Thick straight front bangs ("flequillo") resting right over her brow/eyes so eyes barely peek out!
            let bangs_m = Mat4::from_translation(Vec3::new(0.126 * bw, 0.305 * hs, 0.0))
                * Mat4::from_rotation_z(-0.08);
            hb.push_oriented_box_solid(
                bangs_m,
                Vec3::new(0.028 * bw, 0.058 * hs, 0.128 * bw),
                Vec3::new(0.022 * bw, 0.058 * hs, 0.118 * bw),
                hair,
            );
            // Twin cute curved little demon horns sprouting from her head!
            for sign in [-1.0_f32, 1.0] {
                let hm = Mat4::from_translation(Vec3::new(0.025 * bw, 0.39 * hs, sign * 0.095 * bw))
                    * Mat4::from_rotation_x(sign * -0.42)
                    * Mat4::from_rotation_z(-0.22);
                hb.push_loft_solid_transformed(
                    hm,
                    &[
                        LoftRing { center: Vec3::ZERO, rx: 0.036 * bw, rz: 0.036 * bw, color: horn_col },
                        LoftRing { center: Vec3::new(0.015 * bw, 0.095 * hs, 0.0), rx: 0.024 * bw, rz: 0.024 * bw, color: horn_col },
                        LoftRing { center: Vec3::new(0.040 * bw, 0.175 * hs, 0.0), rx: 0.008 * bw, rz: 0.008 * bw, color: horn_tip },
                    ],
                    6,
                    0.0,
                    false,
                    true,
                );
            }
        }
        ChampionId::Rick => {
            // Classic Merlin / Gandalf Wizard: flowing white hair + long flowing white beard down his chest!
            // (His tall pointed blue wizard hat lives on Bone 2 so it grows dynamically taller with infinite AP stacks!)
            let white = Color::rgb(238, 240, 246);
            let silver = Color::rgb(204, 208, 218);
            // Flowing white hair around back & temples
            hb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(-0.045 * bw, 0.08 * hs, 0.0), rx: 0.145 * bw, rz: 0.165 * bw, color: silver },
                    LoftRing { center: Vec3::new(-0.025 * bw, 0.26 * hs, 0.0), rx: 0.152 * bw, rz: 0.158 * bw, color: white },
                    LoftRing { center: Vec3::new(-0.010 * bw, 0.38 * hs, 0.0), rx: 0.140 * bw, rz: 0.142 * bw, color: white },
                ],
                7,
                0.0,
                true,
                true,
            );
            // Long iconic Merlin / Gandalf white beard sweeping down over his chest!
            hb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(0.115 * bw, -0.34 * hs, 0.0), rx: 0.028 * bw, rz: 0.036 * bw, color: silver },
                    LoftRing { center: Vec3::new(0.125 * bw, -0.14 * hs, 0.0), rx: 0.072 * bw, rz: 0.095 * bw, color: white },
                    LoftRing { center: Vec3::new(0.118 * bw, 0.08 * hs, 0.0), rx: 0.095 * bw, rz: 0.118 * bw, color: white },
                    LoftRing { center: Vec3::new(0.105 * bw, 0.17 * hs, 0.0), rx: 0.082 * bw, rz: 0.105 * bw, color: white },
                ],
                6,
                0.0,
                true,
                true,
            );
        }
        ChampionId::Kitena => {
            // Ash-silver / platinum-white hair with sleek back sweep & high ponytail (zero blocky cheek boxes!)
            let hair = Color::rgb(208, 214, 222);
            let hair_tip = Color::rgb(174, 182, 194);
            hb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(-0.035 * bw, 0.15 * hs, 0.0), rx: 0.136 * bw, rz: 0.144 * bw, color: hair },
                    LoftRing { center: Vec3::new(-0.022 * bw, 0.34 * hs, 0.0), rx: 0.150 * bw, rz: 0.146 * bw, color: hair },
                    LoftRing { center: Vec3::new(-0.012 * bw, 0.435 * hs, 0.0), rx: 0.105 * bw, rz: 0.105 * bw, color: hair },
                ],
                7,
                0.0,
                true,
                true,
            );
            // Graceful tapered high ponytail sweeping back and down (bound with a frost-blue tie)
            hb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(-0.145 * bw, 0.35 * hs, 0.0), rx: 0.055 * bw, rz: 0.055 * bw, color: st.body },
                    LoftRing { center: Vec3::new(-0.205 * bw, 0.27 * hs, 0.0), rx: 0.078 * bw, rz: 0.088 * bw, color: hair },
                    LoftRing { center: Vec3::new(-0.215 * bw, 0.05 * hs, 0.0), rx: 0.062 * bw, rz: 0.076 * bw, color: hair },
                    LoftRing { center: Vec3::new(-0.195 * bw, -0.18 * hs, 0.0), rx: 0.026 * bw, rz: 0.036 * bw, color: hair_tip },
                ],
                6,
                0.0,
                true,
                true,
            );
            // Thin frost-blue circlet contrasting cleanly against her ash-white hair
            hb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(0.014 * bw, 0.335 * hs, 0.0), rx: 0.154 * bw, rz: 0.150 * bw, color: st.body },
                    LoftRing { center: Vec3::new(0.014 * bw, 0.360 * hs, 0.0), rx: 0.154 * bw, rz: 0.150 * bw, color: st.body },
                ],
                7,
                0.0,
                false,
                false,
            );
        }
        ChampionId::Berso => {
            // Classic Clint Eastwood wide-brim Stetson cowboy hat + dark band + rugged short jaw stubble!
            let hat_col = Color::rgb(78, 54, 34);
            let hat_dark = Color::rgb(52, 36, 24);
            // Wide slightly-curved cowboy brim
            hb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(0.015 * bw, 0.325 * hs, 0.0), rx: 0.315 * bw, rz: 0.305 * bw, color: hat_dark },
                    LoftRing { center: Vec3::new(0.015 * bw, 0.348 * hs, 0.0), rx: 0.315 * bw, rz: 0.305 * bw, color: hat_col },
                    LoftRing { center: Vec3::new(0.008 * bw, 0.355 * hs, 0.0), rx: 0.168 * bw, rz: 0.162 * bw, color: st.trim },
                    LoftRing { center: Vec3::new(0.008 * bw, 0.390 * hs, 0.0), rx: 0.165 * bw, rz: 0.158 * bw, color: hat_col },
                    LoftRing { center: Vec3::new(0.005 * bw, 0.515 * hs, 0.0), rx: 0.138 * bw, rz: 0.125 * bw, color: hat_col },
                    LoftRing { center: Vec3::new(0.005 * bw, 0.540 * hs, 0.0), rx: 0.095 * bw, rz: 0.082 * bw, color: hat_dark },
                ],
                8,
                0.0,
                true,
                true,
            );
            // Subtle rugged gunslinger stubble along jaw
            let jm = Mat4::from_translation(Vec3::new(0.088 * bw, 0.125 * hs, 0.0));
            hb.push_oriented_box_solid(
                jm,
                Vec3::new(0.042 * bw, 0.036 * hs, 0.072 * bw),
                Vec3::new(0.048 * bw, 0.036 * hs, 0.078 * bw),
                Color::rgb(96, 72, 52),
            );
            // Iconic Clint Eastwood cigarillo / cigarette clenched in the corner of his mouth with glowing ember tip!
            let cig_m = Mat4::from_translation(Vec3::new(0.155 * bw, 0.150 * hs, 0.036 * bw))
                * Mat4::from_rotation_y(-0.22)
                * Mat4::from_rotation_z(-0.14);
            hb.push_oriented_box_solid(
                cig_m,
                Vec3::new(0.052 * bw, 0.011 * hs, 0.011 * bw),
                Vec3::new(0.052 * bw, 0.011 * hs, 0.011 * bw),
                Color::rgb(232, 224, 206),
            );
            hb.push_oriented_box_solid(
                cig_m * Mat4::from_translation(Vec3::new(0.056 * bw, 0.0, 0.0)),
                Vec3::new(0.014 * bw, 0.012 * hs, 0.012 * bw),
                Vec3::new(0.014 * bw, 0.012 * hs, 0.012 * bw),
                Color::rgb(255, 92, 32),
            );
        }
        ChampionId::Jester => {
            // Iconic Two-Pronged Harlequin Jester Hat (raised cleanly above skull, zero z-fighting!) + happy "n n" eyes!
            let purple = st.body;
            let crimson = st.sleeve;
            let bell_gold = st.trim;
            // Fitted solid purple harlequin cap crown cleanly outside skull
            hb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(-0.008 * bw, 0.31 * hs, 0.0), rx: 0.156 * bw, rz: 0.152 * bw, color: purple },
                    LoftRing { center: Vec3::new(-0.008 * bw, 0.445 * hs, 0.0), rx: 0.130 * bw, rz: 0.128 * bw, color: purple },
                ],
                7,
                0.0,
                false,
                true,
            );
            // Twin curving harlequin jester prongs sweeping cleanly OUTWARD (never crossing!) with golden bells at tips!
            for sign in [-1.0_f32, 1.0] {
                let prong_col = if sign < 0.0 { purple } else { crimson };
                let pm = Mat4::from_translation(Vec3::new(-0.015 * bw, 0.425 * hs, sign * 0.095 * bw))
                    * Mat4::from_rotation_x(sign * 0.88)
                    * Mat4::from_rotation_z(0.18);
                hb.push_loft_solid_transformed(
                    pm,
                    &[
                        LoftRing { center: Vec3::ZERO, rx: 0.058 * bw, rz: 0.058 * bw, color: prong_col },
                        LoftRing { center: Vec3::new(-0.02, 0.16 * hs, 0.0), rx: 0.048 * bw, rz: 0.048 * bw, color: prong_col },
                        LoftRing { center: Vec3::new(-0.07, 0.29 * hs, 0.0), rx: 0.024 * bw, rz: 0.024 * bw, color: prong_col },
                        LoftRing { center: Vec3::new(-0.10, 0.34 * hs, 0.0), rx: 0.044 * bw, rz: 0.044 * bw, color: bell_gold },
                        LoftRing { center: Vec3::new(-0.11, 0.38 * hs, 0.0), rx: 0.014 * bw, rz: 0.014 * bw, color: bell_gold },
                    ],
                    6,
                    0.0,
                    false,
                    true,
                );
            }
            // Cheerful playful "n n" happy-closed arched eyes (pointing UP like ^ ^ / n n!)
            let eye_col = Color::rgb(24, 14, 28);
            for sign in [-1.0_f32, 1.0] {
                let cx = 0.132 * bw;
                let cy = 0.248 * hs;
                let cz = sign * 0.046 * bw;
                for side_s in [-1.0_f32, 1.0] {
                    let am = Mat4::from_translation(Vec3::new(cx, cy, cz + side_s * 0.011 * bw))
                        * Mat4::from_rotation_y(sign * -0.24)
                        * Mat4::from_rotation_x(side_s * -0.62);
                    hb.push_oriented_box_solid(
                        am,
                        Vec3::new(0.008, 0.018 * hs, 0.007 * bw),
                        Vec3::new(0.008, 0.018 * hs, 0.007 * bw),
                        eye_col,
                    );
                }
            }
        }
        ChampionId::Sorora => {
            // Kemonomimi Cat-Girl Cleric: soft, smoothly blended layered chestnut-brown hair + cute cat ears!
            let hair = Color::rgb(138, 86, 52);
            let hair_dark = Color::rgb(108, 64, 38);
            let hair_hi = Color::rgb(156, 102, 64);
            let ear_pink = Color::rgb(242, 162, 182);
            // Smooth continuous hair crown & upper back volume (eliminates hard seams between layers)
            hb.push_loft_solid(
                &[
                    LoftRing { center: Vec3::new(-0.052 * bw, 0.06 * hs, 0.0), rx: 0.136 * bw, rz: 0.156 * bw, color: hair_dark },
                    LoftRing { center: Vec3::new(-0.034 * bw, 0.21 * hs, 0.0), rx: 0.150 * bw, rz: 0.160 * bw, color: hair },
                    LoftRing { center: Vec3::new(-0.018 * bw, 0.34 * hs, 0.0), rx: 0.156 * bw, rz: 0.154 * bw, color: hair },
                    LoftRing { center: Vec3::new(-0.008 * bw, 0.435 * hs, 0.0), rx: 0.114 * bw, rz: 0.114 * bw, color: hair_hi },
                ],
                8,
                0.0,
                true,
                true,
            );
            // Soft wispy asymmetric front bangs blending smoothly out of the crown
            let bangs = [
                (-0.058_f32, 0.315_f32, 0.20_f32, 0.095_f32, hair),
                (0.006_f32, 0.330_f32, -0.10_f32, 0.082_f32, hair_hi),
                (0.062_f32, 0.310_f32, -0.24_f32, 0.098_f32, hair),
            ];
            for (bz, by, tilt_x, len, col) in bangs {
                let bm = Mat4::from_translation(Vec3::new(0.116 * bw, by * hs, bz * bw))
                    * Mat4::from_rotation_x(tilt_x)
                    * Mat4::from_rotation_z(-0.18);
                hb.push_loft_solid_transformed(
                    bm,
                    &[
                        LoftRing { center: Vec3::new(0.0, 0.055 * hs, 0.0), rx: 0.036 * bw, rz: 0.050 * bw, color: hair },
                        LoftRing { center: Vec3::new(0.010 * bw, -len * 0.45 * hs, 0.0), rx: 0.024 * bw, rz: 0.036 * bw, color: col },
                        LoftRing { center: Vec3::new(0.012 * bw, -len * hs, 0.0), rx: 0.008 * bw, rz: 0.012 * bw, color: hair_dark },
                    ],
                    6,
                    0.0,
                    false,
                    true,
                );
            }
            // Cheek-framing side locks nestled smoothly into the temples
            for sign in [-1.0_f32, 1.0] {
                let len = if sign < 0.0 { 0.26 } else { 0.23 };
                let sm = Mat4::from_translation(Vec3::new(0.012 * bw, 0.29 * hs, sign * 0.126 * bw))
                    * Mat4::from_rotation_x(sign * 0.10)
                    * Mat4::from_rotation_z(0.08);
                hb.push_loft_solid_transformed(
                    sm,
                    &[
                        LoftRing { center: Vec3::new(0.0, 0.06 * hs, 0.0), rx: 0.052 * bw, rz: 0.044 * bw, color: hair },
                        LoftRing { center: Vec3::new(0.010 * bw, -len * 0.50 * hs, sign * 0.012 * bw), rx: 0.040 * bw, rz: 0.034 * bw, color: hair_hi },
                        LoftRing { center: Vec3::new(0.016 * bw, -len * hs, sign * 0.018 * bw), rx: 0.014 * bw, rz: 0.012 * bw, color: hair_dark },
                    ],
                    6,
                    0.0,
                    false,
                    true,
                );
            }
            // Softly feathered back hair locks flowing smoothly from the back of her crown
            let back_tufts = [
                (-0.088_f32, -0.16_f32, 0.20_f32, 0.30_f32, hair),
                (-0.030_f32, -0.06_f32, 0.12_f32, 0.35_f32, hair),
                (0.030_f32, 0.06_f32, 0.15_f32, 0.33_f32, hair_hi),
                (0.088_f32, 0.18_f32, 0.21_f32, 0.29_f32, hair),
            ];
            for (tz, tilt_x, tilt_z, len, col) in back_tufts {
                let tm = Mat4::from_translation(Vec3::new(-0.105 * bw, 0.27 * hs, tz * bw))
                    * Mat4::from_rotation_x(tilt_x)
                    * Mat4::from_rotation_z(-tilt_z);
                hb.push_loft_solid_transformed(
                    tm,
                    &[
                        LoftRing { center: Vec3::new(0.0, 0.07 * hs, 0.0), rx: 0.064 * bw, rz: 0.068 * bw, color: hair },
                        LoftRing { center: Vec3::new(-0.014 * bw, -len * 0.52 * hs, 0.0), rx: 0.050 * bw, rz: 0.056 * bw, color: col },
                        LoftRing { center: Vec3::new(-0.028 * bw, -len * hs, 0.0), rx: 0.016 * bw, rz: 0.020 * bw, color: hair_dark },
                    ],
                    6,
                    0.0,
                    false,
                    true,
                );
            }
            // Twin cute chestnut-brown kemonomimi cat ears perched cleanly on top of her head!
            for sign in [-1.0_f32, 1.0] {
                let ear_m = Mat4::from_translation(Vec3::new(0.008 * bw, 0.405 * hs, sign * 0.090 * bw))
                    * Mat4::from_rotation_x(sign * 0.30)
                    * Mat4::from_rotation_z(-0.08);
                hb.push_loft_solid_transformed(
                    ear_m,
                    &[
                        LoftRing { center: Vec3::ZERO, rx: 0.044 * bw, rz: 0.058 * bw, color: hair },
                        LoftRing { center: Vec3::new(0.0, 0.11 * hs, 0.0), rx: 0.030 * bw, rz: 0.040 * bw, color: hair_hi },
                        LoftRing { center: Vec3::new(0.0, 0.205 * hs, 0.0), rx: 0.008 * bw, rz: 0.010 * bw, color: hair_dark },
                    ],
                    5,
                    0.0,
                    false,
                    true,
                );
                // Soft pastel-pink inner ear cleanly forward of outer ear
                let inner_m = ear_m * Mat4::from_translation(Vec3::new(0.022 * bw, 0.025 * hs, 0.0));
                hb.push_loft_solid_transformed(
                    inner_m,
                    &[
                        LoftRing { center: Vec3::ZERO, rx: 0.018 * bw, rz: 0.034 * bw, color: ear_pink },
                        LoftRing { center: Vec3::new(0.0, 0.095 * hs, 0.0), rx: 0.010 * bw, rz: 0.020 * bw, color: ear_pink },
                        LoftRing { center: Vec3::new(0.0, 0.145 * hs, 0.0), rx: 0.004 * bw, rz: 0.006 * bw, color: ear_pink },
                    ],
                    4,
                    0.0,
                    false,
                    true,
                );
            }
        }
        ChampionId::Mongo => {
            // Pure clean bald Buddhist monk head (uses the base sculpted OSRS skull with zero hair)
        }
    }

    hb.compute_osrs_normals(62.0);

    // =========================================================================
    // 3. BACK ACCESSORY BONE (Bone 2: Pyra wings, Rick growing wizard hat, Sorora swishing cat tail!)
    // =========================================================================
    let mut cb = MeshBuilder::with_capacity(if matches!(champ, ChampionId::Pyra | ChampionId::Rick | ChampionId::Sorora) { 64 } else { 0 });
    if champ == ChampionId::Sorora {
        // Graceful S-curved chestnut-brown cat tail with soft warm cream tip, animated on Bone 2!
        let tail_col = Color::rgb(138, 86, 52);
        let tail_mid = Color::rgb(108, 64, 38);
        let tail_tip = Color::rgb(242, 230, 212);
        cb.push_loft_solid(
            &[
                LoftRing { center: Vec3::new(0.0, 0.0, 0.0), rx: 0.042 * bw, rz: 0.042 * bw, color: tail_mid },
                LoftRing { center: Vec3::new(-0.18 * bw, -0.05 * hs, 0.0), rx: 0.044 * bw, rz: 0.044 * bw, color: tail_col },
                LoftRing { center: Vec3::new(-0.36 * bw, 0.02 * hs, 0.0), rx: 0.046 * bw, rz: 0.046 * bw, color: tail_col },
                LoftRing { center: Vec3::new(-0.48 * bw, 0.20 * hs, 0.0), rx: 0.048 * bw, rz: 0.048 * bw, color: tail_col },
                LoftRing { center: Vec3::new(-0.50 * bw, 0.38 * hs, 0.0), rx: 0.046 * bw, rz: 0.046 * bw, color: tail_tip },
                LoftRing { center: Vec3::new(-0.44 * bw, 0.48 * hs, 0.0), rx: 0.022 * bw, rz: 0.022 * bw, color: tail_tip },
            ],
            6,
            0.0,
            true,
            true,
        );
        cb.compute_osrs_normals(55.0);
    }
    if champ == ChampionId::Rick {
        // Classic Merlin tall pointed blue wizard hat (parented to head_m, Y-scales with infinite AP stacks!)
        cb.push_loft_solid(
            &[
                LoftRing { center: Vec3::new(-0.01, 0.0, 0.0), rx: 0.34 * bw, rz: 0.34 * bw, color: st.body_dark },
                LoftRing { center: Vec3::new(-0.01, 0.03 * hs, 0.0), rx: 0.34 * bw, rz: 0.34 * bw, color: st.body },
                LoftRing { center: Vec3::new(-0.01, 0.05 * hs, 0.0), rx: 0.175 * bw, rz: 0.175 * bw, color: st.trim },
                LoftRing { center: Vec3::new(-0.01, 0.10 * hs, 0.0), rx: 0.165 * bw, rz: 0.165 * bw, color: st.body },
                LoftRing { center: Vec3::new(-0.04, 0.36 * hs, 0.0), rx: 0.105 * bw, rz: 0.105 * bw, color: st.body },
                LoftRing { center: Vec3::new(-0.14, 0.58 * hs, 0.0), rx: 0.022, rz: 0.022, color: st.trim },
            ],
            8,
            0.0,
            true,
            false,
        );
        cb.compute_osrs_normals(55.0);
    }
    if champ == ChampionId::Pyra {
        // Wide-set flapping little demon bat wings spreading OUTWARD along +-Z, clear of her bunny backpack!
        let wing_dark = Color::rgb(52, 24, 68);
        let wing_violet = Color::rgb(132, 58, 186);
        for sign in [-1.0_f32, 1.0] {
            // Note: Mat4::from_rotation_y(-FRAC_PI_2) maps local +X -> +Z so `sign` spreads cleanly outward!
            let wm = Mat4::from_translation(Vec3::new(-0.04 * bw, -0.10 * hs, sign * 0.20 * bw))
                * Mat4::from_rotation_y(sign * 0.24)
                * Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2);
            let pts = [
                Vec2::new(0.0, 0.08 * hs),
                Vec2::new(sign * 0.52 * bw, 0.36 * hs),
                Vec2::new(sign * 0.62 * bw, -0.04 * hs),
                Vec2::new(sign * 0.38 * bw, -0.14 * hs),
                Vec2::new(sign * 0.20 * bw, -0.22 * hs),
                Vec2::new(0.0, -0.14 * hs),
            ];
            cb.push_beveled_plate(
                wm,
                &pts,
                Vec2::new(sign * 0.26 * bw, 0.04 * hs),
                0.024,
                0.005,
                wing_dark,
                wing_violet,
            );
        }
        cb.compute_osrs_normals(55.0);
    }

    // =========================================================================
    // 4. AUTHENTIC LONG OSRS LEGS (diamond calves + sculpted knees + folded boots!)
    // =========================================================================
    let build_osrs_leg = || {
        let mut lb = MeshBuilder::with_capacity(90);
        // Forward-pointing OSRS boot foot (sole -> instep -> narrow ankle -> folded cuff!)
        let foot_mat = Mat4::from_translation(Vec3::new(0.065 * bw, -hip_y + 0.055 * hs, 0.0));
        lb.push_oriented_box_solid(
            foot_mat,
            Vec3::new(0.135 * bw, 0.055 * hs, 0.068 * bw),
            Vec3::new(0.105 * bw, 0.055 * hs, 0.058 * bw),
            st.boot,
        );
        // Folded cuff collar at top of boot (taller knee-high ranger boots for MiniSkirt heroes!)
        let tall_boot = st.skirt == SkirtStyle::MiniSkirt;
        let boot_top = if tall_boot { 0.48 } else { 0.25 };
        let boot_mid = if tall_boot { 0.41 } else { 0.19 };
        lb.push_loft_solid(
            &[
                LoftRing { center: Vec3::new(0.0, -hip_y + 0.09 * hs, 0.0), rx: 0.072 * bw, rz: 0.068 * bw, color: st.boot },
                LoftRing { center: Vec3::new(0.0, -hip_y + boot_mid * hs, 0.0), rx: 0.086 * bw, rz: 0.080 * bw, color: st.boot },
                LoftRing { center: Vec3::new(0.0, -hip_y + boot_top * hs, 0.0), rx: 0.094 * bw, rz: 0.090 * bw, color: st.boot_cuff },
            ],
            6,
            0.0,
            false,
            true,
        );
        // Iconic OSRS diamond-shaped greave/shin + thigh (narrow ankle -> wide calf/knee -> hip!)
        let leg_start = if tall_boot { 0.47 } else { 0.24 };
        let (thigh_r, hip_r, hip_top_y) = if tall_boot {
            // Taper upper thigh slightly inside MiniSkirt so legs never poke through the skirt while running!
            (0.086 * bw, 0.078 * bw, -0.04 * hs)
        } else {
            (0.115 * bw, 0.110 * bw, 0.0)
        };
        lb.push_loft_solid(
            &[
                LoftRing { center: Vec3::new(0.0, -hip_y + leg_start * hs, 0.0), rx: if tall_boot { 0.086 * bw } else { 0.064 * bw }, rz: if tall_boot { 0.082 * bw } else { 0.060 * bw }, color: st.leg },
                LoftRing { center: Vec3::new(0.01, -hip_y + 0.54 * hs, 0.0), rx: 0.096 * bw, rz: 0.090 * bw, color: st.leg },
                LoftRing { center: Vec3::new(0.01, -hip_y + 0.64 * hs, 0.0), rx: 0.094 * bw, rz: 0.090 * bw, color: st.leg },
                LoftRing { center: Vec3::new(0.0, -hip_y + 0.90 * hs, 0.0), rx: thigh_r, rz: thigh_r * 0.96, color: st.leg },
                LoftRing { center: Vec3::new(0.0, hip_top_y, 0.0), rx: hip_r, rz: hip_r * 0.96, color: st.leg },
            ],
            6,
            0.0,
            false,
            true,
        );
        // Sculpted protruding knee guard (exact detail from ref_rune & ref_dharok!)
        if let Some(kcol) = st.knee {
            let km = Mat4::from_translation(Vec3::new(0.085 * bw, -hip_y + 0.54 * hs, 0.0));
            lb.push_oriented_box_solid(
                km,
                Vec3::new(0.055 * bw, 0.075 * hs, 0.078 * bw),
                Vec3::new(0.040 * bw, 0.060 * hs, 0.068 * bw),
                kcol,
            );
        }
        lb.compute_osrs_normals(64.0);
        lb
    };

    // =========================================================================
    // 5. LEFT ARM (2-segment bent elbow + cuff + fingerless fist + offhand)
    // =========================================================================
    let mut lab = MeshBuilder::with_capacity(120);
    let mut left_st = st;
    if champ == ChampionId::Mongo {
        // Left shoulder/upper arm draped in loose saffron robe (right shoulder stays bare!)
        left_st.sleeve = st.body;
    }
    let left_hand = build_osrs_arm(&mut lab, hs, bw, &left_st, -1.0);
    match champ {
        ChampionId::Walldo => {
            // Heavy steel-blue warrior shield
            add_osrs_kiteshield(
                &mut lab,
                left_hand + Vec3::new(0.11, 0.04, -0.10),
                Color::rgb(82, 114, 136),
                Color::rgb(176, 142, 62),
            );
        }
        ChampionId::Catcho => {
            // GIANT classic tan-leather baseball catcher's mitt on his left hand!
            let mitt_col = Color::rgb(186, 122, 58);
            let mitt_pocket = Color::rgb(132, 82, 36);
            let mm = Mat4::from_translation(left_hand + Vec3::new(0.12, 0.02, -0.04))
                * Mat4::from_rotation_y(0.32)
                * Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2);
            // Thick rounded leather mitt disc
            lab.push_loft_solid_transformed(
                mm,
                &[
                    LoftRing { center: Vec3::new(0.0, -0.05, 0.0), rx: 0.17, rz: 0.18, color: mitt_col },
                    LoftRing { center: Vec3::new(0.0, 0.04, 0.0), rx: 0.21, rz: 0.22, color: mitt_col },
                    LoftRing { center: Vec3::new(0.0, 0.08, 0.0), rx: 0.14, rz: 0.15, color: mitt_pocket },
                ],
                8,
                0.0,
                true,
                true,
            );
            // Padded leather thumb lobe on top-inner edge of mitt
            let thumb_m = Mat4::from_translation(left_hand + Vec3::new(0.14, 0.16, 0.04));
            lab.push_oriented_box_solid(
                thumb_m,
                Vec3::new(0.075, 0.065, 0.055),
                Vec3::new(0.055, 0.050, 0.045),
                mitt_col,
            );
        }
        ChampionId::Kitena => {
            // Curved OSRS Magic / Frost Longbow with bowstring
            add_osrs_longbow(&mut lab, left_hand + Vec3::new(0.06, 0.02, -0.02));
        }
        ChampionId::Jester => {
            add_osrs_dagger(&mut lab, left_hand, Color::rgb(186, 44, 52), st.trim);
        }
        _ => {}
    }
    lab.compute_osrs_normals(55.0);

    // =========================================================================
    // 6. RIGHT ARM (2-segment bent elbow + cuff + fingerless fist + signature weapon)
    // =========================================================================
    let mut rab = MeshBuilder::with_capacity(140);
    let right_hand = build_osrs_arm(&mut rab, hs, bw, &st, 1.0);
    match champ {
        ChampionId::Walldo => {
            // Heavy Iron Warhammer matching Walldo's muscular brawler silhouette!
            let hm = Mat4::from_translation(right_hand + Vec3::new(0.14, 0.12, 0.0))
                * Mat4::from_rotation_z(-0.26);
            rab.push_loft_solid_transformed(
                hm,
                &[
                    LoftRing { center: Vec3::new(0.0, -0.30, 0.0), rx: 0.036, rz: 0.036, color: Color::rgb(98, 68, 42) },
                    LoftRing { center: Vec3::new(0.0, 0.56, 0.0), rx: 0.038, rz: 0.038, color: Color::rgb(98, 68, 42) },
                ],
                6,
                0.0,
                true,
                true,
            );
            // Massive squared iron hammerhead
            let head_m = hm * Mat4::from_translation(Vec3::new(0.0, 0.60, 0.0));
            rab.push_oriented_box(
                head_m,
                Vec3::new(0.24, 0.15, 0.14),
                Vec3::new(0.22, 0.15, 0.13),
                Color::rgb(122, 138, 152),
                Color::rgb(90, 106, 120),
                Color::rgb(58, 68, 78),
            );
        }
        ChampionId::Catcho => {
            // Chrome mechanical claw/launcher on right hand (clean brushed steel + red accents!)
            let hm = Mat4::from_translation(right_hand + Vec3::new(0.09, -0.01, 0.02))
                * Mat4::from_rotation_z(-0.18);
            rab.push_loft_solid_transformed(
                hm * Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2),
                &[
                    LoftRing { center: Vec3::new(0.0, -0.05, 0.0), rx: 0.095, rz: 0.095, color: st.body_dark },
                    LoftRing { center: Vec3::new(0.0, 0.08, 0.0), rx: 0.105, rz: 0.105, color: Color::rgb(198, 208, 220) },
                ],
                6,
                0.0,
                true,
                true,
            );
            for sign in [-1.0_f32, 1.0] {
                let pm = hm * Mat4::from_translation(Vec3::new(0.18, 0.0, sign * 0.072))
                    * Mat4::from_rotation_y(sign * -0.24);
                rab.push_oriented_box_solid(
                    pm,
                    Vec3::new(0.12, 0.036, 0.032),
                    Vec3::new(0.10, 0.028, 0.024),
                    Color::rgb(192, 202, 214),
                );
                let tip = pm * Mat4::from_translation(Vec3::new(0.11, 0.0, sign * -0.042))
                    * Mat4::from_rotation_y(sign * 0.65);
                rab.push_oriented_box_solid(
                    tip,
                    Vec3::new(0.085, 0.028, 0.024),
                    Vec3::new(0.025, 0.014, 0.014),
                    st.trim,
                );
            }
        }
        ChampionId::Pathovic => {
            // Massive Executioner's Cleaver Greataxe held ready!
            add_executioner_axe(&mut rab, right_hand);
        }
        ChampionId::Pyra => {
            // Cute floating fiery ember wisp hovering above her right hand!
            let om = Mat4::from_translation(right_hand + Vec3::new(0.10, 0.14, 0.0));
            rab.push_loft_solid_transformed(
                om,
                &[
                    LoftRing { center: Vec3::new(0.0, -0.09, 0.0), rx: 0.025, rz: 0.025, color: Color::rgb(232, 82, 28) },
                    LoftRing { center: Vec3::new(0.0, 0.0, 0.0), rx: 0.095, rz: 0.095, color: Color::rgb(255, 148, 42) },
                    LoftRing { center: Vec3::new(0.0, 0.08, 0.0), rx: 0.055, rz: 0.055, color: Color::rgb(255, 224, 96) },
                    LoftRing { center: Vec3::new(0.0, 0.15, 0.0), rx: 0.015, rz: 0.015, color: Color::rgb(255, 242, 168) },
                ],
                6,
                0.0,
                true,
                true,
            );
        }
        ChampionId::Rick => {
            // Classic glowing Blue Arcane Scepter / Wizard Staff with crystal orb!
            add_osrs_staff(
                &mut rab,
                right_hand,
                Color::rgb(68, 92, 168),
                Color::rgb(96, 214, 255),
                true,
            );
        }
        ChampionId::Sorora => {
            add_osrs_staff(
                &mut rab,
                right_hand,
                Color::rgb(198, 162, 62),
                Color::rgb(252, 238, 152),
                true,
            );
        }
        ChampionId::Mongo => {
            // Long wooden martial bo-staff held upright at a crisp warrior diagonal
            let m = Mat4::from_translation(right_hand + Vec3::new(0.10, 0.16, 0.06))
                * Mat4::from_rotation_z(-0.34);
            rab.push_loft_solid_transformed(
                m,
                &[
                    LoftRing { center: Vec3::new(0.0, -0.84, 0.0), rx: 0.036, rz: 0.036, color: st.trim },
                    LoftRing { center: Vec3::new(0.0, -0.68, 0.0), rx: 0.030, rz: 0.030, color: Color::rgb(124, 84, 44) },
                    LoftRing { center: Vec3::new(0.0, 0.88, 0.0), rx: 0.030, rz: 0.030, color: Color::rgb(124, 84, 44) },
                    LoftRing { center: Vec3::new(0.0, 1.06, 0.0), rx: 0.042, rz: 0.042, color: st.trim },
                ],
                6,
                0.0,
                true,
                true,
            );
        }
        ChampionId::Jester => {
            add_osrs_dagger(&mut rab, right_hand, Color::rgb(186, 44, 52), st.trim);
        }
        ChampionId::Berso => {
            add_osrs_revolver(&mut rab, right_hand, st.trim);
        }
        ChampionId::Kitena => {
            // Arrow ready in right hand
            let m = Mat4::from_translation(right_hand + Vec3::new(0.14, 0.0, 0.0))
                * Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2);
            rab.push_oriented_box_solid(m, Vec3::new(0.015, 0.28, 0.015), Vec3::new(0.015, 0.28, 0.015), Color::rgb(154, 114, 68));
        }
    }
    rab.compute_osrs_normals(55.0);

    // Pack all 7 articulated body parts into ONE unified Matrix-Palette VAO (7x fewer draw calls!)
    let mut unified = MeshBuilder::with_capacity(920);
    unified.append_with_bone(tb, 0);
    unified.append_with_bone(hb, 1);
    unified.append_with_bone(cb, 2);
    unified.append_with_bone(build_osrs_leg(), 3);
    unified.append_with_bone(build_osrs_leg(), 4);
    unified.append_with_bone(lab, 5);
    unified.append_with_bone(rab, 6);

    ChampionRigMeshes {
        unified_mesh: unified.upload(),
        hip_y,
        shoulder_y,
        shoulder_z,
        leg_z,
        neck_y,
        cape_y,
        cape_x,
        idle_right_arm_pitch: st.idle_r_arm,
        idle_left_arm_pitch: st.idle_l_arm,
    }
}

/// Builds an authentic 2-segment OSRS arm (upper arm -> slightly bent elbow -> cuff -> fingerless fist).
/// Returns the local position of the fist center where weapons attach.
fn build_osrs_arm(b: &mut MeshBuilder, hs: f32, bw: f32, st: &HeroStyle, side: f32) -> Vec3 {
    let elbow = Vec3::new(-0.02 * bw, -0.28 * hs, side * 0.06 * bw);
    let wrist = Vec3::new(0.09 * bw, -0.54 * hs, side * 0.04 * bw);
    let fist = Vec3::new(0.11 * bw, -0.60 * hs, side * 0.035 * bw);

    // Upper arm (shoulder -> elbow)
    b.push_loft_solid(
        &[
            LoftRing { center: elbow, rx: 0.072 * bw, rz: 0.072 * bw, color: st.sleeve },
            LoftRing { center: Vec3::new(0.0, -0.02 * hs, 0.0), rx: 0.088 * bw, rz: 0.084 * bw, color: st.sleeve },
        ],
        6,
        0.0,
        true,
        true,
    );

    // Forearm with slight forward elbow bend + distinct cuff/vambrace (ref_rune & ref_range!)
    let mid_fore = elbow.lerp(wrist, 0.48);
    b.push_loft_solid(
        &[
            LoftRing { center: wrist, rx: 0.058 * bw, rz: 0.056 * bw, color: st.cuff },
            LoftRing { center: mid_fore, rx: 0.074 * bw, rz: 0.072 * bw, color: st.cuff },
            LoftRing { center: elbow, rx: 0.072 * bw, rz: 0.072 * bw, color: st.sleeve },
        ],
        6,
        0.0,
        true,
        false,
    );

    // Iconic OSRS fingerless clenched fist (rounded low-poly ball)
    b.push_loft_solid(
        &[
            LoftRing { center: fist + Vec3::new(0.0, -0.065 * hs, 0.0), rx: 0.035 * bw, rz: 0.035 * bw, color: st.skin },
            LoftRing { center: fist, rx: 0.068 * bw, rz: 0.062 * bw, color: st.skin },
            LoftRing { center: fist + Vec3::new(0.0, 0.055 * hs, 0.0), rx: 0.052 * bw, rz: 0.048 * bw, color: st.skin },
        ],
        6,
        0.0,
        true,
        true,
    );

    fist
}

/// Iconic V-bent OSRS Kiteshield (ref_rune.png): two angled steel panels + gold/bronze rim & central cross!
fn add_osrs_kiteshield(b: &mut MeshBuilder, center: Vec3, panel_col: Color, trim_col: Color) {
    let base_mat = Mat4::from_translation(center) * Mat4::from_rotation_y(0.32);

    // Left & right wing halves bent at +/- 20 degrees to create the authentic V-crease
    for sign in [-1.0_f32, 1.0] {
        let half_mat = base_mat * Mat4::from_rotation_y(sign * -0.32);
        let wing = [
            Vec2::new(0.0, 0.42),
            Vec2::new(sign * 0.34, 0.36),
            Vec2::new(sign * 0.32, -0.08),
            Vec2::new(0.0, -0.46),
        ];
        // Ensure CCW winding for both signs
        let pts = if sign > 0.0 {
            [wing[0], wing[3], wing[2], wing[1]]
        } else {
            wing
        };
        b.push_beveled_plate(
            half_mat,
            &pts,
            Vec2::new(sign * 0.14, 0.02),
            0.025,
            0.022,
            panel_col,
            trim_col,
        );
        // Thick bronze/gold horizontal & outer rim bars
        let hbar = half_mat * Mat4::from_translation(Vec3::new(sign * 0.16, 0.04, 0.028));
        b.push_oriented_box_solid(hbar, Vec3::new(0.16, 0.038, 0.018), Vec3::new(0.16, 0.038, 0.018), trim_col);
        let top_bar = half_mat * Mat4::from_translation(Vec3::new(sign * 0.16, 0.38, 0.028)) * Mat4::from_rotation_z(sign * -0.17);
        b.push_oriented_box_solid(top_bar, Vec3::new(0.17, 0.036, 0.02), Vec3::new(0.17, 0.036, 0.02), trim_col);
    }
    // Central vertical gold spine along the V-bend
    let spine = base_mat * Mat4::from_translation(Vec3::new(0.0, -0.01, 0.036));
    b.push_oriented_box_solid(spine, Vec3::new(0.042, 0.43, 0.024), Vec3::new(0.042, 0.43, 0.024), trim_col);
}

/// Massive dark-iron Executioner's Cleaver Greataxe with crimson-forged edge for Pat'hovic!
fn add_executioner_axe(b: &mut MeshBuilder, hand: Vec3) {
    let m = Mat4::from_translation(hand + Vec3::new(0.10, 0.18, 0.08))
        * Mat4::from_rotation_z(-0.24);
    // Heavy iron-bound oak haft
    b.push_oriented_box_solid(
        m,
        Vec3::new(0.038, 0.96, 0.038),
        Vec3::new(0.034, 0.96, 0.034),
        Color::rgb(52, 42, 36),
    );
    // Massive broad curved executioner cleaver blade
    let blade = [
        Vec2::new(0.02, 0.42),
        Vec2::new(0.38, 0.30),
        Vec2::new(0.46, 0.72),
        Vec2::new(0.36, 1.08),
        Vec2::new(0.02, 0.96),
    ];
    b.push_beveled_plate(
        m,
        &blade,
        Vec2::new(0.24, 0.70),
        0.036,
        0.008,
        Color::rgb(78, 82, 88),
        Color::rgb(172, 44, 42),
    );
    // Rear iron counter-spike
    let spike = [
        Vec2::new(-0.02, 0.62),
        Vec2::new(-0.22, 0.74),
        Vec2::new(-0.02, 0.84),
    ];
    b.push_beveled_plate(
        m,
        &spike,
        Vec2::new(-0.09, 0.73),
        0.026,
        0.006,
        Color::rgb(58, 62, 68),
        Color::rgb(96, 102, 110),
    );
}

/// Tall upright OSRS Mage Staff (Battlestaff with orb or Ahrim gnarled branches).
fn add_osrs_staff(b: &mut MeshBuilder, hand: Vec3, shaft_col: Color, orb_col: Color, has_orb: bool) {
    let m = Mat4::from_translation(hand + Vec3::new(0.08, 0.16, 0.02))
        * Mat4::from_rotation_z(-0.22);
    b.push_oriented_box_solid(m, Vec3::new(0.032, 1.02, 0.032), Vec3::new(0.030, 1.02, 0.030), shaft_col);
    let top = m.transform_point3(Vec3::new(0.0, 1.12, 0.0));
    if has_orb {
        b.push_loft_solid(
            &[
                LoftRing { center: top + Vec3::new(0.0, -0.14, 0.0), rx: 0.05, rz: 0.05, color: orb_col },
                LoftRing { center: top, rx: 0.14, rz: 0.14, color: orb_col },
                LoftRing { center: top + Vec3::new(0.0, 0.14, 0.0), rx: 0.05, rz: 0.05, color: orb_col },
            ],
            6,
            0.0,
            true,
            true,
        );
    } else {
        // Ahrim-style twisted fork prongs + storm core
        for sign in [-1.0_f32, 1.0] {
            let pm = m * Mat4::from_translation(Vec3::new(sign * 0.08, 1.14, 0.0)) * Mat4::from_rotation_z(sign * -0.45);
            b.push_oriented_box_solid(pm, Vec3::new(0.028, 0.18, 0.028), Vec3::new(0.012, 0.18, 0.012), shaft_col);
        }
        b.push_loft_solid(
            &[
                LoftRing { center: top + Vec3::new(0.0, -0.09, 0.0), rx: 0.03, rz: 0.03, color: orb_col },
                LoftRing { center: top + Vec3::new(0.0, 0.02, 0.0), rx: 0.10, rz: 0.10, color: orb_col },
                LoftRing { center: top + Vec3::new(0.0, 0.12, 0.0), rx: 0.03, rz: 0.03, color: orb_col },
            ],
            5,
            0.0,
            true,
            true,
        );
    }
}

fn add_osrs_longbow(b: &mut MeshBuilder, hand: Vec3) {
    let pts = [
        Vec3::new(-0.08, -0.78, 0.0),
        Vec3::new(0.11, -0.46, 0.0),
        Vec3::new(0.19, -0.15, 0.0),
        Vec3::new(0.19, 0.15, 0.0),
        Vec3::new(0.11, 0.46, 0.0),
        Vec3::new(-0.08, 0.78, 0.0),
    ];
    let bow_col = Color::rgb(96, 156, 188);
    for w in pts.windows(2) {
        let mid = (w[0] + w[1]) * 0.5 + hand;
        let d = w[1] - w[0];
        let ang = d.y.atan2(d.x) - std::f32::consts::FRAC_PI_2;
        let m = Mat4::from_translation(mid) * Mat4::from_rotation_z(ang);
        b.push_oriented_box_solid(m, Vec3::new(0.022, d.length() * 0.52, 0.022), Vec3::new(0.018, d.length() * 0.52, 0.018), bow_col);
    }
    let sm = Mat4::from_translation(hand + Vec3::new(-0.08, 0.0, 0.0));
    b.push_oriented_box_solid(sm, Vec3::new(0.005, 0.76, 0.005), Vec3::new(0.005, 0.76, 0.005), Color::rgb(228, 224, 210));
}

fn add_osrs_dagger(b: &mut MeshBuilder, hand: Vec3, blade_col: Color, hilt_col: Color) {
    let m = Mat4::from_translation(hand + Vec3::new(0.08, 0.0, 0.0))
        * Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2);
    b.push_oriented_box_solid(m * Mat4::from_translation(Vec3::new(0.0, 0.04, 0.0)), Vec3::new(0.07, 0.02, 0.024), Vec3::new(0.07, 0.02, 0.024), hilt_col);
    let blade = [
        Vec2::new(-0.045, 0.05),
        Vec2::new(0.045, 0.05),
        Vec2::new(0.055, 0.34),
        Vec2::new(0.0, 0.62),
        Vec2::new(-0.055, 0.34),
    ];
    b.push_beveled_plate(m, &blade, Vec2::new(0.0, 0.28), 0.020, 0.005, blade_col, shade_rgb([blade_col.r, blade_col.g, blade_col.b], 0.7));
}

/// Classic long-barrel Western revolver (steel barrel, rotating 6-shot cylinder drum, walnut grip, brass trim).
fn add_osrs_revolver(b: &mut MeshBuilder, hand: Vec3, trim: Color) {
    let m = Mat4::from_translation(hand + Vec3::new(0.18, 0.05, 0.0));
    let steel = Color::rgb(142, 150, 160);
    let dark_steel = Color::rgb(68, 72, 78);
    let walnut = Color::rgb(116, 72, 38);
    // Long brushed-steel revolver barrel
    b.push_oriented_box_solid(
        m * Mat4::from_translation(Vec3::new(0.12, 0.035, 0.0)),
        Vec3::new(0.24, 0.036, 0.030),
        Vec3::new(0.24, 0.032, 0.026),
        steel,
    );
    // Front brass sight
    b.push_oriented_box_solid(
        m * Mat4::from_translation(Vec3::new(0.33, 0.072, 0.0)),
        Vec3::new(0.018, 0.024, 0.014),
        Vec3::new(0.010, 0.024, 0.010),
        trim,
    );
    // Iconic rotating 6-shot cylinder drum!
    let cyl_m = m
        * Mat4::from_translation(Vec3::new(-0.04, 0.022, 0.0))
        * Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2);
    b.push_loft_solid_transformed(
        cyl_m,
        &[
            LoftRing { center: Vec3::new(0.0, -0.065, 0.0), rx: 0.054, rz: 0.054, color: dark_steel },
            LoftRing { center: Vec3::new(0.0, 0.065, 0.0), rx: 0.054, rz: 0.054, color: steel },
        ],
        6,
        0.0,
        true,
        true,
    );
    // Angled walnut revolver grip
    b.push_oriented_box_solid(
        m * Mat4::from_translation(Vec3::new(-0.14, -0.065, 0.0)) * Mat4::from_rotation_z(0.46),
        Vec3::new(0.044, 0.095, 0.034),
        Vec3::new(0.038, 0.095, 0.030),
        walnut,
    );
}

fn push_diamond_patch(b: &mut MeshBuilder, mat: Mat4, hw: f32, hh: f32, col: Color) {
    let pts = [
        Vec2::new(0.0, hh),
        Vec2::new(-hw, 0.0),
        Vec2::new(0.0, -hh),
        Vec2::new(hw, 0.0),
    ];
    b.push_beveled_plate(mat, &pts, Vec2::ZERO, 0.016, 0.004, col, col);
}

/// Ultra-cheap eco shadow disc (zero stencil pass, CCW upward-facing +Y normal!).
pub fn draw_simple_disc_shadow(pos: Vec2, ground_y: f32, radius: f32) {
    let segs = 14;
    let step = std::f32::consts::TAU / segs as f32;
    let y = ground_y + 0.035;
    let r = radius * 1.15;
    unsafe {
        rlDisableDepthMask();
        rlBegin(RL_TRIANGLES);
        for i in 0..segs {
            let a0 = i as f32 * step;
            let a1 = (i + 1) as f32 * step;
            rlColor4ub(10, 12, 18, 105);
            rlVertex3f(pos.x, y, pos.y);
            rlColor4ub(10, 12, 18, 30);
            rlVertex3f(pos.x + a1.cos() * r, y, pos.y + a1.sin() * r);
            rlVertex3f(pos.x + a0.cos() * r, y, pos.y + a0.sin() * r);
        }
        rlEnd();
        rlEnableDepthMask();
    }
}

/// Clean tactical ground selection ring (crisp OSRS/MOBA readability, CCW upward-facing +Y!).
pub fn draw_unit_ground_ring(
    pos: Vec2,
    ground_y: f32,
    radius: f32,
    ring_color: Color,
    is_player: bool,
) {
    let segs = 24;
    let step = std::f32::consts::TAU / segs as f32;
    let y_ring = ground_y + 0.045;

    unsafe {
        rlDisableDepthMask();
        rlBegin(RL_TRIANGLES);

        let inner = radius * if is_player { 1.04 } else { 1.00 };
        let outer = radius * if is_player { 1.16 } else { 1.10 };
        rlColor4ub(ring_color.r, ring_color.g, ring_color.b, ring_color.a);
        for i in 0..segs {
            let a0 = i as f32 * step;
            let a1 = (i + 1) as f32 * step;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();

            let i0x = pos.x + c0 * inner;
            let i0z = pos.y + s0 * inner;
            let i1x = pos.x + c1 * inner;
            let i1z = pos.y + s1 * inner;
            let o0x = pos.x + c0 * outer;
            let o0z = pos.y + s0 * outer;
            let o1x = pos.x + c1 * outer;
            let o1z = pos.y + s1 * outer;

            rlVertex3f(i0x, y_ring, i0z);
            rlVertex3f(o1x, y_ring, o1z);
            rlVertex3f(o0x, y_ring, o0z);

            rlVertex3f(i0x, y_ring, i0z);
            rlVertex3f(i1x, y_ring, i1z);
            rlVertex3f(o1x, y_ring, o1z);
        }

        rlEnd();
        rlEnableDepthMask();
    }
}

/// Classic OSRS/LoL shrinking click chevron marker (gold-green for Move, red for Attack/Attack-Move).
pub fn draw_move_click_indicator(pos: Vec2, ground_y: f32, progress: f32, is_attack: bool) {
    let alpha = ((1.0 - progress) * 240.0).clamp(0.0, 255.0) as u8;
    let r_out = 1.05 * (1.0 - progress * 0.62);
    let r_in = (r_out - 0.16).max(0.04);
    let y = ground_y + 0.06;

    let (r, g, b) = if is_attack { (245, 76, 66) } else { (242, 224, 68) };

    unsafe {
        rlDisableDepthMask();
        rlBegin(RL_TRIANGLES);
        rlColor4ub(r, g, b, alpha);

        for k in 0..4 {
            let ang = k as f32 * std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_4;
            let dir = Vec2::new(ang.cos(), ang.sin());
            let perp = Vec2::new(-dir.y, dir.x);

            let tip = pos + dir * (r_in * 0.45);
            let base = pos + dir * r_out;
            let left = base + perp * 0.20;
            let right = base - perp * 0.20;

            rlVertex3f(tip.x, y, tip.y);
            rlVertex3f(left.x, y, left.y);
            rlVertex3f(right.x, y, right.y);
        }

        rlEnd();
        rlEnableDepthMask();
    }
}
