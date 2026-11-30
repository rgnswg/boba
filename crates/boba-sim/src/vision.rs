use crate::buffs::{BuffKind, StatusFlags};
use crate::map::{GameMap, TileKind};
use crate::world::{TURRET_RANGE, Team, Unit, UnitId, UnitKind};
use glam::Vec2;
use slotmap::SlotMap;

/// Zero-allocation per-team Fog of War grid (128x128) with LoL bush, HighWall & Turret True Sight rules.
/// Values are 0 (shrouded) or 255 (visible), directly uploadable as an R8 GPU texture.
pub struct TeamVision {
    pub width: usize,
    pub height: usize,
    pub blue: Vec<u8>,
    pub red: Vec<u8>,
    blue_bushes: u64,
    red_bushes: u64,
    blue_true_sight: Vec<Vec2>,
    red_true_sight: Vec<Vec2>,
}

impl TeamVision {
    pub fn new(width: usize, height: usize) -> Self {
        let len = width * height;
        Self {
            width,
            height,
            blue: vec![0; len],
            red: vec![0; len],
            blue_bushes: 0,
            red_bushes: 0,
            blue_true_sight: Vec::with_capacity(4),
            red_true_sight: Vec::with_capacity(4),
        }
    }

    pub fn grid_for(&self, team: Team) -> &[u8] {
        match team {
            Team::Red => &self.red,
            Team::Blue | Team::Neutral => &self.blue,
        }
    }

    pub fn recompute(&mut self, map: &GameMap, units: &SlotMap<UnitId, Unit>) {
        self.blue.fill(0);
        self.red.fill(0);
        self.blue_bushes = 0;
        self.red_bushes = 0;
        self.blue_true_sight.clear();
        self.red_true_sight.clear();

        // Pass 1: record bush occupancy and living turret True Sight anchors
        for u in units.values() {
            if !u.alive {
                continue;
            }
            if matches!(u.kind, UnitKind::Turret { .. }) {
                match u.team {
                    Team::Blue => self.blue_true_sight.push(u.pos),
                    Team::Red => self.red_true_sight.push(u.pos),
                    Team::Neutral => {}
                }
            }
            if u.in_bush != 0 {
                let bit = 1u64 << (u.in_bush.min(63));
                match u.team {
                    Team::Blue => self.blue_bushes |= bit,
                    Team::Red => self.red_bushes |= bit,
                    Team::Neutral => {}
                }
            }
        }

        // Pass 2: stamp circular vision with HighWall LOS occlusion & bush hiding
        for u in units.values() {
            if !u.alive {
                continue;
            }
            let vision_r = match u.kind {
                UnitKind::Champion(_) => 14.5,
                UnitKind::Turret { .. } | UnitKind::Nexus | UnitKind::Inhibitor => 13.5,
                UnitKind::MinionMelee
                | UnitKind::MinionCaster
                | UnitKind::MinionCannon
                | UnitKind::MinionSuper => 10.0,
                UnitKind::Dummy => continue,
            };

            let (grid, team_bushes) = match u.team {
                Team::Blue => (&mut self.blue, self.blue_bushes),
                Team::Red => (&mut self.red, self.red_bushes),
                Team::Neutral => continue,
            };

            stamp_vision(
                map,
                grid,
                u.pos,
                vision_r,
                u.in_bush,
                team_bushes,
                u.kind.is_structure(),
            );
        }

        // Pass 3: reveal all tiles of any occupied bush completely for that team
        if self.blue_bushes != 0 || self.red_bushes != 0 {
            for idx in 0..map.bush_ids.len() {
                let bid = map.bush_ids[idx];
                if bid == 0 {
                    continue;
                }
                let bit = 1u64 << bid.min(63);
                if (self.blue_bushes & bit) != 0 {
                    self.blue[idx] = 255;
                }
                if (self.red_bushes & bit) != 0 {
                    self.red[idx] = 255;
                }
            }
        }
    }

