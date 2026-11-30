use crate::ffi::{Color, MemAlloc, Mesh, UploadMesh};
use glam::{Mat4, Vec2, Vec3};
use std::collections::HashMap;
use std::ptr;

/// Constructive low-poly mesh builder tailored for authentic Old School RuneScape geometry:
/// - Solid per-face colors (no muddy RGB bleeding between clothing/armor bands)
/// - Automatic OSRS Gouraud vertex-normal welding with crease-angle preservation
/// - Lofted anatomical cross-sections, smooth terrain heightfields & beveled plates
pub struct MeshBuilder {
    positions: Vec<f32>,
    normals: Vec<f32>,
    colors: Vec<u8>,
    texcoords: Vec<f32>,
}

/// Cross-section ring for lofted shapes (limbs, torsos, robes, helms, trunks, towers).
#[derive(Clone, Copy)]
pub struct LoftRing {
    pub center: Vec3,
    pub rx: f32,
    pub rz: f32,
    pub color: Color,
}

impl MeshBuilder {
    pub fn with_capacity(tris: usize) -> Self {
        let verts = tris * 3;
        Self {
            positions: Vec::with_capacity(verts * 3),
            normals: Vec::with_capacity(verts * 3),
            colors: Vec::with_capacity(verts * 4),
            texcoords: Vec::new(),
        }
    }

    /// Merges a sculpted sub-part into a unified Matrix-Palette VAO, tagging every vertex's
    /// `texcoord.x` with `bone_id` so the GPU transforms all 7 hero parts in 1 single draw call!
    pub fn append_with_bone(&mut self, part: MeshBuilder, bone_id: u8) {
        let vcount = part.positions.len() / 3;
        self.positions.extend_from_slice(&part.positions);
        self.normals.extend_from_slice(&part.normals);
        self.colors.extend_from_slice(&part.colors);
        self.texcoords.reserve(vcount * 2);
        let b = bone_id as f32;
        for _ in 0..vcount {
            self.texcoords.push(b);
            self.texcoords.push(0.0);
        }
    }

    pub fn triangle_count(&self) -> usize {
        self.positions.len() / 9
    }

