//! Godot `TransformInterpolator` port (upstream `transform_interpolator.h`
//! and `.cpp`).
//!
//! Decides per-basis between linear interpolation and quaternion slerp
//! (`find_method` → `Method::Lerp` / `Slerp` / `ScaledSlerp`) and applies it
//! to `Transform2D` / `Transform3D` / `Basis`. Out-parameters become return
//! values. Upstream's `_basis_is_orthogonal_any_scale` helper is not ported:
//! it is only referenced from a commented-out block in `_test_basis`.
use crate::basis::Basis;
use crate::math::{is_equal_approx_with_tol, CMP_EPSILON};
use crate::quaternion::Quaternion;
use crate::transform2d::Transform2D;
use crate::transform3d::Transform3D;
use crate::vector3::Vector3;

/// Upstream `TransformInterpolator::Method`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Upstream `INTERP_LERP` — component-wise basis lerp.
    Lerp,
    /// Upstream `INTERP_SLERP` — pure rotation quaternion slerp.
    Slerp,
    /// Upstream `INTERP_SCALED_SLERP` — slerp of normalized axes with the
    /// column scales lerped separately.
    ScaledSlerp,
}

/// Namespaced port of upstream `TransformInterpolator`.
pub struct TransformInterpolator;

impl TransformInterpolator {
    /// Interpolates a `Transform2D`. If the determinant *polarity* differs
    /// (handedness flip), the basis is taken from `curr` uninterpolated and
    /// only the origin is lerped (physics-interpolation special case). The
    /// untouched third column is taken from `curr` — always `(0, 0)` for
    /// valid transforms, matching a fresh `r_result` upstream.
    pub fn interpolate_transform_2d(
        prev: Transform2D,
        curr: Transform2D,
        fraction: f32,
    ) -> Transform2D {
        if (prev.determinant() >= 0.0) != (curr.determinant() >= 0.0) {
            // Upstream copies curr's columns into r_result and only lerps
            // the origin; starting from curr gives the same result (its
            // third column is (0, 0) for any valid Transform2D).
            let mut result = curr;
            result.set_origin(prev.get_origin().lerp(curr.get_origin(), fraction));
            return result;
        }
        prev.interpolate_with(curr, fraction)
    }

    /// Interpolates a `Transform3D`: origin lerp + method-selecting basis
    /// interpolation.
    pub fn interpolate_transform_3d(
        prev: Transform3D,
        curr: Transform3D,
        fraction: f32,
    ) -> Transform3D {
        let mut result = prev;
        result.origin = prev.origin + (curr.origin - prev.origin) * fraction;
        result.basis = Self::interpolate_basis(prev.basis, curr.basis, fraction);
        result
    }

    /// Picks the method via [`find_method`](Self::find_method) and applies
    /// it (the slower generic path, e.g. for GDScript).
    pub fn interpolate_basis(prev: Basis, curr: Basis, fraction: f32) -> Basis {
        let method = Self::find_method(prev, curr);
        Self::interpolate_basis_via_method(prev, curr, fraction, method)
    }

    /// [`interpolate_transform_3d`](Self::interpolate_transform_3d) with a
    /// caller-chosen method.
    pub fn interpolate_transform_3d_via_method(
        prev: Transform3D,
        curr: Transform3D,
        fraction: f32,
        method: Method,
    ) -> Transform3D {
        let mut result = prev;
        result.origin = prev.origin + (curr.origin - prev.origin) * fraction;
        result.basis = Self::interpolate_basis_via_method(prev.basis, curr.basis, fraction, method);
        result
    }

    /// Applies `method` to the basis pair (unknown methods fall back to
    /// linear, mirroring the upstream `default:` switch arm).
    pub fn interpolate_basis_via_method(
        prev: Basis,
        curr: Basis,
        fraction: f32,
        method: Method,
    ) -> Basis {
        match method {
            Method::Slerp => basis_slerp_unchecked(prev, curr, fraction),
            Method::ScaledSlerp => interpolate_basis_scaled_slerp(prev, curr, fraction),
            Method::Lerp => interpolate_basis_linear(prev, curr, fraction),
        }
    }

