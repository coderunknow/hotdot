//! `AStar3D` / `AStar2D` — port of Godot `core/math/a_star.h` +
//! `a_star.cpp`.
//!
//! Deviations (following the port conventions): the GDScript-facing
//! `_bind_methods`, `GDVIRTUAL` cost/filter hooks, and compatibility
//! methods are deferred with the binding layer — `_estimate_cost` /
//! `_compute_cost` always use the default euclidean distance (identical
//! to upstream when no script override is bound), and
//! `neighbor_filter_enabled` is stored for API parity but cannot filter
//! without a bound `_filter_neighbor` callback (upstream behaves the
//! same when the callback is absent). `ERR_FAIL` messages are omitted;
//! the silent early-returns and default values are kept. Maps use a
//! fixed-seed hasher: iteration is deterministic across runs, but the
//! order differs from upstream's unseeded `AHashMap`, so equal-cost
//! tie resolution may differ from C++ — flagged for differential
//! validation.

use crate::geometry3d::get_closest_point_to_segment;
use crate::vector2::Vector2;
use crate::vector3::Vector3;
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeSet, HashMap};
use std::hash::BuildHasherDefault;

/// Fixed-seed hasher: iteration is deterministic across runs (a fresh
/// `HashMap` would reseed per process).
type FixedHasher = BuildHasherDefault<DefaultHasher>;
type PointMap = HashMap<i64, Point, FixedHasher>;
type SegmentMap = HashMap<(i64, i64), u8, FixedHasher>;

/// Segment direction bits (Godot `AStar3D::Segment`).
const SEGMENT_NONE: u8 = 0;
const SEGMENT_FORWARD: u8 = 1;
const SEGMENT_BACKWARD: u8 = 2;
const SEGMENT_BIDIRECTIONAL: u8 = SEGMENT_FORWARD | SEGMENT_BACKWARD;

/// Canonical (ordered) key plus direction bits for a segment.
fn segment_key(a: i64, b: i64) -> ((i64, i64), u8) {
    if a < b {
        ((a, b), SEGMENT_FORWARD)
    } else {
        ((b, a), SEGMENT_BACKWARD)
    }
}

#[derive(Clone)]
struct Point {
    id: i64,
    pos: Vector3,
    weight_scale: f32,
    enabled: bool,
    neighbors: BTreeSet<i64>,
    unlinked_neighbours: BTreeSet<i64>,
    // Pathfinding state.
    prev_point: Option<i64>,
    g_score: f32,
    f_score: f32,
    open_pass: u64,
    closed_pass: u64,
    // Used by get_closest_point_of_last_pathing_call.
    abs_g_score: f32,
    abs_f_score: f32,
}

impl Point {
    fn new(id: i64, pos: Vector3, weight_scale: f32) -> Self {
        Self {
            id,
            pos,
            weight_scale,
            enabled: true,
            neighbors: BTreeSet::new(),
            unlinked_neighbours: BTreeSet::new(),
            prev_point: None,
            g_score: 0.0,
            f_score: 0.0,
            open_pass: 0,
            closed_pass: 0,
            abs_g_score: 0.0,
            abs_f_score: 0.0,
        }
    }
}

/// Godot `SortPoints`: `true` when `a` is a worse open-list candidate
/// than `b` (higher `f`; tie → lower `g`).
fn worse(points: &PointMap, a: i64, b: i64) -> bool {
    let pa = &points[&a];
    let pb = &points[&b];
    if pa.f_score > pb.f_score {
        true
    } else if pa.f_score < pb.f_score {
        false
    } else {
        pa.g_score < pb.g_score
    }
}

/// Port of `SortArray::push_heap` (first = 0): sift `value` up from
/// `hole` while the parent is worse.
fn push_heap(points: &PointMap, arr: &mut [i64], hole: usize, top: usize, value: i64) {
    let mut hole = hole;
    let mut parent = (hole as i64 - 1) / 2;
    while hole > top && worse(points, arr[parent as usize], value) {
        arr[hole] = arr[parent as usize];
        hole = parent as usize;
        parent = (hole as i64 - 1) / 2;
    }
    arr[hole] = value;
}

/// Port of `SortArray::adjust_heap` (first = 0): sift the hole down,
/// then push `value` back up.
fn adjust_heap(points: &PointMap, arr: &mut [i64], hole: usize, len: usize, value: i64) {
    let top = hole;
    let mut hole = hole;
    let mut second_child = 2 * hole + 2;
    while second_child < len {
        if worse(points, arr[second_child], arr[second_child - 1]) {
            second_child -= 1;
        }
        arr[hole] = arr[second_child];
        hole = second_child;
        second_child = 2 * (second_child + 1);
    }
    if second_child == len {
        arr[hole] = arr[second_child - 1];
        hole = second_child - 1;
    }
    push_heap(points, arr, hole, top, value);
}

/// Port of `SortArray::pop_heap(first, last)`: move the root to the
/// last slot and sift the previous last element down over `len - 1`.
fn pop_heap(points: &PointMap, arr: &mut [i64]) {
    let last = arr.len();
    let value = arr[last - 1];
    arr[last - 1] = arr[0];
    adjust_heap(points, arr, 0, last - 1, value);
}

