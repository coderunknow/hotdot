//! `AABB` — port of Godot `core/math/aabb.h`.
//!
//! Edge semantics follow the upstream raw formulas: `intersects` is a
//! strict-overlap test (edge-touching does not count, negative sizes are
//! NOT implicitly empty), `intersects_inclusive` counts touching, and
//! `has_point` is closed `[min, max]` (max inclusive — unlike `Rect2`).
//! Segment/ray edge cases are pending differential validation (matrix
//! row 3).
use crate::plane::Plane;
use crate::vector3::Vector3;

/// Axis-aligned 3D bounding box (Godot `AABB`): position + size.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AABB {
    /// Minimum corner of the box (when `size` is non-negative).
    pub position: Vector3,
    /// Box size; negative components allowed (Godot semantics).
    pub size: Vector3,
}

impl AABB {
    /// Creates an AABB from `position` and `size`.
    #[inline]
    pub const fn new(position: Vector3, size: Vector3) -> Self {
        Self { position, size }
    }

    /// Returns the AABB with non-negative size per axis
    /// (Godot `AABB.abs`).
    #[inline]
    pub fn abs(self) -> Self {
        let mut r = self;
        if r.size.x < 0.0 {
            r.position.x += r.size.x;
            r.size.x = -r.size.x;
        }
        if r.size.y < 0.0 {
            r.position.y += r.size.y;
            r.size.y = -r.size.y;
        }
        if r.size.z < 0.0 {
            r.position.z += r.size.z;
            r.size.z = -r.size.z;
        }
        r
    }

    /// Returns the center of the box (`position + size / 2`).
    #[inline]
    pub fn get_center(self) -> Vector3 {
        self.position + self.size / 2.0
    }

    /// Returns the ending corner (`position + size`).
    #[inline]
    pub fn get_end(self) -> Vector3 {
        self.position + self.size
    }

    /// Resizes the box so that the ending corner is `end`
    /// (Godot `AABB.set_end`).
    #[inline]
    pub fn set_end(self, end: Vector3) -> Self {
        Self {
            position: self.position,
            size: end - self.position,
        }
    }

    /// Returns the box volume (`size.x * size.y * size.z`, signed — matches
    /// Godot's raw product).
    #[inline]
    pub fn get_volume(self) -> f32 {
        self.size.x * self.size.y * self.size.z
    }

    /// Returns the surface area (`2 * (xy + xz + yz)` products, matching
    /// Godot's raw formula).
    #[inline]
    pub fn get_surface_area(self) -> f32 {
        2.0 * (self.size.x * self.size.y + self.size.x * self.size.z + self.size.y * self.size.z)
    }

    /// Returns `true` if `point` is inside the box: closed `[min, max]`
    /// per axis — the max faces are INCLUDED (Godot `AABB.has_point`;
    /// unlike `Rect2`'s half-open interval). A negative size yields an
    /// empty interval, so no point is contained.
    #[inline]
    pub fn has_point(self, point: Vector3) -> bool {
        if point.x < self.position.x {
            return false;
        }
        if point.y < self.position.y {
            return false;
        }
        if point.z < self.position.z {
            return false;
        }
        if point.x > self.position.x + self.size.x {
            return false;
        }
        if point.y > self.position.y + self.size.y {
            return false;
        }
        if point.z > self.position.z + self.size.z {
            return false;
        }
        true
    }

    /// Returns `true` if this box and `other` overlap on every axis
    /// (strict: edge-touching is **not** an intersection; no implicit
    /// empty-size guard — Godot `AABB.intersects`).
    #[inline]
    pub fn intersects(self, other: Self) -> bool {
        if self.position.x >= other.position.x + other.size.x {
            return false;
        }
        if self.position.x + self.size.x <= other.position.x {
            return false;
        }
        if self.position.y >= other.position.y + other.size.y {
            return false;
        }
        if self.position.y + self.size.y <= other.position.y {
            return false;
        }
        if self.position.z >= other.position.z + other.size.z {
            return false;
        }
        if self.position.z + self.size.z <= other.position.z {
            return false;
        }
        true
    }

    /// Like [`intersects`](Self::intersects) but edge/face-touching counts
    /// as an intersection (Godot `AABB.intersects_inclusive`).
    #[inline]
    pub fn intersects_inclusive(self, other: Self) -> bool {
        if self.position.x > other.position.x + other.size.x {
            return false;
        }
        if self.position.x + self.size.x < other.position.x {
            return false;
        }
        if self.position.y > other.position.y + other.size.y {
            return false;
        }
        if self.position.y + self.size.y < other.position.y {
            return false;
        }
        if self.position.z > other.position.z + other.size.z {
            return false;
        }
        if self.position.z + self.size.z < other.position.z {
            return false;
        }
        true
    }

    /// Returns `true` if `other` is fully inside this box
    /// (Godot `AABB.encloses`).
    #[inline]
    pub fn encloses(self, other: Self) -> bool {
        other.position.x >= self.position.x
            && other.position.y >= self.position.y
            && other.position.z >= self.position.z
            && other.position.x + other.size.x <= self.position.x + self.size.x
            && other.position.y + other.size.y <= self.position.y + self.size.y
            && other.position.z + other.size.z <= self.position.z + self.size.z
    }

