//! `Rect2` / `Rect2i` — port of Godot `core/math/rect2.h`.
//!
//! Edge semantics (Godot-compatible): `intersects` requires **strict** area
//! overlap (edge-touching does not count) unless `include_borders` is set;
//! `has_point` is half-open `[min, max)` per axis. Comparisons follow the
//! upstream raw formulas (no implicit `abs()` normalization — use `abs()`
//! explicitly); differential validation of negative-size edges is pending
//! (see `docs/rust-port/04-port-matrix.md` row 3).
use crate::transform2d::Transform2D;
use crate::vector2::{Vector2, Vector2i};
use core::ops::Index;

/// Godot `Side` (`core/typedefs.h`): side selector for
/// [`Rect2::grow_side`]/[`Rect2i::grow_side`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// `SIDE_LEFT = 0`.
    Left = 0,
    /// `SIDE_TOP = 1`.
    Top = 1,
    /// `SIDE_RIGHT = 2`.
    Right = 2,
    /// `SIDE_BOTTOM = 3`.
    Bottom = 3,
}

/// 2D rectangle (Godot `Rect2`): position (top-left) + size.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect2 {
    /// Position of the corner (negative `size` extends the other way).
    pub position: Vector2,
    /// Rectangle size; negative components allowed (Godot semantics).
    pub size: Vector2,
}

impl Rect2 {
    /// Creates a rectangle from `position` and `size`.
    #[inline]
    pub const fn new(position: Vector2, size: Vector2) -> Self {
        Self { position, size }
    }

