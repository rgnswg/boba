use crate::ffi::{
    Color, DrawMesh, Material, Matrix, Mesh, UnloadMesh, Vector3, begin_outline_exterior_draw,
    begin_outline_mask_write, end_outline_stencil, rlDisableBackfaceCulling, rlDisableDepthMask,
    rlEnableBackfaceCulling, rlEnableDepthMask,
};
use crate::mesh_builder::{LoftRing, MeshBuilder, lerp_color, shade_rgb};
use crate::shader::{PASS_BUSH, PASS_FLAME, PASS_NORMAL, PASS_OUTLINE, PASS_WATER, WorldShader};
use boba_sim::{GameMap, MapId, StructureType, Team, UnitKind};
use glam::{Mat4, Vec2, Vec3};

pub struct FlameEmitter {
    pub pos: Vec3,
    pub scale: f32,
    pub phase: f32,
    pub color: [f32; 4],
}

pub struct MapRenderData {
    pub landscape_mesh: Mesh,
    pub bridge_mesh: Mesh,
    pub bush_mesh: Mesh,
    pub water_mesh: Mesh,
    pub flame_mesh: Mesh,
    // Destructible dynamic structure meshes (drawn only while alive; ruins stay on bridge_mesh!)
    pub turret_blue: Mesh,
    pub turret_red: Mesh,
    pub turret_rubble: Mesh,
    pub inhib_blue: Mesh,
    pub inhib_red: Mesh,
    pub nexus_blue: Mesh,
    pub nexus_red: Mesh,
    pub flames: Vec<FlameEmitter>,
    pub torch_lights: Vec<Vec3>,
    pub total_triangles: usize,
}

impl MapRenderData {
    pub fn build(map: &GameMap) -> Self {
        Self::build_for(MapId::AramBridge, map)
    }

    /// Dispatches procedural map mesh generation by `MapId` so adding new maps
    /// never requires touching the unified scene render pipeline.
    pub fn build_for(map_id: MapId, map: &GameMap) -> Self {
        match map_id {
            MapId::AramBridge => Self::build_aram_bridge(map),
        }
    }

    fn build_aram_bridge(map: &GameMap) -> Self {
        let mut landscape = MeshBuilder::with_capacity(28_600);
        let mut bridge = MeshBuilder::with_capacity(24_400);
        let mut bushes = MeshBuilder::with_capacity(6_500);
        let mut water = MeshBuilder::with_capacity(3_000);
        let mut flames = Vec::with_capacity(32);
        let mut torch_lights = Vec::with_capacity(12);

        let diag = Vec2::new(1.0, 1.0).normalize();
        let perp = Vec2::new(-1.0, 1.0).normalize();
        let to_world = |u: f32, v: f32, y: f32| -> Vec3 {
            let p = diag * u + perp * v;
            Vec3::new(p.x, y, p.y)
        };

        // =====================================================================
        // 1. CONTINUOUS OSRS GOURAUD HEIGHTFIELD LANDSCAPE (Gielinor Valley)
        // =====================================================================
        let river_y = -3.45_f32;
        landscape.push_heightfield(-96.0, -96.0, 64, 64, 3.0, |x, z| {
            let p = Vec2::new(x, z);
            let u = p.dot(diag);
            let v = p.dot(perp);

            // Gentle river curving under the bridge center (around u = 0)
            let river_center_u = (v * 0.06).sin() * 9.0;
            let dist_river = (u - river_center_u).abs();
            let river_half_w = 18.0 + (v * 0.09).cos() * 3.5;

            // Smooth organic hills flanking both sides of the bridge
            let n1 = ((x * 0.075).sin() * (z * 0.085).cos()) * 2.6;
            let n2 = ((x * 0.17 + z * 0.14).sin()) * 0.9;
            let valley_wall = ((v.abs() - 18.0).max(0.0) * 0.22).min(9.5);
            let base_slope = ((u.abs() - 32.0).max(0.0) * 0.14).min(4.0);

            let mut y = -2.2 + valley_wall + base_slope + n1 + n2;

            // Carve the river bed under the bridge
            let river_t = ((river_half_w - dist_river) / 10.0).clamp(0.0, 1.0);
            let river_smooth = river_t * river_t * (3.0 - 2.0 * river_t);
            y = lerp(y, -5.8 + n2 * 0.35, river_smooth);

            // Keep terrain cleanly below the walkable bridge deck
            let under_bridge = u.abs() < 59.0 && v.abs() < 15.5;
            if under_bridge {
                let ceiling = if u.abs() > 35.0 { -0.45 } else { -1.2 };
                y = y.min(ceiling);
            }

            // Slightly darker, richer Gielinor valley palette so champions & abilities pop
            let wild_t = ((u + 16.0) / 56.0).clamp(0.0, 1.0);
            let grass_lush = Color::rgb(68, 100, 44);
            let grass_wild = Color::rgb(68, 62, 44);
            let grass = lerp_color(grass_lush, grass_wild, wild_t);

            let dirt_bank = Color::rgb(102, 88, 60);
            let rock_col = lerp_color(Color::rgb(86, 88, 86), Color::rgb(64, 60, 60), wild_t);
            let riverbed = Color::rgb(46, 50, 44);

            let col = if y < river_y - 0.55 {
                riverbed
            } else if y < river_y + 0.65 {
                let t = (y - (river_y - 0.55)) / 1.2;
                lerp_color(riverbed, dirt_bank, t)
            } else if y > 2.2 {
                let t = ((y - 2.2) / 3.5).clamp(0.0, 1.0);
                lerp_color(grass, rock_col, t)
            } else {
                let t = ((y - (river_y + 0.65)) / 1.5).clamp(0.0, 1.0);
                lerp_color(dirt_bank, grass, t)
            };

            (y, col)
        });

        // Animated OSRS river plane crossing underneath the bridge
        water.push_heightfield(-78.0, -78.0, 36, 36, 4.4, |_, _| {
            (river_y, Color::rgba(48, 108, 138, 232))
        });

        // =====================================================================
        // 2. CONTINUOUS DIAGONAL MASONRY BRIDGE (Zero voxel stair-stepping!)
        // =====================================================================
        build_bridge_deck(&mut bridge, to_world);
        build_base_plaza(&mut bridge, diag * -46.0, diag * -53.5, Team::Blue, &mut flames, &mut torch_lights);
        build_base_plaza(&mut bridge, diag * 46.0, diag * 53.5, Team::Red, &mut flames, &mut torch_lights);
        build_bridge_walls_and_arches(&mut bridge, diag, perp, to_world, &mut flames, &mut torch_lights);

        // =====================================================================
        // 3. PLAYABLE FLANK BUSHES (1:1 single source of truth from `map.bush_zones`!)
        // =====================================================================
        for (bi, bz) in map.bush_zones.iter().enumerate() {
            build_lol_bush(
                &mut bridge,
                &mut bushes,
                diag,
                perp,
                bz.bu,
                bz.bv,
                bz.half_u,
                bz.half_v,
                bi as u32,
            );
        }

        // =====================================================================
        // 4. STONE RUIN PEDESTALS + DESTRUCTIBLE MEDIEVAL OSRS STRUCTURES
        // =====================================================================
        for st in &map.structures {
            match st.kind {
                StructureType::HealthRelic => {
                    build_prayer_relic_base(&mut bridge, st.pos, st.radius);
                }
                _ => {
                    // Low stone ruin plinth stays on bridge even after structure is destroyed!
                    let ruin_col = if st.team == Team::Blue {
                        Color::rgb(96, 94, 88)
                    } else {
                        Color::rgb(68, 62, 60)
                    };
                    bridge.push_loft_solid(
                        &[
                            LoftRing { center: Vec3::new(st.pos.x, 0.0, st.pos.y), rx: st.radius * 1.18, rz: st.radius * 1.18, color: Color::rgb(52, 50, 48) },
                            LoftRing { center: Vec3::new(st.pos.x, 0.24, st.pos.y), rx: st.radius * 1.05, rz: st.radius * 1.05, color: ruin_col },
                        ],
                        8,
                        std::f32::consts::FRAC_PI_8,
                        false,
                        true,
                    );
                    if matches!(st.kind, StructureType::OuterTurret | StructureType::Nexus)
                        && torch_lights.len() < 12
                    {
                        torch_lights.push(Vec3::new(st.pos.x, 4.2, st.pos.y));
                    }
                }
            }
        }

        let build_unit_struct = |kind: StructureType, team: Team, radius: f32| -> Mesh {
            let mut sb = MeshBuilder::with_capacity(400);
            let mut dummy_flames = Vec::new();
            let mut dummy_lights = Vec::new();
            match kind {
                StructureType::OuterTurret | StructureType::NexusTurret => {
                    build_medieval_turret(&mut sb, Vec2::ZERO, radius, team, 0, &mut dummy_flames, &mut dummy_lights);
                }
                StructureType::Inhibitor => {
                    build_runic_inhibitor(&mut sb, Vec2::ZERO, radius, team, &mut dummy_flames);
                }
                StructureType::Nexus => {
                    build_nexus_citadel(&mut sb, Vec2::ZERO, radius, team, &mut dummy_flames, &mut dummy_lights);
                }
                StructureType::HealthRelic => {}
            }
            sb.compute_osrs_normals(55.0);
            sb.upload()
        };

        let turret_blue = build_unit_struct(StructureType::OuterTurret, Team::Blue, 1.5);
        let turret_red = build_unit_struct(StructureType::OuterTurret, Team::Red, 1.5);
        let inhib_blue = build_unit_struct(StructureType::Inhibitor, Team::Blue, 1.6);
        let inhib_red = build_unit_struct(StructureType::Inhibitor, Team::Red, 1.6);
        let nexus_blue = build_unit_struct(StructureType::Nexus, Team::Blue, 2.3);
        let nexus_red = build_unit_struct(StructureType::Nexus, Team::Red, 2.3);

        // =====================================================================
        // 5. SCENIC OSRS TREES, MINING ROCKS & SPARSE GROUND ACCENTS
        // =====================================================================
        populate_scenic_props(&mut landscape, diag, perp, river_y);
        populate_bridge_micro_details(&mut bridge, to_world);
        populate_valley_micro_details(&mut landscape, diag, perp, river_y);

        // Shared flame tear-drop mesh (neutral bright white-gold core so team tints stay pure!)
        let mut fm = MeshBuilder::with_capacity(24);
        fm.push_loft(
            &[
                LoftRing { center: Vec3::new(0.0, 0.0, 0.0), rx: 0.06, rz: 0.06, color: Color::rgb(255, 255, 245) },
                LoftRing { center: Vec3::new(0.0, 0.22, 0.0), rx: 0.22, rz: 0.22, color: Color::rgb(255, 232, 185) },
                LoftRing { center: Vec3::new(0.0, 0.56, 0.0), rx: 0.11, rz: 0.11, color: Color::rgb(245, 192, 130) },
                LoftRing { center: Vec3::new(0.0, 0.85, 0.0), rx: 0.01, rz: 0.01, color: Color::rgb(225, 145, 95) },
            ],
            5,
            0.0,
            false,
            false,
            false,
        );

        let total_triangles = landscape.triangle_count()
            + bridge.triangle_count()
            + bushes.triangle_count()
            + water.triangle_count();

        Self {
            landscape_mesh: landscape.upload(),
            bridge_mesh: bridge.upload(),
            bush_mesh: bushes.upload(),
            water_mesh: water.upload(),
            flame_mesh: fm.upload(),
            turret_blue,
            turret_red,
            turret_rubble: build_turret_rubble_mesh(),
            inhib_blue,
            inhib_red,
            nexus_blue,
            nexus_red,
            flames,
            torch_lights,
            total_triangles,
        }
    }