    /// Returns the overlapping region, or a zero-size AABB at the origin
    /// if the boxes do not intersect (Godot `AABB.intersection` returns
    /// `AABB()`).
    #[inline]
    pub fn intersection(self, other: Self) -> Self {
        let src_min = self.position;
        let src_max = self.position + self.size;
        let dst_min = other.position;
        let dst_max = other.position + other.size;

        let mut min = Vector3::ZERO;
        let mut max = Vector3::ZERO;

        if src_min.x > dst_max.x || src_max.x < dst_min.x {
            return Self::default();
        } else {
            min.x = if src_min.x > dst_min.x {
                src_min.x
            } else {
                dst_min.x
            };
            max.x = if src_max.x < dst_max.x {
                src_max.x
            } else {
                dst_max.x
            };
        }

        if src_min.y > dst_max.y || src_max.y < dst_min.y {
            return Self::default();
        } else {
            min.y = if src_min.y > dst_min.y {
                src_min.y
            } else {
                dst_min.y
            };
            max.y = if src_max.y < dst_max.y {
                src_max.y
            } else {
                dst_max.y
            };
        }

        if src_min.z > dst_max.z || src_max.z < dst_min.z {
            return Self::default();
        } else {
            min.z = if src_min.z > dst_min.z {
                src_min.z
            } else {
                dst_min.z
            };
            max.z = if src_max.z < dst_max.z {
                src_max.z
            } else {
                dst_max.z
            };
        }

        Self::new(min, max - min)
    }

    /// Returns the smallest box containing both boxes
    /// (Godot `AABB.merge`).
    #[inline]
    pub fn merge(self, other: Self) -> Self {
        let min = self.position.min(other.position);
        let max = (self.position + self.size).max(other.position + other.size);
        Self::new(min, max - min)
    }

    /// Returns `true` if this box overlaps `plane`
    /// (Godot `AABB.intersects_plane`; touching counts as intersecting).
    #[inline]
    pub fn intersects_plane(self, plane: Plane) -> bool {
        // Equivalent to testing whether the signed distances of the eight
        // corners straddle zero; computed from center + projected extents.
        let center = self.get_center();
        let half = self.size / 2.0;
        let projected = plane.normal.x.abs() * half.x
            + plane.normal.y.abs() * half.y
            + plane.normal.z.abs() * half.z;
        let dist = plane.normal.dot(center) - plane.d;
        dist <= projected && dist >= -projected
    }

    /// Slab-method segment intersection; `Some((position, normal))`
    /// carries both upstream out-params `r_intersection_point`/
    /// `r_normal` (Godot `AABB.intersects_segment`).
    pub fn intersects_segment(self, from: Vector3, to: Vector3) -> Option<(Vector3, Vector3)> {
        let mut min_t = 0.0f32;
        let mut max_t = 1.0f32;
        let mut axis = 0usize;
        let mut sign = 0.0f32;

        for i in 0..3 {
            let seg_from = from[i];
            let seg_to = to[i];
            let box_begin = self.position[i];
            let box_end = box_begin + self.size[i];
            let (cmin, cmax, csign);

            if seg_from < seg_to {
                if seg_from > box_end || seg_to < box_begin {
                    return None;
                }
                let length = seg_to - seg_from;
                cmin = if seg_from < box_begin {
                    (box_begin - seg_from) / length
                } else {
                    0.0
                };
                cmax = if seg_to > box_end {
                    (box_end - seg_from) / length
                } else {
                    1.0
                };
                csign = -1.0;
            } else {
                if seg_to > box_end || seg_from < box_begin {
                    return None;
                }
                let length = seg_to - seg_from;
                cmin = if seg_from > box_end {
                    (box_end - seg_from) / length
                } else {
                    0.0
                };
                cmax = if seg_to < box_begin {
                    (box_begin - seg_from) / length
                } else {
                    1.0
                };
                csign = 1.0;
            }

            if cmin > min_t {
                min_t = cmin;
                axis = i;
                sign = csign;
            }
            if cmax < max_t {
                max_t = cmax;
            }
            if max_t < min_t {
                return None;
            }
        }

        let rel = to - from;
        let mut normal = Vector3::ZERO;
        if axis == 0 {
            normal.x = sign;
        } else if axis == 1 {
            normal.y = sign;
        } else {
            normal.z = sign;
        }
        Some((from + rel * min_t, normal))
    }

    /// Returns the corner of the box farthest along `direction`
    /// (Godot `AABB.get_support`).
    #[inline]
    pub fn get_support(self, direction: Vector3) -> Vector3 {
        let mut support = self.position;
        if direction.x > 0.0 {
            support.x += self.size.x;
        }
        if direction.y > 0.0 {
            support.y += self.size.y;
        }
        if direction.z > 0.0 {
            support.z += self.size.z;
        }
        support
    }

    /// Returns a copy grown by `amount` on all sides
    /// (Godot `AABB.grow`).
    #[inline]
    pub fn grow(self, amount: f32) -> Self {
        Self::new(
            self.position - Vector3::new(amount, amount, amount),
            self.size + Vector3::new(amount * 2.0, amount * 2.0, amount * 2.0),
        )
    }

    /// Expands the box to contain `point` if necessary (Godot
    /// `AABB.expand_to`). Upstream's negative-size `MATH_CHECKS`
    /// warning is skipped in release builds and here.
    pub fn expand_to(&mut self, point: Vector3) {
        let begin = self.position;
        let end = self.position + self.size;

        let begin = Vector3::new(
            if point.x < begin.x { point.x } else { begin.x },
            if point.y < begin.y { point.y } else { begin.y },
            if point.z < begin.z { point.z } else { begin.z },
        );
        let end = Vector3::new(
            if point.x > end.x { point.x } else { end.x },
            if point.y > end.y { point.y } else { end.y },
            if point.z > end.z { point.z } else { end.z },
        );

        self.position = begin;
        self.size = end - begin;
    }

