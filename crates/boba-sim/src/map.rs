use crate::world::Team;
use glam::Vec2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TileKind {
    Void = 0,
    Floor = 1,
    LowWall = 2,
    HighWall = 3,
    Bush = 4,
    FountainBlue = 5,
    FountainRed = 6,
}

impl TileKind {
    #[inline]
    pub fn is_walkable(self) -> bool {
        matches!(
            self,
            TileKind::Floor | TileKind::Bush | TileKind::FountainBlue | TileKind::FountainRed
        )
    }

    #[inline]
    pub fn blocks_vision(self) -> bool {
        matches!(self, TileKind::HighWall)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureType {
    OuterTurret,
    Inhibitor,
    NexusTurret,
    Nexus,
    HealthRelic,
}

#[derive(Debug, Clone, Copy)]
pub struct StructurePoint {
    pub kind: StructureType,
    pub team: Team,
    pub pos: Vec2,
    pub radius: f32,
}

#[derive(Debug, Clone)]
pub struct Lane {
    pub name: &'static str,
    pub waypoints: Vec<Vec2>,
}

#[derive(Debug, Clone, Copy)]
pub struct BushZone {
    pub bu: f32,
    pub bv: f32,
    pub half_u: f32,
    pub half_v: f32,
    pub id: u8,
}

#[derive(Debug, Clone)]
pub struct GameMap {
    pub width: usize,
    pub height: usize,
    pub cell_size: f32,
    pub origin: Vec2,
    pub tiles: Vec<TileKind>,
    pub bush_ids: Vec<u8>,
    pub bush_zones: Vec<BushZone>,
    pub heights: Vec<f32>,
    pub clearance: Vec<u8>,
    pub blue_spawns: [Vec2; 5],
    pub red_spawns: [Vec2; 5],
    pub structures: Vec<StructurePoint>,
    pub lanes: Vec<Lane>,
}

impl GameMap {
    /// Generates "El Puente Arcano", a diagonal SW -> NE 3v3 ARAM bridge
    /// designed with Warcraft 3 / Howling Abyss silhouettes and multi-lane support.
    pub fn aram_bridge() -> Self {
        let width: usize = 128;
        let height: usize = 128;
        let cell_size: f32 = 1.0;
        let origin = Vec2::new(-(width as f32) * 0.5, -(height as f32) * 0.5);

        let total = width * height;
        let mut tiles = vec![TileKind::Void; total];
        let mut bush_ids = vec![0u8; total];
        let mut heights = vec![-6.0f32; total];

        // Diagonal axis u (along bridge from Blue SW to Red NE) and v (perpendicular width).
        let diag = Vec2::new(1.0, 1.0).normalize();
        let perp = Vec2::new(-1.0, 1.0).normalize();

        let blue_base = diag * -46.0;
        let red_base = diag * 46.0;
        let blue_fountain = diag * -53.5;
        let red_fountain = diag * 53.5;

        for gy in 0..height {
            for gx in 0..width {
                let wx = origin.x + (gx as f32 + 0.5) * cell_size;
                let wz = origin.y + (gy as f32 + 0.5) * cell_size;
                let p = Vec2::new(wx, wz);

                let u = p.dot(diag);
                let v = p.dot(perp);
                let abs_u = u.abs();
                let abs_v = v.abs();

                let idx = gy * width + gx;

                // Main bridge corridor width profile:
                // - Wider plaza at center (u in [-11, 11])
                // - Main bridge corridor (u in [-38, 38])
                // - Octagonal bases around +/-46
                let center_bulge = (1.0 - (abs_u / 13.0).min(1.0)).powi(2) * 3.2;
                let relic_alcove =
                    if (abs_u - 16.5).abs() < 3.6 && abs_v < 11.2 && v > 0.0 {
                        2.5
                    } else if (abs_u - 16.5).abs() < 3.6 && abs_v < 11.2 && v < 0.0 {
                        2.5
                    } else {
                        0.0
                    };
                let bridge_half_w = 8.4 + center_bulge + relic_alcove;

                let in_bridge = abs_u <= 44.0 && abs_v <= bridge_half_w;

                // Octagonal base plazas at Blue (-46) and Red (+46)
                let db = p - blue_base;
                let dr = p - red_base;
                let in_blue_base = oct_dist(db) <= 13.5;
                let in_red_base = oct_dist(dr) <= 13.5;

                // Elevated fountains behind each nexus
                let in_blue_fountain = (p - blue_fountain).length() <= 5.2;
                let in_red_fountain = (p - red_fountain).length() <= 5.2;

                if in_blue_fountain {
                    tiles[idx] = TileKind::FountainBlue;
                    heights[idx] = 0.55;
                } else if in_red_fountain {
                    tiles[idx] = TileKind::FountainRed;
                    heights[idx] = 0.55;
                } else if in_bridge || in_blue_base || in_red_base {
                    tiles[idx] = TileKind::Floor;
                    // Subtle crown height in the middle of the bridge
                    heights[idx] = if in_blue_base || in_red_base { 0.15 } else { 0.0 };
                }
            }
        }

        // Add parapet low walls along the outer rim of the bridge and gothic corner pillars
        let snapshot = tiles.clone();
        for gy in 1..(height - 1) {
            for gx in 1..(width - 1) {
                let idx = gy * width + gx;
                if snapshot[idx] != TileKind::Void {
                    continue;
                }
                let mut adj_floor = false;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nidx = ((gy as i32 + dy) as usize) * width + ((gx as i32 + dx) as usize);
                        if snapshot[nidx].is_walkable() {
                            adj_floor = true;
                        }
                    }
                }
                if adj_floor {
                    let wx = origin.x + (gx as f32 + 0.5) * cell_size;
                    let wz = origin.y + (gy as f32 + 0.5) * cell_size;
                    let p = Vec2::new(wx, wz);
                    let u = p.dot(diag);
                    // Periodic tall bastion pillars along the bridge parapet
                    let pillar_phase = ((u + 60.0) % 12.0).abs();
                    if pillar_phase < 1.35 || pillar_phase > 10.65 {
                        tiles[idx] = TileKind::HighWall;
                        heights[idx] = 2.6;
                    } else {
                        tiles[idx] = TileKind::LowWall;
                        heights[idx] = 1.15;
                    }
                }
            }
        }

        // Single source of truth for playable flank bushes (3 along upper NW edge incl. center mid bush,
        // 2 along lower SE edge; both vision tiles and 3D grass meshes read directly from `bush_zones`!)
        let bush_zones = vec![
            BushZone { bu: -7.0, bv: 6.6, half_u: 4.8, half_v: 1.85, id: 1 },  // Lower-left (Blue)
            BushZone { bu: 7.0, bv: 6.6, half_u: 4.8, half_v: 1.85, id: 2 },   // Lower-right (Red)
            BushZone { bu: -13.5, bv: -6.8, half_u: 3.6, half_v: 1.65, id: 3 }, // Upper-left (Blue)
            BushZone { bu: 13.5, bv: -6.8, half_u: 3.6, half_v: 1.65, id: 4 },  // Upper-right (Red)
            BushZone { bu: 0.0, bv: -7.6, half_u: 4.0, half_v: 1.75, id: 5 },   // Upper-center mid skirmish bush!
        ];

        for gy in 0..height {
            for gx in 0..width {
                let idx = gy * width + gx;
                if tiles[idx] != TileKind::Floor {
                    continue;
                }
                let p = Vec2::new(
                    origin.x + (gx as f32 + 0.5) * cell_size,
                    origin.y + (gy as f32 + 0.5) * cell_size,
                );
                let u = p.dot(diag);
                let v = p.dot(perp);
                for bz in &bush_zones {
                    if (u - bz.bu).abs() <= bz.half_u && (v - bz.bv).abs() <= bz.half_v {
                        tiles[idx] = TileKind::Bush;
                        bush_ids[idx] = bz.id;
                    }
                }
            }
        }

        // Spawn formations around Blue & Red fountains (supports up to 5v5)
        let blue_spawns = [
            blue_fountain + diag * 3.0,
            blue_fountain + diag * 2.2 + perp * 2.2,
            blue_fountain + diag * 2.2 - perp * 2.2,
            blue_fountain + diag * 0.5 + perp * 3.0,
            blue_fountain + diag * 0.5 - perp * 3.0,
        ];
        let red_spawns = [
            red_fountain - diag * 3.0,
            red_fountain - diag * 2.2 + perp * 2.2,
            red_fountain - diag * 2.2 - perp * 2.2,
            red_fountain - diag * 0.5 + perp * 3.0,
            red_fountain - diag * 0.5 - perp * 3.0,
        ];

        // Structures along the bridge (visualized in Stage 1, interactive in Stage 4)
        let structures = vec![
            // Blue side
            StructurePoint {
                kind: StructureType::Nexus,
                team: Team::Blue,
                pos: diag * -45.5,
                radius: 2.3,
            },
            StructurePoint {
                kind: StructureType::NexusTurret,
                team: Team::Blue,
                pos: diag * -39.5 + perp * 3.4,
                radius: 1.4,
            },
            StructurePoint {
                kind: StructureType::NexusTurret,
                team: Team::Blue,
                pos: diag * -39.5 - perp * 3.4,
                radius: 1.4,
            },
            StructurePoint {
                kind: StructureType::Inhibitor,
                team: Team::Blue,
                pos: diag * -33.5,
                radius: 1.6,
            },
            StructurePoint {
                kind: StructureType::OuterTurret,
                team: Team::Blue,
                pos: diag * -21.5,
                radius: 1.5,
            },
            // Red side
            StructurePoint {
                kind: StructureType::Nexus,
                team: Team::Red,
                pos: diag * 45.5,
                radius: 2.3,
            },
            StructurePoint {
                kind: StructureType::NexusTurret,
                team: Team::Red,
                pos: diag * 39.5 + perp * 3.4,
                radius: 1.4,
            },
            StructurePoint {
                kind: StructureType::NexusTurret,
                team: Team::Red,
                pos: diag * 39.5 - perp * 3.4,
                radius: 1.4,
            },
            StructurePoint {
                kind: StructureType::Inhibitor,
                team: Team::Red,
                pos: diag * 33.5,
                radius: 1.6,
            },
            StructurePoint {
                kind: StructureType::OuterTurret,
                team: Team::Red,
                pos: diag * 21.5,
                radius: 1.5,
            },
            // Center & mid health relic shrines
            StructurePoint {
                kind: StructureType::HealthRelic,
                team: Team::Neutral,
                pos: diag * -16.5 + perp * 8.2,
                radius: 0.9,
            },
            StructurePoint {
                kind: StructureType::HealthRelic,
                team: Team::Neutral,
                pos: diag * 16.5 - perp * 8.2,
                radius: 0.9,
            },
        ];

        // Stamp structure footprints into walkability for turrets/nexus (small inner core)
        for st in &structures {
            if matches!(st.kind, StructureType::HealthRelic) {
                continue;
            }
            let block_r = st.radius * 0.72;
            let min_gx = ((st.pos.x - block_r - origin.x) / cell_size).floor().max(0.0) as usize;
            let max_gx = ((st.pos.x + block_r - origin.x) / cell_size)
                .ceil()
                .min((width - 1) as f32) as usize;
            let min_gy = ((st.pos.y - block_r - origin.y) / cell_size).floor().max(0.0) as usize;
            let max_gy = ((st.pos.y + block_r - origin.y) / cell_size)
                .ceil()
                .min((height - 1) as f32) as usize;

            for gy in min_gy..=max_gy {
                for gx in min_gx..=max_gx {
                    let wp = Vec2::new(
                        origin.x + (gx as f32 + 0.5) * cell_size,
                        origin.y + (gy as f32 + 0.5) * cell_size,
                    );
                    if wp.distance(st.pos) <= block_r {
                        let idx = gy * width + gx;
                        tiles[idx] = TileKind::HighWall;
                    }
                }
            }
        }

        // Single Mid lane for ARAM (the same Lane Vec scales cleanly to 3 lanes in 5v5)
        let lanes = vec![Lane {
            name: "Mid",
            waypoints: vec![
                diag * -42.0,
                diag * -28.0,
                diag * -14.0,
                Vec2::ZERO,
                diag * 14.0,
                diag * 28.0,
                diag * 42.0,
            ],
        }];

        let clearance = compute_clearance(width, height, &tiles);

        Self {
            width,
            height,
            cell_size,
            origin,
            tiles,
            bush_ids,
            bush_zones,
            heights,
            clearance,
            blue_spawns,
            red_spawns,
            structures,
            lanes,
        }
    }