    /// Draws an alive interactive structure (Turret, Inhibitor or Nexus) with hit-flash,
    /// stencil outline when hovered/targeted, and its rooftop brazier flame.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_structure(
        &self,
        kind: UnitKind,
        team: Team,
        pos: Vec2,
        hit_flash: bool,
        invulnerable: bool,
        turret_heat: u8,
        outline: Option<([f32; 4], f32)>,
        time: f32,
        shader: &WorldShader,
        mat: Material,
    ) {
        let (mesh, flame_y, mut flame_scale, mut flame_col) = match (kind, team) {
            (UnitKind::Turret { .. }, Team::Blue) => (self.turret_blue, 4.78, 1.38, [0.55, 0.86, 1.0, 1.0]),
            (UnitKind::Turret { .. }, _) => (self.turret_red, 4.78, 1.38, [1.0, 0.52, 0.26, 1.0]),
            (UnitKind::Inhibitor, Team::Blue) => (self.inhib_blue, 2.55, 1.15, [0.46, 0.82, 1.0, 1.0]),
            (UnitKind::Inhibitor, _) => (self.inhib_red, 2.55, 1.15, [1.0, 0.42, 0.28, 1.0]),
            (UnitKind::Nexus, Team::Blue) => (self.nexus_blue, 5.45, 1.55, [0.52, 0.88, 1.0, 1.0]),
            (UnitKind::Nexus, _) => (self.nexus_red, 5.45, 1.55, [1.0, 0.42, 0.24, 1.0]),
            _ => return,
        };
        if matches!(kind, UnitKind::Turret { .. }) && turret_heat > 0 {
            let h = turret_heat.min(3) as f32;
            flame_scale *= 1.0 + h * 0.22;
            flame_col = match turret_heat {
                1 => [1.0, 0.72, 0.24, 1.0],
                2 => [1.0, 0.42, 0.16, 1.0],
                _ => [1.0, 0.18, 0.14, 1.0],
            };
        }

        // Orient Guardian Statue Turrets to face down the bridge toward the opposing team!
        let yaw = if matches!(kind, UnitKind::Turret { .. }) {
            match team {
                Team::Blue => -std::f32::consts::FRAC_PI_4,
                _ => 3.0 * std::f32::consts::FRAC_PI_4,
            }
        } else {
            0.0
        };
        let m = Matrix::from_glam(
            Mat4::from_translation(Vec3::new(pos.x, 0.0, pos.y)) * Mat4::from_rotation_y(yaw),
        );

        let outline_ref = if outline.is_some() {
            Some(begin_outline_mask_write())
        } else {
            None
        };
        shader.set_pass_mode(PASS_NORMAL);
        shader.set_hit_flash(if hit_flash { 0.65 } else { 0.0 });
        shader.set_tint(if invulnerable {
            [0.92, 0.94, 0.98, 1.0]
        } else {
            [1.06, 1.06, 1.06, 1.0]
        });
        unsafe {
            DrawMesh(mesh, mat, m);
        }
        shader.set_hit_flash(0.0);

        if let (Some((ocol, ow)), Some(ref_id)) = (outline, outline_ref) {
            begin_outline_exterior_draw(ref_id);
            shader.set_pass_mode(PASS_OUTLINE);
            shader.set_outline_width(ow);
            shader.set_tint(ocol);
            unsafe {
                DrawMesh(mesh, mat, m);
            }
            end_outline_stencil();
        }

        // Rooftop brazier flame (alive structures burn brightly!)
        shader.set_pass_mode(PASS_FLAME);
        shader.set_tint(flame_col);
        let flicker = 1.0 + (time * 12.0 + pos.x).sin() * 0.14;
        let fm = Matrix::from_srt(
            Vector3::new(pos.x, flame_y, pos.y),
            time * 2.0 + pos.y,
            Vector3::new(flame_scale, flame_scale * flicker, flame_scale),
        );
        unsafe {
            rlDisableDepthMask();
            DrawMesh(self.flame_mesh, mat, fm);
            rlEnableDepthMask();
        }
        shader.set_pass_mode(PASS_NORMAL);
        shader.set_tint([1.0, 1.0, 1.0, 1.0]);
    }

    /// Draws low-poly OSRS collapsed stone rubble where a turret has been destroyed!
    pub fn draw_turret_rubble(&self, pos: Vec2, shader: &WorldShader, mat: Material) {
        let m = Matrix::from_glam(Mat4::from_translation(Vec3::new(pos.x, 0.0, pos.y)));
        shader.set_pass_mode(PASS_NORMAL);
        shader.set_tint([0.92, 0.90, 0.88, 1.0]);
        unsafe {
            DrawMesh(self.turret_rubble, mat, m);
        }
        shader.set_tint([1.0, 1.0, 1.0, 1.0]);
    }

    /// Draws the glowing emerald prayer flame on an available Health Relic shrine.
    pub fn draw_relic_flame(&self, pos: Vec2, time: f32, shader: &WorldShader, mat: Material) {
        let bob = (time * 3.2).sin() * 0.12;
        shader.set_pass_mode(PASS_FLAME);
        shader.set_tint([0.46, 0.98, 0.62, 1.0]);
        let fm = Matrix::from_srt(
            Vector3::new(pos.x, 0.98 + bob, pos.y),
            time * 2.4,
            Vector3::new(0.85, 0.95, 0.85),
        );
        unsafe {
            rlDisableDepthMask();
            DrawMesh(self.flame_mesh, mat, fm);
            rlEnableDepthMask();
        }
        shader.set_pass_mode(PASS_NORMAL);
        shader.set_tint([1.0, 1.0, 1.0, 1.0]);
    }

    pub fn draw(&self, shader: &WorldShader, mat: Material, time: f32) {
        unsafe {
            // 1. Opaque terrain & darker moody bridge masonry
            shader.set_pass_mode(PASS_NORMAL);
            shader.set_tint([1.0, 1.0, 1.0, 1.0]);
            DrawMesh(self.landscape_mesh, mat, Matrix::IDENTITY);
            DrawMesh(self.bridge_mesh, mat, Matrix::IDENTITY);

            // 2. LoL-style tall grass bushes with gentle wind sway (double-sided blades)
            shader.set_pass_mode(PASS_BUSH);
            rlDisableBackfaceCulling();
            DrawMesh(self.bush_mesh, mat, Matrix::IDENTITY);
            rlEnableBackfaceCulling();

            // 3. Animated river water underneath bridge
            shader.set_pass_mode(PASS_WATER);
            DrawMesh(self.water_mesh, mat, Matrix::IDENTITY);

            // 4. Flickering torch/brazier flames
            shader.set_pass_mode(PASS_FLAME);
            rlDisableDepthMask();
            for f in &self.flames {
                let flicker = 1.0 + (time * 13.0 + f.phase).sin() * 0.14;
                let sway = (time * 7.5 + f.phase).cos() * 0.05;
                shader.set_tint(f.color);
                let m = Matrix::from_srt(
                    Vector3::new(f.pos.x + sway, f.pos.y, f.pos.z - sway),
                    time * 2.1 + f.phase,
                    Vector3::new(f.scale, f.scale * flicker, f.scale),
                );
                DrawMesh(self.flame_mesh, mat, m);
            }
            rlEnableDepthMask();
            shader.set_pass_mode(PASS_NORMAL);
            shader.set_tint([1.0, 1.0, 1.0, 1.0]);
        }
    }
}