    /// Returns a copy grown to contain `point` (Godot `AABB.expand`).
    #[inline]
    pub fn expand(self, point: Vector3) -> Self {
        let mut aabb = self;
        aabb.expand_to(point);
        aabb
    }

    /// Grows this box in place by `amount` on every side (Godot
    /// `AABB.grow_by`).
    #[inline]
    pub fn grow_by(&mut self, amount: f32) {
        self.position.x -= amount;
        self.position.y -= amount;
        self.position.z -= amount;
        self.size.x += 2.0 * amount;
        self.size.y += 2.0 * amount;
        self.size.z += 2.0 * amount;
    }

    /// Merges `other` into this box in place (Godot `AABB.merge_with`).
    pub fn merge_with(&mut self, other: Self) {
        let beg_1 = self.position;
        let beg_2 = other.position;
        let end_1 = self.size + beg_1;
        let end_2 = other.size + beg_2;

        let min = beg_1.min(beg_2);
        let max = end_1.max(end_2);

        self.position = min;
        self.size = max - min;
    }

    /// `true` when all three size components are positive (Godot
    /// `AABB.has_volume`).
    #[inline]
    pub fn has_volume(self) -> bool {
        self.size.x > 0.0 && self.size.y > 0.0 && self.size.z > 0.0
    }

    /// `true` when any size component is positive (Godot
    /// `AABB.has_surface`).
    #[inline]
    pub fn has_surface(self) -> bool {
        self.size.x > 0.0 || self.size.y > 0.0 || self.size.z > 0.0
    }

    /// Sets the position in place (Godot `AABB.set_position`).
    #[inline]
    pub fn set_position(&mut self, position: Vector3) {
        self.position = position;
    }

    /// Sets the size in place (Godot `AABB.set_size`).
    #[inline]
    pub fn set_size(&mut self, size: Vector3) {
        self.size = size;
    }

    /// `true` when position and size are approximately equal (Godot
    /// `AABB.is_equal_approx`).
    #[inline]
    pub fn is_equal_approx(self, other: Self) -> bool {
        self.position.is_equal_approx(other.position) && self.size.is_equal_approx(other.size)
    }

    /// `true` when position and size match bit-exactly (Godot
    /// `AABB.is_same`).
    #[inline]
    pub fn is_same(self, other: Self) -> bool {
        self.position.is_same(other.position) && self.size.is_same(other.size)
    }

    /// `true` when all components are finite (Godot `AABB.is_finite`).
    #[inline]
    pub fn is_finite(self) -> bool {
        self.position.is_finite() && self.size.is_finite()
    }

    /// Euclidean distance from `point` to the box: `0` inside, otherwise
    /// the length of the clamped per-axis overflow (Godot
    /// `AABB.distance_to`).
    #[inline]
    pub fn distance_to(self, point: Vector3) -> f32 {
        (self.position - point)
            .max(Vector3::ZERO)
            .max(point - (self.position + self.size))
            .length()
    }

    /// Unit vector of the longest size axis (Godot `AABB.get_longest_axis`).
    pub fn get_longest_axis(self) -> Vector3 {
        let mut axis = Vector3::new(1.0, 0.0, 0.0);
        let mut max_size = self.size.x;

        if self.size.y > max_size {
            axis = Vector3::new(0.0, 1.0, 0.0);
            max_size = self.size.y;
        }

        if self.size.z > max_size {
            axis = Vector3::new(0.0, 0.0, 1.0);
        }

        axis
    }

    /// Index of the longest size axis: `0 = x`, `1 = y`, `2 = z` (Godot
    /// `AABB.get_longest_axis_index`).
    pub fn get_longest_axis_index(self) -> usize {
        let mut axis = 0usize;
        let mut max_size = self.size.x;

        if self.size.y > max_size {
            axis = 1;
            max_size = self.size.y;
        }

        if self.size.z > max_size {
            axis = 2;
        }

        axis
    }

    /// Length of the longest size axis (Godot `AABB.get_longest_axis_size`).
    #[inline]
    pub fn get_longest_axis_size(self) -> f32 {
        self.size.x.max(self.size.y).max(self.size.z)
    }

    /// Unit vector of the shortest size axis (Godot
    /// `AABB.get_shortest_axis`).
    pub fn get_shortest_axis(self) -> Vector3 {
        let mut axis = Vector3::new(1.0, 0.0, 0.0);
        let mut min_size = self.size.x;

        if self.size.y < min_size {
            axis = Vector3::new(0.0, 1.0, 0.0);
            min_size = self.size.y;
        }

        if self.size.z < min_size {
            axis = Vector3::new(0.0, 0.0, 1.0);
        }

        axis
    }

    /// Index of the shortest size axis: `0 = x`, `1 = y`, `2 = z` (Godot
    /// `AABB.get_shortest_axis_index`).
    pub fn get_shortest_axis_index(self) -> usize {
        let mut axis = 0usize;
        let mut min_size = self.size.x;

        if self.size.y < min_size {
            axis = 1;
            min_size = self.size.y;
        }

        if self.size.z < min_size {
            axis = 2;
        }

        axis
    }

    /// Length of the shortest size axis (Godot
    /// `AABB.get_shortest_axis_size`).
    #[inline]
    pub fn get_shortest_axis_size(self) -> f32 {
        self.size.x.min(self.size.y).min(self.size.z)
    }

