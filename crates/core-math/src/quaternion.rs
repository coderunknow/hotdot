//! `Quaternion` — port of Godot `core/math/quaternion.h` / `.cpp`.
//!
//! Layout matches upstream: `(x, y, z, w)` with `w` defaulting to `1.0`.
//! Each method is documented with its upstream Godot name; `String`
//! formatting is deferred (no `ustring` port yet). Differential golden
//! tests against the C++ baseline are pending (see `04-port-matrix.md`).
use crate::basis::Basis;
use crate::math::{
    self, acos, cubic_interpolate, cubic_interpolate_in_time, is_equal_approx, is_finite, is_same,
    CMP_EPSILON, UNIT_EPSILON,
};
use crate::vector3::Vector3;
use core::ops::{
    Add, AddAssign, Div, DivAssign, Index, IndexMut, Mul, MulAssign, Neg, Sub, SubAssign,
};

/// Rotation quaternion (Godot `Quaternion`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quaternion {
    /// X component.
    pub x: f32,
    /// Y component.
    pub y: f32,
    /// Z component.
    pub z: f32,
    /// W component (defaults to `1.0`).
    pub w: f32,
}

impl Quaternion {
    /// The identity rotation.
    pub const IDENTITY: Self = Self::new(0.0, 0.0, 0.0, 1.0);