    #[inline]
    pub fn in_bounds(&self, gx: i32, gy: i32) -> bool {
        gx >= 0 && gy >= 0 && (gx as usize) < self.width && (gy as usize) < self.height
    }

    #[inline]
    pub fn idx(&self, gx: usize, gy: usize) -> usize {
        gy * self.width + gx
    }

    /// Whether `pos` is on `team`'s own fountain (spawn area with fast healing).
    /// Also the only place a living champion may swap champion mid-match.
    #[inline]
    pub fn on_own_fountain(&self, team: Team, pos: Vec2) -> bool {
        let (gx, gy) = self.world_to_grid(pos);
        matches!(
            (team, self.tile_at(gx, gy)),
            (Team::Blue, TileKind::FountainBlue) | (Team::Red, TileKind::FountainRed)
        )
    }

    #[inline]
    pub fn tile_at(&self, gx: i32, gy: i32) -> TileKind {
        if !self.in_bounds(gx, gy) {
            return TileKind::Void;
        }
        self.tiles[self.idx(gx as usize, gy as usize)]
    }

    #[inline]
    pub fn is_grid_walkable(&self, gx: i32, gy: i32) -> bool {
        self.tile_at(gx, gy).is_walkable()
    }

    #[inline]
    pub fn world_to_grid(&self, pos: Vec2) -> (i32, i32) {
        let gx = ((pos.x - self.origin.x) / self.cell_size).floor() as i32;
        let gy = ((pos.y - self.origin.y) / self.cell_size).floor() as i32;
        (gx, gy)
    }