    /// Server-side & client-side anti-maphack visibility check for a unit from `viewer` team's perspective.
    pub fn is_unit_visible_to(&self, map: &GameMap, viewer: Team, unit: &Unit) -> bool {
        if unit.team == viewer || unit.team == Team::Neutral || unit.kind.is_structure() {
            return true;
        }
        if unit.buffs.has(BuffKind::Revealed) {
            return true;
        }
        // Turret True Sight reveals Stealthed enemies within TURRET_RANGE
        let in_turret_true_sight = match viewer {
            Team::Blue => &self.blue_true_sight,
            Team::Red => &self.red_true_sight,
            Team::Neutral => &self.blue_true_sight,
        }
        .iter()
        .any(|&tp| tp.distance(unit.pos) <= TURRET_RANGE + unit.radius);

        if unit.status.contains(StatusFlags::STEALTHED) && !in_turret_true_sight {
            return false;
        }
        let (gx, gy) = map.world_to_grid(unit.pos);
        if !map.in_bounds(gx, gy) {
            return false;
        }
        let idx = map.idx(gx as usize, gy as usize);
        let visible_cell = self.grid_for(viewer)[idx] > 0;
        if !visible_cell {
            return false;
        }
        // If enemy is inside a bush, viewer must also occupy that same bush (or have Revealed debuff)
        if unit.in_bush != 0 {
            let bit = 1u64 << unit.in_bush.min(63);
            let team_bushes = match viewer {
                Team::Blue => self.blue_bushes,
                Team::Red => self.red_bushes,
                Team::Neutral => 0,
            };
            return (team_bushes & bit) != 0;
        }
        true
    }

    pub fn is_point_visible_to(&self, map: &GameMap, viewer: Team, pos: Vec2) -> bool {
        let (gx, gy) = map.world_to_grid(pos);
        if !map.in_bounds(gx, gy) {
            return false;
        }
        self.grid_for(viewer)[map.idx(gx as usize, gy as usize)] > 0
    }
}

fn stamp_vision(
    map: &GameMap,
    grid: &mut [u8],
    origin: Vec2,
    radius: f32,
    origin_bush: u8,
    team_bushes: u64,
    ignore_origin_wall: bool,
) {
    let (ogx, ogy) = map.world_to_grid(origin);
    let r_cells = (radius / map.cell_size).ceil() as i32;
    let r_sq = radius * radius;

    let min_x = (ogx - r_cells).max(0);
    let max_x = (ogx + r_cells).min(map.width as i32 - 1);
    let min_y = (ogy - r_cells).max(0);
    let max_y = (ogy + r_cells).min(map.height as i32 - 1);

    for gy in min_y..=max_y {
        for gx in min_x..=max_x {
            let idx = map.idx(gx as usize, gy as usize);
            if grid[idx] == 255 {
                continue;
            }
            let wp = map.grid_to_world(gx, gy);
            if wp.distance_squared(origin) > r_sq {
                continue;
            }

            // Outside vision does not penetrate into bushes unless team occupies that bush
            let cell_bush = map.bush_ids[idx];
            if cell_bush != 0 && cell_bush != origin_bush {
                let bit = 1u64 << cell_bush.min(63);
                if (team_bushes & bit) == 0 {
                    continue;
                }
            }

            if has_vision_los(map, ogx, ogy, gx, gy, ignore_origin_wall) {
                grid[idx] = 255;
            }
        }
    }
}

/// Fast Bresenham grid raycast checking `TileKind::HighWall` vision blockers.
fn has_vision_los(
    map: &GameMap,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    ignore_origin_wall: bool,
) -> bool {
    let mut x = x0;
    let mut y = y0;
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    let mut step = 0i32;

    loop {
        if x == x1 && y == y1 {
            return true;
        }
        // Skip first 2 cells if vision originates from inside a turret/nexus footprint
        let skip = step == 0 || (ignore_origin_wall && step <= 2);
        if !skip && map.tile_at(x, y) == TileKind::HighWall {
            return false;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
        step += 1;
    }
}