    /// Creates a quaternion from raw components (Godot
    /// `Quaternion(x, y, z, w)`).
    #[inline]
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }

    /// Creates a rotation of `angle` radians around `axis` (Godot
    /// `Quaternion(axis, angle)`). A zero axis yields the all-zero
    /// quaternion, matching upstream.
    pub fn from_axis_angle(axis: Vector3, angle: f32) -> Self {
        let d = axis.length();
        if d == 0.0 {
            return Self::new(0.0, 0.0, 0.0, 0.0);
        }
        let sin_angle = (angle * 0.5).sin();
        let cos_angle = (angle * 0.5).cos();
        let s = sin_angle / d;
        Self::new(axis.x * s, axis.y * s, axis.z * s, cos_angle)
    }

    /// Shortest-arc rotation from `v0` to `v1` (Godot
    /// `Quaternion(v0, v1)`).
    pub fn from_arc(v0: Vector3, v1: Vector3) -> Self {
        // Matches upstream ALMOST_ONE for single precision.
        const ALMOST_ONE: f32 = 0.99999975;
        let mut q = Self::IDENTITY;
        let n0 = v0.normalized();
        let n1 = v1.normalized();
        let d = n0.dot(n1);
        if d.abs() > ALMOST_ONE {
            if d >= 0.0 {
                // Vectors are the same; identity stays.
            } else {
                let axis = n0.get_any_perpendicular();
                q = Self::new(axis.x, axis.y, axis.z, 0.0);
            }
        } else {
            let c = n0.cross(n1);
            let s = ((1.0 + d) * 2.0).sqrt();
            let rs = 1.0 / s;
            q = Self::new(c.x * rs, c.y * rs, c.z * rs, s * 0.5);
        }
        q.normalize();
        q
    }

    /// Returns the squared length (Godot `length_squared`).
    #[inline]
    pub fn length_squared(self) -> f32 {
        self.dot(self)
    }

    /// Returns the length (Godot `length`).
    #[inline]
    pub fn length(self) -> f32 {
        self.length_squared().sqrt()
    }

    /// Normalizes in place (Godot `normalize`). Non-finite input
    /// produces non-finite results, matching release builds.
    pub fn normalize(&mut self) {
        *self /= self.length();
    }

    /// Returns a normalized copy (Godot `normalized`).
    #[inline]
    pub fn normalized(self) -> Self {
        self / self.length()
    }

    /// Returns `true` when the quaternion is unit length within
    /// `UNIT_EPSILON` (Godot `is_normalized`).
    #[inline]
    pub fn is_normalized(self) -> bool {
        // Uses length_squared like upstream to stay more stringent.
        math::is_equal_approx_with_tol(self.length_squared(), 1.0, UNIT_EPSILON)
    }

    /// Componentwise approximate equality (Godot `is_equal_approx`).
    #[inline]
    pub fn is_equal_approx(self, other: Self) -> bool {
        is_equal_approx(self.x, other.x)
            && is_equal_approx(self.y, other.y)
            && is_equal_approx(self.z, other.z)
            && is_equal_approx(self.w, other.w)
    }

    /// Componentwise exact equality with NaN equal to NaN (Godot
    /// `is_same`).
    #[inline]
    pub fn is_same(self, other: Self) -> bool {
        is_same(self.x, other.x)
            && is_same(self.y, other.y)
            && is_same(self.z, other.z)
            && is_same(self.w, other.w)
    }

    /// Returns `true` when all components are finite (Godot
    /// `is_finite`).
    #[inline]
    pub fn is_finite(self) -> bool {
        is_finite(self.x) && is_finite(self.y) && is_finite(self.z) && is_finite(self.w)
    }

    /// Returns the conjugate/inverse for unit quaternions (Godot
    /// `inverse`; upstream requires normalization under `MATH_CHECKS`,
    /// which release builds skip).
    #[inline]
    pub fn inverse(self) -> Self {
        Self::new(-self.x, -self.y, -self.z, self.w)
    }

    /// Quaternion logarithm (Godot `log`).
    pub fn log(self) -> Self {
        if self.w.abs() > 1.0 - CMP_EPSILON {
            // Axis undefined near identity; upstream uses 2 * xyz.
            return Self::new(self.x * 2.0, self.y * 2.0, self.z * 2.0, 0.0);
        }
        let src_v = self.get_axis() * self.get_angle();
        Self::new(src_v.x, src_v.y, src_v.z, 0.0)
    }

    /// Quaternion exponential (Godot `exp`).
    pub fn exp(self) -> Self {
        let src_v = Vector3::new(self.x, self.y, self.z);
        let theta = src_v.length();
        let axis = src_v.normalized();
        if theta < CMP_EPSILON || !axis.is_normalized() {
            return Self::IDENTITY;
        }
        Self::from_axis_angle(axis, theta)
    }

    /// Returns the dot product (Godot `dot`).
    #[inline]
    pub fn dot(self, q: Self) -> f32 {
        self.x * q.x + self.y * q.y + self.z * q.z + self.w * q.w
    }

    /// Returns the angle between two unit quaternions (Godot
    /// `angle_to`).
    #[inline]
    pub fn angle_to(self, to: Self) -> f32 {
        let d = self.dot(to);
        // acos clamps.
        acos(d * d * 2.0 - 1.0)
    }

    /// Returns the Euler angles in the given order (Godot `get_euler`;
    /// YXZ by default).
    #[inline]
    pub fn get_euler(self, order: math::EulerOrder) -> Vector3 {
        Basis::from_quaternion(self).get_euler(order)
    }

    /// Builds a quaternion from YXZ-convention Euler angles (Godot
    /// `from_euler`).
    pub fn from_euler(euler: Vector3) -> Self {
        let half_a1 = euler.y * 0.5;
        let half_a2 = euler.x * 0.5;
        let half_a3 = euler.z * 0.5;

        // R = Y(a1).X(a2).Z(a3); conversion from NASA report A-6.
        let cos_a1 = half_a1.cos();
        let sin_a1 = half_a1.sin();
        let cos_a2 = half_a2.cos();
        let sin_a2 = half_a2.sin();
        let cos_a3 = half_a3.cos();
        let sin_a3 = half_a3.sin();

        Self::new(
            sin_a1 * cos_a2 * sin_a3 + cos_a1 * sin_a2 * cos_a3,
            sin_a1 * cos_a2 * cos_a3 - cos_a1 * sin_a2 * sin_a3,
            -sin_a1 * sin_a2 * cos_a3 + cos_a1 * cos_a2 * sin_a3,
            sin_a1 * sin_a2 * sin_a3 + cos_a1 * cos_a2 * cos_a3,
        )
    }

    /// Returns the log shifted to the phase nearest `ln_neighbor`
    /// (Godot `get_nearest_log`).
    pub fn get_nearest_log(self, ln_neighbor: Self) -> Self {
        const PHASE: f32 = 2.0 * core::f32::consts::TAU;
        const INV_PHASE: f32 = 1.0 / PHASE;
        let neighbor = Vector3::new(ln_neighbor.x, ln_neighbor.y, ln_neighbor.z);
        let mut axis = Vector3::new(self.x, self.y, self.z);
        let angle = 2.0 * axis.length().atan2(self.w);
        axis = if axis.is_zero_approx() {
            neighbor.normalized()
        } else {
            axis.normalized()
        };
        let phases = ((neighbor.dot(axis) - angle) * INV_PHASE).round();
        let nearest = axis * (angle + phases * PHASE);
        Self::new(nearest.x, nearest.y, nearest.z, 0.0)
    }

    /// Spherical interpolation between unit quaternions (Godot
    /// `slerp`).
    pub fn slerp(self, to: Self, weight: f32) -> Self {
        let mut to1 = to;
        // calc cosine
        let mut cosom = self.dot(to);

        // adjust signs (if necessary)
        if cosom < 0.0 {
            cosom = -cosom;
            to1 = -to;
        }

        let (scale0, scale1) = if (1.0 - cosom) > CMP_EPSILON {
            // standard case (slerp)
            let omega = acos(cosom);
            let sinom = omega.sin();
            (
                ((1.0 - weight) * omega).sin() / sinom,
                (weight * omega).sin() / sinom,
            )
        } else {
            // very close: linear interpolation
            (1.0 - weight, weight)
        };

        Self::new(
            scale0 * self.x + scale1 * to1.x,
            scale0 * self.y + scale1 * to1.y,
            scale0 * self.z + scale1 * to1.z,
            scale0 * self.w + scale1 * to1.w,
        )
    }

    /// Spherical interpolation without taking the shortest path (Godot
    /// `slerpni`).
    pub fn slerpni(self, to: Self, weight: f32) -> Self {
        let dot = self.dot(to);
        if dot.abs() > 0.9999 {
            return self;
        }
        let theta = acos(dot);
        let sin_t = 1.0 / theta.sin();
        let new_factor = (weight * theta).sin() * sin_t;
        let inv_factor = ((1.0 - weight) * theta).sin() * sin_t;

        Self::new(
            inv_factor * self.x + new_factor * to.x,
            inv_factor * self.y + new_factor * to.y,
            inv_factor * self.z + new_factor * to.z,
            inv_factor * self.w + new_factor * to.w,
        )
    }

    /// Spherical cubic interpolation between unit quaternions (Godot
    /// `spherical_cubic_interpolate`).
    pub fn spherical_cubic_interpolate(
        self,
        b: Self,
        pre_a: Self,
        post_b: Self,
        weight: f32,
    ) -> Self {
        // Align flip phases.
        let from_q = Basis::from_quaternion(self).get_rotation_quaternion();
        let mut pre_q = Basis::from_quaternion(pre_a).get_rotation_quaternion();
        let mut to_q = Basis::from_quaternion(b).get_rotation_quaternion();
        let mut post_q = Basis::from_quaternion(post_b).get_rotation_quaternion();

        // Flip quaternions to the shortest path if necessary.
        let flip1 = from_q.dot(pre_q).is_sign_negative();
        if flip1 {
            pre_q = -pre_q;
        }
        let flip2 = from_q.dot(to_q).is_sign_negative();
        if flip2 {
            to_q = -to_q;
        }
        let flip3 = if flip2 {
            to_q.dot(post_q) <= 0.0
        } else {
            to_q.dot(post_q).is_sign_negative()
        };
        if flip3 {
            post_q = -post_q;
        }

        // Pre-blend.
        let blend_q = from_q.slerp(to_q, weight).normalized();

        // Calc by Expmap in blend_q space.
        let ln_from = (blend_q.inverse() * from_q).log();
        let ln_to = (blend_q.inverse() * to_q).log();
        let ln_pre = (blend_q.inverse() * pre_q).log();
        let ln_post = (blend_q.inverse() * post_q).log();
        let mut ln = Self::new(0.0, 0.0, 0.0, 0.0);
        ln.x = cubic_interpolate(ln_from.x, ln_to.x, ln_pre.x, ln_post.x, weight);
        ln.y = cubic_interpolate(ln_from.y, ln_to.y, ln_pre.y, ln_post.y, weight);
        ln.z = cubic_interpolate(ln_from.z, ln_to.z, ln_pre.z, ln_post.z, weight);
        blend_q * ln.exp()
    }

    /// Spherical cubic interpolation with per-key times (Godot
    /// `spherical_cubic_interpolate_in_time`).
    #[allow(clippy::too_many_arguments)]
    pub fn spherical_cubic_interpolate_in_time(
        self,
        b: Self,
        pre_a: Self,
        post_b: Self,
        weight: f32,
        b_t: f32,
        pre_a_t: f32,
        post_b_t: f32,
    ) -> Self {
        // Align flip phases.
        let from_q = Basis::from_quaternion(self).get_rotation_quaternion();
        let mut pre_q = Basis::from_quaternion(pre_a).get_rotation_quaternion();
        let mut to_q = Basis::from_quaternion(b).get_rotation_quaternion();
        let mut post_q = Basis::from_quaternion(post_b).get_rotation_quaternion();

        // Flip quaternions to the shortest path if necessary.
        let flip1 = from_q.dot(pre_q).is_sign_negative();
        if flip1 {
            pre_q = -pre_q;
        }
        let flip2 = from_q.dot(to_q).is_sign_negative();
        if flip2 {
            to_q = -to_q;
        }
        let flip3 = if flip2 {
            to_q.dot(post_q) <= 0.0
        } else {
            to_q.dot(post_q).is_sign_negative()
        };
        if flip3 {
            post_q = -post_q;
        }

        // Pre-blend.
        let blend_q = from_q.slerp(to_q, weight).normalized();

        // Calc by Expmap in blend_q space.
        let ln_from = (blend_q.inverse() * from_q).log();
        let ln_to = (blend_q.inverse() * to_q).log();
        let ln_pre = (blend_q.inverse() * pre_q).log();
        let ln_post = (blend_q.inverse() * post_q).log();
        let mut ln = Self::new(0.0, 0.0, 0.0, 0.0);
        let cubic = |a: f32, b_: f32, p: f32, q: f32| {
            cubic_interpolate_in_time(a, b_, p, q, weight, b_t, pre_a_t, post_b_t)
        };
        ln.x = cubic(ln_from.x, ln_to.x, ln_pre.x, ln_post.x);
        ln.y = cubic(ln_from.y, ln_to.y, ln_pre.y, ln_post.y);
        ln.z = cubic(ln_from.z, ln_to.z, ln_pre.z, ln_post.z);
        blend_q * ln.exp()
    }

    /// Returns the rotation axis (Godot `get_axis`).
    pub fn get_axis(self) -> Vector3 {
        if self.w.abs() > 1.0 - CMP_EPSILON {
            return Vector3::new(self.x, self.y, self.z);
        }
        let r = 1.0 / (1.0 - self.w * self.w).sqrt();
        Vector3::new(self.x * r, self.y * r, self.z * r)
    }

    /// Returns the rotation angle in radians (Godot `get_angle`).
    #[inline]
    pub fn get_angle(self) -> f32 {
        2.0 * acos(self.w)
    }

    /// Returns `(axis, angle)` of the rotation (Godot
    /// `get_axis_angle`).
    pub fn get_axis_angle(self) -> (Vector3, f32) {
        let angle = 2.0 * acos(self.w);
        let r = 1.0 / (1.0 - self.w * self.w).sqrt();
        (Vector3::new(self.x * r, self.y * r, self.z * r), angle)
    }

    /// Rotates a vector by this quaternion (Godot `xform`).
    #[inline]
    pub fn xform(self, v: Vector3) -> Vector3 {
        let u = Vector3::new(self.x, self.y, self.z);
        let uv = u.cross(v);
        v + (uv * self.w + u.cross(uv)) * 2.0
    }

    /// Rotates a vector by the inverse quaternion (Godot `xform_inv`).
    #[inline]
    pub fn xform_inv(self, v: Vector3) -> Vector3 {
        self.inverse().xform(v)
    }
}

