//! `Basis` — port of Godot `core/math/basis.h` / `.cpp`.
//!
//! Layout matches upstream: `rows[3]` stores the matrix **transposed**
//! (basis axes are columns; see the upstream row/column comment), so
//! `xform` is a row-dot product and `xform_inv` multiplies by the
//! transpose. Each method documents its upstream Godot name. `String`
//! formatting is deferred; `is_symmetric` (upstream `MATH_CHECKS`-only)
//! stays private to [`Basis::diagonalize`].
use crate::math::{
    self, acos, asin, is_equal_approx, is_equal_approx_with_tol, is_zero_approx, signf, EulerOrder,
    CMP_EPSILON, CMP_EPSILON2, SQRT12, UNIT_EPSILON,
};
use crate::quaternion::Quaternion;
use crate::vector3::Vector3;
use core::ops::{Add, Div, DivAssign, Index, IndexMut, Mul, MulAssign, Sub};

/// 3x3 basis matrix (Godot `Basis`), stored as three transposed rows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Basis {
    /// Matrix rows (transposed storage — `rows[i]` holds element `[i][*]`).
    pub rows: [Vector3; 3],
}

impl Basis {
    /// The identity basis.
    pub const IDENTITY: Self = Self::from_elements(1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0);
    /// Mirror transform across the X axis (Godot `Basis::FLIP_X`).
    pub const FLIP_X: Self = Self {
        rows: [
            Vector3::new(-1.0, 0.0, 0.0),
            Vector3::new(0.0, 1.0, 0.0),
            Vector3::new(0.0, 0.0, 1.0),
        ],
    };
    /// Mirror transform across the Y axis (Godot `Basis::FLIP_Y`).
    pub const FLIP_Y: Self = Self {
        rows: [
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(0.0, -1.0, 0.0),
            Vector3::new(0.0, 0.0, 1.0),
        ],
    };
    /// Mirror transform across the Z axis (Godot `Basis::FLIP_Z`).
    pub const FLIP_Z: Self = Self {
        rows: [
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(0.0, 1.0, 0.0),
            Vector3::new(0.0, 0.0, -1.0),
        ],
    };

