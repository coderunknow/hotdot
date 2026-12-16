//! Godot `Face3` (`core/math/face3.{h,cpp}`) @ f2547cf — triangle face
//! with splitting/projection helpers. Out-params become returns:
//! `split_by_plane` → `(faces, is_point_over)` vectors, ray/segment
//! intersection → `Option<Vector3>`, `project_range` → tuple,
//! `get_support` → `Vec` capped at `max`. Deferred: `operator String`
//! (String-formatting convention) and the `intersects_aabb2` inline
//! fast-path duplicate (`intersects_aabb` returns the same result).

use crate::aabb::AABB;
use crate::geometry3d::{ray_intersects_triangle, segment_intersects_triangle};
use crate::math::{ClockDirection, CMP_EPSILON, CMP_EPSILON2};
use crate::plane::Plane;
use crate::random_pcg::random;
use crate::transform3d::Transform3D;
use crate::vector3::Vector3;

/// Godot `Face3` — three vertices in upstream winding order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face3 {
    /// The three face vertices (upstream `vertex[3]`).
    pub vertex: [Vector3; 3],
}

/// Component-wise triangle/AABB overlap on one axis (upstream
/// `TEST_AXIS` macro in `intersects_aabb`); `true` = separated.
fn axis_separated(tri: &[Vector3; 3], aabb: AABB, axis: usize) -> bool {
    let aabb_min = aabb.position[axis];
    let aabb_max = aabb.position[axis] + aabb.size[axis];
    let mut tri_min = tri[0][axis];
    let mut tri_max = tri[0][axis];
    for item in tri.iter().take(3).skip(1) {
        if item[axis] > tri_max {
            tri_max = item[axis];
        }
        if item[axis] < tri_min {
            tri_min = item[axis];
        }
    }
    tri_max < aabb_min || aabb_max < tri_min
}

impl Face3 {
    /// Godot `Face3(v1, v2, v3)` constructor.
    #[inline]
    pub fn new(v1: Vector3, v2: Vector3, v3: Vector3) -> Self {
        Self {
            vertex: [v1, v2, v3],
        }
    }

    /// Godot `Face3::split_by_plane` — splits this face by `plane`,
    /// returning the generated faces and whether each lies over the
    /// plane (0, 2, or 3 faces). Silent-error convention: degenerate
    /// face or upstream `ERR_FAIL` guards → empty vectors.
    pub fn split_by_plane(&self, plane: Plane) -> (Vec<Face3>, Vec<bool>) {
        if self.is_degenerate() {
            return (Vec::new(), Vec::new());
        }
        let mut above: Vec<Vector3> = Vec::new();
        let mut below: Vec<Vector3> = Vec::new();
        for i in 0..3 {
            if plane.has_point(self.vertex[i], CMP_EPSILON) {
                // Point lies in the plane → belongs to both halves.
                if above.len() >= 4 || below.len() >= 4 {
                    return (Vec::new(), Vec::new());
                }
                above.push(self.vertex[i]);
                below.push(self.vertex[i]);
            } else {
                if plane.is_point_over(self.vertex[i]) {
                    if above.len() >= 4 {
                        return (Vec::new(), Vec::new());
                    }
                    above.push(self.vertex[i]);
                } else {
                    if below.len() >= 4 {
                        return (Vec::new(), Vec::new());
                    }
                    below.push(self.vertex[i]);
                }
                // Edge to the next vertex may cross the plane. When the
                // far endpoint lies *in* the plane it is added by its own
                // loop iteration; pushing it here would duplicate it and
                // overflow the 4-slot buffer (CodeRabbit #4915157361).
                let next = self.vertex[(i + 1) % 3];
                if plane.has_point(next, CMP_EPSILON) {
                    continue;
                }
                let inters = plane.intersects_segment(self.vertex[i], next);
                let Some(inters) = inters else { continue };
                if above.len() >= 4 || below.len() >= 4 {
                    return (Vec::new(), Vec::new());
                }
                above.push(inters);
                below.push(inters);
            }
        }
        if above.len() >= 4 && below.len() >= 4 {
            return (Vec::new(), Vec::new()); // Upstream: "bug in the algo".
        }
        let mut faces = Vec::new();
        let mut is_point_over = Vec::new();
        if above.len() >= 3 {
            faces.push(Face3::new(above[0], above[1], above[2]));
            is_point_over.push(true);
            if above.len() == 4 {
                faces.push(Face3::new(above[2], above[3], above[0]));
                is_point_over.push(true);
            }
        }
        if below.len() >= 3 {
            faces.push(Face3::new(below[0], below[1], below[2]));
            is_point_over.push(false);
            if below.len() == 4 {
                faces.push(Face3::new(below[2], below[3], below[0]));
                is_point_over.push(false);
            }
        }
        (faces, is_point_over)
    }

