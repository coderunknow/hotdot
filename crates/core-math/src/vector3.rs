//! `Vector3` / `Vector3i` — port of Godot `core/math/vector3.h`.
//!
//! `slerp`/`outer` plus the full method surface (octahedral encodings,
//! `project`, `slide`/`bounce`/`reflect`, bezier, snap family) delivered.
//! Deferred (documented in `lib.rs`): differential goldens.
use crate::vector2::Vector2;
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
        let mut v = self;
        v.normalize();
        v
    }

    /// Normalizes this vector in place (Godot `Vector3::normalize`):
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

    /// Sets all components to `0.0` (Godot `Vector3::zero`).
    #[inline]
    pub fn zero(&mut self) {
        *self = Self::ZERO;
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

    /// Signed angle (radians) from this vector to `to` around `axis`
    /// (Godot `Vector3::signed_angle_to`).
    #[inline]
    pub fn signed_angle_to(self, to: Self, axis: Self) -> f32 {
        let cross_to = self.cross(to);
        let unsigned_angle = cross_to.length().atan2(self.dot(to));
        if cross_to.dot(axis) < 0.0 {
            -unsigned_angle
        } else {
            unsigned_angle
        }
    }

    /// Unit vector from this vector toward `to` (Godot
    /// `Vector3::direction_to`); zero when the distance is zero.
    #[inline]
    pub fn direction_to(self, to: Self) -> Self {
        (to - self).normalized()
    }

    /// Projects this vector onto `to` (Godot `Vector3::project`).
    #[inline]
    pub fn project(self, to: Self) -> Self {
        to * (self.dot(to) / to.length_squared())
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
    /// (Godot `Vector3::rotated`; Rodrigues' rotation formula — `axis` is
    /// used as-is, not normalized).
    #[inline]
    pub fn rotated(self, axis: Self, angle: f32) -> Self {
        let (sin_a, cos_a) = (angle.sin(), angle.cos());
        self * cos_a + axis.cross(self) * sin_a + axis * axis.dot(self) * (1.0 - cos_a)
    }

    /// Rotates this vector in place around `axis` by `angle` radians
    /// (Godot `Vector3::rotate`).
    #[inline]
    pub fn rotate(&mut self, axis: Self, angle: f32) {
        *self = self.rotated(axis, angle);
    }

    /// Reflects this vector about the line spanned by `normal` (Godot
    /// `Vector3::reflect`: `2 n (v·n) − v` — upstream keeps the normal
    /// component and flips the tangential one, i.e. it is the negation of
    /// the textbook plane reflection; `bounce` is the textbook one).
    /// A non-normalized `normal` returns zero (silent `MATH_CHECKS`
    /// early-return; the `ERR_FAIL` print is omitted).
    #[inline]
    pub fn reflect(self, normal: Self) -> Self {
        if !normal.is_normalized() {
            return Self::ZERO;
        }
        normal * (2.0 * self.dot(normal)) - self
    }

    /// Returns the component of this vector along the plane with the
    /// given `normal` (Godot `Vector3::slide`). A non-normalized `normal`
    /// returns zero (silent `MATH_CHECKS` early-return).
    #[inline]
    pub fn slide(self, normal: Self) -> Self {
        if !normal.is_normalized() {
            return Self::ZERO;
        }
        self - normal * self.dot(normal)
    }

    /// Returns this vector bounced off a plane with the given `normal`
    /// (Godot `Vector3::bounce` = `-reflect`, i.e. the textbook plane
    /// reflection `v − 2 (v·n) n`).
    #[inline]
    pub fn bounce(self, normal: Self) -> Self {
        -self.reflect(normal)
    }

    /// Snaps this vector in place to a multiple of `step` per component
    /// (Godot `Vector3::snap`).
    #[inline]
    pub fn snap(&mut self, step: Self) {
        *self = Self::new(
            crate::math::snapped(self.x, step.x),
            crate::math::snapped(self.y, step.y),
            crate::math::snapped(self.z, step.z),
        );
    }

    /// Snaps this vector in place to a multiple of the scalar `step`
    /// (Godot `Vector3::snapf`).
    #[inline]
    pub fn snapf(&mut self, step: f32) {
        *self = Self::new(
            crate::math::snapped(self.x, step),
            crate::math::snapped(self.y, step),
            crate::math::snapped(self.z, step),
        );
    }

    /// Returns this vector snapped to a multiple of `step` per component;
    /// components are unchanged when `step == 0.0` (Godot
    /// `Vector3::snapped`, `Math::snapped`).
    #[inline]
    pub fn snapped(self, step: Self) -> Self {
        let mut v = self;
        v.snap(step);
        v
    }

    /// Returns this vector snapped to a multiple of the scalar `step`
    /// (Godot `Vector3::snappedf`).
    #[inline]
    pub fn snappedf(self, step: f32) -> Self {
        let mut v = self;
        v.snapf(step);
        v
    }

    /// Returns this vector with each component clamped to `[min, max]`
    /// (Godot `Vector3::clamp`).
    #[inline]
    pub fn clamp(self, min: Self, max: Self) -> Self {
        Self::new(
            self.x.clamp(min.x, max.x),
            self.y.clamp(min.y, max.y),
            self.z.clamp(min.z, max.z),
        )
    }

    /// Returns this vector with each component clamped to `[min, max]`
    /// (Godot `Vector3::clampf`).
    #[inline]
    pub fn clampf(self, min: f32, max: f32) -> Self {
        Self::new(
            self.x.clamp(min, max),
            self.y.clamp(min, max),
            self.z.clamp(min, max),
        )
    }

    /// Component-wise minimum against a scalar (Godot `Vector3::minf`).
    #[inline]
    pub fn minf(self, scalar: f32) -> Self {
        Self::new(self.x.min(scalar), self.y.min(scalar), self.z.min(scalar))
    }

    /// Component-wise maximum against a scalar (Godot `Vector3::maxf`).
    #[inline]
    pub fn maxf(self, scalar: f32) -> Self {
        Self::new(self.x.max(scalar), self.y.max(scalar), self.z.max(scalar))
    }

    /// Positive modulo per component with a scalar divisor (Godot
    /// `Vector3::posmod`, `Math::fposmod`).
    #[inline]
    pub fn posmod(self, modulo: f32) -> Self {
        Self::new(
            crate::math::fposmod(self.x, modulo),
            crate::math::fposmod(self.y, modulo),
            crate::math::fposmod(self.z, modulo),
        )
    }

    /// Positive modulo per component with per-component divisors (Godot
    /// `Vector3::posmodv`).
    #[inline]
    pub fn posmodv(self, modv: Self) -> Self {
        Self::new(
            crate::math::fposmod(self.x, modv.x),
            crate::math::fposmod(self.y, modv.y),
            crate::math::fposmod(self.z, modv.z),
        )
    }

    /// Index of the smallest component (Godot `Vector3::min_axis_index`;
    /// returns the `Axis` discriminant: `AXIS_X = 0`, `AXIS_Y = 1`,
    /// `AXIS_Z = 2`).
    #[inline]
    pub fn min_axis_index(self) -> usize {
        if self.x < self.y {
            if self.x < self.z {
                0
            } else {
                2
            }
        } else if self.y < self.z {
            1
        } else {
            2
        }
    }

    /// Index of the largest component (Godot `Vector3::max_axis_index`;
    /// `Axis` discriminant as [`min_axis_index`](Self::min_axis_index)).
    #[inline]
    pub fn max_axis_index(self) -> usize {
        if self.x < self.y {
            if self.y < self.z {
                2
            } else {
                1
            }
        } else if self.x < self.z {
            2
        } else {
            0
        }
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

    /// Time-parameterized cubic interpolation (Godot
    /// `Vector3::cubic_interpolate_in_time`, Barry-Goldman).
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
        )
    }

    /// Cubic Bezier interpolation toward `end` with controls `control_1`/
    /// `control_2` (Godot `Vector3::bezier_interpolate`).
    #[inline]
    pub fn bezier_interpolate(self, control_1: Self, control_2: Self, end: Self, t: f32) -> Self {
        Self::new(
            crate::math::bezier_interpolate(self.x, control_1.x, control_2.x, end.x, t),
            crate::math::bezier_interpolate(self.y, control_1.y, control_2.y, end.y, t),
            crate::math::bezier_interpolate(self.z, control_1.z, control_2.z, end.z, t),
        )
    }

    /// Derivative of the cubic Bezier at `t` (Godot
    /// `Vector3::bezier_derivative`).
    #[inline]
    pub fn bezier_derivative(self, control_1: Self, control_2: Self, end: Self, t: f32) -> Self {
        Self::new(
            crate::math::bezier_derivative(self.x, control_1.x, control_2.x, end.x, t),
            crate::math::bezier_derivative(self.y, control_1.y, control_2.y, end.y, t),
            crate::math::bezier_derivative(self.z, control_1.z, control_2.z, end.z, t),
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
        self.rotated(axis, angle * weight) * (result_length / start_length)
    }

    /// Octahedral direction encoding to `[0,1]^2` (Godot
    /// `Vector3::octahedron_encode`).
    #[inline]
    pub fn octahedron_encode(self) -> Vector2 {
        let mut n = self;
        n /= self.x.abs() + self.y.abs() + self.z.abs();
        let mut o = Vector2::ZERO;
        if n.z >= 0.0 {
            o.x = n.x;
            o.y = n.y;
        } else {
            o.x = (1.0 - n.y.abs()) * if n.x >= 0.0 { 1.0 } else { -1.0 };
            o.y = (1.0 - n.x.abs()) * if n.y >= 0.0 { 1.0 } else { -1.0 };
        }
        Vector2::new(o.x * 0.5 + 0.5, o.y * 0.5 + 0.5)
    }

    /// Decodes an octahedral direction back to a unit vector (Godot
    /// `Vector3::octahedron_decode`).
    #[inline]
    pub fn octahedron_decode(oct: Vector2) -> Self {
        let f = Vector2::new(oct.x * 2.0 - 1.0, oct.y * 2.0 - 1.0);
        let mut n = Self::new(f.x, f.y, 1.0 - f.x.abs() - f.y.abs());
        let t = (-n.z).clamp(0.0, 1.0);
        n.x += if n.x >= 0.0 { -t } else { t };
        n.y += if n.y >= 0.0 { -t } else { t };
        n.normalized()
    }

    /// Octahedral tangent-space encoding (Godot
    /// `Vector3::octahedron_tangent_encode`); `sign` selects the half.
    #[inline]
    pub fn octahedron_tangent_encode(self, sign: f32) -> Vector2 {
        let bias = 1.0 / 32767.0;
        let mut res = self.octahedron_encode();
        res.y = res.y.max(bias);
        res.y = res.y * 0.5 + 0.5;
        res.y = if sign >= 0.0 { res.y } else { 1.0 - res.y };
        res
    }

    /// Decodes an octahedral tangent-space encoding; returns the vector
    /// and the recovered sign (Godot's `float *r_sign` out-param maps to
    /// the tuple's second element).
    #[inline]
    pub fn octahedron_tangent_decode(oct: Vector2) -> (Self, f32) {
        let mut oct_compressed = oct;
        oct_compressed.y = oct_compressed.y * 2.0 - 1.0;
        let sign = if oct_compressed.y >= 0.0 { 1.0 } else { -1.0 };
        oct_compressed.y = oct_compressed.y.abs();
        (Self::octahedron_decode(oct_compressed), sign)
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
    /// Component-wise minimum against a scalar (Godot `Vector3i.mini`).
    #[inline]
    pub fn mini(self, scalar: i32) -> Self {
        Self::new(self.x.min(scalar), self.y.min(scalar), self.z.min(scalar))
    }

    /// Component-wise maximum against a scalar (Godot `Vector3i.maxi`).
    #[inline]
    pub fn maxi(self, scalar: i32) -> Self {
        Self::new(self.x.max(scalar), self.y.max(scalar), self.z.max(scalar))
    }

    /// Returns this vector with each component clamped to `[min, max]`
    /// (Godot `Vector3i.clamp`).
    #[inline]
    pub fn clamp(self, min: Self, max: Self) -> Self {
        Self::new(
            self.x.clamp(min.x, max.x),
            self.y.clamp(min.y, max.y),
            self.z.clamp(min.z, max.z),
        )
    }

    /// Returns this vector with each component clamped to `[min, max]`
    /// (Godot `Vector3i.clampi`).
    #[inline]
    pub fn clampi(self, min: i32, max: i32) -> Self {
        Self::new(
            self.x.clamp(min, max),
            self.y.clamp(min, max),
            self.z.clamp(min, max),
        )
    }

    /// Returns this vector snapped to a multiple of `step` per component;
    /// components are unchanged when `step == 0` (Godot `Vector3i.snapped`,
    /// `Math::snapped(double)` narrowed back to `int32`).
    #[inline]
    pub fn snapped(self, step: Self) -> Self {
        Self::new(
            snap_i(self.x, step.x),
            snap_i(self.y, step.y),
            snap_i(self.z, step.z),
        )
    }

    /// Returns this vector snapped to a multiple of the scalar `step`
    /// (Godot `Vector3i.snappedi`).
    #[inline]
    pub fn snappedi(self, step: i32) -> Self {
        Self::new(
            snap_i(self.x, step),
            snap_i(self.y, step),
            snap_i(self.z, step),
        )
    }

    /// Index of the smallest component (Godot `Vector3i.min_axis_index`;
    /// nested `Axis` ternaries — ties resolve exactly as upstream).
    #[inline]
    pub fn min_axis_index(self) -> usize {
        if self.x < self.y {
            if self.x < self.z {
                0
            } else {
                2
            }
        } else if self.y < self.z {
            1
        } else {
            2
        }
    }

    /// Index of the largest component (Godot `Vector3i.max_axis_index`;
    /// nested `Axis` ternaries — ties resolve exactly as upstream).
    #[inline]
    pub fn max_axis_index(self) -> usize {
        if self.x < self.y {
            if self.y < self.z {
                2
            } else {
                1
            }
        } else if self.x < self.z {
            2
        } else {
            0
        }
    }

    /// Squared distance to `to` as `i64` (Godot `Vector3i.distance_squared_to`).
    #[inline]
    pub fn distance_squared_to(self, to: Self) -> i64 {
        (to - self).length_squared()
    }

    /// Sets all components to `0` (Godot `Vector3i.zero`).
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

    #[test]
    fn integer_ops() {
        let v = Vector3i::new(3, -4, 1);
        assert_eq!(v.clampi(-2, 2), Vector3i::new(2, -2, 1));
        assert_eq!(v.mini(0), Vector3i::new(0, -4, 0));
        assert_eq!(v.maxi(0), Vector3i::new(3, 0, 1));
        assert_eq!(Vector3i::new(3, 3, 3).snappedi(2), Vector3i::new(4, 4, 4));
        // Nested ternary ties: all-equal → min picks Z, max picks X.
        let t = Vector3i::ONE;
        assert_eq!(t.min_axis_index(), 2);
        assert_eq!(t.max_axis_index(), 0);
        assert_eq!(v.min_axis_index(), 1); // -4 smallest → Y
        assert_eq!(v.max_axis_index(), 0); // 3 → X
        let mut z = v;
        z.zero();
        assert_eq!(z, Vector3i::ZERO);
        assert_eq!(v.distance_squared_to(Vector3i::ZERO), 26i64);
    }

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
        // Signed angle: sign follows the axis (right-handed).
        assert_f32_approx(
            Vector3::RIGHT.signed_angle_to(Vector3::FORWARD, Vector3::UP),
            core::f32::consts::FRAC_PI_2,
        );
        assert_f32_approx(
            Vector3::RIGHT.signed_angle_to(Vector3::FORWARD, Vector3::DOWN),
            -core::f32::consts::FRAC_PI_2,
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
    fn rotate_and_rotated() {
        // Rotate X around Z by +90° -> Y (right-handed).
        let r = Vector3::RIGHT.rotated(Vector3::BACK, core::f32::consts::FRAC_PI_2);
        assert_v3_approx(r, Vector3::UP);
        // Rotate FORWARD around +Y by 90° -> LEFT (right-handed).
        let r2 = Vector3::FORWARD.rotated(Vector3::UP, core::f32::consts::FRAC_PI_2);
        assert_v3_approx(r2, Vector3::LEFT);
        // rotate() mutates in place; rotated() returns a copy.
        let mut v = Vector3::RIGHT;
        v.rotate(Vector3::BACK, core::f32::consts::FRAC_PI_2);
        assert_v3_approx(v, Vector3::UP);
    }

    #[test]
    fn reflect_slide_bounce_upstream_formula() {
        // Regression: upstream reflect = 2 n (v·n) − v — the NEGATION of
        // the textbook plane reflection (verified against vector3.h
        // f2547cf). bounce = −reflect is the textbook one.
        let refl = Vector3::new(1.0, 1.0, 0.0).reflect(Vector3::UP);
        assert_v3_approx(refl, Vector3::new(-1.0, 1.0, 0.0));
        let bounce = Vector3::new(1.0, 1.0, 0.0).bounce(Vector3::UP);
        assert_v3_approx(bounce, Vector3::new(1.0, -1.0, 0.0));
        // slide: component along the plane (tangential part).
        let slide = Vector3::new(1.0, 1.0, 0.0).slide(Vector3::UP);
        assert_v3_approx(slide, Vector3::new(1.0, 0.0, 0.0));
        // Non-normalized normal -> silent MATH_CHECKS early-return (zero).
        assert_eq!(
            Vector3::new(1.0, 1.0, 0.0).reflect(Vector3::new(0.0, 2.0, 0.0)),
            Vector3::ZERO
        );
        assert_eq!(
            Vector3::new(1.0, 1.0, 0.0).slide(Vector3::new(0.0, 2.0, 0.0)),
            Vector3::ZERO
        );
    }

    #[test]
    fn snapped_behavior() {
        // Regression: upstream snapped() takes a Vector3 step (distinct
        // per-component steps catch signature drift); snappedf() is the
        // scalar variant.
        assert_v3_approx(
            Vector3::new(1.4, -1.6, 2.0).snapped(Vector3::new(1.0, 0.5, 2.0)),
            Vector3::new(1.0, -1.5, 2.0),
        );
        assert_v3_approx(
            Vector3::new(1.4, -1.6, 2.0).snappedf(1.0),
            Vector3::new(1.0, -2.0, 2.0),
        );
        // step == 0 leaves components unchanged (Math::snapped).
        assert_v3_approx(
            Vector3::new(0.3, 0.4, 0.5).snapped(Vector3::ZERO),
            Vector3::new(0.3, 0.4, 0.5),
        );
        let mut v = Vector3::new(1.4, -1.6, 2.0);
        v.snap(Vector3::new(1.0, 1.0, 1.0));
        assert_v3_approx(v, Vector3::new(1.0, -2.0, 2.0));
        let mut w = Vector3::new(1.4, -1.6, 2.0);
        w.snapf(1.0);
        assert_v3_approx(w, Vector3::new(1.0, -2.0, 2.0));
    }

    #[test]
    fn indexing_and_bounds() {
        let v = Vector3::new(7.0, 9.0, 11.0);
        assert_eq!(v[0], 7.0);
        assert_eq!(v[1], 9.0);
        assert_eq!(v[2], 11.0);
        let result = std::panic::catch_unwind(|| v[3]);
        assert!(result.is_err());
    }

    #[test]
    fn project_direction_and_axis_family() {
        // project onto the X axis.
        assert_v3_approx(
            Vector3::new(3.0, 4.0, 0.0).project(Vector3::RIGHT),
            Vector3::new(3.0, 0.0, 0.0),
        );
        // direction_to: unit vector toward the target.
        assert_v3_approx(
            Vector3::new(1.0, 1.0, 0.0).direction_to(Vector3::new(3.0, 1.0, 0.0)),
            Vector3::RIGHT,
        );
        // direction to self normalizes zero -> zero fallback.
        let one = Vector3::new(1.0, 1.0, 1.0);
        assert_v3_approx(one.direction_to(one), Vector3::ZERO);
        // clamp / clampf / minf / maxf.
        let v = Vector3::new(-5.0, 0.5, 15.0);
        assert_v3_approx(
            v.clamp(Vector3::ZERO, Vector3::ONE),
            Vector3::new(0.0, 0.5, 1.0),
        );
        assert_v3_approx(v.clampf(0.0, 1.0), Vector3::new(0.0, 0.5, 1.0));
        assert_v3_approx(v.minf(0.0), Vector3::new(-5.0, 0.0, 0.0));
        assert_v3_approx(v.maxf(0.0), Vector3::new(0.0, 0.5, 15.0));
        // posmod / posmodv (sign of the divisor).
        assert_v3_approx(
            Vector3::new(-1.5, 5.0, 2.5).posmod(2.0),
            Vector3::new(0.5, 1.0, 0.5),
        );
        assert_v3_approx(
            Vector3::new(-1.5, 5.0, 2.5).posmodv(Vector3::new(2.0, 2.0, 4.0)),
            Vector3::new(0.5, 1.0, 2.5),
        );
        // Axis indices mirror the upstream Axis discriminants.
        let a = Vector3::new(5.0, 9.0, 1.0);
        assert_eq!(a.min_axis_index(), 2);
        assert_eq!(a.max_axis_index(), 1);
        let b = Vector3::new(-1.0, -2.0, -3.0);
        assert_eq!(b.min_axis_index(), 2);
        assert_eq!(b.max_axis_index(), 0);
    }

    #[test]
    fn bezier_and_cubic_in_time() {
        let s = Vector3::ZERO;
        let c1 = Vector3::new(1.0, 0.0, 0.0);
        let c2 = Vector3::new(1.0, 1.0, 0.0);
        let e = Vector3::new(0.0, 1.0, 0.0);
        // Bezier endpoints.
        assert_v3_approx(s.bezier_interpolate(c1, c2, e, 0.0), s);
        assert_v3_approx(s.bezier_interpolate(c1, c2, e, 1.0), e);
        // Derivative at t = 0 is 3 (control_1 − start).
        assert_v3_approx(s.bezier_derivative(c1, c2, e, 0.0), c1 * 3.0);
        // in_time: weight 0 -> start, weight 1 -> b (times: pre=-1, b=1,
        // post=2 — Barry-Goldman evaluates each point at its own time).
        let b = Vector3::new(0.5, 1.5, -0.5);
        let pre = Vector3::new(-1.0, 0.0, 1.0);
        let post = Vector3::new(2.0, 0.5, -1.0);
        assert_v3_approx(
            s.cubic_interpolate_in_time(b, pre, post, 0.0, 1.0, -1.0, 2.0),
            s,
        );
        assert_v3_approx(
            s.cubic_interpolate_in_time(b, pre, post, 1.0, 1.0, -1.0, 2.0),
            b,
        );
    }

    #[test]
    fn octahedron_roundtrip() {
        for v in [
            Vector3::new(0.0, 0.0, 1.0),
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(-0.3, 0.5, -0.8).normalized(),
            Vector3::new(0.6, -0.6, 0.1).normalized(),
        ] {
            let enc = v.octahedron_encode();
            assert!((0.0..=1.0).contains(&enc.x), "enc.x {}", enc.x);
            assert!((0.0..=1.0).contains(&enc.y), "enc.y {}", enc.y);
            let dec = Vector3::octahedron_decode(enc);
            assert_v3_approx(dec, v);
        }
        // Tangent codec round-trips the sign and the direction.
        let v = Vector3::new(0.4, 0.2, -0.6).normalized();
        for sign in [1.0, -1.0] {
            let enc = v.octahedron_tangent_encode(sign);
            let (dec, got_sign) = Vector3::octahedron_tangent_decode(enc);
            assert_f32_approx(got_sign, sign);
            assert_v3_approx(dec, v);
        }
    }

    #[test]
    fn normalize_and_zero_in_place() {
        let mut v = Vector3::new(0.0, 3.0, 4.0);
        v.normalize();
        assert_v3_approx(v, Vector3::new(0.0, 0.6, 0.8));
        // Non-finite input falls back to zero (silent WARN_PRINT omission).
        let mut n = Vector3::new(f32::INFINITY, 0.0, 0.0);
        n.normalize();
        assert_eq!(n, Vector3::ZERO);
        // zero() clears in place; normalized() delegates to normalize().
        let mut z = Vector3::new(1.0, 2.0, 3.0);
        z.zero();
        assert_eq!(z, Vector3::ZERO);
        assert_v3_approx(
            Vector3::new(0.0, 3.0, 4.0).normalized(),
            Vector3::new(0.0, 0.6, 0.8),
        );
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