/// A* pathfinding over a weighted, directed graph of `Vector3` points
/// (Godot `AStar3D`).
#[derive(Default)]
pub struct AStar3D {
    points: PointMap,
    /// Key = ordered id pair, value = direction bits (Godot's
    /// `HashSet<Segment>` compares by key only).
    segments: SegmentMap,
    last_free_id: i64,
    pass: u64,
    last_closest_point: Option<i64>,
    neighbor_filter_enabled: bool,
}

impl AStar3D {
    /// Creates an empty graph (Godot `AStar3D()`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the lowest id not used by any point (Godot
    /// `get_available_point_id`).
    pub fn get_available_point_id(&mut self) -> i64 {
        if self.points.contains_key(&self.last_free_id) {
            let mut cur = self.last_free_id + 1;
            while self.points.contains_key(&cur) {
                cur += 1;
            }
            self.last_free_id = cur;
        }
        self.last_free_id
    }

    /// Adds a point or updates the position/weight of an existing one
    /// (Godot `add_point`); negative ids and negative weights are
    /// rejected (silent `ERR_FAIL`).
    pub fn add_point(&mut self, id: i64, pos: Vector3, weight_scale: f32) {
        if id < 0 || weight_scale < 0.0 {
            return;
        }
        match self.points.get_mut(&id) {
            Some(point) => {
                point.pos = pos;
                point.weight_scale = weight_scale;
            }
            None => {
                self.points.insert(id, Point::new(id, pos, weight_scale));
            }
        }
    }

    /// Returns the position of `id`, or `Vector3::ZERO` when missing
    /// (Godot `get_point_position`).
    pub fn get_point_position(&self, id: i64) -> Vector3 {
        self.points.get(&id).map(|p| p.pos).unwrap_or(Vector3::ZERO)
    }

    /// Sets the position of `id` (Godot `set_point_position`; missing
    /// ids are ignored).
    pub fn set_point_position(&mut self, id: i64, pos: Vector3) {
        if let Some(point) = self.points.get_mut(&id) {
            point.pos = pos;
        }
    }

    /// Returns the weight scale of `id`, or `0.0` when missing (Godot
    /// `get_point_weight_scale`).
    pub fn get_point_weight_scale(&self, id: i64) -> f32 {
        self.points.get(&id).map(|p| p.weight_scale).unwrap_or(0.0)
    }

    /// Sets the weight scale of `id` (Godot `set_point_weight_scale`;
    /// missing ids and negative weights are rejected).
    pub fn set_point_weight_scale(&mut self, id: i64, weight_scale: f32) {
        if weight_scale < 0.0 {
            return;
        }
        if let Some(point) = self.points.get_mut(&id) {
            point.weight_scale = weight_scale;
        }
    }

    /// Removes `id` and all of its segments (Godot `remove_point`;
    /// missing ids are ignored). The freed id becomes the next
    /// [`get_available_point_id`](Self::get_available_point_id).
    pub fn remove_point(&mut self, id: i64) {
        let Some(point) = self.points.remove(&id) else {
            return;
        };
        for neighbor in &point.neighbors {
            self.segments.remove(&segment_key(id, *neighbor).0);
            if let Some(other) = self.points.get_mut(neighbor) {
                other.neighbors.remove(&id);
                other.unlinked_neighbours.remove(&id);
            }
        }
        for neighbor in &point.unlinked_neighbours {
            self.segments.remove(&segment_key(id, *neighbor).0);
            if let Some(other) = self.points.get_mut(neighbor) {
                other.neighbors.remove(&id);
                other.unlinked_neighbours.remove(&id);
            }
        }
        self.last_free_id = id;
    }

    /// Returns `true` when `id` exists (Godot `has_point`).
    pub fn has_point(&self, id: i64) -> bool {
        self.points.contains_key(&id)
    }

    /// Returns the ids `id` is linked to as a neighbor (Godot
    /// `get_point_connections`; missing ids yield an empty list).
    pub fn get_point_connections(&self, id: i64) -> Vec<i64> {
        match self.points.get(&id) {
            Some(point) => point.neighbors.iter().copied().collect(),
            None => Vec::new(),
        }
    }

    /// Returns all point ids (Godot `get_point_ids`).
    pub fn get_point_ids(&self) -> Vec<i64> {
        self.points.keys().copied().collect()
    }

    /// Returns whether neighbor filtering is enabled (Godot
    /// `is_neighbor_filter_enabled`; without a bound `_filter_neighbor`
    /// callback the flag has no effect — see the module docs).
    pub fn is_neighbor_filter_enabled(&self) -> bool {
        self.neighbor_filter_enabled
    }

    /// Enables or disables neighbor filtering (Godot
    /// `set_neighbor_filter_enabled`).
    pub fn set_neighbor_filter_enabled(&mut self, enabled: bool) {
        self.neighbor_filter_enabled = enabled;
    }

    /// Enables or disables the point (Godot `set_point_disabled`;
    /// missing ids are ignored).
    pub fn set_point_disabled(&mut self, id: i64, disabled: bool) {
        if let Some(point) = self.points.get_mut(&id) {
            point.enabled = !disabled;
        }
    }

    /// Returns `true` when the point exists and is disabled (Godot
    /// `is_point_disabled`; missing ids are not disabled).
    pub fn is_point_disabled(&self, id: i64) -> bool {
        self.points.get(&id).map(|p| !p.enabled).unwrap_or(false)
    }