    /// Endpoints of edge `edge` (0..=11, Godot `AABB.get_edge`); `None`
    /// for an out-of-range index (silent `ERR_FAIL_INDEX` early-return).
    pub fn get_edge(self, edge: usize) -> Option<(Vector3, Vector3)> {
        let p = self.position;
        let s = self.size;
        let e = match edge {
            0 => (
                Vector3::new(p.x + s.x, p.y, p.z),
                Vector3::new(p.x, p.y, p.z),
            ),
            1 => (
                Vector3::new(p.x + s.x, p.y, p.z + s.z),
                Vector3::new(p.x + s.x, p.y, p.z),
            ),
            2 => (
                Vector3::new(p.x, p.y, p.z + s.z),
                Vector3::new(p.x + s.x, p.y, p.z + s.z),
            ),
            3 => (
                Vector3::new(p.x, p.y, p.z),
                Vector3::new(p.x, p.y, p.z + s.z),
            ),
            4 => (
                Vector3::new(p.x, p.y + s.y, p.z),
                Vector3::new(p.x + s.x, p.y + s.y, p.z),
            ),
            5 => (
                Vector3::new(p.x + s.x, p.y + s.y, p.z),
                Vector3::new(p.x + s.x, p.y + s.y, p.z + s.z),
            ),
            6 => (
                Vector3::new(p.x + s.x, p.y + s.y, p.z + s.z),
                Vector3::new(p.x, p.y + s.y, p.z + s.z),
            ),
            7 => (
                Vector3::new(p.x, p.y + s.y, p.z + s.z),
                Vector3::new(p.x, p.y + s.y, p.z),
            ),
            8 => (
                Vector3::new(p.x, p.y, p.z + s.z),
                Vector3::new(p.x, p.y + s.y, p.z + s.z),
            ),
            9 => (
                Vector3::new(p.x, p.y, p.z),
                Vector3::new(p.x, p.y + s.y, p.z),
            ),
            10 => (
                Vector3::new(p.x + s.x, p.y, p.z),
                Vector3::new(p.x + s.x, p.y + s.y, p.z),
            ),
            11 => (
                Vector3::new(p.x + s.x, p.y, p.z + s.z),
                Vector3::new(p.x + s.x, p.y + s.y, p.z + s.z),
            ),
            _ => return None,
        };
        Some(e)
    }

    /// Corner `point` of the box, `0..=7` (Godot `AABB.get_endpoint`);
    /// out-of-range indices return the zero vector (silent
    /// `ERR_FAIL_V` early-return).
    pub fn get_endpoint(self, point: usize) -> Vector3 {
        let p = self.position;
        let s = self.size;
        match point {
            0 => Vector3::new(p.x, p.y, p.z),
            1 => Vector3::new(p.x, p.y, p.z + s.z),
            2 => Vector3::new(p.x, p.y + s.y, p.z),
            3 => Vector3::new(p.x, p.y + s.y, p.z + s.z),
            4 => Vector3::new(p.x + s.x, p.y, p.z),
            5 => Vector3::new(p.x + s.x, p.y, p.z + s.z),
            6 => Vector3::new(p.x + s.x, p.y + s.y, p.z),
            7 => Vector3::new(p.x + s.x, p.y + s.y, p.z + s.z),
            _ => Vector3::ZERO,
        }
    }

    /// Interval `[min, max]` of this box projected onto `plane`'s normal
    /// (Godot `AABB.project_range_in_plane`; upstream out-params become
    /// the tuple).
    pub fn project_range_in_plane(self, plane: Plane) -> (f32, f32) {
        let half_extents = self.size / 2.0;
        let center = Vector3::new(
            self.position.x + half_extents.x,
            self.position.y + half_extents.y,
            self.position.z + half_extents.z,
        );

        let length = plane.normal.abs().dot(half_extents);
        let distance = plane.distance_to(center);
        (distance - length, distance + length)
    }

    /// Quantizes position and size to multiples of `unit` in place (Godot
    /// `AABB.quantize`).
    pub fn quantize(&mut self, unit: f32) {
        self.size += self.position;

        self.position.x -= crate::math::fposmodp(self.position.x, unit);
        self.position.y -= crate::math::fposmodp(self.position.y, unit);
        self.position.z -= crate::math::fposmodp(self.position.z, unit);

        self.size.x -= crate::math::fposmodp(self.size.x, unit);
        self.size.y -= crate::math::fposmodp(self.size.y, unit);
        self.size.z -= crate::math::fposmodp(self.size.z, unit);

        self.size.x += unit;
        self.size.y += unit;
        self.size.z += unit;

        self.size -= self.position;
    }

    /// Returns a quantized copy (Godot `AABB.quantized`).
    #[inline]
    pub fn quantized(self, unit: f32) -> Self {
        let mut aabb = self;
        aabb.quantize(unit);
        aabb
    }

    /// Smith's ray/AABB test over the parametric range `[t0, t1]` (Godot
    /// `AABB.smits_intersect_ray`).
    pub fn smits_intersect_ray(self, from: Vector3, dir: Vector3, t0: f32, t1: f32) -> bool {
        let divx = 1.0 / dir.x;
        let divy = 1.0 / dir.y;
        let divz = 1.0 / dir.z;

        let upbound = self.position + self.size;
        let (mut tmin, mut tmax);
        let (tymin, tymax);
        let (tzmin, tzmax);

        if dir.x >= 0.0 {
            tmin = (self.position.x - from.x) * divx;
            tmax = (upbound.x - from.x) * divx;
        } else {
            tmin = (upbound.x - from.x) * divx;
            tmax = (self.position.x - from.x) * divx;
        }
        if dir.y >= 0.0 {
            tymin = (self.position.y - from.y) * divy;
            tymax = (upbound.y - from.y) * divy;
        } else {
            tymin = (upbound.y - from.y) * divy;
            tymax = (self.position.y - from.y) * divy;
        }
        if tmin > tymax || tymin > tmax {
            return false;
        }
        if tymin > tmin {
            tmin = tymin;
        }
        if tymax < tmax {
            tmax = tymax;
        }
        if dir.z >= 0.0 {
            tzmin = (self.position.z - from.z) * divz;
            tzmax = (upbound.z - from.z) * divz;
        } else {
            tzmin = (upbound.z - from.z) * divz;
            tzmax = (self.position.z - from.z) * divz;
        }
        if tmin > tzmax || tzmin > tmax {
            return false;
        }
        if tzmin > tmin {
            tmin = tzmin;
        }
        if tzmax < tmax {
            tmax = tzmax;
        }
        tmin < t1 && tmax > t0
    }

