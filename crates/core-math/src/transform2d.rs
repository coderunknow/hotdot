//! `Transform2D` — port of Godot `core/math/transform_2d.h` / `.cpp`.
//!
//! Layout matches upstream: `columns[0]` = X basis, `columns[1]` = Y basis,
//! `columns[2]` = origin (Godot stores basis vectors as columns; see the
//! header's row/column-major warning). 2D is **left-handed** (Y down,
//! angles run +X → +Y clockwise).
//!
//! `inverse()` keeps Godot's rotation-only assumption (transpose +
//! transformed origin — see upstream FIXME); use `affine_inverse()` for
//! matrices with scaling. Deferred pending differential validation:
//! `looking_at`, `interpolate_with` edge cases.
use crate::math::{is_equal_approx, lerp_angle};
use crate::rect::Rect2;
use crate::vector2::Vector2;
use core::ops::{Index, IndexMut, Mul, MulAssign};

/// 2D transform (Godot `Transform2D`): three column vectors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform2D {
    /// Column vectors: `[x_axis, y_axis, origin]`.
    pub columns: [Vector2; 3],
}

impl Transform2D {
    /// The identity transform.
    pub const IDENTITY: Self = Self {
        columns: [
            Vector2::new(1.0, 0.0),
            Vector2::new(0.0, 1.0),
            Vector2::ZERO,
        ],
    };
    /// Mirror transform across the Y axis (Godot `Transform2D::FLIP_X`).
    pub const FLIP_X: Self = Self {
        columns: [
            Vector2::new(-1.0, 0.0),
            Vector2::new(0.0, 1.0),
            Vector2::ZERO,
        ],
    };
    /// Mirror transform across the X axis (Godot `Transform2D::FLIP_Y`).
    pub const FLIP_Y: Self = Self {
        columns: [
            Vector2::new(1.0, 0.0),
            Vector2::new(0.0, -1.0),
            Vector2::ZERO,
        ],
    };

    /// Identity transform (Godot `Transform2D()`).
    #[inline]
    pub const fn identity() -> Self {
        Self::IDENTITY
    }

    /// Creates a transform from explicit elements
    /// (Godot `Transform2D(xx, xy, yx, yy, ox, oy)`).
    #[inline]
    pub const fn from_elements(xx: f32, xy: f32, yx: f32, yy: f32, ox: f32, oy: f32) -> Self {
        Self {
            columns: [
                Vector2::new(xx, xy),
                Vector2::new(yx, yy),
                Vector2::new(ox, oy),
            ],
        }
    }

    /// Creates a transform from basis columns and origin
    /// (Godot `Transform2D(x_axis, y_axis, origin)`).
    #[inline]
    pub const fn from_axes(x: Vector2, y: Vector2, origin: Vector2) -> Self {
        Self {
            columns: [x, y, origin],
        }
    }

    /// Creates a transform rotated by `rotation` with no translation
    /// (Godot `Transform2D(rotation)`; Y-down 2D convention).
    #[inline]
    pub fn from_rotation(rotation: f32) -> Self {
        let cr = rotation.cos();
        let sr = rotation.sin();
        Self {
            columns: [Vector2::new(cr, sr), Vector2::new(-sr, cr), Vector2::ZERO],
        }
    }

    /// Creates a rotated transform positioned at `position`
    /// (Godot `Transform2D(rotation, position)`).
    #[inline]
    pub fn from_rotation_position(rotation: f32, position: Vector2) -> Self {
        let mut t = Self::from_rotation(rotation);
        t.columns[2] = position;
        t
    }

    /// Creates a transform from rotation, scale, skew, and position
    /// (Godot `Transform2D(rotation, scale, skew, position)`).
    #[inline]
    pub fn from_rotation_scale_skew_position(
        rotation: f32,
        scale: Vector2,
        skew: f32,
        position: Vector2,
    ) -> Self {
        Self {
            columns: [
                Vector2::new(rotation.cos() * scale.x, rotation.sin() * scale.x),
                Vector2::new(
                    -(rotation + skew).sin() * scale.y,
                    (rotation + skew).cos() * scale.y,
                ),
                position,
            ],
        }
    }

    /// Row-dot helpers (Godot `Transform2D::tdotx` / `tdoty`).
    #[inline]
    pub fn tdotx(self, v: Vector2) -> f32 {
        self.columns[0].x * v.x + self.columns[1].x * v.y
    }