    /// Connects `id` and `with_id` (Godot `connect_points`); self
    /// connections and missing ids are rejected. Unidirectional links
    /// are tracked as "unlinked neighbors" until the reverse link
    /// exists.
    pub fn connect_points(&mut self, id: i64, with_id: i64, bidirectional: bool) {
        if id == with_id || !self.points.contains_key(&id) || !self.points.contains_key(&with_id) {
            return;
        }
        if bidirectional {
            self.points.get_mut(&id).unwrap().neighbors.insert(with_id);
            self.points.get_mut(&with_id).unwrap().neighbors.insert(id);
        } else {
            self.points.get_mut(&id).unwrap().neighbors.insert(with_id);
            self.points
                .get_mut(&with_id)
                .unwrap()
                .unlinked_neighbours
                .insert(id);
        }

        let (key, mut direction) = segment_key(id, with_id);
        if bidirectional {
            direction = SEGMENT_BIDIRECTIONAL;
        }
        if let Some(&existing) = self.segments.get(&key) {
            direction |= existing;
            if direction == SEGMENT_BIDIRECTIONAL {
                // Both are neighbors of each other now.
                self.points
                    .get_mut(&id)
                    .unwrap()
                    .unlinked_neighbours
                    .remove(&with_id);
                self.points
                    .get_mut(&with_id)
                    .unwrap()
                    .unlinked_neighbours
                    .remove(&id);
            }
        }
        self.segments.insert(key, direction);
    }

    /// Removes the link between `id` and `with_id` (Godot
    /// `disconnect_points`); missing points or links are ignored.
    pub fn disconnect_points(&mut self, id: i64, with_id: i64, bidirectional: bool) {
        if !self.points.contains_key(&id) || !self.points.contains_key(&with_id) {
            return;
        }
        let (key, ctor_direction) = segment_key(id, with_id);
        let Some(&stored) = self.segments.get(&key) else {
            return;
        };
        // Upstream: `remove_direction = bidirectional ? BIDIR :
        // Segment(p_id, p_with_id).direction` — the ctor direction,
        // so a unidirectional remove on a bidirectional segment keeps
        // the reverse direction alive.
        let remove_direction = if bidirectional {
            SEGMENT_BIDIRECTIONAL
        } else {
            ctor_direction
        };
        let new_direction = stored & !remove_direction;

        self.points.get_mut(&id).unwrap().neighbors.remove(&with_id);
        if bidirectional {
            self.points.get_mut(&with_id).unwrap().neighbors.remove(&id);
            if stored != SEGMENT_BIDIRECTIONAL {
                self.points
                    .get_mut(&id)
                    .unwrap()
                    .unlinked_neighbours
                    .remove(&with_id);
                self.points
                    .get_mut(&with_id)
                    .unwrap()
                    .unlinked_neighbours
                    .remove(&id);
            }
        } else if new_direction == SEGMENT_NONE {
            self.points
                .get_mut(&with_id)
                .unwrap()
                .unlinked_neighbours
                .remove(&id);
        } else {
            self.points
                .get_mut(&id)
                .unwrap()
                .unlinked_neighbours
                .insert(with_id);
        }

        if new_direction == SEGMENT_NONE {
            self.segments.remove(&key);
        } else {
            self.segments.insert(key, new_direction);
        }
    }

    /// Returns `true` when the link exists (Godot `are_points_connected`);
    /// for `bidirectional = false` only the direction `id → with_id`
    /// must be present.
    pub fn are_points_connected(&self, id: i64, with_id: i64, bidirectional: bool) -> bool {
        let (key, direction) = segment_key(id, with_id);
        match self.segments.get(&key) {
            Some(&stored) => bidirectional || (stored & direction) == direction,
            None => false,
        }
    }

    /// Returns the number of points (Godot `get_point_count`).
    pub fn get_point_count(&self) -> i64 {
        self.points.len() as i64
    }

    /// Returns the allocated element capacity of the point map (Godot
    /// `get_point_capacity`; Rust's `HashMap`-style capacity counts
    /// elements before the next resize, upstream reports hash buckets —
    /// values differ by design).
    pub fn get_point_capacity(&self) -> i64 {
        self.points.capacity() as i64
    }

    /// Reserves capacity for at least `num_nodes` points (Godot
    /// `reserve_space`; non-positive values are rejected).
    pub fn reserve_space(&mut self, num_nodes: i64) {
        if num_nodes <= 0 {
            return;
        }
        self.points.reserve(num_nodes as usize);
    }

    /// Removes all points and segments (Godot `clear`).
    pub fn clear(&mut self) {
        self.points.clear();
        self.segments.clear();
        self.last_free_id = 0;
    }

    /// Returns the id of the point closest to `point` (Godot
    /// `get_closest_point`); ties keep the lowest id, missing points
    /// yield `-1`.
    pub fn get_closest_point(&self, point: Vector3, include_disabled: bool) -> i64 {
        let mut closest_id = -1;
        let mut closest_dist = f32::INFINITY;
        for (&id, p) in &self.points {
            if !include_disabled && !p.enabled {
                continue;
            }
            // Keep the closest point's ID, and in case of multiple
            // closest IDs, the smallest one (deterministic).
            let d = point.distance_squared_to(p.pos);
            if d <= closest_dist {
                if d == closest_dist && id > closest_id {
                    continue;
                }
                closest_dist = d;
                closest_id = id;
            }
        }
        closest_id
    }

