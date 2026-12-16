//! `Projection` — port of Godot `core/math/projection.h` / `projection.cpp`.
//!
//! Storage is column-major (`columns[c]` = c-th column, matching upstream
//! `Vector4 columns[4]`). Deferred: `operator String` (String-tied).
//! `ERR_FAIL` early-returns are kept as silent early-returns (release
//! semantics minus the error print, per porting conventions); MATH_CHECKS
//! are omitted.

use crate::math::{self, is_same};
use crate::plane::Plane;
use crate::rect::Rect2;
use crate::transform3d::Transform3D;
use crate::vector2::Vector2;
use crate::vector3::Vector3;
use crate::vector4::Vector4;

/// Frustum plane selector (Godot `Projection::Planes`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Planes {
    /// Near plane.
    Near = 0,
    /// Far plane.
    Far = 1,
    /// Left plane.
    Left = 2,
    /// Top plane.
    Top = 3,
    /// Right plane.
    Right = 4,
    /// Bottom plane.
    Bottom = 5,
}

/// 4×4 projection matrix (Godot `Projection`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projection {
    /// Column-major storage (upstream `columns[4]`).
    pub columns: [Vector4; 4],
}

impl Projection {
    /// Column constructor (Godot `Projection(x, y, z, w)`).
    #[inline]
    pub const fn from_columns(x: Vector4, y: Vector4, z: Vector4, w: Vector4) -> Self {
        Self {
            columns: [x, y, z, w],
        }
    }

    /// Row-major literal constructor (Godot's 16-argument ctor stores the
    /// arguments as `columns{ {xx, xy, xz, xw}, ... }` — i.e. the first
    /// four arguments form column 0).
    #[allow(clippy::too_many_arguments)]
    pub const fn from_elements(
        xx: f32,
        xy: f32,
        xz: f32,
        xw: f32,
        yx: f32,
        yy: f32,
        yz: f32,
        yw: f32,
        zx: f32,
        zy: f32,
        zz: f32,
        zw: f32,
        wx: f32,
        wy: f32,
        wz: f32,
        ww: f32,
    ) -> Self {
        Self {
            columns: [
                Vector4::new(xx, xy, xz, xw),
                Vector4::new(yx, yy, yz, yw),
                Vector4::new(zx, zy, zz, zw),
                Vector4::new(wx, wy, wz, ww),
            ],
        }
    }

    /// The identity projection.
    pub const IDENTITY: Self = Self {
        columns: [
            Vector4::new(1.0, 0.0, 0.0, 0.0),
            Vector4::new(0.0, 1.0, 0.0, 0.0),
            Vector4::new(0.0, 0.0, 1.0, 0.0),
            Vector4::new(0.0, 0.0, 0.0, 1.0),
        ],
    };

    /// In-place identity (Godot `set_identity`).
    pub fn set_identity(&mut self) {
        // Same values as the IDENTITY literal (no per-index loop needed —
        // Vector4 has no iter_mut and index loops trip needless_range_loop).
        *self = Self::IDENTITY;
    }

    /// In-place zero matrix (Godot `set_zero`).
    pub fn set_zero(&mut self) {
        self.columns = [Vector4::ZERO; 4];
    }

    /// Determinant of the 4×4 matrix (Godot `determinant`).
    pub fn determinant(self) -> f32 {
        let m = |c: usize, r: usize| self.columns[c][r];
        m(0, 3) * m(1, 2) * m(2, 1) * m(3, 0)
            - m(0, 2) * m(1, 3) * m(2, 1) * m(3, 0)
            - m(0, 3) * m(1, 1) * m(2, 2) * m(3, 0)
            + m(0, 1) * m(1, 3) * m(2, 2) * m(3, 0)
            + m(0, 2) * m(1, 1) * m(2, 3) * m(3, 0)
            - m(0, 1) * m(1, 2) * m(2, 3) * m(3, 0)
            - m(0, 3) * m(1, 2) * m(2, 0) * m(3, 1)
            + m(0, 2) * m(1, 3) * m(2, 0) * m(3, 1)
            + m(0, 3) * m(1, 0) * m(2, 2) * m(3, 1)
            - m(0, 0) * m(1, 3) * m(2, 2) * m(3, 1)
            - m(0, 2) * m(1, 0) * m(2, 3) * m(3, 1)
            + m(0, 0) * m(1, 2) * m(2, 3) * m(3, 1)
            + m(0, 3) * m(1, 1) * m(2, 0) * m(3, 2)
            - m(0, 1) * m(1, 3) * m(2, 0) * m(3, 2)
            - m(0, 3) * m(1, 0) * m(2, 1) * m(3, 2)
            + m(0, 0) * m(1, 3) * m(2, 1) * m(3, 2)
            + m(0, 1) * m(1, 0) * m(2, 3) * m(3, 2)
            - m(0, 0) * m(1, 1) * m(2, 3) * m(3, 2)
            - m(0, 2) * m(1, 1) * m(2, 0) * m(3, 3)
            + m(0, 1) * m(1, 2) * m(2, 0) * m(3, 3)
            + m(0, 2) * m(1, 0) * m(2, 1) * m(3, 3)
            - m(0, 0) * m(1, 2) * m(2, 1) * m(3, 3)
            - m(0, 1) * m(1, 0) * m(2, 2) * m(3, 3)
            + m(0, 0) * m(1, 1) * m(2, 2) * m(3, 3)
    }

    /// Transforms a homogeneous plane by this matrix (Godot `xform4`).
    pub fn xform4(self, plane: Plane) -> Plane {
        let (n, d) = (plane.normal, plane.d);
        let c = self.columns;
        Plane::new(
            Vector3::new(
                c[0][0] * n.x + c[1][0] * n.y + c[2][0] * n.z + c[3][0] * d,
                c[0][1] * n.x + c[1][1] * n.y + c[2][1] * n.z + c[3][1] * d,
                c[0][2] * n.x + c[1][2] * n.y + c[2][2] * n.z + c[3][2] * d,
            ),
            c[0][3] * n.x + c[1][3] * n.y + c[2][3] * n.z + c[3][3] * d,
        )
    }

    /// Transforms a 3D point with perspective divide (Godot
    /// `Projection::xform(Vector3)`).
    pub fn xform_v3(self, v: Vector3) -> Vector3 {
        let c = self.columns;
        let ret = Vector3::new(
            c[0][0] * v.x + c[1][0] * v.y + c[2][0] * v.z + c[3][0],
            c[0][1] * v.x + c[1][1] * v.y + c[2][1] * v.z + c[3][1],
            c[0][2] * v.x + c[1][2] * v.y + c[2][2] * v.z + c[3][2],
        );
        let w = c[0][3] * v.x + c[1][3] * v.y + c[2][3] * v.z + c[3][3];
        ret / w
    }

    /// Transforms a 4D vector (Godot `xform(Vector4)`).
    pub fn xform(self, v: Vector4) -> Vector4 {
        let c = self.columns;
        Vector4::new(
            c[0][0] * v.x + c[1][0] * v.y + c[2][0] * v.z + c[3][0] * v.w,
            c[0][1] * v.x + c[1][1] * v.y + c[2][1] * v.z + c[3][1] * v.w,
            c[0][2] * v.x + c[1][2] * v.y + c[2][2] * v.z + c[3][2] * v.w,
            c[0][3] * v.x + c[1][3] * v.y + c[2][3] * v.z + c[3][3] * v.w,
        )
    }

