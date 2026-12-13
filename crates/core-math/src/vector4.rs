//! `Vector4` / `Vector4i` — port of Godot `core/math/vector4.h`.
//!
//! Deferred pending source audit (documented in `lib.rs`): `is_*_approx`
//! helpers, `MIN`/`MAX` constants.
use core::ops::{
    Add, AddAssign, Div, DivAssign, Index, IndexMut, Mul, MulAssign, Neg, Sub, SubAssign,
};

/// 4D vector using 32-bit floating-point coordinates (Godot `Vector4`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vector4 {
    /// X axis coordinate.
    pub x: f32,
    /// Y axis coordinate.
    pub y: f32,
    /// Z axis coordinate.
    pub z: f32,
    /// W axis coordinate.
    pub w: f32,
}

impl Vector4 {
    /// Zero vector `(0, 0, 0, 0)`.
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0, 0.0);
    /// One vector `(1, 1, 1, 1)`.
    pub const ONE: Self = Self::new(1.0, 1.0, 1.0, 1.0);

    /// Creates a new `Vector4` from `x`, `y`, `z`, and `w`.
    #[inline]
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }

    /// Returns the dot product of this vector and `other`.
    #[inline]
    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z + self.w * other.w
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

    /// Returns the vector scaled to unit length; returns `Vector4::ZERO`
    /// for the zero vector (matching Godot's `normalized()`).
    #[inline]
    pub fn normalized(self) -> Self {
        let mut v = self;
        v.normalize();
        v
    }

    /// Normalizes this vector in place (Godot `Vector4::normalize`):
    /// non-finite input or zero length falls back to zero (the upstream
    /// `WARN_PRINT` is omitted per porting conventions).
    #[inline]
    pub fn normalize(&mut self) {
        if !self.is_finite() {
            *self = Self::ZERO;
            return;
        }
        let l = self.length_squared();
        if l == 0.0 {
            *self = Self::ZERO;
        } else {
            *self /= l.sqrt();
        }
    }

    /// Sets all components to `0.0` (Godot `Vector4::zero`).
    #[inline]
    pub fn zero(&mut self) {
        *self = Self::ZERO;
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

    /// Returns the component-wise minimum of this vector and `other`.
    #[inline]
    pub fn min(self, other: Self) -> Self {
        Self::new(
            self.x.min(other.x),
            self.y.min(other.y),
            self.z.min(other.z),
            self.w.min(other.w),
        )
    }

    /// Returns the component-wise maximum of this vector and `other`.
    #[inline]
    pub fn max(self, other: Self) -> Self {
        Self::new(
            self.x.max(other.x),
            self.y.max(other.y),
            self.z.max(other.z),
            self.w.max(other.w),
        )
    }

    /// Returns a vector with the absolute value of each component.
    #[inline]
    pub fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs(), self.z.abs(), self.w.abs())
    }

    /// Rounds each component down to the nearest integer (`floor`).
    #[inline]
    pub fn floor(self) -> Self {
        Self::new(
            self.x.floor(),
            self.y.floor(),
            self.z.floor(),
            self.w.floor(),
        )
    }

    /// Rounds each component up to the nearest integer (`ceil`).
    #[inline]
    pub fn ceil(self) -> Self {
        Self::new(self.x.ceil(), self.y.ceil(), self.z.ceil(), self.w.ceil())
    }

    /// Rounds each component to the nearest integer, halves away from zero
    /// (`roundf`, matching `Math::round`).
    #[inline]
    pub fn round(self) -> Self {
        Self::new(
            self.x.round(),
            self.y.round(),
            self.z.round(),
            self.w.round(),
        )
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
        Self::new(signf(self.x), signf(self.y), signf(self.z), signf(self.w))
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
            self.w + (to.w - self.w) * weight,
        )
    }

    /// Returns the index of the largest component (Godot
    /// `Vector4::max_axis_index`).
    #[inline]
    pub fn max_axis_index(self) -> usize {
        let mut idx = 0;
        let mut max = self.x;
        if self.y > max {
            idx = 1;
            max = self.y;
        }
        if self.z > max {
            idx = 2;
            max = self.z;
        }
        if self.w > max {
            idx = 3;
        }
        idx
    }

    /// Returns the index of the smallest component (Godot
    /// `Vector4::min_axis_index`).
    #[inline]
    pub fn min_axis_index(self) -> usize {
        let mut idx = 0;
        let mut min = self.x;
        if self.y < min {
            idx = 1;
            min = self.y;
        }
        if self.z < min {
            idx = 2;
            min = self.z;
        }
        if self.w < min {
            idx = 3;
        }
        idx
    }

    /// Snaps this vector in place to a multiple of `step` per component
    /// (Godot `Vector4::snap`).
    #[inline]
    pub fn snap(&mut self, step: Self) {
        *self = Self::new(
            crate::math::snapped(self.x, step.x),
            crate::math::snapped(self.y, step.y),
            crate::math::snapped(self.z, step.z),
            crate::math::snapped(self.w, step.w),
        );
    }

    /// Snaps this vector in place to a multiple of the scalar `step`
    /// (Godot `Vector4::snapf`).
    #[inline]
    pub fn snapf(&mut self, step: f32) {
        *self = Self::new(
            crate::math::snapped(self.x, step),
            crate::math::snapped(self.y, step),
            crate::math::snapped(self.z, step),
            crate::math::snapped(self.w, step),
        );
    }

    /// Returns this vector snapped to a multiple of `step` per component;
    /// components are unchanged when `step == 0.0` (Godot
    /// `Vector4::snapped`, `Math::snapped`).
    #[inline]
    pub fn snapped(self, step: Self) -> Self {
        let mut v = self;
        v.snap(step);
        v
    }

    /// Returns this vector snapped to a multiple of the scalar `step`
    /// (Godot `Vector4::snappedf`).
    #[inline]
    pub fn snappedf(self, step: f32) -> Self {
        let mut v = self;
        v.snapf(step);
        v
    }

    /// Returns this vector with each component clamped to `[min, max]`
    /// (Godot `Vector4::clamp`).
    #[inline]
    pub fn clamp(self, min: Self, max: Self) -> Self {
        Self::new(
            self.x.clamp(min.x, max.x),
            self.y.clamp(min.y, max.y),
            self.z.clamp(min.z, max.z),
            self.w.clamp(min.w, max.w),
        )
    }

    /// Returns this vector with each component clamped to `[min, max]`
    /// (Godot `Vector4::clampf`).
    #[inline]
    pub fn clampf(self, min: f32, max: f32) -> Self {
        Self::new(
            self.x.clamp(min, max),
            self.y.clamp(min, max),
            self.z.clamp(min, max),
            self.w.clamp(min, max),
        )
    }

    /// Component-wise minimum against a scalar (Godot `Vector4::minf`).
    #[inline]
    pub fn minf(self, scalar: f32) -> Self {
        Self::new(
            self.x.min(scalar),
            self.y.min(scalar),
            self.z.min(scalar),
            self.w.min(scalar),
        )
    }

    /// Component-wise maximum against a scalar (Godot `Vector4::maxf`).
    #[inline]
    pub fn maxf(self, scalar: f32) -> Self {
        Self::new(
            self.x.max(scalar),
            self.y.max(scalar),
            self.z.max(scalar),
            self.w.max(scalar),
        )
    }

    /// Positive modulo per component with a scalar divisor (Godot
    /// `Vector4::posmod`, `Math::fposmod`).
    #[inline]
    pub fn posmod(self, modulo: f32) -> Self {
        Self::new(
            crate::math::fposmod(self.x, modulo),
            crate::math::fposmod(self.y, modulo),
            crate::math::fposmod(self.z, modulo),
            crate::math::fposmod(self.w, modulo),
        )
    }

    /// Positive modulo per component with per-component divisors (Godot
    /// `Vector4::posmodv`).
    #[inline]
    pub fn posmodv(self, modv: Self) -> Self {
        Self::new(
            crate::math::fposmod(self.x, modv.x),
            crate::math::fposmod(self.y, modv.y),
            crate::math::fposmod(self.z, modv.z),
            crate::math::fposmod(self.w, modv.w),
        )
    }

    /// Componentwise reciprocal (Godot `Vector4::inverse`).
    #[inline]
    pub fn inverse(self) -> Self {
        Self::new(1.0 / self.x, 1.0 / self.y, 1.0 / self.z, 1.0 / self.w)
    }

    /// `true` when the length is approximately `1` (Godot
    /// `Vector4::is_normalized`; uses `length_squared` like upstream).
    #[inline]
    pub fn is_normalized(self) -> bool {
        crate::math::is_equal_approx_with_tol(self.length_squared(), 1.0, crate::math::UNIT_EPSILON)
    }

    /// Unit vector from this vector toward `to` (Godot
    /// `Vector4::direction_to`); zero when the distance is zero.
    #[inline]
    pub fn direction_to(self, to: Self) -> Self {
        (to - self).normalized()
    }

    /// Componentwise approximate equality (Godot `Vector4::is_equal_approx`).
    #[inline]
    pub fn is_equal_approx(self, other: Self) -> bool {
        crate::math::is_equal_approx(self.x, other.x)
            && crate::math::is_equal_approx(self.y, other.y)
            && crate::math::is_equal_approx(self.z, other.z)
            && crate::math::is_equal_approx(self.w, other.w)
    }

    /// Componentwise exact equality with NaN equal to NaN (Godot
    /// `Vector4::is_same`).
    #[inline]
    pub fn is_same(self, other: Self) -> bool {
        crate::math::is_same(self.x, other.x)
            && crate::math::is_same(self.y, other.y)
            && crate::math::is_same(self.z, other.z)
            && crate::math::is_same(self.w, other.w)
    }

    /// Returns `true` when all components are finite (Godot
    /// `Vector4::is_finite`).
    #[inline]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite() && self.w.is_finite()
    }

    /// Returns `true` when all components are within `CMP_EPSILON` of zero
    /// (Godot `Vector4::is_zero_approx`).
    #[inline]
    pub fn is_zero_approx(self) -> bool {
        crate::math::is_zero_approx(self.x)
            && crate::math::is_zero_approx(self.y)
            && crate::math::is_zero_approx(self.z)
            && crate::math::is_zero_approx(self.w)
    }

    /// Cubic interpolation between `self` and `to` with tangents `pre_a`
    /// and `post_b` (Godot `Vector4::cubic_interpolate`).
    #[inline]
    pub fn cubic_interpolate(self, to: Self, pre_a: Self, post_b: Self, weight: f32) -> Self {
        Self::new(
            crate::math::cubic_interpolate(self.x, to.x, pre_a.x, post_b.x, weight),
            crate::math::cubic_interpolate(self.y, to.y, pre_a.y, post_b.y, weight),
            crate::math::cubic_interpolate(self.z, to.z, pre_a.z, post_b.z, weight),
            crate::math::cubic_interpolate(self.w, to.w, pre_a.w, post_b.w, weight),
        )
    }

    /// Time-parameterized cubic interpolation (Godot
    /// `Vector4::cubic_interpolate_in_time`, Barry-Goldman).
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn cubic_interpolate_in_time(
        self,
        to: Self,
        pre_a: Self,
        post_b: Self,
        weight: f32,
        b_t: f32,
        pre_a_t: f32,
        post_b_t: f32,
    ) -> Self {
        Self::new(
            crate::math::cubic_interpolate_in_time(
                self.x, to.x, pre_a.x, post_b.x, weight, b_t, pre_a_t, post_b_t,
            ),
            crate::math::cubic_interpolate_in_time(
                self.y, to.y, pre_a.y, post_b.y, weight, b_t, pre_a_t, post_b_t,
            ),
            crate::math::cubic_interpolate_in_time(
                self.z, to.z, pre_a.z, post_b.z, weight, b_t, pre_a_t, post_b_t,
            ),
            crate::math::cubic_interpolate_in_time(
                self.w, to.w, pre_a.w, post_b.w, weight, b_t, pre_a_t, post_b_t,
            ),
        )
    }
}

