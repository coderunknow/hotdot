//! `Transform3D` — port of Godot `core/math/transform_3d.h` / `.cpp`.
//!
//! Layout matches upstream: a [`Basis`] plus an `origin` vector. `xform_inv`
//! uses the transpose (unsafe with non-uniform scaling — same as
//! upstream; use [`affine_inverse`](Self::affine_inverse) for the safe
//! inverse). `String` formatting and `Vector<Vector3>` (packed array)
//! overloads are deferred; each method documents its upstream Godot name.
use crate::aabb::AABB;
use crate::basis::Basis;
use crate::plane::Plane;
use crate::vector3::Vector3;
use core::ops::{Div, Mul};

/// 3D transform (Godot `Transform3D`): basis + origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform3D {
    /// Rotation/scale basis (Godot `Transform3D::basis`).
    pub basis: Basis,
    /// Translation (Godot `Transform3D::origin`).
    pub origin: Vector3,
}

impl Transform3D {
    /// Identity transform.
    pub const IDENTITY: Self = Self {
        basis: Basis::IDENTITY,
        origin: Vector3::ZERO,
    };
    /// Mirror transform across the X axis (Godot `Transform3D::FLIP_X`).
    pub const FLIP_X: Self = Self {
        basis: Basis::FLIP_X,
        origin: Vector3::ZERO,
    };
    /// Mirror transform across the Y axis (Godot `Transform3D::FLIP_Y`).
    pub const FLIP_Y: Self = Self {
        basis: Basis::FLIP_Y,
        origin: Vector3::ZERO,
    };
    /// Mirror transform across the Z axis (Godot `Transform3D::FLIP_Z`).
    pub const FLIP_Z: Self = Self {
        basis: Basis::FLIP_Z,
        origin: Vector3::ZERO,
    };

    /// Creates a transform from a basis and origin (Godot
    /// `Transform3D(basis, origin)`).
    #[inline]
    pub const fn new(basis: Basis, origin: Vector3) -> Self {
        Self { basis, origin }
    }

    /// Creates a transform from three axis columns and an origin (Godot
    /// `Transform3D(x, y, z, origin)`).
    #[inline]
    pub const fn from_axes(x: Vector3, y: Vector3, z: Vector3, origin: Vector3) -> Self {
        Self {
            basis: Basis::from_axes(x, y, z),
            origin,
        }
    }

    /// Creates a transform from twelve elements (Godot's 12-`real_t`
    /// constructor).
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub const fn from_elements(
        xx: f32,
        xy: f32,
        xz: f32,
        yx: f32,
        yy: f32,
        yz: f32,
        zx: f32,
        zy: f32,
        zz: f32,
        ox: f32,
        oy: f32,
        oz: f32,
    ) -> Self {
        Self {
            basis: Basis::from_elements(xx, xy, xz, yx, yy, yz, zx, zy, zz),
            origin: Vector3::new(ox, oy, oz),
        }
    }

    /// The identity transform (Godot `Transform3D()`).
    #[inline]
    pub fn identity() -> Self {
        Self::IDENTITY
    }

    /// Sets all twelve elements (Godot `set`).
    #[allow(clippy::too_many_arguments)]
    pub fn set(
        &mut self,
        xx: f32,
        xy: f32,
        xz: f32,
        yx: f32,
        yy: f32,
        yz: f32,
        zx: f32,
        zy: f32,
        zz: f32,
        tx: f32,
        ty: f32,
        tz: f32,
    ) {
        self.basis.set(xx, xy, xz, yx, yy, yz, zx, zy, zz);
        self.origin = Vector3::new(tx, ty, tz);
    }

    /// Inverts in place, assuming a rotation-only basis (Godot
    /// `invert`; upstream FIXME documents the assumption — use
    /// [`affine_invert`](Self::affine_invert) for scaling matrices).
    pub fn invert(&mut self) {
        self.basis.transpose();
        self.origin = self.basis.xform(-self.origin);
    }

    /// Returns the rotation-only inverse (Godot `inverse`).
    #[inline]
    pub fn inverse(self) -> Self {
        let mut ret = self;
        ret.invert();
        ret
    }

    /// Full affine inverse in place (Godot `affine_invert`).
    pub fn affine_invert(&mut self) {
        self.basis.invert();
        self.origin = self.basis.xform(-self.origin);
    }

