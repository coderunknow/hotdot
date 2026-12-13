use core::ops::{Add, AddAssign, Div, DivAssign, Index, Mul, MulAssign, Neg, Sub, SubAssign};

/// 2D vector using 32-bit floating-point coordinates (Godot `Vector2`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vector2 {
    /// X axis coordinate.
    pub x: f32,
    /// Y axis coordinate.
    pub y: f32,
}

impl Vector2 {
    /// Zero vector `(0, 0)`.
    pub const ZERO: Self = Self::new(0.0, 0.0);
    /// One vector `(1, 1)`.
    pub const ONE: Self = Self::new(1.0, 1.0);
    /// Left unit vector `(-1, 0)`.
    pub const LEFT: Self = Self::new(-1.0, 0.0);
    /// Right unit vector `(1, 0)`.
    pub const RIGHT: Self = Self::new(1.0, 0.0);
    /// Up unit vector `(0, -1)` (Godot's screen-space convention).
    pub const UP: Self = Self::new(0.0, -1.0);
    /// Down unit vector `(0, 1)`.
    pub const DOWN: Self = Self::new(0.0, 1.0);

    /// Creates a new `Vector2` from `x` and `y`.
    #[inline]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Returns the dot product of this vector and `other`.
    #[inline]
    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y
    }

    /// Returns the Z component of the 3D cross product of this vector and
    /// `other` (2D cross product scalar).
    #[inline]
    pub fn cross(self, other: Self) -> f32 {
        self.x * other.y - self.y * other.x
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

    /// Returns the vector scaled to unit length; returns `Vector2::ZERO`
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
    /// `max_length` (default `1.0`), preserving direction.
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

    /// Returns the angle (in radians) of this vector relative to the X axis
    /// (`atan2(y, x)`).
    #[inline]
    pub fn angle(self) -> f32 {
        self.y.atan2(self.x)
    }

    /// Returns the angle (in radians) between this vector and `to`.
    #[inline]
    pub fn angle_to(self, to: Self) -> f32 {
        self.cross(to).atan2(self.dot(to))
    }

    /// Returns the angle (in radians) pointing from this vector to `to`.
    #[inline]
    pub fn angle_to_point(self, to: Self) -> f32 {
        (to.y - self.y).atan2(to.x - self.x)
    }

    /// Returns the angle of this vector in radians (Godot `Vector2::angle`).
    #[inline]
    pub fn angle(self) -> f32 {
        self.y.atan2(self.x)
    }

    /// Returns a copy of this vector rotated by `by` radians (Godot
    /// `Vector2::rotated`).
    #[inline]
    pub fn rotated(self, by: f32) -> Self {
        let sine = by.sin();
        let cosi = by.cos();
        Self::new(self.x * cosi - self.y * sine, self.x * sine + self.y * cosi)
    }

    /// Returns the unit vector pointing at `radians` (Godot
    /// `Vector2::from_angle`).
    #[inline]
    pub fn from_angle(radians: f32) -> Self {
        Self::new(radians.cos(), radians.sin())
    }

    /// Spherical interpolation toward `to` (Godot `Vector2::slerp`):
    /// rotates by the interpolated angle while lerping the length;
    /// zero-length inputs fall back to [`lerp`](Self::lerp).
    #[inline]
    pub fn slerp(self, to: Self, weight: f32) -> Self {
        let start_length_sq = self.length_squared();
        let end_length_sq = to.length_squared();
        if start_length_sq == 0.0 || end_length_sq == 0.0 {
            return self.lerp(to, weight);
        }
        let start_length = start_length_sq.sqrt();
        let result_length = crate::math::lerp(start_length, end_length_sq.sqrt(), weight);
        let angle = self.angle_to(to);
        self.rotated(angle * weight) * (result_length / start_length)
    }

    /// Cubic interpolation between `self` and `to` with tangents `pre_a`
    /// and `post_b` (Godot `Vector2::cubic_interpolate`).
    #[inline]
    pub fn cubic_interpolate(self, to: Self, pre_a: Self, post_b: Self, weight: f32) -> Self {
        Self::new(
            crate::math::cubic_interpolate(self.x, to.x, pre_a.x, post_b.x, weight),
            crate::math::cubic_interpolate(self.y, to.y, pre_a.y, post_b.y, weight),
        )
    }

    /// Returns the aspect ratio (`x / y`); `inf`/`NaN` when `y == 0.0`,
    /// matching C++ division semantics.
    #[inline]
    pub fn aspect(self) -> f32 {
        self.x / self.y
    }

    /// Returns the component-wise minimum of this vector and `other`.
    #[inline]
    pub fn min(self, other: Self) -> Self {
        Self::new(self.x.min(other.x), self.y.min(other.y))
    }

    /// Returns the component-wise maximum of this vector and `other`.
    #[inline]
    pub fn max(self, other: Self) -> Self {
        Self::new(self.x.max(other.x), self.y.max(other.y))
    }

    /// Returns a vector with the absolute value of each component.
    #[inline]
    pub fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs())
    }

    /// Rounds each component down to the nearest integer (`floor`).
    #[inline]
    pub fn floor(self) -> Self {
        Self::new(self.x.floor(), self.y.floor())
    }

    /// Rounds each component up to the nearest integer (`ceil`).
    #[inline]
    pub fn ceil(self) -> Self {
        Self::new(self.x.ceil(), self.y.ceil())
    }

    /// Rounds each component to the nearest integer, halves away from zero
    /// (`roundf`, matching `Math::round`).
    #[inline]
    pub fn round(self) -> Self {
        Self::new(self.x.round(), self.y.round())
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
        Self::new(signf(self.x), signf(self.y))
    }

    /// Returns the result of linear interpolation between this vector and
    /// `to` by weight `weight` (`a + (b - a) * w` per component, matching
    /// `Math::lerp`).
    #[inline]
    pub fn lerp(self, to: Self, weight: f32) -> Self {
        Self::new(
            self.x + (to.x - self.x) * weight,
            self.y + (to.y - self.y) * weight,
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

    /// Returns this vector rotated by `angle` radians around the origin.
    #[inline]
    pub fn rotate(self, angle: f32) -> Self {
        let (sin, cos) = angle.sin_cos();
        Self::new(self.x * cos - self.y * sin, self.x * sin + self.y * cos)
    }

    /// Returns a vector perpendicular to this vector: `(y, -x)`.
    #[inline]
    pub fn orthogonal(self) -> Self {
        Self::new(self.y, -self.x)
    }

    /// Returns this vector snapped to a multiple of `step`; returns this
    /// vector unchanged when `step == 0.0` (matches `Math::snapped`, which
    /// uses `floor(v / step + 0.5) * step`).
    #[inline]
    pub fn snapped(self, step: f32) -> Self {
        fn snap(v: f32, step: f32) -> f32 {
            if step != 0.0 {
                (v / step + 0.5).floor() * step
            } else {
                v
            }
        }
        Self::new(snap(self.x, step), snap(self.y, step))
    }

    /// Returns `true` when both components are exactly `0.0`.
    #[inline]
    pub fn is_zero(self) -> bool {
        self.x == 0.0 && self.y == 0.0
    }

    /// Componentwise approximate equality (Godot `Vector2::is_equal_approx`).
    #[inline]
    pub fn is_equal_approx(self, other: Self) -> bool {
        crate::math::is_equal_approx(self.x, other.x)
            && crate::math::is_equal_approx(self.y, other.y)
    }

    /// Componentwise exact equality with NaN equal to NaN (Godot
    /// `Vector2::is_same`).
    #[inline]
    pub fn is_same(self, other: Self) -> bool {
        crate::math::is_same(self.x, other.x) && crate::math::is_same(self.y, other.y)
    }

    /// Returns `true` when all components are finite (Godot
    /// `Vector2::is_finite`).
    #[inline]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    /// Returns `true` when all components are within `CMP_EPSILON` of zero
    /// (Godot `Vector2::is_zero_approx`).
    #[inline]
    pub fn is_zero_approx(self) -> bool {
        crate::math::is_zero_approx(self.x) && crate::math::is_zero_approx(self.y)
    }
}

impl Add for Vector2 {
    type Output = Self;

    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl Sub for Vector2 {
    type Output = Self;

    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl Neg for Vector2 {
    type Output = Self;

    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y)
    }
}

/// Component-wise multiplication (Godot `Vector2 * Vector2`).
impl Mul for Vector2 {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: Self) -> Self {
        Self::new(self.x * rhs.x, self.y * rhs.y)
    }
}