    /// See [`tdotx`](Self::tdotx) (Godot `tdoty`).
    #[inline]
    pub fn tdoty(self, v: Vector2) -> f32 {
        self.columns[0].y * v.x + self.columns[1].y * v.y
    }

    /// Inverts in place, assuming a rotation-only basis (Godot
    /// `Transform2D::invert` — upstream FIXME documents the assumption;
    /// scaling matrices should use [`affine_invert`](Self::affine_invert)).
    #[inline]
    pub fn invert(&mut self) {
        // SWAP(columns[0][1], columns[1][0]) then origin = basis_xform(-origin).
        // Result is the basis transpose: [(c0.x, c1.x), (c0.y, c1.y)].
        let (x, y) = (self.columns[0], self.columns[1]);
        self.columns[0] = Vector2::new(x.x, y.x);
        self.columns[1] = Vector2::new(x.y, y.y);
        self.columns[2] = self.basis_xform(-self.columns[2]);
    }

    /// Returns the inverse, assuming a rotation-only basis
    /// (Godot `Transform2D::inverse`).
    #[inline]
    pub fn inverse(self) -> Self {
        let mut inv = self;
        inv.invert();
        inv
    }

    /// Inverts in place for any invertible affine matrix (Godot
    /// `Transform2D::affine_invert`). A zero determinant yields non-finite
    /// values, matching upstream release builds (no `MATH_CHECKS` guard).
    #[inline]
    pub fn affine_invert(&mut self) {
        let det = self.determinant();
        let idet = 1.0 / det;
        // SWAP(columns[0][0], columns[1][1]).
        let (x, y) = (self.columns[0], self.columns[1]);
        self.columns[0] = Vector2::new(y.y * idet, -x.y * idet);
        self.columns[1] = Vector2::new(-y.x * idet, x.x * idet);
        self.columns[2] = self.basis_xform(-self.columns[2]);
    }

    /// Returns the affine inverse (Godot `Transform2D::affine_inverse`).
    #[inline]
    pub fn affine_inverse(self) -> Self {
        let mut inv = self;
        inv.affine_invert();
        inv
    }

    /// Rotates in place by `angle` (pre-multiplied, Godot `rotate`).
    #[inline]
    pub fn rotate(&mut self, angle: f32) {
        *self = Self::from_rotation(angle) * (*self);
    }

    /// Returns the rotation angle of the X axis (Godot `get_rotation`).
    #[inline]
    pub fn get_rotation(self) -> f32 {
        self.columns[0].y.atan2(self.columns[0].x)
    }

    /// Replaces the rotation, preserving scale (Godot `set_rotation`).
    #[inline]
    pub fn set_rotation(&mut self, rotation: f32) {
        let scale = self.get_scale();
        let cr = rotation.cos();
        let sr = rotation.sin();
        self.columns[0] = Vector2::new(cr, sr);
        self.columns[1] = Vector2::new(-sr, cr);
        self.set_scale(scale);
    }

    /// Returns the skew angle in radians (Godot `get_skew`).
    #[inline]
    pub fn get_skew(self) -> f32 {
        let det = self.determinant();
        let sign = signf(det);
        let cos_skew = self.columns[0]
            .normalized()
            .dot(self.columns[1].normalized() * sign);
        cos_skew.acos() - core::f32::consts::PI * 0.5
    }

    /// Sets the skew angle, preserving rotation and scale
    /// (Godot `set_skew`).
    #[inline]
    pub fn set_skew(&mut self, angle: f32) {
        let det = self.determinant();
        let sign = signf(det);
        let rotated = self.columns[0].rotated(core::f32::consts::FRAC_PI_2 + angle);
        let length = self.columns[1].length();
        self.columns[1] = rotated.normalized() * (sign * length);
    }

    /// Replaces rotation and scale in one step (Godot
    /// `set_rotation_and_scale`).
    #[inline]
    pub fn set_rotation_and_scale(&mut self, rotation: f32, scale: Vector2) {
        let cr = rotation.cos();
        let sr = rotation.sin();
        self.columns[0] = Vector2::new(cr * scale.x, sr * scale.x);
        self.columns[1] = Vector2::new(-sr * scale.y, cr * scale.y);
    }