impl Add for Vector4 {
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

impl Sub for Vector4 {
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

impl Neg for Vector4 {
    type Output = Self;

    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z, -self.w)
    }
}

/// Component-wise multiplication (Godot `Vector4 * Vector4`).
impl Mul for Vector4 {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: Self) -> Self {
        Self::new(
            self.x * rhs.x,
            self.y * rhs.y,
            self.z * rhs.z,
            self.w * rhs.w,
        )
    }
}

/// Component-wise division (Godot `Vector4 / Vector4`).
impl Div for Vector4 {
    type Output = Self;

    #[inline]
    fn div(self, rhs: Self) -> Self {
        Self::new(
            self.x / rhs.x,
            self.y / rhs.y,
            self.z / rhs.z,
            self.w / rhs.w,
        )
    }
}

impl Mul<f32> for Vector4 {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: f32) -> Self {
        Self::new(self.x * rhs, self.y * rhs, self.z * rhs, self.w * rhs)
    }
}

impl Div<f32> for Vector4 {
    type Output = Self;

    #[inline]
    fn div(self, rhs: f32) -> Self {
        Self::new(self.x / rhs, self.y / rhs, self.z / rhs, self.w / rhs)
    }
}

/// Scalar-times-vector (Godot `float * Vector4`).
impl Mul<Vector4> for f32 {
    type Output = Vector4;