    /// Basic checksum of a transform (origin − row0 + row1 − row2 sums),
    /// used by upstream tests to compare transforms cheaply.
    pub fn checksum_transform_3d(transform: Transform3D) -> f32 {
        let mut sum = vec3_sum(transform.origin);
        sum -= vec3_sum(transform.basis.rows[0]);
        sum += vec3_sum(transform.basis.rows[1]);
        sum -= vec3_sum(transform.basis.rows[2]);
        sum
    }

    /// Selects the interpolation method for a basis pair: `Lerp` if either
    /// basis is non-orthogonal / wrongly scaled / degenerate, or the pair
    /// is nearly identical; otherwise the classification of the *second*
    /// basis wins (`ScaledSlerp` when it needed column normalization,
    /// else `Slerp`). The second-wins asymmetry matches upstream
    /// `_test_basis` call order (CodeRabbit #4915157489 — upstream-faithful,
    /// doc corrected rather than behavior diverging).
    pub fn find_method(a: Basis, b: Basis) -> Method {
        let (method, q0) = test_basis(a, false);
        if method == Method::Lerp {
            return method;
        }
        let (method, q1) = test_basis(b, false);
        if method == Method::Lerp {
            return method;
        }
        // Are they close together? Same test that reverts to lerp inside
        // the slerp routine.
        let cosom = q0.dot(q1).abs();
        if (1.0 - cosom) <= CMP_EPSILON {
            return Method::Lerp;
        }
        method
    }
}

fn vec3_sum(v: Vector3) -> f32 {
    v.x + v.y + v.z
}

/// Normalizes in place; returns the pre-normalization length (0 → zeroed).
fn vec3_normalize(v: &mut Vector3) -> f32 {
    let lengthsq = v.length_squared();
    if lengthsq == 0.0 {
        *v = Vector3::ZERO;
        return 0.0;
    }
    let length = lengthsq.sqrt();
    v.x /= length;
    v.y /= length;
    v.z /= length;
    length
}

fn vec3_is_equal_approx(a: Vector3, b: Vector3, tolerance: f32) -> bool {
    is_equal_approx_with_tol(a.x, b.x, tolerance)
        && is_equal_approx_with_tol(a.y, b.y, tolerance)
        && is_equal_approx_with_tol(a.z, b.z, tolerance)
}

/// Gram-Schmidt orthonormalization in place; returns the column lengths.
fn basis_orthonormalize(r_basis: &mut Basis) -> Vector3 {
    let mut x = r_basis.get_column(0);
    let mut y = r_basis.get_column(1);
    let mut z = r_basis.get_column(2);
    let mut lengths = Vector3::ZERO;
    lengths.x = vec3_normalize(&mut x);
    y -= x * x.dot(y);
    lengths.y = vec3_normalize(&mut y);
    z -= x * x.dot(z) + y * y.dot(z);
    lengths.z = vec3_normalize(&mut z);
    r_basis.set_column(0, x);
    r_basis.set_column(1, y);
    r_basis.set_column(2, z);
    lengths
}

fn basis_is_orthogonal(p_basis: Basis, p_epsilon: f32) -> bool {
    let identity = Basis::IDENTITY;
    let m = p_basis * p_basis.transposed();
    vec3_is_equal_approx(m[0], identity[0], p_epsilon)
        && vec3_is_equal_approx(m[1], identity[1], p_epsilon)
        && vec3_is_equal_approx(m[2], identity[2], p_epsilon)
}