/// Component-wise division (Godot `Vector2 / Vector2`).
impl Div for Vector2 {
    type Output = Self;

    #[inline]
    fn div(self, rhs: Self) -> Self {
        Self::new(self.x / rhs.x, self.y / rhs.y)
    }
}

impl Mul<f32> for Vector2 {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: f32) -> Self {
        Self::new(self.x * rhs, self.y * rhs)
    }
}

impl Div<f32> for Vector2 {
    type Output = Self;

    #[inline]
    fn div(self, rhs: f32) -> Self {
        Self::new(self.x / rhs, self.y / rhs)
    }
}

/// Scalar-times-vector (Godot `float * Vector2`).
impl Mul<Vector2> for f32 {
    type Output = Vector2;

    #[inline]
    fn mul(self, rhs: Vector2) -> Vector2 {
        rhs * self
    }
}

impl AddAssign for Vector2 {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl SubAssign for Vector2 {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl MulAssign<f32> for Vector2 {
    #[inline]
    fn mul_assign(&mut self, rhs: f32) {
        *self = *self * rhs;
    }
}

impl DivAssign<f32> for Vector2 {
    #[inline]
    fn div_assign(&mut self, rhs: f32) {
        *self = *self / rhs;
    }
}

/// Element access as `v[0]` = `x`, `v[1]` = `y` (Godot `operator[]`).
/// Panics on out-of-range indices, matching Godot's crash-on-invalid-access
/// contract as a Rust panic.
impl Index<usize> for Vector2 {
    type Output = f32;