    #[inline]
    fn mul(self, rhs: Vector4) -> Vector4 {
        rhs * self
    }
}

impl AddAssign for Vector4 {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl SubAssign for Vector4 {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl MulAssign<f32> for Vector4 {
    #[inline]
    fn mul_assign(&mut self, rhs: f32) {
        *self = *self * rhs;
    }
}

impl DivAssign<f32> for Vector4 {
    #[inline]
    fn div_assign(&mut self, rhs: f32) {
        *self = *self / rhs;
    }
}

/// Element access as `v[0]` = `x` … `v[3]` = `w` (Godot `operator[]`).
/// Panics on out-of-range indices.
impl Index<usize> for Vector4 {
    type Output = f32;

    #[inline]
    fn index(&self, index: usize) -> &f32 {
        match index {
            0 => &self.x,
            1 => &self.y,
            2 => &self.z,
            3 => &self.w,
            _ => panic!("Vector4 index out of bounds: {index}"),
        }
    }
}

impl IndexMut<usize> for Vector4 {
    #[inline]
    fn index_mut(&mut self, index: usize) -> &mut f32 {
        match index {
            0 => &mut self.x,
            1 => &mut self.y,
            2 => &mut self.z,
            3 => &mut self.w,
            _ => panic!("Vector4 index out of bounds: {index}"),
        }
    }
}

impl From<(f32, f32, f32, f32)> for Vector4 {
    #[inline]
    fn from((x, y, z, w): (f32, f32, f32, f32)) -> Self {
        Self::new(x, y, z, w)
    }
}

/// 4D vector using 32-bit integer coordinates (Godot `Vector4i`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Vector4i {
    /// X axis coordinate.
    pub x: i32,
    /// Y axis coordinate.
    pub y: i32,
    /// Z axis coordinate.
    pub z: i32,
    /// W axis coordinate.
    pub w: i32,
}

impl Vector4i {
    /// Zero vector `(0, 0, 0, 0)`.
    pub const ZERO: Self = Self::new(0, 0, 0, 0);
    /// One vector `(1, 1, 1, 1)`.
    pub const ONE: Self = Self::new(1, 1, 1, 1);