    /// Transforms by the transpose (Godot `xform_inv(Vector4)`).
    pub fn xform_inv(self, v: Vector4) -> Vector4 {
        let c = self.columns;
        Vector4::new(
            c[0][0] * v.x + c[0][1] * v.y + c[0][2] * v.z + c[0][3] * v.w,
            c[1][0] * v.x + c[1][1] * v.y + c[1][2] * v.z + c[1][3] * v.w,
            c[2][0] * v.x + c[2][1] * v.y + c[2][2] * v.z + c[2][3] * v.w,
            c[3][0] * v.x + c[3][1] * v.y + c[3][2] * v.z + c[3][3] * v.w,
        )
    }

    /// Rebuilds the z-range of a perspective matrix for a new near plane
    /// (Godot `adjust_perspective_znear`).
    pub fn adjust_perspective_znear(&mut self, new_znear: f32) {
        let zfar = self.get_z_far();
        let znear = new_znear;
        let delta_z = zfar - znear;
        self.columns[2][2] = -(zfar + znear) / delta_z;
        self.columns[3][2] = -2.0 * znear * zfar / delta_z;
    }

    /// Copy with an adjusted near plane (Godot
    /// `perspective_znear_adjusted`).
    pub fn perspective_znear_adjusted(self, new_znear: f32) -> Projection {
        let mut proj = self;
        proj.adjust_perspective_znear(new_znear);
        proj
    }

    /// Depth-range/y-flip correction matrix (Godot `set_depth_correction`).
    pub fn set_depth_correction(&mut self, flip_y: bool, reverse_z: bool, remap_z: bool) {
        let mut m = self.to_flat();
        m[0] = 1.0;
        m[1] = 0.0;
        m[2] = 0.0;
        m[3] = 0.0;
        m[4] = 0.0;
        m[5] = if flip_y { -1.0 } else { 1.0 };
        m[6] = 0.0;
        m[7] = 0.0;
        m[8] = 0.0;
        m[9] = 0.0;
        m[10] = if remap_z {
            if reverse_z {
                -0.5
            } else {
                0.5
            }
        } else if reverse_z {
            -1.0
        } else {
            1.0
        };
        m[11] = 0.0;
        m[12] = 0.0;
        m[13] = 0.0;
        m[14] = if remap_z { 0.5 } else { 0.0 };
        m[15] = 1.0;
        *self = Self::from_flat(m);
    }

    /// Light-bias matrix (Godot `set_light_bias`).
    pub fn set_light_bias(&mut self) {
        let mut m = self.to_flat();
        m[0] = 0.5;
        m[1] = 0.0;
        m[2] = 0.0;
        m[3] = 0.0;
        m[4] = 0.0;
        m[5] = 0.5;
        m[6] = 0.0;
        m[7] = 0.0;
        m[8] = 0.0;
        m[9] = 0.0;
        m[10] = 0.5;
        m[11] = 0.0;
        m[12] = 0.5;
        m[13] = 0.5;
        m[14] = 0.5;
        m[15] = 1.0;
        *self = Self::from_flat(m);
    }

    /// Light-atlas UV remap (Godot `set_light_atlas_rect`).
    pub fn set_light_atlas_rect(&mut self, rect: Rect2) {
        let mut m = self.to_flat();
        m[0] = rect.size.x;
        m[1] = 0.0;
        m[2] = 0.0;
        m[3] = 0.0;
        m[4] = 0.0;
        m[5] = rect.size.y;
        m[6] = 0.0;
        m[7] = 0.0;
        m[8] = 0.0;
        m[9] = 0.0;
        m[10] = 1.0;
        m[11] = 0.0;
        m[12] = rect.position.x;
        m[13] = rect.position.y;
        m[14] = 0.0;
        m[15] = 1.0;
        *self = Self::from_flat(m);
    }

    /// Symmetric perspective projection (Godot `set_perspective`).
    pub fn set_perspective(
        &mut self,
        fovy_degrees: f32,
        aspect: f32,
        z_near: f32,
        z_far: f32,
        flip_fov: bool,
    ) {
        let mut fovy_degrees = fovy_degrees;
        if flip_fov {
            fovy_degrees = Self::get_fovy(fovy_degrees, 1.0 / aspect);
        }
        let radians = math::deg_to_rad(fovy_degrees / 2.0);
        let delta_z = z_far - z_near;
        let sine = radians.sin();
        if delta_z == 0.0 || sine == 0.0 || aspect == 0.0 {
            return;
        }
        let cotangent = radians.cos() / sine;
        self.set_identity();
        self.columns[0][0] = cotangent / aspect;
        self.columns[1][1] = cotangent;
        self.columns[2][2] = -(z_far + z_near) / delta_z;
        self.columns[2][3] = -1.0;
        self.columns[3][2] = -2.0 * z_near * z_far / delta_z;
        self.columns[3][3] = 0.0;
    }

    /// Stereo (off-axis) perspective for one eye (Godot `set_perspective`
    /// HMD overload).
    #[allow(clippy::too_many_arguments)]
    pub fn set_perspective_hmd(
        &mut self,
        fovy_degrees: f32,
        aspect: f32,
        z_near: f32,
        z_far: f32,
        flip_fov: bool,
        eye: i32,
        intraocular_dist: f32,
        convergence_dist: f32,
    ) {
        let mut fovy_degrees = fovy_degrees;
        if flip_fov {
            fovy_degrees = Self::get_fovy(fovy_degrees, 1.0 / aspect);
        }
        let ymax = z_near * math::deg_to_rad(fovy_degrees / 2.0).tan();
        let xmax = ymax * aspect;
        let frustumshift = (intraocular_dist / 2.0) * z_near / convergence_dist;

        let (left, right, modeltranslation) = match eye {
            1 => (
                -xmax + frustumshift,
                xmax + frustumshift,
                intraocular_dist / 2.0,
            ),
            2 => (
                -xmax - frustumshift,
                xmax - frustumshift,
                -intraocular_dist / 2.0,
            ),
            _ => (-xmax, xmax, 0.0),
        };

        self.set_frustum(left, right, -ymax, ymax, z_near, z_far);

        let mut cm = Projection::IDENTITY;
        cm.columns[3][0] = modeltranslation;
        *self = *self * cm;
    }

    /// HMD frustum from lens geometry (Godot `set_for_hmd`).
    #[allow(clippy::too_many_arguments)]
    pub fn set_for_hmd(
        &mut self,
        eye: i32,
        aspect: f32,
        intraocular_dist: f32,
        display_width: f32,
        display_to_lens: f32,
        oversample: f32,
        z_near: f32,
        z_far: f32,
    ) {
        let mut f1 = (intraocular_dist * 0.5) / display_to_lens;
        let mut f2 = ((display_width - intraocular_dist) * 0.5) / display_to_lens;
        let mut f3 = (display_width / 4.0) / display_to_lens;

        let add = ((f1 + f2) * (oversample - 1.0)) / 2.0;
        f1 += add;
        f2 += add;
        f3 *= oversample;

        // Always apply KEEP_WIDTH aspect ratio.
        f3 /= aspect;

        match eye {
            1 => self.set_frustum(
                -f2 * z_near,
                f1 * z_near,
                -f3 * z_near,
                f3 * z_near,
                z_near,
                z_far,
            ),
            2 => self.set_frustum(
                -f1 * z_near,
                f2 * z_near,
                -f3 * z_near,
                f3 * z_near,
                z_near,
                z_far,
            ),
            _ => {} // mono does not apply here (upstream no-op)
        }
    }