    /// Godot `Face3::get_plane(dir)` — upstream default argument is
    /// `ClockDirection::Clockwise`.
    #[inline]
    pub fn get_plane(&self, dir: ClockDirection) -> Plane {
        match dir {
            ClockDirection::Clockwise => {
                Plane::from_points(self.vertex[0], self.vertex[1], self.vertex[2])
            }
            ClockDirection::CounterClockwise => {
                // Swapping the last two points negates the cross product.
                Plane::from_points(self.vertex[0], self.vertex[2], self.vertex[1])
            }
        }
    }

    /// Godot `Face3::get_random_point_inside` — uniform barycentric-ish
    /// sample using the global `Math::random`.
    pub fn get_random_point_inside(&self) -> Vector3 {
        let mut a = random(0.0, 1.0);
        let mut b = random(0.0, 1.0);
        if a > b {
            core::mem::swap(&mut a, &mut b);
        }
        self.vertex[0] * a + self.vertex[1] * (b - a) + self.vertex[2] * (1.0 - b)
    }

    /// Godot `Face3::is_degenerate` — near-zero area (upstream compares
    /// the squared cross length against `CMP_EPSILON2`).
    #[inline]
    pub fn is_degenerate(&self) -> bool {
        let normal = (self.vertex[0] - self.vertex[1]).cross(self.vertex[0] - self.vertex[2]);
        normal.length_squared() < CMP_EPSILON2
    }

    /// Godot `Face3::get_area`.
    #[inline]
    pub fn get_area(&self) -> f32 {
        (self.vertex[0] - self.vertex[1])
            .cross(self.vertex[0] - self.vertex[2])
            .length()
            * 0.5
    }

    /// Godot `Face3::get_closest_point_to` — closest point on the
    /// (possibly clamped) triangle plane region (Eberly-style region
    /// solve, upstream branch tree preserved).
    pub fn get_closest_point_to(&self, point: Vector3) -> Vector3 {
        let edge0 = self.vertex[1] - self.vertex[0];
        let edge1 = self.vertex[2] - self.vertex[0];
        let v0 = self.vertex[0] - point;

        let a = edge0.dot(edge0);
        let b = edge0.dot(edge1);
        let c = edge1.dot(edge1);
        let d = edge0.dot(v0);
        let e = edge1.dot(v0);

        let det = a * c - b * b;
        let mut s = b * e - c * d;
        let mut t = b * d - a * e;

        if s + t < det {
            if s < 0.0 {
                if t < 0.0 {
                    if d < 0.0 {
                        s = (-d / a).clamp(0.0, 1.0);
                        t = 0.0;
                    } else {
                        s = 0.0;
                        t = (-e / c).clamp(0.0, 1.0);
                    }
                } else {
                    s = 0.0;
                    t = (-e / c).clamp(0.0, 1.0);
                }
            } else if t < 0.0 {
                s = (-d / a).clamp(0.0, 1.0);
                t = 0.0;
            } else {
                let inv_det = 1.0 / det;
                s *= inv_det;
                t *= inv_det;
            }
        } else if s < 0.0 {
            let tmp0 = b + d;
            let tmp1 = c + e;
            if tmp1 > tmp0 {
                let numer = tmp1 - tmp0;
                let denom = a - 2.0 * b + c;
                s = (numer / denom).clamp(0.0, 1.0);
                t = 1.0 - s;
            } else {
                t = (-e / c).clamp(0.0, 1.0);
                s = 0.0;
            }
        } else if t < 0.0 {
            if a + d > b + e {
                let numer = c + e - b - d;
                let denom = a - 2.0 * b + c;
                s = (numer / denom).clamp(0.0, 1.0);
                t = 1.0 - s;
            } else {
                s = (-d / a).clamp(0.0, 1.0);
                t = 0.0;
            }
        } else {
            let numer = c + e - b - d;
            let denom = a - 2.0 * b + c;
            s = (numer / denom).clamp(0.0, 1.0);
            t = 1.0 - s;
        }

        self.vertex[0] + edge0 * s + edge1 * t
    }

