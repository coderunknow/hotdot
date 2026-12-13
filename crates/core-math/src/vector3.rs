//! `Vector3` / `Vector3i` — port of Godot `core/math/vector3.h`.
//!
//! `slerp`/`outer` delivered (Phase 1.1 D3). Deferred (documented in
//! `lib.rs`): octahedral encodings,
//! `project`/`refract`, `is_*_approx` helpers.
use core::ops::{
    Add, AddAssign, Div, DivAssign, Index, IndexMut, Mul, MulAssign, Neg, Sub, SubAssign,
};

/// 3D vector using 32-bit floating-point coordinates (Godot `Vector3`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vector3 {
    /// X axis coordinate.
    pub x: f32,
    /// Y axis coordinate.
    pub y: f32,
    /// Z axis coordinate.
    pub z: f32,
}

impl Vector3 {
    /// Zero vector `(0, 0, 0)`.
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
    /// One vector `(1, 1, 1)`.
    pub const ONE: Self = Self::new(1.0, 1.0, 1.0);
    /// Left unit vector `(-1, 0, 0)`.
    pub const LEFT: Self = Self::new(-1.0, 0.0, 0.0);
    /// Right unit vector `(1, 0, 0)`.
    pub const RIGHT: Self = Self::new(1.0, 0.0, 0.0);
    /// Up unit vector `(0, 1, 0)` (Godot's Y-up convention).
    pub const UP: Self = Self::new(0.0, 1.0, 0.0);
    /// Down unit vector `(0, -1, 0)`.
    pub const DOWN: Self = Self::new(0.0, -1.0, 0.0);
    /// Forward unit vector `(0, 0, -1)`.
    pub const FORWARD: Self = Self::new(0.0, 0.0, -1.0);
    /// Back unit vector `(0, 0, 1)`.
    pub const BACK: Self = Self::new(0.0, 0.0, 1.0);

    /// Creates a new `Vector3` from `x`, `y`, and `z`.
    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Returns the dot product of this vector and `other`.
    #[inline]
    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// Returns the cross product of this vector and `other`.
    #[inline]
    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    /// Returns the squared length of this vector.
    #[inline]
    pub fn length_squared(self) -> f32 {
        self.dot(self)
    }

    /// Returns the length (magnitude) of this vector.
    #[inline]
    pub fn length(self) -> f32 {
        self.length_squared().sqrt()
    }

    /// Returns the vector scaled to unit length; returns `Vector3::ZERO`
    /// for the zero vector (matching Godot's `normalized()`).
    #[inline]
    pub fn normalized(self) -> Self {
        // Matches Godot's normalize(): non-finite input falls back to zero.
        if !self.is_finite() {
            return Self::ZERO;
        }
        let l = self.length_squared();
        if l == 0.0 {
            return Self::ZERO;
        }
        self / l.sqrt()
    }

    /// Returns a copy of this vector limited to a maximum length of
    /// `max_length`, preserving direction.
    #[inline]
    pub fn limit_length(self, max_length: f32) -> Self {
        let l = self.length();
        if l > 0.0 && max_length < l {
            return self * (max_length / l);
        }
        self
    }

    /// Returns the squared distance between this vector and `to`.
    #[inline]
    pub fn distance_squared_to(self, to: Self) -> f32 {
        (self - to).length_squared()
    }

    /// Returns the distance between this vector and `to`.
    #[inline]
    pub fn distance_to(self, to: Self) -> f32 {
        (self - to).length()
    }

    /// Returns the angle (in radians) between this vector and `to`.
    #[inline]
    pub fn angle_to(self, to: Self) -> f32 {
        self.cross(to).length().atan2(self.dot(to))
    }

    /// Returns the angle (in radians) pointing from this vector to `to`.
    #[inline]
    pub fn angle_to_point(self, to: Self) -> f32 {
        (to.y - self.y).atan2(to.x - self.x)
    }

    /// Returns the component-wise minimum of this vector and `other`.
    #[inline]
    pub fn min(self, other: Self) -> Self {
        Self::new(
            self.x.min(other.x),
            self.y.min(other.y),
            self.z.min(other.z),
        )
    }

    /// Returns the component-wise maximum of this vector and `other`.
    #[inline]
    pub fn max(self, other: Self) -> Self {
        Self::new(
            self.x.max(other.x),
            self.y.max(other.y),
            self.z.max(other.z),
        )
    }