    /// Orthographic projection from clip bounds (Godot `set_orthogonal`).
    pub fn set_orthogonal(
        &mut self,
        left: f32,
        right: f32,
        bottom: f32,
        top: f32,
        z_near: f32,
        z_far: f32,
    ) {
        self.set_identity();
        self.columns[0][0] = 2.0 / (right - left);
        self.columns[3][0] = -((right + left) / (right - left));
        self.columns[1][1] = 2.0 / (top - bottom);
        self.columns[3][1] = -((top + bottom) / (top - bottom));
        self.columns[2][2] = -2.0 / (z_far - z_near);
        self.columns[3][2] = -((z_far + z_near) / (z_far - z_near));
        self.columns[3][3] = 1.0;
    }

    /// Aspect-locked orthographic projection (Godot `set_orthogonal`
    /// size overload).
    pub fn set_orthogonal_aspect(
        &mut self,
        size: f32,
        aspect: f32,
        z_near: f32,
        z_far: f32,
        flip_fov: bool,
    ) {
        let mut size = size;
        if !flip_fov {
            size *= aspect;
        }
        self.set_orthogonal(
            -size / 2.0,
            size / 2.0,
            -size / aspect / 2.0,
            size / aspect / 2.0,
            z_near,
            z_far,
        );
    }

    /// Perspective frustum from clip bounds (Godot `set_frustum`).
    ///
    /// Invalid bounds (`right <= left`, `top <= bottom`, `far <= near`)
    /// trigger upstream's silent early return (ERR_FAIL minus the print).
    pub fn set_frustum(
        &mut self,
        left: f32,
        right: f32,
        bottom: f32,
        top: f32,
        near: f32,
        far: f32,
    ) {
        if right <= left || top <= bottom || far <= near {
            return;
        }
        let x = 2.0 * near / (right - left);
        let y = 2.0 * near / (top - bottom);
        let a = (right + left) / (right - left);
        let b = (top + bottom) / (top - bottom);
        let c = -(far + near) / (far - near);
        let d = -2.0 * far * near / (far - near);

        let mut m = self.to_flat();
        m[0] = x;
        m[1] = 0.0;
        m[2] = 0.0;
        m[3] = 0.0;
        m[4] = 0.0;
        m[5] = y;
        m[6] = 0.0;
        m[7] = 0.0;
        m[8] = a;
        m[9] = b;
        m[10] = c;
        m[11] = -1.0;
        m[12] = 0.0;
        m[13] = 0.0;
        m[14] = d;
        m[15] = 0.0;
        *self = Self::from_flat(m);
    }

    /// Aspect-locked frustum with screen offset (Godot `set_frustum`
    /// size overload).
    pub fn set_frustum_aspect(
        &mut self,
        size: f32,
        aspect: f32,
        offset: Vector2,
        near: f32,
        far: f32,
        flip_fov: bool,
    ) {
        let mut size = size;
        if !flip_fov {
            size *= aspect;
        }
        self.set_frustum(
            -size / 2.0 + offset.x,
            size / 2.0 + offset.x,
            -size / aspect / 2.0 + offset.y,
            size / aspect / 2.0 + offset.y,
            near,
            far,
        );
    }

    /// Far plane distance (Godot `get_z_far`).
    #[inline]
    pub fn get_z_far(self) -> f32 {
        (self.columns[3][3] - self.columns[3][2]) / (self.columns[2][3] - self.columns[2][2])
    }

    /// Near plane distance (Godot `get_z_near`).
    #[inline]
    pub fn get_z_near(self) -> f32 {
        (self.columns[3][3] + self.columns[3][2]) / (self.columns[2][3] + self.columns[2][2])
    }

    /// Half extents of the viewport-aligned plane (Godot
    /// `get_viewport_half_extents`).
    pub fn get_viewport_half_extents(self) -> Vector2 {
        let w = -self.get_z_near() * self.columns[2][3] + self.columns[3][3];
        Vector2::new(w / self.columns[0][0], w / self.columns[1][1])
    }

    /// Half extents of the far plane (Godot `get_far_plane_half_extents`).
    pub fn get_far_plane_half_extents(self) -> Vector2 {
        let w = -self.get_z_far() * self.columns[2][3] + self.columns[3][3];
        Vector2::new(w / self.columns[0][0], w / self.columns[1][1])
    }

    /// One frustum plane in world space (Godot `get_projection_plane`).
    pub fn get_projection_plane(self, plane: Planes) -> Plane {
        let m = self.to_flat();
        let (x, y, z, d) = match plane {
            Planes::Near => (m[3] + m[2], m[7] + m[6], m[11] + m[10], m[15] + m[14]),
            Planes::Far => (m[3] - m[2], m[7] - m[6], m[11] - m[10], m[15] - m[14]),
            Planes::Left => (m[3] + m[0], m[7] + m[4], m[11] + m[8], m[15] + m[12]),
            Planes::Top => (m[3] - m[1], m[7] - m[5], m[11] - m[9], m[15] - m[13]),
            Planes::Right => (m[3] - m[0], m[7] - m[4], m[11] - m[8], m[15] - m[12]),
            Planes::Bottom => (m[3] + m[1], m[7] + m[5], m[11] + m[9], m[15] + m[13]),
        };
        let mut new_plane = Plane::from_floats(x, y, z, d);
        new_plane.normal = -new_plane.normal;
        new_plane.normalized()
    }

    /// All six frustum planes after `transform` (Godot
    /// `get_projection_planes`). Container overload: fixed `[Plane; 6]`.
    pub fn get_projection_planes(self, transform: Transform3D) -> [Plane; 6] {
        let mut planes = [Plane::new(Vector3::ZERO, 0.0); 6];
        for (i, id) in [
            Planes::Near,
            Planes::Far,
            Planes::Left,
            Planes::Top,
            Planes::Right,
            Planes::Bottom,
        ]
        .into_iter()
        .enumerate()
        {
            planes[i] = transform.xform_plane(self.get_projection_plane(id));
        }
        planes
    }

    /// Frustum corner points (Godot `get_endpoints`); writes 8 points and
    /// returns `false` when any triple of planes fails to intersect.
    pub fn get_endpoints(self, transform: Transform3D, out_8points: &mut [Vector3; 8]) -> bool {
        let planes = self.get_projection_planes(Transform3D::IDENTITY);
        let intersections: [(Planes, Planes, Planes); 8] = [
            (Planes::Far, Planes::Left, Planes::Top),
            (Planes::Far, Planes::Left, Planes::Bottom),
            (Planes::Far, Planes::Right, Planes::Top),
            (Planes::Far, Planes::Right, Planes::Bottom),
            (Planes::Near, Planes::Left, Planes::Top),
            (Planes::Near, Planes::Left, Planes::Bottom),
            (Planes::Near, Planes::Right, Planes::Top),
            (Planes::Near, Planes::Right, Planes::Bottom),
        ];
        for (i, (p0, p1, p2)) in intersections.iter().enumerate() {
            let a = planes[*p0 as usize];
            let b = planes[*p1 as usize];
            let c = planes[*p2 as usize];
            let Some(point) = a.intersect_3(b, c) else {
                return false;
            };
            out_8points[i] = transform.xform(point);
        }
        true
    }