impl Drop for MapRenderData {
    fn drop(&mut self) {
        unsafe {
            UnloadMesh(self.landscape_mesh);
            UnloadMesh(self.bridge_mesh);
            UnloadMesh(self.bush_mesh);
            UnloadMesh(self.water_mesh);
            UnloadMesh(self.flame_mesh);
            UnloadMesh(self.turret_blue);
            UnloadMesh(self.turret_red);
            UnloadMesh(self.turret_rubble);
            UnloadMesh(self.inhib_blue);
            UnloadMesh(self.inhib_red);
            UnloadMesh(self.nexus_blue);
            UnloadMesh(self.nexus_red);
        }
    }
}

#[inline]
fn bridge_half_width(u: f32) -> f32 {
    let abs_u = u.abs();
    let center_bulge = (1.0 - (abs_u / 13.0).min(1.0)).powi(2) * 3.2;
    let relic_alcove = if (abs_u - 16.5).abs() < 3.6 { 2.4 } else { 0.0 };
    8.6 + center_bulge + relic_alcove
}

fn build_bridge_deck(b: &mut MeshBuilder, to_world: impl Fn(f32, f32, f32) -> Vec3) {
    let u_steps = 44usize;
    let v_steps = 8usize;
    let u_min = -44.0_f32;
    let u_max = 44.0_f32;

    let sample_stone = |u: f32, v_norm: f32, i: usize, j: usize| -> Color {
        // Darker, moodier bridge masonry so champions, spells and torchlight pop cleanly (LoL contrast)
        let side_t = ((u + 44.0) / 88.0).clamp(0.0, 1.0);
        let stone_blue = Color::rgb(122, 120, 114);
        let stone_red = Color::rgb(90, 84, 82);
        let mut base = lerp_color(stone_blue, stone_red, side_t);

        let center_path = (1.0 - (v_norm.abs() / 0.42).min(1.0)).powi(2);
        let road = lerp_color(Color::rgb(112, 104, 86), Color::rgb(82, 74, 64), side_t);
        base = lerp_color(base, road, center_path * 0.55);

        let edge_t = ((v_norm.abs() - 0.72) / 0.28).clamp(0.0, 1.0);
        let moss = lerp_color(Color::rgb(72, 86, 60), Color::rgb(60, 56, 52), side_t);
        base = lerp_color(base, moss, edge_t * 0.45);

        let h = hash_u32((i as u32 * 73).wrapping_add(j as u32 * 151));
        let jit = 0.93 + (h as f32 / 255.0) * 0.12;
        shade_rgb([base.r, base.g, base.b], jit)
    };

    for iu in 0..u_steps {
        let u0 = lerp(u_min, u_max, iu as f32 / u_steps as f32);
        let u1 = lerp(u_min, u_max, (iu + 1) as f32 / u_steps as f32);
        let w0 = bridge_half_width(u0);
        let w1 = bridge_half_width(u1);

        for iv in 0..v_steps {
            let vn0 = lerp(-1.0, 1.0, iv as f32 / v_steps as f32);
            let vn1 = lerp(-1.0, 1.0, (iv + 1) as f32 / v_steps as f32);

            let p00 = to_world(u0, vn0 * w0, 0.0);
            let p10 = to_world(u1, vn0 * w1, 0.0);
            let p11 = to_world(u1, vn1 * w1, 0.0);
            let p01 = to_world(u0, vn1 * w0, 0.0);

            let c00 = sample_stone(u0, vn0, iu, iv);
            let c10 = sample_stone(u1, vn0, iu + 1, iv);
            let c11 = sample_stone(u1, vn1, iu + 1, iv + 1);
            let c01 = sample_stone(u0, vn1, iu, iv + 1);

            // CCW viewed from +Y: verify (p01-p00) x (p11-p00) => perp x diag = +Y?
            // diag = (1,0,1)/s2, perp = (-1,0,1)/s2.
            // perp x diag = (0, 1*(-1) - (-1)*1 ? Wait: (-1,0,1) x (1,0,1) = (0, 1*1 - (-1)*1, 0) = (0, +2, 0) -> +Y!
            // So p00 -> p01 -> p11 -> p10 is CCW upward (+Y)!
            b.push_quad(p00, p01, p11, p10, c00, c01, c11, c10);
        }

        // Solid masonry apron / stone side fascia hanging beneath the bridge edges
        for sign in [-1.0_f32, 1.0] {
            let top0 = to_world(u0, sign * w0, 0.0);
            let top1 = to_world(u1, sign * w1, 0.0);
            let bot0 = to_world(u0, sign * (w0 + 0.6), -2.2);
            let bot1 = to_world(u1, sign * (w1 + 0.6), -2.2);
            let side_t = ((u0 + 44.0) / 88.0).clamp(0.0, 1.0);
            let ct = lerp_color(Color::rgb(132, 128, 118), Color::rgb(96, 88, 86), side_t);
            let cb = lerp_color(Color::rgb(78, 76, 72), Color::rgb(54, 50, 50), side_t);
            if sign > 0.0 {
                b.push_quad(bot0, bot1, top1, top0, cb, cb, ct, ct);
            } else {
                b.push_quad(bot1, bot0, top0, top1, cb, cb, ct, ct);
            }
        }
    }

    // Center stone medallion ring in the middle of the bridge (flush at y=0.02 so planar shadows sit cleanly above it)
    b.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(0.0, 0.0, 0.0), rx: 4.3, rz: 4.3, color: Color::rgb(88, 84, 74) },
            LoftRing { center: Vec3::new(0.0, 0.02, 0.0), rx: 4.1, rz: 4.1, color: Color::rgb(122, 116, 100) },
        ],
        12,
        0.0,
        false,
        true,
    );
}

/// Builds a League of Legends-style tall grass brush patch:
/// - Clean dark mossy ground bed delineating the exact stealth boundary
/// - Hundreds of slender, arched, swaying tall grass blades (taller & richer in center,
///   tapering cleanly around the outer perimeter, gradient from deep shadowed roots to bright tips)
#[allow(clippy::too_many_arguments)]
fn build_lol_bush(
    ground_mesh: &mut MeshBuilder,
    bush_mesh: &mut MeshBuilder,
    diag: Vec2,
    perp: Vec2,
    bu: f32,
    bv: f32,
    hu: f32,
    hv: f32,
    bush_seed: u32,
) {
    // 1. Soft dark mossy floor bed showing the exact bush stealth footprint
    let bed_y = 0.025;
    let bed_col_center = Color::rgb(30, 52, 26);
    let bed_col_edge = Color::rgb(46, 68, 38);
    let ring_pts = 16usize;
    let center_w = diag * bu + perp * bv;
    let c3 = Vec3::new(center_w.x, bed_y, center_w.y);
    for i in 0..ring_pts {
        let a0 = i as f32 * std::f32::consts::TAU / ring_pts as f32;
        let a1 = (i + 1) as f32 * std::f32::consts::TAU / ring_pts as f32;
        // Rounded stadium/pill footprint matching the rectangular bush bounds
        let p0 = diag * (bu + a0.cos().signum() * a0.cos().abs().powf(0.65) * hu)
            + perp * (bv + a0.sin().signum() * a0.sin().abs().powf(0.65) * hv);
        let p1 = diag * (bu + a1.cos().signum() * a1.cos().abs().powf(0.65) * hu)
            + perp * (bv + a1.sin().signum() * a1.sin().abs().powf(0.65) * hv);
        ground_mesh.push_tri(
            c3,
            Vec3::new(p1.x, bed_y, p1.y),
            Vec3::new(p0.x, bed_y, p0.y),
            bed_col_center,
            bed_col_edge,
            bed_col_edge,
        );
    }

    // 2. Dense clusters of curved tall grass blades (authentic LoL brush silhouette!)
    let side_t = ((bu + 35.0) / 70.0).clamp(0.0, 1.0);
    let root_col = lerp_color(Color::rgb(22, 50, 22), Color::rgb(26, 44, 20), side_t);
    let mid_col = lerp_color(Color::rgb(48, 108, 38), Color::rgb(58, 96, 36), side_t);
    let tip_col = lerp_color(Color::rgb(104, 168, 58), Color::rgb(112, 148, 52), side_t);

    let cols = ((hu * 2.0) / 0.62).round().max(6.0) as usize;
    let rows = ((hv * 2.0) / 0.58).round().max(3.0) as usize;

    for iu in 0..cols {
        for iv in 0..rows {
            let nu = (iu as f32 + 0.5) / cols as f32 * 2.0 - 1.0; // [-1, 1]
            let nv = (iv as f32 + 0.5) / rows as f32 * 2.0 - 1.0; // [-1, 1]

            // Rounded pill mask so corners aren't harsh rectangles
            let radial = (nu.abs().powf(2.6) + nv.abs().powf(2.6)).powf(1.0 / 2.6);
            if radial > 1.04 {
                continue;
            }

            let seed = bush_seed
                .wrapping_mul(1009)
                .wrapping_add(iu as u32 * 73)
                .wrapping_add(iv as u32 * 211);
            let ju = ((hash_u32(seed) as f32 / 255.0) - 0.5) * 0.45;
            let jv = ((hash_u32(seed + 7) as f32 / 255.0) - 0.5) * 0.45;

            let base_p = diag * (bu + nu * (hu - 0.25) + ju) + perp * (bv + nv * (hv - 0.20) + jv);

            // Taller lush blades in the core, shorter fanning blades on the perimeter
            let edge_falloff = (1.0 - (radial * 0.72).powi(2)).clamp(0.42, 1.0);
            let tuft_blades = 3usize;
            for b_idx in 0..tuft_blades {
                let bs = seed.wrapping_add(b_idx as u32 * 37);
                let ang = (hash_u32(bs + 11) as f32 / 255.0) * std::f32::consts::TAU;
                let lean = 0.24 + (hash_u32(bs + 19) as f32 / 255.0) * 0.34;
                let height = (0.92 + (hash_u32(bs + 29) as f32 / 255.0) * 0.55) * edge_falloff;
                let width = 0.14 + (hash_u32(bs + 41) as f32 / 255.0) * 0.08;

                let dir = Vec2::new(ang.cos(), ang.sin());
                let side = Vec2::new(-dir.y, dir.x);
                let jit_tip = 0.90 + (hash_u32(bs + 53) as f32 / 255.0) * 0.20;
                let this_tip = shade_rgb([tip_col.r, tip_col.g, tip_col.b], jit_tip);

                // 2-segment arched grass blade (root quad -> curved tapered tip triangle)
                let b_left = Vec3::new(base_p.x - side.x * width, 0.02, base_p.y - side.y * width);
                let b_right = Vec3::new(base_p.x + side.x * width, 0.02, base_p.y + side.y * width);

                let mid_p = base_p + dir * (lean * 0.38);
                let mid_w = width * 0.62;
                let m_left = Vec3::new(mid_p.x - side.x * mid_w, height * 0.54, mid_p.y - side.y * mid_w);
                let m_right = Vec3::new(mid_p.x + side.x * mid_w, height * 0.54, mid_p.y + side.y * mid_w);

                let tip_p = base_p + dir * lean;
                let tip = Vec3::new(tip_p.x, height, tip_p.y);

                // Upward-tilted soft normals so blades catch sunlight gracefully without harsh faceting
                let n_bot = Vec3::new(dir.x * 0.3, 0.95, dir.y * 0.3).normalize();
                let n_top = Vec3::new(dir.x * 0.5, 0.86, dir.y * 0.5).normalize();

                bush_mesh.push_tri_normals(b_left, b_right, m_right, n_bot, n_bot, n_top, root_col, root_col, mid_col);
                bush_mesh.push_tri_normals(b_left, m_right, m_left, n_bot, n_top, n_top, root_col, mid_col, mid_col);
                bush_mesh.push_tri_normals(m_left, m_right, tip, n_top, n_top, n_top, mid_col, mid_col, this_tip);
            }
        }
    }
}