    /// Godot `Face3::intersects_ray` — `None` when the ray misses
    /// (upstream bool + out-param).
    #[inline]
    pub fn intersects_ray(&self, from: Vector3, dir: Vector3) -> Option<Vector3> {
        ray_intersects_triangle(from, dir, self.vertex[0], self.vertex[1], self.vertex[2])
    }

    /// Godot `Face3::intersects_segment(from, to)` — the upstream
    /// parameter is named `p_dir` but is the segment's end point
    /// (matches `Geometry3D::segment_intersects_triangle`).
    #[inline]
    pub fn intersects_segment(&self, from: Vector3, to: Vector3) -> Option<Vector3> {
        segment_intersects_triangle(from, to, self.vertex[0], self.vertex[1], self.vertex[2])
    }

    /// Godot `Face3::project_range` — min/max of the transformed face
    /// projected onto `normal` (upstream out-params → tuple).
    pub fn project_range(&self, normal: Vector3, transform: Transform3D) -> (f32, f32) {
        let mut min = 0.0;
        let mut max = 0.0;
        for (i, v) in self.vertex.iter().enumerate() {
            let d = normal.dot(transform.xform(*v));
            if i == 0 || d > max {
                max = d;
            }
            if i == 0 || d < min {
                min = d;
            }
        }
        (min, max)
    }

    /// Godot `Face3::get_support` — support vertices of the transformed
    /// face along `normal`, capped at `max` (upstream out-array → `Vec`).
    pub fn get_support(&self, normal: Vector3, transform: Transform3D, max: usize) -> Vec<Vector3> {
        const FACE_SUPPORT_THRESHOLD: f32 = 0.98;
        const EDGE_SUPPORT_THRESHOLD: f32 = 0.05;
        if max == 0 {
            return Vec::new();
        }
        let n = transform.basis.xform_inv(normal);
        // Test face as support.
        if self.get_plane(ClockDirection::Clockwise).normal.dot(n) > FACE_SUPPORT_THRESHOLD {
            let count = 3.min(max);
            return (0..count)
                .map(|i| transform.xform(self.vertex[i]))
                .collect();
        }
        // Find support vertex.
        let mut vert_support_idx: Option<usize> = None;
        let mut support_max = 0.0;
        for (i, v) in self.vertex.iter().enumerate() {
            let d = n.dot(*v);
            if vert_support_idx.is_none() || d > support_max {
                support_max = d;
                vert_support_idx = Some(i);
            }
        }
        let vert_support_idx = vert_support_idx.unwrap_or(0);
        // Test edges as support.
        for i in 0..3 {
            if i != vert_support_idx && i + 1 != vert_support_idx {
                continue;
            }
            let dot = (self.vertex[i] - self.vertex[(i + 1) % 3])
                .normalized()
                .dot(n);
            if dot.abs() < EDGE_SUPPORT_THRESHOLD {
                let count = 2.min(max);
                return (0..count)
                    .map(|j| transform.xform(self.vertex[(j + i) % 3]))
                    .collect();
            }
        }
        vec![transform.xform(self.vertex[vert_support_idx])]
    }

    /// Godot `Face3::get_aabb`.
    #[inline]
    pub fn get_aabb(&self) -> AABB {
        let mut aabb = AABB {
            position: self.vertex[0],
            size: Vector3::ZERO,
        };
        aabb.expand_to(self.vertex[1]);
        aabb.expand_to(self.vertex[2]);
        aabb
    }