    /// Creates a rectangle from `x`, `y`, `width`, and `height`.
    #[inline]
    pub const fn from_xywh(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            position: Vector2::new(x, y),
            size: Vector2::new(w, h),
        }
    }

    /// Returns the rectangle with non-negative size (Godot `Rect2.abs`).
    #[inline]
    pub fn abs(self) -> Self {
        let mut r = self;
        if r.size.x < 0.0 {
            r.position.x += r.size.x;
            r.size.x = -r.size.x;
        }
        if r.size.y < 0.0 {
            r.position.y += r.size.y;
            r.size.y = -r.size.y;
        }
        r
    }

    /// Returns the center of the rectangle (`position + size / 2`).
    #[inline]
    pub fn get_center(self) -> Vector2 {
        self.position + self.size / 2.0
    }

    /// Returns the ending corner (`position + size`).
    #[inline]
    pub fn get_end(self) -> Vector2 {
        self.position + self.size
    }

    /// Resizes the rectangle so that the ending corner is `end`
    /// (Godot `Rect2.set_end`).
    #[inline]
    pub fn set_end(self, end: Vector2) -> Self {
        Self {
            position: self.position,
            size: end - self.position,
        }
    }

    /// Returns the rectangle area (`size.x * size.y`, signed — matches
    /// Godot's raw product).
    #[inline]
    pub fn get_area(self) -> f32 {
        self.size.x * self.size.y
    }

    /// Returns `true` if `point` is inside the rectangle: half-open
    /// `[min, max)` per axis (Godot `Rect2.has_point` — raw comparisons).
    #[inline]
    pub fn has_point(self, point: Vector2) -> bool {
        if point.x < self.position.x {
            return false;
        }
        if point.y < self.position.y {
            return false;
        }
        if point.x >= self.position.x + self.size.x {
            return false;
        }
        if point.y >= self.position.y + self.size.y {
            return false;
        }
        true
    }

    /// Returns `true` if this rectangle and `other` overlap with positive
    /// area (edge-touching is **not** an intersection; empty rectangles
    /// never intersect — matches Godot `Rect2.intersects`).
    #[inline]
    pub fn intersects(self, other: Self, include_borders: bool) -> bool {
        if include_borders {
            if self.position.x > other.position.x + other.size.x {
                return false;
            }
            if self.position.x + self.size.x < other.position.x {
                return false;
            }
            if self.position.y > other.position.y + other.size.y {
                return false;
            }
            if self.position.y + self.size.y < other.position.y {
                return false;
            }
        } else {
            if self.position.x >= other.position.x + other.size.x {
                return false;
            }
            if self.position.x + self.size.x <= other.position.x {
                return false;
            }
            if self.position.y >= other.position.y + other.size.y {
                return false;
            }
            if self.position.y + self.size.y <= other.position.y {
                return false;
            }
        }
        true
    }

    /// Returns `true` if `other` is fully inside this rectangle
    /// (Godot `Rect2.encloses`).
    #[inline]
    pub fn encloses(self, other: Self) -> bool {
        (other.position.x >= self.position.x)
            && (other.position.y >= self.position.y)
            && (other.position.x + other.size.x <= self.position.x + self.size.x)
            && (other.position.y + other.size.y <= self.position.y + self.size.y)
    }

    /// Returns the overlapping region, or the default rect if the
    /// rectangles do not intersect (Godot `Rect2.intersection`).
    #[inline]
    pub fn intersection(self, other: Self) -> Self {
        if !self.intersects(other, false) {
            return Self::default();
        }
        let mut new_rect = other;
        new_rect.position = other.position.max(self.position);
        let other_end = other.position + other.size;
        let end = self.position + self.size;
        new_rect.size = other_end.min(end) - new_rect.position;
        new_rect
    }

    /// Returns the smallest rectangle containing both rectangles
    /// (Godot `Rect2.merge`).
    #[inline]
    pub fn merge(self, other: Self) -> Self {
        let min = self.position.min(other.position);
        let max = (self.position + self.size).max(other.position + other.size);
        Self::new(min, max - min)
    }

    /// Returns a copy grown by `amount` on all sides (Godot `Rect2.grow`).
    #[inline]
    pub fn grow(self, amount: f32) -> Self {
        Self::new(
            self.position - Vector2::new(amount, amount),
            self.size + Vector2::new(amount * 2.0, amount * 2.0),
        )
    }

    /// Returns a copy grown by distinct per-side amounts
    /// (Godot `Rect2.grow_individual`).
    #[inline]
    pub fn grow_individual(self, left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self::new(
            self.position - Vector2::new(left, top),
            self.size + Vector2::new(left + right, top + bottom),
        )
    }

    /// Returns a copy grown to include `point` (Godot `Rect2.expand`).
    #[inline]
    pub fn expand(self, point: Vector2) -> Self {
        let mut r = self;
        r.expand_to(point);
        r
    }

    /// Grows this rectangle in place to include `point` (Godot
    /// `Rect2.expand_to`).
    pub fn expand_to(&mut self, point: Vector2) {
        let begin = self.position;
        let end = self.position + self.size;
        let begin = Vector2::new(begin.x.min(point.x), begin.y.min(point.y));
        let end = Vector2::new(end.x.max(point.x), end.y.max(point.y));
        self.position = begin;
        self.size = end - begin;
    }

    /// Grows this rectangle in place by `amount` on every side (Godot
    /// `Rect2.grow_by`).
    #[inline]
    pub fn grow_by(&mut self, amount: f32) {
        self.position.x -= amount;
        self.position.y -= amount;
        self.size.x += amount * 2.0;
        self.size.y += amount * 2.0;
    }

    /// Returns a copy grown by `amount` on the given `side` (Godot
    /// `Rect2.grow_side`).
    #[inline]
    pub fn grow_side(self, side: Side, amount: f32) -> Self {
        self.grow_individual(
            if side == Side::Left { amount } else { 0.0 },
            if side == Side::Top { amount } else { 0.0 },
            if side == Side::Right { amount } else { 0.0 },
            if side == Side::Bottom { amount } else { 0.0 },
        )
    }

    /// Sets the position in place (Godot `Rect2.set_position`).
    #[inline]
    pub fn set_position(&mut self, position: Vector2) {
        self.position = position;
    }

    /// Sets the size in place (Godot `Rect2.set_size`).
    #[inline]
    pub fn set_size(&mut self, size: Vector2) {
        self.size = size;
    }

    /// `true` when both size components are positive (Godot
    /// `Rect2.has_area`).
    #[inline]
    pub fn has_area(self) -> bool {
        self.size.x > 0.0 && self.size.y > 0.0
    }

    /// `true` when position and size are approximately equal (Godot
    /// `Rect2.is_equal_approx`).
    #[inline]
    pub fn is_equal_approx(self, other: Self) -> bool {
        self.position.is_equal_approx(other.position) && self.size.is_equal_approx(other.size)
    }

    /// `true` when position and size match bit-exactly (Godot
    /// `Rect2.is_same`).
    #[inline]
    pub fn is_same(self, other: Self) -> bool {
        self.position.is_same(other.position) && self.size.is_same(other.size)
    }

    /// `true` when all components are finite (Godot `Rect2.is_finite`).
    #[inline]
    pub fn is_finite(self) -> bool {
        self.position.is_finite() && self.size.is_finite()
    }

    /// Returns a copy with position and size rounded to whole numbers
    /// (Godot `Rect2.round`).
    #[inline]
    pub fn round(self) -> Self {
        Self::new(self.position.round(), self.size.round())
    }

    /// Distance from `point` to this rectangle: `0` inside, otherwise the
    /// smallest per-axis gap (Godot `Rect2.distance_to` — NOT euclidean).
    pub fn distance_to(self, point: Vector2) -> f32 {
        let mut dist = 0.0f32;
        let mut inside = true;

        if point.x < self.position.x {
            dist = self.position.x - point.x;
            inside = false;
        }
        if point.y < self.position.y {
            let d = self.position.y - point.y;
            dist = if inside { d } else { dist.min(d) };
            inside = false;
        }
        if point.x >= self.position.x + self.size.x {
            let d = point.x - (self.position.x + self.size.x);
            dist = if inside { d } else { dist.min(d) };
            inside = false;
        }
        if point.y >= self.position.y + self.size.y {
            let d = point.y - (self.position.y + self.size.y);
            dist = if inside { d } else { dist.min(d) };
            inside = false;
        }

        if inside {
            0.0
        } else {
            dist
        }
    }

    /// Slab-method ray intersection; `Some(hit)` is the entry/exit point
    /// (Godot `Rect2.intersects_ray` — upstream out-param `r_pos` becomes
    /// the `Some` payload).
    pub fn intersects_ray(self, from: Vector2, dir: Vector2) -> Option<Vector2> {
        let mut dir = dir.normalized();
        // Avoid division by zero by ensuring an epsilon value.
        if crate::math::is_zero_approx(dir.x) {
            dir.x = 1e-10;
        }
        if crate::math::is_zero_approx(dir.y) {
            dir.y = 1e-10;
        }

        let t_x1 = (self.position.x - from.x) / dir.x;
        let t_x2 = (self.position.x + self.size.x - from.x) / dir.x;
        let t_y1 = (self.position.y - from.y) / dir.y;
        let t_y2 = (self.position.y + self.size.y - from.y) / dir.y;

        let t_min = t_x1.min(t_x2).max(t_y1.min(t_y2));
        let t_max = t_x1.max(t_x2).min(t_y1.max(t_y2));

        if t_max < 0.0 || t_min > t_max {
            return None;
        }
        Some(from + dir * if t_min >= 0.0 { t_min } else { t_max })
    }

    /// Slab-method segment intersection; `Some((position, normal))`
    /// carries both upstream out-params `r_pos`/`r_normal` (Godot
    /// `Rect2.intersects_segment`).
    pub fn intersects_segment(self, from: Vector2, to: Vector2) -> Option<(Vector2, Vector2)> {
        let mut min_t = 0.0f32;
        let mut max_t = 1.0f32;
        let mut axis = 0usize;
        let mut sign = 0.0f32;

        for i in 0..2 {
            let seg_from = from[i];
            let seg_to = to[i];
            let box_begin = self.position[i];
            let box_end = box_begin + self.size[i];
            let (cmin, cmax, csign);

            if seg_from < seg_to {
                if seg_from > box_end || seg_to < box_begin {
                    return None;
                }
                let length = seg_to - seg_from;
                cmin = if seg_from < box_begin {
                    (box_begin - seg_from) / length
                } else {
                    0.0
                };
                cmax = if seg_to > box_end {
                    (box_end - seg_from) / length
                } else {
                    1.0
                };
                csign = -1.0;
            } else {
                if seg_to > box_end || seg_from < box_begin {
                    return None;
                }
                let length = seg_to - seg_from;
                cmin = if seg_from > box_end {
                    (box_end - seg_from) / length
                } else {
                    0.0
                };
                cmax = if seg_to < box_begin {
                    (box_begin - seg_from) / length
                } else {
                    1.0
                };
                csign = 1.0;
            }

            if cmin > min_t {
                min_t = cmin;
                axis = i;
                sign = csign;
            }
            if cmax < max_t {
                max_t = cmax;
            }
            if max_t < min_t {
                return None;
            }
        }

        let rel = to - from;
        let mut normal = Vector2::ZERO;
        if axis == 0 {
            normal.x = sign;
        } else {
            normal.y = sign;
        }
        Some((from + rel * min_t, normal))
    }

    /// SAT test between this rectangle and `other` transformed by `xform`
    /// (Godot `Rect2.intersects_transformed`).
    pub fn intersects_transformed(self, xform: Transform2D, other: Self) -> bool {
        let xf_points = [
            xform.xform(other.position),
            xform.xform(Vector2::new(
                other.position.x + other.size.x,
                other.position.y,
            )),
            xform.xform(Vector2::new(
                other.position.x,
                other.position.y + other.size.y,
            )),
            xform.xform(Vector2::new(
                other.position.x + other.size.x,
                other.position.y + other.size.y,
            )),
        ];

        // Separation of the transformed corners from the base rect edges.
        if xf_points.iter().all(|p| p.y <= self.position.y) {
            return false;
        }
        let low_limit = self.position.y + self.size.y;
        if xf_points.iter().all(|p| p.y >= low_limit) {
            return false;
        }
        if xf_points.iter().all(|p| p.x <= self.position.x) {
            return false;
        }
        let low_limit = self.position.x + self.size.x;
        if xf_points.iter().all(|p| p.x >= low_limit) {
            return false;
        }

        // SAT on the transform's two axis columns.
        let base_points = [
            self.position,
            Vector2::new(self.position.x + self.size.x, self.position.y),
            Vector2::new(self.position.x, self.position.y + self.size.y),
            Vector2::new(self.position.x + self.size.x, self.position.y + self.size.y),
        ];
        for axis in [xform.columns[0], xform.columns[1]] {
            let mut maxa = axis.dot(base_points[0]);
            let mut mina = maxa;
            let mut maxb = axis.dot(xf_points[0]);
            let mut minb = maxb;
            for p in &base_points[1..] {
                let d = axis.dot(*p);
                maxa = maxa.max(d);
                mina = mina.min(d);
            }
            for p in &xf_points[1..] {
                let d = axis.dot(*p);
                maxb = maxb.max(d);
                minb = minb.min(d);
            }
            if mina > maxb || minb > maxa {
                return false;
            }
        }
        true
    }

    /// Intersection of this rectangle with `other` transformed by `xform`
    /// (Godot `Rect2.intersection_transformed`; an axis-aligned `xform`
    /// takes the fast path, otherwise Sutherland–Hodgman clipping).
    pub fn intersection_transformed(self, xform: Transform2D, other: Self) -> Self {
        // Axis-aligned shortcut (upstream condition on the off-diagonals).
        if (crate::math::is_zero_approx(xform.columns[0].y)
            && crate::math::is_zero_approx(xform.columns[1].x))
            || (crate::math::is_zero_approx(xform.columns[0].x)
                && crate::math::is_zero_approx(xform.columns[1].y))
        {
            return self.intersection(xform.xform_rect(other));
        }

        if !self.intersects_transformed(xform, other) {
            return Self::default();
        }

        let xf_points = [
            xform.xform(other.position),
            xform.xform(Vector2::new(
                other.position.x + other.size.x,
                other.position.y,
            )),
            xform.xform(Vector2::new(
                other.position.x + other.size.x,
                other.position.y + other.size.y,
            )),
            xform.xform(Vector2::new(
                other.position.x,
                other.position.y + other.size.y,
            )),
        ];

        // Sutherland–Hodgman: clip the transformed rect against the four
        // half-planes of `self`.
        let mut subject = [Vector2::ZERO; 8];
        subject[..4].copy_from_slice(&xf_points);
        let mut subject_count = 4usize;

        let min = self.position;
        let max = self.position + self.size;
        let mut intersected = Vector2::ZERO;

        for edge in 0..4 {
            let axis = edge % 2;
            let another_axis = 1 - axis;
            let is_min = edge < 2;
            intersected[axis] = if is_min { min[axis] } else { max[axis] };

            let mut output = [Vector2::ZERO; 8];
            let mut output_count = 0usize;

            let mut prev = subject[subject_count - 1];
            let mut prev_in_halfplane = if is_min {
                prev[axis] >= intersected[axis]
            } else {
                prev[axis] <= intersected[axis]
            };

            for &curr in &subject[..subject_count] {
                let curr_in_halfplane = if is_min {
                    curr[axis] >= intersected[axis]
                } else {
                    curr[axis] <= intersected[axis]
                };
                if prev_in_halfplane != curr_in_halfplane {
                    // Entering/exiting the half-plane.
                    let t = (intersected[axis] - prev[axis]) / (curr[axis] - prev[axis]);
                    intersected[another_axis] =
                        prev[another_axis] + (curr[another_axis] - prev[another_axis]) * t;
                    output[output_count] = intersected;
                    output_count += 1;
                }
                if curr_in_halfplane {
                    output[output_count] = curr;
                    output_count += 1;
                }
                prev = curr;
                prev_in_halfplane = curr_in_halfplane;
            }

            subject[..output_count].copy_from_slice(&output[..output_count]);
            subject_count = output_count;
            if subject_count == 0 {
                break;
            }
        }

        if subject_count > 0 {
            return Self::from_points(&subject[..subject_count]);
        }

        // Reverse containment test: `self` may be inside the transformed rect.
        let corners = [
            self.position,
            Vector2::new(max.x, min.y),
            max,
            Vector2::new(min.x, max.y),
        ];
        let mut inside_points = [Vector2::ZERO; 4];
        let mut inside_count = 0usize;
        for corner in corners {
            let mut has_pos = false;
            let mut has_neg = false;
            for idx in 0..4 {
                let next_idx = (idx + 1) % 4;
                let v0 = xf_points[next_idx] - xf_points[idx];
                let v1 = corner - xf_points[idx];
                let cross = v0.cross(v1);
                if cross > crate::math::CMP_EPSILON {
                    has_pos = true;
                }
                if cross < -crate::math::CMP_EPSILON {
                    has_neg = true;
                }
                if has_pos && has_neg {
                    break;
                }
            }
            if !(has_pos && has_neg) {
                inside_points[inside_count] = corner;
                inside_count += 1;
            }
        }

        if inside_count > 0 {
            Self::from_points(&inside_points[..inside_count])
        } else {
            Self::default()
        }
    }

    /// Bounding rectangle of `points` (Godot `Rect2.from_points`); an
    /// empty slice returns the default rect (silent `ERR_FAIL_COND_V`
    /// early-return; the null-pointer guard is unrepresentable in safe
    /// Rust).
    pub fn from_points(points: &[Vector2]) -> Self {
        if points.is_empty() {
            return Self::default();
        }
        let mut result = Self::new(points[0], Vector2::ZERO);
        let mut end = result.position;
        for p in &points[1..] {
            if p.x < result.position.x {
                result.position.x = p.x;
            } else if p.x > end.x {
                end.x = p.x;
            }
            if p.y < result.position.y {
                result.position.y = p.y;
            } else if p.y > end.y {
                end.y = p.y;
            }
        }
        result.size = end - result.position;
        result
    }

    /// Vertex of this rectangle most extreme along `direction` (Godot
    /// `Rect2.get_support`).
    pub fn get_support(self, direction: Vector2) -> Vector2 {
        let mut support = self.position;
        if direction.x > 0.0 {
            support.x += self.size.x;
        }
        if direction.y > 0.0 {
            support.y += self.size.y;
        }
        support
    }
}