    /// Returns a vector with the absolute value of each component.
    #[inline]
    pub fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs(), self.z.abs())
    }

    /// Rounds each component down to the nearest integer (`floor`).
    #[inline]
    pub fn floor(self) -> Self {
        Self::new(self.x.floor(), self.y.floor(), self.z.floor())
    }

    /// Rounds each component up to the nearest integer (`ceil`).
    #[inline]
    pub fn ceil(self) -> Self {
        Self::new(self.x.ceil(), self.y.ceil(), self.z.ceil())
    }

    /// Rounds each component to the nearest integer, halves away from zero
    /// (`roundf`, matching `Math::round`).
    #[inline]
    pub fn round(self) -> Self {
        Self::new(self.x.round(), self.y.round(), self.z.round())
    }

    /// Returns a vector with each component set to `-1.0`, `0.0`, or `1.0`
    /// by sign. `-0.0` maps to `0.0` (matches Godot's `Math::signf`).
    #[inline]
    pub fn sign(self) -> Self {
        fn signf(v: f32) -> f32 {
            if v > 0.0 {
                1.0
            } else if v < 0.0 {
                -1.0
            } else {
                0.0
            }
        }
        Self::new(signf(self.x), signf(self.y), signf(self.z))
    }

    /// Returns the result of linear interpolation between this vector and
    /// `to` by weight `weight` (`a + (b - a) * w` per component, matching
    /// `Math::lerp`).
    #[inline]
    pub fn lerp(self, to: Self, weight: f32) -> Self {
        Self::new(
            self.x + (to.x - self.x) * weight,
            self.y + (to.y - self.y) * weight,
            self.z + (to.z - self.z) * weight,
        )
    }

    /// Moves this vector toward `to` by the maximum distance `delta`,
    /// returning `to` when within `delta` (or when the distance is zero).
    #[inline]
    pub fn move_toward(self, to: Self, delta: f32) -> Self {
        let diff = to - self;
        let dist = diff.length();
        if dist <= delta || dist == 0.0 {
            return to;
        }
        self + diff / dist * delta
    }

    /// Returns this vector rotated around `axis` by `angle` radians
    /// (Rodrigues' rotation formula; `axis` is used as-is, matching Godot's
    /// `Vector3::rotate`).
    #[inline]
    pub fn rotate(self, axis: Self, angle: f32) -> Self {
        let (sin_a, cos_a) = (angle.sin(), angle.cos());
        self * cos_a + axis.cross(self) * sin_a + axis * axis.dot(self) * (1.0 - cos_a)
    }

    /// Returns this vector reflected around the plane normal `normal`
    /// (`v - 2 (v·n) n`, matching Godot's `Vector3::reflect`).
    #[inline]
    pub fn reflect(self, normal: Self) -> Self {
        self - normal * (2.0 * self.dot(normal))
    }

    /// Returns this vector snapped to a multiple of `step` per component;
    /// components are unchanged when `step == 0.0` (matches `Math::snapped`).
    #[inline]
    pub fn snapped(self, step: f32) -> Self {
        fn snap(v: f32, step: f32) -> f32 {
            if step != 0.0 {
                (v / step + 0.5).floor() * step
            } else {
                v
            }
        }
        Self::new(snap(self.x, step), snap(self.y, step), snap(self.z, step))
    }

    /// Returns `true` when all components are exactly `0.0`.
    #[inline]
    pub fn is_zero(self) -> bool {
        self.x == 0.0 && self.y == 0.0 && self.z == 0.0
    }

    /// Returns any vector perpendicular to `self` (Godot
    /// `Vector3::get_any_perpendicular`): crosses with `RIGHT` or `UP`,
    /// whichever has the greater angle to this vector; a zero vector
    /// yields zero (upstream `ERR_FAIL` behavior).
    #[inline]
    pub fn get_any_perpendicular(self) -> Self {
        if self.is_zero_approx() {
            return Self::ZERO;
        }
        let ref_vec = if self.x.abs() <= self.y.abs() && self.x.abs() <= self.z.abs() {
            Self::RIGHT
        } else {
            Self::UP
        };
        self.cross(ref_vec).normalized()
    }

    /// Componentwise approximate equality (Godot `Vector3::is_equal_approx`).
    #[inline]
    pub fn is_equal_approx(self, other: Self) -> bool {
        crate::math::is_equal_approx(self.x, other.x)
            && crate::math::is_equal_approx(self.y, other.y)
            && crate::math::is_equal_approx(self.z, other.z)
    }

    /// Returns `true` when the vector is unit length within
    /// `UNIT_EPSILON` (Godot `Vector3::is_normalized`).
    #[inline]
    pub fn is_normalized(self) -> bool {
        // Uses length_squared like upstream to stay more stringent.
        crate::math::is_equal_approx_with_tol(self.length_squared(), 1.0, crate::math::UNIT_EPSILON)
    }

    /// Returns the componentwise reciprocal (Godot `Vector3::inverse`).
    #[inline]
    pub fn inverse(self) -> Self {
        Self::new(1.0 / self.x, 1.0 / self.y, 1.0 / self.z)
    }

    /// Componentwise exact equality with NaN equal to NaN (Godot
    /// `Vector3::is_same`).
    #[inline]
    pub fn is_same(self, other: Self) -> bool {
        crate::math::is_same(self.x, other.x)
            && crate::math::is_same(self.y, other.y)
            && crate::math::is_same(self.z, other.z)
    }

    /// Returns `true` when all components are finite (Godot
    /// `Vector3::is_finite`).
    #[inline]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    /// Returns `true` when all components are within `CMP_EPSILON` of zero
    /// (Godot `Vector3::is_zero_approx`).
    #[inline]
    pub fn is_zero_approx(self) -> bool {
        crate::math::is_zero_approx(self.x)
            && crate::math::is_zero_approx(self.y)
            && crate::math::is_zero_approx(self.z)
    }

    /// Cubic interpolation between `self` and `to` with tangents `pre_a`
    /// and `post_b` (Godot `Vector3::cubic_interpolate`).
    #[inline]
    pub fn cubic_interpolate(self, to: Self, pre_a: Self, post_b: Self, weight: f32) -> Self {
        Self::new(
            crate::math::cubic_interpolate(self.x, to.x, pre_a.x, post_b.x, weight),
            crate::math::cubic_interpolate(self.y, to.y, pre_a.y, post_b.y, weight),
            crate::math::cubic_interpolate(self.z, to.z, pre_a.z, post_b.z, weight),
        )
    }

    /// Spherical interpolation between directions, preserving the
    /// interpolated length (Godot `Vector3::slerp`). Zero-length or
    /// collinear inputs fall back to `lerp` (upstream `unlikely`
    /// branches).
    pub fn slerp(self, to: Self, weight: f32) -> Self {
        let start_length_sq = self.length_squared();
        let end_length_sq = to.length_squared();
        if start_length_sq == 0.0 || end_length_sq == 0.0 {
            return self.lerp(to, weight);
        }
        let axis = self.cross(to);
        let axis_length_sq = axis.length_squared();
        if axis_length_sq == 0.0 {
            return self.lerp(to, weight);
        }
        let axis = axis / axis_length_sq.sqrt();
        let start_length = start_length_sq.sqrt();
        let result_length = crate::math::lerp(start_length, end_length_sq.sqrt(), weight);
        let angle = self.angle_to(to);
        self.rotate(axis, angle * weight) * (result_length / start_length)
    }

    /// Dyadic product (Godot `Vector3::outer`): rows `v_i * with_j`.
    pub fn outer(self, with: Self) -> crate::basis::Basis {
        crate::basis::Basis::from_elements(
            self.x * with.x,
            self.x * with.y,
            self.x * with.z,
            self.y * with.x,
            self.y * with.y,
            self.y * with.z,
            self.z * with.x,
            self.z * with.y,
            self.z * with.z,
        )
    }
}