    /// Replaces rotation, scale, and skew in one step (Godot
    /// `set_rotation_scale_and_skew`).
    #[inline]
    pub fn set_rotation_scale_and_skew(&mut self, rotation: f32, scale: Vector2, skew: f32) {
        let cr = rotation.cos();
        let sr = rotation.sin();
        self.columns[0] = Vector2::new(cr * scale.x, sr * scale.x);
        self.columns[1] = Vector2::new(
            -(rotation + skew).sin() * scale.y,
            (rotation + skew).cos() * scale.y,
        );
    }

    /// Returns the determinant of the basis (Godot `determinant`).
    #[inline]
    pub fn determinant(self) -> f32 {
        self.columns[0].x * self.columns[1].y - self.columns[0].y * self.columns[1].x
    }

    /// Returns the basis scale, signed on Y by the determinant sign
    /// (Godot `get_scale`).
    #[inline]
    pub fn get_scale(self) -> Vector2 {
        let sign = signf(self.determinant());
        Vector2::new(self.columns[0].length(), sign * self.columns[1].length())
    }

    /// Normalizes the basis columns and applies `scale`
    /// (Godot `set_scale`).
    #[inline]
    pub fn set_scale(&mut self, scale: Vector2) {
        self.columns[0] = self.columns[0].normalized() * scale.x;
        self.columns[1] = self.columns[1].normalized() * scale.y;
    }

    /// Scales the transform (basis and origin) in place — left
    /// multiplication (Godot `scale`).
    #[inline]
    pub fn scale(&mut self, scale: Vector2) {
        self.scale_basis(scale);
        self.columns[2] = self.columns[2] * scale;
    }

    /// Scales only the basis in place (Godot `scale_basis`).
    #[inline]
    pub fn scale_basis(&mut self, scale: Vector2) {
        self.columns[0] = Vector2::new(self.columns[0].x * scale.x, self.columns[0].y * scale.y);
        self.columns[1] = Vector2::new(self.columns[1].x * scale.x, self.columns[1].y * scale.y);
    }

    /// Translates in the transform's local space (Godot `translate_local`).
    #[inline]
    pub fn translate_local(&mut self, translation: Vector2) {
        self.columns[2] += self.basis_xform(translation);
    }

    /// Returns the origin (Godot `get_origin`).
    #[inline]
    pub fn get_origin(self) -> Vector2 {
        self.columns[2]
    }

    /// Sets the origin (Godot `set_origin`).
    #[inline]
    pub fn set_origin(&mut self, origin: Vector2) {
        self.columns[2] = origin;
    }

    /// Returns this transform scaled about the origin (left
    /// multiplication, Godot `scaled`).
    #[inline]
    pub fn scaled(self, scale: Vector2) -> Self {
        let mut copy = self;
        copy.scale(scale);
        copy
    }

    /// Returns this transform with the basis scaled locally (right
    /// multiplication, Godot `scaled_local`).
    #[inline]
    pub fn scaled_local(self, scale: Vector2) -> Self {
        Self::from_axes(
            self.columns[0] * scale.x,
            self.columns[1] * scale.y,
            self.columns[2],
        )
    }

    /// Returns this transform with its origin offset (left
    /// multiplication, Godot `translated`).
    #[inline]
    pub fn translated(self, offset: Vector2) -> Self {
        Self::from_axes(self.columns[0], self.columns[1], self.columns[2] + offset)
    }

    /// Returns this transform with its origin offset in local space
    /// (right multiplication, Godot `translated_local`).
    #[inline]
    pub fn translated_local(self, offset: Vector2) -> Self {
        Self::from_axes(
            self.columns[0],
            self.columns[1],
            self.columns[2] + self.basis_xform(offset),
        )
    }

    /// Returns this transform rotated about the origin (left
    /// multiplication, Godot `rotated`).
    #[inline]
    pub fn rotated(self, angle: f32) -> Self {
        Self::from_rotation(angle) * self
    }

    /// Returns this transform rotated in its local space (right
    /// multiplication, Godot `rotated_local`).
    #[inline]
    pub fn rotated_local(self, angle: f32) -> Self {
        self * Self::from_rotation(angle)
    }

    /// Returns this transform with the origin cleared (Godot
    /// `untranslated`).
    #[inline]
    pub fn untranslated(self) -> Self {
        Self::from_axes(self.columns[0], self.columns[1], Vector2::ZERO)
    }