    /// Godot `Face3::intersects_aabb` — plane test, three axis tests,
    /// then the 12-edge × 3-face SAT sweep.
    pub fn intersects_aabb(&self, aabb: AABB) -> bool {
        if !aabb.intersects_plane(self.get_plane(ClockDirection::Clockwise)) {
            return false;
        }
        for axis in 0..3 {
            if axis_separated(&self.vertex, aabb, axis) {
                return false;
            }
        }
        let edge_norms = [
            self.vertex[0] - self.vertex[1],
            self.vertex[1] - self.vertex[2],
            self.vertex[2] - self.vertex[0],
        ];
        for i in 0..12 {
            let Some((from, to)) = aabb.get_edge(i) else {
                break; // Upstream iterates exactly the 12 edges.
            };
            let e1 = from - to;
            for &e2 in edge_norms.iter() {
                let mut axis = e1.cross(e2);
                if axis.length_squared() < 0.0001 {
                    continue; // Coplanar.
                }
                axis.normalize();
                let plane = Plane::from_normal_point(axis, Vector3::ZERO);
                let (min_a, max_a) = aabb.project_range_in_plane(plane);
                let (min_b, max_b) = self.project_range(axis, Transform3D::IDENTITY);
                if max_a < min_b || max_b < min_a {
                    return false;
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::is_equal_approx;

    const EPS: f32 = 1e-5;

    fn tri() -> Face3 {
        Face3::new(
            Vector3::new(0.0, 0.0, 0.0),
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(0.0, 1.0, 0.0),
        )
    }

    #[test]
    fn area_degenerate_and_aabb() {
        let f = tri();
        assert!((f.get_area() - 0.5).abs() <= EPS);
        assert!(!f.is_degenerate());
        let flat = Face3::new(
            Vector3::new(0.0, 0.0, 0.0),
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(2.0, 0.0, 0.0),
        );
        assert!(flat.is_degenerate());
        let aabb = f.get_aabb();
        assert!(aabb.position.is_equal_approx(Vector3::new(0.0, 0.0, 0.0)));
        assert!((aabb.size.x - 1.0).abs() <= EPS);
        assert!((aabb.size.y - 1.0).abs() <= EPS);
    }

    #[test]
    fn plane_winding_flips_normal() {
        let f = tri();
        let cw = f.get_plane(ClockDirection::Clockwise);
        let ccw = f.get_plane(ClockDirection::CounterClockwise);
        assert!(cw.normal.is_equal_approx(-ccw.normal));
        // Upstream clockwise winding: normal = (p1−p3)×(p1−p2).
        assert!(cw.normal.is_equal_approx(Vector3::new(0.0, 0.0, -1.0)));
    }

    #[test]
    fn split_by_plane_two_and_three_faces() {
        let f = tri();
        // Plane through the middle: splits into pieces (over + under).
        let plane =
            Plane::from_normal_point(Vector3::new(0.0, 0.0, 1.0), Vector3::new(0.0, 0.0, 0.0));
        // Coplanar face: all three vertices are in-plane → one face
        // per side (the same triangle), flags [true, false].
        let (faces, over) = f.split_by_plane(plane);
        assert_eq!(faces.len(), 2);
        assert_eq!(over, [true, false]);

        // Splitting plane parallel to the face but offset: face lies
        // fully under → 0 faces (nothing has ≥3 points on either side
        // after intersections are skipped... actually all three are
        // 'under' → below reaches 3 → 1 face marked under).
        let below =
            Plane::from_normal_point(Vector3::new(0.0, 0.0, 1.0), Vector3::new(0.0, 0.0, 1.0));
        let (faces2, over2) = f.split_by_plane(below);
        assert_eq!(faces2.len(), 1);
        assert!(!over2[0]);

        // True cut: plane x = 0.5 crosses the triangle.
        let cut =
            Plane::from_normal_point(Vector3::new(1.0, 0.0, 0.0), Vector3::new(0.5, 0.0, 0.0));
        let (faces3, over3) = f.split_by_plane(cut);
        assert!(faces3.len() >= 2);
        assert_eq!(faces3.len(), over3.len());
        assert!(over3.contains(&true) && over3.contains(&false));
    }

    #[test]
    fn ray_and_segment_hits() {
        let f = tri();
        let hit = f
            .intersects_ray(Vector3::new(0.25, 0.25, 1.0), Vector3::new(0.0, 0.0, -1.0))
            .expect("ray should hit");
        assert!(is_equal_approx(hit.z, 0.0));
        assert!(f
            .intersects_ray(Vector3::new(0.25, 0.25, 1.0), Vector3::new(0.0, 0.0, 1.0))
            .is_none());
        let seg = f
            .intersects_segment(
                Vector3::new(0.25, 0.25, 1.0),
                Vector3::new(0.25, 0.25, -1.0),
            )
            .expect("segment should hit");
        assert!(is_equal_approx(seg.z, 0.0));
        assert!(f
            .intersects_segment(Vector3::new(0.25, 0.25, 1.0), Vector3::new(0.25, 0.25, 0.5))
            .is_none());
    }

    #[test]
    fn closest_point_and_projection() {
        let f = tri();
        // Point above the interior projects onto the face.
        let c = f.get_closest_point_to(Vector3::new(0.25, 0.25, 1.0));
        assert!(is_equal_approx(c.z, 0.0));
        assert!((c.x - 0.25).abs() <= EPS);
        // Far outside → clamped to the nearest edge/vertex region.
        let c2 = f.get_closest_point_to(Vector3::new(2.0, 2.0, 0.0));
        assert!(c2.x >= -EPS && c2.y >= -EPS);
        // Range: identity transform, z-normal → [0, 0] (face on z=0).
        let (min, max) = f.project_range(Vector3::new(0.0, 0.0, 1.0), Transform3D::IDENTITY);
        assert!(min.abs() <= EPS && max.abs() <= EPS);
        // x-normal → [0, 1].
        let (min2, max2) = f.project_range(Vector3::new(1.0, 0.0, 0.0), Transform3D::IDENTITY);
        assert!(min2.abs() <= EPS && (max2 - 1.0).abs() <= EPS);
    }

    #[test]
    fn aabb_overlap_and_support() {
        let f = tri();
        let overlapping = AABB {
            position: Vector3::new(0.25, 0.25, -0.5),
            size: Vector3::new(0.5, 0.5, 1.0),
        };
        assert!(f.intersects_aabb(overlapping));
        let far = AABB {
            position: Vector3::new(5.0, 5.0, 5.0),
            size: Vector3::new(1.0, 1.0, 1.0),
        };
        assert!(!f.intersects_aabb(far));
        // Support along -z: face-as-support threshold (normal matches
        // plane normal (0,0,-1) → all 3 vertices).
        let support = f.get_support(Vector3::new(0.0, 0.0, -1.0), Transform3D::IDENTITY, 3);
        assert_eq!(support.len(), 3);
        // Support along +x: single vertex (1,0,0).
        let support2 = f.get_support(Vector3::new(1.0, 0.0, 0.0), Transform3D::IDENTITY, 3);
        assert_eq!(support2.len(), 1);
        assert!(support2[0].is_equal_approx(Vector3::new(1.0, 0.0, 0.0)));
        // max = 0 → empty.
        assert!(f
            .get_support(Vector3::new(0.0, 0.0, -1.0), Transform3D::IDENTITY, 0)
            .is_empty());
    }

    #[test]
    fn random_point_inside_stays_in_face() {
        let f = tri();
        for _ in 0..50 {
            let p = f.get_random_point_inside();
            // Barycentric sampling keeps the point inside the triangle
            // (all coords ≥ 0 and x + y ≤ 1 for this right triangle).
            assert!(p.x >= -EPS && p.y >= -EPS);
            assert!(p.x + p.y <= 1.0 + EPS);
            assert!(p.z.abs() <= EPS);
        }
    }

    #[test]
    fn split_by_plane_on_plane_vertex_no_duplicate() {
        // regression (CodeRabbit #4915157361): the far endpoint lying in
        // the plane must not be pushed twice (4-slot overflow → 0 faces).
        let f = Face3::new(
            Vector3::new(0.0, 0.0, 0.0),
            Vector3::new(1.0, 1.0, 0.0),
            Vector3::new(-1.0, 1.0, 0.0),
        );
        let plane = Plane::new(Vector3::new(1.0, 0.0, 0.0), 0.0);
        let (faces, over) = f.split_by_plane(plane);
        assert_eq!(faces.len(), 2, "expected two halves, got {}", faces.len());
        assert_eq!(over.len(), 2);
        assert!(over[0], "above face first");
        assert!(!over[1], "below face second");
    }
}