    /// Creates a new `Vector4i` from `x`, `y`, `z`, and `w`.
    #[inline]
    pub const fn new(x: i32, y: i32, z: i32, w: i32) -> Self {
        Self { x, y, z, w }
    }

    /// Returns the dot product of this vector and `other` as `i64`
    /// (widened multiply, matching Godot's integer dot products).
    #[inline]
    pub fn dot(self, other: Self) -> i64 {
        i64::from(self.x) * i64::from(other.x)
            + i64::from(self.y) * i64::from(other.y)
            + i64::from(self.z) * i64::from(other.z)
            + i64::from(self.w) * i64::from(other.w)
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

    /// Returns this vector scaled to unit length as `Vector4`; returns
    /// `Vector4::ZERO` for the zero vector.
    #[inline]
    pub fn normalized(self) -> Vector4 {
        let l = self.length();
        if l == 0.0 {
            return Vector4::ZERO;
        }
        Vector4::new(
            self.x as f32 / l,
            self.y as f32 / l,
            self.z as f32 / l,
            self.w as f32 / l,
        )
    }

    /// Returns the distance between this vector and `to` as `f32`.
    #[inline]
    pub fn distance_to(self, to: Self) -> f32 {
        let a = Vector4::new(self.x as f32, self.y as f32, self.z as f32, self.w as f32);
        let b = Vector4::new(to.x as f32, to.y as f32, to.z as f32, to.w as f32);
        a.distance_to(b)
    }

    /// Returns the component-wise minimum of this vector and `other`.
    #[inline]
    pub fn min(self, other: Self) -> Self {
        Self::new(
            self.x.min(other.x),
            self.y.min(other.y),
            self.z.min(other.z),
            self.w.min(other.w),
        )
    }

    /// Returns the component-wise maximum of this vector and `other`.
    #[inline]
    pub fn max(self, other: Self) -> Self {
        Self::new(
            self.x.max(other.x),
            self.y.max(other.y),
            self.z.max(other.z),
            self.w.max(other.w),
        )
    }

    /// Returns a vector with the absolute value of each component.
    #[inline]
    pub fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs(), self.z.abs(), self.w.abs())
    }

    /// Returns a vector with each component set to `-1`, `0`, or `1` by sign.
    #[inline]
    pub fn sign(self) -> Self {
        Self::new(
            self.x.signum(),
            self.y.signum(),
            self.z.signum(),
            self.w.signum(),
        )
    }
    /// Component-wise minimum against a scalar (Godot `Vector4i.mini`).
    #[inline]
    pub fn mini(self, scalar: i32) -> Self {
        Self::new(
            self.x.min(scalar),
            self.y.min(scalar),
            self.z.min(scalar),
            self.w.min(scalar),
        )
    }

    /// Component-wise maximum against a scalar (Godot `Vector4i.maxi`).
    #[inline]
    pub fn maxi(self, scalar: i32) -> Self {
        Self::new(
            self.x.max(scalar),
            self.y.max(scalar),
            self.z.max(scalar),
            self.w.max(scalar),
        )
    }