    #[inline]
    fn index(&self, index: usize) -> &f32 {
        match index {
            0 => &self.x,
            1 => &self.y,
            _ => panic!("Vector2 index out of bounds: {index}"),
        }
    }
}

impl From<(f32, f32)> for Vector2 {
    #[inline]
    fn from((x, y): (f32, f32)) -> Self {
        Self::new(x, y)
    }
}

/// 2D vector using 32-bit integer coordinates (Godot `Vector2i`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Vector2i {
    /// X axis coordinate.
    pub x: i32,
    /// Y axis coordinate.
    pub y: i32,
}

impl Vector2i {
    /// Zero vector `(0, 0)`.
    pub const ZERO: Self = Self::new(0, 0);
    /// One vector `(1, 1)`.
    pub const ONE: Self = Self::new(1, 1);
    /// Left unit vector `(-1, 0)`.
    pub const LEFT: Self = Self::new(-1, 0);
    /// Right unit vector `(1, 0)`.
    pub const RIGHT: Self = Self::new(1, 0);
    /// Up unit vector `(0, -1)`.
    pub const UP: Self = Self::new(0, -1);
    /// Down unit vector `(0, 1)`.
    pub const DOWN: Self = Self::new(0, 1);

    /// Creates a new `Vector2i` from `x` and `y`.
    #[inline]
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// Returns the dot product of this vector and `other` as `i64`
    /// (widened multiply, matching Godot's `Vector2i::dot`).
    #[inline]
    pub fn dot(self, other: Self) -> i64 {
        i64::from(self.x) * i64::from(other.x) + i64::from(self.y) * i64::from(other.y)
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

    /// Returns this vector scaled to unit length as `Vector2`; returns
    /// `Vector2::ZERO` for the zero vector.
    #[inline]
    pub fn normalized(self) -> Vector2 {
        let l = self.length();
        if l == 0.0 {
            return Vector2::ZERO;
        }
        Vector2::new(self.x as f32 / l, self.y as f32 / l)
    }

    /// Returns the distance between this vector and `to` as `f32`.
    #[inline]
    pub fn distance_to(self, to: Self) -> f32 {
        let a = Vector2::new(self.x as f32, self.y as f32);
        let b = Vector2::new(to.x as f32, to.y as f32);
        a.distance_to(b)
    }

    /// Returns the aspect ratio (`x / y` as `f32`).
    #[inline]
    pub fn aspect(self) -> f32 {
        self.x as f32 / self.y as f32
    }

    /// Returns the component-wise minimum of this vector and `other`.
    #[inline]
    pub fn min(self, other: Self) -> Self {
        Self::new(self.x.min(other.x), self.y.min(other.y))
    }

    /// Returns the component-wise maximum of this vector and `other`.
    #[inline]
    pub fn max(self, other: Self) -> Self {
        Self::new(self.x.max(other.x), self.y.max(other.y))
    }

    /// Returns a vector with the absolute value of each component.
    #[inline]
    pub fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs())
    }

