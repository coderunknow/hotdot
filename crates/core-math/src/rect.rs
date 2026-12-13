//! `Rect2` / `Rect2i` — port of Godot `core/math/rect2.h`.
//!
//! Edge semantics (Godot-compatible): `intersects` requires **strict** area
//! overlap (edge-touching does not count); `has_point` is half-open
//! `[min, max)` per axis. Negative sizes are normalized where Godot does
//! (`abs()`, `grow`, circle tests); exact negative-size edge behavior is
//! pending differential validation (see `docs/rust-port/04-port-matrix.md`
//! row 3).
use crate::vector2::{Vector2, Vector2i};
use core::ops::Index;

/// 2D rectangle (Godot `Rect2`): position (top-left) + size.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect2 {
    /// Position of the corner (negative `size` extends the other way).
    pub position: Vector2,
    /// Rectangle size; negative components allowed (Godot semantics).
    pub size: Vector2,
}

impl Rect2 {
    /// All-zero rectangle.
    pub const ZERO: Self = Self {
        position: Vector2::ZERO,
        size: Vector2::ZERO,
    };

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
    /// `[min, max)` per axis on the abs-normalized rectangle.
    #[inline]
    pub fn has_point(self, point: Vector2) -> bool {
        let r = self.abs();
        point.x >= r.position.x
            && point.x < r.position.x + r.size.x
            && point.y >= r.position.y
            && point.y < r.position.y + r.size.y
    }

    /// Returns `true` if this rectangle and `other` overlap with positive
    /// area (edge-touching is **not** an intersection; empty rectangles
    /// never intersect — matches Godot `Rect2.intersects`).
    #[inline]
    pub fn intersects(self, other: Self) -> bool {
        let a = self.abs();
        let b = other.abs();
        a.size.x > 0.0
            && a.size.y > 0.0
            && b.size.x > 0.0
            && b.size.y > 0.0
            && a.position.x < b.position.x + b.size.x
            && a.position.x + a.size.x > b.position.x
            && a.position.y < b.position.y + b.size.y
            && a.position.y + a.size.y > b.position.y
    }

    /// Returns `true` if `other` is fully inside this rectangle
    /// (Godot `Rect2.encloses`).
    #[inline]
    pub fn encloses(self, other: Self) -> bool {
        let a = self.abs();
        let b = other.abs();
        b.position.x >= a.position.x
            && b.position.y >= a.position.y
            && b.position.x + b.size.x <= a.position.x + a.size.x
            && b.position.y + b.size.y <= a.position.y + a.size.y
    }

    /// Returns the overlapping region, or `Rect2::ZERO` if the rectangles
    /// do not intersect (Godot `Rect2.intersection`).
    #[inline]
    pub fn intersection(self, other: Self) -> Self {
        if !self.intersects(other) {
            return Self::ZERO;
        }
        let a = self.abs();
        let b = other.abs();
        let min = a.position.max(b.position);
        let max = (a.position + a.size).min(b.position + b.size);
        Self::new(min, max - min)
    }

    /// Returns the smallest rectangle containing both rectangles
    /// (Godot `Rect2.merge`).
    #[inline]
    pub fn merge(self, other: Self) -> Self {
        let min = self.position.min(other.position);
        let max = (self.position + self.size).max(other.position + other.size);
        Self::new(min, max - min)
    }

    /// Returns `true` if this rectangle and the circle at `center` with
    /// radius `radius` overlap (Godot `Rect2.intersects_circle`).
    #[inline]
    pub fn intersects_circle(self, center: Vector2, radius: f32) -> bool {
        let r = self.abs();
        let closest = Vector2::new(
            center.x.clamp(r.position.x, r.position.x + r.size.x),
            center.y.clamp(r.position.y, r.position.y + r.size.y),
        );
        center.distance_squared_to(closest) <= radius * radius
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
        let r = self.abs();
        let min = r.position.min(point);
        let max = (r.position + r.size).max(point);
        Self::new(min, max - min)
    }

    /// Returns a copy with position and size snapped to `step` per
    /// component (Godot `Rect2.snapped`).
    #[inline]
    pub fn snapped(self, step: f32) -> Self {
        Self::new(self.position.snapped(step), self.size.snapped(step))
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
    /// All-zero rectangle.
    pub const ZERO: Self = Self {
        position: Vector2i::ZERO,
        size: Vector2i::ZERO,
    };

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
        let r = self.abs();
        point.x >= r.position.x
            && point.x < r.position.x + r.size.x
            && point.y >= r.position.y
            && point.y < r.position.y + r.size.y
    }