    /// Returns the full affine inverse (Godot `affine_inverse`).
    #[inline]
    pub fn affine_inverse(self) -> Self {
        let mut ret = self;
        ret.affine_invert();
        ret
    }

    /// Left-multiplying rotation (Godot `rotated(axis, angle)`).
    pub fn rotated(self, axis: Vector3, angle: f32) -> Self {
        // Equivalent to left multiplication.
        let p_basis = Basis::from_axis_angle(axis, angle);
        Self::new(p_basis * self.basis, p_basis.xform(self.origin))
    }

    /// Right-multiplying rotation (Godot `rotated_local(axis, angle)`).
    pub fn rotated_local(self, axis: Vector3, angle: f32) -> Self {
        // Equivalent to right multiplication.
        let p_basis = Basis::from_axis_angle(axis, angle);
        Self::new(self.basis * p_basis, self.origin)
    }

    /// In-place [`rotated`](Self::rotated) (Godot `rotate`).
    #[inline]
    pub fn rotate(&mut self, axis: Vector3, angle: f32) {
        *self = self.rotated(axis, angle);
    }

    /// Rotates only the basis (Godot `rotate_basis`).
    #[inline]
    pub fn rotate_basis(&mut self, axis: Vector3, angle: f32) {
        self.basis.rotate(axis, angle);
    }

    /// Returns a copy whose basis looks at `target` from its origin
    /// (Godot `looking_at`; `target` is absolute).
    pub fn looking_at(self, target: Vector3, up: Vector3, use_model_front: bool) -> Self {
        // Upstream release builds skip the origin == target check.
        let mut t = self;
        t.basis = Basis::looking_at(target - self.origin, up, use_model_front);
        t
    }

    /// Sets the transform to look from `eye` to `target` (Godot
    /// `set_look_at`).
    pub fn set_look_at(
        &mut self,
        eye: Vector3,
        target: Vector3,
        up: Vector3,
        use_model_front: bool,
    ) {
        self.basis = Basis::looking_at(target - eye, up, use_model_front);
        self.origin = eye;
    }

    /// Scales basis and origin in place (Godot `scale`).
    #[inline]
    pub fn scale(&mut self, scale: Vector3) {
        self.basis.scale(scale);
        self.origin *= scale;
    }

    /// Left-multiplying scale (Godot `scaled`).
    #[inline]
    pub fn scaled(self, scale: Vector3) -> Self {
        // Equivalent to left multiplication.
        Self::new(self.basis.scaled(scale), self.origin * scale)
    }

    /// Right-multiplying scale (Godot `scaled_local`).
    #[inline]
    pub fn scaled_local(self, scale: Vector3) -> Self {
        // Equivalent to right multiplication.
        Self::new(self.basis.scaled_local(scale), self.origin)
    }

    /// Scales only the basis (Godot `scale_basis`).
    #[inline]
    pub fn scale_basis(&mut self, scale: Vector3) {
        self.basis.scale(scale);
    }

    /// Translates along the local axes (Godot
    /// `translate_local(tx, ty, tz)`).
    #[inline]
    pub fn translate_local_xyz(&mut self, tx: f32, ty: f32, tz: f32) {
        self.translate_local(Vector3::new(tx, ty, tz));
    }

    /// Translates along the local axes (Godot
    /// `translate_local(translation)`).
    pub fn translate_local(&mut self, translation: Vector3) {
        for i in 0..3 {
            self.origin[i] += self.basis[i].dot(translation);
        }
    }

    /// Left-multiplying translation (Godot `translated`).
    #[inline]
    pub fn translated(self, translation: Vector3) -> Self {
        // Equivalent to left multiplication.
        Self::new(self.basis, self.origin + translation)
    }

    /// Right-multiplying translation (Godot `translated_local`).
    #[inline]
    pub fn translated_local(self, translation: Vector3) -> Self {
        // Equivalent to right multiplication.
        Self::new(self.basis, self.origin + self.basis.xform(translation))
    }

    /// Orthonormalizes the basis in place (Godot `orthonormalize`).
    #[inline]
    pub fn orthonormalize(&mut self) {
        self.basis.orthonormalize();
    }

    /// Returns an orthonormalized copy (Godot `orthonormalized`).
    #[inline]
    pub fn orthonormalized(self) -> Self {
        let mut copy = self;
        copy.orthonormalize();
        copy
    }