/// Unchecked basis→quaternion (assumes a sane rotation basis).
fn basis_to_quat_unchecked(p_basis: Basis) -> Quaternion {
    let m = p_basis;
    let trace = m.rows[0][0] + m.rows[1][1] + m.rows[2][2];
    let mut temp = [0.0_f32; 4];
    if trace > 0.0 {
        let mut s = (trace + 1.0).sqrt();
        temp[3] = s * 0.5;
        s = 0.5 / s;
        temp[0] = (m.rows[2][1] - m.rows[1][2]) * s;
        temp[1] = (m.rows[0][2] - m.rows[2][0]) * s;
        temp[2] = (m.rows[1][0] - m.rows[0][1]) * s;
    } else {
        let i = if m.rows[0][0] < m.rows[1][1] {
            if m.rows[1][1] < m.rows[2][2] {
                2
            } else {
                1
            }
        } else if m.rows[0][0] < m.rows[2][2] {
            2
        } else {
            0
        };
        let j = (i + 1) % 3;
        let k = (i + 2) % 3;
        let mut s = (m.rows[i][i] - m.rows[j][j] - m.rows[k][k] + 1.0).sqrt();
        temp[i] = s * 0.5;
        s = 0.5 / s;
        temp[3] = (m.rows[k][j] - m.rows[j][k]) * s;
        temp[j] = (m.rows[j][i] + m.rows[i][j]) * s;
        temp[k] = (m.rows[k][i] + m.rows[i][k]) * s;
    }
    Quaternion::new(temp[0], temp[1], temp[2], temp[3])
}

/// Unchecked quaternion slerp (near-identical inputs fall back to lerp).
fn quat_slerp_unchecked(p_from: Quaternion, p_to: Quaternion, p_fraction: f32) -> Quaternion {
    let mut to1 = p_to;
    let mut cosom = p_from.dot(p_to);
    if cosom < 0.0 {
        cosom = -cosom;
        to1 = Quaternion::new(-p_to.x, -p_to.y, -p_to.z, -p_to.w);
    }
    let (scale0, scale1) = if (1.0 - cosom) > CMP_EPSILON {
        let omega = crate::math::acos(cosom);
        let sinom = crate::math::sin(omega);
        (
            crate::math::sin((1.0 - p_fraction) * omega) / sinom,
            crate::math::sin(p_fraction * omega) / sinom,
        )
    } else {
        (1.0 - p_fraction, p_fraction)
    };
    Quaternion::new(
        scale0 * p_from.x + scale1 * to1.x,
        scale0 * p_from.y + scale1 * to1.y,
        scale0 * p_from.z + scale1 * to1.z,
        scale0 * p_from.w + scale1 * to1.w,
    )
}

fn basis_slerp_unchecked(p_from: Basis, p_to: Basis, p_fraction: f32) -> Basis {
    let from = basis_to_quat_unchecked(p_from);
    let to = basis_to_quat_unchecked(p_to);
    Basis::from_quaternion(quat_slerp_unchecked(from, to, p_fraction))
}

fn interpolate_basis_scaled_slerp(mut p_prev: Basis, mut p_curr: Basis, p_fraction: f32) -> Basis {
    // Normalize both and find lengths.
    let lengths_prev = basis_orthonormalize(&mut p_prev);
    let lengths_curr = basis_orthonormalize(&mut p_curr);
    let mut result = basis_slerp_unchecked(p_prev, p_curr, p_fraction);
    // Now the result is unit length basis, we need to scale. Note the
    // column/row order of the basis is weird (see upstream comment).
    let lengths_lerped = lengths_prev + (lengths_curr - lengths_prev) * p_fraction;
    result[0] *= lengths_lerped;
    result[1] *= lengths_lerped;
    result[2] *= lengths_lerped;
    result
}

fn interpolate_basis_linear(p_prev: Basis, p_curr: Basis, p_fraction: f32) -> Basis {
    let mut result = p_prev.lerp(p_curr, p_fraction);
    // Guard against a zero-scale basis (bodge per upstream): a row this
    // small would break cross products elsewhere.
    for (n, axis) in result.rows.iter_mut().enumerate() {
        let smallest = 0.0001_f32;
        if axis.length_squared() < smallest * smallest {
            // Setting a different component per axis helps avoid all axes
            // pointing the same direction.
            axis[n] = smallest;
        }
    }
    result
}