    /// Creates a basis from nine row-major elements (Godot's 9-`real_t`
    /// constructor: `xx..zz` fill `rows[0][0]..rows[2][2]`).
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
    ) -> Self {
        Self {
            rows: [
                Vector3::new(xx, xy, xz),
                Vector3::new(yx, yy, yz),
                Vector3::new(zx, zy, zz),
            ],
        }
    }

    /// Creates a basis from three basis-axis **columns** (Godot's
    /// `(x_axis, y_axis, z_axis)` constructor — storage is transposed).
    #[inline]
    pub const fn from_axes(x_axis: Vector3, y_axis: Vector3, z_axis: Vector3) -> Self {
        Self {
            rows: [
                Vector3::new(x_axis.x, y_axis.x, z_axis.x),
                Vector3::new(x_axis.y, y_axis.y, z_axis.y),
                Vector3::new(x_axis.z, y_axis.z, z_axis.z),
            ],
        }
    }

    /// The identity basis (Godot `Basis()`).
    #[inline]
    pub fn identity() -> Self {
        Self::IDENTITY
    }

    /// Sets all nine elements (Godot `set`).
    #[allow(clippy::too_many_arguments)]
    #[inline]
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
    ) {
        self.rows[0] = Vector3::new(xx, xy, xz);
        self.rows[1] = Vector3::new(yx, yy, yz);
        self.rows[2] = Vector3::new(zx, zy, zz);
    }

    /// Sets the basis axes as columns (Godot `set_columns`).
    #[inline]
    pub fn set_columns(&mut self, x: Vector3, y: Vector3, z: Vector3) {
        self.set_column(0, x);
        self.set_column(1, y);
        self.set_column(2, z);
    }

    /// Returns basis axis `index` as a column (Godot `get_column`).
    #[inline]
    pub fn get_column(self, index: usize) -> Vector3 {
        Vector3::new(
            self.rows[0][index],
            self.rows[1][index],
            self.rows[2][index],
        )
    }

    /// Sets basis axis `index` from a column (Godot `set_column`).
    #[inline]
    pub fn set_column(&mut self, index: usize, value: Vector3) {
        self.rows[0][index] = value.x;
        self.rows[1][index] = value.y;
        self.rows[2][index] = value.z;
    }

    /// Returns the main diagonal (Godot `get_main_diagonal`).
    #[inline]
    pub fn get_main_diagonal(self) -> Vector3 {
        Vector3::new(self.rows[0].x, self.rows[1].y, self.rows[2].z)
    }

    /// Sets every element to zero (Godot `set_zero`).
    #[inline]
    pub fn set_zero(&mut self) {
        self.rows[0] = Vector3::ZERO;
        self.rows[1] = Vector3::ZERO;
        self.rows[2] = Vector3::ZERO;
    }

    /// Transposed-dot helpers (Godot `tdotx` / `tdoty` / `tdotz`).
    #[inline]
    pub fn tdotx(self, v: Vector3) -> f32 {
        self.rows[0].x * v.x + self.rows[1].x * v.y + self.rows[2].x * v.z
    }

    /// See [`tdotx`](Self::tdotx) (Godot `tdoty`).
    #[inline]
    pub fn tdoty(self, v: Vector3) -> f32 {
        self.rows[0].y * v.x + self.rows[1].y * v.y + self.rows[2].y * v.z
    }

    /// See [`tdotx`](Self::tdotx) (Godot `tdotz`).
    #[inline]
    pub fn tdotz(self, v: Vector3) -> f32 {
        self.rows[0].z * v.x + self.rows[1].z * v.y + self.rows[2].z * v.z
    }

    /// Multiplies this basis by the transpose of `m` (Godot
    /// `transpose_xform`).
    pub fn transpose_xform(self, m: Self) -> Self {
        // result[i][j] = transposed(self).rows[i] dot m.get_column(j).
        let t = self.transposed();
        Self {
            rows: [
                Vector3::new(
                    t.rows[0].dot(m.get_column(0)),
                    t.rows[0].dot(m.get_column(1)),
                    t.rows[0].dot(m.get_column(2)),
                ),
                Vector3::new(
                    t.rows[1].dot(m.get_column(0)),
                    t.rows[1].dot(m.get_column(1)),
                    t.rows[1].dot(m.get_column(2)),
                ),
                Vector3::new(
                    t.rows[2].dot(m.get_column(0)),
                    t.rows[2].dot(m.get_column(1)),
                    t.rows[2].dot(m.get_column(2)),
                ),
            ],
        }
    }

    /// Inverts in place via cofactors (Godot `invert`).
    pub fn invert(&mut self) {
        let cofac = |r1: usize, c1: usize, r2: usize, c2: usize| {
            self.rows[r1][c1] * self.rows[r2][c2] - self.rows[r1][c2] * self.rows[r2][c1]
        };
        let co = [cofac(1, 1, 2, 2), cofac(1, 2, 2, 0), cofac(1, 0, 2, 1)];
        let det = self.rows[0][0] * co[0] + self.rows[0][1] * co[1] + self.rows[0][2] * co[2];
        // Upstream release builds skip the MATH_CHECKS det == 0 guard;
        // det == 0 yields non-finite values here (documented parity).
        let s = 1.0 / det;
        self.set(
            co[0] * s,
            cofac(0, 2, 2, 1) * s,
            cofac(0, 1, 1, 2) * s,
            co[1] * s,
            cofac(0, 0, 2, 2) * s,
            cofac(0, 2, 1, 0) * s,
            co[2] * s,
            cofac(0, 1, 2, 0) * s,
            cofac(0, 0, 1, 1) * s,
        );
    }

    /// Returns the inverted basis (Godot `inverse`).
    #[inline]
    pub fn inverse(self) -> Self {
        let mut inv = self;
        inv.invert();
        inv
    }

    /// Transposes in place (Godot `transpose`).
    #[inline]
    pub fn transpose(&mut self) {
        std::mem::swap(&mut self.rows[0].y, &mut self.rows[1].x);
        std::mem::swap(&mut self.rows[0].z, &mut self.rows[2].x);
        std::mem::swap(&mut self.rows[1].z, &mut self.rows[2].y);
    }

    /// Returns the transposed basis (Godot `transposed`).
    #[inline]
    pub fn transposed(self) -> Self {
        let mut tr = self;
        tr.transpose();
        tr
    }

    /// Gram-Schmidt orthonormalization in place (Godot
    /// `orthonormalize`).
    pub fn orthonormalize(&mut self) {
        let mut x = self.get_column(0);
        let mut y = self.get_column(1);
        let mut z = self.get_column(2);

        x = x.normalized();
        y = (y - x * x.dot(y)).normalized();
        z = (z - x * x.dot(z) - y * y.dot(z)).normalized();

        self.set_column(0, x);
        self.set_column(1, y);
        self.set_column(2, z);
    }

    /// Returns an orthonormalized copy (Godot `orthonormalized`).
    #[inline]
    pub fn orthonormalized(self) -> Self {
        let mut c = self;
        c.orthonormalize();
        c
    }

    /// Re-orthogonalizes preserving scale (Godot `orthogonalize`).
    pub fn orthogonalize(&mut self) {
        let scl = self.get_scale();
        self.orthonormalize();
        self.scale_local(scl);
    }

    /// Returns an orthogonalized copy (Godot `orthogonalized`).
    #[inline]
    pub fn orthogonalized(self) -> Self {
        let mut c = self;
        c.orthogonalize();
        c
    }

    /// Returns `true` when basis axes are mutually perpendicular (Godot
    /// `is_orthogonal`).
    pub fn is_orthogonal(self) -> bool {
        let x = self.get_column(0);
        let y = self.get_column(1);
        let z = self.get_column(2);
        is_zero_approx(x.dot(y)) && is_zero_approx(x.dot(z)) && is_zero_approx(y.dot(z))
    }

    /// Returns `true` when basis axes are orthonormal (Godot
    /// `is_orthonormal`).
    pub fn is_orthonormal(self) -> bool {
        let x = self.get_column(0);
        let y = self.get_column(1);
        let z = self.get_column(2);
        is_equal_approx(x.length_squared(), 1.0)
            && is_equal_approx(y.length_squared(), 1.0)
            && is_equal_approx(z.length_squared(), 1.0)
            && is_zero_approx(x.dot(y))
            && is_zero_approx(x.dot(z))
            && is_zero_approx(y.dot(z))
    }

    /// Returns `true` when the basis is orthogonal with uniform scale
    /// (Godot `is_conformal`).
    pub fn is_conformal(self) -> bool {
        let x = self.get_column(0);
        let y = self.get_column(1);
        let z = self.get_column(2);
        let x_len_sq = x.length_squared();
        is_equal_approx(x_len_sq, y.length_squared())
            && is_equal_approx(x_len_sq, z.length_squared())
            && is_zero_approx(x.dot(y))
            && is_zero_approx(x.dot(z))
            && is_zero_approx(y.dot(z))
    }

    /// Returns `true` when only the diagonal is non-zero (Godot
    /// `is_diagonal`).
    pub fn is_diagonal(self) -> bool {
        is_zero_approx(self.rows[0].y)
            && is_zero_approx(self.rows[0].z)
            && is_zero_approx(self.rows[1].x)
            && is_zero_approx(self.rows[1].z)
            && is_zero_approx(self.rows[2].x)
            && is_zero_approx(self.rows[2].y)
    }

    /// Returns `true` when the basis is a pure rotation (Godot
    /// `is_rotation`).
    pub fn is_rotation(self) -> bool {
        self.is_conformal() && is_equal_approx_with_tol(self.determinant(), 1.0, UNIT_EPSILON)
    }

    /// Returns `true` when the matrix is symmetric (Godot
    /// `is_symmetric`, upstream `MATH_CHECKS`-only; used by
    /// [`diagonalize`](Self::diagonalize)).
    fn is_symmetric(self) -> bool {
        is_equal_approx(self.rows[0].y, self.rows[1].x)
            && is_equal_approx(self.rows[0].z, self.rows[2].x)
            && is_equal_approx(self.rows[1].z, self.rows[2].y)
    }

    /// Diagonalizes a symmetric matrix with the Jacobi method (Godot
    /// `diagonalize`); returns the accumulated rotation and mutates
    /// `self` in place.
    pub fn diagonalize(&mut self) -> Self {
        // Upstream: only implemented for symmetric matrices.
        debug_assert!(self.is_symmetric(), "Basis must be symmetric");
        const ITE_MAX: usize = 1024;

        let mut off_matrix_norm_2 = self.rows[0].y * self.rows[0].y
            + self.rows[0].z * self.rows[0].z
            + self.rows[1].z * self.rows[1].z;

        let mut ite = 0;
        let mut acc_rot = Self::IDENTITY;
        while off_matrix_norm_2 > CMP_EPSILON2 && ite < ITE_MAX {
            ite += 1;
            let el01_2 = self.rows[0].y * self.rows[0].y;
            let el02_2 = self.rows[0].z * self.rows[0].z;
            let el12_2 = self.rows[1].z * self.rows[1].z;
            // Find the pivot element.
            let (i, j): (usize, usize) = if el01_2 > el02_2 {
                if el12_2 > el01_2 {
                    (1, 2)
                } else {
                    (0, 1)
                }
            } else if el12_2 > el02_2 {
                (1, 2)
            } else {
                (0, 2)
            };

            // Compute the rotation angle.
            let angle = if is_equal_approx(self.rows[j][j], self.rows[i][i]) {
                core::f32::consts::PI / 4.0
            } else {
                0.5 * (2.0 * self.rows[i][j] / (self.rows[j][j] - self.rows[i][j])).atan()
            };

            // Compute the rotation matrix.
            let mut rot = Self::IDENTITY;
            let c = angle.cos();
            let s = angle.sin();
            rot.rows[i][i] = c;
            rot.rows[j][j] = c;
            rot.rows[i][j] = -s;
            rot.rows[j][i] = s;

            // Update the off matrix norm.
            off_matrix_norm_2 -= self.rows[i][j] * self.rows[i][j];

            // Apply the rotation.
            *self = rot * (*self) * rot.transposed();
            acc_rot = rot * acc_rot;
        }

        acc_rot
    }

    /// Builds a diagonal basis from a scale (Godot `from_scale`).
    #[inline]
    pub fn from_scale(scale: Vector3) -> Self {
        Self::from_elements(scale.x, 0.0, 0.0, 0.0, scale.y, 0.0, 0.0, 0.0, scale.z)
    }

    /// Multiplies each row by the corresponding scale component —
    /// global (world-space) scaling (Godot `scale`, basis.cpp:235).
    #[inline]
    pub fn scale(&mut self, scale: Vector3) {
        self.rows[0] *= scale.x;
        self.rows[1] *= scale.y;
        self.rows[2] *= scale.z;
    }

    /// Returns the left-scaled copy (Godot `scaled`).
    #[inline]
    pub fn scaled(self, scale: Vector3) -> Self {
        let mut m = self;
        m.scale(scale);
        m
    }

    /// Scales componentwise in the local frame (Godot `scale_local`).
    #[inline]
    pub fn scale_local(&mut self, scale: Vector3) {
        self.rows[0] *= scale;
        self.rows[1] *= scale;
        self.rows[2] *= scale;
    }

    /// Returns the locally scaled copy (Godot `scaled_local`).
    #[inline]
    pub fn scaled_local(self, scale: Vector3) -> Self {
        let mut m = self;
        m.scale_local(scale);
        m
    }

    /// In-place variant of [`scaled_orthogonal`](Self::scaled_orthogonal)
    /// (Godot `scale_orthogonal`).
    #[inline]
    pub fn scale_orthogonal(&mut self, scale: Vector3) {
        *self = self.scaled_orthogonal(scale);
    }

    /// Scales an orthonormalized reference frame back onto `self`
    /// (Godot `scaled_orthogonal`).
    pub fn scaled_orthogonal(self, scale: Vector3) -> Self {
        let mut m = self;
        let s = Vector3::new(-1.0, -1.0, -1.0) + scale;
        let sign = (s.x + s.y + s.z) < 0.0;
        let b = m.orthonormalized();
        let s = b.xform_inv(s);
        let s_arr = [s.x, s.y, s.z];
        let b_cols = [b.get_column(0), b.get_column(1), b.get_column(2)];
        let mut dots = [0.0f32; 3];
        for (i, &s_i) in s_arr.iter().enumerate() {
            let ci = m.get_column(i).normalized();
            for (j, &cj) in b_cols.iter().enumerate() {
                dots[j] += s_i * ci.dot(cj).abs();
            }
        }
        let mut dots_v = Vector3::new(dots[0], dots[1], dots[2]);
        if sign != ((dots_v.x + dots_v.y + dots_v.z) < 0.0) {
            dots_v = -dots_v;
        }
        m.scale_local(Vector3::ONE + dots_v);
        m
    }

    /// Returns the average row length (Godot `get_uniform_scale`).
    pub fn get_uniform_scale(self) -> f32 {
        (self.rows[0].length() + self.rows[1].length() + self.rows[2].length()) / 3.0
    }

    /// Returns the absolute column lengths (Godot `get_scale_abs`).
    pub fn get_scale_abs(self) -> Vector3 {
        Vector3::new(
            Vector3::new(self.rows[0].x, self.rows[1].x, self.rows[2].x).length(),
            Vector3::new(self.rows[0].y, self.rows[1].y, self.rows[2].y).length(),
            Vector3::new(self.rows[0].z, self.rows[1].z, self.rows[2].z).length(),
        )
    }

    /// Returns signed row lengths (Godot `get_scale_global`).
    pub fn get_scale_global(self) -> Vector3 {
        let det_sign = signf(self.determinant());
        let r0 = self.rows[0].length();
        let r1 = self.rows[1].length();
        let r2 = self.rows[2].length();
        det_sign * Vector3::new(r0, r1, r2)
    }

    /// Returns the scale with determinant sign absorbed into Y (Godot
    /// `get_scale`; upstream FIXME documents the polar-decomposition
    /// assumption).
    pub fn get_scale(self) -> Vector3 {
        let det_sign = signf(self.determinant());
        det_sign * self.get_scale_abs()
    }

    /// Decomposes into rotation-reflection and positive scale (Godot
    /// `rotref_posscale_decomposition`).
    pub fn rotref_posscale_decomposition(self) -> (Self, Vector3) {
        debug_assert!(self.determinant() != 0.0, "determinant must be non-zero");
        let m = self.transposed() * self;
        debug_assert!(m.is_diagonal(), "M^T M must be diagonal");
        let scale = self.get_scale();
        let inv_scale = Self::from_scale(scale.inverse());
        let rotref = self * inv_scale;
        debug_assert!(rotref.is_orthogonal(), "rotref must be orthogonal");
        (rotref, scale.abs())
    }

    /// Multiplies the matrix from the left by a rotation (Godot
    /// `rotated(axis, angle)`).
    #[inline]
    pub fn rotated(self, axis: Vector3, angle: f32) -> Self {
        Self::from_axis_angle(axis, angle) * self
    }

    /// In-place [`rotated`](Self::rotated) (Godot `rotate`).
    #[inline]
    pub fn rotate(&mut self, axis: Vector3, angle: f32) {
        *self = self.rotated(axis, angle);
    }

    /// Rotates in the local frame (Godot `rotate_local`).
    #[inline]
    pub fn rotate_local(&mut self, axis: Vector3, angle: f32) {
        *self = self.rotated_local(axis, angle);
    }

    /// Local-frame rotation (Godot `rotated_local`).
    #[inline]
    pub fn rotated_local(self, axis: Vector3, angle: f32) -> Self {
        self * Self::from_axis_angle(axis, angle)
    }

    /// Euler-order rotation from the left (Godot `rotated(euler,
    /// order)`).
    #[inline]
    pub fn rotated_euler(self, euler: Vector3, order: EulerOrder) -> Self {
        Self::from_euler(euler, order) * self
    }

    /// In-place [`rotated_euler`](Self::rotated_euler) (Godot
    /// `rotate(euler, order)`).
    #[inline]
    pub fn rotate_euler(&mut self, euler: Vector3, order: EulerOrder) {
        *self = self.rotated_euler(euler, order);
    }

    /// Quaternion rotation from the left (Godot `rotated(quaternion)`).
    #[inline]
    pub fn rotated_quaternion(self, quaternion: Quaternion) -> Self {
        Self::from_quaternion(quaternion) * self
    }

    /// In-place [`rotated_quaternion`](Self::rotated_quaternion) (Godot
    /// `rotate(quaternion)`).
    #[inline]
    pub fn rotate_quaternion(&mut self, quaternion: Quaternion) {
        *self = self.rotated_quaternion(quaternion);
    }

    /// Euler angles of the rotation part (Godot `get_euler_normalized`).
    pub fn get_euler_normalized(self, order: EulerOrder) -> Vector3 {
        let mut m = self.orthonormalized();
        let det = m.determinant();
        if det < 0.0 {
            m.scale(Vector3::new(-1.0, -1.0, -1.0));
        }
        m.get_euler(order)
    }

    /// Rotation quaternion of the rotation part (Godot
    /// `get_rotation_quaternion`).
    pub fn get_rotation_quaternion(self) -> Quaternion {
        let mut m = self.orthonormalized();
        let det = m.determinant();
        if det < 0.0 {
            m.scale(Vector3::new(-1.0, -1.0, -1.0));
        }
        m.get_quaternion()
    }

    /// Rotates the basis to align `start_direction` with
    /// `end_direction` (Godot `rotate_to_align`).
    pub fn rotate_to_align(&mut self, start_direction: Vector3, end_direction: Vector3) {
        let axis = start_direction.cross(end_direction).normalized();
        if axis.length_squared() != 0.0 {
            let dot = start_direction.dot(end_direction).clamp(-1.0, 1.0);
            let angle_rads = acos(dot);
            *self = Self::from_axis_angle(axis, angle_rads) * (*self);
        }
    }

    /// Returns `(axis, angle)` of the rotation part (Godot
    /// `get_rotation_axis_angle`).
    pub fn get_rotation_axis_angle(self) -> (Vector3, f32) {
        let mut m = self.orthonormalized();
        let det = m.determinant();
        if det < 0.0 {
            m.scale(Vector3::new(-1.0, -1.0, -1.0));
        }
        m.get_axis_angle()
    }

    /// Local-frame `(axis, angle)` of the rotation part (Godot
    /// `get_rotation_axis_angle_local`).
    pub fn get_rotation_axis_angle_local(self) -> (Vector3, f32) {
        let mut m = self.transposed();
        m.orthonormalize();
        let det = m.determinant();
        if det < 0.0 {
            m.scale(Vector3::new(-1.0, -1.0, -1.0));
        }
        let (axis, mut angle) = m.get_axis_angle();
        angle = -angle;
        (axis, angle)
    }

    /// Returns the Euler angles for the given order (Godot
    /// `get_euler`; YXZ by default upstream).
    pub fn get_euler(self, order: EulerOrder) -> Vector3 {
        // Upstream epsilon: angles within +/- 0.04 degrees get
        // simplified/truncated.
        const EPSILON: f32 = 0.00000025;
        match order {
            EulerOrder::XYZ => {
                // rot =  cy*cz          -cy*sz           sy
                //        cz*sx*sy+cx*sz  cx*cz-sx*sy*sz -cy*sx
                //       -cx*cz*sy+sx*sz  cz*sx+cx*sy*sz  cx*cy
                let mut euler = Vector3::ZERO;
                let sy = self.rows[0].z;
                if sy < 1.0 - EPSILON {
                    if sy > -(1.0 - EPSILON) {
                        // Is this a pure Y rotation?
                        if self.rows[1].x == 0.0
                            && self.rows[0].y == 0.0
                            && self.rows[1].z == 0.0
                            && self.rows[2].y == 0.0
                            && self.rows[1].y == 1.0
                        {
                            // Simplest form (friendlier in editor/scripts).
                            euler.x = 0.0;
                            euler.y = self.rows[0].z.atan2(self.rows[0].x);
                            euler.z = 0.0;
                        } else {
                            euler.x = (-self.rows[1].z).atan2(self.rows[2].z);
                            euler.y = asin(sy);
                            euler.z = (-self.rows[0].y).atan2(self.rows[0].x);
                        }
                    } else {
                        euler.x = self.rows[2].y.atan2(self.rows[1].y);
                        euler.y = -core::f32::consts::FRAC_PI_2;
                        euler.z = 0.0;
                    }
                } else {
                    euler.x = self.rows[2].y.atan2(self.rows[1].y);
                    euler.y = core::f32::consts::FRAC_PI_2;
                    euler.z = 0.0;
                }
                euler
            }
            EulerOrder::XZY => {
                // rot =  cz*cy             -sz             cz*sy
                //        sx*sy+cx*cy*sz    cx*cz           cx*sz*sy-cy*sx
                //        cy*sx*sz          cz*sx           cx*cy+sx*sz*sy
                let mut euler = Vector3::ZERO;
                let sz = self.rows[0].y;
                if sz < 1.0 - EPSILON {
                    if sz > -(1.0 - EPSILON) {
                        euler.x = self.rows[2].y.atan2(self.rows[1].y);
                        euler.y = self.rows[0].z.atan2(self.rows[0].x);
                        euler.z = (-sz).asin();
                    } else {
                        // It's -1.
                        euler.x = -self.rows[1].z.atan2(self.rows[2].z);
                        euler.y = 0.0;
                        euler.z = core::f32::consts::FRAC_PI_2;
                    }
                } else {
                    // It's 1.
                    euler.x = -self.rows[1].z.atan2(self.rows[2].z);
                    euler.y = 0.0;
                    euler.z = -core::f32::consts::FRAC_PI_2;
                }
                euler
            }
            EulerOrder::YXZ => {
                // rot =  cy*cz+sy*sx*sz    cz*sy*sx-cy*sz        cx*sy
                //        cx*sz             cx*cz                 -sx
                //        cy*sx*sz-cz*sy    cy*cz*sx+sy*sz        cy*cx
                let mut euler = Vector3::ZERO;
                let m12 = self.rows[1].z;
                if m12 < 1.0 - EPSILON {
                    if m12 > -(1.0 - EPSILON) {
                        // Is this a pure X rotation?
                        if self.rows[1].x == 0.0
                            && self.rows[0].y == 0.0
                            && self.rows[0].z == 0.0
                            && self.rows[2].x == 0.0
                            && self.rows[0].x == 1.0
                        {
                            // Simplest form.
                            euler.x = (-m12).atan2(self.rows[1].y);
                            euler.y = 0.0;
                            euler.z = 0.0;
                        } else {
                            euler.x = (-m12).asin();
                            euler.y = self.rows[0].z.atan2(self.rows[2].z);
                            euler.z = self.rows[1].x.atan2(self.rows[1].y);
                        }
                    } else {
                        // m12 == -1.
                        euler.x = core::f32::consts::PI * 0.5;
                        euler.y = self.rows[0].y.atan2(self.rows[0].x);
                        euler.z = 0.0;
                    }
                } else {
                    // m12 == 1.
                    euler.x = -core::f32::consts::PI * 0.5;
                    euler.y = -self.rows[0].y.atan2(self.rows[0].x);
                    euler.z = 0.0;
                }
                euler
            }
            EulerOrder::YZX => {
                // rot =  cy*cz             sy*sx-cy*cx*sz     cx*sy+cy*sz*sx
                //        sz                cz*cx              -cz*sx
                //        -cz*sy            cy*sx+cx*sy*sz     cy*cx-sy*sz*sx
                let mut euler = Vector3::ZERO;
                let sz = self.rows[1].x;
                if sz < 1.0 - EPSILON {
                    if sz > -(1.0 - EPSILON) {
                        euler.x = (-self.rows[1].z).atan2(self.rows[1].y);
                        euler.y = (-self.rows[2].x).atan2(self.rows[0].x);
                        euler.z = asin(sz);
                    } else {
                        // It's -1.
                        euler.x = self.rows[2].y.atan2(self.rows[2].z);
                        euler.y = 0.0;
                        euler.z = -core::f32::consts::FRAC_PI_2;
                    }
                } else {
                    // It's 1.
                    euler.x = self.rows[2].y.atan2(self.rows[2].z);
                    euler.y = 0.0;
                    euler.z = core::f32::consts::FRAC_PI_2;
                }
                euler
            }
            EulerOrder::ZXY => {
                // rot =  cz*cy-sz*sx*sy    -cx*sz                cz*sy+cy*sz*sx
                //        cy*sz+cz*sx*sy    cz*cx                 sz*sy-cz*cy*sx
                //        -cx*sy            sx                    cx*cy
                let mut euler = Vector3::ZERO;
                let sx = self.rows[2].y;
                if sx < 1.0 - EPSILON {
                    if sx > -(1.0 - EPSILON) {
                        euler.x = asin(sx);
                        euler.y = (-self.rows[2].x).atan2(self.rows[2].z);
                        euler.z = (-self.rows[0].y).atan2(self.rows[1].y);
                    } else {
                        // It's -1.
                        euler.x = -core::f32::consts::FRAC_PI_2;
                        euler.y = self.rows[0].z.atan2(self.rows[0].x);
                        euler.z = 0.0;
                    }
                } else {
                    // It's 1.
                    euler.x = core::f32::consts::FRAC_PI_2;
                    euler.y = self.rows[0].z.atan2(self.rows[0].x);
                    euler.z = 0.0;
                }
                euler
            }
            EulerOrder::ZYX => {
                // rot =  cz*cy             cz*sy*sx-cx*sz        sz*sx+cz*cx*cy
                //        cy*sz             cz*cx+sz*sy*sx        cx*sz*sy-cz*sx
                //        -sy               cy*sx                 cy*cx
                let mut euler = Vector3::ZERO;
                let sy = self.rows[2].x;
                if sy < 1.0 - EPSILON {
                    if sy > -(1.0 - EPSILON) {
                        euler.x = self.rows[2].y.atan2(self.rows[2].z);
                        euler.y = (-sy).asin();
                        euler.z = self.rows[1].x.atan2(self.rows[0].x);
                    } else {
                        // It's -1.
                        euler.x = 0.0;
                        euler.y = core::f32::consts::PI * 0.5;
                        euler.z = -self.rows[0].y.atan2(self.rows[1].y);
                    }
                } else {
                    // It's 1.
                    euler.x = 0.0;
                    euler.y = -core::f32::consts::PI * 0.5;
                    euler.z = -self.rows[0].y.atan2(self.rows[1].y);
                }
                euler
            }
        }
    }

    /// Sets the basis from Euler angles in the given order (Godot
    /// `set_euler`; YXZ by default upstream).
    pub fn set_euler(&mut self, euler: Vector3, order: EulerOrder) {
        let c = euler.x.cos();
        let s = euler.x.sin();
        let xmat = Self::from_elements(1.0, 0.0, 0.0, 0.0, c, -s, 0.0, s, c);

        let c = euler.y.cos();
        let s = euler.y.sin();
        let ymat = Self::from_elements(c, 0.0, s, 0.0, 1.0, 0.0, -s, 0.0, c);

        let c = euler.z.cos();
        let s = euler.z.sin();
        let zmat = Self::from_elements(c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0);

        *self = match order {
            EulerOrder::XYZ => xmat * (ymat * zmat),
            EulerOrder::XZY => xmat * zmat * ymat,
            EulerOrder::YXZ => ymat * xmat * zmat,
            EulerOrder::YZX => ymat * zmat * xmat,
            EulerOrder::ZXY => zmat * xmat * ymat,
            EulerOrder::ZYX => zmat * ymat * xmat,
        };
    }

    /// Builds a basis from Euler angles in the given order (Godot
    /// `from_euler`; YXZ by default upstream).
    pub fn from_euler(euler: Vector3, order: EulerOrder) -> Self {
        let mut b = Self::IDENTITY;
        b.set_euler(euler, order);
        b
    }

    /// Returns the rotation quaternion (Godot `get_quaternion`;
    /// upstream requires `is_rotation` under `MATH_CHECKS`).
    pub fn get_quaternion(self) -> Quaternion {
        let m = self;
        let trace = m.rows[0].x + m.rows[1].y + m.rows[2].z;
        let mut temp = [0.0f32; 4];

        if trace > 0.0 {
            let mut s = (trace + 1.0).sqrt();
            temp[3] = s * 0.5;
            s = 0.5 / s;

            temp[0] = (m.rows[2].y - m.rows[1].z) * s;
            temp[1] = (m.rows[0].z - m.rows[2].x) * s;
            temp[2] = (m.rows[1].x - m.rows[0].y) * s;
        } else {
            let i = if m.rows[0].x < m.rows[1].y {
                if m.rows[1].y < m.rows[2].z {
                    2
                } else {
                    1
                }
            } else if m.rows[0].x < m.rows[2].z {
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

    /// Sets the basis from a rotation quaternion (Godot
    /// `set_quaternion`).
    pub fn set_quaternion(&mut self, quaternion: Quaternion) {
        let d = quaternion.length_squared();
        let s = 2.0 / d;
        let xs = quaternion.x * s;
        let ys = quaternion.y * s;
        let zs = quaternion.z * s;
        let wx = quaternion.w * xs;
        let wy = quaternion.w * ys;
        let wz = quaternion.w * zs;
        let xx = quaternion.x * xs;
        let xy = quaternion.x * ys;
        let xz = quaternion.x * zs;
        let yy = quaternion.y * ys;
        let yz = quaternion.y * zs;
        let zz = quaternion.z * zs;
        self.set(
            1.0 - (yy + zz),
            xy - wz,
            xz + wy,
            xy + wz,
            1.0 - (xx + zz),
            yz - wx,
            xz - wy,
            yz + wx,
            1.0 - (xx + yy),
        );
    }

    /// Builds a basis from a rotation quaternion (Godot's
    /// `Basis(Quaternion)` constructor).
    #[inline]
    pub fn from_quaternion(quaternion: Quaternion) -> Self {
        let mut b = Self::IDENTITY;
        b.set_quaternion(quaternion);
        b
    }

    /// Builds a basis from a rotation quaternion and scale (Godot's
    /// `Basis(Quaternion, scale)` constructor).
    pub fn from_quaternion_scale(quaternion: Quaternion, scale: Vector3) -> Self {
        let mut b = Self::from_scale(scale);
        b.rotate_quaternion(quaternion);
        b
    }

    /// Returns `(axis, angle)` of the rotation (Godot `get_axis_angle`).
    pub fn get_axis_angle(self) -> (Vector3, f32) {
        // Singularity path adapted from
        // https://www.euclideanspace.com/math/geometry/rotations/conversions/matrixToAngle/
        let (x, y, z);
        let symmetric = is_zero_approx(self.rows[0].y - self.rows[1].x)
            && is_zero_approx(self.rows[0].z - self.rows[2].x)
            && is_zero_approx(self.rows[1].z - self.rows[2].y);
        if symmetric {
            // Identity matrix: angle = 0.
            if self.is_diagonal()
                && (self.rows[0].x + self.rows[1].y + self.rows[2].z - 3.0).abs()
                    < 3.0 * CMP_EPSILON
            {
                return (Vector3::new(0.0, 1.0, 0.0), 0.0);
            }
            // Otherwise the singularity is angle = π.
            let xx = (self.rows[0].x + 1.0) / 2.0;
            let yy = (self.rows[1].y + 1.0) / 2.0;
            let zz = (self.rows[2].z + 1.0) / 2.0;
            let xy = (self.rows[0].y + self.rows[1].x) / 4.0;
            let xz = (self.rows[0].z + self.rows[2].x) / 4.0;
            let yz = (self.rows[1].z + self.rows[2].y) / 4.0;

            if xx > yy && xx > zz {
                if xx < CMP_EPSILON {
                    x = 0.0;
                    y = SQRT12;
                    z = SQRT12;
                } else {
                    x = xx.sqrt();
                    y = xy / x;
                    z = xz / x;
                }
            } else if yy > zz {
                if yy < CMP_EPSILON {
                    x = SQRT12;
                    y = 0.0;
                    z = SQRT12;
                } else {
                    y = yy.sqrt();
                    x = xy / y;
                    z = yz / y;
                }
            } else {
                if zz < CMP_EPSILON {
                    x = SQRT12;
                    y = SQRT12;
                    z = 0.0;
                } else {
                    z = zz.sqrt();
                    x = xz / z;
                    y = yz / z;
                }
            }
            return (Vector3::new(x, y, z), core::f32::consts::PI);
        }

        // No singularities: handle normally.
        let mut s = ((self.rows[2].y - self.rows[1].z) * (self.rows[2].y - self.rows[1].z)
            + (self.rows[0].z - self.rows[2].x) * (self.rows[0].z - self.rows[2].x)
            + (self.rows[1].x - self.rows[0].y) * (self.rows[1].x - self.rows[0].y))
            .sqrt();

        if s.abs() < CMP_EPSILON {
            // Prevent divide by zero (should not happen for orthogonal
            // matrices; caught by the singularity test above).
            s = 1.0;
        }

        x = (self.rows[2].y - self.rows[1].z) / s;
        y = (self.rows[0].z - self.rows[2].x) / s;
        z = (self.rows[1].x - self.rows[0].y) / s;

        // acos clamps.
        let angle = acos((self.rows[0].x + self.rows[1].y + self.rows[2].z - 1.0) / 2.0);
        (Vector3::new(x, y, z), angle)
    }

    /// Sets the basis from `(axis, angle)` (Godot `set_axis_angle`).
    pub fn set_axis_angle(&mut self, axis: Vector3, angle: f32) {
        // Rotation matrix from axis and angle:
        // https://en.wikipedia.org/wiki/Rotation_matrix#Rotation_matrix_from_axis_angle
        let axis_sq = Vector3::new(axis.x * axis.x, axis.y * axis.y, axis.z * axis.z);
        let cosine = angle.cos();
        self.rows[0].x = axis_sq.x + cosine * (1.0 - axis_sq.x);
        self.rows[1].y = axis_sq.y + cosine * (1.0 - axis_sq.y);
        self.rows[2].z = axis_sq.z + cosine * (1.0 - axis_sq.z);

        let sine = angle.sin();
        let t = 1.0 - cosine;

        let mut xyzt = axis.x * axis.y * t;
        let mut zyxs = axis.z * sine;
        self.rows[0].y = xyzt - zyxs;
        self.rows[1].x = xyzt + zyxs;

        xyzt = axis.x * axis.z * t;
        zyxs = axis.y * sine;
        self.rows[0].z = xyzt + zyxs;
        self.rows[2].x = xyzt - zyxs;

        xyzt = axis.y * axis.z * t;
        zyxs = axis.x * sine;
        self.rows[1].z = xyzt - zyxs;
        self.rows[2].y = xyzt + zyxs;
    }

    /// Builds a basis from `(axis, angle)` (Godot's
    /// `Basis(axis, angle)` constructor).
    pub fn from_axis_angle(axis: Vector3, angle: f32) -> Self {
        let mut b = Self::IDENTITY;
        b.set_axis_angle(axis, angle);
        b
    }

    /// Builds a basis from `(axis, angle)` and scale (Godot's
    /// `Basis(axis, angle, scale)` constructor).
    pub fn from_axis_angle_scale(axis: Vector3, angle: f32, scale: Vector3) -> Self {
        let mut b = Self::from_scale(scale);
        b.rotate(axis, angle);
        b
    }

    /// Sets `(axis, angle)` and scale (Godot `set_axis_angle_scale`).
    pub fn set_axis_angle_scale(&mut self, axis: Vector3, angle: f32, scale: Vector3) {
        self.set_diagonal(scale);
        self.rotate(axis, angle);
    }

    /// Sets Euler angles and scale (Godot `set_euler_scale`).
    pub fn set_euler_scale(&mut self, euler: Vector3, scale: Vector3, order: EulerOrder) {
        self.set_diagonal(scale);
        self.rotate_euler(euler, order);
    }

    /// Sets a quaternion and scale (Godot `set_quaternion_scale`).
    pub fn set_quaternion_scale(&mut self, quaternion: Quaternion, scale: Vector3) {
        self.set_diagonal(scale);
        self.rotate_quaternion(quaternion);
    }

    /// Private diagonal setter — also zeroes the off-diagonal elements
    /// (upstream `_set_diagonal`).
    fn set_diagonal(&mut self, diag: Vector3) {
        self.rows[0] = Vector3::new(diag.x, 0.0, 0.0);
        self.rows[1] = Vector3::new(0.0, diag.y, 0.0);
        self.rows[2] = Vector3::new(0.0, 0.0, diag.z);
    }

    /// Componentwise row lerp (Godot `lerp`).
    pub fn lerp(self, to: Self, weight: f32) -> Self {
        Self {
            rows: [
                self.rows[0].lerp(to.rows[0], weight),
                self.rows[1].lerp(to.rows[1], weight),
                self.rows[2].lerp(to.rows[2], weight),
            ],
        }
    }

    /// Spherical interpolation of the rotation with lerped row lengths
    /// (Godot `slerp`).
    pub fn slerp(self, to: Self, weight: f32) -> Self {
        let from = self.get_quaternion();
        let to_q = to.get_quaternion();

        let mut b = Self::from_quaternion(from.slerp(to_q, weight));
        b.rows[0] *= math::lerp(self.rows[0].length(), to.rows[0].length(), weight);
        b.rows[1] *= math::lerp(self.rows[1].length(), to.rows[1].length(), weight);
        b.rows[2] *= math::lerp(self.rows[2].length(), to.rows[2].length(), weight);

        b
    }

    /// Rotates spherical-harmonic coefficients in place (Godot
    /// `rotate_sh`; John Hable's public-domain method).
    pub fn rotate_sh(&self, values: &mut [f32; 9]) {
        // Constants mirror upstream's exact evaluation: double-literal
        // expressions stored into `real_t` (f32) stay double until that
        // store, while `real_t`/`real_t` ops stay f32 — keeps rotate_sh
        // bit-identical to Godot instead of double-rounding. Literals are
        // the shortest round-trip forms of the upstream values (same
        // IEEE bits).
        const C3: f32 = 0.9461747; // (3*sqrt(5))/(4*sqrt(pi))
        const C4: f32 = -0.31539157; // (-sqrt(5))/(4*sqrt(pi))
        const C5: f32 = 0.54627424; // (sqrt(15))/(4*sqrt(pi))
        const C_SCALE: f32 = (1.0f64 / 0.9152912328655108f64) as f32;
        const C_SCALE_INV: f32 = 0.9152912328655108f64 as f32;
        const RC2: f32 = (1.5853309190550713f64 * C_SCALE as f64) as f32;
        const C4_DIV_C3: f32 = C4 / C3;
        const C4_DIV_C3_X2: f32 = (C4 / C3) * 2.0;
        const SCALE_DST2: f32 = C3 * C_SCALE_INV;
        const SCALE_DST4: f32 = C5 * C_SCALE_INV;

        let src = *values;

        let m00 = self.rows[0].x;
        let m01 = self.rows[0].y;
        let m02 = self.rows[0].z;
        let m10 = self.rows[1].x;
        let m11 = self.rows[1].y;
        let m12 = self.rows[1].z;
        let m20 = self.rows[2].x;
        let m21 = self.rows[2].y;
        let m22 = self.rows[2].z;

        values[0] = src[0];
        values[1] = m11 * src[1] - m12 * src[2] + m10 * src[3];
        values[2] = -m21 * src[1] + m22 * src[2] - m20 * src[3];
        values[3] = m01 * src[1] - m02 * src[2] + m00 * src[3];

        let sh0 = src[7] + src[8] + src[8] - src[5];
        let sh1 = src[4] + RC2 * src[6] + src[7] + src[8];
        let sh2 = src[4];
        let sh3 = -src[7];
        let sh4 = -src[5];

        // Rotations: R0 and R1 just use the raw matrix columns.
        let r2x = m00 + m01;
        let r2y = m10 + m11;
        let r2z = m20 + m21;

        let r3x = m00 + m02;
        let r3y = m10 + m12;
        let r3z = m20 + m22;

        let r4x = m01 + m02;
        let r4y = m11 + m12;
        let r4z = m21 + m22;

        // Dense matrix multiplication one column at a time.
        // Column 0.
        let sh0_x = sh0 * m00;
        let sh0_y = sh0 * m10;
        let mut d0 = sh0_x * m10;
        let mut d1 = sh0_y * m20;
        let mut d2 = sh0 * (m20 * m20 + C4_DIV_C3);
        let mut d3 = sh0_x * m20;
        let mut d4 = sh0_x * m00 - sh0_y * m10;

        // Column 1.
        let sh1_x = sh1 * m02;
        let sh1_y = sh1 * m12;
        d0 += sh1_x * m12;
        d1 += sh1_y * m22;
        d2 += sh1 * (m22 * m22 + C4_DIV_C3);
        d3 += sh1_x * m22;
        d4 += sh1_x * m02 - sh1_y * m12;

        // Column 2.
        let sh2_x = sh2 * r2x;
        let sh2_y = sh2 * r2y;
        d0 += sh2_x * r2y;
        d1 += sh2_y * r2z;
        d2 += sh2 * (r2z * r2z + C4_DIV_C3_X2);
        d3 += sh2_x * r2z;
        d4 += sh2_x * r2x - sh2_y * r2y;

        // Column 3.
        let sh3_x = sh3 * r3x;
        let sh3_y = sh3 * r3y;
        d0 += sh3_x * r3y;
        d1 += sh3_y * r3z;
        d2 += sh3 * (r3z * r3z + C4_DIV_C3_X2);
        d3 += sh3_x * r3z;
        d4 += sh3_x * r3x - sh3_y * r3y;

        // Column 4.
        let sh4_x = sh4 * r4x;
        let sh4_y = sh4 * r4y;
        d0 += sh4_x * r4y;
        d1 += sh4_y * r4z;
        d2 += sh4 * (r4z * r4z + C4_DIV_C3_X2);
        d3 += sh4_x * r4z;
        d4 += sh4_x * r4x - sh4_y * r4y;

        // Extra multipliers.
        values[4] = d0;
        values[5] = -d1;
        values[6] = d2 * SCALE_DST2;
        values[7] = -d3;
        values[8] = d4 * SCALE_DST4;
    }

    /// Builds a look-at basis (Godot `Basis::looking_at`).
    pub fn looking_at(target: Vector3, up: Vector3, use_model_front: bool) -> Self {
        // Upstream release builds skip the zero-vector MATH_CHECKS.
        let mut v_z = target.normalized();
        if !use_model_front {
            v_z = -v_z;
        }
        let mut v_x = up.cross(v_z);
        if v_x.is_zero_approx() {
            // Target and up are colinear — upstream warns; pick any
            // perpendicular to avoid an unwanted roll.
            v_x = up.get_any_perpendicular();
        }
        v_x = v_x.normalized();
        let v_y = v_z.cross(v_x);

        let mut basis = Self::IDENTITY;
        basis.set_columns(v_x, v_y, v_z);
        basis
    }

    /// Returns `true` when all elements are approximately equal (Godot
    /// `is_equal_approx`).
    pub fn is_equal_approx(self, other: Self) -> bool {
        self.rows[0].is_equal_approx(other.rows[0])
            && self.rows[1].is_equal_approx(other.rows[1])
            && self.rows[2].is_equal_approx(other.rows[2])
    }

    /// Returns `true` when all elements are exactly equal with NaN ==
    /// NaN (Godot `is_same`).
    pub fn is_same(self, other: Self) -> bool {
        self.rows[0].is_same(other.rows[0])
            && self.rows[1].is_same(other.rows[1])
            && self.rows[2].is_same(other.rows[2])
    }

    /// Returns `true` when all elements are finite (Godot `is_finite`).
    pub fn is_finite(self) -> bool {
        self.rows[0].is_finite() && self.rows[1].is_finite() && self.rows[2].is_finite()
    }

    /// Returns the determinant (Godot `determinant`).
    pub fn determinant(self) -> f32 {
        self.rows[0].x * (self.rows[1].y * self.rows[2].z - self.rows[2].y * self.rows[1].z)
            - self.rows[1].x * (self.rows[0].y * self.rows[2].z - self.rows[2].y * self.rows[0].z)
            + self.rows[2].x * (self.rows[0].y * self.rows[1].z - self.rows[1].y * self.rows[0].z)
    }

    /// Transforms a vector by this basis (Godot `xform`).
    #[inline]
    pub fn xform(self, v: Vector3) -> Vector3 {
        Vector3::new(
            self.rows[0].dot(v),
            self.rows[1].dot(v),
            self.rows[2].dot(v),
        )
    }

    /// Transforms a vector by the transpose (Godot `xform_inv`).
    #[inline]
    pub fn xform_inv(self, v: Vector3) -> Vector3 {
        Vector3::new(
            self.rows[0].x * v.x + self.rows[1].x * v.y + self.rows[2].x * v.z,
            self.rows[0].y * v.x + self.rows[1].y * v.y + self.rows[2].y * v.z,
            self.rows[0].z * v.x + self.rows[1].z * v.y + self.rows[2].z * v.z,
        )
    }
}

impl Default for Basis {
    #[inline]
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl From<Quaternion> for Basis {
    #[inline]
    fn from(quaternion: Quaternion) -> Self {
        Self::from_quaternion(quaternion)
    }
}

impl From<Basis> for Quaternion {
    #[inline]
    fn from(basis: Basis) -> Self {
        basis.get_quaternion()
    }
}

impl Index<usize> for Basis {
    type Output = Vector3;

    fn index(&self, idx: usize) -> &Vector3 {
        match idx {
            0 => &self.rows[0],
            1 => &self.rows[1],
            2 => &self.rows[2],
            _ => panic!("Basis index {idx} out of bounds (0..3)"),
        }
    }
}

impl IndexMut<usize> for Basis {
    fn index_mut(&mut self, idx: usize) -> &mut Vector3 {
        match idx {
            0 => &mut self.rows[0],
            1 => &mut self.rows[1],
            2 => &mut self.rows[2],
            _ => panic!("Basis index {idx} out of bounds (0..3)"),
        }
    }
}

impl Mul for Basis {
    type Output = Self;

    fn mul(self, m: Self) -> Self {
        // Godot `operator*`: new rows are m.tdot(row).
        Self::from_elements(
            m.tdotx(self.rows[0]),
            m.tdoty(self.rows[0]),
            m.tdotz(self.rows[0]),
            m.tdotx(self.rows[1]),
            m.tdoty(self.rows[1]),
            m.tdotz(self.rows[1]),
            m.tdotx(self.rows[2]),
            m.tdoty(self.rows[2]),
            m.tdotz(self.rows[2]),
        )
    }
}

impl Mul<f32> for Basis {
    type Output = Self;

    #[inline]
    fn mul(self, val: f32) -> Self {
        Self {
            rows: [self.rows[0] * val, self.rows[1] * val, self.rows[2] * val],
        }
    }
}

impl Div<f32> for Basis {
    type Output = Self;

    #[inline]
    fn div(self, val: f32) -> Self {
        Self {
            rows: [self.rows[0] / val, self.rows[1] / val, self.rows[2] / val],
        }
    }
}

impl MulAssign for Basis {
    #[inline]
    fn mul_assign(&mut self, rhs: Self) {
        *self = *self * rhs;
    }
}

impl MulAssign<f32> for Basis {
    #[inline]
    fn mul_assign(&mut self, rhs: f32) {
        *self = *self * rhs;
    }
}

impl DivAssign<f32> for Basis {
    #[inline]
    fn div_assign(&mut self, rhs: f32) {
        *self = *self / rhs;
    }
}

impl Add for Basis {
    type Output = Self;

    #[inline]
    fn add(self, m: Self) -> Self {
        Self {
            rows: [
                self.rows[0] + m.rows[0],
                self.rows[1] + m.rows[1],
                self.rows[2] + m.rows[2],
            ],
        }
    }
}

impl Sub for Basis {
    type Output = Self;

    #[inline]
    fn sub(self, m: Self) -> Self {
        Self {
            rows: [
                self.rows[0] - m.rows[0],
                self.rows[1] - m.rows[1],
                self.rows[2] - m.rows[2],
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{deg_to_rad, EulerOrder};

    const EPS: f32 = 1e-4;

    fn assert_v3_approx(actual: Vector3, expected: Vector3) {
        assert!(
            (actual.x - expected.x).abs() <= EPS
                && (actual.y - expected.y).abs() <= EPS
                && (actual.z - expected.z).abs() <= EPS,
            "expected {expected:?}, got {actual:?}"
        );
    }

    fn assert_basis_approx(actual: Basis, expected: Basis) {
        for i in 0..3 {
            assert_v3_approx(actual.rows[i], expected.rows[i]);
        }
    }

    #[test]
    fn identity_and_columns() {
        let id = Basis::IDENTITY;
        assert_eq!(id, Basis::default());
        assert_eq!(id.get_column(0), Vector3::RIGHT);
        assert_eq!(id.get_column(1), Vector3::UP);
        assert_eq!(id.get_column(2), Vector3::new(0.0, 0.0, 1.0));
        assert_eq!(id.determinant(), 1.0);
        assert!(id.is_orthonormal());
        assert!(id.is_rotation());
        let mut m = Basis::FLIP_X;
        assert_eq!(m.get_column(0), Vector3::LEFT);
        m[1] = Vector3::UP * 2.0;
        assert_eq!(m.rows[1], Vector3::new(0.0, 2.0, 0.0));
        assert!(std::panic::catch_unwind(|| m[3]).is_err());
    }

    #[test]
    fn axis_angle_rotation() {
        let b = Basis::from_axis_angle(Vector3::UP, deg_to_rad(90.0));
        // +90° about Y maps +X to -Z (right-handed).
        assert_v3_approx(b.xform(Vector3::RIGHT), Vector3::new(0.0, 0.0, -1.0));
        let (axis, angle) = b.get_axis_angle();
        assert_v3_approx(axis, Vector3::UP);
        assert!((angle - deg_to_rad(90.0)).abs() <= EPS);
        // Quaternion round trip.
        let q = b.get_quaternion();
        assert_basis_approx(Basis::from_quaternion(q), b);
    }

    #[test]
    fn inverse_and_transpose() {
        let b = Basis::from_axis_angle(Vector3::new(1.0, 2.0, 3.0).normalized(), 0.7)
            * Basis::from_scale(Vector3::new(2.0, 3.0, 4.0));
        let v = Vector3::new(1.0, -2.0, 0.5);
        assert_v3_approx(b.inverse().xform(b.xform(v)), v);
        // Transpose: xform_inv equals transpose xform for rotations.
        let r = Basis::from_axis_angle(Vector3::FORWARD, 1.1);
        assert_v3_approx(r.transposed().xform(v), r.xform_inv(v));
        assert_eq!(r.determinant(), r.transposed().determinant());
    }

    #[test]
    fn euler_round_trips() {
        let orders = [
            EulerOrder::XYZ,
            EulerOrder::XZY,
            EulerOrder::YXZ,
            EulerOrder::YZX,
            EulerOrder::ZXY,
            EulerOrder::ZYX,
        ];
        let euler = Vector3::new(0.35, -0.6, 0.9);
        for order in orders {
            let b = Basis::from_euler(euler, order);
            let back = b.get_euler(order);
            assert_v3_approx(back, euler);
        }
    }

    #[test]
    fn scale_decomposition() {
        let s = Vector3::new(2.0, 3.0, 4.0);
        let b = Basis::from_scale(s);
        assert_v3_approx(b.get_scale(), s);
        assert_v3_approx(b.get_scale_abs(), s);
        let flipped = Basis::FLIP_X * Basis::from_scale(s);
        // Upstream get_scale = SIGN(det) * get_scale_abs() — the det sign
        // flips the WHOLE vector (basis.cpp:322).
        assert_v3_approx(flipped.get_scale(), Vector3::new(-2.0, -3.0, -4.0));
        // Orthogonal scale preserves orthogonality.
        let r = Basis::from_axis_angle(Vector3::UP, 0.5);
        let rs = r.scaled_orthogonal(Vector3::new(2.0, 2.0, 2.0));
        assert!(rs.is_orthogonal());
    }

    #[test]
    fn orthonormalize_and_looking_at() {
        let skewed = Basis::from_axes(
            Vector3::new(1.0, 0.1, 0.0),
            Vector3::new(0.0, 1.0, 0.0),
            Vector3::new(0.0, 0.0, 1.0),
        );
        let ortho = skewed.orthonormalized();
        assert!(ortho.is_orthonormal());

        let look = Basis::looking_at(Vector3::new(0.0, 0.0, -1.0), Vector3::UP, false);
        // Default (not model front): local -Z points along the target,
        // so the stored +Z column is the negated direction.
        assert_v3_approx(look.get_column(2), Vector3::new(0.0, 0.0, 1.0));
        assert!(look.is_orthonormal());
        // Model front: stored +Z IS the direction.
        let look2 = Basis::looking_at(Vector3::new(0.0, 0.0, -1.0), Vector3::UP, true);
        assert_v3_approx(look2.get_column(2), Vector3::new(0.0, 0.0, -1.0));
    }

    #[test]
    fn quaternion_basis_round_trip() {
        let q = Quaternion::from_axis_angle(Vector3::new(1.0, 1.0, 0.0).normalized(), 0.9);
        let b = Basis::from_quaternion(q);
        assert!(b.is_rotation());
        let q2 = b.get_quaternion();
        // q and -q represent the same rotation.
        let same = q.is_equal_approx(q2) || q.is_equal_approx(-q2);
        assert!(same, "q={q:?} q2={q2:?}");
    }

    #[test]
    fn diagonalize_symmetric() {
        // Symmetric matrix with known eigenvalues on the diagonal.
        let mut m = Basis::from_elements(2.0, 1.0, 0.0, 1.0, 2.0, 0.0, 0.0, 0.0, 5.0);
        let rot = m.diagonalize();
        assert!(m.is_diagonal());
        // The rotation is orthonormal.
        assert!(rot.is_orthonormal());
        // Eigenvalues of [[2,1,0],[1,2,0],[0,0,5]] are {1, 3, 5}.
        let mut diag = [m.rows[0].x, m.rows[1].y, m.rows[2].z];
        diag.sort_by(f32::total_cmp);
        assert!((diag[0] - 1.0).abs() <= 1e-3, "got {diag:?}");
        assert!((diag[1] - 3.0).abs() <= 1e-3, "got {diag:?}");
        assert!((diag[2] - 5.0).abs() <= 1e-3, "got {diag:?}");
    }

    #[test]
    fn rotate_sh_identity_is_noop_on_band0() {
        let mut values = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let before = values;
        Basis::IDENTITY.rotate_sh(&mut values);
        // Band 0 coefficient is rotation-invariant.
        assert_eq!(values[0], before[0]);
    }

    #[test]
    fn arithmetic_and_lerp_slerp() {
        let a = Basis::from_scale(Vector3::new(2.0, 2.0, 2.0));
        let b = Basis::from_scale(Vector3::new(4.0, 4.0, 4.0));
        assert_v3_approx((a + b).get_scale(), Vector3::new(6.0, 6.0, 6.0));
        assert_v3_approx((b - a).get_scale(), Vector3::new(2.0, 2.0, 2.0));
        assert_v3_approx((a * 3.0).get_scale(), Vector3::new(6.0, 6.0, 6.0));
        assert_v3_approx((a / 2.0).get_scale(), Vector3::ONE);
        let mid = a.lerp(b, 0.5);
        assert_v3_approx(mid.get_scale(), Vector3::new(3.0, 3.0, 3.0));
        // slerp endpoints on rotations.
        let r0 = Basis::from_axis_angle(Vector3::UP, 0.0);
        let r1 = Basis::from_axis_angle(Vector3::UP, 1.0);
        assert_basis_approx(r0.slerp(r1, 0.0), r0);
        assert_basis_approx(r0.slerp(r1, 1.0), r1);
    }

    #[test]
    fn scale_is_global_and_scale_local_componentwise() {
        // regression (CodeRabbit #4915157329): scale must scale rows by
        // the matching component (basis.cpp:235), not componentwise.
        let mut m = Basis::from_elements(0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0);
        m.scale(Vector3::new(2.0, 3.0, 4.0));
        assert_eq!(m.rows[0], Vector3::new(0.0, 3.0, 0.0));
        assert_eq!(m.rows[1], Vector3::new(-2.0, 0.0, 0.0));
        assert_eq!(m.rows[2], Vector3::new(0.0, 0.0, 4.0));
        // scale_local stays componentwise per row (basis.cpp:247).
        let mut l = Basis::from_elements(0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0);
        l.scale_local(Vector3::new(2.0, 3.0, 4.0));
        assert_eq!(l.rows[0], Vector3::new(0.0, 3.0, 0.0));
        assert_eq!(l.rows[1], Vector3::new(-2.0, 0.0, 0.0));
        assert_eq!(l.rows[2], Vector3::new(0.0, 0.0, 4.0));
    }
}