/// Element access: `r[0]` = position, `r[1]` = size
/// (Godot `Rect2::operator[]`). Panics on invalid indices.
impl Index<usize> for Rect2 {
    type Output = Vector2;

    #[inline]
    fn index(&self, index: usize) -> &Vector2 {
        match index {
            0 => &self.position,
            1 => &self.size,
            _ => panic!("Rect2 index out of bounds: {index}"),
        }
    }
}

/// Widening conversion from `Rect2i` (Godot `Rect2(Rect2i)`).
impl From<Rect2i> for Rect2 {
    #[inline]
    fn from(r: Rect2i) -> Self {
        Self::new(r.position.into(), r.size.into())
    }
}

/// 2D integer rectangle (Godot `Rect2i`): position + size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect2i {
    /// Position of the corner (negative `size` extends the other way).
    pub position: Vector2i,
    /// Rectangle size; negative components allowed (Godot semantics).
    pub size: Vector2i,
}

impl Rect2i {
    /// Creates a rectangle from `position` and `size`.
    #[inline]
    pub const fn new(position: Vector2i, size: Vector2i) -> Self {
        Self { position, size }
    }

    /// Creates a rectangle from `x`, `y`, `width`, and `height`.
    #[inline]
    pub const fn from_xywh(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self {
            position: Vector2i::new(x, y),
            size: Vector2i::new(w, h),
        }
    }