    /// Copy with Y negated (Godot `flipped_y`).
    pub fn flipped_y(self) -> Projection {
        let mut proj = self;
        proj.flip_y();
        proj
    }

    /// Negates the Y column in place (Godot `flip_y`).
    pub fn flip_y(&mut self) {
        for i in 0..4 {
            self.columns[1][i] = -self.columns[1][i];
        }
    }

    /// Copy with a subpixel jitter offset (Godot `jitter_offseted`).
    pub fn jitter_offseted(self, offset: Vector2) -> Projection {
        let mut proj = self;
        proj.add_jitter_offset(offset);
        proj
    }

    /// Adds jitter to the translation row (Godot `add_jitter_offset`).
    pub fn add_jitter_offset(&mut self, offset: Vector2) {
        self.columns[3][0] += offset.x;
        self.columns[3][1] += offset.y;
    }

    /// Vertical FOV from horizontal FOV (Godot `Projection.get_fovy`).
    #[inline]
    pub fn get_fovy(fovx: f32, aspect: f32) -> f32 {
        math::rad_to_deg((aspect * (math::deg_to_rad(fovx) * 0.5).tan()).atan() * 2.0)
    }

    /// Aspect ratio of the projection plane (Godot `get_aspect`).
    #[inline]
    pub fn get_aspect(self) -> f32 {
        self.columns[1][1] / self.columns[0][0]
    }

    /// Pixels per meter for a viewport width (Godot
    /// `get_pixels_per_meter`).
    pub fn get_pixels_per_meter(self, for_pixel_width: i32) -> i32 {
        let width = 2.0 * (-self.get_z_near() * self.columns[2][3] + self.columns[3][3])
            / self.columns[0][0];
        (for_pixel_width as f32 / width) as i32
    }

    /// Whether the matrix is orthographic (Godot `is_orthogonal`).
    #[inline]
    pub fn is_orthogonal(self) -> bool {
        self.columns[2][3] == 0.0
    }

    /// Horizontal FOV in degrees (Godot `get_fov`).
    pub fn get_fov(self) -> f32 {
        if self.columns[2][0] == 0.0 {
            math::rad_to_deg(2.0 * 1.0_f32.atan2(self.columns[0][0]))
        } else {
            // Asymmetric frustum: left and right angles separately.
            let right = (self.columns[2][0] + 1.0).atan2(self.columns[0][0]);
            let left = (self.columns[2][0] - 1.0).atan2(self.columns[0][0]);
            math::rad_to_deg(right - left)
        }
    }

    /// LOD distance multiplier (Godot `get_lod_multiplier`).
    #[inline]
    pub fn get_lod_multiplier(self) -> f32 {
        2.0 / self.columns[0][0]
    }

    /// Sets a pure scale matrix (Godot `make_scale`).
    pub fn make_scale(&mut self, scale: Vector3) {
        self.set_identity();
        self.columns[0][0] = scale.x;
        self.columns[1][1] = scale.y;
        self.columns[2][2] = scale.z;
    }

    /// Fits the matrix onto an AABB (Godot `scale_translate_to_fit`).
    pub fn scale_translate_to_fit(&mut self, aabb: crate::aabb::AABB) {
        let min = aabb.position;
        let max = aabb.position + aabb.size;
        self.columns[0][0] = 2.0 / (max.x - min.x);
        self.columns[1][0] = 0.0;
        self.columns[2][0] = 0.0;
        self.columns[3][0] = -(max.x + min.x) / (max.x - min.x);
        self.columns[0][1] = 0.0;
        self.columns[1][1] = 2.0 / (max.y - min.y);
        self.columns[2][1] = 0.0;
        self.columns[3][1] = -(max.y + min.y) / (max.y - min.y);
        self.columns[0][2] = 0.0;
        self.columns[1][2] = 0.0;
        self.columns[2][2] = 2.0 / (max.z - min.z);
        self.columns[3][2] = -(max.z + min.z) / (max.z - min.z);
        self.columns[0][3] = 0.0;
        self.columns[1][3] = 0.0;
        self.columns[2][3] = 0.0;
        self.columns[3][3] = 1.0;
    }

    /// Componentwise bit-same comparison (Godot `is_same`).
    pub fn is_same(self, other: Projection) -> bool {
        (0..4).all(|i| {
            is_same(self.columns[i].x, other.columns[i].x)
                && is_same(self.columns[i].y, other.columns[i].y)
                && is_same(self.columns[i].z, other.columns[i].z)
                && is_same(self.columns[i].w, other.columns[i].w)
        })
    }

    /// Inverts in place (Mesa `util_invert_mat4x4`, via upstream
    /// `Projection::invert`).
    // The Gauss-Jordan loops keep upstream's row/column indexing
    // on purpose (diffability against the C source); iterator
    // rewrites would obscure the algorithm and risk numeric
    // regressions for a style-only lint.
    #[allow(clippy::needless_range_loop)]
    pub fn invert(&mut self) {
        let mut temp = *self;
        let mut wtmp = [[0.0_f32; 8]; 4];
        {
            let m = self.to_flat();
            let row = |r: usize| [m[r], m[4 + r], m[8 + r], m[12 + r]];
            wtmp[0][..4].copy_from_slice(&row(0));
            wtmp[0][4] = 1.0;
            wtmp[1][..4].copy_from_slice(&row(1));
            wtmp[1][5] = 1.0;
            wtmp[2][..4].copy_from_slice(&row(2));
            wtmp[2][6] = 1.0;
            wtmp[3][..4].copy_from_slice(&row(3));
            wtmp[3][7] = 1.0;
        }

        // choose pivot - or die
        if wtmp[3][0].abs() > wtmp[2][0].abs() {
            wtmp.swap(3, 2);
        }
        if wtmp[2][0].abs() > wtmp[1][0].abs() {
            wtmp.swap(2, 1);
        }
        if wtmp[1][0].abs() > wtmp[0][0].abs() {
            wtmp.swap(1, 0);
        }
        if wtmp[0][0] == 0.0 {
            return; // upstream ERR_FAIL_COND (print omitted)
        }

        // eliminate first variable
        let m1 = wtmp[1][0] / wtmp[0][0];
        let m2 = wtmp[2][0] / wtmp[0][0];
        let m3 = wtmp[3][0] / wtmp[0][0];
        for col in 1..4 {
            let s = wtmp[0][col];
            wtmp[1][col] -= m1 * s;
            wtmp[2][col] -= m2 * s;
            wtmp[3][col] -= m3 * s;
        }
        for col in 4..8 {
            let s = wtmp[0][col];
            if s != 0.0 {
                wtmp[1][col] -= m1 * s;
                wtmp[2][col] -= m2 * s;
                wtmp[3][col] -= m3 * s;
            }
        }

        // choose pivot - or die
        if wtmp[3][1].abs() > wtmp[2][1].abs() {
            wtmp.swap(3, 2);
        }
        if wtmp[2][1].abs() > wtmp[1][1].abs() {
            wtmp.swap(2, 1);
        }
        if wtmp[1][1] == 0.0 {
            return;
        }

        // eliminate second variable
        let m2 = wtmp[2][1] / wtmp[1][1];
        let m3 = wtmp[3][1] / wtmp[1][1];
        for col in 2..4 {
            wtmp[2][col] -= m2 * wtmp[1][col];
            wtmp[3][col] -= m3 * wtmp[1][col];
        }
        for col in 4..8 {
            let s = wtmp[1][col];
            if s != 0.0 {
                wtmp[2][col] -= m2 * s;
                wtmp[3][col] -= m3 * s;
            }
        }

        // choose pivot - or die
        if wtmp[3][2].abs() > wtmp[2][2].abs() {
            wtmp.swap(3, 2);
        }
        if wtmp[2][2] == 0.0 {
            return;
        }

        // eliminate third variable
        let m3 = wtmp[3][2] / wtmp[2][2];
        for col in 3..8 {
            wtmp[3][col] -= m3 * wtmp[2][col];
        }
        if wtmp[3][3] == 0.0 {
            return;
        }

        // back substitute row 3
        let s = 1.0 / wtmp[3][3];
        for v in &mut wtmp[3][4..8] {
            *v *= s;
        }

        // back substitute row 2
        let m2 = wtmp[2][3];
        let s = 1.0 / wtmp[2][2];
        for col in 4..8 {
            wtmp[2][col] = s * (wtmp[2][col] - wtmp[3][col] * m2);
        }
        let m1 = wtmp[1][3];
        for col in 4..8 {
            wtmp[1][col] -= wtmp[3][col] * m1;
        }
        let m0 = wtmp[0][3];
        for col in 4..8 {
            wtmp[0][col] -= wtmp[3][col] * m0;
        }

        // back substitute row 1
        let m1 = wtmp[1][2];
        let s = 1.0 / wtmp[1][1];
        for col in 4..8 {
            wtmp[1][col] = s * (wtmp[1][col] - wtmp[2][col] * m1);
        }
        let m0 = wtmp[0][2];
        for col in 4..8 {
            wtmp[0][col] -= wtmp[2][col] * m0;
        }

        // back substitute row 0
        let m0 = wtmp[0][1];
        let s = 1.0 / wtmp[0][0];
        for col in 4..8 {
            wtmp[0][col] = s * (wtmp[0][col] - wtmp[1][col] * m0);
        }

        // write out (MAT(out, r, c) = row r, col c of the flat array).
        for r in 0..4 {
            for c in 0..4 {
                temp.columns[c][r] = wtmp[r][4 + c];
            }
        }
        *self = temp;
    }

