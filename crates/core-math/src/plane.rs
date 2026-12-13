//! `Plane` — port of Godot `core/math/plane.h`.
//!
//! Godot's plane equation is `normal · x = d` (`d` is the signed distance
//! from the origin along `normal`). `CMP_EPSILON` for segment/ray parallel
//! tests and `has_point` defaults matches Godot's float epsilon
//! (`0.00001`).
use crate::vector3::Vector3;

/// Infinite plane in 3D (Godot `Plane`): `normal · x = d`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    /// Unit-length plane normal (after `normalized()`).
    pub normal: Vector3,
    /// Signed distance from the origin along `normal`.
    pub d: f32,
}

/// Godot's float comparison epsilon — re-exported from [`crate::math`]
/// (single source of truth, `math_defs.h`).
pub use crate::math::CMP_EPSILON;

impl Plane {
    /// Creates a plane from a normal and `d` (Godot `Plane(normal, d)`).
    #[inline]
    pub const fn new(normal: Vector3, d: f32) -> Self {
        Self { normal, d }
    }

    /// Creates a plane with the given normal passing through `point`
    /// (Godot `Plane(normal, point)`).
    #[inline]
    pub fn from_normal_point(normal: Vector3, point: Vector3) -> Self {
        Self {
            normal,
            d: normal.dot(point),
        }
    }

    /// Creates a plane through three counter-clockwise points
    /// (Godot `Plane(p1, p2, p3)`; normal follows the right-hand rule).
    #[inline]
    pub fn from_points(a: Vector3, b: Vector3, c: Vector3) -> Self {
        let normal = (b - a).cross(c - a).normalized();
        Self {
            normal,
            d: normal.dot(a),
        }
    }

    /// Creates a plane from components `(x, y, z, d)` — the normal is
    /// **not** normalized (Godot `Plane(a, b, c, d)`).
    #[inline]
    pub const fn from_floats(x: f32, y: f32, z: f32, d: f32) -> Self {
        Self {
            normal: Vector3::new(x, y, z),
            d,
        }
    }

    /// Returns a copy with unit normal, scaling `d` to match
    /// (Godot `Plane.normalized`; the zero normal yields non-finite
    /// results, matching C++ division by zero).
    #[inline]
    pub fn normalized(self) -> Self {
        let l = self.normal.length();
        Self {
            normal: self.normal / l,
            d: self.d / l,
        }
    }

    /// Returns the signed distance from `point` to the plane
    /// (`normal · point - d`; positive on the normal side — matches Godot
    /// `Plane.distance_to`).
    #[inline]
    pub fn distance_to(self, point: Vector3) -> f32 {
        self.normal.dot(point) - self.d
    }

    /// Returns `true` if `point` lies on the plane within `epsilon`
    /// (Godot `Plane.has_point`, default epsilon `0.00001`).
    #[inline]
    pub fn has_point(self, point: Vector3, epsilon: f32) -> bool {
        self.distance_to(point).abs() < epsilon
    }

    /// Returns `true` if `point` is on the positive-normal side
    /// (Godot `Plane.is_point_over`).
    #[inline]
    pub fn is_point_over(self, point: Vector3) -> bool {
        self.distance_to(point) > 0.0
    }

    /// Returns the projection of `point` onto the plane
    /// (Godot `Plane.project`).
    #[inline]
    pub fn project(self, point: Vector3) -> Vector3 {
        point - self.normal * self.distance_to(point)
    }

    /// Returns the intersection of the segment `from`→`to` with the plane,
    /// or `None` when the segment is parallel to the plane or does not
    /// cross it within `[0, 1]` (Godot `Plane.intersect_segment`).
    #[inline]
    pub fn intersect_segment(self, from: Vector3, to: Vector3) -> Option<Vector3> {
        let segment = to - from;
        let denom = self.normal.dot(segment);
        if denom.abs() <= CMP_EPSILON {
            return None;
        }
        // Solve normal · (from + t · segment) = d for t.
        let dist = (self.d - self.normal.dot(from)) / denom;
        if !(0.0..=1.0).contains(&dist) {
            return None;
        }
        Some(from + segment * dist)
    }