impl Add for Vector3 {
    type Output = Self;

    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

impl Sub for Vector3 {
    type Output = Self;

    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

impl Neg for Vector3 {
    type Output = Self;

    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

/// Component-wise multiplication (Godot `Vector3 * Vector3`).
impl Mul for Vector3 {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: Self) -> Self {
        Self::new(self.x * rhs.x, self.y * rhs.y, self.z * rhs.z)
    }
}

/// Component-wise division (Godot `Vector3 / Vector3`).
impl Div for Vector3 {
    type Output = Self;

    #[inline]
    fn div(self, rhs: Self) -> Self {
        Self::new(self.x / rhs.x, self.y / rhs.y, self.z / rhs.z)
    }
}

impl Mul<f32> for Vector3 {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: f32) -> Self {
        Self::new(self.x * rhs, self.y * rhs, self.z * rhs)
    }
}

impl Div<f32> for Vector3 {
    type Output = Self;

    #[inline]
    fn div(self, rhs: f32) -> Self {
        Self::new(self.x / rhs, self.y / rhs, self.z / rhs)
    }
}

/// Scalar-times-vector (Godot `float * Vector3`).
impl Mul<Vector3> for f32 {
    type Output = Vector3;

    #[inline]
    fn mul(self, rhs: Vector3) -> Vector3 {
        rhs * self
    }
}

impl AddAssign for Vector3 {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl SubAssign for Vector3 {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl MulAssign<f32> for Vector3 {
    #[inline]
    fn mul_assign(&mut self, rhs: f32) {
        *self = *self * rhs;
    }
}

impl DivAssign<f32> for Vector3 {
    #[inline]
    fn div_assign(&mut self, rhs: f32) {
        *self = *self / rhs;
    }
}

// Componentwise compound ops (Godot `operator*=` / `operator/=` with
// `Vector3`), used by `Basis::scale` and `Transform3D::scale`.
impl MulAssign<Vector3> for Vector3 {
    #[inline]
    fn mul_assign(&mut self, rhs: Vector3) {
        *self = *self * rhs;
    }
}

impl DivAssign<Vector3> for Vector3 {
    #[inline]
    fn div_assign(&mut self, rhs: Vector3) {
        *self = *self / rhs;
    }
}

/// Element access as `v[0]` = `x`, `v[1]` = `y`, `v[2]` = `z`
/// (Godot `operator[]`). Panics on out-of-range indices.
impl Index<usize> for Vector3 {
    type Output = f32;