fn build_bridge_walls_and_arches(
    b: &mut MeshBuilder,
    diag: Vec2,
    perp: Vec2,
    to_world: impl Fn(f32, f32, f32) -> Vec3,
    flames: &mut Vec<FlameEmitter>,
    torch_lights: &mut Vec<Vec3>,
) {
    let bridge_yaw = (-diag.y).atan2(diag.x);
    let segments = 22usize;
    let u_min = -36.0_f32;
    let u_max = 36.0_f32;

    for i in 0..segments {
        let u0 = lerp(u_min, u_max, i as f32 / segments as f32);
        let u1 = lerp(u_min, u_max, (i + 1) as f32 / segments as f32);
        let um = (u0 + u1) * 0.5;
        let side_t = ((um + 44.0) / 88.0).clamp(0.0, 1.0);
        let wall_top = lerp_color(Color::rgb(120, 118, 110), Color::rgb(84, 78, 76), side_t);
        let wall_mid = lerp_color(Color::rgb(92, 90, 84), Color::rgb(64, 58, 58), side_t);
        let wall_bot = Color::rgb(48, 46, 44);

        for sign in [-1.0_f32, 1.0] {
            let p0 = diag * u0 + perp * (sign * (bridge_half_width(u0) + 0.35));
            let p1 = diag * u1 + perp * (sign * (bridge_half_width(u1) + 0.35));
            let delta = p1 - p0;
            let seg_len = delta.length();
            let seg_yaw = (-delta.y).atan2(delta.x);
            let mid = (p0 + p1) * 0.5;

            // Continuous low parapet stone wall
            let mat = Mat4::from_translation(Vec3::new(mid.x, 0.48, mid.y))
                * Mat4::from_rotation_y(seg_yaw);
            b.push_oriented_box(
                mat,
                Vec3::new(seg_len * 0.52, 0.52, 0.52),
                Vec3::new(seg_len * 0.52, 0.52, 0.44),
                wall_top,
                wall_mid,
                wall_bot,
            );

            // Alternating medieval merlons (crenellations) atop the parapet
            if i % 2 == 0 {
                let merlon_mat = Mat4::from_translation(Vec3::new(mid.x, 1.15, mid.y))
                    * Mat4::from_rotation_y(seg_yaw);
                b.push_oriented_box(
                    merlon_mat,
                    Vec3::new(seg_len * 0.28, 0.22, 0.46),
                    Vec3::new(seg_len * 0.25, 0.22, 0.42),
                    shade_rgb([wall_top.r, wall_top.g, wall_top.b], 1.08),
                    wall_top,
                    wall_mid,
                );
            }
        }

        // Tall buttress piers plunging into the river every 3 segments + iron braziers
        if i % 4 == 1 {
            for sign in [-1.0_f32, 1.0] {
                let w = bridge_half_width(um) + 0.55;
                let pier_pos = to_world(um, sign * w, 0.0);

                // Pier extending deep down into the river
                let pier_mat = Mat4::from_translation(Vec3::new(pier_pos.x, -2.1, pier_pos.z))
                    * Mat4::from_rotation_y(bridge_yaw);
                b.push_oriented_box(
                    pier_mat,
                    Vec3::new(1.15, 4.1, 1.15),
                    Vec3::new(0.88, 4.1, 0.88),
                    wall_top,
                    wall_mid,
                    Color::rgb(52, 56, 54),
                );

                // Cap stone & iron brazier bowl on alternating piers
                let cap_mat = Mat4::from_translation(Vec3::new(pier_pos.x, 2.08, pier_pos.z))
                    * Mat4::from_rotation_y(bridge_yaw);
                b.push_oriented_box(
                    cap_mat,
                    Vec3::new(0.95, 0.16, 0.95),
                    Vec3::new(0.82, 0.16, 0.82),
                    shade_rgb([wall_top.r, wall_top.g, wall_top.b], 1.12),
                    wall_top,
                    wall_mid,
                );

                // Iron brazier basket
                b.push_loft(
                    &[
                        LoftRing { center: Vec3::new(pier_pos.x, 2.22, pier_pos.z), rx: 0.24, rz: 0.24, color: Color::rgb(46, 48, 52) },
                        LoftRing { center: Vec3::new(pier_pos.x, 2.52, pier_pos.z), rx: 0.42, rz: 0.42, color: Color::rgb(68, 66, 68) },
                    ],
                    6,
                    0.0,
                    false,
                    true,
                    false,
                );

                let fpos = Vec3::new(pier_pos.x, 2.48, pier_pos.z);
                flames.push(FlameEmitter {
                    pos: fpos,
                    scale: 0.85,
                    phase: i as f32 * 1.7 + sign * 2.1,
                    color: [1.0, 0.85, 0.55, 1.0],
                });
                if torch_lights.len() < 12 && (i == 5 || i == 9 || i == 13 || i == 17) {
                    torch_lights.push(fpos + Vec3::new(0.0, 0.6, 0.0));
                }
            }
        }
    }
}

fn build_base_plaza(
    b: &mut MeshBuilder,
    base_center: Vec2,
    fountain_center: Vec2,
    team: Team,
    flames: &mut Vec<FlameEmitter>,
    torch_lights: &mut Vec<Vec3>,
) {
    let (stone_top, stone_side, accent, trim) = match team {
        Team::Blue => (
            Color::rgb(126, 124, 116),
            Color::rgb(82, 80, 76),
            Color::rgb(46, 104, 184),
            Color::rgb(184, 154, 72),
        ),
        _ => (
            Color::rgb(86, 78, 76),
            Color::rgb(54, 48, 48),
            Color::rgb(162, 38, 34),
            Color::rgb(164, 102, 44),
        ),
    };

    // Smooth octagonal courtyard platform with crisp solid OSRS stone bands (no muddy gradients)
    b.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(base_center.x, -4.5, base_center.y), rx: 14.8, rz: 14.8, color: Color::rgb(64, 62, 58) },
            LoftRing { center: Vec3::new(base_center.x, 0.0, base_center.y), rx: 14.1, rz: 14.1, color: stone_side },
            LoftRing { center: Vec3::new(base_center.x, 0.15, base_center.y), rx: 13.8, rz: 13.8, color: stone_top },
        ],
        8,
        std::f32::consts::FRAC_PI_8,
        false,
        true,
    );

    // Elevated fountain dais with crisp stone steps, gold/bronze rim & healing pool
    b.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(fountain_center.x, 0.1, fountain_center.y), rx: 5.8, rz: 5.8, color: stone_side },
            LoftRing { center: Vec3::new(fountain_center.x, 0.55, fountain_center.y), rx: 5.3, rz: 5.3, color: stone_top },
        ],
        12,
        0.0,
        false,
        true,
    );
    b.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(fountain_center.x, 0.55, fountain_center.y), rx: 3.55, rz: 3.55, color: trim },
            LoftRing { center: Vec3::new(fountain_center.x, 0.68, fountain_center.y), rx: 3.45, rz: 3.45, color: trim },
        ],
        12,
        0.0,
        false,
        true,
    );
    b.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(fountain_center.x, 0.65, fountain_center.y), rx: 3.12, rz: 3.12, color: accent },
            LoftRing { center: Vec3::new(fountain_center.x, 0.70, fountain_center.y), rx: 3.10, rz: 3.10, color: accent },
        ],
        12,
        0.0,
        false,
        true,
    );

    // 4 heraldic corner braziers framing the fountain
    for k in 0..4 {
        let ang = k as f32 * std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_4;
        let px = fountain_center.x + ang.cos() * 4.7;
        let pz = fountain_center.y + ang.sin() * 4.7;
        b.push_loft_solid(
            &[
                LoftRing { center: Vec3::new(px, 0.55, pz), rx: 0.48, rz: 0.48, color: stone_side },
                LoftRing { center: Vec3::new(px, 2.35, pz), rx: 0.34, rz: 0.34, color: Color::rgb(52, 52, 56) },
                LoftRing { center: Vec3::new(px, 2.65, pz), rx: 0.46, rz: 0.46, color: Color::rgb(52, 52, 56) },
            ],
            6,
            0.0,
            false,
            true,
        );
        let fpos = Vec3::new(px, 2.65, pz);
        flames.push(FlameEmitter {
            pos: fpos,
            scale: 0.9,
            phase: k as f32 * 1.3,
            color: [1.0, 0.68, 0.24, 1.0],
        });
        if k == 0 && torch_lights.len() < 12 {
            torch_lights.push(fpos + Vec3::new(0.0, 0.7, 0.0));
        }
    }
}