    /// Returns the inverted copy (Godot `inverse`).
    #[inline]
    pub fn inverse(self) -> Projection {
        let mut cm = self;
        cm.invert();
        cm
    }

    /// Builds from a `Transform3D` (Godot `Projection(Transform3D)`).
    pub fn from_transform(tr: Transform3D) -> Self {
        let mut m = [0.0_f32; 16];
        m[0] = tr.basis.rows[0].x;
        m[1] = tr.basis.rows[1].x;
        m[2] = tr.basis.rows[2].x;
        m[3] = 0.0;
        m[4] = tr.basis.rows[0].y;
        m[5] = tr.basis.rows[1].y;
        m[6] = tr.basis.rows[2].y;
        m[7] = 0.0;
        m[8] = tr.basis.rows[0].z;
        m[9] = tr.basis.rows[1].z;
        m[10] = tr.basis.rows[2].z;
        m[11] = 0.0;
        m[12] = tr.origin.x;
        m[13] = tr.origin.y;
        m[14] = tr.origin.z;
        m[15] = 1.0;
        Self::from_flat(m)
    }

    /// Matrix as a `Transform3D` (Godot `operator Transform3D`).
    pub fn to_transform(self) -> Transform3D {
        let m = self.to_flat();
        let mut tr = Transform3D::IDENTITY;
        tr.basis.rows[0].x = m[0];
        tr.basis.rows[1].x = m[1];
        tr.basis.rows[2].x = m[2];
        tr.basis.rows[0].y = m[4];
        tr.basis.rows[1].y = m[5];
        tr.basis.rows[2].y = m[6];
        tr.basis.rows[0].z = m[8];
        tr.basis.rows[1].z = m[9];
        tr.basis.rows[2].z = m[10];
        tr.origin.x = m[12];
        tr.origin.y = m[13];
        tr.origin.z = m[14];
        tr
    }

    /// Godot `create_depth_correction`.
    #[inline]
    pub fn create_depth_correction(flip_y: bool) -> Projection {
        let mut proj = Projection::IDENTITY;
        proj.set_depth_correction(flip_y, true, true);
        proj
    }

    /// Godot `create_light_atlas_rect`.
    #[inline]
    pub fn create_light_atlas_rect(rect: Rect2) -> Projection {
        let mut proj = Projection::IDENTITY;
        proj.set_light_atlas_rect(rect);
        proj
    }

    /// Godot `create_perspective`.
    #[inline]
    pub fn create_perspective(
        fovy_degrees: f32,
        aspect: f32,
        z_near: f32,
        z_far: f32,
        flip_fov: bool,
    ) -> Projection {
        let mut proj = Projection::IDENTITY;
        proj.set_perspective(fovy_degrees, aspect, z_near, z_far, flip_fov);
        proj
    }

