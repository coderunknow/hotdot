//! `Plane` — port of Godot `core/math/plane.h`.
//!
//! Godot's plane equation is `normal · x = d` (`d` is the signed distance
//! from the origin along `normal`). Segment/ray parallel tests and
//! `has_point` take Godot's float epsilon (`0.00001` = `CMP_EPSILON`)
//! as an explicit parameter (Rust has no default arguments).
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
    /// The YZ plane with normal `+X` through the origin (Godot
    /// `Plane.PLANE_YZ`).
    pub const PLANE_YZ: Self = Self::new(Vector3::new(1.0, 0.0, 0.0), 0.0);
    /// The XZ plane with normal `+Y` through the origin (Godot
    /// `Plane.PLANE_XZ`).
    pub const PLANE_XZ: Self = Self::new(Vector3::new(0.0, 1.0, 0.0), 0.0);
    /// The XY plane with normal `+Z` through the origin (Godot
    /// `Plane.PLANE_XY`).
    pub const PLANE_XY: Self = Self::new(Vector3::new(0.0, 0.0, 1.0), 0.0);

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

    /// Creates a plane through three points with the default upstream
    /// `ClockDirection::CLOCKWISE` winding: normal = `(p1 − p3) ×
    /// (p1 − p2)` (Godot `Plane(p1, p2, p3)` — the negation of the
    /// right-hand-rule normal).
    #[inline]
    pub fn from_points(a: Vector3, b: Vector3, c: Vector3) -> Self {
        let normal = (a - c).cross(a - b).normalized();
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

    /// Returns a copy with unit normal, scaling `d` to match (Godot
    /// `Plane.normalized`).
    #[inline]
    pub fn normalized(self) -> Self {
        let mut p = self;
        p.normalize();
        p
    }

    /// Normalizes this plane in place: unit normal, `d` scaled to match;
    /// a zero normal zeroes the plane (Godot `Plane.normalize`; the
    /// upstream `WARN_PRINT` for non-finite input is omitted).
    pub fn normalize(&mut self) {
        let l = self.normal.length();
        if l == 0.0 {
            self.zero();
            return;
        }
        self.normal /= l;
        self.d /= l;
    }

    /// Sets the normal in place, leaving `d` unchanged (Godot
    /// `Plane.set_normal`).
    #[inline]
    pub fn set_normal(&mut self, normal: Vector3) {
        self.normal = normal;
    }

    /// Returns the normal (Godot `Plane.get_normal`).
    #[inline]
    pub fn get_normal(self) -> Vector3 {
        self.normal
    }

    /// Sets the normal to zero and `d` to `0` in place (Godot
    /// `Plane.zero`).
    #[inline]
    pub fn zero(&mut self) {
        self.normal = Vector3::ZERO;
        self.d = 0.0;
    }

    /// Returns `true` if the planes match within `CMP_EPSILON`
    /// (Godot `Plane.is_equal_approx`).
    #[inline]
    pub fn is_equal_approx(self, other: Self) -> bool {
        self.normal.is_equal_approx(other.normal) && crate::math::is_equal_approx(self.d, other.d)
    }

    /// Returns `true` if both normals and `d` match exactly (Godot
    /// `Plane.is_same`).
    #[inline]
    pub fn is_same(self, other: Self) -> bool {
        self.normal == other.normal && self.d == other.d
    }

    /// Returns `true` if the planes match within `CMP_EPSILON` with
    /// either normal orientation (Godot `Plane.is_equal_approx_any_side`).
    #[inline]
    pub fn is_equal_approx_any_side(self, other: Self) -> bool {
        (self.normal.is_equal_approx(other.normal) && crate::math::is_equal_approx(self.d, other.d))
            || (self.normal.is_equal_approx(-other.normal)
                && crate::math::is_equal_approx(self.d, -other.d))
    }

    /// Returns `true` if normal and `d` are all finite (Godot
    /// `Plane.is_finite`).
    #[inline]
    pub fn is_finite(self) -> bool {
        self.normal.is_finite() && self.d.is_finite()
    }

    /// Returns a unit vector perpendicular to the normal, choosing the
    /// non-parallel basis vector first (Godot
    /// `Plane.get_any_perpendicular_normal`).
    pub fn get_any_perpendicular_normal(self) -> Vector3 {
        let mut p1 = Vector3::new(1.0, 0.0, 0.0);
        let p2 = Vector3::new(0.0, 1.0, 0.0);
        if self.normal.dot(p1).abs() > 0.99 {
            p1 = p2;
        }
        let mut v = p1 - self.normal * self.normal.dot(p1);
        v.normalize();
        v
    }

    /// Returns the signed distance from `point` to the plane
    /// (`normal · point - d`; positive on the normal side — matches Godot
    /// `Plane.distance_to`).
    #[inline]
    pub fn distance_to(self, point: Vector3) -> f32 {
        self.normal.dot(point) - self.d
    }

    /// Returns `true` if `point` lies on the plane within `epsilon`
    /// (Godot `Plane.has_point`; upstream's default epsilon is
    /// `CMP_EPSILON` — pass it explicitly. The bound is inclusive —
    /// `<=`, matching upstream).
    #[inline]
    pub fn has_point(self, point: Vector3, epsilon: f32) -> bool {
        self.distance_to(point).abs() <= epsilon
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

    /// Returns the intersection of the segment `from`→`to` with the
    /// plane, or `None` when the segment is parallel to the plane or
    /// misses it; the accepted range is `[-CMP_EPSILON, 1 + CMP_EPSILON]`
    /// (Godot `Plane.intersects_segment` — upstream out-param becomes
    /// the `Some` payload).
    #[inline]
    pub fn intersects_segment(self, from: Vector3, to: Vector3) -> Option<Vector3> {
        let segment = to - from;
        let denom = self.normal.dot(segment);
        if crate::math::is_zero_approx(denom) {
            return None;
        }
        // Solve normal · (from + t · segment) = d for t.
        let dist = (self.d - self.normal.dot(from)) / denom;
        if dist < -CMP_EPSILON || dist > 1.0 + CMP_EPSILON {
            return None;
        }
        Some(from + segment * dist)
    }

    /// Returns the intersection of the ray `from` + `t · dir` (`t ≥ 0`)
    /// with the plane, or `None` when the ray is parallel to the plane
    /// or points away from it (Godot `Plane.intersects_ray` — upstream
    /// out-param becomes the `Some` payload; the upstream
    /// `dist > CMP_EPSILON` rejection is `dist < -CMP_EPSILON` in the
    /// rewritten `t` parameterization).
    #[inline]
    pub fn intersects_ray(self, from: Vector3, dir: Vector3) -> Option<Vector3> {
        let denom = self.normal.dot(dir);
        if crate::math::is_zero_approx(denom) {
            return None;
        }
        // Solve normal · (from + t · dir) = d for t.
        let dist = (self.d - self.normal.dot(from)) / denom;
        if dist < -CMP_EPSILON {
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
        // Plane(p1, p2, p3): XY plane from three points. Regression:
        // upstream CLOCKWISE winding gives (p1−p3)×(p1−p2) = FORWARD for
        // this triple (the right-hand-rule normal would be BACK).
        let p3 = Plane::from_points(
            Vector3::ZERO,
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(0.0, 1.0, 0.0),
        );
        assert_v3_approx(p3.normal, Vector3::FORWARD);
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
    fn intersects_segment_and_ray() {
        // XY plane (normal +Z): vertical segment crosses at z = 0.
        let p = Plane::from_normal_point(Vector3::BACK, Vector3::ZERO);
        let hit = p.intersects_segment(Vector3::new(1.0, 2.0, 5.0), Vector3::new(1.0, 2.0, -5.0));
        assert_v3_approx(hit.unwrap(), Vector3::new(1.0, 2.0, 0.0));
        // Parallel segment → None.
        assert!(p
            .intersects_segment(Vector3::new(0.0, 0.0, 3.0), Vector3::new(1.0, 0.0, 3.0))
            .is_none());
        // Segment not reaching the plane → None.
        assert!(p
            .intersects_segment(Vector3::new(0.0, 0.0, 3.0), Vector3::new(0.0, 0.0, 1.0))
            .is_none());
        // Ray toward the plane: hit at the origin.
        let ray = p.intersects_ray(Vector3::new(0.0, 0.0, 5.0), Vector3::new(0.0, 0.0, -1.0));
        assert_v3_approx(ray.unwrap(), Vector3::ZERO);
        // Ray pointing away → None.
        let away = p.intersects_ray(Vector3::new(0.0, 0.0, 5.0), Vector3::new(0.0, 0.0, 1.0));
        assert!(away.is_none());
        // Parallel ray → None.
        assert!(p
            .intersects_ray(Vector3::new(0.0, 0.0, 5.0), Vector3::new(1.0, 0.0, 0.0))
            .is_none());
        // Boundary: a hit exactly at -CMP_EPSILON stays accepted
        // (upstream range is inclusive).
        let eps = CMP_EPSILON;
        let at_bound = p.intersects_ray(Vector3::new(0.0, 0.0, eps), Vector3::new(0.0, 0.0, -1.0));
        assert!(at_bound.is_some());
    }

    #[test]
    fn constants_normals_zero_and_predicates() {
        assert_eq!(Plane::PLANE_YZ.normal, Vector3::RIGHT);
        assert_eq!(Plane::PLANE_XZ.normal, Vector3::UP);
        assert_eq!(Plane::PLANE_XY.normal, Vector3::BACK);
        assert_eq!(Plane::PLANE_XY.d, 0.0);
        // set/get normal + zero.
        let mut p = Plane::new(Vector3::UP, 5.0);
        p.set_normal(Vector3::RIGHT);
        assert_eq!(p.get_normal(), Vector3::RIGHT);
        assert_eq!(p.d, 5.0); // set_normal leaves d untouched
        p.zero();
        assert_eq!(p.normal, Vector3::ZERO);
        assert_eq!(p.d, 0.0);
        // In-place normalize scales d; zero normal zeroes the plane.
        let mut q = Plane::from_floats(0.0, 3.0, 0.0, 6.0);
        q.normalize();
        assert_v3_approx(q.normal, Vector3::UP);
        assert_f32_eq(q.d, 2.0);
        let mut z = Plane::from_floats(0.0, 0.0, 0.0, 7.0);
        z.normalize();
        assert_eq!(z.normal, Vector3::ZERO);
        assert_eq!(z.d, 0.0);
        // approx/same/any-side/finite.
        let a = Plane::new(Vector3::UP, 5.0);
        let approx = Plane::new(Vector3::new(0.0, 1.0, 1e-8), 5.0 + 1e-7);
        assert!(a.is_equal_approx(approx));
        assert!(!a.is_same(approx));
        assert!(a.is_same(Plane::new(Vector3::UP, 5.0)));
        assert!(a.is_equal_approx_any_side(Plane::new(Vector3::new(0.0, -1.0, 0.0), -5.0)));
        assert!(a.is_finite());
        assert!(!Plane::new(Vector3::new(f32::INFINITY, 0.0, 0.0), 1.0).is_finite());
        // has_point: upstream default epsilon, inclusive bound.
        let xy = Plane::PLANE_XY;
        assert!(xy.has_point(Vector3::new(3.0, -2.0, CMP_EPSILON), CMP_EPSILON));
        assert!(xy.has_point(Vector3::new(0.0, 0.0, CMP_EPSILON), CMP_EPSILON));
        assert!(!xy.has_point(Vector3::new(0.0, 0.0, 2.0 * CMP_EPSILON), CMP_EPSILON));
        // get_any_perpendicular_normal: picks the non-parallel basis
        // vector and projects it out of the normal.
        let perp = Plane::new(Vector3::UP, 0.0).get_any_perpendicular_normal();
        assert_v3_approx(perp, Vector3::RIGHT);
        let perp2 = Plane::new(Vector3::RIGHT, 0.0).get_any_perpendicular_normal();
        assert_v3_approx(perp2, Vector3::UP);
        assert!(Plane::new(Vector3::UP, 0.0)
            .get_any_perpendicular_normal()
            .is_normalized());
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