    /// Re-orthogonalizes the basis (Godot `orthogonalize`).
    #[inline]
    pub fn orthogonalize(&mut self) {
        self.basis.orthogonalize();
    }

    /// Returns an orthogonalized copy (Godot `orthogonalized`).
    #[inline]
    pub fn orthogonalized(self) -> Self {
        let mut copy = self;
        copy.orthogonalize();
        copy
    }

    /// Approximate equality (Godot `is_equal_approx`).
    pub fn is_equal_approx(self, other: Self) -> bool {
        self.basis.is_equal_approx(other.basis) && self.origin.is_equal_approx(other.origin)
    }

    /// Exact equality with NaN == NaN (Godot `is_same`).
    pub fn is_same(self, other: Self) -> bool {
        self.basis.is_same(other.basis) && self.origin.is_same(other.origin)
    }

    /// Returns `true` when all elements are finite (Godot `is_finite`).
    pub fn is_finite(self) -> bool {
        self.basis.is_finite() && self.origin.is_finite()
    }

    /// Transforms a point, including translation (Godot
    /// `xform(Vector3)`).
    #[inline]
    pub fn xform(self, v: Vector3) -> Vector3 {
        Vector3::new(
            self.basis[0].dot(v) + self.origin.x,
            self.basis[1].dot(v) + self.origin.y,
            self.basis[2].dot(v) + self.origin.z,
        )
    }

    /// Transforms a point by the transpose (Godot `xform_inv`);
    /// **unsafe with non-uniform scaling** — upstream comment: use the
    /// affine inverse for safe results.
    #[inline]
    pub fn xform_inv(self, v: Vector3) -> Vector3 {
        let v = v - self.origin;
        Vector3::new(
            self.basis.rows[0].x * v.x + self.basis.rows[1].x * v.y + self.basis.rows[2].x * v.z,
            self.basis.rows[0].y * v.x + self.basis.rows[1].y * v.y + self.basis.rows[2].y * v.z,
            self.basis.rows[0].z * v.x + self.basis.rows[1].z * v.y + self.basis.rows[2].z * v.z,
        )
    }

    /// Transforms an AABB, returning the bounding box of the
    /// transformed corners (Godot `xform(AABB)`).
    pub fn xform_aabb(self, aabb: AABB) -> AABB {
        // https://dev.theomader.com/transform-bounding-boxes/
        let min = aabb.position;
        let max = aabb.position + aabb.size;
        let mut tmin = [0.0f32; 3];
        let mut tmax = [0.0f32; 3];
        let min_arr = [min.x, min.y, min.z];
        let max_arr = [max.x, max.y, max.z];
        let origin_arr = [self.origin.x, self.origin.y, self.origin.z];
        for i in 0..3 {
            tmin[i] = origin_arr[i];
            tmax[i] = origin_arr[i];
            for j in 0..3 {
                let e = self.basis[i][j] * min_arr[j];
                let f = self.basis[i][j] * max_arr[j];
                if e < f {
                    tmin[i] += e;
                    tmax[i] += f;
                } else {
                    tmin[i] += f;
                    tmax[i] += e;
                }
            }
        }
        let position = Vector3::new(tmin[0], tmin[1], tmin[2]);
        let size = Vector3::new(tmax[0] - tmin[0], tmax[1] - tmin[1], tmax[2] - tmin[2]);
        AABB::new(position, size)
    }

    /// Transforms an AABB by the inverse, returning the bounding box
    /// of the eight transformed corners (Godot `xform_inv(AABB)`).
    pub fn xform_inv_aabb(self, aabb: AABB) -> AABB {
        let p = aabb.position;
        let s = aabb.size;
        let vertices = [
            Vector3::new(p.x + s.x, p.y + s.y, p.z + s.z),
            Vector3::new(p.x + s.x, p.y + s.y, p.z),
            Vector3::new(p.x + s.x, p.y, p.z + s.z),
            Vector3::new(p.x + s.x, p.y, p.z),
            Vector3::new(p.x, p.y + s.y, p.z + s.z),
            Vector3::new(p.x, p.y + s.y, p.z),
            Vector3::new(p.x, p.y, p.z + s.z),
            Vector3::new(p.x, p.y, p.z),
        ];

        let mut ret = AABB::new(self.xform_inv(vertices[0]), Vector3::ZERO);
        for vertex in vertices.iter().skip(1) {
            ret.expand_to(self.xform_inv(*vertex));
        }
        ret
    }