    /// Godot `create_perspective_hmd`.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn create_perspective_hmd(
        fovy_degrees: f32,
        aspect: f32,
        z_near: f32,
        z_far: f32,
        flip_fov: bool,
        eye: i32,
        intraocular_dist: f32,
        convergence_dist: f32,
    ) -> Projection {
        let mut proj = Projection::IDENTITY;
        proj.set_perspective_hmd(
            fovy_degrees,
            aspect,
            z_near,
            z_far,
            flip_fov,
            eye,
            intraocular_dist,
            convergence_dist,
        );
        proj
    }

    /// Godot `create_for_hmd`.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn create_for_hmd(
        eye: i32,
        aspect: f32,
        intraocular_dist: f32,
        display_width: f32,
        display_to_lens: f32,
        oversample: f32,
        z_near: f32,
        z_far: f32,
    ) -> Projection {
        let mut proj = Projection::IDENTITY;
        proj.set_for_hmd(
            eye,
            aspect,
            intraocular_dist,
            display_width,
            display_to_lens,
            oversample,
            z_near,
            z_far,
        );
        proj
    }

    /// Godot `create_orthogonal`.
    #[inline]
    pub fn create_orthogonal(
        left: f32,
        right: f32,
        bottom: f32,
        top: f32,
        z_near: f32,
        z_far: f32,
    ) -> Projection {
        let mut proj = Projection::IDENTITY;
        proj.set_orthogonal(left, right, bottom, top, z_near, z_far);
        proj
    }

    /// Godot `create_orthogonal_aspect`.
    #[inline]
    pub fn create_orthogonal_aspect(
        size: f32,
        aspect: f32,
        z_near: f32,
        z_far: f32,
        flip_fov: bool,
    ) -> Projection {
        let mut proj = Projection::IDENTITY;
        proj.set_orthogonal_aspect(size, aspect, z_near, z_far, flip_fov);
        proj
    }

    /// Godot `create_frustum`.
    #[inline]
    pub fn create_frustum(
        left: f32,
        right: f32,
        bottom: f32,
        top: f32,
        near: f32,
        far: f32,
    ) -> Projection {
        let mut proj = Projection::IDENTITY;
        proj.set_frustum(left, right, bottom, top, near, far);
        proj
    }

    /// Godot `create_frustum_aspect`.
    #[inline]
    pub fn create_frustum_aspect(
        size: f32,
        aspect: f32,
        offset: Vector2,
        near: f32,
        far: f32,
        flip_fov: bool,
    ) -> Projection {
        let mut proj = Projection::IDENTITY;
        proj.set_frustum_aspect(size, aspect, offset, near, far, flip_fov);
        proj
    }

    /// Godot `create_fit_aabb`.
    #[inline]
    pub fn create_fit_aabb(aabb: crate::aabb::AABB) -> Projection {
        let mut proj = Projection::IDENTITY;
        proj.scale_translate_to_fit(aabb);
        proj
    }

    /// Combines two offset projections into one stereo frustum (Godot
    /// `create_combined_projection`).
    #[allow(clippy::too_many_arguments)]
    pub fn create_combined_projection(
        center: Transform3D,
        projection_a: Projection,
        offset_a: Transform3D,
        projection_b: Projection,
        offset_b: Transform3D,
    ) -> Projection {
        let mut planes = [[Plane::new(Vector3::ZERO, 0.0); 6]; 2];
        let mut proj = Projection::IDENTITY;

        // 1. obtain our planes
        planes[0] = projection_a.get_projection_planes(offset_a);
        planes[1] = projection_b.get_projection_planes(offset_b);

        // 2. Intersect horizon, left and right to obtain the combined
        // camera origin.
        let horizon = Plane::from_normal_point(Vector3::new(0.0, 1.0, 0.0), Vector3::ZERO);
        let Some(origin) = horizon.intersect_3(
            planes[0][Planes::Left as usize],
            planes[1][Planes::Right as usize],
        ) else {
            return proj; // "Can't determine camera origin"
        };

        // 3. near/far planes through the averaged centers.
        let near_center = (planes[0][Planes::Near as usize].get_center()
            + planes[1][Planes::Near as usize].get_center())
            * 0.5;
        let near_plane = Plane::from_normal_point(Vector3::new(0.0, 0.0, -1.0), near_center);
        let far_center = (planes[0][Planes::Far as usize].get_center()
            + planes[1][Planes::Far as usize].get_center())
            * 0.5;
        let far_plane = Plane::from_normal_point(Vector3::new(0.0, 0.0, -1.0), far_center);

        // 4. top_left: highest y among both eyes' far/left/top hits.
        let mut top_left;
        let Some(mut other) = far_plane.intersect_3(
            planes[0][Planes::Left as usize],
            planes[0][Planes::Top as usize],
        ) else {
            return proj;
        };
        top_left = other;
        let Some(o) = far_plane.intersect_3(
            planes[1][Planes::Left as usize],
            planes[1][Planes::Top as usize],
        ) else {
            return proj;
        };
        other = o;
        if top_left.y < other.y {
            top_left = other;
        }

        // 5. bottom_left: lowest y.
        let Some(mut bottom_left) = far_plane.intersect_3(
            planes[0][Planes::Left as usize],
            planes[0][Planes::Bottom as usize],
        ) else {
            return proj;
        };
        let Some(o) = far_plane.intersect_3(
            planes[1][Planes::Left as usize],
            planes[1][Planes::Bottom as usize],
        ) else {
            return proj;
        };
        other = o;
        if other.y < bottom_left.y {
            bottom_left = other;
        }

        // 6. top_right: highest y.
        let Some(mut top_right) = far_plane.intersect_3(
            planes[0][Planes::Right as usize],
            planes[0][Planes::Top as usize],
        ) else {
            return proj;
        };
        let Some(o) = far_plane.intersect_3(
            planes[1][Planes::Right as usize],
            planes[1][Planes::Top as usize],
        ) else {
            return proj;
        };
        other = o;
        if top_right.y < other.y {
            top_right = other;
        }

        // 7. bottom_right: lowest y.
        let Some(mut bottom_right) = far_plane.intersect_3(
            planes[0][Planes::Right as usize],
            planes[0][Planes::Bottom as usize],
        ) else {
            return proj;
        };
        let Some(o) = far_plane.intersect_3(
            planes[1][Planes::Right as usize],
            planes[1][Planes::Bottom as usize],
        ) else {
            return proj;
        };
        other = o;
        if other.y < bottom_right.y {
            bottom_right = other;
        }

        // 8/9. top/bottom planes through the camera origin.
        let top = Plane::from_points(origin, top_left, top_right);
        let bottom = Plane::from_points(origin, bottom_left, bottom_right);

        // 10. near-plane min/max corners.
        let Some(mut min_vec) = near_plane.intersect_3(bottom, planes[0][Planes::Left as usize])
        else {
            return proj;
        };
        let Some(o) = near_plane.intersect_3(bottom, planes[1][Planes::Left as usize]) else {
            return proj;
        };
        other = o;
        if other.x < min_vec.x {
            min_vec = other;
        }
        let Some(mut max_vec) = near_plane.intersect_3(top, planes[0][Planes::Right as usize])
        else {
            return proj;
        };
        let Some(o) = near_plane.intersect_3(top, planes[1][Planes::Right as usize]) else {
            return proj;
        };
        other = o;
        if max_vec.x < other.x {
            max_vec = other;
        }

        // 11. z range from plane distances, with safeguards.
        let mut z_near = -near_plane.distance_to(origin);
        let mut z_far = -far_plane.distance_to(origin);
        // Safeguard the *distance* in the camera-relative frame
        // (upstream's `MAX(z_near, origin.z + 0.01)` mixes a world-space
        // Z into the floor). Only degenerate/nonpositive results are
        // floored: a small positive combined near is what both eyes
        // actually share, and raising it to 0.01 clips geometry in the
        // sub-0.01 slab that both eyes see (CodeRabbit 4930326694 —
        // deliberate fix of an upstream bug, documented deviation).
        if z_near <= 0.0 {
            z_near = 0.01;
        }
        z_far = z_far.max(z_near + 1.0);

        // 12. build the combined frustum. Lateral bounds are apex-relative:
        // the final translation (step 13) re-expresses the result in the
        // original frame, so passing world-space bounds here clipped points
        // one eye could see whenever `origin.x/y != 0` (CodeRabbit
        // 4930326712 — deliberate fix of an upstream bug).
        proj.set_frustum(
            min_vec.x - origin.x,
            max_vec.x - origin.x,
            min_vec.y - origin.y,
            max_vec.y - origin.y,
            z_near,
            z_far,
        );

        // 13. shift by -origin.
        let main_offset = Transform3D::new(Basis::IDENTITY, -origin);
        proj = proj * Projection::from_transform(main_offset);

        let _ = center; // reserved by upstream signature
        proj
    }

    /// Column-major flat view (matches C++ `real_t *m = &columns[0][0]`).
    #[inline]
    fn to_flat(self) -> [f32; 16] {
        [
            self.columns[0].x,
            self.columns[0].y,
            self.columns[0].z,
            self.columns[0].w,
            self.columns[1].x,
            self.columns[1].y,
            self.columns[1].z,
            self.columns[1].w,
            self.columns[2].x,
            self.columns[2].y,
            self.columns[2].z,
            self.columns[2].w,
            self.columns[3].x,
            self.columns[3].y,
            self.columns[3].z,
            self.columns[3].w,
        ]
    }

    #[inline]
    fn from_flat(m: [f32; 16]) -> Self {
        Self {
            columns: [
                Vector4::new(m[0], m[1], m[2], m[3]),
                Vector4::new(m[4], m[5], m[6], m[7]),
                Vector4::new(m[8], m[9], m[10], m[11]),
                Vector4::new(m[12], m[13], m[14], m[15]),
            ],
        }
    }
}