    /// Orthonormalizes the basis in place via Gram-Schmidt (Godot
    /// `orthonormalize`).
    #[inline]
    pub fn orthonormalize(&mut self) {
        let x = self.columns[0].normalized();
        let y = (self.columns[1] - x * x.dot(self.columns[1])).normalized();
        self.columns[0] = x;
        self.columns[1] = y;
    }

    /// Returns the orthonormalized transform (Godot `orthonormalized`).
    #[inline]
    pub fn orthonormalized(self) -> Self {
        let mut ortho = self;
        ortho.orthonormalize();
        ortho
    }

    /// Returns `true` if the basis is conformal (uniform scale + rotation,
    /// possibly mirrored) — matches Godot's two-case test with
    /// `Math::is_equal_approx` (Godot `is_conformal`).
    #[inline]
    pub fn is_conformal(self) -> bool {
        let c0 = self.columns[0];
        let c1 = self.columns[1];
        // Non-flipped case.
        if is_equal_approx(c0.x, c1.y) && is_equal_approx(c0.y, -c1.x) {
            return true;
        }
        // Flipped case.
        if is_equal_approx(c0.x, -c1.y) && is_equal_approx(c0.y, c1.x) {
            return true;
        }
        false
    }

    /// Componentwise approximate equality (Godot `is_equal_approx`).
    #[inline]
    pub fn is_equal_approx(self, other: Self) -> bool {
        self.columns[0].is_equal_approx(other.columns[0])
            && self.columns[1].is_equal_approx(other.columns[1])
            && self.columns[2].is_equal_approx(other.columns[2])
    }

    /// Componentwise exact equality including NaN identity (Godot
    /// `is_same`).
    #[inline]
    pub fn is_same(self, other: Self) -> bool {
        self.columns[0].is_same(other.columns[0])
            && self.columns[1].is_same(other.columns[1])
            && self.columns[2].is_same(other.columns[2])
    }

    /// Returns `true` when all elements are finite (Godot `is_finite`).
    #[inline]
    pub fn is_finite(self) -> bool {
        self.columns[0].is_finite() && self.columns[1].is_finite() && self.columns[2].is_finite()
    }

    /// Returns a transform that rotates this transform to look at
    /// `target` (Godot `looking_at`; differential validation pending).
    #[inline]
    pub fn looking_at(self, target: Vector2) -> Self {
        let rotation = self.get_rotation();
        let origin = self.get_origin();
        let mut return_trans = Self::from_rotation_position(rotation, origin);
        let target_position = self.affine_inverse().xform(target);
        let angle = (target_position * self.get_scale()).angle();
        return_trans.set_rotation(return_trans.get_rotation() + angle);
        return_trans
    }

    /// Transform composition (Godot `operator*=`).
    #[inline]
    pub fn compose_with(&mut self, other: Self) {
        self.columns[2] = self.xform(other.columns[2]);
        let x0 = self.tdotx(other.columns[0]);
        let x1 = self.tdoty(other.columns[0]);
        let y0 = self.tdotx(other.columns[1]);
        let y1 = self.tdoty(other.columns[1]);
        self.columns[0] = Vector2::new(x0, x1);
        self.columns[1] = Vector2::new(y0, y1);
    }

    /// Transforms a point, including translation (Godot `xform(Vector2)`;
    /// also `operator*`).
    #[inline]
    pub fn xform(self, v: Vector2) -> Vector2 {
        Vector2::new(self.tdotx(v), self.tdoty(v)) + self.columns[2]
    }

    /// Transforms a point by the inverse (Godot `xform_inv(Vector2)`).
    #[inline]
    pub fn xform_inv(self, v: Vector2) -> Vector2 {
        let v = v - self.columns[2];
        Vector2::new(self.columns[0].dot(v), self.columns[1].dot(v))
    }

    /// Transforms only the basis (Godot `basis_xform`).
    #[inline]
    pub fn basis_xform(self, v: Vector2) -> Vector2 {
        Vector2::new(self.tdotx(v), self.tdoty(v))
    }

    /// Transforms only the basis by the transpose (Godot
    /// `basis_xform_inv`).
    #[inline]
    pub fn basis_xform_inv(self, v: Vector2) -> Vector2 {
        Vector2::new(self.columns[0].dot(v), self.columns[1].dot(v))
    }