    /// Transforms a plane safely via the inverse basis (Godot
    /// `xform(Plane)`).
    pub fn xform_plane(self, plane: Plane) -> Plane {
        let mut b = self.basis.inverse();
        b.transpose();
        self.xform_fast(plane, b)
    }

    /// Transforms a plane by the inverse (Godot `xform_inv(Plane)`).
    pub fn xform_inv_plane(self, plane: Plane) -> Plane {
        let inv = self.affine_inverse();
        let basis_transpose = self.basis.transposed();
        Self::xform_inv_fast(plane, inv, basis_transpose)
    }

    /// Fast plane transform with a precomputed inverse-transpose basis
    /// (Godot `xform_fast`).
    pub fn xform_fast(self, plane: Plane, basis_inverse_transpose: Basis) -> Plane {
        // Transform a single point on the plane.
        let point = self.xform(plane.normal * plane.d);
        // Use inverse transpose for correct normals with non-uniform
        // scaling.
        let normal = basis_inverse_transpose.xform(plane.normal).normalized();
        let d = normal.dot(point);
        Plane::new(normal, d)
    }

    /// Fast inverse plane transform with precomputed inverses (Godot
    /// `xform_inv_fast`).
    pub fn xform_inv_fast(plane: Plane, inverse: Self, basis_transpose: Basis) -> Plane {
        // Transform a single point on the plane.
        let point = inverse.xform(plane.normal * plane.d);
        // Use transpose for correct normals with non-uniform scaling.
        let normal = basis_transpose.xform(plane.normal).normalized();
        let d = normal.dot(point);
        Plane::new(normal, d)
    }

    /// Applies `other` after `self` via the basis transpose (Godot
    /// `inverse_xform`).
    pub fn inverse_xform(self, other: Self) -> Self {
        let v = other.origin - self.origin;
        Self::new(self.basis.transpose_xform(other.basis), self.basis.xform(v))
    }

    /// Composition: applies `p_transform` after `self` (Godot
    /// `operator*=`).
    pub fn mul_transform(&mut self, p_transform: Self) {
        self.origin = self.xform(p_transform.origin);
        self.basis *= p_transform.basis;
    }

    /// Interpolates between two transforms (Godot `interpolate_with`).
    pub fn interpolate_with(self, to: Self, weight: f32) -> Self {
        let src_scale = self.basis.get_scale();
        let src_rot = self.basis.get_rotation_quaternion();
        let src_loc = self.origin;

        let dst_scale = to.basis.get_scale();
        let dst_rot = to.basis.get_rotation_quaternion();
        let dst_loc = to.origin;

        let interp_rot = src_rot.slerp(dst_rot, weight).normalized();
        let interp_scale = src_scale.lerp(dst_scale, weight);
        let interp_basis = Basis::from_quaternion_scale(interp_rot, interp_scale);

        Self::new(interp_basis, src_loc.lerp(dst_loc, weight))
    }
}

impl Default for Transform3D {
    #[inline]
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Mul for Transform3D {
    type Output = Self;

    fn mul(self, p_transform: Self) -> Self {
        let mut t = self;
        t.mul_transform(p_transform);
        t
    }
}

impl Mul<f32> for Transform3D {
    type Output = Self;

    #[inline]
    fn mul(self, val: f32) -> Self {
        Self::new(self.basis * val, self.origin * val)
    }
}

impl Div<f32> for Transform3D {
    type Output = Self;