    /// Returns a vector with each component set to `-1`, `0`, or `1` by sign.
    #[inline]
    pub fn sign(self) -> Self {
        Self::new(self.x.signum(), self.y.signum())
    }
}

impl Add for Vector2i {
    type Output = Self;

    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl Sub for Vector2i {
    type Output = Self;

    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl Neg for Vector2i {
    type Output = Self;

    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y)
    }
}

/// Component-wise multiplication (Godot `Vector2i * Vector2i`).
impl Mul for Vector2i {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: Self) -> Self {
        Self::new(self.x * rhs.x, self.y * rhs.y)
    }
}

/// Component-wise division, truncating toward zero (Godot `Vector2i /
/// Vector2i`).
impl Div for Vector2i {
    type Output = Self;

    #[inline]
    fn div(self, rhs: Self) -> Self {
        Self::new(self.x / rhs.x, self.y / rhs.y)
    }
}

impl Mul<i32> for Vector2i {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: i32) -> Self {
        Self::new(self.x * rhs, self.y * rhs)
    }
}

impl Div<i32> for Vector2i {
    type Output = Self;

    #[inline]
    fn div(self, rhs: i32) -> Self {
        Self::new(self.x / rhs, self.y / rhs)
    }
}

/// Integer-scalar-times-vector (Godot `int * Vector2i`).
impl Mul<Vector2i> for i32 {
    type Output = Vector2i;

    #[inline]
    fn mul(self, rhs: Vector2i) -> Vector2i {
        rhs * self
    }
}

impl AddAssign for Vector2i {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl SubAssign for Vector2i {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

/// Element access as `v[0]` = `x`, `v[1]` = `y`. Panics on out-of-range
/// indices (Godot crashes on invalid access).
impl Index<usize> for Vector2i {
    type Output = i32;