    /// Returns the point on the closest enabled segment to `point`
    /// (Godot `get_closest_position_in_segment`; no segments →
    /// `Vector3::ZERO`).
    pub fn get_closest_position_in_segment(&self, point: Vector3) -> Vector3 {
        let mut closest_dist = f32::INFINITY;
        let mut closest_point = Vector3::ZERO;
        for key in self.segments.keys() {
            let (Some(from), Some(to)) = (self.points.get(&key.0), self.points.get(&key.1)) else {
                continue;
            };
            if !(from.enabled && to.enabled) {
                continue;
            }
            let p = get_closest_point_to_segment(point, from.pos, to.pos);
            let d = point.distance_squared_to(p);
            if d < closest_dist {
                closest_point = p;
                closest_dist = d;
            }
        }
        closest_point
    }

    /// Returns the positions from `from_id` to `to_id` (Godot
    /// `get_point_path`); with `allow_partial_path` a failed search
    /// ends at the closest reached point, otherwise a missing link or
    /// missing id yields an empty path.
    pub fn get_point_path(
        &mut self,
        from_id: i64,
        to_id: i64,
        allow_partial_path: bool,
    ) -> Vec<Vector3> {
        self.get_id_path(from_id, to_id, allow_partial_path)
            .into_iter()
            .map(|id| self.points[&id].pos)
            .collect()
    }

    /// Returns the point ids from `from_id` to `to_id` (Godot
    /// `get_id_path`); with `allow_partial_path` a failed search ends
    /// at the closest reached point, otherwise a missing link or
    /// missing id yields an empty path.
    pub fn get_id_path(&mut self, from_id: i64, to_id: i64, allow_partial_path: bool) -> Vec<i64> {
        let (Some(a), Some(b)) = (self.points.get(&from_id), self.points.get(&to_id)) else {
            return Vec::new();
        };
        let (begin_id, mut end_id) = (a.id, b.id);

        if !self.solve(begin_id, end_id, allow_partial_path) {
            if !allow_partial_path || self.last_closest_point.is_none() {
                return Vec::new();
            }
            // Use closest point instead.
            end_id = self.last_closest_point.unwrap();
        }

        // Count the path length, then fill it back-to-front.
        let mut pc = 1; // Begin point
        let mut p = end_id;
        while p != begin_id {
            pc += 1;
            p = self.points[&p]
                .prev_point
                .expect("path chain must reach begin");
        }

        let mut path = Vec::with_capacity(pc as usize);
        path.resize(pc as usize, begin_id);
        let mut p = end_id;
        let mut idx = pc - 1;
        while p != begin_id {
            path[idx as usize] = p;
            idx -= 1;
            p = self.points[&p]
                .prev_point
                .expect("path chain must reach begin");
        }
        path[0] = begin_id;
        path
    }

    /// A* search (Godot `AStar3D::_solve`): fills `prev_point` chains
    /// and [`last_closest_point`](Self::last_closest_point) for
    /// partial paths; returns whether `end_id` was reached.
    fn solve(&mut self, begin_id: i64, end_id: i64, allow_partial_path: bool) -> bool {
        self.last_closest_point = None;
        self.pass += 1;
        let pass = self.pass;

        if !self.points[&begin_id].enabled {
            return false;
        }
        if begin_id == end_id {
            return true;
        }
        if !self.points[&end_id].enabled && !allow_partial_path {
            return false;
        }

        let mut found_route = false;
        let mut open_list: Vec<i64> = Vec::new();

        let begin_estimate = self.estimate_cost(begin_id, end_id);
        {
            let begin = self.points.get_mut(&begin_id).unwrap();
            begin.g_score = 0.0;
            begin.f_score = begin_estimate;
            begin.abs_g_score = 0.0;
            begin.abs_f_score = begin_estimate;
        }
        open_list.push(begin_id);

        while !open_list.is_empty() {
            let p_id = open_list[0]; // The currently processed point.

            // Find point closer to end_point, or same distance to
            // end_point but closer to begin_point.
            let update_closest = match self.last_closest_point {
                None => true,
                Some(last) => {
                    let last_p = &self.points[&last];
                    let p = &self.points[&p_id];
                    last_p.abs_f_score > p.abs_f_score
                        || (last_p.abs_f_score >= p.abs_f_score
                            && last_p.abs_g_score > p.abs_g_score)
                }
            };
            if update_closest {
                self.last_closest_point = Some(p_id);
            }

            if p_id == end_id {
                found_route = true;
                break;
            }

            pop_heap(&self.points, &mut open_list);
            open_list.pop();
            self.points.get_mut(&p_id).unwrap().closed_pass = pass;

            let neighbors: Vec<i64> = self.points[&p_id].neighbors.iter().copied().collect();
            for e_id in neighbors {
                let e = &self.points[&e_id];
                if !e.enabled || e.closed_pass == pass {
                    continue;
                }
                // `neighbor_filter_enabled` needs a bound
                // `_filter_neighbor` callback to filter (module docs).

                let edge_cost = self.compute_cost(p_id, e_id) * self.points[&e_id].weight_scale;
                let tentative_g_score = self.points[&p_id].g_score + edge_cost;

                let e_open_pass = self.points[&e_id].open_pass;
                let e_g_score = self.points[&e_id].g_score;
                let mut new_point = false;
                if e_open_pass != pass {
                    // The point wasn't inside the open list.
                    self.points.get_mut(&e_id).unwrap().open_pass = pass;
                    open_list.push(e_id);
                    new_point = true;
                } else if tentative_g_score >= e_g_score {
                    // The new path is worse than the previous.
                    continue;
                }

                let f_score = tentative_g_score + self.estimate_cost(e_id, end_id);
                {
                    let e = self.points.get_mut(&e_id).unwrap();
                    e.prev_point = Some(p_id);
                    e.g_score = tentative_g_score;
                    e.f_score = f_score;
                    e.abs_g_score = tentative_g_score;
                    e.abs_f_score = f_score - tentative_g_score;
                }

                if new_point {
                    // The position of the new points is already known.
                    let hole = open_list.len() - 1;
                    push_heap(&self.points, &mut open_list, hole, 0, e_id);
                } else {
                    let hole = open_list
                        .iter()
                        .position(|&x| x == e_id)
                        .expect("e must be in the open list");
                    push_heap(&self.points, &mut open_list, hole, 0, e_id);
                }
            }
        }

        found_route
    }