/// OSRS-meets-LoL Guardian Statue Turret (facing +X in local space):
/// - Blue: stoic hooded stone guardian holding an arcane focus aloft
/// - Red: horned dark-stone guardian with angular pauldrons & crimson focus
fn build_medieval_turret(
    b: &mut MeshBuilder,
    pos: Vec2,
    radius: f32,
    team: Team,
    idx: usize,
    flames: &mut Vec<FlameEmitter>,
    torch_lights: &mut Vec<Vec3>,
) {
    let is_blue = team == Team::Blue;
    let (stone_hi, stone_mid, stone_lo, accent, trim, flame_tint) = if is_blue {
        (
            Color::rgb(178, 176, 166),
            Color::rgb(142, 140, 132),
            Color::rgb(96, 94, 88),
            Color::rgb(46, 108, 198),
            Color::rgb(198, 168, 76),
            [0.65, 0.88, 1.0, 1.0],
        )
    } else {
        (
            Color::rgb(122, 112, 110),
            Color::rgb(92, 82, 82),
            Color::rgb(58, 52, 52),
            Color::rgb(178, 42, 36),
            Color::rgb(168, 104, 48),
            [1.0, 0.56, 0.32, 1.0],
        )
    };

    // 1. Stepped octagonal stone pedestal with faction trim band
    b.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(pos.x, 0.0, pos.y), rx: radius * 1.16, rz: radius * 1.16, color: stone_lo },
            LoftRing { center: Vec3::new(pos.x, 0.45, pos.y), rx: radius * 1.02, rz: radius * 1.02, color: stone_mid },
            LoftRing { center: Vec3::new(pos.x, 0.92, pos.y), rx: radius * 0.88, rz: radius * 0.88, color: accent },
            LoftRing { center: Vec3::new(pos.x, 1.12, pos.y), rx: radius * 0.84, rz: radius * 0.84, color: stone_hi },
        ],
        8,
        std::f32::consts::FRAC_PI_8,
        false,
        true,
    );

    // 2. Sculpted robed guardian torso (wide robe base -> tapered waist -> heroic stone chest)
    b.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(pos.x, 1.12, pos.y), rx: 0.72, rz: 0.86, color: stone_mid },
            LoftRing { center: Vec3::new(pos.x, 2.05, pos.y), rx: 0.58, rz: 0.72, color: stone_hi },
            LoftRing { center: Vec3::new(pos.x, 2.35, pos.y), rx: 0.52, rz: 0.64, color: trim },
            LoftRing { center: Vec3::new(pos.x, 2.52, pos.y), rx: 0.60, rz: 0.78, color: stone_hi },
            LoftRing { center: Vec3::new(pos.x, 3.28, pos.y), rx: 0.66, rz: 0.92, color: stone_hi },
            LoftRing { center: Vec3::new(pos.x, 3.42, pos.y), rx: 0.42, rz: 0.52, color: stone_mid },
        ],
        6,
        0.0,
        false,
        true,
    );

    // 3. Front heraldic stone tabard/stole facing down the bridge (+X)
    let stole = [
        Vec2::new(-0.24, 0.95),
        Vec2::new(0.24, 0.95),
        Vec2::new(0.20, -0.82),
        Vec2::new(0.0, -1.02),
        Vec2::new(-0.20, -0.82),
    ];
    let stole_m = Mat4::from_translation(Vec3::new(pos.x + 0.66, 2.22, pos.y))
        * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2);
    b.push_beveled_plate(
        stole_m,
        &stole,
        Vec2::new(0.0, 0.10),
        0.06,
        0.02,
        accent,
        shade_rgb([accent.r, accent.g, accent.b], 0.72),
    );

    // 4. Sculpted stone pauldrons (clean beveled blocks for Blue; sharp angled spikes for Red)
    for sign in [-1.0_f32, 1.0] {
        let pm = Mat4::from_translation(Vec3::new(pos.x + 0.02, 3.16, pos.y + sign * 0.92))
            * Mat4::from_rotation_x(sign * if is_blue { 0.22 } else { -0.35 });
        let (hb, ht) = if is_blue {
            (Vec3::new(0.42, 0.26, 0.34), Vec3::new(0.32, 0.26, 0.24))
        } else {
            (Vec3::new(0.46, 0.28, 0.38), Vec3::new(0.18, 0.34, 0.14))
        };
        b.push_oriented_box(pm, hb, ht, stone_hi, stone_mid, stone_lo);
    }

    // 5. Hooded guardian head (shadowed visage + pointed OSRS hood; Red adds twin geometric horns!)
    let face_m = Mat4::from_translation(Vec3::new(pos.x + 0.14, 3.74, pos.y));
    b.push_oriented_box_solid(
        face_m,
        Vec3::new(0.26, 0.28, 0.24),
        Vec3::new(0.24, 0.28, 0.22),
        Color::rgb(34, 34, 38), // Deep shadowed hood interior
    );
    // Hood cowl wrapping back & crown
    b.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(pos.x - 0.04, 3.42, pos.y), rx: 0.48, rz: 0.46, color: stone_mid },
            LoftRing { center: Vec3::new(pos.x - 0.06, 3.96, pos.y), rx: 0.50, rz: 0.44, color: stone_hi },
            LoftRing { center: Vec3::new(pos.x - 0.18, 4.38, pos.y), rx: 0.14, rz: 0.12, color: stone_hi },
        ],
        6,
        0.0,
        false,
        true,
    );
    if !is_blue {
        // Twin angular horns crowning the Red guardian
        for sign in [-1.0_f32, 1.0] {
            let hm = Mat4::from_translation(Vec3::new(pos.x + 0.06, 4.26, pos.y + sign * 0.36))
                * Mat4::from_rotation_x(sign * -0.45)
                * Mat4::from_rotation_z(-0.22);
            b.push_oriented_box(
                hm,
                Vec3::new(0.12, 0.36, 0.12),
                Vec3::new(0.03, 0.36, 0.03),
                stone_hi,
                stone_mid,
                stone_lo,
            );
        }
    }

    // 6. Raised stone arms cradling the overhead arcane focus brazier at y ~ 4.65
    for sign in [-1.0_f32, 1.0] {
        // Upper arm extending outward & up
        let ua = Mat4::from_translation(Vec3::new(pos.x + 0.22, 3.68, pos.y + sign * 0.86))
            * Mat4::from_rotation_x(sign * 0.34)
            * Mat4::from_rotation_z(-0.28);
        b.push_oriented_box(
            ua,
            Vec3::new(0.20, 0.52, 0.20),
            Vec3::new(0.18, 0.52, 0.18),
            stone_hi,
            stone_mid,
            stone_lo,
        );
        // Forearm curving inward toward the central focus cradle
        let fa = Mat4::from_translation(Vec3::new(pos.x + 0.16, 4.34, pos.y + sign * 0.52))
            * Mat4::from_rotation_x(sign * -0.68)
            * Mat4::from_rotation_z(0.18);
        b.push_oriented_box(
            fa,
            Vec3::new(0.17, 0.42, 0.17),
            Vec3::new(0.14, 0.42, 0.14),
            stone_hi,
            stone_mid,
            stone_lo,
        );
    }

    // Central stone/iron focus bowl held aloft between the statue's hands
    b.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(pos.x, 4.46, pos.y), rx: 0.26, rz: 0.26, color: Color::rgb(48, 48, 52) },
            LoftRing { center: Vec3::new(pos.x, 4.78, pos.y), rx: 0.48, rz: 0.48, color: trim },
        ],
        6,
        0.0,
        false,
        true,
    );

    let fpos = Vec3::new(pos.x, 4.78, pos.y);
    flames.push(FlameEmitter {
        pos: fpos,
        scale: 1.38,
        phase: idx as f32 * 1.9,
        color: flame_tint,
    });
    if torch_lights.len() < 12 {
        torch_lights.push(fpos + Vec3::new(0.0, 0.5, 0.0));
    }
}