impl Default for Quaternion {
    #[inline]
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Add for Quaternion {
    type Output = Self;

    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self::new(
            self.x + rhs.x,
            self.y + rhs.y,
            self.z + rhs.z,
            self.w + rhs.w,
        )
    }
}

impl Sub for Quaternion {
    type Output = Self;

    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self::new(
            self.x - rhs.x,
            self.y - rhs.y,
            self.z - rhs.z,
            self.w - rhs.w,
        )
    }
}

impl Neg for Quaternion {
    type Output = Self;

    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z, -self.w)
    }
}

impl Mul for Quaternion {
    type Output = Self;

    fn mul(self, q: Self) -> Self {
        // Hamilton product (Godot `operator*=`).
        let xx = self.w * q.x + self.x * q.w + self.y * q.z - self.z * q.y;
        let yy = self.w * q.y + self.y * q.w + self.z * q.x - self.x * q.z;
        let zz = self.w * q.z + self.z * q.w + self.x * q.y - self.y * q.x;
        let w = self.w * q.w - self.x * q.x - self.y * q.y - self.z * q.z;
        Self::new(xx, yy, zz, w)
    }
}

impl Mul<f32> for Quaternion {
    type Output = Self;

    #[inline]
    fn mul(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s, self.w * s)
    }
}

