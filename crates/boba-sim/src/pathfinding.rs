use crate::map::GameMap;
use glam::Vec2;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

#[derive(Clone, Copy)]
struct NodeState {
    seen_gen: u32,
    closed_gen: u32,
    g: f32,
    parent: i32,
}

#[derive(Clone, Copy)]
struct HeapItem {
    f: f32,
    idx: usize,
}

impl PartialEq for HeapItem {
    fn eq(&self, other: &Self) -> bool {
        self.f.to_bits() == other.f.to_bits() && self.idx == other.idx
    }
}
impl Eq for HeapItem {}

impl Ord for HeapItem {
    fn cmp(&self, other: &Self) -> Ordering {
        // Min-heap by f-cost
        other
            .f
            .total_cmp(&self.f)
            .then_with(|| self.idx.cmp(&other.idx))
    }
}
impl PartialOrd for HeapItem {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Reusable A* pathfinder with O(1) generation-stamp reset and line-of-sight string pulling.
/// Performs zero heap allocations during `find_path` once warmed up.
pub struct Pathfinder {
    nodes: Vec<NodeState>,
    heap: BinaryHeap<HeapItem>,
    raw_points: Vec<Vec2>,
    generation: u32,
}

impl Pathfinder {
    pub fn new(map_width: usize, map_height: usize) -> Self {
        let total = map_width * map_height;
        Self {
            nodes: vec![
                NodeState {
                    seen_gen: 0,
                    closed_gen: 0,
                    g: 0.0,
                    parent: -1,
                };
                total
            ],
            heap: BinaryHeap::with_capacity(512),
            raw_points: Vec::with_capacity(256),
            generation: 0,
        }
    }

    fn next_generation(&mut self, needed: usize) -> u32 {
        if self.nodes.len() != needed {
            self.nodes.resize(
                needed,
                NodeState {
                    seen_gen: 0,
                    closed_gen: 0,
                    g: 0.0,
                    parent: -1,
                },
            );
        }
        self.generation = self.generation.wrapping_add(1);
        if self.generation == 0 {
            for n in &mut self.nodes {
                n.seen_gen = 0;
                n.closed_gen = 0;
            }
            self.generation = 1;
        }
        self.heap.clear();
        self.raw_points.clear();
        self.generation
    }