    /// Default euclidean estimate (Godot `_estimate_cost` without a
    /// script override); missing ids yield `0.0`.
    fn estimate_cost(&self, from_id: i64, end_id: i64) -> f32 {
        match (self.points.get(&from_id), self.points.get(&end_id)) {
            (Some(from), Some(end)) => from.pos.distance_to(end.pos),
            _ => 0.0,
        }
    }

    /// Default euclidean edge cost (Godot `_compute_cost` without a
    /// script override); missing ids yield `0.0`.
    fn compute_cost(&self, from_id: i64, to_id: i64) -> f32 {
        match (self.points.get(&from_id), self.points.get(&to_id)) {
            (Some(from), Some(to)) => from.pos.distance_to(to.pos),
            _ => 0.0,
        }
    }
}

/// A* pathfinding over a weighted, directed graph of `Vector2` points
/// (Godot `AStar2D`); positions live in the `z = 0` plane of an inner
/// [`AStar3D`].
#[derive(Default)]
pub struct AStar2D {
    astar: AStar3D,
}

impl AStar2D {
    /// Creates an empty graph (Godot `AStar2D()`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the lowest id not used by any point (Godot
    /// `get_available_point_id`).
    pub fn get_available_point_id(&mut self) -> i64 {
        self.astar.get_available_point_id()
    }

    /// Adds a point or updates the position/weight of an existing one
    /// (Godot `add_point`); negative ids and negative weights are
    /// rejected.
    pub fn add_point(&mut self, id: i64, pos: Vector2, weight_scale: f32) {
        self.astar
            .add_point(id, Vector3::new(pos.x, pos.y, 0.0), weight_scale);
    }

    /// Returns the position of `id`, or `Vector2::ZERO` when missing
    /// (Godot `get_point_position`).
    pub fn get_point_position(&self, id: i64) -> Vector2 {
        let p = self.astar.get_point_position(id);
        Vector2::new(p.x, p.y)
    }

    /// Sets the position of `id` (Godot `set_point_position`; missing
    /// ids are ignored).
    pub fn set_point_position(&mut self, id: i64, pos: Vector2) {
        self.astar
            .set_point_position(id, Vector3::new(pos.x, pos.y, 0.0));
    }

    /// Returns the weight scale of `id`, or `0.0` when missing (Godot
    /// `get_point_weight_scale`).
    pub fn get_point_weight_scale(&self, id: i64) -> f32 {
        self.astar.get_point_weight_scale(id)
    }

    /// Sets the weight scale of `id` (Godot `set_point_weight_scale`;
    /// missing ids and negative weights are rejected).
    pub fn set_point_weight_scale(&mut self, id: i64, weight_scale: f32) {
        self.astar.set_point_weight_scale(id, weight_scale);
    }

    /// Removes `id` and all of its segments (Godot `remove_point`;
    /// missing ids are ignored).
    pub fn remove_point(&mut self, id: i64) {
        self.astar.remove_point(id);
    }

    /// Returns `true` when `id` exists (Godot `has_point`).
    pub fn has_point(&self, id: i64) -> bool {
        self.astar.has_point(id)
    }

    /// Returns the ids `id` is linked to as a neighbor (Godot
    /// `get_point_connections`; missing ids yield an empty list).
    pub fn get_point_connections(&self, id: i64) -> Vec<i64> {
        self.astar.get_point_connections(id)
    }

    /// Returns all point ids (Godot `get_point_ids`).
    pub fn get_point_ids(&self) -> Vec<i64> {
        self.astar.get_point_ids()
    }

    /// Returns whether neighbor filtering is enabled (Godot
    /// `is_neighbor_filter_enabled`).
    pub fn is_neighbor_filter_enabled(&self) -> bool {
        self.astar.is_neighbor_filter_enabled()
    }

    /// Enables or disables neighbor filtering (Godot
    /// `set_neighbor_filter_enabled`).
    pub fn set_neighbor_filter_enabled(&mut self, enabled: bool) {
        self.astar.set_neighbor_filter_enabled(enabled);
    }

    /// Enables or disables the point (Godot `set_point_disabled`;
    /// missing ids are ignored).
    pub fn set_point_disabled(&mut self, id: i64, disabled: bool) {
        self.astar.set_point_disabled(id, disabled);
    }

