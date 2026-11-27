use crate::world::UnitId;
use glam::Vec2;

/// Uniform 2D spatial hash with zero per-tick heap allocations.
pub struct SpatialHash {
    cell_size: f32,
    inv_cell_size: f32,
    origin: Vec2,
    cols: usize,
    rows: usize,
    cells: Vec<Vec<(UnitId, Vec2, f32)>>,
}

impl SpatialHash {
    pub fn new(origin: Vec2, world_w: f32, world_h: f32, cell_size: f32) -> Self {
        let cols = (world_w / cell_size).ceil().max(1.0) as usize;
        let rows = (world_h / cell_size).ceil().max(1.0) as usize;
        let cells = (0..(cols * rows)).map(|_| Vec::with_capacity(8)).collect();
        Self {
            cell_size,
            inv_cell_size: 1.0 / cell_size,
            origin,
            cols,
            rows,
            cells,
        }
    }

    pub fn clear(&mut self) {
        for cell in &mut self.cells {
            cell.clear();
        }
    }

    #[inline]
    fn cell_coords(&self, pos: Vec2) -> (usize, usize) {
        let cx = ((pos.x - self.origin.x) * self.inv_cell_size)
            .floor()
            .clamp(0.0, (self.cols - 1) as f32) as usize;
        let cy = ((pos.y - self.origin.y) * self.inv_cell_size)
            .floor()
            .clamp(0.0, (self.rows - 1) as f32) as usize;
        (cx, cy)
    }

    pub fn insert(&mut self, id: UnitId, pos: Vec2, radius: f32) {
        let (cx, cy) = self.cell_coords(pos);
        self.cells[cy * self.cols + cx].push((id, pos, radius));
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
                for &(id, pos, r) in &self.cells[row + cx] {
                    let sum_r = radius + r;
                    if pos.distance_squared(center) <= sum_r * sum_r {
                        out.push(id);
                    }
                }
            }
        }
    }

    #[inline]
    pub fn cell_size(&self) -> f32 {
        self.cell_size
    }
}