/// OSRS Runecrafting-inspired standing-stone altar with a floating carved runic crystal.
fn build_runic_inhibitor(
    b: &mut MeshBuilder,
    pos: Vec2,
    radius: f32,
    team: Team,
    flames: &mut Vec<FlameEmitter>,
) {
    let (stone_hi, stone_lo, crystal_hi, crystal_lo, rune_col) = match team {
        Team::Blue => (
            Color::rgb(154, 156, 150),
            Color::rgb(96, 98, 94),
            Color::rgb(112, 206, 255),
            Color::rgb(42, 114, 208),
            [0.42, 0.78, 1.0, 1.0],
        ),
        _ => (
            Color::rgb(112, 102, 100),
            Color::rgb(68, 60, 60),
            Color::rgb(255, 112, 76),
            Color::rgb(176, 36, 32),
            [1.0, 0.42, 0.32, 1.0],
        ),
    };

    // Stepped ancient altar dais
    b.push_loft(
        &[
            LoftRing { center: Vec3::new(pos.x, 0.0, pos.y), rx: radius * 1.15, rz: radius * 1.15, color: stone_lo },
            LoftRing { center: Vec3::new(pos.x, 0.45, pos.y), rx: radius * 0.96, rz: radius * 0.96, color: stone_hi },
            LoftRing { center: Vec3::new(pos.x, 0.85, pos.y), rx: radius * 0.68, rz: radius * 0.68, color: stone_hi },
        ],
        8,
        0.0,
        false,
        true,
        false,
    );

    // 5 inward-leaning standing menhirs around the altar
    for k in 0..5 {
        let ang = k as f32 * std::f32::consts::TAU / 5.0;
        let mx = pos.x + ang.cos() * radius * 0.85;
        let mz = pos.y + ang.sin() * radius * 0.85;
        let m = Mat4::from_translation(Vec3::new(mx, 1.45, mz))
            * Mat4::from_rotation_y(-ang)
            * Mat4::from_rotation_z(0.16);
        b.push_oriented_box(
            m,
            Vec3::new(0.28, 1.05, 0.34),
            Vec3::new(0.14, 1.05, 0.18),
            stone_hi,
            stone_hi,
            stone_lo,
        );
    }

    // Floating carved octahedral runic crystal in the center of the menhir ring
    b.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(pos.x, 1.18, pos.y), rx: 0.04, rz: 0.04, color: crystal_lo },
            LoftRing { center: Vec3::new(pos.x, 1.88, pos.y), rx: 0.56, rz: 0.56, color: crystal_hi },
            LoftRing { center: Vec3::new(pos.x, 2.58, pos.y), rx: 0.04, rz: 0.04, color: crystal_hi },
        ],
        4,
        std::f32::consts::FRAC_PI_4,
        false,
        false,
    );

    flames.push(FlameEmitter {
        pos: Vec3::new(pos.x, 2.55, pos.y),
        scale: 1.15,
        phase: pos.x * 0.1,
        color: rune_col,
    });
}

/// Grand OSRS Citadel Nexus with stepped dais, 4 flame pillars & central carved obelisk.
fn build_nexus_citadel(
    b: &mut MeshBuilder,
    pos: Vec2,
    radius: f32,
    team: Team,
    flames: &mut Vec<FlameEmitter>,
    torch_lights: &mut Vec<Vec3>,
) {
    let (stone_hi, stone_lo, team_col) = match team {
        Team::Blue => (
            Color::rgb(178, 174, 162),
            Color::rgb(110, 108, 100),
            Color::rgb(46, 110, 204),
        ),
        _ => (
            Color::rgb(118, 108, 106),
            Color::rgb(68, 60, 60),
            Color::rgb(184, 42, 36),
        ),
    };

    // Grand stepped octagonal plinth (crisp solid stone steps)
    b.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(pos.x, 0.0, pos.y), rx: radius * 1.22, rz: radius * 1.22, color: stone_lo },
            LoftRing { center: Vec3::new(pos.x, 0.55, pos.y), rx: radius * 1.10, rz: radius * 1.10, color: stone_hi },
            LoftRing { center: Vec3::new(pos.x, 1.05, pos.y), rx: radius * 0.82, rz: radius * 0.82, color: stone_hi },
        ],
        8,
        std::f32::consts::FRAC_PI_8,
        false,
        true,
    );

    // Tall carved central runic obelisk (crisp solid bands: stone base -> team inlay -> stone shaft -> gold pyramid cap!)
    b.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(pos.x, 1.05, pos.y), rx: 1.08, rz: 1.08, color: stone_lo },
            LoftRing { center: Vec3::new(pos.x, 1.55, pos.y), rx: 0.95, rz: 0.95, color: team_col },
            LoftRing { center: Vec3::new(pos.x, 2.25, pos.y), rx: 0.88, rz: 0.88, color: stone_hi },
            LoftRing { center: Vec3::new(pos.x, 4.35, pos.y), rx: 0.62, rz: 0.62, color: Color::rgb(214, 182, 74) },
            LoftRing { center: Vec3::new(pos.x, 5.45, pos.y), rx: 0.04, rz: 0.04, color: Color::rgb(214, 182, 74) },
        ],
        4,
        std::f32::consts::FRAC_PI_4,
        false,
        false,
    );

    // 4 corner stone pillars with warm fire braziers + inward flying buttress arches
    for k in 0..4 {
        let ang = k as f32 * std::f32::consts::FRAC_PI_2;
        let px = pos.x + ang.cos() * radius * 0.95;
        let pz = pos.y + ang.sin() * radius * 0.95;
        b.push_loft_solid(
            &[
                LoftRing { center: Vec3::new(px, 0.5, pz), rx: 0.44, rz: 0.44, color: stone_lo },
                LoftRing { center: Vec3::new(px, 2.7, pz), rx: 0.34, rz: 0.34, color: Color::rgb(50, 50, 54) },
                LoftRing { center: Vec3::new(px, 2.95, pz), rx: 0.45, rz: 0.45, color: Color::rgb(50, 50, 54) },
            ],
            4,
            std::f32::consts::FRAC_PI_4,
            false,
            true,
        );
        // Sweeping stone buttress arch linking corner pillar inward to the central obelisk
        let ax = pos.x + ang.cos() * radius * 0.58;
        let az = pos.y + ang.sin() * radius * 0.58;
        let arch_m = Mat4::from_translation(Vec3::new(ax, 3.15, az))
            * Mat4::from_rotation_y(-ang)
            * Mat4::from_rotation_z(0.62);
        b.push_oriented_box(
            arch_m,
            Vec3::new(0.18, 0.92, 0.22),
            Vec3::new(0.14, 0.92, 0.16),
            stone_hi,
            stone_hi,
            stone_lo,
        );
        let fpos = Vec3::new(px, 2.95, pz);
        flames.push(FlameEmitter {
            pos: fpos,
            scale: 1.05,
            phase: k as f32 * 1.5,
            color: [1.0, 0.68, 0.22, 1.0],
        });
        if k == 0 && torch_lights.len() < 12 {
            torch_lights.push(fpos + Vec3::new(0.0, 0.6, 0.0));
        }
    }
}

/// Small mossy stone Prayer Shrine base for Health Relics (flame is drawn dynamically when available).
fn build_prayer_relic_base(b: &mut MeshBuilder, pos: Vec2, radius: f32) {
    b.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(pos.x, 0.0, pos.y), rx: radius * 0.95, rz: radius * 0.95, color: Color::rgb(78, 86, 72) },
            LoftRing { center: Vec3::new(pos.x, 0.42, pos.y), rx: radius * 0.72, rz: radius * 0.72, color: Color::rgb(112, 118, 104) },
            LoftRing { center: Vec3::new(pos.x, 0.92, pos.y), rx: radius * 0.45, rz: radius * 0.45, color: Color::rgb(134, 138, 126) },
        ],
        6,
        0.0,
        false,
        true,
    );
}

/// Low-poly OSRS collapsed stone masonry plinth & scattered blocks rendered where a turret fell!
fn build_turret_rubble_mesh() -> Mesh {
    let mut b = MeshBuilder::with_capacity(140);
    let stone_hi = Color::rgb(122, 114, 102);
    let stone_mid = Color::rgb(92, 86, 78);
    let stone_lo = Color::rgb(64, 60, 56);

    // Cracked octagonal stone stump
    b.push_loft_solid(
        &[
            LoftRing { center: Vec3::new(0.0, 0.0, 0.0), rx: 1.58, rz: 1.58, color: stone_lo },
            LoftRing { center: Vec3::new(0.0, 0.34, 0.0), rx: 1.38, rz: 1.38, color: stone_mid },
            LoftRing { center: Vec3::new(0.0, 0.56, 0.0), rx: 1.05, rz: 1.05, color: stone_hi },
        ],
        8,
        std::f32::consts::FRAC_PI_8,
        false,
        true,
    );

    // Scattered tumbled parapet stones around the stump
    for k in 0..6 {
        let ang = k as f32 * (std::f32::consts::TAU / 6.0) + 0.35;
        let dist = 0.72 + (k % 2) as f32 * 0.48;
        let px = ang.cos() * dist;
        let pz = ang.sin() * dist;
        let py = 0.24 + (k % 3) as f32 * 0.10;
        let m = Mat4::from_translation(Vec3::new(px, py, pz))
            * Mat4::from_rotation_y(ang * 1.7)
            * Mat4::from_rotation_x(0.32 * if k % 2 == 0 { 1.0 } else { -1.0 });
        b.push_oriented_box_solid(
            m,
            Vec3::new(0.34, 0.22, 0.28),
            Vec3::new(0.28, 0.20, 0.24),
            if k % 2 == 0 { stone_hi } else { stone_mid },
        );
    }

    b.compute_osrs_normals(58.0);
    b.upload()
}

