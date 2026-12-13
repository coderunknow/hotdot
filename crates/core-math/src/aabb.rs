//! `AABB` — port of Godot `core/math/aabb.h`.
//!
//! Edge semantics: `intersects` requires strict overlap and treats any
//! non-positive size component as empty (matches Godot, so `AABB::EMPTY`
//! never intersects). `has_point` is half-open `[min, max)` and returns
//! `false` for negative sizes. Segment/plane intersection edge cases are
//! pending differential validation (matrix row 3).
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
    /// The canonical empty AABB: position `(0, 0, 0)`, size `(-1, -1, -1)`
    /// (Godot `AABB.EMPTY`).
    pub const EMPTY: Self = Self {
        position: Vector3::ZERO,
        size: Vector3::new(-1.0, -1.0, -1.0),
    };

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

    /// Returns `true` if `point` is inside the box: half-open
    /// `[min, max)` per axis; any negative size component → `false`
    /// (so `AABB::EMPTY` contains nothing).
    #[inline]
    pub fn has_point(self, point: Vector3) -> bool {
        if self.size.x < 0.0 || self.size.y < 0.0 || self.size.z < 0.0 {
            return false;
        }
        point.x >= self.position.x
            && point.x < self.position.x + self.size.x
            && point.y >= self.position.y
            && point.y < self.position.y + self.size.y
            && point.z >= self.position.z
            && point.z < self.position.z + self.size.z
    }

    /// Returns `true` if this box and `other` overlap with positive volume
    /// on every axis (edge-touching is **not** an intersection; boxes with
    /// any non-positive size never intersect — matches Godot
    /// `AABB.intersects`).
    #[inline]
    pub fn intersects(self, other: Self) -> bool {
        if self.size.x <= 0.0
            || self.size.y <= 0.0
            || self.size.z <= 0.0
            || other.size.x <= 0.0
            || other.size.y <= 0.0
            || other.size.z <= 0.0
        {
            return false;
        }
        self.position.x < other.position.x + other.size.x
            && self.position.x + self.size.x > other.position.x
            && self.position.y < other.position.y + other.size.y
            && self.position.y + self.size.y > other.position.y
            && self.position.z < other.position.z + other.size.z
            && self.position.z + self.size.z > other.position.z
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
        if !self.intersects(other) {
            return Self::default();
        }
        let min = self.position.max(other.position);
        let max = (self.position + self.size).min(other.position + other.size);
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

    /// Returns `true` if the segment from `from` to `to` intersects the
    /// box (Godot `AABB.intersects_segment`; touching counts).
    #[inline]
    pub fn intersects_segment(self, from: Vector3, to: Vector3) -> bool {
        let a = self.abs();
        let mut tmin: f32 = 0.0;
        let mut tmax: f32 = 1.0;
        let delta = to - from;
        for axis in 0..3 {
            let start = match axis {
                0 => from.x,
                1 => from.y,
                _ => from.z,
            };
            let d = match axis {
                0 => delta.x,
                1 => delta.y,
                _ => delta.z,
            };
            let lo = match axis {
                0 => a.position.x,
                1 => a.position.y,
                _ => a.position.z,
            };
            let hi = lo
                + match axis {
                    0 => a.size.x,
                    1 => a.size.y,
                    _ => a.size.z,
                };
            if d.abs() < 1e-9 {
                // Parallel to this slab: reject if outside it.
                if start < lo || start > hi {
                    return false;
                }
            } else {
                let inv = 1.0 / d;
                let mut t1 = (lo - start) * inv;
                let mut t2 = (hi - start) * inv;
                if t1 > t2 {
                    core::mem::swap(&mut t1, &mut t2);
                }
                tmin = tmin.max(t1);
                tmax = tmax.min(t2);
                if tmin > tmax {
                    return false;
                }
            }
        }
        true
    }

    /// Returns the corner of the box farthest along `direction`
    /// (Godot `AABB.get_support`).
    #[inline]
    pub fn get_support(self, direction: Vector3) -> Vector3 {
        let a = self.abs();
        Vector3::new(
            if direction.x < 0.0 {
                a.position.x
            } else {
                a.position.x + a.size.x
            },
            if direction.y < 0.0 {
                a.position.y
            } else {
                a.position.y + a.size.y
            },
            if direction.z < 0.0 {
                a.position.z
            } else {
                a.position.z + a.size.z
            },
        )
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
    fn constructors_empty_center_volume() {
        let b = AABB::new(Vector3::new(1.0, 2.0, 3.0), Vector3::new(4.0, 5.0, 6.0));
        assert_eq!(b.position, Vector3::new(1.0, 2.0, 3.0));
        assert_eq!(b.size, Vector3::new(4.0, 5.0, 6.0));
        assert_eq!(AABB::EMPTY.size, Vector3::new(-1.0, -1.0, -1.0));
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
    fn has_point_half_open_and_negative() {
        let b = AABB::new(Vector3::ZERO, Vector3::new(10.0, 10.0, 10.0));
        assert!(b.has_point(Vector3::ZERO));
        assert!(b.has_point(Vector3::new(9.999, 5.0, 5.0)));
        assert!(!b.has_point(Vector3::new(10.0, 5.0, 5.0)));
        assert!(!b.has_point(Vector3::new(-0.1, 5.0, 5.0)));
        // Negative size → empty.
        let n = AABB::new(
            Vector3::new(10.0, 10.0, 10.0),
            Vector3::new(-10.0, -10.0, -10.0),
        );
        assert!(!n.has_point(Vector3::new(5.0, 5.0, 5.0)));
        assert_eq!(
            n.abs(),
            AABB::new(Vector3::ZERO, Vector3::new(10.0, 10.0, 10.0))
        );
        // EMPTY contains nothing.
        assert!(!AABB::EMPTY.has_point(Vector3::ZERO));
        // Zero-size box contains nothing (half-open).
        let z = AABB::new(Vector3::ONE, Vector3::ZERO);
        assert!(!z.has_point(Vector3::ONE));
    }

    #[test]
    fn intersects_strict_and_empty_guard() {
        let a = AABB::new(Vector3::ZERO, Vector3::new(10.0, 10.0, 10.0));
        let overlap = AABB::new(Vector3::new(5.0, 5.0, 5.0), Vector3::new(10.0, 10.0, 10.0));
        let touching = AABB::new(Vector3::new(10.0, 0.0, 0.0), Vector3::new(5.0, 5.0, 5.0));
        assert!(a.intersects(overlap));
        assert!(overlap.intersects(a));
        assert!(!a.intersects(touching));
        assert!(!a.intersects(AABB::EMPTY));
        assert!(!AABB::EMPTY.intersects(a));
        assert!(!AABB::EMPTY.intersects(AABB::EMPTY));
        let z = AABB::new(Vector3::ONE, Vector3::ZERO);
        assert!(!a.intersects(z));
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
        // Segment through the box.
        assert!(b.intersects_segment(Vector3::new(-5.0, 0.0, 0.0), Vector3::new(5.0, 0.0, 0.0)));
        // Segment missing the box.
        assert!(!b.intersects_segment(Vector3::new(-5.0, 5.0, 0.0), Vector3::new(5.0, 5.0, 0.0)));
        // Degenerate segment (point) inside / outside.
        assert!(b.intersects_segment(Vector3::ZERO, Vector3::ZERO));
        assert!(!b.intersects_segment(Vector3::new(5.0, 5.0, 5.0), Vector3::new(5.0, 5.0, 5.0)));
    }

    #[test]
    fn support_and_grow() {
        let b = AABB::new(Vector3::new(1.0, 2.0, 3.0), Vector3::new(4.0, 5.0, 6.0));
        assert_eq!(b.get_support(Vector3::ONE), Vector3::new(5.0, 7.0, 9.0));
        assert_eq!(b.get_support(-Vector3::ONE), Vector3::new(1.0, 2.0, 3.0));
        assert_eq!(b.get_support(Vector3::RIGHT), Vector3::new(5.0, 7.0, 9.0));
        let g = b.grow(1.0);
        assert_eq!(
            g,
            AABB::new(Vector3::new(0.0, 1.0, 2.0), Vector3::new(6.0, 7.0, 8.0))
        );
    }
}