    /// Returns the intersection of a line with the plane. With
    /// `use_ray_lengths = false`, `dir` is the segment end point (the hit
    /// must lie within `[0, 1]`); with `true`, `dir` is a ray direction
    /// (any non-negative distance counts) — matches Godot
    /// `Plane.intersect_ray`.
    #[inline]
    pub fn intersect_ray(
        self,
        from: Vector3,
        dir: Vector3,
        use_ray_lengths: bool,
    ) -> Option<Vector3> {
        let denom = self.normal.dot(dir);
        if denom.abs() <= CMP_EPSILON {
            return None;
        }
        // Solve normal · (from + t · dir) = d for t.
        let dist = (self.d - self.normal.dot(from)) / denom;
        let in_range = if use_ray_lengths {
            dist >= 0.0
        } else {
            (0.0..=1.0).contains(&dist)
        };
        if !in_range {
            return None;
        }
        Some(from + dir * dist)
    }

    /// Returns any point on the plane — the point closest to the origin
    /// (`normal * d`, Godot `Plane.get_any_point`).
    #[inline]
    pub fn get_any_point(self) -> Vector3 {
        self.normal * self.d
    }

    /// Point on the plane closest to the origin (Godot `Plane.get_center`,
    /// `normal * d` — same construction as `get_any_point`).
    #[inline]
    pub fn get_center(self) -> Vector3 {
        self.normal * self.d
    }

    /// Intersects this plane with two others (Godot `Plane.intersect_3`).
    ///
    /// Returns `None` when the three normals are coplanar (`denom` is
    /// zero-approx), matching the upstream `false` return.
    pub fn intersect_3(self, plane1: Plane, plane2: Plane) -> Option<Vector3> {
        let normal0 = self.normal;
        let normal1 = plane1.normal;
        let normal2 = plane2.normal;
        let denom = normal0.cross(normal1).dot(normal2);
        if crate::math::is_zero_approx(denom) {
            return None;
        }
        Some(
            (normal1.cross(normal2) * self.d
                + normal2.cross(normal0) * plane1.d
                + normal0.cross(normal1) * plane2.d)
                / denom,
        )
    }
}

/// Plane negation flips both normal and `d` (Godot `operator-`).
impl core::ops::Neg for Plane {
    type Output = Plane;