    /// Returns the rectangle with non-negative size (Godot `Rect2i.abs`).
    #[inline]
    pub fn abs(self) -> Self {
        let mut r = self;
        if r.size.x < 0 {
            r.position.x += r.size.x;
            r.size.x = -r.size.x;
        }
        if r.size.y < 0 {
            r.position.y += r.size.y;
            r.size.y = -r.size.y;
        }
        r
    }

    /// Returns the center of the rectangle (integer division toward zero,
    /// matching Godot `Rect2i.get_center`).
    #[inline]
    pub fn get_center(self) -> Vector2i {
        self.position + self.size / 2
    }

    /// Returns the ending corner (`position + size`).
    #[inline]
    pub fn get_end(self) -> Vector2i {
        self.position + self.size
    }

    /// Resizes the rectangle so that the ending corner is `end`
    /// (Godot `Rect2i.set_end`).
    #[inline]
    pub fn set_end(self, end: Vector2i) -> Self {
        Self {
            position: self.position,
            size: end - self.position,
        }
    }

    /// Returns the rectangle area (`size.x * size.y`, signed — matches
    /// Godot's raw product).
    #[inline]
    pub fn get_area(self) -> i32 {
        self.size.x * self.size.y
    }

    /// Returns `true` if `point` is inside the rectangle: half-open
    /// `[min, max)` per axis on the abs-normalized rectangle.
    #[inline]
    pub fn has_point(self, point: Vector2i) -> bool {
        if point.x < self.position.x {
            return false;
        }
        if point.y < self.position.y {
            return false;
        }
        if point.x >= self.position.x + self.size.x {
            return false;
        }
        if point.y >= self.position.y + self.size.y {
            return false;
        }
        true
    }

