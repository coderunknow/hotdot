//! Godot `Geometry2D` port (upstream `core/math/geometry_2d.h` inline bodies).
//!
//! Clipper-dependent operations (`merge_polygons`, `clip_polygons`,
//! `intersect_polygons`, `exclude_polygons`, `clip_polyline_with_polygon`,
//! `intersect_polyline_with_polygon`, `offset_polygon`, `offset_polyline`,
//! `decompose_*`, `merge_many_polygons`) are deferred: clipper2 is
//! unavailable as a Rust crate on this network. `make_atlas` /
//! `partial_pack_rects` are editor packing helpers, and pointer-based
//! segment overloads are deprecated upstream.
//!
//! Mirrors the upstream `Geometry2D` class as an inherent-namespace struct so
//! its `Vector2` helpers can share names with the free `geometry3d` fns.
use crate::delaunay_2d::Delaunay2D;
use crate::math::CMP_EPSILON;
use crate::rect::Rect2;
use crate::triangulate::Triangulate;
use crate::vector2::{Vector2, Vector2i};

/// Namespaced `Geometry2D` helpers (upstream class parity).
pub struct Geometry2D;

impl Geometry2D {
    /// Closest points between segments; returns `(distance, c1, c2)`.
    /// Handles point-degenerate segments and parallel segments (arbitrary
    /// param `s = 0`), matching upstream.
    pub fn get_closest_points_between_segments(
        p_p1: Vector2,
        p_q1: Vector2,
        p_p2: Vector2,
        p_q2: Vector2,
    ) -> (f32, Vector2, Vector2) {
        let d1 = p_q1 - p_p1;
        let d2 = p_q2 - p_p2;
        let r = p_p1 - p_p2;
        let a = d1.dot(d1);
        let e = d2.dot(d2);
        let f = d2.dot(r);
        if a <= CMP_EPSILON && e <= CMP_EPSILON {
            let dist = (p_p1 - p_p2).length_squared().sqrt();
            return (dist, p_p1, p_p2);
        }
        let mut s;
        let mut t;
        if a <= CMP_EPSILON {
            // First segment degenerates into a point: s = 0, t = f / e.
            s = 0.0;
            t = (f / e).clamp(0.0, 1.0);
        } else {
            let c = d1.dot(r);
            if e <= CMP_EPSILON {
                // Second segment degenerates into a point: t = 0, s = -c / a.
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else {
                let b = d1.dot(d2);
                let denom = a * e - b * b;
                // Parallel segments (denom == 0): pick the arbitrary s = 0.
                s = if denom != 0.0 {
                    ((b * f - c * e) / denom).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                t = (b * s + f) / e;
                if t < 0.0 {
                    t = 0.0;
                    s = (-c / a).clamp(0.0, 1.0);
                } else if t > 1.0 {
                    t = 1.0;
                    s = ((b - c) / a).clamp(0.0, 1.0);
                }
            }
        }
        let c1 = p_p1 + d1 * s;
        let c2 = p_p2 + d2 * t;
        ((c1 - c2).length_squared().sqrt(), c1, c2)
    }

    /// Closest point on segment `[a, b]` (endpoints clamp the result).
    pub fn get_closest_point_to_segment(point: Vector2, a: Vector2, b: Vector2) -> Vector2 {
        let p = point - a;
        let n = b - a;
        let l2 = n.length_squared();
        if l2 < 1e-20 {
            return a;
        }
        let d = n.dot(p) / l2;
        if d <= 0.0 {
            a
        } else if d >= 1.0 {
            b
        } else {
            a + n * d
        }
    }

    /// Distance from `point` to segment `[a, b]`.
    pub fn get_distance_to_segment(point: Vector2, a: Vector2, b: Vector2) -> f32 {
        point.distance_to(Self::get_closest_point_to_segment(point, a, b))
    }

    /// Point-in-triangle test by consistent cross-product orientation
    /// (a boundary point with a zero cross product is excluded unless the
    /// other two orientations agree).
    pub fn is_point_in_triangle(point: Vector2, a: Vector2, b: Vector2, c: Vector2) -> bool {
        let an = a - point;
        let bn = b - point;
        let cn = c - point;
        let orientation = an.cross(bn) > 0.0;
        if (bn.cross(cn) > 0.0) != orientation {
            return false;
        }
        (cn.cross(an) > 0.0) == orientation
    }

    /// Closest point on the *line* through `[a, b]` (no endpoint clamping).
    pub fn get_closest_point_to_segment_uncapped(
        point: Vector2,
        a: Vector2,
        b: Vector2,
    ) -> Vector2 {
        let p = point - a;
        let n = b - a;
        let l2 = n.length_squared();
        if l2 < 1e-20 {
            return a;
        }
        let d = n.dot(p) / l2;
        a + n * d
    }

    /// Intersection of two lines (point + direction); `None` when parallel.
    pub fn line_intersects_line(
        from_a: Vector2,
        dir_a: Vector2,
        from_b: Vector2,
        dir_b: Vector2,
    ) -> Option<Vector2> {
        let denom = dir_b.y * dir_a.x - dir_b.x * dir_a.y;
        if denom.abs() < CMP_EPSILON {
            return None;
        }
        let v = from_a - from_b;
        let t = (dir_b.x * v.y - dir_b.y * v.x) / denom;
        Some(from_a + dir_a * t)
    }

    /// Intersection point of two segments; `None` for no intersection,
    /// parallel, or collinear overlap (upstream behavior).
    pub fn segment_intersects_segment(
        from_a: Vector2,
        to_a: Vector2,
        from_b: Vector2,
        to_b: Vector2,
    ) -> Option<Vector2> {
        let b = to_a - from_a;
        let ab_len = b.dot(b);
        if ab_len <= 0.0 {
            return None;
        }
        let bn = b / ab_len;
        let mut c = from_b - from_a;
        let mut d = to_b - from_a;
        c = Vector2::new(c.x * bn.x + c.y * bn.y, c.y * bn.x - c.x * bn.y);
        d = Vector2::new(d.x * bn.x + d.y * bn.y, d.y * bn.x - d.x * bn.y);
        if (c.y < -CMP_EPSILON && d.y < -CMP_EPSILON) || (c.y > CMP_EPSILON && d.y > CMP_EPSILON) {
            return None;
        }
        if crate::math::is_equal_approx(c.y, d.y) {
            return None;
        }
        let ab_pos = d.x + (c.x - d.x) * d.y / (d.y - c.y);
        if !(0.0..=1.0).contains(&ab_pos) {
            return None;
        }
        Some(from_a + b * ab_pos)
    }

    /// Point inside (or on) the circle.
    pub fn is_point_in_circle(point: Vector2, circle_pos: Vector2, radius: f32) -> bool {
        point.distance_squared_to(circle_pos) <= radius * radius
    }

    /// First parameter `t ∈ [0, 1]` where `[from, to]` crosses the circle;
    /// `-1.0` when there is no such crossing (upstream only reports roots in
    /// range, so a segment starting inside reports its exit point).
    pub fn segment_intersects_circle(
        from: Vector2,
        to: Vector2,
        circle_pos: Vector2,
        radius: f32,
    ) -> f32 {
        let line_vec = to - from;
        let vec_to_line = from - circle_pos;
        let a = line_vec.dot(line_vec);
        let b = 2.0 * vec_to_line.dot(line_vec);
        let c = vec_to_line.dot(vec_to_line) - radius * radius;
        let sqrtterm = b * b - 4.0 * a * c;
        if sqrtterm < 0.0 {
            return -1.0;
        }
        let sqrtterm = sqrtterm.sqrt();
        let res1 = (-b - sqrtterm) / (2.0 * a);
        let res2 = (-b + sqrtterm) / (2.0 * a);
        if (0.0..=1.0).contains(&res1) {
            return res1;
        }
        if (0.0..=1.0).contains(&res2) {
            return res2;
        }
        -1.0
    }

    /// Segment touches the rectangle (endpoint inside or edge crossing).
    pub fn segment_intersects_rect(from: Vector2, to: Vector2, rect: Rect2) -> bool {
        if rect.has_point(from) || rect.has_point(to) {
            return true;
        }
        let corners = [
            rect.position,
            rect.position + Vector2::new(rect.size.x, 0.0),
            rect.position + rect.size,
            rect.position + Vector2::new(0.0, rect.size.y),
        ];
        for i in 0..4 {
            let next = corners[(i + 1) % 4];
            if Self::segment_intersects_segment(from, to, corners[i], next).is_some() {
                return true;
            }
        }
        false
    }

    /// Ear-clipping triangulation of a simple polygon; returns contour
    /// vertex index triples, or empty when triangulation fails (upstream
    /// returns an empty `Vector<int>`).
    pub fn triangulate_polygon(polygon: &[Vector2]) -> Vec<i32> {
        let mut triangles = Vec::new();
        if !Triangulate::triangulate(polygon, &mut triangles) {
            return Vec::new();
        }
        triangles
    }

    /// Delaunay triangulation of a point cloud; flat index triples over
    /// the input points (upstream `triangulate_delaunay`).
    pub fn triangulate_delaunay(points: &[Vector2]) -> Vec<i32> {
        let triangles = Delaunay2D::triangulate(points);
        let mut out = Vec::with_capacity(3 * triangles.len());
        for t in triangles.iter() {
            out.push(t.points[0]);
            out.push(t.points[1]);
            out.push(t.points[2]);
        }
        out
    }

    /// Signed orientation test: `true` when the polygon winds clockwise in a
    /// Cartesian `+y`-up frame (screen coordinates need the result flipped).
    pub fn is_polygon_clockwise(polygon: &[Vector2]) -> bool {
        let c = polygon.len();
        if c < 3 {
            return false;
        }
        let mut sum = 0.0_f32;
        for i in 0..c {
            let v1 = polygon[i];
            let v2 = polygon[(i + 1) % c];
            sum += (v2.x - v1.x) * (v2.y + v1.y);
        }
        sum > 0.0
    }

    /// Ray-cast point-in-polygon: casts toward a far-away point derived from
    /// the polygon bounds; a hit landing on the point itself (point on an
    /// edge) counts as inside. Fewer than 3 vertices → `false`.
    pub fn is_point_in_polygon(point: Vector2, polygon: &[Vector2]) -> bool {
        let c = polygon.len();
        if c < 3 {
            return false;
        }
        let mut further_away = Vector2::new(-1e20, -1e20);
        let mut further_away_opposite = Vector2::new(1e20, 1e20);
        for p in polygon.iter() {
            further_away = further_away.max(*p);
            further_away_opposite = further_away_opposite.min(*p);
        }
        let delta = further_away - further_away_opposite;
        further_away += Vector2::new(delta.x * 1.221313, delta.y * 1.512312);
        let mut intersections = 0;
        for i in 0..c {
            let v1 = polygon[i];
            let v2 = polygon[(i + 1) % c];
            if let Some(res) = Self::segment_intersects_segment(v1, v2, point, further_away) {
                intersections += 1;
                if res.is_equal_approx(point) {
                    return true;
                }
            }
        }
        (intersections & 1) == 1
    }

    /// `true` when `[from, to]` crosses any polygon edge (collinear overlap
    /// does not count, per `segment_intersects_segment`).
    pub fn is_segment_intersecting_polygon(
        from: Vector2,
        to: Vector2,
        polygon: &[Vector2],
    ) -> bool {
        let c = polygon.len();
        for i in 0..c {
            let v1 = polygon[i];
            let v2 = polygon[(i + 1) % c];
            if Self::segment_intersects_segment(from, to, v1, v2).is_some() {
                return true;
            }
        }
        false
    }

    /// Cross product of `(a - o) × (b - o)` (z component in 2D).
    pub fn vec2_cross(o: Vector2, a: Vector2, b: Vector2) -> f32 {
        (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
    }

    /// Convex hull (monotone chain) in counter-clockwise order; the last
    /// point repeats the first (upstream contract). Input is consumed and
    /// sorted lexicographically.
    pub fn convex_hull(mut points: Vec<Vector2>) -> Vec<Vector2> {
        let n = points.len();
        if n == 0 {
            return Vec::new();
        }
        points.sort_by(|a, b| {
            let by_x = a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal);
            if by_x == std::cmp::Ordering::Equal {
                a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal)
            } else {
                by_x
            }
        });
        let mut h: Vec<Vector2> = Vec::with_capacity(2 * n);
        for p in points.iter() {
            while h.len() >= 2 && Self::vec2_cross(h[h.len() - 2], h[h.len() - 1], *p) <= 0.0 {
                h.pop();
            }
            h.push(*p);
        }
        let t = h.len() + 1;
        for i in (0..n.saturating_sub(1)).rev() {
            let p = points[i];
            while h.len() >= t && Self::vec2_cross(h[h.len() - 2], h[h.len() - 1], p) <= 0.0 {
                h.pop();
            }
            h.push(p);
        }
        h
    }

    /// Integer line rasterization (Bresenham), endpoints inclusive.
    pub fn bresenham_line(from: Vector2i, to: Vector2i) -> Vec<Vector2i> {
        let mut points = Vec::new();
        let delta = (to - from).abs() * 2;
        let step = (to - from).sign();
        let mut current = from;
        if delta.x > delta.y {
            let mut err = delta.x / 2;
            while current.x != to.x {
                points.push(current);
                err -= delta.y;
                if err < 0 {
                    current.y += step.y;
                    err += delta.x;
                }
                current.x += step.x;
            }
        } else {
            let mut err = delta.y / 2;
            while current.y != to.y {
                points.push(current);
                err -= delta.x;
                if err < 0 {
                    current.x += step.x;
                    err += delta.y;
                }
                current.y += step.y;
            }
        }
        points.push(current);
        points
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOL: f32 = 1e-5;

    fn square() -> Vec<Vector2> {
        vec![
            Vector2::new(0.0, 0.0),
            Vector2::new(0.0, 1.0),
            Vector2::new(1.0, 1.0),
            Vector2::new(1.0, 0.0),
        ]
    }

    #[test]
    fn closest_points_between_segments() {
        // Crossing segments meet at the origin.
        let (d, c1, c2) = Geometry2D::get_closest_points_between_segments(
            Vector2::new(-1.0, 0.0),
            Vector2::new(1.0, 0.0),
            Vector2::new(0.0, -1.0),
            Vector2::new(0.0, 1.0),
        );
        assert!(d <= TOL);
        assert!(c1.distance_to(c2) <= TOL);

        // Parallel segments: distance equals their separation.
        let (d, _, _) = Geometry2D::get_closest_points_between_segments(
            Vector2::new(0.0, 0.0),
            Vector2::new(1.0, 0.0),
            Vector2::new(0.0, 1.0),
            Vector2::new(1.0, 1.0),
        );
        assert!((d - 1.0).abs() <= TOL);

        // Both segments degenerate to points.
        let (d, c1, c2) = Geometry2D::get_closest_points_between_segments(
            Vector2::new(3.0, 4.0),
            Vector2::new(3.0, 4.0),
            Vector2::new(0.0, 0.0),
            Vector2::new(0.0, 0.0),
        );
        assert!((d - 5.0).abs() <= TOL);
        assert_eq!(c1, Vector2::new(3.0, 4.0));
        assert_eq!(c2, Vector2::ZERO);
    }

    #[test]
    fn closest_point_and_distance() {
        let a = Vector2::new(0.0, 0.0);
        let b = Vector2::new(4.0, 0.0);
        // Projection inside the segment.
        let p = Geometry2D::get_closest_point_to_segment(Vector2::new(1.0, 3.0), a, b);
        assert!(p.distance_to(Vector2::new(1.0, 0.0)) <= TOL);
        let dist = Geometry2D::get_distance_to_segment(Vector2::new(1.0, 3.0), a, b);
        assert!((dist - 3.0).abs() <= TOL);
        // Beyond the endpoints: clamps.
        let p = Geometry2D::get_closest_point_to_segment(Vector2::new(-2.0, 1.0), a, b);
        assert_eq!(p, a);
        let p = Geometry2D::get_closest_point_to_segment(Vector2::new(9.0, 1.0), a, b);
        assert_eq!(p, b);
        // Uncapped projection continues past the endpoint.
        let p = Geometry2D::get_closest_point_to_segment_uncapped(Vector2::new(9.0, 1.0), a, b);
        assert!(p.distance_to(Vector2::new(9.0, 0.0)) <= TOL);
        // Degenerate segment.
        let p = Geometry2D::get_closest_point_to_segment(Vector2::new(1.0, 1.0), a, a);
        assert_eq!(p, a);
    }

    #[test]
    fn point_in_triangle() {
        let a = Vector2::new(0.0, 0.0);
        let b = Vector2::new(4.0, 0.0);
        let c = Vector2::new(0.0, 4.0);
        assert!(Geometry2D::is_point_in_triangle(
            Vector2::new(1.0, 1.0),
            a,
            b,
            c
        ));
        assert!(!Geometry2D::is_point_in_triangle(
            Vector2::new(3.0, 3.0),
            a,
            b,
            c
        ));
        assert!(!Geometry2D::is_point_in_triangle(
            Vector2::new(-1.0, 1.0),
            a,
            b,
            c
        ));
    }

    #[test]
    fn line_and_segment_intersections() {
        // Orthogonal lines cross at the origin.
        let hit = Geometry2D::line_intersects_line(
            Vector2::new(-1.0, 0.0),
            Vector2::new(1.0, 0.0),
            Vector2::new(0.0, -1.0),
            Vector2::new(0.0, 1.0),
        );
        assert!(hit.unwrap().length() <= TOL);
        // Parallel lines never meet.
        let miss = Geometry2D::line_intersects_line(
            Vector2::new(0.0, 0.0),
            Vector2::new(1.0, 0.0),
            Vector2::new(0.0, 1.0),
            Vector2::new(1.0, 0.0),
        );
        assert!(miss.is_none());
        // Regression: denom == CMP_EPSILON exactly is NOT zero-approx
        // (upstream uses a strict < test), so this pair still intersects.
        let eps_hit = Geometry2D::line_intersects_line(
            Vector2::new(0.0, 0.0),
            Vector2::new(1.0, 0.0),
            Vector2::new(0.0, 1.0),
            Vector2::new(0.0, CMP_EPSILON),
        );
        assert!(eps_hit.unwrap().length() <= TOL);

        // Crossing segments.
        let hit = Geometry2D::segment_intersects_segment(
            Vector2::new(-1.0, 0.0),
            Vector2::new(1.0, 0.0),
            Vector2::new(0.0, -1.0),
            Vector2::new(0.0, 1.0),
        );
        assert!(hit.unwrap().length() <= TOL);
        // Disjoint along the same line family.
        let miss = Geometry2D::segment_intersects_segment(
            Vector2::new(0.0, 0.0),
            Vector2::new(1.0, 0.0),
            Vector2::new(0.0, 1.0),
            Vector2::new(1.0, 1.0),
        );
        assert!(miss.is_none());
        // Collinear overlap does not count as an intersection.
        let miss = Geometry2D::segment_intersects_segment(
            Vector2::new(0.0, 0.0),
            Vector2::new(2.0, 0.0),
            Vector2::new(1.0, 0.0),
            Vector2::new(3.0, 0.0),
        );
        assert!(miss.is_none());
    }

    #[test]
    fn circle_tests() {
        assert!(Geometry2D::is_point_in_circle(
            Vector2::new(1.0, 0.0),
            Vector2::ZERO,
            2.0
        ));
        assert!(!Geometry2D::is_point_in_circle(
            Vector2::new(3.0, 0.0),
            Vector2::ZERO,
            2.0
        ));
        // Segment crosses the unit circle entering at x = -1 → t = 0.25.
        let t = Geometry2D::segment_intersects_circle(
            Vector2::new(-2.0, 0.0),
            Vector2::new(2.0, 0.0),
            Vector2::ZERO,
            1.0,
        );
        assert!((t - 0.25).abs() <= TOL);
        // Segment that misses entirely reports -1.
        let t = Geometry2D::segment_intersects_circle(
            Vector2::new(-2.0, 5.0),
            Vector2::new(2.0, 5.0),
            Vector2::ZERO,
            1.0,
        );
        assert_eq!(t, -1.0);
        // Starts inside, exits at t = 0.5 → res1 < 0, res2 qualifies.
        let t = Geometry2D::segment_intersects_circle(
            Vector2::new(0.0, 0.0),
            Vector2::new(2.0, 0.0),
            Vector2::ZERO,
            1.0,
        );
        assert!((t - 0.5).abs() <= TOL);
    }

    #[test]
    fn rect_intersection() {
        let rect = Rect2::new(Vector2::new(0.0, 0.0), Vector2::new(2.0, 2.0));
        // Endpoint inside.
        let from = Vector2::new(1.0, 1.0);
        assert!(Geometry2D::segment_intersects_rect(
            from,
            Vector2::new(5.0, 5.0),
            rect
        ));
        // Crosses an edge without endpoints inside.
        let from = Vector2::new(-1.0, 1.0);
        assert!(Geometry2D::segment_intersects_rect(
            from,
            Vector2::new(3.0, 1.0),
            rect
        ));
        // Clean miss.
        let from = Vector2::new(-1.0, 3.0);
        assert!(!Geometry2D::segment_intersects_rect(
            from,
            Vector2::new(3.0, 3.0),
            rect
        ));
    }

    #[test]
    fn polygon_winding_and_containment() {
        // +y-up Cartesian clockwise square (see upstream comment).
        assert!(Geometry2D::is_polygon_clockwise(&square()));
        let mut ccw = square();
        ccw.reverse();
        assert!(!Geometry2D::is_polygon_clockwise(&ccw));
        assert!(!Geometry2D::is_polygon_clockwise(&[Vector2::new(0.0, 0.0)]));

        let poly = square();
        assert!(Geometry2D::is_point_in_polygon(
            Vector2::new(0.5, 0.5),
            &poly
        ));
        assert!(!Geometry2D::is_point_in_polygon(
            Vector2::new(2.0, 2.0),
            &poly
        ));
        // Point on an edge counts as inside.
        assert!(Geometry2D::is_point_in_polygon(
            Vector2::new(0.0, 0.5),
            &poly
        ));
        assert!(!Geometry2D::is_point_in_polygon(
            Vector2::new(0.5, 0.5),
            &[Vector2::new(0.0, 0.0), Vector2::new(1.0, 0.0)]
        ));
        assert!(Geometry2D::is_segment_intersecting_polygon(
            Vector2::new(-1.0, 0.5),
            Vector2::new(2.0, 0.5),
            &poly
        ));
        assert!(!Geometry2D::is_segment_intersecting_polygon(
            Vector2::new(-1.0, 3.0),
            Vector2::new(2.0, 3.0),
            &poly
        ));
    }

    #[test]
    fn triangulation_wrappers() {
        let poly = square();
        let tris = Geometry2D::triangulate_polygon(&poly);
        assert_eq!(tris.len(), 6, "two triangles: {tris:?}");
        for idx in tris.iter() {
            assert!((0..4).contains(idx));
        }
        // Degenerate polygons triangulate to nothing.
        let one_pt = [Vector2::new(0.0, 0.0)];
        assert!(Geometry2D::triangulate_polygon(&one_pt).is_empty());
        let d = Geometry2D::triangulate_delaunay(&poly);
        assert_eq!(d.len(), 6, "two triangles: {d:?}");
    }

    #[test]
    fn hull_and_bresenham() {
        // Triangle hull: three corners plus the repeated first point.
        let tri = [
            Vector2::new(0.0, 0.0),
            Vector2::new(1.0, 0.0),
            Vector2::new(0.0, 1.0),
        ];
        let hull = Geometry2D::convex_hull(tri.to_vec());
        assert_eq!(hull.len(), 4);
        assert_eq!(hull[0], hull[3]);
        // An interior point is dropped.
        let hull = Geometry2D::convex_hull(vec![
            Vector2::new(0.0, 0.0),
            Vector2::new(2.0, 0.0),
            Vector2::new(2.0, 2.0),
            Vector2::new(0.0, 2.0),
            Vector2::new(1.0, 1.0),
        ]);
        assert_eq!(hull.len(), 5, "4 corners + closing repeat, got {hull:?}");
        assert_eq!(hull[0], hull[4]);

        let line = Geometry2D::bresenham_line(Vector2i::new(0, 0), Vector2i::new(3, 0));
        let expected = [
            Vector2i::new(0, 0),
            Vector2i::new(1, 0),
            Vector2i::new(2, 0),
            Vector2i::new(3, 0),
        ];
        assert_eq!(line, expected);
        let line = Geometry2D::bresenham_line(Vector2i::new(0, 0), Vector2i::new(2, 2));
        assert_eq!(
            line,
            vec![
                Vector2i::new(0, 0),
                Vector2i::new(1, 1),
                Vector2i::new(2, 2)
            ]
        );
        // Degenerate: single point.
        let line = Geometry2D::bresenham_line(Vector2i::new(5, 5), Vector2i::new(5, 5));
        assert_eq!(line, vec![Vector2i::new(5, 5)]);
    }
}