    /// Pushes a CCW triangle with explicit per-vertex colors and automatic flat face normal.
    pub fn push_tri(&mut self, a: Vec3, b: Vec3, c: Vec3, ca: Color, cb: Color, cc: Color) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        self.push_tri_normals(a, b, c, n, n, n, ca, cb, cc);
    }

    /// Pushes a CCW triangle with explicit per-vertex normals and colors.
    #[allow(clippy::too_many_arguments)]
    pub fn push_tri_normals(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        na: Vec3,
        nb: Vec3,
        nc: Vec3,
        ca: Color,
        cb: Color,
        cc: Color,
    ) {
        for (p, n, col) in [(a, na, ca), (b, nb, cb), (c, nc, cc)] {
            self.positions.extend_from_slice(&[p.x, p.y, p.z]);
            self.normals.extend_from_slice(&[n.x, n.y, n.z]);
            self.colors.extend_from_slice(&[col.r, col.g, col.b, col.a]);
        }
    }

    pub fn push_tri_flat(&mut self, a: Vec3, b: Vec3, c: Vec3, col: Color) {
        self.push_tri(a, b, c, col, col, col);
    }

    pub fn push_quad(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        d: Vec3,
        ca: Color,
        cb: Color,
        cc: Color,
        cd: Color,
    ) {
        self.push_tri(a, b, c, ca, cb, cc);
        self.push_tri(a, c, d, ca, cc, cd);
    }

    pub fn push_quad_flat(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: Color) {
        self.push_quad(a, b, c, d, col, col, col, col);
    }

    /// Computes authentic OSRS Gouraud vertex normals by welding coincident vertices
    /// whose face normals differ by less than `crease_angle_deg`.
    /// This makes low-poly armor, limbs, helms & robes shade with smooth velvety OSRS gradients
    /// while preserving crisp hard creases on blades, shield rims and square edges!
    pub fn compute_osrs_normals(&mut self, crease_angle_deg: f32) {
        let tri_count = self.positions.len() / 9;
        if tri_count == 0 {
            return;
        }
        let cos_thresh = crease_angle_deg.to_radians().cos();

        // Compute per-face geometric normals
        let mut face_normals = Vec::with_capacity(tri_count);
        let mut buckets: HashMap<(i32, i32, i32), Vec<(usize, Vec3)>> =
            HashMap::with_capacity(tri_count * 2);

        let quant = |p: Vec3| -> (i32, i32, i32) {
            (
                (p.x * 1000.0).round() as i32,
                (p.y * 1000.0).round() as i32,
                (p.z * 1000.0).round() as i32,
            )
        };

        for t in 0..tri_count {
            let b = t * 9;
            let p0 = Vec3::new(self.positions[b], self.positions[b + 1], self.positions[b + 2]);
            let p1 = Vec3::new(self.positions[b + 3], self.positions[b + 4], self.positions[b + 5]);
            let p2 = Vec3::new(self.positions[b + 6], self.positions[b + 7], self.positions[b + 8]);
            let area_n = (p1 - p0).cross(p2 - p0);
            let unit_n = area_n.normalize_or_zero();
            face_normals.push(unit_n);

            for (v_local, p) in [(0usize, p0), (1, p1), (2, p2)] {
                let v_idx = t * 3 + v_local;
                buckets.entry(quant(p)).or_default().push((v_idx, area_n));
            }
        }

        for t in 0..tri_count {
            let fn_t = face_normals[t];
            for v_local in 0..3 {
                let b = (t * 3 + v_local) * 3;
                let p = Vec3::new(self.positions[b], self.positions[b + 1], self.positions[b + 2]);
                let mut accum = Vec3::ZERO;
                if let Some(list) = buckets.get(&quant(p)) {
                    for &(_, other_area_n) in list {
                        let other_u = other_area_n.normalize_or_zero();
                        if fn_t.dot(other_u) >= cos_thresh {
                            accum += other_area_n;
                        }
                    }
                }
                let final_n = if accum.length_squared() > 1e-10 {
                    accum.normalize()
                } else {
                    fn_t
                };
                self.normals[b] = final_n.x;
                self.normals[b + 1] = final_n.y;
                self.normals[b + 2] = final_n.z;
            }
        }
    }

    /// Stitches rings where each ring's color is interpolated smoothly (used for terrain/flames/trees).
    pub fn push_loft(
        &mut self,
        rings: &[LoftRing],
        sides: usize,
        angle_offset: f32,
        cap_bottom: bool,
        cap_top: bool,
        smooth: bool,
    ) {
        self.push_loft_internal(rings, sides, angle_offset, cap_bottom, cap_top, smooth, false);
    }

    /// Stitches rings with **SOLID per-band face colors** (authentic OSRS character modeling:
    /// each band between `ring[i]` and `ring[i+1]` uses `ring[i].color` with ZERO color bleeding
    /// across clothing/armor seams!).
    pub fn push_loft_solid(
        &mut self,
        rings: &[LoftRing],
        sides: usize,
        angle_offset: f32,
        cap_bottom: bool,
        cap_top: bool,
    ) {
        self.push_loft_internal(rings, sides, angle_offset, cap_bottom, cap_top, false, true);
    }

    /// Stitches rings along an arbitrary 3D transform (useful for bent limbs, shoulder domes, horns).
    pub fn push_loft_solid_transformed(
        &mut self,
        mat: Mat4,
        rings: &[LoftRing],
        sides: usize,
        angle_offset: f32,
        cap_bottom: bool,
        cap_top: bool,
    ) {
        if rings.len() < 2 || sides < 3 {
            return;
        }
        let step = std::f32::consts::TAU / sides as f32;
        let pt = |r: &LoftRing, i: usize| -> Vec3 {
            let a = angle_offset + (i % sides) as f32 * step;
            let local = r.center + Vec3::new(a.cos() * r.rx, 0.0, a.sin() * r.rz);
            mat.transform_point3(local)
        };

        for w in rings.windows(2) {
            let r0 = &w[0];
            let r1 = &w[1];
            let band_col = r0.color;
            for i in 0..sides {
                let b0 = pt(r0, i);
                let b1 = pt(r0, i + 1);
                let t0 = pt(r1, i);
                let t1 = pt(r1, i + 1);
                self.push_tri_flat(b0, t0, t1, band_col);
                self.push_tri_flat(b0, t1, b1, band_col);
            }
        }
        if cap_top {
            let top = rings.last().unwrap();
            if top.rx > 1e-4 && top.rz > 1e-4 {
                let tc = mat.transform_point3(top.center);
                for i in 0..sides {
                    self.push_tri_flat(tc, pt(top, i + 1), pt(top, i), top.color);
                }
            }
        }
        if cap_bottom {
            let bot = rings.first().unwrap();
            if bot.rx > 1e-4 && bot.rz > 1e-4 {
                let bc = mat.transform_point3(bot.center);
                for i in 0..sides {
                    self.push_tri_flat(bc, pt(bot, i), pt(bot, i + 1), bot.color);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_loft_internal(
        &mut self,
        rings: &[LoftRing],
        sides: usize,
        angle_offset: f32,
        cap_bottom: bool,
        cap_top: bool,
        smooth: bool,
        solid_bands: bool,
    ) {
        if rings.len() < 2 || sides < 3 {
            return;
        }
        let step = std::f32::consts::TAU / sides as f32;

        let ring_pt = |r: &LoftRing, i: usize| -> Vec3 {
            let a = angle_offset + (i % sides) as f32 * step;
            r.center + Vec3::new(a.cos() * r.rx, 0.0, a.sin() * r.rz)
        };
        let ring_norm = |r: &LoftRing, i: usize| -> Vec3 {
            let a = angle_offset + (i % sides) as f32 * step;
            Vec3::new(a.cos() / r.rx.max(0.01), 0.0, a.sin() / r.rz.max(0.01)).normalize_or_zero()
        };

        for w in rings.windows(2) {
            let r0 = &w[0];
            let r1 = &w[1];
            let c0 = r0.color;
            let c1 = if solid_bands { r0.color } else { r1.color };
            for i in 0..sides {
                let b0 = ring_pt(r0, i);
                let b1 = ring_pt(r0, i + 1);
                let t0 = ring_pt(r1, i);
                let t1 = ring_pt(r1, i + 1);

                if smooth {
                    let nb0 = ring_norm(r0, i);
                    let nb1 = ring_norm(r0, i + 1);
                    let nt0 = ring_norm(r1, i);
                    let nt1 = ring_norm(r1, i + 1);
                    self.push_tri_normals(b0, t0, t1, nb0, nt0, nt1, c0, c1, c1);
                    self.push_tri_normals(b0, t1, b1, nb0, nt1, nb1, c0, c1, c0);
                } else {
                    self.push_tri(b0, t0, t1, c0, c1, c1);
                    self.push_tri(b0, t1, b1, c0, c1, c0);
                }
            }
        }

        if cap_top {
            let top = rings.last().unwrap();
            if top.rx > 1e-4 && top.rz > 1e-4 {
                for i in 0..sides {
                    let p0 = ring_pt(top, i);
                    let p1 = ring_pt(top, i + 1);
                    self.push_tri_flat(top.center, p1, p0, top.color);
                }
            }
        }

        if cap_bottom {
            let bot = rings.first().unwrap();
            if bot.rx > 1e-4 && bot.rz > 1e-4 {
                for i in 0..sides {
                    let p0 = ring_pt(bot, i);
                    let p1 = ring_pt(bot, i + 1);
                    self.push_tri_flat(bot.center, p0, p1, bot.color);
                }
            }
        }
    }

    /// Oriented tapered box positioned and rotated by a 3D frame.
    #[allow(clippy::too_many_arguments)]
    pub fn push_oriented_box(
        &mut self,
        transform: Mat4,
        half_extents_bot: Vec3,
        half_extents_top: Vec3,
        col_top: Color,
        col_side_top: Color,
        col_side_bot: Color,
    ) {
        let hb = half_extents_bot;
        let ht = half_extents_top;
        let p = |x: f32, y: f32, z: f32| transform.transform_point3(Vec3::new(x, y, z));

        let b0 = p(-hb.x, -hb.y, -hb.z);
        let b1 = p(hb.x, -hb.y, -hb.z);
        let b2 = p(hb.x, -hb.y, hb.z);
        let b3 = p(-hb.x, -hb.y, hb.z);

        let t0 = p(-ht.x, ht.y, -ht.z);
        let t1 = p(ht.x, ht.y, -ht.z);
        let t2 = p(ht.x, ht.y, ht.z);
        let t3 = p(-ht.x, ht.y, ht.z);

        self.push_quad_flat(t0, t3, t2, t1, col_top);
        self.push_quad_flat(b0, b1, b2, b3, col_side_bot);
        self.push_quad(b3, b2, t2, t3, col_side_bot, col_side_bot, col_side_top, col_side_top);
        self.push_quad(b1, b0, t0, t1, col_side_bot, col_side_bot, col_side_top, col_side_top);
        self.push_quad(b2, b1, t1, t2, col_side_bot, col_side_bot, col_side_top, col_side_top);
        self.push_quad(b0, b3, t3, t0, col_side_bot, col_side_bot, col_side_top, col_side_top);
    }

    pub fn push_oriented_box_solid(
        &mut self,
        transform: Mat4,
        half_extents_bot: Vec3,
        half_extents_top: Vec3,
        col: Color,
    ) {
        self.push_oriented_box(transform, half_extents_bot, half_extents_top, col, col, col);
    }

    /// Faceted OSRS rock / foliage cluster.
    pub fn push_faceted_cluster(
        &mut self,
        center: Vec3,
        radius_xz: f32,
        radius_y: f32,
        seed: u32,
        col_top: Color,
        col_mid: Color,
        col_bot: Color,
    ) {
        let sides = 7;
        let step = std::f32::consts::TAU / sides as f32;
        let j = |k: u32| -> f32 {
            let n = seed
                .wrapping_mul(747_796_405)
                .wrapping_add(k.wrapping_mul(2_891_336_453));
            let n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
            0.84 + ((n & 0xFF) as f32 / 255.0) * 0.30
        };

        let top = center + Vec3::new(0.0, radius_y * j(99), 0.0);
        let bot = center + Vec3::new(0.0, -radius_y * 0.45, 0.0);

        let mut upper = [Vec3::ZERO; 7];
        let mut lower = [Vec3::ZERO; 7];
        for i in 0..sides {
            let a0 = i as f32 * step;
            let a1 = a0 + step * 0.45;
            let ru = radius_xz * 0.72 * j(i as u32);
            let rl = radius_xz * 1.02 * j(i as u32 + 20);
            upper[i] = center
                + Vec3::new(
                    a0.cos() * ru,
                    radius_y * 0.42 * j(i as u32 + 40),
                    a0.sin() * ru,
                );
            lower[i] = center + Vec3::new(a1.cos() * rl, -radius_y * 0.08, a1.sin() * rl);
        }

        for i in 0..sides {
            let ni = (i + 1) % sides;
            self.push_tri(upper[i], top, upper[ni], col_mid, col_top, col_mid);
            self.push_tri(lower[i], upper[i], upper[ni], col_bot, col_mid, col_mid);
            self.push_tri(lower[i], upper[ni], lower[ni], col_bot, col_mid, col_bot);
            self.push_tri(lower[ni], bot, lower[i], col_bot, col_bot, col_bot);
        }
    }

    /// Extrudes a 2D polygon in XY plane with solid face color (ideal for blades, banners, emblems).
    pub fn push_beveled_plate(
        &mut self,
        mat: Mat4,
        outline_xy: &[Vec2],
        center_xy: Vec2,
        half_thick_center: f32,
        half_thick_edge: f32,
        col_face: Color,
        col_rim: Color,
    ) {
        let n = outline_xy.len();
        if n < 3 {
            return;
        }
        let fc = mat.transform_point3(Vec3::new(center_xy.x, center_xy.y, half_thick_center));
        let bc = mat.transform_point3(Vec3::new(center_xy.x, center_xy.y, -half_thick_center));

        for i in 0..n {
            let p0 = outline_xy[i];
            let p1 = outline_xy[(i + 1) % n];

            let f0 = mat.transform_point3(Vec3::new(p0.x, p0.y, half_thick_edge));
            let f1 = mat.transform_point3(Vec3::new(p1.x, p1.y, half_thick_edge));
            let b0 = mat.transform_point3(Vec3::new(p0.x, p0.y, -half_thick_edge));
            let b1 = mat.transform_point3(Vec3::new(p1.x, p1.y, -half_thick_edge));

            self.push_tri_flat(fc, f0, f1, col_face);
            self.push_tri_flat(bc, b1, b0, col_face);
            if half_thick_edge > 1e-4 {
                self.push_quad_flat(b0, b1, f1, f0, col_rim);
            }
        }
    }

    /// Builds a continuous smooth-Gouraud triangulated heightfield grid (authentic OSRS landscape).
    pub fn push_heightfield<F>(
        &mut self,
        min_x: f32,
        min_z: f32,
        cols: usize,
        rows: usize,
        step: f32,
        sample: F,
    ) where
        F: Fn(f32, f32) -> (f32, Color),
    {
        let vw = cols + 1;
        let vh = rows + 1;
        let mut pts = vec![Vec3::ZERO; vw * vh];
        let mut cols_arr = vec![Color::WHITE; vw * vh];
        let mut norms = vec![Vec3::ZERO; vw * vh];

        for r in 0..vh {
            for c in 0..vw {
                let x = min_x + c as f32 * step;
                let z = min_z + r as f32 * step;
                let (y, col) = sample(x, z);
                let idx = r * vw + c;
                pts[idx] = Vec3::new(x, y, z);
                cols_arr[idx] = col;
            }
        }

        for r in 0..rows {
            for c in 0..cols {
                let i00 = r * vw + c;
                let i10 = r * vw + c + 1;
                let i01 = (r + 1) * vw + c;
                let i11 = (r + 1) * vw + c + 1;

                if (r + c) % 2 == 0 {
                    let n1 = (pts[i01] - pts[i00]).cross(pts[i11] - pts[i00]);
                    let n2 = (pts[i11] - pts[i00]).cross(pts[i10] - pts[i00]);
                    norms[i00] += n1 + n2;
                    norms[i01] += n1;
                    norms[i11] += n1 + n2;
                    norms[i10] += n2;
                } else {
                    let n1 = (pts[i01] - pts[i00]).cross(pts[i10] - pts[i00]);
                    let n2 = (pts[i11] - pts[i01]).cross(pts[i10] - pts[i01]);
                    norms[i00] += n1;
                    norms[i01] += n1 + n2;
                    norms[i10] += n1 + n2;
                    norms[i11] += n2;
                }
            }
        }
        for n in &mut norms {
            *n = n.normalize_or_zero();
        }

        for r in 0..rows {
            for c in 0..cols {
                let i00 = r * vw + c;
                let i10 = r * vw + c + 1;
                let i01 = (r + 1) * vw + c;
                let i11 = (r + 1) * vw + c + 1;

                if (r + c) % 2 == 0 {
                    self.push_tri_normals(
                        pts[i00], pts[i01], pts[i11],
                        norms[i00], norms[i01], norms[i11],
                        cols_arr[i00], cols_arr[i01], cols_arr[i11],
                    );
                    self.push_tri_normals(
                        pts[i00], pts[i11], pts[i10],
                        norms[i00], norms[i11], norms[i10],
                        cols_arr[i00], cols_arr[i11], cols_arr[i10],
                    );
                } else {
                    self.push_tri_normals(
                        pts[i00], pts[i01], pts[i10],
                        norms[i00], norms[i01], norms[i10],
                        cols_arr[i00], cols_arr[i01], cols_arr[i10],
                    );
                    self.push_tri_normals(
                        pts[i01], pts[i11], pts[i10],
                        norms[i01], norms[i11], norms[i10],
                        cols_arr[i01], cols_arr[i11], cols_arr[i10],
                    );
                }
            }
        }
    }

    pub fn upload(self) -> Mesh {
        let vertex_count = self.positions.len() / 3;
        let triangle_count = vertex_count / 3;
        let mut mesh = Mesh::default();
        if vertex_count == 0 {
            return mesh;
        }

        mesh.vertex_count = vertex_count as i32;
        mesh.triangle_count = triangle_count as i32;

        unsafe {
            let v_bytes = self.positions.len() * std::mem::size_of::<f32>();
            let n_bytes = self.normals.len() * std::mem::size_of::<f32>();
            let c_bytes = self.colors.len() * std::mem::size_of::<u8>();

            let v_ptr = MemAlloc(v_bytes as u32) as *mut f32;
            let n_ptr = MemAlloc(n_bytes as u32) as *mut f32;
            let c_ptr = MemAlloc(c_bytes as u32) as *mut u8;

            ptr::copy_nonoverlapping(self.positions.as_ptr(), v_ptr, self.positions.len());
            ptr::copy_nonoverlapping(self.normals.as_ptr(), n_ptr, self.normals.len());
            ptr::copy_nonoverlapping(self.colors.as_ptr(), c_ptr, self.colors.len());

            mesh.vertices = v_ptr;
            mesh.normals = n_ptr;
            mesh.colors = c_ptr;

            if !self.texcoords.is_empty() {
                let t_bytes = self.texcoords.len() * std::mem::size_of::<f32>();
                let t_ptr = MemAlloc(t_bytes as u32) as *mut f32;
                ptr::copy_nonoverlapping(self.texcoords.as_ptr(), t_ptr, self.texcoords.len());
                mesh.texcoords = t_ptr;
            }

            UploadMesh(&mut mesh, false);
        }

        mesh
    }
}

#[inline]
pub fn shade_rgb(rgb: [u8; 3], factor: f32) -> Color {
    Color::rgb(
        (rgb[0] as f32 * factor).clamp(0.0, 255.0) as u8,
        (rgb[1] as f32 * factor).clamp(0.0, 255.0) as u8,
        (rgb[2] as f32 * factor).clamp(0.0, 255.0) as u8,
    )
}

#[inline]
pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::rgba(
        (a.r as f32 + (b.r as f32 - a.r as f32) * t) as u8,
        (a.g as f32 + (b.g as f32 - a.g as f32) * t) as u8,
        (a.b as f32 + (b.b as f32 - a.b as f32) * t) as u8,
        (a.a as f32 + (b.a as f32 - a.a as f32) * t) as u8,
    )
}