    /// Returns this vector with each component clamped to `[min, max]`
    /// (Godot `Vector4i.clamp`).
    #[inline]
    pub fn clamp(self, min: Self, max: Self) -> Self {
        Self::new(
            self.x.clamp(min.x, max.x),
            self.y.clamp(min.y, max.y),
            self.z.clamp(min.z, max.z),
            self.w.clamp(min.w, max.w),
        )
    }

    /// Returns this vector with each component clamped to `[min, max]`
    /// (Godot `Vector4i.clampi`).
    #[inline]
    pub fn clampi(self, min: i32, max: i32) -> Self {
        Self::new(
            self.x.clamp(min, max),
            self.y.clamp(min, max),
            self.z.clamp(min, max),
            self.w.clamp(min, max),
        )
    }

    /// Returns this vector snapped to a multiple of `step` per component;
    /// components are unchanged when `step == 0` (Godot `Vector4i.snapped`,
    /// `Math::snapped(double)` narrowed back to `int32`).
    #[inline]
    pub fn snapped(self, step: Self) -> Self {
        Self::new(
            snap_i(self.x, step.x),
            snap_i(self.y, step.y),
            snap_i(self.z, step.z),
            snap_i(self.w, step.w),
        )
    }

    /// Returns this vector snapped to a multiple of the scalar `step`
    /// (Godot `Vector4i.snappedi`).
    #[inline]
    pub fn snappedi(self, step: i32) -> Self {
        Self::new(
            snap_i(self.x, step),
            snap_i(self.y, step),
            snap_i(self.z, step),
            snap_i(self.w, step),
        )
    }

    /// Index of the smallest component (Godot `Vector4i.min_axis_index`;
    /// upstream loop with `<=` — ties pick the LATER axis).
    pub fn min_axis_index(self) -> usize {
        let mut min_index = 0usize;
        let mut min_value = self.x;
        for i in 1..4 {
            let v = self[i];
            if v <= min_value {
                min_index = i;
                min_value = v;
            }
        }
        min_index
    }

    /// Index of the largest component (Godot `Vector4i.max_axis_index`;
    /// upstream loop with `>` — ties pick the EARLIER axis).
    pub fn max_axis_index(self) -> usize {
        let mut max_index = 0usize;
        let mut max_value = self.x;
        for i in 1..4 {
            let v = self[i];
            if v > max_value {
                max_index = i;
                max_value = v;
            }
        }
        max_index
    }

    /// Squared distance to `to` as `i64` (Godot `Vector4i.distance_squared_to`).
    #[inline]
    pub fn distance_squared_to(self, to: Self) -> i64 {
        (to - self).length_squared()
    }

    /// Sets all components to `0` (Godot `Vector4i.zero`).
    #[inline]
    pub fn zero(&mut self) {
        *self = Self::ZERO;
    }
}

/// Mirrors `Math::snapped(double)` with the `int32` narrowing Godot's
/// `VectorNi::snapped` performs (floor to nearest multiple, unchanged
/// when `step == 0`).
fn snap_i(value: i32, step: i32) -> i32 {
    if step != 0 {
        (((value as f64 / step as f64) + 0.5).floor() * step as f64) as i32
    } else {
        value
    }
}

impl Add for Vector4i {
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

impl Sub for Vector4i {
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

impl Neg for Vector4i {
    type Output = Self;

    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z, -self.w)
    }
}

/// Component-wise multiplication (Godot `Vector4i * Vector4i`).
impl Mul for Vector4i {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: Self) -> Self {
        Self::new(
            self.x * rhs.x,
            self.y * rhs.y,
            self.z * rhs.z,
            self.w * rhs.w,
        )
    }
}

/// Component-wise division, truncating toward zero (Godot `Vector4i /
/// Vector4i`).
impl Div for Vector4i {
    type Output = Self;

    #[inline]
    fn div(self, rhs: Self) -> Self {
        Self::new(
            self.x / rhs.x,
            self.y / rhs.y,
            self.z / rhs.z,
            self.w / rhs.w,
        )
    }
}

impl Mul<i32> for Vector4i {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: i32) -> Self {
        Self::new(self.x * rhs, self.y * rhs, self.z * rhs, self.w * rhs)
    }
}

impl Div<i32> for Vector4i {
    type Output = Self;

    #[inline]
    fn div(self, rhs: i32) -> Self {
        Self::new(self.x / rhs, self.y / rhs, self.z / rhs, self.w / rhs)
    }
}

/// Integer-scalar-times-vector (Godot `int * Vector4i`).
impl Mul<Vector4i> for i32 {
    type Output = Vector4i;

    #[inline]
    fn mul(self, rhs: Vector4i) -> Vector4i {
        rhs * self
    }
}