    #[inline]
    fn div(self, val: f32) -> Self {
        Self::new(self.basis / val, self.origin / val)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::deg_to_rad;
    use core::f32::consts::PI;

    const EPS: f32 = 1e-4;

    fn assert_v3_approx(actual: Vector3, expected: Vector3) {
        assert!(
            (actual.x - expected.x).abs() <= EPS
                && (actual.y - expected.y).abs() <= EPS
                && (actual.z - expected.z).abs() <= EPS,
            "expected {expected:?}, got {actual:?}"
        );
    }

    #[test]
    fn identity_and_xform() {
        let id = Transform3D::IDENTITY;
        assert_eq!(id, Transform3D::default());
        let v = Vector3::new(1.0, -2.0, 3.0);
        assert_v3_approx(id.xform(v), v);
        assert_v3_approx(id.xform_inv(v), v);
        assert_eq!(Transform3D::FLIP_X.basis, Basis::FLIP_X);
    }

    #[test]
    fn rotation_and_translation() {
        let t = Transform3D::new(
            Basis::from_axis_angle(Vector3::UP, deg_to_rad(90.0)),
            Vector3::new(1.0, 0.0, 0.0),
        );
        // +90° about Y maps +X to -Z, then translate by (1, 0, 0).
        assert_v3_approx(t.xform(Vector3::RIGHT), Vector3::new(1.0, 0.0, -1.0));
        // Inverse round trip (rotation-only basis).
        assert_v3_approx(t.inverse().xform(t.xform(v())), v());
        // translated() is left-multiplication (origin shifts directly).
        let tr = t.translated(Vector3::new(0.0, 5.0, 0.0));
        assert_v3_approx(tr.origin, Vector3::new(1.0, 5.0, 0.0));
        // translated_local() moves along the local axes.
        let tl = t.translated_local(Vector3::RIGHT);
        assert_v3_approx(tl.origin, Vector3::new(1.0, 0.0, -1.0));
    }

    fn v() -> Vector3 {
        Vector3::new(0.5, 1.5, -2.5)
    }

    #[test]
    fn affine_inverse_with_scale() {
        let t = Transform3D::new(
            Basis::from_scale(Vector3::new(2.0, 3.0, 4.0)),
            Vector3::new(1.0, -2.0, 0.5),
        );
        let p = v();
        // Affine inverse round-trips exactly.
        assert_v3_approx(t.affine_inverse().xform(t.xform(p)), p);
        // xform_inv (transpose) does NOT round-trip with non-uniform
        // scale — upstream documents this as unsafe.
        let got = t.xform_inv(t.xform(p));
        assert!(
            (got - p).length() > 0.1,
            "transpose should not invert scale",
        );
    }

    #[test]
    fn composition_matches_manual() {
        let a = Transform3D::new(
            Basis::from_axis_angle(Vector3::new(1.0, 2.0, 3.0).normalized(), 0.7),
            Vector3::new(1.0, 2.0, 3.0),
        );
        let b = Transform3D::new(
            Basis::from_scale(Vector3::new(1.5, 2.0, 0.5)),
            Vector3::new(-1.0, 0.5, 2.0),
        );
        let p = v();
        // (a * b) * p == a * (b * p)
        assert_v3_approx((a * b).xform(p), a.xform(b.xform(p)));
        // inverse_xform follows the upstream transpose formula exactly
        // (transform_3d.h:116-120): basis = a^T * b, origin = a * (b.origin
        // - a.origin). It is NOT the affine-inverse composition — pin it
        // against an independent re-derivation.
        let inv = a.inverse_xform(b);
        let manual = Transform3D::new(
            a.basis.transposed() * b.basis,
            a.basis.xform(b.origin - a.origin),
        );
        assert_v3_approx(inv.xform(p), manual.xform(p));
    }

    #[test]
    fn aabb_xform_contains_corners() {
        let t = Transform3D::new(
            Basis::from_axis_angle(Vector3::UP, deg_to_rad(45.0)),
            Vector3::new(1.0, 2.0, 3.0),
        );
        let aabb = AABB::new(Vector3::new(-1.0, -1.0, -1.0), Vector3::new(2.0, 2.0, 2.0));
        let out = t.xform_aabb(aabb);
        // All eight corners are inside the transformed box.
        for sx in [-1.0_f32, 1.0] {
            for sy in [-1.0_f32, 1.0] {
                for sz in [-1.0_f32, 1.0] {
                    let corner = Vector3::new(sx, sy, sz);
                    let tc = t.xform(corner);
                    for i in 0..3 {
                        let lo = [out.position.x, out.position.y, out.position.z][i];
                        let hi = [out.get_end().x, out.get_end().y, out.get_end().z][i];
                        let c = [tc.x, tc.y, tc.z][i];
                        assert!(
                            c >= lo - EPS && c <= hi + EPS,
                            "corner {tc:?} outside {out:?}",
                        );
                    }
                }
            }
        }
        // xform_inv_aabb inverse-maps the world box back to the local
        // frame (rotation-only basis => exact), so `back` must contain the
        // ORIGINAL center.
        let back = t.xform_inv_aabb(out);
        let center = aabb.get_center();
        assert!(back.has_point(center), "center {center:?} in {back:?}");
    }

    #[test]
    fn plane_xform_keeps_point_on_plane() {
        let t = Transform3D::new(
            Basis::from_scale(Vector3::new(2.0, 2.0, 2.0)),
            Vector3::new(1.0, 0.0, 0.0),
        );
        let plane = Plane::new(Vector3::UP, 5.0); // y = 5
        let point_on = Vector3::new(3.0, 5.0, -2.0);
        let moved = t.xform_plane(plane);
        let moved_point = t.xform(point_on);
        assert!((moved.normal.dot(moved_point) - moved.d).abs() <= EPS);
        // Inverse plane transform maps back.
        let back = t.xform_inv_plane(moved);
        let back_point = t.affine_inverse().xform(moved_point);
        assert!((back.normal.dot(back_point) - back.d).abs() <= EPS);
    }

    #[test]
    fn interpolate_with_endpoints() {
        let a = Transform3D::new(
            Basis::from_axis_angle(Vector3::UP, 0.0),
            Vector3::new(0.0, 0.0, 0.0),
        );
        let b = Transform3D::new(
            Basis::from_axis_angle(Vector3::UP, deg_to_rad(90.0)),
            Vector3::new(10.0, 0.0, 0.0),
        );
        assert!(a.interpolate_with(b, 0.0).is_equal_approx(a));
        assert!(a.interpolate_with(b, 1.0).is_equal_approx(b));
        let mid = a.interpolate_with(b, 0.5);
        let (axis, angle) = mid.basis.get_axis_angle();
        assert_v3_approx(axis, Vector3::UP);
        assert!((angle - deg_to_rad(45.0)).abs() <= EPS, "angle {angle}");
        assert_v3_approx(mid.origin, Vector3::new(5.0, 0.0, 0.0));
    }

    #[test]
    fn rotate_scale_translate_variants() {
        let mut t = Transform3D::IDENTITY;
        t.rotate(Vector3::UP, PI / 2.0);
        t.translate_local_xyz(1.0, 0.0, 0.0);
        // Local +X after +90° yaw points at -Z.
        assert_v3_approx(t.origin, Vector3::new(0.0, 0.0, -1.0));
        // scale() scales origin too; scaled_local() does not.
        let s = Transform3D::new(Basis::IDENTITY, Vector3::new(2.0, 4.0, 6.0));
        let scaled = s.scaled(Vector3::new(2.0, 2.0, 2.0));
        assert_v3_approx(scaled.origin, Vector3::new(4.0, 8.0, 12.0));
        assert_v3_approx(s.scaled_local(Vector3::new(2.0, 2.0, 2.0)).origin, s.origin);
        // Scalar ops.
        let half = s * 0.5;
        assert_v3_approx(half.origin, Vector3::new(1.0, 2.0, 3.0));
        assert_v3_approx((half / 0.5).origin, s.origin);
    }

    #[test]
    fn set_look_at_and_looking_at() {
        let mut t = Transform3D::IDENTITY;
        t.set_look_at(
            Vector3::new(0.0, 0.0, 5.0),
            Vector3::ZERO,
            Vector3::UP,
            false,
        );
        assert_v3_approx(t.origin, Vector3::new(0.0, 0.0, 5.0));
        // Local -Z points toward the target (default convention).
        let fwd = t.basis.xform(Vector3::new(0.0, 0.0, -1.0));
        assert_v3_approx(fwd, Vector3::new(0.0, 0.0, -1.0));
        let t2 = t.looking_at(Vector3::new(5.0, 0.0, 5.0), Vector3::UP, false);
        assert_v3_approx(t2.origin, t.origin);
    }

    #[test]
    fn orthonormalize_path() {
        let mut t = Transform3D::new(
            Basis::from_axes(
                Vector3::new(2.0, 0.1, 0.0),
                Vector3::new(0.0, 3.0, 0.0),
                Vector3::new(0.0, 0.0, 4.0),
            ),
            Vector3::ZERO,
        );
        t.orthonormalize();
        assert!(t.basis.is_orthonormal());
    }
}