/// Populates surrounding valley banks with authentic OSRS Oaks, Pines, Dead Trees & Mining Rocks.
fn populate_scenic_props(b: &mut MeshBuilder, diag: Vec2, perp: Vec2, river_y: f32) {
    for i in 0..84u32 {
        let h1 = hash_u32(i * 197 + 13);
        let h2 = hash_u32(i * 353 + 29);
        let h3 = hash_u32(i * 571 + 47);

        let u = (h1 as f32 / 255.0) * 116.0 - 58.0;
        let side = if (i & 1) == 0 { 1.0 } else { -1.0 };
        let v = side * (17.5 + (h2 as f32 / 255.0) * 28.0);

        let wp = diag * u + perp * v;
        let y = sample_hill_y(wp.x, wp.y, diag, perp);
        if y < river_y + 0.5 {
            continue; // Don't place trees underwater
        }

        let is_wild = u > 12.0;
        let scale = 0.85 + (h3 as f32 / 255.0) * 0.55;

        if i % 4 == 0 {
            // OSRS Mining Rock cluster (grey faceted boulder + subtle ore vein accent)
            let rock_hi = Color::rgb(132, 130, 124);
            let rock_mid = Color::rgb(96, 94, 90);
            let rock_lo = Color::rgb(64, 62, 60);
            b.push_faceted_cluster(
                Vec3::new(wp.x, y + 0.55 * scale, wp.y),
                1.35 * scale,
                1.05 * scale,
                i * 17,
                rock_hi,
                rock_mid,
                rock_lo,
            );
            // Tiny ore vein chunk poking out (iron/mithril/gold)
            let ore = match i % 3 {
                0 => Color::rgb(118, 92, 72),   // Iron
                1 => Color::rgb(92, 108, 152),  // Mithril
                _ => Color::rgb(212, 174, 68),  // Gold
            };
            b.push_faceted_cluster(
                Vec3::new(wp.x + 0.42 * scale, y + 0.72 * scale, wp.y - 0.25 * scale),
                0.38 * scale,
                0.32 * scale,
                i * 23,
                ore,
                shade_rgb([ore.r, ore.g, ore.b], 0.8),
                shade_rgb([ore.r, ore.g, ore.b], 0.55),
            );
        } else if is_wild && (h3 & 1) == 0 {
            // Wilderness twisted dead tree (classic OSRS silhouette)
            add_dead_tree(b, Vec3::new(wp.x, y - 0.15, wp.y), scale, i);
        } else if (h3 % 3) == 0 {
            // Tiered conifer / pine tree
            add_pine_tree(b, Vec3::new(wp.x, y - 0.15, wp.y), scale, is_wild);
        } else {
            // Classic Lumbridge / Varrock Oak tree
            add_oak_tree(b, Vec3::new(wp.x, y - 0.15, wp.y), scale, i, is_wild);
        }
    }
}

fn add_oak_tree(b: &mut MeshBuilder, base: Vec3, scale: f32, seed: u32, wild: bool) {
    let bark_lo = Color::rgb(72, 52, 34);
    let bark_hi = Color::rgb(104, 76, 48);
    let lean_x = ((hash_u32(seed + 5) as f32 / 255.0) - 0.5) * 0.55 * scale;
    let lean_z = ((hash_u32(seed + 9) as f32 / 255.0) - 0.5) * 0.55 * scale;

    // Tapered organic lofted trunk
    b.push_loft(
        &[
            LoftRing { center: base, rx: 0.58 * scale, rz: 0.58 * scale, color: bark_lo },
            LoftRing { center: base + Vec3::new(lean_x * 0.4, 1.5 * scale, lean_z * 0.4), rx: 0.38 * scale, rz: 0.36 * scale, color: bark_hi },
            LoftRing { center: base + Vec3::new(lean_x, 3.1 * scale, lean_z), rx: 0.24 * scale, rz: 0.24 * scale, color: bark_hi },
        ],
        6,
        0.0,
        false,
        false,
        false,
    );

    // 3 overlapping OSRS faceted leaf clusters
    let (top, mid, bot) = if wild {
        (Color::rgb(108, 114, 58), Color::rgb(78, 84, 44), Color::rgb(48, 52, 30))
    } else {
        (Color::rgb(96, 152, 54), Color::rgb(66, 118, 42), Color::rgb(40, 76, 28))
    };

    let crown = base + Vec3::new(lean_x, 3.8 * scale, lean_z);
    b.push_faceted_cluster(crown, 2.05 * scale, 1.45 * scale, seed, top, mid, bot);
    b.push_faceted_cluster(
        crown + Vec3::new(1.05 * scale, -0.45 * scale, 0.55 * scale),
        1.35 * scale,
        1.0 * scale,
        seed + 41,
        top,
        mid,
        bot,
    );
    b.push_faceted_cluster(
        crown + Vec3::new(-0.95 * scale, -0.35 * scale, -0.65 * scale),
        1.25 * scale,
        0.95 * scale,
        seed + 83,
        top,
        mid,
        bot,
    );
}

fn add_pine_tree(b: &mut MeshBuilder, base: Vec3, scale: f32, wild: bool) {
    let bark = Color::rgb(78, 56, 38);
    b.push_loft(
        &[
            LoftRing { center: base, rx: 0.36 * scale, rz: 0.36 * scale, color: Color::rgb(58, 42, 28) },
            LoftRing { center: base + Vec3::new(0.0, 2.0 * scale, 0.0), rx: 0.24 * scale, rz: 0.24 * scale, color: bark },
        ],
        5,
        0.0,
        false,
        false,
        false,
    );

    let (top, bot) = if wild {
        (Color::rgb(68, 88, 60), Color::rgb(34, 48, 36))
    } else {
        (Color::rgb(58, 114, 56), Color::rgb(28, 64, 38))
    };

    for tier in 0..3 {
        let y0 = (1.35 + tier as f32 * 1.45) * scale;
        let y1 = y0 + (2.35 - tier as f32 * 0.25) * scale;
        let r = (1.85 - tier as f32 * 0.42) * scale;
        b.push_loft(
            &[
                LoftRing { center: base + Vec3::new(0.0, y0, 0.0), rx: r, rz: r, color: bot },
                LoftRing { center: base + Vec3::new(0.0, y1, 0.0), rx: 0.04, rz: 0.04, color: top },
            ],
            6,
            tier as f32 * 0.5,
            true,
            false,
            false,
        );
    }
}

fn add_dead_tree(b: &mut MeshBuilder, base: Vec3, scale: f32, seed: u32) {
    let lo = Color::rgb(68, 62, 58);
    let hi = Color::rgb(104, 96, 88);
    b.push_loft(
        &[
            LoftRing { center: base, rx: 0.50 * scale, rz: 0.46 * scale, color: lo },
            LoftRing { center: base + Vec3::new(0.2 * scale, 1.8 * scale, -0.1 * scale), rx: 0.30 * scale, rz: 0.28 * scale, color: hi },
            LoftRing { center: base + Vec3::new(-0.25 * scale, 3.4 * scale, 0.2 * scale), rx: 0.14 * scale, rz: 0.14 * scale, color: hi },
        ],
        5,
        0.0,
        false,
        false,
        false,
    );
    // 2 gnarled dead limbs
    for k in 0..2 {
        let ang = (seed as f32) + k as f32 * 2.4;
        let m = Mat4::from_translation(base + Vec3::new(0.0, 2.5 * scale, 0.0))
            * Mat4::from_rotation_y(ang)
            * Mat4::from_rotation_z(0.68);
        b.push_oriented_box(
            m,
            Vec3::new(0.14 * scale, 0.9 * scale, 0.14 * scale),
            Vec3::new(0.05 * scale, 0.9 * scale, 0.05 * scale),
            hi,
            hi,
            lo,
        );
    }
}