    #[inline]
    fn index(&self, index: usize) -> &f32 {
        match index {
            0 => &self.x,
            1 => &self.y,
            2 => &self.z,
            _ => panic!("Vector3 index out of bounds: {index}"),
        }
    }
}

impl IndexMut<usize> for Vector3 {
    #[inline]
    fn index_mut(&mut self, index: usize) -> &mut f32 {
        match index {
            0 => &mut self.x,
            1 => &mut self.y,
            2 => &mut self.z,
            _ => panic!("Vector3 index out of bounds: {index}"),
        }
    }
}

impl From<(f32, f32, f32)> for Vector3 {
    #[inline]
    fn from((x, y, z): (f32, f32, f32)) -> Self {
        Self::new(x, y, z)
    }
}

/// 3D vector using 32-bit integer coordinates (Godot `Vector3i`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Vector3i {

    /// X axis coordinate.
    pub x: i32,
    /// Y axis coordinate.
    pub y: i32,
    /// Z axis coordinate.
    pub z: i32,
}

impl Vector3i {
    /// Zero vector `(0, 0, 0)`.
    pub const ZERO: Self = Self::new(0, 0, 0);
    /// One vector `(1, 1, 1)`.
    pub const ONE: Self = Self::new(1, 1, 1);
    /// Left unit vector `(-1, 0, 0)`.
    pub const LEFT: Self = Self::new(-1, 0, 0);
    /// Right unit vector `(1, 0, 0)`.
    pub const RIGHT: Self = Self::new(1, 0, 0);
    /// Up unit vector `(0, 1, 0)`.
    pub const UP: Self = Self::new(0, 1, 0);
    /// Down unit vector `(0, -1, 0)`.
    pub const DOWN: Self = Self::new(0, -1, 0);
    /// Forward unit vector `(0, 0, -1)`.
    pub const FORWARD: Self = Self::new(0, 0, -1);
    /// Back unit vector `(0, 0, 1)`.
    pub const BACK: Self = Self::new(0, 0, 1);

    /// Creates a new `Vector3i` from `x`, `y`, and `z`.
    #[inline]
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// Returns the dot product of this vector and `other` as `i64`
    /// (widened multiply, matching Godot's integer dot products).
    #[inline]
    pub fn dot(self, other: Self) -> i64 {
        i64::from(self.x) * i64::from(other.x)
            + i64::from(self.y) * i64::from(other.y)
            + i64::from(self.z) * i64::from(other.z)
    }

    /// Returns the squared length of this vector as `i64`.
    #[inline]
    pub fn length_squared(self) -> i64 {
        self.dot(self)
    }

    /// Returns the length (magnitude) of this vector as `f32`.
    #[inline]
    pub fn length(self) -> f32 {
        (self.length_squared() as f32).sqrt()
    }

    /// Returns this vector scaled to unit length as `Vector3`; returns
    /// `Vector3::ZERO` for the zero vector.
    #[inline]
    pub fn normalized(self) -> Vector3 {
        let l = self.length();
        if l == 0.0 {
            return Vector3::ZERO;
        }
        Vector3::new(self.x as f32 / l, self.y as f32 / l, self.z as f32 / l)
    }

    /// Returns the distance between this vector and `to` as `f32`.
    #[inline]
    pub fn distance_to(self, to: Self) -> f32 {
        let a = Vector3::new(self.x as f32, self.y as f32, self.z as f32);
        let b = Vector3::new(to.x as f32, to.y as f32, to.z as f32);
        a.distance_to(b)
    }