/// Tests one basis for slerp eligibility. `needed_normalize` is by-value
/// exactly as upstream (the caller's flag is *not* updated by this call).
fn test_basis(mut p_basis: Basis, r_needed_normalize: bool) -> (Method, Quaternion) {
    let mut needed_normalize = r_needed_normalize;
    // Axis lengths (squared).
    let mut al = Vector3::new(
        p_basis.get_column(0).length_squared(),
        p_basis.get_column(1).length_squared(),
        p_basis.get_column(2).length_squared(),
    );
    if needed_normalize || !vec3_is_equal_approx(al, Vector3::ONE, 0.001) {
        // Non-unit scale: detect a scaled (but not sheared) basis, which
        // can still be slerped by normalizing first and lerping scales.
        // If any axis is really small it is unlikely to be a valid
        // rotation (or is scaled too small to deal with float error).
        let sl_epsilon = 0.00001_f32;
        if al.x < sl_epsilon || al.y < sl_epsilon || al.z < sl_epsilon {
            return (Method::Lerp, Quaternion::IDENTITY);
        }
        al.x = al.x.sqrt();
        al.y = al.y.sqrt();
        al.z = al.z.sqrt();
        p_basis.set_column(0, p_basis.get_column(0) / al.x);
        p_basis.set_column(1, p_basis.get_column(1) / al.y);
        p_basis.set_column(2, p_basis.get_column(2) / al.z);
        // If we needed to normalize one of the two bases, the caller path
        // makes sure the second call returns SCALED_SLERP as well (via the
        // per-call flag — see the by-value note above; upstream relies on
        // both bases taking the same path through find_method).
        needed_normalize = true;
    }
    // Less stringent tests than the built-in slerp; the standard Godot
    // slerp is too susceptible to float error to be useful.
    let det = p_basis.determinant();
    if !is_equal_approx_with_tol(det, 1.0, 0.01) {
        return (Method::Lerp, Quaternion::IDENTITY);
    }
    if !basis_is_orthogonal(p_basis, 0.01) {
        return (Method::Lerp, Quaternion::IDENTITY);
    }
    let quat = basis_to_quat_unchecked(p_basis);
    if !quat.is_normalized() {
        return (Method::Lerp, Quaternion::IDENTITY);
    }
    let method = if needed_normalize {
        Method::ScaledSlerp
    } else {
        Method::Slerp
    };
    (method, quat)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector2::Vector2;

    const SQRT2_2: f32 = std::f32::consts::FRAC_1_SQRT_2;

    fn rotation_z(degrees: f32) -> Basis {
        let euler = Vector3::new(0.0, 0.0, crate::math::deg_to_rad(degrees));
        Basis::from_quaternion(Quaternion::from_euler(euler))
    }

    #[test]
    fn find_method_selection() {
        // Identical quaternions → cosine1 → lerp fallback.
        assert_eq!(
            TransformInterpolator::find_method(Basis::IDENTITY, Basis::IDENTITY),
            Method::Lerp
        );
        // Orthogonal unit rotation pair → slerp.
        assert_eq!(
            TransformInterpolator::find_method(Basis::IDENTITY, rotation_z(90.0)),
            Method::Slerp
        );
        // Uniformly scaled basis → scaled slerp.
        let scaled = rotation_z(90.0) * Basis::from_scale(Vector3::new(2.0, 2.0, 2.0));
        assert_eq!(
            TransformInterpolator::find_method(Basis::IDENTITY, scaled),
            Method::ScaledSlerp
        );
        // Degenerate (near-zero) axis → lerp.
        let mut degenerate = Basis::IDENTITY;
        degenerate.set_column(0, Vector3::new(1e-7, 0.0, 0.0));
        assert_eq!(
            TransformInterpolator::find_method(Basis::IDENTITY, degenerate),
            Method::Lerp
        );
    }

    #[test]
    fn interpolate_basis_slerp_midpoint() {
        let to = rotation_z(90.0);
        let result = TransformInterpolator::interpolate_basis_via_method(
            Basis::IDENTITY,
            to,
            0.5,
            Method::Slerp,
        );
        // 45° about Z: first column ≈ (√2/2, √2/2, 0).
        let expected = Vector3::new(SQRT2_2, SQRT2_2, 0.0);
        assert!(result.get_column(0).distance_to(expected) < 1e-4);
        // Generic path must agree with the explicit-method path.
        let generic = TransformInterpolator::interpolate_basis(Basis::IDENTITY, to, 0.5);
        assert!(generic.get_column(0).distance_to(result.get_column(0)) < 1e-5);
    }

    #[test]
    fn interpolate_basis_linear_zero_scale_guard() {
        let zero = Basis::from_scale(Vector3::ZERO);
        let result =
            TransformInterpolator::interpolate_basis_via_method(zero, zero, 0.5, Method::Lerp);
        for (n, row) in result.rows.iter().enumerate() {
            assert!(row[n] >= 0.0001 - 1e-6, "row {n} not bodged: {row:?}");
        }
    }

    #[test]
    fn interpolate_transform_3d_origin_and_basis() {
        let prev = Transform3D::IDENTITY;
        let mut curr = Transform3D::IDENTITY;
        curr.origin = Vector3::new(2.0, 0.0, 0.0);
        curr.basis = rotation_z(90.0);
        let result = TransformInterpolator::interpolate_transform_3d(prev, curr, 0.5);
        assert!(result.origin.distance_to(Vector3::new(1.0, 0.0, 0.0)) < 1e-6);
        // find_method(identity, rot90) = slerp → 45° basis.
        let expected = Vector3::new(SQRT2_2, SQRT2_2, 0.0);
        assert!(result.basis.get_column(0).distance_to(expected) < 1e-4);
        // Via-method with explicit lerp: basis = linear midpoint.
        let via_lerp = TransformInterpolator::interpolate_transform_3d_via_method(
            prev,
            curr,
            0.5,
            Method::Lerp,
        );
        assert!(via_lerp.origin.distance_to(result.origin) < 1e-6);
    }

    #[test]
    fn interpolate_transform_2d_paths() {
        let mut prev = Transform2D::IDENTITY;
        prev.set_origin(Vector2::new(0.0, 0.0));
        let mut curr = Transform2D::IDENTITY;
        curr.set_origin(Vector2::new(2.0, 0.0));
        curr.columns[0] = Vector2::new(0.0, 1.0);
        curr.columns[1] = Vector2::new(-1.0, 0.0);
        // Same determinant polarity → interpolate_with path.
        let result = TransformInterpolator::interpolate_transform_2d(prev, curr, 0.5);
        let expected = prev.interpolate_with(curr, 0.5);
        assert!(result.columns[0].distance_to(expected.columns[0]) < 1e-6);
        assert!(result.get_origin().distance_to(Vector2::new(1.0, 0.0)) < 1e-6);
        // Polarity flip: curr gets a negative-x scale → det < 0.
        let mut flipped = Transform2D::IDENTITY;
        flipped.columns[0] = Vector2::new(-2.0, 0.0);
        flipped.set_origin(Vector2::new(4.0, 0.0));
        assert!(prev.determinant() * flipped.determinant() < 0.0);
        let result = TransformInterpolator::interpolate_transform_2d(prev, flipped, 0.5);
        assert_eq!(result.columns[0], flipped.columns[0]);
        assert_eq!(result.columns[1], flipped.columns[1]);
        assert!(result.get_origin().distance_to(Vector2::new(2.0, 0.0)) < 1e-6);
    }

    #[test]
    fn checksum_and_scaled_slerp() {
        // Identity: 0 − 1 + 1 − 1 = −1.
        let sum = TransformInterpolator::checksum_transform_3d(Transform3D::IDENTITY);
        assert!((sum - (-1.0)).abs() < 1e-6);

        // Scaled slerp lerps column scales: scale 2 → 4 at f = 0.5 → 3.
        let prev = Basis::from_scale(Vector3::new(2.0, 2.0, 2.0));
        let curr = rotation_z(90.0) * Basis::from_scale(Vector3::new(4.0, 4.0, 4.0));
        let result = TransformInterpolator::interpolate_basis_via_method(
            prev,
            curr,
            0.5,
            Method::ScaledSlerp,
        );
        let length = result.get_column(0).length();
        assert!((length - 3.0).abs() < 1e-3, "column length {length}");
    }
}