    /// Ray/AABB intersection (Godot `AABB.intersects_ray`).
    #[inline]
    pub fn intersects_ray(self, from: Vector3, dir: Vector3) -> bool {
        self.find_intersects_ray(from, dir).is_some()
    }

    /// Full ray/AABB intersection; `Some((inside, position, normal))`
    /// carries the upstream out-params `r_inside`/`r_intersection_point`/
    /// `r_normal` (Godot `AABB.find_intersects_ray`).
    ///
    /// When the ray starts inside the box the returned position is the
    /// BACKTRACKED entry point behind the origin — callers wanting the
    /// origin itself must check `inside` (upstream contract).
    pub fn find_intersects_ray(
        self,
        from: Vector3,
        dir: Vector3,
    ) -> Option<(bool, Vector3, Vector3)> {
        let end = self.position + self.size;
        let mut tmin = -1e20f32;
        let mut tmax = 1e20f32;
        let mut axis = 0usize;

        for i in 0..3 {
            if dir[i] == 0.0 {
                if from[i] < self.position[i] || from[i] > end[i] {
                    return None;
                }
            } else {
                // Ray not parallel to planes in this direction.
                let mut t1 = (self.position[i] - from[i]) / dir[i];
                let mut t2 = (end[i] - from[i]) / dir[i];

                if t1 > t2 {
                    core::mem::swap(&mut t1, &mut t2);
                }
                if t1 >= tmin {
                    tmin = t1;
                    axis = i;
                }
                if t2 < tmax {
                    if t2 < 0.0 {
                        return None;
                    }
                    tmax = t2;
                }
                if tmin > tmax {
                    return None;
                }
            }
        }

        // Did the ray start from inside the box?
        let inside = tmin < 0.0;

        let mut hit = from + dir * tmin;
        // Prevent float error by making sure the point is exactly on the
        // AABB border on the relevant axis.
        if dir[axis] >= 0.0 {
            hit[axis] = self.position[axis];
        } else {
            hit[axis] = end[axis];
        }
        let mut normal = Vector3::ZERO;
        normal[axis] = if dir[axis] >= 0.0 { -1.0 } else { 1.0 };

        Some((inside, hit, normal))
    }

    /// `true` when the convex volume described by `planes` and `points`
    /// overlaps this box (Godot `AABB.intersects_convex_shape`).
    pub fn intersects_convex_shape(self, planes: &[Plane], points: &[Vector3]) -> bool {
        let half_extents = self.size / 2.0;
        let ofs = self.position + half_extents;

        for p in planes {
            let point = Vector3::new(
                if p.normal.x > 0.0 {
                    -half_extents.x
                } else {
                    half_extents.x
                },
                if p.normal.y > 0.0 {
                    -half_extents.y
                } else {
                    half_extents.y
                },
                if p.normal.z > 0.0 {
                    -half_extents.z
                } else {
                    half_extents.z
                },
            ) + ofs;
            if p.is_point_over(point) {
                return false;
            }
        }

        // Make sure all points in the shape aren't fully separated from
        // the AABB on each axis.
        let mut bad_point_counts_positive = [0usize; 3];
        let mut bad_point_counts_negative = [0usize; 3];

        for k in 0..3 {
            for pt in points {
                let c = pt[k];
                if c > ofs[k] + half_extents[k] {
                    bad_point_counts_positive[k] += 1;
                }
                if c < ofs[k] - half_extents[k] {
                    bad_point_counts_negative[k] += 1;
                }
            }

            if bad_point_counts_negative[k] == points.len() {
                return false;
            }
            if bad_point_counts_positive[k] == points.len() {
                return false;
            }
        }

        true
    }