    #[inline]
    pub fn grid_to_world(&self, gx: i32, gy: i32) -> Vec2 {
        Vec2::new(
            self.origin.x + (gx as f32 + 0.5) * self.cell_size,
            self.origin.y + (gy as f32 + 0.5) * self.cell_size,
        )
    }

    #[inline]
    pub fn is_world_walkable(&self, pos: Vec2) -> bool {
        let (gx, gy) = self.world_to_grid(pos);
        self.is_grid_walkable(gx, gy)
    }

    #[inline]
    pub fn bush_at_world(&self, pos: Vec2) -> u8 {
        let (gx, gy) = self.world_to_grid(pos);
        if !self.in_bounds(gx, gy) {
            return 0;
        }
        self.bush_ids[self.idx(gx as usize, gy as usize)]
    }

    #[inline]
    pub fn height_at_world(&self, pos: Vec2) -> f32 {
        let (gx, gy) = self.world_to_grid(pos);
        if !self.in_bounds(gx, gy) {
            return 0.0;
        }
        let h = self.heights[self.idx(gx as usize, gy as usize)];
        if h < 0.0 { 0.0 } else { h }
    }

    /// Finds the closest walkable grid cell to `target` (used when clicking off-bridge or on a turret).
    pub fn snap_to_walkable(&self, target: Vec2) -> Option<(i32, i32)> {
        let (tx, ty) = self.world_to_grid(target);
        if self.is_grid_walkable(tx, ty) {
            return Some((tx, ty));
        }

        let max_r = 18i32;
        let mut best: Option<(i32, i32, f32)> = None;
        for r in 1..=max_r {
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dy.abs() != r {
                        continue;
                    }
                    let nx = tx + dx;
                    let ny = ty + dy;
                    if self.is_grid_walkable(nx, ny) {
                        let wp = self.grid_to_world(nx, ny);
                        let d2 = wp.distance_squared(target);
                        if best.map_or(true, |b| d2 < b.2) {
                            best = Some((nx, ny, d2));
                        }
                    }
                }
            }
            if let Some((bx, by, _)) = best {
                return Some((bx, by));
            }
        }
        None
    }

    /// Pushes a circular unit out of any non-walkable cells so units/dashes never clip into walls.
    pub fn resolve_wall_collision(&self, mut pos: Vec2, radius: f32) -> Vec2 {
        let (cgx, cgy) = self.world_to_grid(pos);
        let reach = (radius / self.cell_size).ceil() as i32 + 1;

        for _ in 0..2 {
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let gx = cgx + dx;
                    let gy = cgy + dy;
                    if self.is_grid_walkable(gx, gy) {
                        continue;
                    }
                    let min_x = self.origin.x + gx as f32 * self.cell_size;
                    let max_x = min_x + self.cell_size;
                    let min_y = self.origin.y + gy as f32 * self.cell_size;
                    let max_y = min_y + self.cell_size;

                    let closest = Vec2::new(pos.x.clamp(min_x, max_x), pos.y.clamp(min_y, max_y));
                    let delta = pos - closest;
                    let dist_sq = delta.length_squared();
                    if dist_sq < radius * radius {
                        let dist = dist_sq.sqrt();
                        if dist > 1e-5 {
                            pos += (delta / dist) * (radius - dist);
                        } else {
                            // Center ended up inside an obstacle cell; push toward cell center's opposite
                            let cell_center = Vec2::new((min_x + max_x) * 0.5, (min_y + max_y) * 0.5);
                            let away = (pos - cell_center).normalize_or_zero();
                            pos += if away.length_squared() > 0.0 {
                                away * radius
                            } else {
                                Vec2::new(radius, 0.0)
                            };
                        }
                    }
                }
            }
        }

        // Safety fallback if still outside walkable ground
        if !self.is_world_walkable(pos) {
            if let Some((gx, gy)) = self.snap_to_walkable(pos) {
                return self.grid_to_world(gx, gy);
            }
        }

        pos
    }
}

#[inline]
fn oct_dist(p: Vec2) -> f32 {
    let ax = p.x.abs();
    let ay = p.y.abs();
    ax.max(ay).max((ax + ay) * 0.70710678)
}

fn compute_clearance(width: usize, height: usize, tiles: &[TileKind]) -> Vec<u8> {
    let mut dist = vec![255u8; width * height];
    let mut queue = std::collections::VecDeque::with_capacity(width * height);

    for y in 0..height {
        for x in 0..width {
            let idx = y * width + x;
            if !tiles[idx].is_walkable() {
                dist[idx] = 0;
                queue.push_back((x as i32, y as i32));
            }
        }
    }

    const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    while let Some((x, y)) = queue.pop_front() {
        let base = dist[(y as usize) * width + (x as usize)];
        let next_d = base.saturating_add(1);
        for (dx, dy) in DIRS {
            let nx = x + dx;
            let ny = y + dy;
            if nx >= 0 && ny >= 0 && (nx as usize) < width && (ny as usize) < height {
                let nidx = (ny as usize) * width + (nx as usize);
                if next_d < dist[nidx] {
                    dist[nidx] = next_d;
                    queue.push_back((nx, ny));
                }
            }
        }
    }
    dist
}