/// Bakes sparse OSRS-style pebbles & small grass tufts along the bridge parapet edges
/// (0 extra draw calls, preserves the clean Gouraud bridge surface).
fn populate_bridge_micro_details(
    b: &mut MeshBuilder,
    to_world: impl Fn(f32, f32, f32) -> Vec3,
) {
    // 1. A few small pebbles tucked near the stone parapet edges
    for i in 0..24u32 {
        let h1 = hash_u32(i * 227 + 11);
        let h2 = hash_u32(i * 443 + 23);
        let h3 = hash_u32(i * 683 + 37);

        let u = (h1 as f32 / 255.0) * 68.0 - 34.0;
        let side = if (i & 1) == 0 { 1.0 } else { -1.0 };
        let half_w = bridge_half_width(u);
        let edge_frac = 0.80 + (h2 as f32 / 255.0) * 0.17;
        let pos = to_world(u, side * half_w * edge_frac, 0.0);

        let side_t = ((u + 44.0) / 88.0).clamp(0.0, 1.0);
        let rock_base = lerp_color(Color::rgb(112, 110, 102), Color::rgb(78, 72, 70), side_t);
        let jit = 0.85 + (h3 as f32 / 255.0) * 0.25;
        let col_hi = shade_rgb([rock_base.r, rock_base.g, rock_base.b], jit * 1.08);
        let col_lo = shade_rgb([rock_base.r, rock_base.g, rock_base.b], jit * 0.72);

        let rx = 0.09 + (h3 as f32 / 255.0) * 0.10;
        let ry = 0.04 + (hash_u32(i * 911 + 5) as f32 / 255.0) * 0.05;
        let yaw = (h2 as f32 / 255.0) * std::f32::consts::TAU;
        push_micro_pebble(b, pos, rx, ry, yaw, col_hi, col_lo);
    }

    // 2. Sparse little grass tufts sprouting by the parapet joints
    for i in 0..20u32 {
        let h1 = hash_u32(i * 263 + 17);
        let h2 = hash_u32(i * 509 + 29);
        let h3 = hash_u32(i * 751 + 41);

        let u = (h1 as f32 / 255.0) * 66.0 - 33.0;
        let side = if (i & 1) == 0 { 1.0 } else { -1.0 };
        let half_w = bridge_half_width(u);
        let edge_frac = 0.88 + (h2 as f32 / 255.0) * 0.10;
        let pos = to_world(u, side * half_w * edge_frac, 0.0);

        let side_t = ((u + 44.0) / 88.0).clamp(0.0, 1.0);
        let root = lerp_color(Color::rgb(36, 62, 28), Color::rgb(44, 46, 30), side_t);
        let tip = lerp_color(Color::rgb(82, 128, 48), Color::rgb(88, 84, 46), side_t);
        let jit = 0.90 + (h3 as f32 / 255.0) * 0.20;
        let tip = shade_rgb([tip.r, tip.g, tip.b], jit);

        let height = 0.16 + (h3 as f32 / 255.0) * 0.13;
        push_micro_grass_tuft(b, pos, height, 2, i * 31 + 7, root, tip);
    }
}

/// Bakes sparse OSRS-style grass tufts, a handful of wildflowers & small pebbles on the valley hills.
fn populate_valley_micro_details(b: &mut MeshBuilder, diag: Vec2, perp: Vec2, river_y: f32) {
    // 1. Sparse valley grass tufts & occasional OSRS wildflowers
    for i in 0..56u32 {
        let h1 = hash_u32(i * 179 + 3);
        let h2 = hash_u32(i * 331 + 19);
        let h3 = hash_u32(i * 547 + 47);

        let u = (h1 as f32 / 255.0) * 108.0 - 54.0;
        let side = if (i & 1) == 0 { 1.0 } else { -1.0 };
        let v = side * (15.0 + (h2 as f32 / 255.0) * 30.0);
        let wp = diag * u + perp * v;
        let y = sample_hill_y(wp.x, wp.y, diag, perp);
        if y < river_y + 0.70 || y > 3.5 {
            continue;
        }

        let wild_t = ((u + 16.0) / 56.0).clamp(0.0, 1.0);
        let root = lerp_color(Color::rgb(42, 70, 28), Color::rgb(52, 48, 32), wild_t);
        let tip_base = lerp_color(Color::rgb(90, 138, 52), Color::rgb(96, 86, 52), wild_t);
        let jit = 0.88 + (h3 as f32 / 255.0) * 0.22;
        let tip = shade_rgb([tip_base.r, tip_base.g, tip_base.b], jit);

        let height = 0.24 + (h3 as f32 / 255.0) * 0.20;
        push_micro_grass_tuft(b, Vec3::new(wp.x, y - 0.02, wp.y), height, 2, i * 43 + 11, root, tip);

        if wild_t < 0.45 && (i % 4 == 0) {
            let flower_col = match i % 3 {
                0 => Color::rgb(218, 206, 128),
                1 => Color::rgb(220, 222, 212),
                _ => Color::rgb(174, 158, 212),
            };
            push_micro_pebble(
                b,
                Vec3::new(wp.x + 0.08, y + height * 0.72, wp.y - 0.06),
                0.08,
                0.06,
                (h2 as f32 / 255.0) * std::f32::consts::TAU,
                flower_col,
                shade_rgb([flower_col.r, flower_col.g, flower_col.b], 0.76),
            );
        }
    }

    // 2. Sparse valley pebbles & riverbank stones
    for i in 0..34u32 {
        let h1 = hash_u32(i * 211 + 13);
        let h2 = hash_u32(i * 409 + 31);
        let h3 = hash_u32(i * 643 + 53);

        let u = (h1 as f32 / 255.0) * 110.0 - 55.0;
        let side = if (i & 1) == 0 { 1.0 } else { -1.0 };
        let v = side * (14.0 + (h2 as f32 / 255.0) * 32.0);
        let wp = diag * u + perp * v;
        let y = sample_hill_y(wp.x, wp.y, diag, perp);
        if y < river_y + 0.15 {
            continue;
        }

        let wild_t = ((u + 16.0) / 56.0).clamp(0.0, 1.0);
        let rock_base = lerp_color(Color::rgb(108, 108, 102), Color::rgb(78, 74, 72), wild_t);
        let jit = 0.82 + (h3 as f32 / 255.0) * 0.30;
        let col_hi = shade_rgb([rock_base.r, rock_base.g, rock_base.b], jit * 1.08);
        let col_lo = shade_rgb([rock_base.r, rock_base.g, rock_base.b], jit * 0.70);

        let rx = 0.15 + (h3 as f32 / 255.0) * 0.22;
        let ry = 0.07 + (hash_u32(i * 887 + 9) as f32 / 255.0) * 0.12;
        let yaw = (h2 as f32 / 255.0) * std::f32::consts::TAU;
        push_micro_pebble(b, Vec3::new(wp.x, y - 0.03, wp.y), rx, ry, yaw, col_hi, col_lo);
    }
}

/// 4-triangle manifold low-poly pebble (visible from all angles with backface culling enabled).
fn push_micro_pebble(
    b: &mut MeshBuilder,
    base: Vec3,
    radius: f32,
    height: f32,
    yaw: f32,
    col_top: Color,
    col_bot: Color,
) {
    let mut ring = [Vec3::ZERO; 4];
    for k in 0..4 {
        let a = yaw + k as f32 * std::f32::consts::FRAC_PI_2;
        let stretch = if k % 2 == 0 { 1.15 } else { 0.82 };
        ring[k] = Vec3::new(
            base.x + a.cos() * radius * stretch,
            base.y - 0.01,
            base.z + a.sin() * radius * stretch,
        );
    }
    let apex = Vec3::new(
        base.x + yaw.cos() * radius * 0.12,
        base.y + height,
        base.z + yaw.sin() * radius * 0.12,
    );
    for k in 0..4 {
        let p0 = ring[k];
        let p1 = ring[(k + 1) % 4];
        // Outward-facing CCW side triangle
        b.push_tri(p0, apex, p1, col_bot, col_top, col_bot);
    }
}

/// Solid 3-sided miniature grass tuft (3 tris per blade, always visible with backface culling ON).
fn push_micro_grass_tuft(
    b: &mut MeshBuilder,
    base: Vec3,
    height: f32,
    blades: usize,
    seed: u32,
    root_col: Color,
    tip_col: Color,
) {
    for k in 0..blades {
        let s = seed.wrapping_add(k as u32 * 53);
        let ang = (hash_u32(s + 3) as f32 / 255.0) * std::f32::consts::TAU;
        let lean = height * (0.28 + (hash_u32(s + 11) as f32 / 255.0) * 0.34);
        let bh = height * (0.78 + (hash_u32(s + 19) as f32 / 255.0) * 0.38);
        let r = 0.042 + (hash_u32(s + 29) as f32 / 255.0) * 0.022;

        let off_x = (k as f32 - 0.5) * 0.06 * ang.cos();
        let off_z = (k as f32 - 0.5) * 0.06 * ang.sin();
        let cx = base.x + off_x;
        let cz = base.z + off_z;

        let mut ring = [Vec3::ZERO; 3];
        for j in 0..3 {
            let a = ang + j as f32 * (std::f32::consts::TAU / 3.0);
            ring[j] = Vec3::new(cx + a.cos() * r, base.y - 0.01, cz + a.sin() * r);
        }
        let tip = Vec3::new(cx + ang.cos() * lean, base.y + bh, cz + ang.sin() * lean);

        for j in 0..3 {
            let p0 = ring[j];
            let p1 = ring[(j + 1) % 3];
            b.push_tri(p0, tip, p1, root_col, tip_col, root_col);
        }
    }
}

fn sample_hill_y(x: f32, z: f32, diag: Vec2, perp: Vec2) -> f32 {
    let p = Vec2::new(x, z);
    let u = p.dot(diag);
    let v = p.dot(perp);
    let river_center_u = (v * 0.06).sin() * 9.0;
    let dist_river = (u - river_center_u).abs();
    let river_half_w = 18.0 + (v * 0.09).cos() * 3.5;

    let n1 = ((x * 0.075).sin() * (z * 0.085).cos()) * 2.6;
    let n2 = ((x * 0.17 + z * 0.14).sin()) * 0.9;
    let valley_wall = ((v.abs() - 18.0).max(0.0) * 0.22).min(9.5);
    let base_slope = ((u.abs() - 32.0).max(0.0) * 0.14).min(4.0);

    let mut y = -2.2 + valley_wall + base_slope + n1 + n2;
    let river_t = ((river_half_w - dist_river) / 10.0).clamp(0.0, 1.0);
    let river_smooth = river_t * river_t * (3.0 - 2.0 * river_t);
    y = lerp(y, -5.8 + n2 * 0.35, river_smooth);
    y
}

#[inline]
fn hash_u32(mut x: u32) -> u8 {
    x = x.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277_803_737);
    ((x ^ (x >> 22)) & 0xFF) as u8
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