    /// Returns `true` when the point exists and is disabled (Godot
    /// `is_point_disabled`).
    pub fn is_point_disabled(&self, id: i64) -> bool {
        self.astar.is_point_disabled(id)
    }

    /// Connects `id` and `with_id` (Godot `connect_points`); self
    /// connections and missing ids are rejected.
    pub fn connect_points(&mut self, id: i64, with_id: i64, bidirectional: bool) {
        self.astar.connect_points(id, with_id, bidirectional);
    }

    /// Removes the link between `id` and `with_id` (Godot
    /// `disconnect_points`); missing points or links are ignored.
    pub fn disconnect_points(&mut self, id: i64, with_id: i64, bidirectional: bool) {
        self.astar.disconnect_points(id, with_id, bidirectional);
    }

    /// Returns `true` when the link exists (Godot
    /// `are_points_connected`).
    pub fn are_points_connected(&self, id: i64, with_id: i64, bidirectional: bool) -> bool {
        self.astar.are_points_connected(id, with_id, bidirectional)
    }

    /// Returns the number of points (Godot `get_point_count`).
    pub fn get_point_count(&self) -> i64 {
        self.astar.get_point_count()
    }

    /// Returns the allocated element capacity of the point map (Godot
    /// `get_point_capacity`).
    pub fn get_point_capacity(&self) -> i64 {
        self.astar.get_point_capacity()
    }

    /// Reserves capacity for at least `num_nodes` points (Godot
    /// `reserve_space`; non-positive values are rejected).
    pub fn reserve_space(&mut self, num_nodes: i64) {
        self.astar.reserve_space(num_nodes);
    }

    /// Removes all points and segments (Godot `clear`).
    pub fn clear(&mut self) {
        self.astar.clear();
    }

    /// Returns the id of the point closest to `point` (Godot
    /// `get_closest_point`); ties keep the lowest id, missing points
    /// yield `-1`.
    pub fn get_closest_point(&self, point: Vector2, include_disabled: bool) -> i64 {
        self.astar
            .get_closest_point(Vector3::new(point.x, point.y, 0.0), include_disabled)
    }

    /// Returns the point on the closest enabled segment to `point`
    /// (Godot `get_closest_position_in_segment`).
    pub fn get_closest_position_in_segment(&self, point: Vector2) -> Vector2 {
        let p = self
            .astar
            .get_closest_position_in_segment(Vector3::new(point.x, point.y, 0.0));
        Vector2::new(p.x, p.y)
    }

    /// Returns the positions from `from_id` to `to_id` (Godot
    /// `get_point_path`); see [`AStar3D::get_point_path`].
    pub fn get_point_path(
        &mut self,
        from_id: i64,
        to_id: i64,
        allow_partial_path: bool,
    ) -> Vec<Vector2> {
        self.astar
            .get_id_path(from_id, to_id, allow_partial_path)
            .into_iter()
            .map(|id| {
                let p = self.astar.get_point_position(id);
                Vector2::new(p.x, p.y)
            })
            .collect()
    }