    /// `true` when this box lies inside the convex volume described by
    /// `planes` (Godot `AABB.inside_convex_shape`).
    pub fn inside_convex_shape(self, planes: &[Plane]) -> bool {
        let half_extents = self.size / 2.0;
        let ofs = self.position + half_extents;

        for p in planes {
            let point = Vector3::new(
                if p.normal.x < 0.0 {
                    -half_extents.x
                } else {
                    half_extents.x
                },
                if p.normal.y < 0.0 {
                    -half_extents.y
                } else {
                    half_extents.y
                },
                if p.normal.z < 0.0 {
                    -half_extents.z
                } else {
                    half_extents.z
                },
            ) + ofs;
            if p.is_point_over(point) {
                return false;
            }
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plane::Plane;

    const EPS: f32 = 1e-6;

    fn assert_v3_eq(actual: Vector3, expected: Vector3) {
        assert!((actual.x - expected.x).abs() <= EPS, "{actual:?}");
        assert!((actual.y - expected.y).abs() <= EPS, "{actual:?}");
        assert!((actual.z - expected.z).abs() <= EPS, "{actual:?}");
    }

    #[test]
    fn constructors_center_volume() {
        let b = AABB::new(Vector3::new(1.0, 2.0, 3.0), Vector3::new(4.0, 5.0, 6.0));
        assert_eq!(b.position, Vector3::new(1.0, 2.0, 3.0));
        assert_eq!(b.size, Vector3::new(4.0, 5.0, 6.0));
        assert_eq!(AABB::default(), AABB::new(Vector3::ZERO, Vector3::ZERO));
        assert_v3_eq(b.get_center(), Vector3::new(3.0, 4.5, 6.0));
        assert_v3_eq(b.get_end(), Vector3::new(5.0, 7.0, 9.0));
        let e = b.set_end(Vector3::new(10.0, 10.0, 10.0));
        assert_eq!(e.size, Vector3::new(9.0, 8.0, 7.0));
        assert!((b.get_volume() - 120.0).abs() <= EPS);
        // 2*(4*5 + 4*6 + 5*6) = 2*(20+24+30) = 148
        assert!((b.get_surface_area() - 148.0).abs() <= EPS);
    }

    #[test]
    fn has_point_closed_and_negative() {
        let b = AABB::new(Vector3::ZERO, Vector3::new(10.0, 10.0, 10.0));
        assert!(b.has_point(Vector3::ZERO));
        assert!(b.has_point(Vector3::new(9.999, 5.0, 5.0)));
        // Regression: upstream is CLOSED — the max faces are included
        // (Rect2 uses `>=`/half-open; AABB uses `>`/closed).
        assert!(b.has_point(Vector3::new(10.0, 5.0, 5.0)));
        assert!(!b.has_point(Vector3::new(10.1, 5.0, 5.0)));
        assert!(!b.has_point(Vector3::new(-0.1, 5.0, 5.0)));
        // Negative size → empty interval.
        let n = AABB::new(
            Vector3::new(10.0, 10.0, 10.0),
            Vector3::new(-10.0, -10.0, -10.0),
        );
        assert!(!n.has_point(Vector3::new(5.0, 5.0, 5.0)));
        assert_eq!(
            n.abs(),
            AABB::new(Vector3::ZERO, Vector3::new(10.0, 10.0, 10.0))
        );
        // Degenerate point-box contains exactly its corner (closed).
        let z = AABB::new(Vector3::ONE, Vector3::ZERO);
        assert!(z.has_point(Vector3::ONE));
        assert!(!z.has_point(Vector3::new(1.1, 1.0, 1.0)));
    }

    #[test]
    fn intersects_strict_and_empty_guard() {
        let a = AABB::new(Vector3::ZERO, Vector3::new(10.0, 10.0, 10.0));
        let overlap = AABB::new(Vector3::new(5.0, 5.0, 5.0), Vector3::new(10.0, 10.0, 10.0));
        let touching = AABB::new(Vector3::new(10.0, 0.0, 0.0), Vector3::new(5.0, 5.0, 5.0));
        assert!(a.intersects(overlap));
        assert!(overlap.intersects(a));
        assert!(!a.intersects(touching));
        // Negative-size box never separates into an overlap (raw
        // comparisons; no invented empty guard).
        let neg = AABB::new(Vector3::ZERO, Vector3::new(-1.0, -1.0, -1.0));
        assert!(!a.intersects(neg));
        assert!(!neg.intersects(a));
        assert!(!neg.intersects(neg));
        let z = AABB::new(Vector3::ONE, Vector3::ZERO);
        // A zero-size box strictly inside another intersects: raw
        // comparisons only exclude edge-touching and separation.
        assert!(a.intersects(z));
    }

    #[test]
    fn intersection_merge_encloses() {
        let a = AABB::new(Vector3::ZERO, Vector3::new(10.0, 10.0, 10.0));
        let b = AABB::new(Vector3::new(5.0, 5.0, 5.0), Vector3::new(10.0, 10.0, 10.0));
        let i = a.intersection(b);
        assert_eq!(
            i,
            AABB::new(Vector3::new(5.0, 5.0, 5.0), Vector3::new(5.0, 5.0, 5.0))
        );
        let far = AABB::new(Vector3::new(100.0, 0.0, 0.0), Vector3::ONE);
        assert_eq!(a.intersection(far), AABB::default());
        let m = a.merge(b);
        assert_eq!(m, AABB::new(Vector3::ZERO, Vector3::new(15.0, 15.0, 15.0)));
        assert!(a.encloses(AABB::new(Vector3::ONE, Vector3::new(2.0, 2.0, 2.0))));
        assert!(!a.encloses(b));
        assert!(a.encloses(a));
    }

    #[test]
    fn plane_and_segment_intersection() {
        let b = AABB::new(Vector3::new(-1.0, -1.0, -1.0), Vector3::new(2.0, 2.0, 2.0));
        // XY plane through origin (normal +Z): box straddles it.
        let p = Plane::from_normal_point(Vector3::BACK, Vector3::ZERO);
        assert!(b.intersects_plane(p));
        // Plane far above the box.
        let far = Plane::from_normal_point(Vector3::UP, Vector3::new(0.0, 10.0, 0.0));
        assert!(!b.intersects_plane(far));
        // Segment through the box: entry point + entry-face normal.
        let (pos, normal) = b
            .intersects_segment(Vector3::new(-5.0, 0.0, 0.0), Vector3::new(5.0, 0.0, 0.0))
            .expect("segment crosses");
        assert_v3_eq(pos, Vector3::new(-1.0, 0.0, 0.0));
        assert_v3_eq(normal, Vector3::new(-1.0, 0.0, 0.0));
        // Segment missing the box.
        assert!(b
            .intersects_segment(Vector3::new(-5.0, 5.0, 0.0), Vector3::new(5.0, 5.0, 0.0))
            .is_none());
        // Degenerate segment (point) inside / outside.
        assert!(b.intersects_segment(Vector3::ZERO, Vector3::ZERO).is_some());
        assert!(b
            .intersects_segment(Vector3::new(5.0, 5.0, 5.0), Vector3::new(5.0, 5.0, 5.0))
            .is_none());
    }

    #[test]
    fn support_and_grow() {
        let b = AABB::new(Vector3::new(1.0, 2.0, 3.0), Vector3::new(4.0, 5.0, 6.0));
        assert_eq!(b.get_support(Vector3::ONE), Vector3::new(5.0, 7.0, 9.0));
        assert_eq!(b.get_support(-Vector3::ONE), Vector3::new(1.0, 2.0, 3.0));
        assert_eq!(b.get_support(Vector3::RIGHT), Vector3::new(5.0, 2.0, 3.0));
        let g = b.grow(1.0);
        assert_eq!(
            g,
            AABB::new(Vector3::new(0.0, 1.0, 2.0), Vector3::new(6.0, 7.0, 8.0))
        );
        // grow_by mutates in place with the same math.
        let mut gb = b;
        gb.grow_by(1.0);
        assert_eq!(gb, g);
        // expand returns a copy containing the point (upstream expand).
        let e = b.expand(Vector3::new(10.0, 0.0, 0.0));
        assert_eq!(
            e,
            AABB::new(Vector3::new(1.0, 0.0, 0.0), Vector3::new(9.0, 7.0, 9.0))
        );
    }

    #[test]
    fn inclusive_distance_axes_and_predicates() {
        let a = AABB::new(Vector3::ZERO, Vector3::new(10.0, 10.0, 10.0));
        let touching = AABB::new(Vector3::new(10.0, 0.0, 0.0), Vector3::new(5.0, 5.0, 5.0));
        let overlap = AABB::new(Vector3::new(5.0, 5.0, 5.0), Vector3::new(10.0, 10.0, 10.0));
        // Touching counts only for the inclusive variant.
        assert!(!a.intersects(touching));
        assert!(a.intersects_inclusive(touching));
        assert!(a.intersects_inclusive(overlap));
        // distance_to is euclidean (unlike Rect2's per-axis min).
        assert_eq!(a.distance_to(Vector3::new(5.0, 5.0, 5.0)), 0.0);
        assert_eq!(a.distance_to(Vector3::new(15.0, 5.0, 5.0)), 5.0);
        assert!((a.distance_to(Vector3::new(15.0, 20.0, 25.0)) - 350.0f32.sqrt()).abs() <= EPS);
        // Axis families: ties keep the earlier axis (upstream order).
        let b = AABB::new(Vector3::ZERO, Vector3::new(4.0, 5.0, 6.0));
        assert_eq!(b.get_longest_axis_index(), 2);
        assert_v3_eq(b.get_longest_axis(), Vector3::new(0.0, 0.0, 1.0));
        assert_eq!(b.get_longest_axis_size(), 6.0);
        assert_eq!(b.get_shortest_axis_index(), 0);
        assert_v3_eq(b.get_shortest_axis(), Vector3::new(1.0, 0.0, 0.0));
        assert_eq!(b.get_shortest_axis_size(), 4.0);
        // Volume/surface predicates.
        assert!(b.has_volume());
        assert!(b.has_surface());
        let flat = AABB::new(Vector3::ZERO, Vector3::new(4.0, 5.0, 0.0));
        assert!(!flat.has_volume());
        assert!(flat.has_surface());
        // approx/same/finite.
        let approx = AABB::new(Vector3::new(1e-7, 0.0, 0.0), Vector3::new(4.0, 5.0, 6.0));
        assert!(b.is_equal_approx(approx));
        assert!(!b.is_same(approx));
        assert!(b.is_finite());
        assert!(!AABB::new(Vector3::new(f32::INFINITY, 0.0, 0.0), Vector3::ONE).is_finite());
        // Setters.
        let mut st = AABB::default();
        st.set_position(Vector3::new(1.0, 2.0, 3.0));
        st.set_size(Vector3::new(4.0, 5.0, 6.0));
        assert_eq!(
            st,
            AABB::new(Vector3::new(1.0, 2.0, 3.0), Vector3::new(4.0, 5.0, 6.0))
        );
        // merge_with mutates in place.
        let mut m = a;
        m.merge_with(overlap);
        assert_eq!(m, a.merge(overlap));
    }

    #[test]
    fn edges_endpoints_quantize_and_project() {
        let b = AABB::new(Vector3::new(1.0, 2.0, 3.0), Vector3::new(4.0, 5.0, 6.0));
        // Edge 0 runs from (x+size, y, z) to the position corner.
        let (from, to) = b.get_edge(0).expect("edge 0 exists");
        assert_v3_eq(from, Vector3::new(5.0, 2.0, 3.0));
        assert_v3_eq(to, Vector3::new(1.0, 2.0, 3.0));
        // Edge 11 (upstream case 11).
        let (from, to) = b.get_edge(11).expect("edge 11 exists");
        assert_v3_eq(from, Vector3::new(5.0, 2.0, 9.0));
        assert_v3_eq(to, Vector3::new(5.0, 7.0, 9.0));
        assert!(b.get_edge(12).is_none());
        // Endpoint corners 0..=7; out-of-range -> zero (ERR_FAIL_V).
        assert_v3_eq(b.get_endpoint(0), Vector3::new(1.0, 2.0, 3.0));
        assert_v3_eq(b.get_endpoint(7), Vector3::new(5.0, 7.0, 9.0));
        assert_eq!(b.get_endpoint(8), Vector3::ZERO);
        // quantize snaps position and size to the unit grid.
        let mut q = AABB::new(Vector3::new(1.4, -1.6, 2.0), Vector3::new(3.0, 3.0, 3.0));
        q.quantize(1.0);
        // Quantize now advances the snapped end by one unit and stores
        // end - position (aabb.h:499-515): [1.4,4.4] -> [1,5), etc.
        assert_eq!(
            q,
            AABB::new(Vector3::new(1.0, -2.0, 2.0), Vector3::new(4.0, 4.0, 4.0))
        );
        assert_eq!(
            b.quantized(2.0),
            AABB::new(Vector3::new(0.0, 2.0, 2.0), Vector3::new(6.0, 6.0, 8.0))
        );
        // project_range_in_plane: interval of the box on the plane normal.
        let plane = Plane::from_normal_point(Vector3::UP, Vector3::ZERO);
        let (min, max) = b.project_range_in_plane(plane);
        assert!((min - 2.0).abs() <= EPS);
        assert!((max - 7.0).abs() <= EPS);
    }

    #[test]
    fn ray_and_convex_shape() {
        let b = AABB::new(Vector3::new(-1.0, -1.0, -1.0), Vector3::new(2.0, 2.0, 2.0));
        // Ray from the left: hit on the -x face, not inside.
        let (inside, pos, normal) = b
            .find_intersects_ray(Vector3::new(-5.0, 0.0, 0.0), Vector3::new(1.0, 0.0, 0.0))
            .expect("ray hits");
        assert!(!inside);
        assert_v3_eq(pos, Vector3::new(-1.0, 0.0, 0.0));
        assert_v3_eq(normal, Vector3::new(-1.0, 0.0, 0.0));
        assert!(b.intersects_ray(Vector3::new(-5.0, 0.0, 0.0), Vector3::new(1.0, 0.0, 0.0)));
        // Ray pointing away misses.
        assert!(!b.intersects_ray(Vector3::new(-5.0, 0.0, 0.0), Vector3::new(-1.0, 0.0, 0.0)));
        // Ray starting inside: backtracked entry + inside flag.
        let (inside, pos, normal) = b
            .find_intersects_ray(Vector3::ZERO, Vector3::new(1.0, 0.0, 0.0))
            .expect("inside ray hits");
        assert!(inside);
        assert_v3_eq(pos, Vector3::new(-1.0, 0.0, 0.0));
        assert_v3_eq(normal, Vector3::new(-1.0, 0.0, 0.0));
        // Smits test over a parametric window.
        let from = Vector3::new(-5.0, 0.0, 0.0);
        assert!(b.smits_intersect_ray(from, Vector3::new(1.0, 0.0, 0.0), 0.0, 10.0));
        assert!(!b.smits_intersect_ray(from, Vector3::new(-1.0, 0.0, 0.0), 0.0, 10.0));
        // Convex shape: plane above the box + one shape point inside.
        let planes = [Plane::from_normal_point(
            Vector3::UP,
            Vector3::new(0.0, 5.0, 0.0),
        )];
        assert!(b.intersects_convex_shape(&planes, &[Vector3::ZERO]));
        // Box lies entirely on the positive side of the y=-5 plane, so
        // it cannot touch the described half-space.
        let below = [Plane::from_normal_point(
            Vector3::UP,
            Vector3::new(0.0, -5.0, 0.0),
        )];
        assert!(!b.intersects_convex_shape(&below, &[Vector3::new(0.0, -10.0, 0.0)]));
        // inside_convex_shape: box under the y=+1 plane with +Y normal.
        let cap = [Plane::from_normal_point(
            Vector3::UP,
            Vector3::new(0.0, 1.0, 0.0),
        )];
        assert!(b.inside_convex_shape(&cap));
        let far_cap = [Plane::from_normal_point(
            Vector3::UP,
            Vector3::new(0.0, -5.0, 0.0),
        )];
        assert!(!b.inside_convex_shape(&far_cap));
    }

    #[test]
    fn quantize_snaps_upper_bound_to_next_unit() {
        // regression (CodeRabbit #4915157290): upstream advances the
        // snapped end by one unit then subtracts the snapped position
        // (aabb.h:499-515).
        let mut a = AABB::new(Vector3::new(4.0, 4.0, 4.0), Vector3::new(2.0, 2.0, 2.0));
        a.quantize(1.0);
        assert_eq!(a.position, Vector3::new(4.0, 4.0, 4.0));
        assert_eq!(a.size, Vector3::new(3.0, 3.0, 3.0));
        assert_eq!(a.get_end(), Vector3::new(7.0, 7.0, 7.0));
        // Non-aligned box: [1.5, 2.9) → snapped [1, 3).
        let mut b = AABB::new(Vector3::new(1.5, 0.0, 0.0), Vector3::new(1.4, 1.0, 1.0));
        b.quantize(1.0);
        assert_eq!(b.position, Vector3::new(1.0, 0.0, 0.0));
        // x: [1.5,2.9] -> [1,3); y/z: on-grid end advances +1 -> [0,2).
        let end = b.get_end();
        for (a, e) in [(end.x, 3.0), (end.y, 2.0), (end.z, 2.0)] {
            assert!((a - e).abs() < 1e-5, "end {end:?} want ~{e}");
        }
    }
}