impl AddAssign for Vector4i {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl SubAssign for Vector4i {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

/// Element access as `v[0]` = `x` … `v[3]` = `w`. Panics on out-of-range
/// indices (Godot crashes on invalid access).
impl Index<usize> for Vector4i {
    type Output = i32;

    #[inline]
    fn index(&self, index: usize) -> &i32 {
        match index {
            0 => &self.x,
            1 => &self.y,
            2 => &self.z,
            3 => &self.w,
            _ => panic!("Vector4i index out of bounds: {index}"),
        }
    }
}

/// Truncating conversion from `Vector4` (Godot `Vector4i(Vector4)`), matching
/// C++ `float → int32` truncation toward zero; saturating instead of UB for
/// out-of-range inputs (documented divergence, see `lib.rs`).
impl From<Vector4> for Vector4i {
    #[inline]
    fn from(v: Vector4) -> Self {
        Self::new(v.x as i32, v.y as i32, v.z as i32, v.w as i32)
    }
}

/// Widening conversion from `Vector4i` (Godot `Vector4(Vector4i)`).
impl From<Vector4i> for Vector4 {
    #[inline]
    fn from(v: Vector4i) -> Self {
        Self::new(v.x as f32, v.y as f32, v.z as f32, v.w as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f32 = 1e-6;

    #[test]
    fn integer_ops() {
        let v = Vector4i::new(3, -4, 1, 0);
        assert_eq!(
            v.clamp(Vector4i::ZERO, Vector4i::ONE),
            Vector4i::new(1, 0, 1, 0)
        );
        assert_eq!(v.mini(0), Vector4i::new(0, -4, 0, 0));
        assert_eq!(v.maxi(0), Vector4i::new(3, 0, 1, 0));
        assert_eq!(
            Vector4i::new(3, 3, 3, 3).snappedi(2),
            Vector4i::new(4, 4, 4, 4)
        );
        // Loop ties: min (`<=`) picks the LATER axis, max (`>`) the EARLIER.
        let t = Vector4i::ONE;
        assert_eq!(t.min_axis_index(), 3);
        assert_eq!(t.max_axis_index(), 0);
        assert_eq!(v.min_axis_index(), 1); // -4 → Y
        assert_eq!(v.max_axis_index(), 0); // 3 → X
        let mut z = v;
        z.zero();
        assert_eq!(z, Vector4i::ZERO);
        assert_eq!(v.distance_squared_to(Vector4i::ZERO), 26i64);
    }

    fn assert_f32_approx(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() <= EPS,
            "expected {expected}, got {actual}"
        );
    }

    fn assert_v4_approx(actual: Vector4, expected: Vector4) {
        assert_f32_approx(actual.x, expected.x);
        assert_f32_approx(actual.y, expected.y);
        assert_f32_approx(actual.z, expected.z);
        assert_f32_approx(actual.w, expected.w);
    }

    #[test]
    fn constructors_and_constants() {
        let v = Vector4::new(1.5, -2.5, 3.75, -4.5);
        assert_eq!((v.x, v.y, v.z, v.w), (1.5, -2.5, 3.75, -4.5));
        assert_eq!(Vector4::ZERO, Vector4::new(0.0, 0.0, 0.0, 0.0));
        assert_eq!(Vector4::ONE, Vector4::new(1.0, 1.0, 1.0, 1.0));
        assert_eq!(Vector4::default(), Vector4::ZERO);
        assert_eq!(
            Vector4::from((1.0, 2.0, 3.0, 4.0)),
            Vector4::new(1.0, 2.0, 3.0, 4.0)
        );
    }

    #[test]
    fn arithmetic_operators() {
        let a = Vector4::new(1.0, 2.0, 3.0, 4.0);
        let b = Vector4::new(5.0, 6.0, 7.0, 8.0);
        assert_eq!(a + b, Vector4::new(6.0, 8.0, 10.0, 12.0));
        assert_eq!(b - a, Vector4::new(4.0, 4.0, 4.0, 4.0));
        assert_eq!(-a, Vector4::new(-1.0, -2.0, -3.0, -4.0));
        assert_eq!(a * b, Vector4::new(5.0, 12.0, 21.0, 32.0));
        assert_eq!(b / a, Vector4::new(5.0, 3.0, 7.0 / 3.0, 2.0));
        assert_eq!(a * 2.0, Vector4::new(2.0, 4.0, 6.0, 8.0));
        assert_eq!(2.0 * a, Vector4::new(2.0, 4.0, 6.0, 8.0));
        assert_eq!(b / 2.0, Vector4::new(2.5, 3.0, 3.5, 4.0));
        let mut v = a;
        v += b;
        assert_eq!(v, Vector4::new(6.0, 8.0, 10.0, 12.0));
        v -= b;
        assert_eq!(v, a);
        v *= 2.0;
        assert_eq!(v, a * 2.0);
        v /= 2.0;
        assert_eq!(v, a);
    }

    #[test]
    fn dot_length_distance_normalized() {
        let a = Vector4::new(1.0, 2.0, 3.0, 4.0);
        let b = Vector4::new(5.0, 6.0, 7.0, 8.0);
        assert_f32_approx(a.dot(b), 70.0);
        assert_f32_approx(a.length_squared(), 30.0);
        assert_f32_approx(a.length(), 30.0f32.sqrt());
        assert_f32_approx(Vector4::ZERO.distance_to(a), 30.0f32.sqrt());
        assert_f32_approx(a.distance_squared_to(Vector4::ZERO), 30.0);
        assert_v4_approx(
            Vector4::new(10.0, 0.0, 0.0, 0.0).normalized(),
            Vector4::new(1.0, 0.0, 0.0, 0.0),
        );
        assert_eq!(Vector4::ZERO.normalized(), Vector4::ZERO);
    }

    #[test]
    fn min_max_abs_sign_rounding() {
        let a = Vector4::new(-1.0, 5.0, 0.0, -3.0);
        let b = Vector4::new(3.0, -2.0, 7.0, 4.0);
        assert_eq!(a.min(b), Vector4::new(-1.0, -2.0, 0.0, -3.0));
        assert_eq!(a.max(b), Vector4::new(3.0, 5.0, 7.0, 4.0));
        assert_eq!(a.abs(), Vector4::new(1.0, 5.0, 0.0, 3.0));
        assert_eq!(
            Vector4::new(-2.0, 0.0, 3.0, -0.0).sign(),
            Vector4::new(-1.0, 0.0, 1.0, 0.0)
        );
        let v = Vector4::new(-1.5, 2.5, -2.5, 0.4);
        assert_eq!(v.round(), Vector4::new(-2.0, 3.0, -3.0, 0.0));
        assert_eq!(v.floor(), Vector4::new(-2.0, 2.0, -3.0, 0.0));
        assert_eq!(v.ceil(), Vector4::new(-1.0, 3.0, -2.0, 1.0));
    }

    #[test]
    fn lerp_and_axis_indices() {
        let a = Vector4::ZERO;
        let b = Vector4::new(10.0, 20.0, 30.0, 40.0);
        assert_v4_approx(a.lerp(b, 0.0), a);
        assert_v4_approx(a.lerp(b, 1.0), b);
        assert_v4_approx(a.lerp(b, 0.5), Vector4::new(5.0, 10.0, 15.0, 20.0));
        assert_eq!(b.max_axis_index(), 3);
        assert_eq!(b.min_axis_index(), 0);
        assert_eq!(Vector4::new(1.0, 9.0, 3.0, 4.0).max_axis_index(), 1);
        assert_eq!(Vector4::new(1.0, -9.0, 3.0, 4.0).min_axis_index(), 1);
    }

    #[test]
    fn indexing_and_bounds() {
        let v = Vector4::new(7.0, 9.0, 11.0, 13.0);
        assert_eq!(v[0], 7.0);
        assert_eq!(v[1], 9.0);
        assert_eq!(v[2], 11.0);
        assert_eq!(v[3], 13.0);
        let result = std::panic::catch_unwind(|| v[4]);
        assert!(result.is_err());
    }

    #[test]
    fn snap_and_family_coverage() {
        // Regression: snapped() takes a Vector4 step; snappedf() scalar.
        assert_v4_approx(
            Vector4::new(1.4, -1.6, 2.0, 0.6).snapped(Vector4::new(1.0, 0.5, 2.0, 1.0)),
            Vector4::new(1.0, -1.5, 2.0, 1.0),
        );
        assert_v4_approx(
            Vector4::new(1.4, -1.6, 2.0, 0.6).snappedf(1.0),
            Vector4::new(1.0, -2.0, 2.0, 1.0),
        );
        let mut v = Vector4::new(1.4, -1.6, 2.0, 0.6);
        v.snapf(1.0);
        assert_v4_approx(v, Vector4::new(1.0, -2.0, 2.0, 1.0));
        // clamp / minf / maxf / posmod.
        let c = Vector4::new(-5.0, 0.5, 15.0, 2.5);
        assert_v4_approx(c.clampf(0.0, 1.0), Vector4::new(0.0, 0.5, 1.0, 1.0));
        assert_v4_approx(c.minf(0.0), Vector4::new(-5.0, 0.0, 0.0, 0.0));
        assert_v4_approx(c.maxf(0.0), Vector4::new(0.0, 0.5, 15.0, 2.5));
        assert_v4_approx(
            Vector4::new(-1.5, 5.0, 2.5, -0.5).posmod(2.0),
            Vector4::new(0.5, 1.0, 0.5, 1.5),
        );
        // inverse / is_normalized / direction_to.
        assert_v4_approx(
            Vector4::new(2.0, 4.0, 8.0, 1.0).inverse(),
            Vector4::new(0.5, 0.25, 0.125, 1.0),
        );
        assert!(Vector4::new(1.0, 0.0, 0.0, 0.0).is_normalized());
        assert!(!Vector4::new(2.0, 0.0, 0.0, 0.0).is_normalized());
        assert_v4_approx(
            Vector4::new(1.0, 1.0, 1.0, 1.0).direction_to(Vector4::new(3.0, 1.0, 1.0, 1.0)),
            Vector4::new(1.0, 0.0, 0.0, 0.0),
        );
        // normalize / zero in place.
        let mut n = Vector4::new(0.0, 3.0, 4.0, 0.0);
        n.normalize();
        assert_v4_approx(n, Vector4::new(0.0, 0.6, 0.8, 0.0));
        let mut z = Vector4::new(1.0, 2.0, 3.0, 4.0);
        z.zero();
        assert_eq!(z, Vector4::ZERO);
    }

    #[test]
    fn vector4i_constructors_and_arithmetic() {
        let v = Vector4i::new(3, -4, 5, -6);
        assert_eq!((v.x, v.y, v.z, v.w), (3, -4, 5, -6));
        assert_eq!(Vector4i::ZERO, Vector4i::new(0, 0, 0, 0));
        assert_eq!(Vector4i::ONE, Vector4i::new(1, 1, 1, 1));
        let a = Vector4i::new(1, 2, 3, 4);
        let b = Vector4i::new(5, 6, 7, 8);
        assert_eq!(a + b, Vector4i::new(6, 8, 10, 12));
        assert_eq!(b - a, Vector4i::new(4, 4, 4, 4));
        assert_eq!(-a, Vector4i::new(-1, -2, -3, -4));
        assert_eq!(a * b, Vector4i::new(5, 12, 21, 32));
        assert_eq!(b / a, Vector4i::new(5, 3, 2, 2));
        assert_eq!(a * 3, Vector4i::new(3, 6, 9, 12));
        assert_eq!(3 * a, Vector4i::new(3, 6, 9, 12));
        // Truncating division toward zero.
        assert_eq!(
            Vector4i::new(-7, 7, -9, 9) / Vector4i::new(2, -2, 2, -2),
            Vector4i::new(-3, -3, -4, -4)
        );
        let mut v = a;
        v += b;
        assert_eq!(v, Vector4i::new(6, 8, 10, 12));
        v -= b;
        assert_eq!(v, a);
    }

    #[test]
    fn vector4i_dot_length_normalized_distance() {
        let a = Vector4i::new(1, 2, 2, 4);
        assert_eq!(a.length_squared(), 25);
        assert_eq!(a.dot(Vector4i::new(1, 0, 0, 0)), 1);
        assert_f32_approx(a.length(), 5.0);
        assert_v4_approx(a.normalized(), Vector4::new(0.2, 0.4, 0.4, 0.8));
        assert_eq!(Vector4i::ZERO.normalized(), Vector4::ZERO);
        assert_f32_approx(Vector4i::ZERO.distance_to(Vector4i::new(3, 4, 0, 0)), 5.0);
    }

    #[test]
    fn vector4i_min_max_abs_sign_and_conversions() {
        let a = Vector4i::new(-1, 5, 0, -3);
        let b = Vector4i::new(3, -2, 7, 4);
        assert_eq!(a.min(b), Vector4i::new(-1, -2, 0, -3));
        assert_eq!(a.max(b), Vector4i::new(3, 5, 7, 4));
        assert_eq!(a.abs(), Vector4i::new(1, 5, 0, 3));
        assert_eq!(
            Vector4i::new(-3, 0, 2, -1).sign(),
            Vector4i::new(-1, 0, 1, -1)
        );
        // Truncating Vector4 -> Vector4i; widening back.
        assert_eq!(
            Vector4i::from(Vector4::new(1.9, -1.9, 0.5, -0.5)),
            Vector4i::new(1, -1, 0, 0)
        );
        assert_eq!(
            Vector4::from(Vector4i::new(2, -3, 4, 5)),
            Vector4::new(2.0, -3.0, 4.0, 5.0)
        );
        let v = Vector4i::new(7, 9, 11, 13);
        assert_eq!(v[3], 13);
        let result = std::panic::catch_unwind(|| v[4]);
        assert!(result.is_err());
    }
}