    #[inline]
    fn neg(self) -> Plane {
        Plane {
            normal: -self.normal,
            d: -self.d,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f32 = 1e-6;

    fn assert_v3_approx(actual: Vector3, expected: Vector3) {
        assert!((actual.x - expected.x).abs() <= EPS, "{actual:?}");
        assert!((actual.y - expected.y).abs() <= EPS, "{actual:?}");
        assert!((actual.z - expected.z).abs() <= EPS, "{actual:?}");
    }

    #[test]
    fn constructors() {
        // Plane(normal, d).
        let p = Plane::new(Vector3::UP, 5.0);
        assert_eq!(p.normal, Vector3::UP);
        assert_f32_eq(p.d, 5.0);
        // Plane(normal, point): y = 3 → d = 3.
        let p2 = Plane::from_normal_point(Vector3::UP, Vector3::new(0.0, 3.0, 0.0));
        assert_f32_eq(p2.d, 3.0);
        // Plane(p1, p2, p3): XY plane from three points.
        let p3 = Plane::from_points(
            Vector3::ZERO,
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(0.0, 1.0, 0.0),
        );
        assert_v3_approx(p3.normal, Vector3::BACK);
        assert_f32_eq(p3.d, 0.0);
        // Plane(x, y, z, d) keeps the raw normal.
        let p4 = Plane::from_floats(0.0, 2.0, 0.0, 4.0);
        assert_eq!(p4.normal, Vector3::new(0.0, 2.0, 0.0));
        assert_f32_eq(p4.d, 4.0);
    }

    fn assert_f32_eq(actual: f32, expected: f32) {
        assert!((actual - expected).abs() <= EPS, "{actual} != {expected}");
    }

    #[test]
    fn normalize_distance_point_over() {
        let p = Plane::from_floats(0.0, 3.0, 0.0, 6.0); // non-unit normal
        let n = p.normalized();
        assert_v3_approx(n.normal, Vector3::UP);
        assert_f32_eq(n.d, 2.0);
        assert_f32_eq(p.distance_to(Vector3::new(0.0, 3.0, 0.0)), 3.0);
        assert_f32_eq(n.distance_to(Vector3::new(0.0, 2.0, 0.0)), 0.0);
        assert!(n.is_point_over(Vector3::new(0.0, 5.0, 0.0)));
        assert!(!n.is_point_over(Vector3::new(0.0, -5.0, 0.0)));
        assert!(!n.is_point_over(Vector3::new(0.0, 2.0, 0.0))); // on-plane not over
        assert!(n.has_point(Vector3::new(7.0, 2.0, -3.0), CMP_EPSILON));
        assert!(!n.has_point(Vector3::new(0.0, 2.1, 0.0), CMP_EPSILON));
    }

    #[test]
    fn project_and_any_point() {
        let p = Plane::from_normal_point(Vector3::UP, Vector3::new(0.0, 4.0, 0.0));
        assert_v3_approx(p.get_any_point(), Vector3::new(0.0, 4.0, 0.0));
        assert_v3_approx(
            p.project(Vector3::new(1.0, 10.0, 2.0)),
            Vector3::new(1.0, 4.0, 2.0),
        );
    }

    #[test]
    fn intersect_segment_and_ray() {
        // XY plane (normal +Z): vertical segment crosses at z = 0.
        let p = Plane::from_normal_point(Vector3::BACK, Vector3::ZERO);
        let hit = p.intersect_segment(Vector3::new(1.0, 2.0, 5.0), Vector3::new(1.0, 2.0, -5.0));
        assert_v3_approx(hit.unwrap(), Vector3::new(1.0, 2.0, 0.0));
        // Parallel segment → None.
        assert!(p
            .intersect_segment(Vector3::new(0.0, 0.0, 3.0), Vector3::new(1.0, 0.0, 3.0))
            .is_none());
        // Segment not reaching the plane → None.
        assert!(p
            .intersect_segment(Vector3::new(0.0, 0.0, 3.0), Vector3::new(0.0, 0.0, 1.0))
            .is_none());
        // Segment-mode ray: dir is the end point (must reach within [0,1]).
        let seg = p.intersect_ray(
            Vector3::new(0.0, 0.0, 5.0),
            Vector3::new(0.0, 0.0, -5.0),
            false,
        );
        assert_v3_approx(seg.unwrap(), Vector3::ZERO);
        let short = p.intersect_ray(
            Vector3::new(0.0, 0.0, 5.0),
            Vector3::new(0.0, 0.0, -1.0),
            false,
        );
        assert!(short.is_none());
        // Ray-length mode: dir is a direction; any non-negative distance.
        let ray = p.intersect_ray(
            Vector3::new(0.0, 0.0, 5.0),
            Vector3::new(0.0, 0.0, -1.0),
            true,
        );
        assert_v3_approx(ray.unwrap(), Vector3::ZERO);
        // Ray pointing away → None.
        let away = p.intersect_ray(
            Vector3::new(0.0, 0.0, 5.0),
            Vector3::new(0.0, 0.0, 1.0),
            true,
        );
        assert!(away.is_none());
    }

    #[test]
    fn negation() {
        let p = Plane::new(Vector3::UP, 5.0);
        let n = -p;
        assert_eq!(n.normal, Vector3::DOWN);
        assert_f32_eq(n.d, -5.0);
        // Negated plane has opposite distance sign.
        assert_f32_eq(n.distance_to(Vector3::new(0.0, 10.0, 0.0)), -5.0);
    }
}