impl Div<f32> for Quaternion {
    type Output = Self;

    #[inline]
    fn div(self, s: f32) -> Self {
        self * (1.0 / s)
    }
}

impl AddAssign for Quaternion {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl SubAssign for Quaternion {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl MulAssign for Quaternion {
    #[inline]
    fn mul_assign(&mut self, rhs: Self) {
        *self = *self * rhs;
    }
}

impl MulAssign<f32> for Quaternion {
    #[inline]
    fn mul_assign(&mut self, rhs: f32) {
        *self = *self * rhs;
    }
}

impl DivAssign<f32> for Quaternion {
    #[inline]
    fn div_assign(&mut self, rhs: f32) {
        *self = *self / rhs;
    }
}

impl Index<usize> for Quaternion {
    type Output = f32;

    fn index(&self, idx: usize) -> &f32 {
        match idx {
            0 => &self.x,
            1 => &self.y,
            2 => &self.z,
            3 => &self.w,
            _ => panic!("Quaternion index {idx} out of bounds (0..4)"),
        }
    }
}

impl IndexMut<usize> for Quaternion {
    fn index_mut(&mut self, idx: usize) -> &mut f32 {
        match idx {
            0 => &mut self.x,
            1 => &mut self.y,
            2 => &mut self.z,
            3 => &mut self.w,
            _ => panic!("Quaternion index {idx} out of bounds (0..4)"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{deg_to_rad, EulerOrder};

    const EPS: f32 = 1e-4;

    fn assert_q_approx(actual: Quaternion, expected: Quaternion) {
        assert!(
            (actual.x - expected.x).abs() <= EPS
                && (actual.y - expected.y).abs() <= EPS
                && (actual.z - expected.z).abs() <= EPS
                && (actual.w - expected.w).abs() <= EPS,
            "expected {expected:?}, got {actual:?}"
        );
    }

    #[test]
    fn identity_and_default() {
        assert_eq!(Quaternion::default(), Quaternion::IDENTITY);
        assert_eq!(Quaternion::IDENTITY.w, 1.0);
        let mut q = Quaternion::new(1.0, 2.0, 3.0, 4.0);
        assert_eq!(q[0], 1.0);
        q[1] = 5.0;
        assert_eq!(q.y, 5.0);
        assert!(std::panic::catch_unwind(|| q[4]).is_err());
    }

    #[test]
    fn axis_angle_round_trip() {
        let axis = Vector3::new(0.0, 1.0, 0.0);
        let q = Quaternion::from_axis_angle(axis, deg_to_rad(90.0));
        assert!(q.is_normalized());
        let (got_axis, got_angle) = q.get_axis_angle();
        assert_v3_approx(got_axis, axis);
        assert!((got_angle - deg_to_rad(90.0)).abs() <= EPS);
        // Zero axis -> all-zero quaternion (upstream).
        let zero_axis = Quaternion::from_axis_angle(Vector3::ZERO, 1.0);
        assert_eq!(zero_axis, Quaternion::new(0.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn shortest_arc() {
        let q = Quaternion::from_arc(Vector3::RIGHT, Vector3::UP);
        assert_v3_approx(q.xform(Vector3::RIGHT), Vector3::UP);
        // Same vector -> identity.
        let same = Quaternion::from_arc(Vector3::RIGHT, Vector3::RIGHT);
        assert_q_approx(same, Quaternion::IDENTITY);
        // Opposite vectors -> 180° around a perpendicular.
        let flip = Quaternion::from_arc(Vector3::RIGHT, Vector3::LEFT);
        assert_v3_approx(flip.xform(Vector3::RIGHT), Vector3::LEFT);
    }

    #[test]
    fn multiply_and_inverse() {
        let a = Quaternion::from_axis_angle(Vector3::UP, deg_to_rad(30.0));
        let b = Quaternion::from_axis_angle(Vector3::UP, deg_to_rad(45.0));
        let c = a * b;
        // Composition adds angles around the same axis.
        assert!((c.get_angle() - deg_to_rad(75.0)).abs() <= EPS);
        // q * q^-1 = identity.
        assert_q_approx(a * a.inverse(), Quaternion::IDENTITY);
        // xform composition matches quaternion product.
        let v = Vector3::new(1.0, 2.0, 3.0);
        assert_v3_approx((a * b).xform(v), a.xform(b.xform(v)));
    }

    #[test]
    fn euler_round_trip_yxz() {
        let euler = Vector3::new(0.3, -0.7, 1.1);
        let q = Quaternion::from_euler(euler);
        let back = q.get_euler(EulerOrder::YXZ);
        assert_v3_approx(back, euler);
    }

    #[test]
    fn slerp_endpoints() {
        let a = Quaternion::IDENTITY;
        let b = Quaternion::from_axis_angle(Vector3::UP, deg_to_rad(90.0));
        assert_q_approx(a.slerp(b, 0.0), a);
        assert_q_approx(a.slerp(b, 1.0), b);
        let mid = a.slerp(b, 0.5);
        assert!((mid.get_angle() - deg_to_rad(45.0)).abs() <= EPS);
        // slerpni agrees on endpoints.
        assert_q_approx(a.slerpni(b, 0.0), a);
        assert_q_approx(a.slerpni(b, 1.0), b);
    }

    #[test]
    fn log_exp_and_angle_to() {
        let q = Quaternion::from_axis_angle(Vector3::FORWARD, deg_to_rad(60.0));
        // log has w = 0; exp recovers the rotation.
        let l = q.log();
        assert!((l.w).abs() <= EPS);
        assert_q_approx(l.exp(), q);
        // Angle between q and identity equals the rotation angle.
        assert!((q.angle_to(Quaternion::IDENTITY) - deg_to_rad(60.0)).abs() <= EPS);
        // Near-identity log uses the 2*xyz branch.
        let near_id = Quaternion::IDENTITY;
        assert_q_approx(near_id.log(), Quaternion::new(0.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn arithmetic_ops() {
        let q = Quaternion::new(1.0, 2.0, 3.0, 4.0);
        let r = Quaternion::new(0.5, -1.0, 2.0, 0.0);
        assert_eq!(q + r, Quaternion::new(1.5, 1.0, 5.0, 4.0));
        assert_eq!(q - r, Quaternion::new(0.5, 3.0, 1.0, 4.0));
        assert_eq!(-q, Quaternion::new(-1.0, -2.0, -3.0, -4.0));
        assert_eq!(q * 2.0, Quaternion::new(2.0, 4.0, 6.0, 8.0));
        assert_q_approx(q / 2.0, Quaternion::new(0.5, 1.0, 1.5, 2.0));
        assert!(q.is_finite());
        assert!(q.is_same(q));
        assert!(q.is_equal_approx(q));
    }

    fn assert_v3_approx(actual: Vector3, expected: Vector3) {
        assert!(
            (actual.x - expected.x).abs() <= EPS
                && (actual.y - expected.y).abs() <= EPS
                && (actual.z - expected.z).abs() <= EPS,
            "expected {expected:?}, got {actual:?}"
        );
    }

    #[test]
    fn spherical_cubic_endpoints() {
        let a = Quaternion::IDENTITY;
        let b = Quaternion::from_axis_angle(Vector3::UP, deg_to_rad(90.0));
        let pre = Quaternion::from_axis_angle(Vector3::UP, deg_to_rad(-45.0));
        let post = Quaternion::from_axis_angle(Vector3::UP, deg_to_rad(135.0));
        let got0 = a.spherical_cubic_interpolate(b, pre, post, 0.0);
        assert_q_approx(got0, a);
        let got1 = a.spherical_cubic_interpolate(b, pre, post, 1.0);
        assert_q_approx(got1, b);
        let timed0 = a.spherical_cubic_interpolate_in_time(b, pre, post, 0.0, 1.0, 0.5, 1.5);
        assert_q_approx(timed0, a);
    }

    #[test]
    fn nearest_log_picks_phase() {
        let q = Quaternion::from_axis_angle(Vector3::UP, deg_to_rad(10.0));
        let ln = q.get_nearest_log(Quaternion::new(0.0, 0.1, 0.0, 0.0));
        // Log quaternion always has w = 0; the xyz length equals the
        // rotation angle (near 10° for a close neighbor).
        assert!((ln.w).abs() <= EPS);
        let angle = Vector3::new(ln.x, ln.y, ln.z).length();
        assert!((angle - deg_to_rad(10.0)).abs() <= deg_to_rad(1.0));
    }
}