    /// Returns `true` if this rectangle and `other` overlap with positive
    /// area (edge-touching is **not** an intersection; empty rectangles
    /// never intersect — matches Godot `Rect2i.intersects`).
    #[inline]
    pub fn intersects(self, other: Self) -> bool {
        if self.position.x >= other.position.x + other.size.x {
            return false;
        }
        if self.position.x + self.size.x <= other.position.x {
            return false;
        }
        if self.position.y >= other.position.y + other.size.y {
            return false;
        }
        if self.position.y + self.size.y <= other.position.y {
            return false;
        }
        true
    }

    /// Returns `true` if `other` is fully inside this rectangle
    /// (Godot `Rect2i.encloses`).
    #[inline]
    pub fn encloses(self, other: Self) -> bool {
        (other.position.x >= self.position.x)
            && (other.position.y >= self.position.y)
            && (other.position.x + other.size.x <= self.position.x + self.size.x)
            && (other.position.y + other.size.y <= self.position.y + self.size.y)
    }

    /// Returns the overlapping region, or the default rect if the
    /// rectangles do not intersect (Godot `Rect2i.intersection`).
    #[inline]
    pub fn intersection(self, other: Self) -> Self {
        if !self.intersects(other) {
            return Self::default();
        }
        let mut new_rect = other;
        new_rect.position = other.position.max(self.position);
        let other_end = other.position + other.size;
        let end = self.position + self.size;
        new_rect.size = other_end.min(end) - new_rect.position;
        new_rect
    }

    /// Returns the smallest rectangle containing both rectangles
    /// (Godot `Rect2i.merge`).
    #[inline]
    pub fn merge(self, other: Self) -> Self {
        let min = self.position.min(other.position);
        let max = (self.position + self.size).max(other.position + other.size);
        Self::new(min, max - min)
    }

    /// Returns a copy grown by `amount` on all sides
    /// (Godot `Rect2i.grow`).
    #[inline]
    pub fn grow(self, amount: i32) -> Self {
        Self::new(
            self.position - Vector2i::new(amount, amount),
            self.size + Vector2i::new(amount * 2, amount * 2),
        )
    }

    /// Returns a copy grown by distinct per-side amounts
    /// (Godot `Rect2i.grow_individual`).
    #[inline]
    pub fn grow_individual(self, left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self::new(
            self.position - Vector2i::new(left, top),
            self.size + Vector2i::new(left + right, top + bottom),
        )
    }

    /// Returns a copy grown to include `point` (Godot `Rect2i.expand`).
    #[inline]
    pub fn expand(self, point: Vector2i) -> Self {
        let mut r = self;
        r.expand_to(point);
        r
    }

    /// Grows this rectangle in place to include `point` (Godot
    /// `Rect2i.expand_to`).
    pub fn expand_to(&mut self, point: Vector2i) {
        let begin = self.position;
        let end = self.position + self.size;
        let begin = Vector2i::new(begin.x.min(point.x), begin.y.min(point.y));
        let end = Vector2i::new(end.x.max(point.x), end.y.max(point.y));
        self.position = begin;
        self.size = end - begin;
    }

    /// Returns a copy grown by `amount` on the given `side` (Godot
    /// `Rect2i.grow_side`).
    #[inline]
    pub fn grow_side(self, side: Side, amount: i32) -> Self {
        self.grow_individual(
            if side == Side::Left { amount } else { 0 },
            if side == Side::Top { amount } else { 0 },
            if side == Side::Right { amount } else { 0 },
            if side == Side::Bottom { amount } else { 0 },
        )
    }

    /// Sets the position in place (Godot `Rect2i.set_position`).
    #[inline]
    pub fn set_position(&mut self, position: Vector2i) {
        self.position = position;
    }

    /// Sets the size in place (Godot `Rect2i.set_size`).
    #[inline]
    pub fn set_size(&mut self, size: Vector2i) {
        self.size = size;
    }

    /// `true` when both size components are positive (Godot
    /// `Rect2i.has_area`).
    #[inline]
    pub fn has_area(self) -> bool {
        self.size.x > 0 && self.size.y > 0
    }
}