    #[inline]
    fn index(&self, index: usize) -> &i32 {
        match index {
            0 => &self.x,
            1 => &self.y,
            _ => panic!("Vector2i index out of bounds: {index}"),
        }
    }
}

/// Truncating conversion from `Vector2` (Godot `Vector2i(Vector2)`), matching
/// C++ `float → int32` truncation toward zero. Rust's `as` cast saturates
/// instead of invoking undefined behavior for out-of-range/NaN inputs — a
/// documented, safety-improving divergence (Godot: unspecified/UB in C++).
impl From<Vector2> for Vector2i {
    #[inline]
    fn from(v: Vector2) -> Self {
        Self::new(v.x as i32, v.y as i32)
    }
}

/// Widening conversion from `Vector2i` (Godot `Vector2(Vector2i)`).
impl From<Vector2i> for Vector2 {
    #[inline]
    fn from(v: Vector2i) -> Self {
        Self::new(v.x as f32, v.y as f32)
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

    fn assert_v2_approx(actual: Vector2, expected: Vector2) {
        assert_f32_approx(actual.x, expected.x);
        assert_f32_approx(actual.y, expected.y);
    }

    #[test]
    fn constructors_and_constants() {
        let v = Vector2::new(1.5, -2.5);
        assert_eq!(v.x, 1.5);
        assert_eq!(v.y, -2.5);
        assert_eq!(Vector2::ZERO, Vector2::new(0.0, 0.0));
        assert_eq!(Vector2::ONE, Vector2::new(1.0, 1.0));
        assert_eq!(Vector2::LEFT, Vector2::new(-1.0, 0.0));
        assert_eq!(Vector2::RIGHT, Vector2::new(1.0, 0.0));
        assert_eq!(Vector2::UP, Vector2::new(0.0, -1.0));
        assert_eq!(Vector2::DOWN, Vector2::new(0.0, 1.0));
        assert_eq!(Vector2::default(), Vector2::ZERO);
        assert_eq!(Vector2::from((3.0, 4.0)), Vector2::new(3.0, 4.0));
    }

    #[test]
    fn arithmetic_operators() {
        let a = Vector2::new(1.0, 2.0);
        let b = Vector2::new(3.0, 4.0);
        assert_eq!(a + b, Vector2::new(4.0, 6.0));
        assert_eq!(b - a, Vector2::new(2.0, 2.0));
        assert_eq!(-a, Vector2::new(-1.0, -2.0));
        assert_eq!(a * b, Vector2::new(3.0, 8.0));
        assert_eq!(b / a, Vector2::new(3.0, 2.0));
        assert_eq!(a * 2.0, Vector2::new(2.0, 4.0));
        assert_eq!(2.0 * a, Vector2::new(2.0, 4.0));
        assert_eq!(b / 2.0, Vector2::new(1.5, 2.0));
    }

    #[test]
    fn assign_operators() {
        let mut v = Vector2::new(1.0, 2.0);
        v += Vector2::new(2.0, 3.0);
        assert_eq!(v, Vector2::new(3.0, 5.0));
        v -= Vector2::new(1.0, 1.0);
        assert_eq!(v, Vector2::new(2.0, 4.0));
        v *= 2.0;
        assert_eq!(v, Vector2::new(4.0, 8.0));
        v /= 4.0;
        assert_eq!(v, Vector2::new(1.0, 2.0));
    }

    #[test]
    fn dot_and_cross() {
        let a = Vector2::new(1.0, 2.0);
        let b = Vector2::new(3.0, 4.0);
        assert_f32_approx(a.dot(b), 11.0);
        assert_f32_approx(a.cross(b), -2.0);
        assert_f32_approx(Vector2::new(1.0, 0.0).cross(Vector2::new(0.0, 1.0)), 1.0);
    }

    #[test]
    fn length_and_distance() {
        let v = Vector2::new(3.0, 4.0);
        assert_f32_approx(v.length_squared(), 25.0);
        assert_f32_approx(v.length(), 5.0);
        assert_f32_approx(Vector2::ZERO.distance_to(v), 5.0);
        assert_f32_approx(v.distance_squared_to(Vector2::ZERO), 25.0);
    }

    #[test]
    fn normalized_behavior() {
        assert_v2_approx(Vector2::new(10.0, 0.0).normalized(), Vector2::new(1.0, 0.0));
        assert_v2_approx(Vector2::new(3.0, 4.0).normalized(), Vector2::new(0.6, 0.8));
        // Godot returns zero for the zero vector instead of NaN.
        assert_eq!(Vector2::ZERO.normalized(), Vector2::ZERO);
        // Normalizing twice is idempotent for non-zero vectors.
        let n = Vector2::new(1.0, 1.0).normalized();
        assert_v2_approx(n.normalized(), n);
    }

    #[test]
    fn limit_length_behavior() {
        assert_v2_approx(
            Vector2::new(0.5, 0.0).limit_length(1.0),
            Vector2::new(0.5, 0.0),
        );
        assert_v2_approx(
            Vector2::new(10.0, 0.0).limit_length(2.0),
            Vector2::new(2.0, 0.0),
        );
        assert_eq!(Vector2::ZERO.limit_length(1.0), Vector2::ZERO);
    }

    #[test]
    fn angles() {
        assert_f32_approx(Vector2::new(1.0, 0.0).angle(), 0.0);
        assert_f32_approx(Vector2::new(0.0, 1.0).angle(), core::f32::consts::FRAC_PI_2);
        assert_f32_approx(
            Vector2::new(1.0, 0.0).angle_to(Vector2::new(0.0, 1.0)),
            core::f32::consts::FRAC_PI_2,
        );
        assert_f32_approx(
            Vector2::new(0.0, 0.0).angle_to_point(Vector2::new(1.0, 1.0)),
            core::f32::consts::FRAC_PI_4,
        );
    }

    #[test]
    fn aspect_min_max_abs() {
        assert_f32_approx(Vector2::new(2.0, 4.0).aspect(), 0.5);
        let a = Vector2::new(-1.0, 5.0);
        let b = Vector2::new(3.0, -2.0);
        assert_eq!(a.min(b), Vector2::new(-1.0, -2.0));
        assert_eq!(a.max(b), Vector2::new(3.0, 5.0));
        assert_eq!(a.abs(), Vector2::new(1.0, 5.0));
    }

    #[test]
    fn rounding_and_sign() {
        let v = Vector2::new(-1.5, 2.5);
        assert_eq!(v.round(), Vector2::new(-2.0, 3.0));
        assert_eq!(v.floor(), Vector2::new(-2.0, 2.0));
        assert_eq!(v.ceil(), Vector2::new(-1.0, 3.0));
        assert_eq!(Vector2::new(-0.0, 0.0).sign(), Vector2::ZERO);
        assert_eq!(Vector2::new(-2.0, 3.0).sign(), Vector2::new(-1.0, 1.0));
        assert_eq!(Vector2::new(0.5, -0.5).sign(), Vector2::new(1.0, -1.0));
    }

    #[test]
    fn lerp_behavior() {
        let a = Vector2::new(0.0, 0.0);
        let b = Vector2::new(10.0, 20.0);
        assert_v2_approx(a.lerp(b, 0.0), a);
        assert_v2_approx(a.lerp(b, 1.0), b);
        assert_v2_approx(a.lerp(b, 0.5), Vector2::new(5.0, 10.0));
        // Math::lerp form: a + (b - a) * w
        assert_v2_approx(a.lerp(b, 0.25), Vector2::new(2.5, 5.0));
    }

    #[test]
    fn move_toward_behavior() {
        let from = Vector2::new(0.0, 0.0);
        let to = Vector2::new(10.0, 0.0);
        assert_v2_approx(from.move_toward(to, 4.0), Vector2::new(4.0, 0.0));
        // Exceeding the distance lands exactly on the target.
        assert_v2_approx(from.move_toward(to, 100.0), to);
        assert_v2_approx(to.move_toward(to, 1.0), to);
        // Zero distance returns the target (Godot guards division by zero).
        assert_v2_approx(from.move_toward(from, 1.0), from);
    }

    #[test]
    fn rotate_and_orthogonal() {
        let v = Vector2::new(1.0, 0.0);
        assert_v2_approx(
            v.rotate(core::f32::consts::FRAC_PI_2),
            Vector2::new(0.0, 1.0),
        );
        let w = Vector2::new(1.0, 2.0);
        let o = w.orthogonal();
        assert_eq!(o, Vector2::new(2.0, -1.0));
        assert_f32_approx(w.dot(o), 0.0);
    }

    #[test]
    fn snapped_behavior() {
        assert_v2_approx(
            Vector2::new(1.4, -1.6).snapped(1.0),
            Vector2::new(1.0, -2.0),
        );
        assert_v2_approx(Vector2::new(0.3, 0.4).snapped(0.0), Vector2::new(0.3, 0.4));
        assert_v2_approx(Vector2::new(2.0, 3.0).snapped(0.5), Vector2::new(2.0, 3.0));
    }

    #[test]
    fn indexing_and_zero_check() {
        let v = Vector2::new(7.0, 9.0);
        assert_eq!(v[0], 7.0);
        assert_eq!(v[1], 9.0);
        assert!(Vector2::ZERO.is_zero());
        assert!(!v.is_zero());
    }

    #[test]
    fn indexing_out_of_bounds_panics() {
        let v = Vector2::new(1.0, 2.0);
        let result = std::panic::catch_unwind(|| v[2]);
        assert!(result.is_err());
    }

    #[test]
    fn vector2i_constructors_and_constants() {
        let v = Vector2i::new(3, -4);
        assert_eq!((v.x, v.y), (3, -4));
        assert_eq!(Vector2i::ZERO, Vector2i::new(0, 0));
        assert_eq!(Vector2i::ONE, Vector2i::new(1, 1));
        assert_eq!(Vector2i::LEFT, Vector2i::new(-1, 0));
        assert_eq!(Vector2i::UP, Vector2i::new(0, -1));
        assert_eq!(Vector2i::default(), Vector2i::ZERO);
    }

    #[test]
    fn vector2i_arithmetic() {
        let a = Vector2i::new(1, 2);
        let b = Vector2i::new(3, 4);
        assert_eq!(a + b, Vector2i::new(4, 6));
        assert_eq!(b - a, Vector2i::new(2, 2));
        assert_eq!(-a, Vector2i::new(-1, -2));
        assert_eq!(a * b, Vector2i::new(3, 8));
        assert_eq!(b / a, Vector2i::new(3, 2));
        assert_eq!(a * 3, Vector2i::new(3, 6));
        assert_eq!(3 * a, Vector2i::new(3, 6));
        assert_eq!(b / 2, Vector2i::new(1, 2));
        // Integer division truncates toward zero (C++ semantics).
        assert_eq!(
            Vector2i::new(-7, 7) / Vector2i::new(2, -2),
            Vector2i::new(-3, -3)
        );
        let mut v = Vector2i::new(1, 1);
        v += Vector2i::new(2, 3);
        assert_eq!(v, Vector2i::new(3, 4));
        v -= Vector2i::new(1, 1);
        assert_eq!(v, Vector2i::new(2, 3));
    }

    #[test]
    fn vector2i_dot_length_normalized() {
        let a = Vector2i::new(3, 4);
        assert_eq!(a.length_squared(), 25);
        assert_eq!(a.dot(Vector2i::new(1, 0)), 3);
        assert_f32_approx(a.length(), 5.0);
        assert_v2_approx(a.normalized(), Vector2::new(0.6, 0.8));
        assert_eq!(Vector2i::ZERO.normalized(), Vector2::ZERO);
    }

    #[test]
    fn vector2i_min_max_abs_sign_aspect_distance() {
        let a = Vector2i::new(-1, 5);
        let b = Vector2i::new(3, -2);
        assert_eq!(a.min(b), Vector2i::new(-1, -2));
        assert_eq!(a.max(b), Vector2i::new(3, 5));
        assert_eq!(a.abs(), Vector2i::new(1, 5));
        assert_eq!(Vector2i::new(-3, 0).sign(), Vector2i::new(-1, 0));
        assert_f32_approx(Vector2i::new(2, 4).aspect(), 0.5);
        assert_f32_approx(Vector2i::new(0, 0).distance_to(Vector2i::new(3, 4)), 5.0);
    }

    #[test]
    fn vector2i_indexing() {
        let v = Vector2i::new(7, 9);
        assert_eq!(v[0], 7);
        assert_eq!(v[1], 9);
        let result = std::panic::catch_unwind(|| v[3]);
        assert!(result.is_err());
    }

    #[test]
    fn vector2_conversions() {
        // Truncation toward zero on Vector2 -> Vector2i (C++ semantics).
        assert_eq!(
            Vector2i::from(Vector2::new(1.9, -1.9)),
            Vector2i::new(1, -1)
        );
        assert_eq!(Vector2i::from(Vector2::new(-0.5, 0.5)), Vector2i::new(0, 0));
        // Widening Vector2i -> Vector2.
        assert_eq!(Vector2::from(Vector2i::new(2, -3)), Vector2::new(2.0, -3.0));
    }
}