    /// Returns the point ids from `from_id` to `to_id` (Godot
    /// `get_id_path`); see [`AStar3D::get_id_path`].
    pub fn get_id_path(&mut self, from_id: i64, to_id: i64, allow_partial_path: bool) -> Vec<i64> {
        self.astar.get_id_path(from_id, to_id, allow_partial_path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3::new(x, y, z)
    }

    #[test]
    fn add_get_set_and_guards() {
        let mut a = AStar3D::new();
        assert_eq!(a.get_available_point_id(), 0);
        a.add_point(0, p(0.0, 0.0, 0.0), 1.0);
        a.add_point(3, p(1.0, 2.0, 3.0), 2.0);
        assert_eq!(a.get_available_point_id(), 1);
        // Negative id / weight rejected silently.
        a.add_point(-1, p(9.0, 9.0, 9.0), 1.0);
        a.add_point(4, p(9.0, 9.0, 9.0), -1.0);
        assert!(!a.has_point(-1));
        assert!(!a.has_point(4));
        // Re-adding updates position and weight only.
        a.add_point(3, p(4.0, 5.0, 6.0), 3.0);
        assert_eq!(a.get_point_position(3), p(4.0, 5.0, 6.0));
        assert_eq!(a.get_point_weight_scale(3), 3.0);
        a.set_point_position(3, p(7.0, 8.0, 9.0));
        assert_eq!(a.get_point_position(3), p(7.0, 8.0, 9.0));
        a.set_point_weight_scale(3, 0.5);
        assert_eq!(a.get_point_weight_scale(3), 0.5);
        // Missing ids: defaults, no panic.
        assert_eq!(a.get_point_position(42), Vector3::ZERO);
        assert_eq!(a.get_point_weight_scale(42), 0.0);
        a.set_point_position(42, p(1.0, 1.0, 1.0));
        a.set_point_weight_scale(42, 1.0);
        assert_eq!(a.get_point_count(), 2);
        let mut ids = a.get_point_ids();
        ids.sort_unstable();
        assert_eq!(ids, vec![0, 3]);
    }

    #[test]
    fn connect_disconnect_directions() {
        let mut a = AStar3D::new();
        for id in 0..3 {
            a.add_point(id, p(id as f32, 0.0, 0.0), 1.0);
        }
        // Self-connection and missing points rejected.
        a.connect_points(0, 0, true);
        a.connect_points(0, 99, true);
        assert!(!a.are_points_connected(0, 0, true));

        a.connect_points(0, 1, false);
        assert!(a.are_points_connected(0, 1, false));
        assert!(!a.are_points_connected(1, 0, false));
        // `bidirectional = true` only asks whether a link exists.
        assert!(a.are_points_connected(0, 1, true));
        assert_eq!(a.get_point_connections(0), vec![1]);
        assert_eq!(a.get_point_connections(1), Vec::<i64>::new());

        // Adding the reverse link upgrades the segment to
        // bidirectional and clears the unlinked bookkeeping.
        a.connect_points(1, 0, false);
        assert!(a.are_points_connected(0, 1, true));
        assert_eq!(a.get_point_connections(0), vec![1]);
        assert_eq!(a.get_point_connections(1), vec![0]);

        a.connect_points(1, 2, true);
        assert!(a.are_points_connected(1, 2, true));
        // Unidi disconnect of a bidirectional link keeps the reverse
        // direction (segment ctor of (1, 2) = FORWARD is stripped).
        a.disconnect_points(1, 2, false);
        assert!(a.are_points_connected(1, 2, true));
        assert!(!a.are_points_connected(1, 2, false));
        a.disconnect_points(1, 2, true);
        assert!(!a.are_points_connected(1, 2, true));
        // Disconnecting a missing link is a no-op.
        a.disconnect_points(1, 2, true);
        assert!(!a.are_points_connected(1, 2, true));
    }

    #[test]
    fn remove_point_clears_links_and_frees_id() {
        let mut a = AStar3D::new();
        for id in 0..3 {
            a.add_point(id, p(id as f32, 0.0, 0.0), 1.0);
        }
        a.connect_points(0, 1, true);
        a.connect_points(1, 2, false);
        a.remove_point(1);
        assert!(!a.has_point(1));
        assert_eq!(a.get_point_connections(0), Vec::<i64>::new());
        assert_eq!(a.get_point_connections(2), Vec::<i64>::new());
        assert!(!a.are_points_connected(0, 1, true));
        assert!(!a.are_points_connected(1, 2, false));
        // Freed id is handed out next.
        assert_eq!(a.get_available_point_id(), 1);
        a.remove_point(99); // missing → no-op
    }

    #[test]
    fn straight_path_and_positions() {
        let mut a = AStar3D::new();
        for (id, x) in [(0, 0.0), (1, 1.0), (2, 2.0), (3, 3.0)] {
            a.add_point(id, p(x, 0.0, 0.0), 1.0);
        }
        a.connect_points(0, 1, true);
        a.connect_points(1, 2, true);
        a.connect_points(2, 3, true);
        assert_eq!(a.get_id_path(0, 3, false), vec![0, 1, 2, 3]);
        assert_eq!(
            a.get_point_path(0, 3, false),
            vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, 0.0),
                p(2.0, 0.0, 0.0),
                p(3.0, 0.0, 0.0)
            ]
        );
        // No link between 0 and 2 directly.
        assert_eq!(a.get_id_path(0, 2, false), vec![0, 1, 2]);
        // Missing endpoint → empty.
        assert!(a.get_id_path(0, 42, false).is_empty());
        // begin == end → single id.
        assert_eq!(a.get_id_path(1, 1, false), vec![1]);
    }

    #[test]
    fn weighted_detour_beats_expensive_direct() {
        let mut a = AStar3D::new();
        a.add_point(0, p(0.0, 0.0, 0.0), 1.0);
        a.add_point(1, p(10.0, 0.0, 0.0), 1.0);
        a.add_point(2, p(5.0, 1.0, 0.0), 1.0);
        a.add_point(3, p(5.0, -2.0, 0.0), 1.0);
        a.connect_points(0, 1, true);
        a.connect_points(0, 2, true);
        a.connect_points(2, 1, true);
        a.connect_points(0, 3, true);
        a.connect_points(3, 1, true);
        // Edge cost = distance * TARGET weight: the direct 0→1 edge
        // (10 * 10) loses to the via-2 detour (≈5.1 + ≈5.1 * 10).
        a.set_point_weight_scale(1, 10.0);
        assert_eq!(a.get_id_path(0, 1, false), vec![0, 2, 1]);
        // Pricing the via-2 node out reroutes through 3.
        a.set_point_weight_scale(2, 100.0);
        assert_eq!(a.get_id_path(0, 1, false), vec![0, 3, 1]);
        // Weight 1 makes the direct edge (10) cheaper than any detour
        // (≈10.2).
        a.set_point_weight_scale(1, 1.0);
        assert_eq!(a.get_id_path(0, 1, false), vec![0, 1]);
    }

    #[test]
    fn disabled_points_and_closest() {
        let mut a = AStar3D::new();
        a.add_point(0, p(0.0, 0.0, 0.0), 1.0);
        a.add_point(1, p(1.0, 0.0, 0.0), 1.0);
        a.add_point(2, p(2.0, 0.0, 0.0), 1.0);
        a.connect_points(0, 1, true);
        a.connect_points(1, 2, true);
        a.set_point_disabled(1, true);
        assert!(a.is_point_disabled(1));
        assert!(!a.is_point_disabled(0));
        assert!(!a.is_point_disabled(99)); // missing → not disabled

        // Path must skip the disabled middle point.
        assert!(a.get_id_path(0, 2, false).is_empty());
        // Closest point honors the flag; ties keep the lowest id.
        assert_eq!(a.get_closest_point(p(1.4, 0.0, 0.0), false), 2);
        assert_eq!(a.get_closest_point(p(1.4, 0.0, 0.0), true), 1);
        assert_eq!(a.get_closest_point(p(0.0, 5.0, 0.0), true), 0);
        assert_eq!(a.get_closest_point(p(0.0, 5.0, 0.0), false), 0);
        assert_eq!(a.get_closest_point(p(9.0, 9.0, 9.0), true), 2);
        a.set_point_disabled(9, true); // missing → no-op
    }

    #[test]
    fn partial_path_ends_at_closest_reached() {
        let mut a = AStar3D::new();
        for (id, x) in [(0, 0.0), (1, 1.0), (2, 2.0), (3, 3.0)] {
            a.add_point(id, p(x, 0.0, 0.0), 1.0);
        }
        a.connect_points(0, 1, true);
        a.connect_points(1, 2, true);
        // 3 is isolated and disabled: full path fails, partial reaches 2.
        a.set_point_disabled(3, true);
        assert!(a.get_id_path(0, 3, false).is_empty());
        assert_eq!(a.get_id_path(0, 3, true), vec![0, 1, 2]);
        assert_eq!(
            a.get_point_path(0, 3, true),
            vec![p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(2.0, 0.0, 0.0)]
        );
    }

    #[test]
    fn closest_position_in_segment_and_capacity() {
        let mut a = AStar3D::new();
        a.add_point(0, p(0.0, 0.0, 0.0), 1.0);
        a.add_point(1, p(10.0, 0.0, 0.0), 1.0);
        a.add_point(2, p(0.0, 5.0, 0.0), 1.0);
        // No segments yet → ZERO.
        assert_eq!(
            a.get_closest_position_in_segment(p(1.0, 1.0, 0.0)),
            Vector3::ZERO
        );
        a.connect_points(0, 1, true);
        assert_eq!(
            a.get_closest_position_in_segment(p(4.0, 3.0, 0.0)),
            p(4.0, 0.0, 0.0)
        );
        // Beyond the segment ends → clamped to the endpoints.
        assert_eq!(
            a.get_closest_position_in_segment(p(-5.0, 1.0, 0.0)),
            p(0.0, 0.0, 0.0)
        );
        assert_eq!(
            a.get_closest_position_in_segment(p(15.0, 1.0, 0.0)),
            p(10.0, 0.0, 0.0)
        );
        // Disabled endpoints are skipped → no eligible segment.
        a.set_point_disabled(1, true);
        assert_eq!(
            a.get_closest_position_in_segment(p(5.0, 0.0, 0.0)),
            Vector3::ZERO
        );

        // Capacity / reserve / clear.
        a.reserve_space(64);
        assert!(a.get_point_capacity() >= 3);
        a.reserve_space(0); // rejected
        assert_eq!(a.get_point_count(), 3);
        a.clear();
        assert_eq!(a.get_point_count(), 0);
        assert_eq!(a.get_available_point_id(), 0);
        assert!(a.get_id_path(0, 1, false).is_empty());
    }

    #[test]
    fn astar2d_delegates() {
        let mut a = AStar2D::new();
        a.add_point(0, Vector2::new(0.0, 0.0), 1.0);
        a.add_point(1, Vector2::new(3.0, 4.0), 1.0);
        a.add_point(2, Vector2::new(6.0, 0.0), 1.0);
        a.connect_points(0, 1, true);
        a.connect_points(1, 2, true);
        assert_eq!(a.get_point_count(), 3);
        assert_eq!(a.get_point_position(1), Vector2::new(3.0, 4.0));
        assert_eq!(a.get_id_path(0, 2, false), vec![0, 1, 2]);
        assert_eq!(
            a.get_point_path(0, 2, false),
            vec![
                Vector2::new(0.0, 0.0),
                Vector2::new(3.0, 4.0),
                Vector2::new(6.0, 0.0)
            ]
        );
        assert_eq!(a.get_closest_point(Vector2::new(5.5, 0.0), false), 2);
        assert_eq!(
            a.get_closest_position_in_segment(Vector2::new(1.5, 2.0)),
            Vector2::new(1.5, 2.0)
        );
        a.set_point_disabled(1, true);
        assert!(a.is_point_disabled(1));
        assert!(a.get_id_path(0, 2, false).is_empty());
        assert_eq!(a.get_point_connections(0), vec![1]);
        a.remove_point(1);
        assert!(!a.has_point(1));
        a.clear();
        assert_eq!(a.get_point_count(), 0);
    }

    #[test]
    fn available_id_caches_scan() {
        // regression (CodeRabbit #4915157271): the free-id scan must
        // advance last_free_id (a_star.cpp:37-47) so repeated calls do
        // not rescan from zero.
        let mut a = AStar3D::new();
        for id in 0..10 {
            a.add_point(id, Vector3::new(id as f32, 0.0, 0.0), 1.0);
        }
        assert_eq!(a.get_available_point_id(), 10);
        a.add_point(10, Vector3::new(10.0, 0.0, 0.0), 1.0);
        assert_eq!(a.get_available_point_id(), 11);
        // Removing the tail id re-offers it (remove sets last_free_id).
        a.remove_point(10);
        assert_eq!(a.get_available_point_id(), 10);
        // Second call is stable.
        assert_eq!(a.get_available_point_id(), 10);
    }
}