    /// Computes a smoothed path from `start` to `goal` (or nearest walkable cell to `goal`).
    /// Writes waypoints into `out_path` (excluding `start`, ending at exact `goal` if walkable).
    pub fn find_path(
        &mut self,
        map: &GameMap,
        start: Vec2,
        goal: Vec2,
        out_path: &mut Vec<Vec2>,
    ) -> bool {
        out_path.clear();

        let Some((sx, sy)) = map.snap_to_walkable(start) else {
            return false;
        };
        let Some((gx, gy)) = map.snap_to_walkable(goal) else {
            return false;
        };

        let exact_goal = if map.is_world_walkable(goal) {
            goal
        } else {
            map.grid_to_world(gx, gy)
        };

        // Fast path: direct unobstructed line-of-sight!
        if has_line_of_sight(map, start, exact_goal) {
            if start.distance_squared(exact_goal) > 0.01 {
                out_path.push(exact_goal);
            }
            return !out_path.is_empty();
        }

        if sx == gx && sy == gy {
            if start.distance_squared(exact_goal) > 0.01 {
                out_path.push(exact_goal);
            }
            return !out_path.is_empty();
        }

        let w = map.width;
        let stamp = self.next_generation(w * map.height);

        let start_idx = (sy as usize) * w + (sx as usize);
        let goal_idx = (gy as usize) * w + (gx as usize);

        self.nodes[start_idx] = NodeState {
            seen_gen: stamp,
            closed_gen: 0,
            g: 0.0,
            parent: -1,
        };
        self.heap.push(HeapItem {
            f: octile(sx, sy, gx, gy),
            idx: start_idx,
        });

        const NEIGHBORS: [(i32, i32, f32); 8] = [
            (1, 0, 1.0),
            (-1, 0, 1.0),
            (0, 1, 1.0),
            (0, -1, 1.0),
            (1, 1, 1.414_213_5),
            (1, -1, 1.414_213_5),
            (-1, 1, 1.414_213_5),
            (-1, -1, 1.414_213_5),
        ];

        let mut found = false;
        while let Some(top) = self.heap.pop() {
            let cur = top.idx;
            if self.nodes[cur].closed_gen == stamp {
                continue;
            }
            if cur == goal_idx {
                found = true;
                break;
            }
            self.nodes[cur].closed_gen = stamp;

            let cx = (cur % w) as i32;
            let cy = (cur / w) as i32;
            let cur_g = self.nodes[cur].g;

            for &(dx, dy, base_cost) in &NEIGHBORS {
                let nx = cx + dx;
                let ny = cy + dy;
                if !map.is_grid_walkable(nx, ny) {
                    continue;
                }
                // Prevent diagonal corner cutting
                if dx != 0
                    && dy != 0
                    && (!map.is_grid_walkable(cx + dx, cy) || !map.is_grid_walkable(cx, cy + dy))
                {
                    continue;
                }

                let nidx = (ny as usize) * w + (nx as usize);
                if self.nodes[nidx].closed_gen == stamp {
                    continue;
                }

                // Slight preference away from hugging walls (clearance == 1)
                let wall_penalty = if map.clearance[nidx] <= 1 { 0.12 } else { 0.0 };
                let tentative_g = cur_g + base_cost + wall_penalty;

                let seen = self.nodes[nidx].seen_gen == stamp;
                if !seen || tentative_g < self.nodes[nidx].g {
                    self.nodes[nidx].seen_gen = stamp;
                    self.nodes[nidx].g = tentative_g;
                    self.nodes[nidx].parent = cur as i32;
                    let h = octile(nx, ny, gx, gy);
                    self.heap.push(HeapItem {
                        f: tentative_g + h,
                        idx: nidx,
                    });
                }
            }
        }

        if !found {
            return false;
        }

        // Reconstruct raw path from goal to start
        let mut cur = goal_idx as i32;
        self.raw_points.push(exact_goal);
        while cur >= 0 {
            let ucur = cur as usize;
            let parent = self.nodes[ucur].parent;
            if parent < 0 {
                break;
            }
            let x = (ucur % w) as i32;
            let y = (ucur / w) as i32;
            if ucur != goal_idx {
                self.raw_points.push(map.grid_to_world(x, y));
            }
            cur = parent;
        }
        self.raw_points.reverse();

        // String-pulling (greedy line-of-sight smoothing)
        let mut anchor = start;
        let mut i = 0;
        let n = self.raw_points.len();
        while i < n {
            let mut farthest = i;
            let mut j = n - 1;
            while j > i {
                if has_line_of_sight(map, anchor, self.raw_points[j]) {
                    farthest = j;
                    break;
                }
                j -= 1;
            }
            let wp = self.raw_points[farthest];
            out_path.push(wp);
            anchor = wp;
            i = farthest + 1;
        }

        !out_path.is_empty()
    }
}

#[inline]
fn octile(x0: i32, y0: i32, x1: i32, y1: i32) -> f32 {
    let dx = (x1 - x0).abs() as f32;
    let dy = (y1 - y0).abs() as f32;
    let (mn, mx) = if dx < dy { (dx, dy) } else { (dy, dx) };
    mx + 0.414_213_56 * mn
}

/// Checks walkability along the segment from `a` to `b` using fine grid sampling
/// plus side clearance margin so smoothed paths don't scrape wall corners.
pub fn has_line_of_sight(map: &GameMap, a: Vec2, b: Vec2) -> bool {
    let diff = b - a;
    let dist = diff.length();
    if dist < 0.05 {
        return map.is_world_walkable(b);
    }
    let dir = diff / dist;
    let perp = Vec2::new(-dir.y, dir.x) * 0.36;
    let steps = (dist / 0.35).ceil() as i32;
    for s in 1..=steps {
        let t = s as f32 / steps as f32;
        let p = a + diff * t;
        if !map.is_world_walkable(p) {
            return false;
        }
        if s < steps && (!map.is_world_walkable(p + perp) || !map.is_world_walkable(p - perp)) {
            return false;
        }
    }
    true
}