    /// Transforms a rectangle, returning the bounding box of the four
    /// transformed corners (Godot `xform(Rect2)`).
    #[inline]
    pub fn xform_rect(self, rect: Rect2) -> Rect2 {
        let x = self.columns[0] * rect.size.x;
        let y = self.columns[1] * rect.size.y;
        let pos = self.xform(rect.position);
        let mut new_rect = Rect2::new(pos, Vector2::ZERO);
        expand_to(&mut new_rect, pos + x);
        expand_to(&mut new_rect, pos + y);
        expand_to(&mut new_rect, pos + x + y);
        new_rect
    }

    /// Transforms a rectangle by the inverse, returning the bounding box
    /// of the four inverse-transformed corners (Godot `xform_inv(Rect2)`).
    #[inline]
    pub fn xform_inv_rect(self, rect: Rect2) -> Rect2 {
        let ends = [
            self.xform_inv(rect.position),
            self.xform_inv(Vector2::new(rect.position.x, rect.position.y + rect.size.y)),
            self.xform_inv(Vector2::new(
                rect.position.x + rect.size.x,
                rect.position.y + rect.size.y,
            )),
            self.xform_inv(Vector2::new(rect.position.x + rect.size.x, rect.position.y)),
        ];
        let mut new_rect = Rect2::new(ends[0], Vector2::ZERO);
        expand_to(&mut new_rect, ends[1]);
        expand_to(&mut new_rect, ends[2]);
        expand_to(&mut new_rect, ends[3]);
        new_rect
    }

    /// Smoothly interpolates toward `to` (rotation/skew via
    /// `lerp_angle`, scale/origin via lerp — Godot `interpolate_with`;
    /// differential validation pending).
    #[inline]
    pub fn interpolate_with(self, to: Self, weight: f32) -> Self {
        Self::from_rotation_scale_skew_position(
            lerp_angle(self.get_rotation(), to.get_rotation(), weight),
            self.get_scale().lerp(to.get_scale(), weight),
            lerp_angle(self.get_skew(), to.get_skew(), weight),
            self.get_origin().lerp(to.get_origin(), weight),
        )
    }
}

/// Godot `Rect2::expand_to` (in-place bounding-box growth).
#[inline]
fn expand_to(rect: &mut Rect2, to: Vector2) {
    let begin = rect.position.min(to);
    let end = (rect.position + rect.size).max(to);
    rect.position = begin;
    rect.size = end - begin;
}

/// Godot `SIGN()` for floats.
#[inline]
fn signf(v: f32) -> f32 {
    if v < 0.0 {
        -1.0
    } else if v > 0.0 {
        1.0
    } else {
        0.0
    }
}

impl Default for Transform2D {
    #[inline]
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// Element access: `t[0]` = X axis, `t[1]` = Y axis, `t[2]` = origin
/// (Godot `Transform2D::operator[]`).
impl Index<usize> for Transform2D {
    type Output = Vector2;

    #[inline]
    fn index(&self, index: usize) -> &Vector2 {
        match index {
            0 => &self.columns[0],
            1 => &self.columns[1],
            2 => &self.columns[2],
            _ => panic!("Transform2D index out of bounds: {index}"),
        }
    }
}

impl IndexMut<usize> for Transform2D {
    #[inline]
    fn index_mut(&mut self, index: usize) -> &mut Vector2 {
        match index {
            0 => &mut self.columns[0],
            1 => &mut self.columns[1],
            2 => &mut self.columns[2],
            _ => panic!("Transform2D index out of bounds: {index}"),
        }
    }
}

/// Transform composition (Godot `Transform2D * Transform2D`).
impl Mul for Transform2D {
    type Output = Transform2D;

    #[inline]
    fn mul(self, rhs: Transform2D) -> Transform2D {
        let mut t = self;
        t.compose_with(rhs);
        t
    }
}

impl MulAssign for Transform2D {
    #[inline]
    fn mul_assign(&mut self, rhs: Transform2D) {
        self.compose_with(rhs);
    }
}

/// Point transform (Godot `Transform2D * Vector2`).
impl Mul<Vector2> for Transform2D {
    type Output = Vector2;

    #[inline]
    fn mul(self, rhs: Vector2) -> Vector2 {
        self.xform(rhs)
    }
}

/// Rectangle transform (Godot `Transform2D * Rect2`).
impl Mul<Rect2> for Transform2D {
    type Output = Rect2;