    /// Returns the component-wise minimum of this vector and `other`.
    #[inline]
    pub fn min(self, other: Self) -> Self {
        Self::new(
            self.x.min(other.x),
            self.y.min(other.y),
            self.z.min(other.z),
        )
    }

    /// Returns the component-wise maximum of this vector and `other`.
    #[inline]
    pub fn max(self, other: Self) -> Self {
        Self::new(
            self.x.max(other.x),
            self.y.max(other.y),
            self.z.max(other.z),
        )
    }

    /// Returns a vector with the absolute value of each component.
    #[inline]
    pub fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs(), self.z.abs())
    }

    /// Returns a vector with each component set to `-1`, `0`, or `1` by sign.
    #[inline]
    pub fn sign(self) -> Self {
        Self::new(self.x.signum(), self.y.signum(), self.z.signum())
    }
}

impl Add for Vector3i {
    type Output = Self;

    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

impl Sub for Vector3i {
    type Output = Self;

    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

impl Neg for Vector3i {
    type Output = Self;

    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

/// Component-wise multiplication (Godot `Vector3i * Vector3i`).
impl Mul for Vector3i {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: Self) -> Self {
        Self::new(self.x * rhs.x, self.y * rhs.y, self.z * rhs.z)
    }
}

/// Component-wise division, truncating toward zero (Godot `Vector3i /
/// Vector3i`).
impl Div for Vector3i {
    type Output = Self;

    #[inline]
    fn div(self, rhs: Self) -> Self {
        Self::new(self.x / rhs.x, self.y / rhs.y, self.z / rhs.z)
    }
}

impl Mul<i32> for Vector3i {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: i32) -> Self {
        Self::new(self.x * rhs, self.y * rhs, self.z * rhs)
    }
}

impl Div<i32> for Vector3i {
    type Output = Self;

    #[inline]
    fn div(self, rhs: i32) -> Self {
        Self::new(self.x / rhs, self.y / rhs, self.z / rhs)
    }
}

/// Integer-scalar-times-vector (Godot `int * Vector3i`).
impl Mul<Vector3i> for i32 {
    type Output = Vector3i;

    #[inline]
    fn mul(self, rhs: Vector3i) -> Vector3i {
        rhs * self
    }
}

impl AddAssign for Vector3i {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl SubAssign for Vector3i {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

/// Element access as `v[0]` = `x`, `v[1]` = `y`, `v[2]` = `z`. Panics on
/// out-of-range indices (Godot crashes on invalid access).
impl Index<usize> for Vector3i {
    type Output = i32;