    /// Returns `true` if this rectangle and `other` overlap with positive
    /// area (edge-touching is **not** an intersection; empty rectangles
    /// never intersect — matches Godot `Rect2i.intersects`).
    #[inline]
    pub fn intersects(self, other: Self) -> bool {
        let a = self.abs();
        let b = other.abs();
        a.size.x > 0
            && a.size.y > 0
            && b.size.x > 0
            && b.size.y > 0
            && a.position.x < b.position.x + b.size.x
            && a.position.x + a.size.x > b.position.x
            && a.position.y < b.position.y + b.size.y
            && a.position.y + a.size.y > b.position.y
    }

    /// Returns `true` if `other` is fully inside this rectangle
    /// (Godot `Rect2i.encloses`).
    #[inline]
    pub fn encloses(self, other: Self) -> bool {
        let a = self.abs();
        let b = other.abs();
        b.position.x >= a.position.x
            && b.position.y >= a.position.y
            && b.position.x + b.size.x <= a.position.x + a.size.x
            && b.position.y + b.size.y <= a.position.y + a.size.y
    }

    /// Returns the overlapping region, or `Rect2i::ZERO` if the rectangles
    /// do not intersect (Godot `Rect2i.intersection`).
    #[inline]
    pub fn intersection(self, other: Self) -> Self {
        if !self.intersects(other) {
            return Self::ZERO;
        }
        let a = self.abs();
        let b = other.abs();
        let min = a.position.max(b.position);
        let max = (a.position + a.size).min(b.position + b.size);
        Self::new(min, max - min)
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
        let r = self.abs();
        let min = r.position.min(point);
        let max = (r.position + r.size).max(point);
        Self::new(min, max - min)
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
        assert_eq!(Rect2::ZERO, Rect2::default());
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
        // Negative size normalizes to the same box.
        let n = Rect2::new(Vector2::new(10.0, 10.0), Vector2::new(-10.0, -10.0));
        assert!(n.has_point(Vector2::new(5.0, 5.0)));
        assert_eq!(n.abs(), r);
    }

    #[test]
    fn intersects_strict_and_empty() {
        let a = Rect2::new(Vector2::ZERO, Vector2::new(10.0, 10.0));
        let overlap = Rect2::new(Vector2::new(5.0, 5.0), Vector2::new(10.0, 10.0));
        let touching = Rect2::new(Vector2::new(10.0, 0.0), Vector2::new(5.0, 5.0));
        let empty = Rect2::new(Vector2::new(1.0, 1.0), Vector2::ZERO);
        assert!(a.intersects(overlap));
        assert!(overlap.intersects(a));
        assert!(!a.intersects(touching)); // edge-touching is NOT intersection
        assert!(!a.intersects(empty));
        assert!(!empty.intersects(a));
        assert!(a.intersects(a));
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
        assert_eq!(a.intersection(far), Rect2::ZERO);
        let m = a.merge(b);
        assert_eq!(m, Rect2::new(Vector2::ZERO, Vector2::new(15.0, 15.0)));
        assert!(
            a.encloses(Rect2::new(Vector2::new(1.0, 1.0), Vector2::new(2.0, 2.0)))
        );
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
            Rect2::new(Vector2::new(0.0, 10.0), Vector2::new(20.0, 30.0))
        );
        let s = Rect2::new(Vector2::new(1.4, -1.6), Vector2::new(3.0, 3.0)).snapped(1.0);
        assert_eq!(
            s,
            Rect2::new(Vector2::new(1.0, -2.0), Vector2::new(3.0, 3.0))
        );
        // Circle: center outside, within radius of the edge.
        assert!(r.intersects_circle(Vector2::new(8.0, 15.0), 3.0));
        assert!(!r.intersects_circle(Vector2::new(8.0, 15.0), 1.0));
        assert!(r.intersects_circle(Vector2::new(15.0, 15.0), 100.0));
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
        assert_eq!(Rect2i::ZERO, Rect2i::default());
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
        assert!(
            r.encloses(Rect2i::new(Vector2i::new(1, 1), Vector2i::new(2, 2)))
        );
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
        assert_eq!(
            e,
            Rect2i::new(Vector2i::new(-5, 0), Vector2i::new(15, 50))
        );
        // Negative size normalizes.
        let n = Rect2i::new(Vector2i::new(10, 10), Vector2i::new(-10, -10));
        assert_eq!(n.abs(), r);
        assert!(n.has_point(Vector2i::new(5, 5)));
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
}