    #[inline]
    fn mul(self, rhs: Rect2) -> Rect2 {
        self.xform_rect(rhs)
    }
}

/// Scales all columns (Godot `Transform2D * float`).
impl Mul<f32> for Transform2D {
    type Output = Transform2D;

    #[inline]
    fn mul(self, rhs: f32) -> Transform2D {
        Self::from_axes(
            self.columns[0] * rhs,
            self.columns[1] * rhs,
            self.columns[2] * rhs,
        )
    }
}

impl MulAssign<f32> for Transform2D {
    #[inline]
    fn mul_assign(&mut self, rhs: f32) {
        *self = *self * rhs;
    }
}

/// Divides all columns (Godot `Transform2D / float`).
impl core::ops::Div<f32> for Transform2D {
    type Output = Transform2D;

    #[inline]
    fn div(self, rhs: f32) -> Transform2D {
        Self::from_axes(
            self.columns[0] / rhs,
            self.columns[1] / rhs,
            self.columns[2] / rhs,
        )
    }
}

impl core::ops::DivAssign<f32> for Transform2D {
    #[inline]
    fn div_assign(&mut self, rhs: f32) {
        *self = *self / rhs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::deg_to_rad;

    const EPS: f32 = 1e-5;

    fn assert_v2_approx(actual: Vector2, expected: Vector2) {
        assert!(
            (actual.x - expected.x).abs() <= EPS && (actual.y - expected.y).abs() <= EPS,
            "expected {expected:?}, got {actual:?}"
        );
    }

    fn assert_f32_eq(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() <= EPS,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn identity_and_elements() {
        let id = Transform2D::identity();
        assert_eq!(id, Transform2D::default());
        assert_eq!(id.columns[0], Vector2::new(1.0, 0.0));
        assert_eq!(id.columns[1], Vector2::new(0.0, 1.0));
        assert_eq!(id.columns[2], Vector2::ZERO);
        assert_eq!(Transform2D::FLIP_X.columns[0], Vector2::new(-1.0, 0.0));
        assert_eq!(Transform2D::FLIP_Y.columns[1], Vector2::new(0.0, -1.0));
        let e = Transform2D::from_elements(1.0, 2.0, 3.0, 4.0, 5.0, 6.0);
        assert_eq!(e.columns[0], Vector2::new(1.0, 2.0));
        assert_eq!(e.columns[1], Vector2::new(3.0, 4.0));
        assert_eq!(e.columns[2], Vector2::new(5.0, 6.0));
        let t = Transform2D::from_axes(Vector2::RIGHT, Vector2::UP, Vector2::new(1.0, 2.0));
        assert_eq!(t.get_origin(), Vector2::new(1.0, 2.0));
        let result = std::panic::catch_unwind(|| id[3]);
        assert!(result.is_err());
        assert_eq!(id[0], Vector2::new(1.0, 0.0));
    }

    #[test]
    fn rotation_constructors_and_accessors() {
        let t = Transform2D::from_rotation_position(deg_to_rad(90.0), Vector2::new(3.0, 4.0));
        // 90° clockwise (Y-down): X axis points down (0, 1).
        assert_v2_approx(t.columns[0], Vector2::new(0.0, 1.0));
        assert_v2_approx(t.columns[1], Vector2::new(-1.0, 0.0));
        assert_f32_eq(t.get_rotation(), deg_to_rad(90.0));
        assert_v2_approx(t.get_origin(), Vector2::new(3.0, 4.0));
        assert_f32_eq(t.determinant(), 1.0);
        assert_v2_approx(t.get_scale(), Vector2::ONE);
        // set_rotation preserves scale.
        let mut r = Transform2D::from_axes(
            Vector2::new(2.0, 0.0),
            Vector2::new(0.0, 3.0),
            Vector2::ZERO,
        );
        r.set_rotation(0.0);
        assert_v2_approx(r.get_scale(), Vector2::new(2.0, 3.0));
        assert_f32_eq(r.get_rotation(), 0.0);
        // Determinant sign flips scale.y.
        let mut flip = Transform2D::FLIP_X;
        assert_f32_eq(flip.get_scale().x, 1.0);
        flip.set_rotation(0.0);
        assert_v2_approx(flip.get_scale(), Vector2::new(1.0, -1.0));
    }

    #[test]
    fn xform_and_inverse() {
        let t = Transform2D::from_rotation_position(deg_to_rad(90.0), Vector2::new(10.0, 0.0));
        // Point (1, 0) rotated 90° (Y-down: +X -> +Y) then translated.
        assert_v2_approx(t.xform(Vector2::new(1.0, 0.0)), Vector2::new(10.0, 1.0));
        // Round-trip with affine inverse.
        let p = Vector2::new(3.5, -7.25);
        assert_v2_approx(t.affine_inverse().xform(t.xform(p)), p);
        // inverse() (rotation-only assumption) also round-trips here.
        assert_v2_approx(t.inverse().xform(t.xform(p)), p);
        // Scaled matrix: affine_inverse round-trips, plain inverse does not.
        let s = Transform2D::from_axes(
            Vector2::new(2.0, 0.0),
            Vector2::new(0.0, 4.0),
            Vector2::new(1.0, 1.0),
        );
        assert_v2_approx(s.affine_inverse().xform(s.xform(p)), p);
        // basis_xform excludes translation.
        assert_v2_approx(
            t.basis_xform(Vector2::new(1.0, 0.0)),
            Vector2::new(0.0, 1.0),
        );
        // xform_inv = transpose * (v - origin).
        assert_v2_approx(t.xform_inv(t.xform(p)), p);
    }

    #[test]
    fn composition_matches_manual() {
        let a = Transform2D::from_rotation_position(deg_to_rad(30.0), Vector2::new(1.0, 2.0));
        let b = Transform2D::from_rotation_position(deg_to_rad(-45.0), Vector2::new(-3.0, 0.5));
        let p = Vector2::new(2.0, -1.0);
        // (a * b) * p == a * (b * p)
        assert_v2_approx((a * b).xform(p), a.xform(b.xform(p)));
        let mut c = a;
        c *= b;
        assert!(c.is_equal_approx(a * b));
        // Scaling composition.
        let sc = Transform2D::from_axes(
            Vector2::new(2.0, 0.0),
            Vector2::new(0.0, 2.0),
            Vector2::ZERO,
        );
        assert_v2_approx((sc * a).xform(p), sc.xform(a.xform(p)));
    }

    #[test]
    fn scale_skew_orthonormalize() {
        let mut t = Transform2D::from_axes(
            Vector2::new(3.0, 0.0),
            Vector2::new(0.0, -2.0),
            Vector2::new(5.0, 6.0),
        );
        assert_v2_approx(t.get_scale(), Vector2::new(3.0, -2.0));
        t.set_scale(Vector2::new(1.0, 1.0));
        assert_v2_approx(t.columns[0], Vector2::new(1.0, 0.0));
        assert_v2_approx(t.columns[1], Vector2::new(0.0, -1.0));
        // scale() scales basis and origin.
        let mut u = Transform2D::from_axes(
            Vector2::new(1.0, 0.0),
            Vector2::new(0.0, 1.0),
            Vector2::new(1.0, 1.0),
        );
        u.scale(Vector2::new(2.0, 3.0));
        assert_v2_approx(u.columns[0], Vector2::new(2.0, 0.0));
        assert_v2_approx(u.columns[1], Vector2::new(0.0, 3.0));
        assert_v2_approx(u.columns[2], Vector2::new(2.0, 3.0));
        // orthonormalize: skewed basis -> rotation.
        let mut skewed = Transform2D::from_axes(
            Vector2::new(2.0, 0.0),
            Vector2::new(1.0, 1.0),
            Vector2::ZERO,
        );
        skewed.orthonormalize();
        assert_f32_eq(skewed.determinant(), 1.0);
        assert_f32_eq(skewed.columns[0].length(), 1.0);
        assert_f32_eq(skewed.columns[1].length(), 1.0);
        assert_f32_eq(skewed.columns[0].dot(skewed.columns[1]), 0.0);
        // skew round-trip: set_skew then get_skew.
        let mut sk = Transform2D::from_rotation_scale_skew_position(
            0.3,
            Vector2::new(2.0, 3.0),
            0.2,
            Vector2::ZERO,
        );
        assert_f32_eq(sk.get_skew(), 0.2);
        sk.set_skew(0.0);
        assert_f32_eq(sk.get_skew(), 0.0);
        // conformal checks.
        assert!(Transform2D::identity().is_conformal());
        assert!(Transform2D::FLIP_X.is_conformal());
        let stretch = Transform2D::from_axes(
            Vector2::new(2.0, 0.0),
            Vector2::new(0.0, 3.0),
            Vector2::ZERO,
        );
        assert!(!stretch.is_conformal());
    }

    #[test]
    fn scaled_translated_rotated_variants() {
        let t = Transform2D::from_rotation_position(deg_to_rad(90.0), Vector2::new(1.0, 2.0));
        let p = Vector2::new(4.0, 0.0);
        // scaled = left multiplication (about world origin).
        let sc = Transform2D::from_axes(
            Vector2::new(2.0, 0.0),
            Vector2::new(0.0, 2.0),
            Vector2::ZERO,
        );
        assert_v2_approx((sc * t).xform(p), t.scaled(Vector2::new(2.0, 2.0)).xform(p));
        // scaled_local scales basis columns only.
        let sl = t.scaled_local(Vector2::new(2.0, 2.0));
        assert_v2_approx(sl.columns[0], t.columns[0] * 2.0);
        assert_v2_approx(sl.columns[2], t.columns[2]);
        // translated offsets origin directly; translated_local via basis.
        assert_v2_approx(
            t.translated(Vector2::new(1.0, 0.0)).get_origin(),
            Vector2::new(2.0, 2.0),
        );
        let tl = t.translated_local(Vector2::new(1.0, 0.0));
        assert_v2_approx(
            tl.get_origin(),
            t.get_origin() + t.basis_xform(Vector2::new(1.0, 0.0)),
        );
        // rotated() equals left multiplication by the rotation;
        // rotated_local() equals right multiplication.
        let r = deg_to_rad(15.0);
        let lhs = t.rotated(r);
        let rhs = Transform2D::from_rotation(r) * t;
        assert!(lhs.is_equal_approx(rhs));
        assert_v2_approx(
            t.rotated_local(r).xform(p),
            t.xform(Transform2D::from_rotation(r).xform(p)),
        );
        // untranslated clears origin.
        assert_eq!(t.untranslated().get_origin(), Vector2::ZERO);
        // translate_local mutates.
        let mut m = t;
        let before = m.get_origin();
        m.translate_local(Vector2::new(1.0, 0.0));
        assert_v2_approx(
            m.get_origin(),
            before + m.basis_xform(Vector2::new(1.0, 0.0)),
        );
    }

    #[test]
    fn rect_xform_and_scalar_ops() {
        let t = Transform2D::from_rotation_position(deg_to_rad(90.0), Vector2::new(0.0, 0.0));
        let r = Rect2::new(Vector2::new(1.0, 0.0), Vector2::new(2.0, 1.0));
        // 90° rotation (Y-down): (x, y) -> (-y, x).
        let tr = t * r;
        assert_v2_approx(tr.position, Vector2::new(-1.0, 1.0));
        assert_v2_approx(tr.size, Vector2::new(1.0, 2.0));
        // Round-trip bounding boxes through affine inverse.
        let back = t.affine_inverse() * tr;
        assert!(back.position.x <= r.position.x + EPS);
        assert!(back.position.y <= r.position.y + EPS);
        // Scalar multiply/divide scales every column.
        let s = Transform2D::IDENTITY * 2.0;
        assert_v2_approx(s.columns[0], Vector2::new(2.0, 0.0));
        assert_v2_approx(s.columns[2], Vector2::ZERO);
        let d = s / 2.0;
        assert_eq!(d, Transform2D::IDENTITY);
        let mut m = Transform2D::IDENTITY;
        m *= 3.0;
        assert_v2_approx(m.columns[1], Vector2::new(0.0, 3.0));
        let mut dm = Transform2D::IDENTITY * 4.0;
        dm /= 2.0;
        assert_v2_approx(dm.columns[0], Vector2::new(2.0, 0.0));
    }

    #[test]
    fn approx_and_finite_checks() {
        let a = Transform2D::from_rotation(0.5);
        let b = Transform2D::from_rotation(0.5);
        assert!(a.is_equal_approx(b));
        assert!(a.is_same(b));
        assert!(a.is_finite());
        let nan_t = Transform2D::from_axes(
            Vector2::new(f32::NAN, 0.0),
            Vector2::new(0.0, 1.0),
            Vector2::ZERO,
        );
        assert!(!nan_t.is_finite());
        assert!(!nan_t.is_equal_approx(a));
        // is_same treats NaN == NaN.
        assert!(nan_t.is_same(nan_t));
    }
}