    #[inline]
    fn index(&self, index: usize) -> &i32 {
        match index {
            0 => &self.x,
            1 => &self.y,
            2 => &self.z,
            _ => panic!("Vector3i index out of bounds: {index}"),
        }
    }
}

/// Truncating conversion from `Vector3` (Godot `Vector3i(Vector3)`), matching
/// C++ `float → int32` truncation toward zero; saturating instead of UB for
/// out-of-range inputs (documented divergence, see `lib.rs`).
impl From<Vector3> for Vector3i {
    #[inline]
    fn from(v: Vector3) -> Self {
        Self::new(v.x as i32, v.y as i32, v.z as i32)
    }
}

/// Widening conversion from `Vector3i` (Godot `Vector3(Vector3i)`).
impl From<Vector3i> for Vector3 {
    #[inline]
    fn from(v: Vector3i) -> Self {
        Self::new(v.x as f32, v.y as f32, v.z as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f32 = 1e-6;

    fn assert_f32_approx(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() <= EPS,
            "expected {expected}, got {actual}"
        );
    }

    fn assert_v3_approx(actual: Vector3, expected: Vector3) {
        assert_f32_approx(actual.x, expected.x);
        assert_f32_approx(actual.y, expected.y);
        assert_f32_approx(actual.z, expected.z);
    }

    #[test]
    fn constructors_and_constants() {
        let v = Vector3::new(1.5, -2.5, 3.75);
        assert_eq!((v.x, v.y, v.z), (1.5, -2.5, 3.75));
        assert_eq!(Vector3::ZERO, Vector3::new(0.0, 0.0, 0.0));
        assert_eq!(Vector3::ONE, Vector3::new(1.0, 1.0, 1.0));
        assert_eq!(Vector3::LEFT, Vector3::new(-1.0, 0.0, 0.0));
        assert_eq!(Vector3::RIGHT, Vector3::new(1.0, 0.0, 0.0));
        // Y-up in 3D (unlike screen-space Vector2::UP).
        assert_eq!(Vector3::UP, Vector3::new(0.0, 1.0, 0.0));
        assert_eq!(Vector3::DOWN, Vector3::new(0.0, -1.0, 0.0));
        assert_eq!(Vector3::FORWARD, Vector3::new(0.0, 0.0, -1.0));
        assert_eq!(Vector3::BACK, Vector3::new(0.0, 0.0, 1.0));
        assert_eq!(Vector3::default(), Vector3::ZERO);
        assert_eq!(Vector3::from((1.0, 2.0, 3.0)), Vector3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn arithmetic_operators() {
        let a = Vector3::new(1.0, 2.0, 3.0);
        let b = Vector3::new(4.0, 5.0, 6.0);
        assert_eq!(a + b, Vector3::new(5.0, 7.0, 9.0));
        assert_eq!(b - a, Vector3::new(3.0, 3.0, 3.0));
        assert_eq!(-a, Vector3::new(-1.0, -2.0, -3.0));
        assert_eq!(a * b, Vector3::new(4.0, 10.0, 18.0));
        assert_eq!(b / a, Vector3::new(4.0, 2.5, 2.0));
        assert_eq!(a * 2.0, Vector3::new(2.0, 4.0, 6.0));
        assert_eq!(2.0 * a, Vector3::new(2.0, 4.0, 6.0));
        assert_eq!(b / 2.0, Vector3::new(2.0, 2.5, 3.0));
    }

    #[test]
    fn assign_operators() {
        let mut v = Vector3::new(1.0, 2.0, 3.0);
        v += Vector3::new(1.0, 1.0, 1.0);
        assert_eq!(v, Vector3::new(2.0, 3.0, 4.0));
        v -= Vector3::new(1.0, 1.0, 1.0);
        assert_eq!(v, Vector3::new(1.0, 2.0, 3.0));
        v *= 2.0;
        assert_eq!(v, Vector3::new(2.0, 4.0, 6.0));
        v /= 2.0;
        assert_eq!(v, Vector3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn dot_and_cross() {
        let a = Vector3::new(1.0, 2.0, 3.0);
        let b = Vector3::new(4.0, 5.0, 6.0);
        assert_f32_approx(a.dot(b), 32.0);
        assert_eq!(a.cross(b), Vector3::new(-3.0, 6.0, -3.0));
        // Orthogonality: cross is perpendicular to both inputs.
        let c = a.cross(b);
        assert_f32_approx(c.dot(a), 0.0);
        assert_f32_approx(c.dot(b), 0.0);
        // Right-handed basis: X cross Y = +Z (Godot BACK).
        assert_eq!(Vector3::RIGHT.cross(Vector3::UP), Vector3::BACK);
    }

    #[test]
    fn length_and_distance() {
        let v = Vector3::new(2.0, 3.0, 6.0);
        assert_f32_approx(v.length_squared(), 49.0);
        assert_f32_approx(v.length(), 7.0);
        assert_f32_approx(Vector3::ZERO.distance_to(v), 7.0);
        assert_f32_approx(v.distance_squared_to(Vector3::ZERO), 49.0);
    }

    #[test]
    fn normalized_behavior() {
        assert_v3_approx(
            Vector3::new(10.0, 0.0, 0.0).normalized(),
            Vector3::new(1.0, 0.0, 0.0),
        );
        assert_v3_approx(
            Vector3::new(2.0, 3.0, 6.0).normalized(),
            Vector3::new(2.0 / 7.0, 3.0 / 7.0, 6.0 / 7.0),
        );
        assert_eq!(Vector3::ZERO.normalized(), Vector3::ZERO);
        let n = Vector3::new(1.0, 1.0, 1.0).normalized();
        assert_v3_approx(n.normalized(), n);
    }

    #[test]
    fn limit_length_behavior() {
        assert_v3_approx(
            Vector3::new(0.5, 0.0, 0.0).limit_length(1.0),
            Vector3::new(0.5, 0.0, 0.0),
        );
        assert_v3_approx(
            Vector3::new(10.0, 0.0, 0.0).limit_length(2.0),
            Vector3::new(2.0, 0.0, 0.0),
        );
        assert_eq!(Vector3::ZERO.limit_length(1.0), Vector3::ZERO);
    }

    #[test]
    fn angles() {
        assert_f32_approx(
            Vector3::RIGHT.angle_to(Vector3::UP),
            core::f32::consts::FRAC_PI_2,
        );
        assert_f32_approx(Vector3::RIGHT.angle_to(Vector3::RIGHT), 0.0);
        // Angle magnitude via |cross| / dot (acute angles only).
        let a = Vector3::new(1.0, 0.0, 0.0);
        let b = Vector3::new(1.0, 1.0, 0.0).normalized();
        assert_f32_approx(a.angle_to(b), core::f32::consts::FRAC_PI_4);
        assert_f32_approx(
            Vector3::ZERO.angle_to_point(Vector3::new(1.0, 1.0, 0.0)),
            core::f32::consts::FRAC_PI_4,
        );
    }

    #[test]
    fn min_max_abs_sign() {
        let a = Vector3::new(-1.0, 5.0, 0.0);
        let b = Vector3::new(3.0, -2.0, 7.0);
        assert_eq!(a.min(b), Vector3::new(-1.0, -2.0, 0.0));
        assert_eq!(a.max(b), Vector3::new(3.0, 5.0, 7.0));
        assert_eq!(a.abs(), Vector3::new(1.0, 5.0, 0.0));
        assert_eq!(
            Vector3::new(-2.0, 0.0, 3.0).sign(),
            Vector3::new(-1.0, 0.0, 1.0)
        );
        // -0.0 maps to 0.0 (Math::signf).
        assert_eq!(Vector3::new(-0.0, 0.0, -0.0).sign(), Vector3::ZERO);
    }

    #[test]
    fn rounding() {
        let v = Vector3::new(-1.5, 2.5, -2.5);
        assert_eq!(v.round(), Vector3::new(-2.0, 3.0, -3.0));
        assert_eq!(v.floor(), Vector3::new(-2.0, 2.0, -3.0));
        assert_eq!(v.ceil(), Vector3::new(-1.0, 3.0, -2.0));
    }

    #[test]
    fn lerp_and_move_toward() {
        let a = Vector3::ZERO;
        let b = Vector3::new(10.0, 20.0, 30.0);
        assert_v3_approx(a.lerp(b, 0.0), a);
        assert_v3_approx(a.lerp(b, 1.0), b);
        assert_v3_approx(a.lerp(b, 0.5), Vector3::new(5.0, 10.0, 15.0));
        assert_v3_approx(
            a.move_toward(b, 5.0),
            Vector3::new(5.0, 10.0, 15.0).normalized() * 5.0,
        );
        assert_v3_approx(a.move_toward(b, 1000.0), b);
        assert_v3_approx(a.move_toward(a, 1.0), a);
    }

    #[test]
    fn rotate_and_reflect() {
        // Rotate X around Z by +90° -> Y (right-handed).
        let r = Vector3::RIGHT.rotate(Vector3::BACK, core::f32::consts::FRAC_PI_2);
        assert_v3_approx(r, Vector3::UP);
        // Rotate FORWARD around +Y by 90° -> LEFT (right-handed).
        let r2 = Vector3::FORWARD.rotate(Vector3::UP, core::f32::consts::FRAC_PI_2);
        assert_v3_approx(r2, Vector3::LEFT);
        // Reflect: (1,1,0) across Y normal -> (1,-1,0).
        let refl = Vector3::new(1.0, 1.0, 0.0).reflect(Vector3::UP);
        assert_v3_approx(refl, Vector3::new(1.0, -1.0, 0.0));
    }

    #[test]
    fn snapped_behavior() {
        assert_v3_approx(
            Vector3::new(1.4, -1.6, 2.0).snapped(1.0),
            Vector3::new(1.0, -2.0, 2.0),
        );
        assert_v3_approx(
            Vector3::new(0.3, 0.4, 0.5).snapped(0.0),
            Vector3::new(0.3, 0.4, 0.5),
        );
    }

    #[test]
    fn indexing_and_zero_check() {
        let v = Vector3::new(7.0, 9.0, 11.0);
        assert_eq!(v[0], 7.0);
        assert_eq!(v[1], 9.0);
        assert_eq!(v[2], 11.0);
        assert!(Vector3::ZERO.is_zero());
        assert!(!v.is_zero());
        let result = std::panic::catch_unwind(|| v[3]);
        assert!(result.is_err());
    }

    #[test]
    fn vector3i_constructors_and_arithmetic() {
        let v = Vector3i::new(3, -4, 5);
        assert_eq!((v.x, v.y, v.z), (3, -4, 5));
        assert_eq!(Vector3i::ZERO, Vector3i::new(0, 0, 0));
        assert_eq!(Vector3i::UP, Vector3i::new(0, 1, 0));
        assert_eq!(Vector3i::FORWARD, Vector3i::new(0, 0, -1));
        let a = Vector3i::new(1, 2, 3);
        let b = Vector3i::new(4, 5, 6);
        assert_eq!(a + b, Vector3i::new(5, 7, 9));
        assert_eq!(b - a, Vector3i::new(3, 3, 3));
        assert_eq!(-a, Vector3i::new(-1, -2, -3));
        assert_eq!(a * b, Vector3i::new(4, 10, 18));
        assert_eq!(b / a, Vector3i::new(4, 2, 2));
        assert_eq!(a * 3, Vector3i::new(3, 6, 9));
        assert_eq!(3 * a, Vector3i::new(3, 6, 9));
        // Truncating division toward zero.
        assert_eq!(
            Vector3i::new(-7, 7, -9) / Vector3i::new(2, -2, 2),
            Vector3i::new(-3, -3, -4)
        );
        let mut v = Vector3i::new(1, 1, 1);
        v += Vector3i::new(1, 2, 3);
        assert_eq!(v, Vector3i::new(2, 3, 4));
        v -= Vector3i::new(1, 1, 1);
        assert_eq!(v, Vector3i::new(1, 2, 3));
    }

    #[test]
    fn vector3i_dot_length_normalized_distance() {
        let a = Vector3i::new(2, 3, 6);
        assert_eq!(a.length_squared(), 49);
        assert_eq!(a.dot(Vector3i::new(1, 0, 0)), 2);
        assert_f32_approx(a.length(), 7.0);
        assert_v3_approx(
            a.normalized(),
            Vector3::new(2.0 / 7.0, 3.0 / 7.0, 6.0 / 7.0),
        );
        assert_eq!(Vector3i::ZERO.normalized(), Vector3::ZERO);
        assert_f32_approx(Vector3i::ZERO.distance_to(Vector3i::new(3, 4, 0)), 5.0);
    }

    #[test]
    fn vector3i_min_max_abs_sign_and_conversions() {
        let a = Vector3i::new(-1, 5, 0);
        let b = Vector3i::new(3, -2, 7);
        assert_eq!(a.min(b), Vector3i::new(-1, -2, 0));
        assert_eq!(a.max(b), Vector3i::new(3, 5, 7));
        assert_eq!(a.abs(), Vector3i::new(1, 5, 0));
        assert_eq!(Vector3i::new(-3, 0, 2).sign(), Vector3i::new(-1, 0, 1));
        // Truncating Vector3 -> Vector3i; widening back.
        assert_eq!(
            Vector3i::from(Vector3::new(1.9, -1.9, 0.5)),
            Vector3i::new(1, -1, 0)
        );
        assert_eq!(
            Vector3::from(Vector3i::new(2, -3, 4)),
            Vector3::new(2.0, -3.0, 4.0)
        );
    }

    #[test]
    fn vector3i_indexing() {
        let v = Vector3i::new(7, 9, 11);
        assert_eq!(v[0], 7);
        assert_eq!(v[1], 9);
        assert_eq!(v[2], 11);
        let result = std::panic::catch_unwind(|| v[4]);
        assert!(result.is_err());
    }

    #[test]
    fn slerp_endpoints_and_fallbacks() {
        let a = Vector3::new(1.0, 0.0, 0.0);
        let b = Vector3::new(0.0, 1.0, 0.0);
        assert_eq!(a.slerp(b, 0.0), a);
        let end = a.slerp(b, 1.0);
        assert!((end - b).length() <= 1e-6, "got {end:?}");
        // Quarter turn lands on the diagonal with unit length.
        let mid = a.slerp(b, 0.5);
        assert!((mid.length() - 1.0).abs() <= 1e-5, "len {}", mid.length());
        assert!((mid.x - mid.y).abs() <= 1e-5, "got {mid:?}");
        // Zero-length and collinear inputs fall back to lerp.
        assert_eq!(Vector3::ZERO.slerp(b, 0.5), Vector3::ZERO.lerp(b, 0.5));
        let col = a.slerp(a * 3.0, 0.5);
        assert_eq!(col, a.lerp(a * 3.0, 0.5));
    }

    #[test]
    fn outer_is_dyadic() {
        let v = Vector3::new(1.0, 2.0, 3.0);
        let w = Vector3::new(4.0, 5.0, 6.0);
        let m = v.outer(w);
        // rows[i] = v_i * w
        assert_eq!(m.rows[0], Vector3::new(4.0, 5.0, 6.0));
        assert_eq!(m.rows[1], Vector3::new(8.0, 10.0, 12.0));
        assert_eq!(m.rows[2], Vector3::new(12.0, 15.0, 18.0));
        // Rank-1: M * anything is parallel to v.
        let mv = m.xform(w);
        assert!((mv - v * (w.dot(w))).length() <= 1e-4, "got {mv:?}");
    }
}
