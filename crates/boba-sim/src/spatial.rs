use crate::world::UnitId;
use glam::Vec2;

#[derive(Clone, Copy)]
struct SpatialNode {
    id: UnitId,
    pos: Vec2,
    radius: f32,
    next: i16,
}

/// Demoscene L1-cache flat intrusive 2D spatial grid:
/// - Single contiguous `heads: Vec<i16>` table (2 KB for 32x32, cleared with a single `fill(-1)`)
/// - Single contiguous `entries: Vec<SpatialNode>` pool (zero nested Vec pointers, zero heap allocs per tick!)
pub struct SpatialHash {
    cell_size: f32,
    inv_cell_size: f32,
    origin: Vec2,
    cols: usize,
    rows: usize,
    heads: Vec<i16>,
    entries: Vec<SpatialNode>,
}

impl SpatialHash {
    pub fn new(origin: Vec2, world_w: f32, world_h: f32, cell_size: f32) -> Self {
        let cols = (world_w / cell_size).ceil().max(1.0) as usize;
        let rows = (world_h / cell_size).ceil().max(1.0) as usize;
        Self {
            cell_size,
            inv_cell_size: 1.0 / cell_size,
            origin,
            cols,
            rows,
            heads: vec![-1; cols * rows],
            entries: Vec::with_capacity(128),
        }
    }

    #[inline]
    pub fn clear(&mut self) {
        self.heads.fill(-1);
        self.entries.clear();
    }

    #[inline]
    fn cell_index(&self, pos: Vec2) -> usize {
        let cx = ((pos.x - self.origin.x) * self.inv_cell_size)
            .floor()
            .clamp(0.0, (self.cols - 1) as f32) as usize;
        let cy = ((pos.y - self.origin.y) * self.inv_cell_size)
            .floor()
            .clamp(0.0, (self.rows - 1) as f32) as usize;
        cy * self.cols + cx
    }

    #[inline]
    pub fn insert(&mut self, id: UnitId, pos: Vec2, radius: f32) {
        let idx = self.entries.len();
        if idx >= i16::MAX as usize {
            return;
        }
        let cell = self.cell_index(pos);
        let prev = self.heads[cell];
        self.entries.push(SpatialNode {
            id,
            pos,
            radius,
            next: prev,
        });
        self.heads[cell] = idx as i16;
    }

    /// Queries all entries whose center is within `radius + entry.radius` of `center`.
    pub fn query_radius(&self, center: Vec2, radius: f32, out: &mut Vec<UnitId>) {
        out.clear();
        let pad = radius + 2.0; // account for largest unit radius
        let min_x = (((center.x - pad - self.origin.x) * self.inv_cell_size).floor() as i32)
            .clamp(0, (self.cols - 1) as i32) as usize;
        let max_x = (((center.x + pad - self.origin.x) * self.inv_cell_size).floor() as i32)
            .clamp(0, (self.cols - 1) as i32) as usize;
        let min_y = (((center.y - pad - self.origin.y) * self.inv_cell_size).floor() as i32)
            .clamp(0, (self.rows - 1) as i32) as usize;
        let max_y = (((center.y + pad - self.origin.y) * self.inv_cell_size).floor() as i32)
            .clamp(0, (self.rows - 1) as i32) as usize;

        for cy in min_y..=max_y {
            let row = cy * self.cols;
            for cx in min_x..=max_x {
                let mut head = self.heads[row + cx];
                while head >= 0 {
                    let n = &self.entries[head as usize];
                    let sum_r = radius + n.radius;
                    if n.pos.distance_squared(center) <= sum_r * sum_r {
                        out.push(n.id);
                    }
                    head = n.next;
                }
            }
        }
    }

    #[inline]
    pub fn cell_size(&self) -> f32 {
        self.cell_size
    }
}