/// Element access: `r[0]` = position, `r[1]` = size
/// (Godot `Rect2i::operator[]`). Panics on invalid indices.
impl Index<usize> for Rect2i {
    type Output = Vector2i;

    #[inline]
    fn index(&self, index: usize) -> &Vector2i {
        match index {
            0 => &self.position,
            1 => &self.size,
            _ => panic!("Rect2i index out of bounds: {index}"),
        }
    }
}

/// Truncating conversion from `Rect2` (Godot `Rect2i(Rect2)`), matching
/// C++ `float → int32` truncation toward zero; saturating for out-of-range
/// inputs (documented divergence, see crate docs).
impl From<Rect2> for Rect2i {
    #[inline]
    fn from(r: Rect2) -> Self {
        Self::new(r.position.into(), r.size.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f32 = 1e-6;

    fn assert_v2_approx(actual: Vector2, expected: Vector2) {
        assert!((actual.x - expected.x).abs() <= EPS, "{actual:?}");
        assert!((actual.y - expected.y).abs() <= EPS, "{actual:?}");
    }

    #[test]
    fn constructors_and_center_area() {
        let r = Rect2::new(Vector2::new(1.0, 2.0), Vector2::new(3.0, 4.0));
        assert_eq!(r.position, Vector2::new(1.0, 2.0));
        assert_eq!(r.size, Vector2::new(3.0, 4.0));
        assert_eq!(Rect2::from_xywh(1.0, 2.0, 3.0, 4.0), r);
        assert_v2_approx(r.get_center(), Vector2::new(2.5, 4.0));
        assert_v2_approx(r.get_end(), Vector2::new(4.0, 6.0));
        assert_f32_eq(r.get_area(), 12.0);
        let e = r.set_end(Vector2::new(10.0, 10.0));
        assert_eq!(e.size, Vector2::new(9.0, 8.0));
    }

    fn assert_f32_eq(actual: f32, expected: f32) {
        assert!((actual - expected).abs() <= EPS, "{actual} != {expected}");
    }

    #[test]
    fn has_point_half_open() {
        let r = Rect2::new(Vector2::new(0.0, 0.0), Vector2::new(10.0, 10.0));
        assert!(r.has_point(Vector2::new(0.0, 0.0))); // min corner in
        assert!(r.has_point(Vector2::new(9.999, 5.0)));
        assert!(!r.has_point(Vector2::new(10.0, 5.0))); // max edge out
        assert!(!r.has_point(Vector2::new(-0.1, 5.0)));
        // Negative size: raw has_point does NOT normalize (upstream
        // checks against position/position+size as stored).
        let n = Rect2::new(Vector2::new(10.0, 10.0), Vector2::new(-10.0, -10.0));
        assert!(!n.has_point(Vector2::new(5.0, 5.0)));
        assert_eq!(n.abs(), r);
    }

    #[test]
    fn intersects_strict_and_empty() {
        let a = Rect2::new(Vector2::ZERO, Vector2::new(10.0, 10.0));
        let overlap = Rect2::new(Vector2::new(5.0, 5.0), Vector2::new(10.0, 10.0));
        let touching = Rect2::new(Vector2::new(10.0, 0.0), Vector2::new(5.0, 5.0));
        let empty = Rect2::new(Vector2::new(1.0, 1.0), Vector2::ZERO);
        assert!(a.intersects(overlap, false));
        assert!(overlap.intersects(a, false));
        assert!(!a.intersects(touching, false)); // edge-touching is NOT intersection
        assert!(a.intersects(touching, true)); // ...but counts with include_borders

        // Upstream has no empty-size guard: a degenerate rect *inside* `a`
        // is not separated from it (regression: the invented `size > 0`
        // guards are gone).
        assert!(a.intersects(empty, false));
        assert!(empty.intersects(a, false));
        assert!(a.intersects(a, false));
        // Empty rect far outside is separated.
        let far = Rect2::new(Vector2::new(50.0, 50.0), Vector2::ZERO);
        assert!(!a.intersects(far, false));
    }

    #[test]
    fn intersection_merge_encloses() {
        let a = Rect2::new(Vector2::ZERO, Vector2::new(10.0, 10.0));
        let b = Rect2::new(Vector2::new(5.0, 5.0), Vector2::new(10.0, 10.0));
        let i = a.intersection(b);
        assert_eq!(
            i,
            Rect2::new(Vector2::new(5.0, 5.0), Vector2::new(5.0, 5.0))
        );
        let far = Rect2::new(Vector2::new(100.0, 100.0), Vector2::new(1.0, 1.0));
        assert_eq!(a.intersection(far), Rect2::default());
        let m = a.merge(b);
        assert_eq!(m, Rect2::new(Vector2::ZERO, Vector2::new(15.0, 15.0)));
        assert!(a.encloses(Rect2::new(Vector2::new(1.0, 1.0), Vector2::new(2.0, 2.0))));
        assert!(!a.encloses(b));
        assert!(a.encloses(a));
    }

    #[test]
    fn grow_expand_snapped_circle() {
        let r = Rect2::new(Vector2::new(10.0, 10.0), Vector2::new(10.0, 10.0));
        let g = r.grow(5.0);
        assert_eq!(
            g,
            Rect2::new(Vector2::new(5.0, 5.0), Vector2::new(20.0, 20.0))
        );
        let gi = r.grow_individual(1.0, 2.0, 3.0, 4.0);
        assert_eq!(
            gi,
            Rect2::new(Vector2::new(9.0, 8.0), Vector2::new(14.0, 16.0))
        );
        let e = r.expand(Vector2::new(0.0, 30.0));
        assert_eq!(
            e,
            Rect2::new(Vector2::new(0.0, 10.0), Vector2::new(20.0, 20.0))
        );
    }

    #[test]
    fn indexing_and_conversions() {
        let r = Rect2::new(Vector2::new(1.0, 2.0), Vector2::new(3.0, 4.0));
        assert_eq!(r[0], r.position);
        assert_eq!(r[1], r.size);
        let result = std::panic::catch_unwind(|| r[2]);
        assert!(result.is_err());
        let ri = Rect2i::from(r);
        assert_eq!(ri, Rect2i::new(Vector2i::new(1, 2), Vector2i::new(3, 4)));
        assert_eq!(Rect2::from(ri), r);
        // Truncating conversion.
        let frac = Rect2::new(Vector2::new(1.9, -1.9), Vector2::new(0.5, 2.9));
        assert_eq!(
            Rect2i::from(frac),
            Rect2i::new(Vector2i::new(1, -1), Vector2i::new(0, 2))
        );
    }

    #[test]
    fn rect2i_basics() {
        let r = Rect2i::from_xywh(0, 0, 10, 10);
        assert_eq!(r.get_center(), Vector2i::new(5, 5));
        assert_eq!(r.get_end(), Vector2i::new(10, 10));
        assert_eq!(r.get_area(), 100);
        assert!(r.has_point(Vector2i::new(0, 0)));
        assert!(!r.has_point(Vector2i::new(10, 5)));
        let other = Rect2i::new(Vector2i::new(5, 5), Vector2i::new(10, 10));
        assert!(r.intersects(other));
        let touch = Rect2i::new(Vector2i::new(10, 0), Vector2i::new(5, 5));
        assert!(!r.intersects(touch));
        assert_eq!(
            r.intersection(other),
            Rect2i::new(Vector2i::new(5, 5), Vector2i::new(5, 5))
        );
        assert_eq!(
            r.merge(other),
            Rect2i::new(Vector2i::ZERO, Vector2i::new(15, 15))
        );
        assert!(r.encloses(Rect2i::new(Vector2i::new(1, 1), Vector2i::new(2, 2))));
        assert!(!r.encloses(other));
        assert_eq!(
            r.grow(2),
            Rect2i::new(Vector2i::new(-2, -2), Vector2i::new(14, 14))
        );
        let gi = r.grow_individual(1, 2, 3, 4);
        assert_eq!(
            gi,
            Rect2i::new(Vector2i::new(-1, -2), Vector2i::new(14, 16))
        );
        let e = r.expand(Vector2i::new(-5, 50));
        assert_eq!(e, Rect2i::new(Vector2i::new(-5, 0), Vector2i::new(15, 50)));
        // Negative size: raw has_point does NOT normalize (upstream).
        let n = Rect2i::new(Vector2i::new(10, 10), Vector2i::new(-10, -10));
        assert_eq!(n.abs(), r);
        assert!(!n.has_point(Vector2i::new(5, 5)));
        assert_eq!(r.set_end(Vector2i::new(20, 20)).size, Vector2i::new(20, 20));
    }

    #[test]
    fn rect2i_indexing() {
        let r = Rect2i::from_xywh(1, 2, 3, 4);
        assert_eq!(r[0], r.position);
        assert_eq!(r[1], r.size);
        let result = std::panic::catch_unwind(|| r[3]);
        assert!(result.is_err());
    }

    #[test]
    fn distance_has_area_round_and_setters() {
        let r = Rect2::new(Vector2::new(0.0, 0.0), Vector2::new(10.0, 10.0));
        assert_eq!(r.distance_to(Vector2::new(5.0, 5.0)), 0.0);
        assert_eq!(r.distance_to(Vector2::new(15.0, 5.0)), 5.0);
        // Per-axis minimum gap (NOT euclidean): corner (15, 20) -> 5.
        assert_eq!(r.distance_to(Vector2::new(15.0, 20.0)), 5.0);
        assert_eq!(r.distance_to(Vector2::new(-4.0, 5.0)), 4.0);
        assert!(r.has_area());
        assert!(!Rect2::new(Vector2::ZERO, Vector2::new(0.0, 5.0)).has_area());
        let rr = Rect2::new(Vector2::new(1.4, -1.6), Vector2::new(3.4, 2.5)).round();
        assert_eq!(
            rr,
            Rect2::new(Vector2::new(1.0, -2.0), Vector2::new(3.0, 3.0))
        );
        let mut setter = Rect2::default();
        setter.set_position(Vector2::new(1.0, 2.0));
        setter.set_size(Vector2::new(3.0, 4.0));
        assert_eq!(
            setter,
            Rect2::new(Vector2::new(1.0, 2.0), Vector2::new(3.0, 4.0))
        );
        assert!(r.is_equal_approx(Rect2::new(
            Vector2::new(1e-7, 0.0),
            Vector2::new(10.0, 10.0)
        )));
        assert!(!r.is_same(Rect2::new(
            Vector2::new(1e-7, 0.0),
            Vector2::new(10.0, 10.0)
        )));
        assert!(r.is_finite());
        assert!(!Rect2::new(Vector2::new(f32::INFINITY, 0.0), Vector2::ONE).is_finite());
    }

    #[test]
    fn grow_side_expand_to_support_from_points() {
        let r = Rect2::new(Vector2::new(10.0, 10.0), Vector2::new(10.0, 10.0));
        assert_eq!(
            r.grow_side(Side::Left, 5.0),
            Rect2::new(Vector2::new(5.0, 10.0), Vector2::new(15.0, 10.0))
        );
        assert_eq!(
            r.grow_side(Side::Top, 5.0),
            Rect2::new(Vector2::new(10.0, 5.0), Vector2::new(10.0, 15.0))
        );
        assert_eq!(
            r.grow_side(Side::Bottom, 2.0),
            Rect2::new(Vector2::new(10.0, 10.0), Vector2::new(10.0, 12.0))
        );
        let mut g = r;
        g.grow_by(1.0);
        assert_eq!(
            g,
            Rect2::new(Vector2::new(9.0, 9.0), Vector2::new(12.0, 12.0))
        );
        let mut e = r;
        e.expand_to(Vector2::new(0.0, 30.0));
        assert_eq!(
            e,
            Rect2::new(Vector2::new(0.0, 10.0), Vector2::new(20.0, 20.0))
        );
        assert_eq!(
            r.get_support(Vector2::new(1.0, 0.0)),
            Vector2::new(20.0, 10.0)
        );
        assert_eq!(
            r.get_support(Vector2::new(-1.0, -1.0)),
            Vector2::new(10.0, 10.0)
        );
        let bp = Rect2::from_points(&[
            Vector2::new(5.0, 1.0),
            Vector2::new(-2.0, 4.0),
            Vector2::new(3.0, -5.0),
        ]);
        assert_eq!(
            bp,
            Rect2::new(Vector2::new(-2.0, -5.0), Vector2::new(7.0, 9.0))
        );
        assert_eq!(Rect2::from_points(&[]), Rect2::default());
    }

    #[test]
    fn ray_segment_and_transformed() {
        let r = Rect2::new(Vector2::new(0.0, 0.0), Vector2::new(10.0, 10.0));
        // Ray from the left hits the left edge exactly.
        assert_eq!(
            r.intersects_ray(Vector2::new(-5.0, 5.0), Vector2::new(1.0, 0.0)),
            Some(Vector2::new(0.0, 5.0))
        );
        // Ray pointing away from the box: no hit.
        assert_eq!(
            r.intersects_ray(Vector2::new(-5.0, 5.0), Vector2::new(-1.0, 0.0)),
            None
        );
        // Ray starting inside exits at the far edge.
        assert_eq!(
            r.intersects_ray(Vector2::new(5.0, 5.0), Vector2::new(1.0, 0.0)),
            Some(Vector2::new(10.0, 5.0))
        );
        // Segment crossing the box: entry point + entry-face normal.
        let (pos, normal) = r
            .intersects_segment(Vector2::new(-5.0, 5.0), Vector2::new(15.0, 5.0))
            .expect("segment crosses");
        assert_eq!(pos, Vector2::new(0.0, 5.0));
        assert_eq!(normal, Vector2::new(-1.0, 0.0));
        // Segment passing above the box: no hit.
        assert!(r
            .intersects_segment(Vector2::new(-5.0, 50.0), Vector2::new(15.0, 50.0))
            .is_none());
        // Transformed SAT: identity behaves like plain intersects; a far
        // translation misses.
        let id = Transform2D::IDENTITY;
        assert!(r.intersects_transformed(
            id,
            Rect2::new(Vector2::new(5.0, 5.0), Vector2::new(10.0, 10.0))
        ));
        let far_xf = Transform2D::from_axes(
            Vector2::new(1.0, 0.0),
            Vector2::new(0.0, 1.0),
            Vector2::new(100.0, 100.0),
        );
        assert!(
            !r.intersects_transformed(far_xf, Rect2::new(Vector2::ZERO, Vector2::new(10.0, 10.0)))
        );
        // Axis-aligned fast path equals plain intersection.
        let other = Rect2::new(Vector2::new(5.0, 5.0), Vector2::new(10.0, 10.0));
        assert_eq!(r.intersection_transformed(id, other), r.intersection(other));
        // Rotated transform takes the Sutherland-Hodgman path; the clipped
        // quarter-diamond has positive area.
        let rot = Transform2D::from_rotation(core::f32::consts::FRAC_PI_4);
        let inter = r.intersection_transformed(
            rot,
            Rect2::new(Vector2::new(-5.0, -5.0), Vector2::new(10.0, 10.0)),
        );
        assert!(inter.has_area());
    }

    #[test]
    fn rect2i_parity_additions() {
        let mut r = Rect2i::from_xywh(0, 0, 10, 10);
        assert!(r.has_area());
        r.set_position(Vector2i::new(1, 2));
        r.set_size(Vector2i::new(3, 4));
        assert_eq!(r, Rect2i::new(Vector2i::new(1, 2), Vector2i::new(3, 4)));
        assert!(!Rect2i::new(Vector2i::ZERO, Vector2i::new(0, 5)).has_area());
        let g = Rect2i::from_xywh(0, 0, 10, 10).grow_side(Side::Left, 3);
        assert_eq!(
            g,
            Rect2i::new(Vector2i::new(-3, 0), Vector2i::new(13, 10))
        );
        let mut e = Rect2i::from_xywh(5, 5, 5, 5);
        e.expand_to(Vector2i::new(0, 9));
        assert_eq!(
            e,
            Rect2i::new(Vector2i::new(0, 5), Vector2i::new(10, 5))
        );
        // Upstream has no empty-size guard: degenerate rect inside -> true.
        let a = Rect2i::from_xywh(0, 0, 10, 10);
        let empty = Rect2i::new(Vector2i::new(1, 1), Vector2i::ZERO);
        assert!(a.intersects(empty));
    }
}