use crate::basis::Basis;

impl Default for Projection {
    #[inline]
    fn default() -> Self {
        Projection::IDENTITY
    }
}

impl core::ops::Index<usize> for Projection {
    type Output = Vector4;

    #[inline]
    fn index(&self, axis: usize) -> &Vector4 {
        &self.columns[axis]
    }
}

impl core::ops::IndexMut<usize> for Projection {
    #[inline]
    fn index_mut(&mut self, axis: usize) -> &mut Vector4 {
        &mut self.columns[axis]
    }
}

impl core::ops::Mul for Projection {
    type Output = Projection;

    fn mul(self, p_matrix: Projection) -> Projection {
        let mut new_matrix = Projection::IDENTITY;
        for j in 0..4 {
            for i in 0..4 {
                let mut ab = 0.0;
                for k in 0..4 {
                    ab += self.columns[k][i] * p_matrix.columns[j][k];
                }
                new_matrix.columns[j][i] = ab;
            }
        }
        new_matrix
    }
}

impl From<Transform3D> for Projection {
    #[inline]
    fn from(tr: Transform3D) -> Self {
        Projection::from_transform(tr)
    }
}

impl From<Projection> for Transform3D {
    #[inline]
    fn from(p: Projection) -> Self {
        p.to_transform()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f32 = 1e-4;

    fn assert_approx(a: f32, b: f32) {
        assert!((a - b).abs() <= EPS, "expected {b}, got {a}");
    }

    fn perspective() -> Projection {
        Projection::create_perspective(75.0, 1.5, 0.05, 400.0, false)
    }

    #[test]
    fn identity_and_determinant() {
        let id = Projection::IDENTITY;
        assert_eq!(id.determinant(), 1.0);
        // Upstream is_orthogonal() is `columns[2][3] == 0` — the
        // identity matrix satisfies it.
        assert!(id.is_orthogonal());
        assert_approx(id.get_aspect(), 1.0);
        let mut z = id;
        z.set_zero();
        assert_eq!(z.determinant(), 0.0);
    }

    #[test]
    fn perspective_metadata() {
        let p = perspective();
        assert!(!p.is_orthogonal());
        assert_approx(p.get_z_near(), 0.05);
        // z_far divides by (c23 - c22) ≈ 2.5e-4 — f32 cancellation makes
        // the exact result input-sensitive; C++ real_t=f32 agrees to ~1e-3
        // relative, so use a loose absolute bound here.
        assert!(
            (p.get_z_far() - 400.0).abs() <= 0.5,
            "zfar {}",
            p.get_z_far()
        );
        assert_approx(p.get_aspect(), 1.5);
        // get_fov returns the HORIZONTAL fov for a vertical-fov input.
        let expected_fovx =
            math::rad_to_deg(2.0 * (math::deg_to_rad(75.0 / 2.0).tan() * 1.5).atan());
        let fov = p.get_fov();
        assert!(
            (fov - expected_fovx).abs() < 0.01,
            "fov {fov} vs {expected_fovx}"
        );
        // z maps near -> -1, far -> +1 (GL-style; Vulkan remap is a
        // separate set_depth_correction matrix).
        let near_pt = p.xform_v3(Vector3::new(0.0, 0.0, -0.05));
        let far_pt = p.xform_v3(Vector3::new(0.0, 0.0, -400.0));
        assert_approx(near_pt.z, -1.0);
        assert_approx(far_pt.z, 1.0);
        // Perspective divide: w == -z for these rays.
        assert_approx(near_pt.x, 0.0);
    }

    #[test]
    fn orthogonal_metadata() {
        let p = Projection::create_orthogonal(-10.0, 10.0, -5.0, 5.0, 0.1, 100.0);
        assert!(p.is_orthogonal());
        assert_approx(p.get_z_near(), 0.1);
        assert_approx(p.get_z_far(), 100.0);
        // get_fov of an ortho box: 2*atan2(1, 2/(right-left)).
        let fov = p.get_fov();
        // f32 atan2/rad_to_deg accumulation: 168.579 ± 0.02.
        assert!((fov - 168.59).abs() < 0.05, "fov {fov}");
        // Ortho: unit depth maps to the full clip range.
        let pt = p.xform_v3(Vector3::new(0.0, 0.0, -0.1));
        assert_approx(pt.z, -1.0);
    }

    #[test]
    fn frustum_aspect_and_fov() {
        let p = Projection::create_frustum_aspect(10.0, 2.0, Vector2::ZERO, 0.1, 100.0, false);
        assert!(!p.is_orthogonal());
        assert_approx(p.get_aspect(), 2.0);
        let fov = p.get_fov();
        assert!(fov > 0.0 && fov < 180.0, "fov {fov}");
        let he = p.get_viewport_half_extents();
        assert!(he.x > 0.0 && he.y > 0.0);
        let fe = p.get_far_plane_half_extents();
        assert!(fe.x > he.x && fe.y > he.y);
    }

    #[test]
    fn inverse_roundtrip() {
        let p = perspective();
        let inv = p.inverse();
        let prod = p * inv;
        for (col, exp) in prod.columns.iter().zip(Projection::IDENTITY.columns.iter()) {
            for (a, b) in [
                (col.x, exp.x),
                (col.y, exp.y),
                (col.z, exp.z),
                (col.w, exp.w),
            ] {
                assert_approx(a, b);
            }
        }
        // xform/xform_inv agree on homogeneous vectors.
        let v = Vector4::new(0.3, -0.7, 0.25, 1.0);
        let back = inv.xform(p.xform(v));
        for (a, b) in [(back.x, v.x), (back.y, v.y), (back.z, v.z), (back.w, v.w)] {
            assert!((a - b).abs() <= 1e-3, "got {back:?} vs {v:?}");
        }
    }

    #[test]
    fn projection_planes_sit_on_fructum() {
        let p = perspective();
        let near = p.get_projection_plane(Planes::Near);
        let far = p.get_projection_plane(Planes::Far);
        assert!(near.has_point(Vector3::new(0.0, 0.0, -0.05), 1e-3));
        // far-plane z_raw = -1 - c22 cancels to ~2.5e-4; the normalize
        // divides d by it, amplifying f32 error to ~0.2 at z_far=400.
        assert!(far.has_point(Vector3::new(0.0, 0.0, -400.0), 0.5));
        // Camera origin is behind the near plane (positive side).
        assert!(near.distance_to(Vector3::ZERO) > 0.0);

        let all = p.get_projection_planes(Transform3D::IDENTITY);
        assert_eq!(all.len(), 6);
        let mut corners = [Vector3::ZERO; 8];
        assert!(p.get_endpoints(Transform3D::IDENTITY, &mut corners));
        for c in corners {
            assert!(c.is_finite(), "corner {c:?}");
        }
    }

    #[test]
    fn flips_jitter_and_depth() {
        let p = perspective();
        let fy = p.flipped_y();
        for i in 0..4 {
            assert_eq!(fy.columns[1][i], -p.columns[1][i]);
            for j in 0..4 {
                if j != 1 {
                    assert_eq!(fy.columns[j][i], p.columns[j][i]);
                }
            }
        }
        let j = p.jitter_offseted(Vector2::new(0.01, -0.02));
        assert_approx(j.columns[3][0], p.columns[3][0] + 0.01);
        assert_approx(j.columns[3][1], p.columns[3][1] - 0.02);

        let mut d = Projection::IDENTITY;
        d.set_depth_correction(true, true, true);
        assert_eq!(d.columns[1][1], -1.0);
        assert_eq!(d.columns[2][2], -0.5);
        assert_eq!(d.columns[3][2], 0.5);
        assert_eq!(d.columns[3][3], 1.0);
    }

    #[test]
    fn fit_aabb_and_transform_conversion() {
        let aabb =
            crate::aabb::AABB::new(Vector3::new(-2.0, -1.0, -4.0), Vector3::new(4.0, 2.0, 8.0));
        let p = Projection::create_fit_aabb(aabb);
        // Center maps to origin; corners map to the unit cube.
        let c = p.xform_v3(Vector3::new(0.0, 0.0, 0.0));
        assert!((c - Vector3::ZERO).length() <= 1e-4, "got {c:?}");
        let corner = p.xform_v3(Vector3::new(2.0, 1.0, 4.0));
        assert!((corner - Vector3::ONE).length() <= 1e-4, "got {corner:?}");

        // Transform3D <-> Projection round trip (orthonormal basis).
        let tr = Transform3D::new(
            Basis::from_axis_angle(Vector3::new(0.2, 0.5, 0.8).normalized(), 0.6),
            Vector3::new(1.0, -2.0, 3.0),
        );
        let back: Transform3D = Projection::from(tr).into();
        assert!((back.origin - tr.origin).length() <= 1e-4);
        for i in 0..3 {
            assert!((back.basis.rows[i] - tr.basis.rows[i]).length() <= 1e-4);
        }
    }

    #[test]
    fn zadjust_and_light_helpers() {
        let p = perspective();
        let adj = p.perspective_znear_adjusted(0.5);
        assert_approx(adj.get_z_near(), 0.5);
        assert!(
            (adj.get_z_far() - 400.0).abs() <= 0.5,
            "zfar {}",
            adj.get_z_far()
        );

        let mut lb = Projection::IDENTITY;
        lb.set_light_bias();
        assert_eq!(lb.columns[3][0], 0.5);
        assert_eq!(lb.columns[3][3], 1.0);

        let mut la = Projection::IDENTITY;
        la.set_light_atlas_rect(Rect2::new(Vector2::new(0.25, 0.5), Vector2::new(0.5, 0.25)));
        assert_eq!(la.columns[0][0], 0.5);
        assert_eq!(la.columns[1][1], 0.25);
        assert_eq!(la.columns[3][0], 0.25);
        assert_eq!(la.columns[3][1], 0.5);

        let ms = {
            let mut m = Projection::IDENTITY;
            m.make_scale(Vector3::new(2.0, 3.0, 4.0));
            m
        };
        assert_eq!(ms.columns[2][2], 4.0);
        assert_approx(ms.get_lod_multiplier(), 1.0);
    }

    #[test]
    fn equality_and_same() {
        let a = perspective();
        let b = perspective();
        assert!(a == b);
        assert!(a.is_same(b));
        let mut c = a;
        c.columns[0][0] += 1.0;
        assert!(a != c);
        assert!(!a.is_same(c));
    }

    #[test]
    fn get_fovy_inverts_fovx() {
        // regression (CodeRabbit #4915157428): needs atan, not tan*2.
        assert!((Projection::get_fovy(90.0, 1.0) - 90.0).abs() < 1e-4);
        // aspect 2, fovx 90° → 2*atan(2*tan(45°)) = 2*atan(2).
        let f = Projection::get_fovy(90.0, 2.0);
        let want = 2.0f32.atan().to_degrees() * 2.0;
        assert!((f - want).abs() < 1e-3, "got {f} want {want}");
    }

    fn combined_eye(bounds: f32, near: f32, far: f32) -> Projection {
        let mut eye = Projection::IDENTITY;
        eye.set_frustum(-bounds, bounds, -bounds, bounds, near, far);
        eye
    }

    fn clip_visible(proj: Projection, p: Vector3) -> bool {
        let clip = proj.xform(Vector4::new(p.x, p.y, p.z, 1.0));
        // f32 tolerance: points exactly on a plane (e.g. the near plane)
        // can land a few ULPs outside after the combine.
        let e = 1e-4 * clip.w.max(1.0);
        clip.x >= -clip.w - e
            && clip.x <= clip.w + e
            && clip.y >= -clip.w - e
            && clip.y <= clip.w + e
            && clip.z >= -clip.w - e
            && clip.z <= clip.w + e
    }

    #[test]
    fn combined_projection_keeps_shared_near_geometry_visible() {
        // CodeRabbit 4930326694: parallel eyes at Z=2, X offsets
        // -0.5/+0.5, eye frusta bounds ±1 near 1 far 10. The point
        // (0, 0, 0.5) is inside both eyes; the world-space near safeguard
        // used to push the combined near plane past it.
        let eye = combined_eye(1.0, 1.0, 10.0);
        let off_a = Transform3D::new(Basis::IDENTITY, Vector3::new(-0.5, 0.0, 2.0));
        let off_b = Transform3D::new(Basis::IDENTITY, Vector3::new(0.5, 0.0, 2.0));
        let combined =
            Projection::create_combined_projection(Transform3D::IDENTITY, eye, off_a, eye, off_b);
        assert!(
            clip_visible(combined, Vector3::new(0.0, 0.0, 0.5)),
            "near geometry both eyes see must stay inside the combined frustum"
        );
    }

    #[test]
    fn combined_projection_keeps_small_positive_near() {
        // CodeRabbit 4930326694: eyes with near = 0.005 must not have
        // the combined near raised to 0.01 — a point 0.006 in front of
        // the eyes (z = 1.994 with eyes at z = 2) is inside both frusta
        // and must stay inside the combined one.
        let eye = combined_eye(1.0, 0.005, 10.0);
        let off_a = Transform3D::new(Basis::IDENTITY, Vector3::new(-0.5, 0.0, 2.0));
        let off_b = Transform3D::new(Basis::IDENTITY, Vector3::new(0.5, 0.0, 2.0));
        let combined =
            Projection::create_combined_projection(Transform3D::IDENTITY, eye, off_a, eye, off_b);
        assert!(
            clip_visible(combined, Vector3::new(0.0, 0.0, 1.994)),
            "geometry between the shared near (0.005) and 0.01 must stay visible"
        );
    }

    #[test]
    fn combined_projection_bounds_are_apex_relative() {
        // CodeRabbit 4930326712: eye X offsets 1.5/2.5 at Z=0 — the
        // outer side planes meet at apex (2, 0, 0.5), so world-space
        // near bounds [0.5, 3.5] must be re-centered to [-1.5, 1.5]
        // before the final translation. (0.75, 0, -1) sits inside the
        // left eye's frustum and must survive the combine.
        let eye = combined_eye(1.0, 1.0, 10.0);
        let off_a = Transform3D::new(Basis::IDENTITY, Vector3::new(1.5, 0.0, 0.0));
        let off_b = Transform3D::new(Basis::IDENTITY, Vector3::new(2.5, 0.0, 0.0));
        let combined =
            Projection::create_combined_projection(Transform3D::IDENTITY, eye, off_a, eye, off_b);
        assert!(
            clip_visible(combined, Vector3::new(0.75, 0.0, -1.0)),
            "a point inside the left eye must stay inside the combined frustum"
        );
    }
}
