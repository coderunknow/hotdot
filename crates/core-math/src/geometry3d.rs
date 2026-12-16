//! `Geometry3D` — port of Godot `core/math/geometry_3d.h` +
//! `geometry_3d.cpp` (segment intersection and closest-point queries,
//! convex-mesh construction: `MeshData`, `build_convex_mesh`, the
//! `build_*_planes` family, `compute_convex_mesh_points`).
//!
//! Porting conventions applied: `ERR_FAIL` messages are omitted and the
//! silent early-returns/defaults are kept (degenerate segments yield
//! `None`, an out-of-range cylinder axis yields `None`). Optional
//! out-parameters become `Option`s: single-out functions return
//! `Option<Vector3>`, dual-out functions `Option<(Vector3, Vector3)>`.
//! Deferred: the deprecated pointer-overload variants only (the rest
//! of `geometry_3d.h` — wrap, build family, delaunay, SDF/EDF — is
//! ported).

use std::collections::HashMap;

use crate::aabb::AABB;
use crate::face3::Face3;
use crate::math::is_zero_approx;
use crate::math::CMP_EPSILON;
use crate::math::CMP_POINT_IN_PLANE_EPSILON;
use crate::plane::Plane;
use crate::vector2::Vector2;
use crate::vector3::Vector3;
use crate::vector3::Vector3i;

/// Closest points between two segments (Godot
/// `Geometry3D::get_closest_points_between_segments`); based on David
/// Eberly's distance-between-line-segments algorithm.
pub fn get_closest_points_between_segments(
    p0: Vector3,
    p1: Vector3,
    q0: Vector3,
    q1: Vector3,
) -> (Vector3, Vector3) {
    let p = p1 - p0;
    let q = q1 - q0;
    let r = p0 - q0;

    let a = p.dot(p);
    let b = p.dot(q);
    let c = q.dot(q);
    let d = p.dot(r);
    let e = q.dot(r);

    let mut s;
    let mut t;

    let det = a * c - b * b;
    if det > CMP_EPSILON {
        // Non-parallel segments.
        let bte = b * e;
        let ctd = c * d;

        if bte <= ctd {
            // s <= 0.
            if e <= 0.0 {
                // t <= 0.
                s = if -d >= a {
                    1.0
                } else if -d > 0.0 {
                    -d / a
                } else {
                    0.0
                };
                t = 0.0;
            } else if e < c {
                // 0 < t < 1.
                s = 0.0;
                t = e / c;
            } else {
                // t >= 1.
                s = if b - d >= a {
                    1.0
                } else if b - d > 0.0 {
                    (b - d) / a
                } else {
                    0.0
                };
                t = 1.0;
            }
        } else {
            // s > 0.
            s = bte - ctd;
            if s >= det {
                // s >= 1.
                if b + e <= 0.0 {
                    // t <= 0.
                    s = if -d <= 0.0 {
                        0.0
                    } else if -d < a {
                        -d / a
                    } else {
                        1.0
                    };
                    t = 0.0;
                } else if b + e < c {
                    // 0 < t < 1.
                    s = 1.0;
                    t = (b + e) / c;
                } else {
                    // t >= 1.
                    s = if b - d <= 0.0 {
                        0.0
                    } else if b - d < a {
                        (b - d) / a
                    } else {
                        1.0
                    };
                    t = 1.0;
                }
            } else {
                // 0 < s < 1.
                let ate = a * e;
                let btd = b * d;

                if ate <= btd {
                    // t <= 0.
                    s = if -d <= 0.0 {
                        0.0
                    } else if -d >= a {
                        1.0
                    } else {
                        -d / a
                    };
                    t = 0.0;
                } else {
                    // t > 0.
                    t = ate - btd;
                    if t >= det {
                        // t >= 1.
                        s = if b - d <= 0.0 {
                            0.0
                        } else if b - d >= a {
                            1.0
                        } else {
                            (b - d) / a
                        };
                        t = 1.0;
                    } else {
                        // 0 < t < 1.
                        s /= det;
                        t /= det;
                    }
                }
            }
        }
    } else {
        // Parallel segments.
        if e <= 0.0 {
            s = if -d <= 0.0 {
                0.0
            } else if -d >= a {
                1.0
            } else {
                -d / a
            };
            t = 0.0;
        } else if e >= c {
            s = if b - d <= 0.0 {
                0.0
            } else if b - d >= a {
                1.0
            } else {
                (b - d) / a
            };
            t = 1.0;
        } else {
            s = 0.0;
            t = e / c;
        }
    }

    ((1.0 - s) * p0 + s * p1, (1.0 - t) * q0 + t * q1)
}

/// Distance between two segments (Godot
/// `Geometry3D::get_closest_distance_between_segments`).
pub fn get_closest_distance_between_segments(
    p0: Vector3,
    p1: Vector3,
    q0: Vector3,
    q1: Vector3,
) -> f32 {
    let (ps, qt) = get_closest_points_between_segments(p0, p1, q0, q1);
    (qt - ps).length()
}

/// Ray-vs-triangle intersection (Godot
/// `Geometry3D::ray_intersects_triangle`); `t > 0.00001` required.
/// Returns the hit point, or `None` for parallel/miss/behind-ray.
pub fn ray_intersects_triangle(
    from: Vector3,
    dir: Vector3,
    v0: Vector3,
    v1: Vector3,
    v2: Vector3,
) -> Option<Vector3> {
    let e1 = v1 - v0;
    let e2 = v2 - v0;
    let h = dir.cross(e2);
    let a = e1.dot(h);
    if crate::math::is_zero_approx(a) {
        return None; // Parallel.
    }

    let f = 1.0 / a;

    let s = from - v0;
    let u = f * s.dot(h);
    if !(0.0..=1.0).contains(&u) {
        return None;
    }

    let q = s.cross(e1);
    let v = f * dir.dot(q);
    if v < 0.0 || u + v > 1.0 {
        return None;
    }

    let t = f * e2.dot(q);
    if t > 0.00001 {
        Some(from + dir * t)
    } else {
        None // Line intersection but not a ray intersection.
    }
}

/// Segment-vs-triangle intersection (Godot
/// `Geometry3D::segment_intersects_triangle`); `t` must be in
/// `(CMP_EPSILON, 1]`.
pub fn segment_intersects_triangle(
    from: Vector3,
    to: Vector3,
    v0: Vector3,
    v1: Vector3,
    v2: Vector3,
) -> Option<Vector3> {
    let rel = to - from;
    let e1 = v1 - v0;
    let e2 = v2 - v0;
    let h = rel.cross(e2);
    let a = e1.dot(h);
    if crate::math::is_zero_approx(a) {
        return None; // Parallel.
    }

    let f = 1.0 / a;

    let s = from - v0;
    let u = f * s.dot(h);
    if !(0.0..=1.0).contains(&u) {
        return None;
    }

    let q = s.cross(e1);
    let v = f * rel.dot(q);
    if v < 0.0 || u + v > 1.0 {
        return None;
    }

    let t = f * e2.dot(q);
    if t > CMP_EPSILON && t <= 1.0 {
        Some(from + rel * t)
    } else {
        None // Outside the segment's parameter range.
    }
}

/// Segment-vs-sphere intersection (Godot
/// `Geometry3D::segment_intersects_sphere`); returns
/// `(intersection, normal)` where the normal points from the sphere
/// center toward the surface hit.
pub fn segment_intersects_sphere(
    from: Vector3,
    to: Vector3,
    sphere_pos: Vector3,
    sphere_radius: f32,
) -> Option<(Vector3, Vector3)> {
    let sphere_pos = sphere_pos - from;
    let rel = to - from;
    let rel_l = rel.length();
    if rel_l < CMP_EPSILON {
        return None; // Both points are the same.
    }
    let normal = rel / rel_l;

    let sphere_d = normal.dot(sphere_pos);
    let ray_distance = sphere_pos.distance_to(normal * sphere_d);
    if ray_distance >= sphere_radius {
        return None;
    }

    let inters_d2 = sphere_radius * sphere_radius - ray_distance * ray_distance;
    let mut inters_d = sphere_d;
    if inters_d2 >= CMP_EPSILON {
        inters_d -= inters_d2.sqrt();
    }

    // Check in segment.
    if inters_d < 0.0 || inters_d > rel_l {
        return None;
    }

    let result = from + normal * inters_d;
    let norm = (result - (from + sphere_pos)).normalized();
    Some((result, norm))
}

/// Segment-vs-cylinder intersection (Godot
/// `Geometry3D::segment_intersects_cylinder`); the cylinder is centered
/// at the origin, `height` tall, with radius `radius` about the given
/// axis (`0 = x`, `1 = y`, `2 = z`). Returns `(intersection, normal)`;
/// an out-of-range axis or a degenerate segment yields `None`.
pub fn segment_intersects_cylinder(
    from: Vector3,
    to: Vector3,
    height: f32,
    radius: f32,
    cylinder_axis_index: i32,
) -> Option<(Vector3, Vector3)> {
    let rel = to - from;
    let rel_l = rel.length();
    if rel_l < CMP_EPSILON {
        return None; // Both points are the same.
    }

    if !(0..=2).contains(&cylinder_axis_index) {
        return None; // Silent ERR_FAIL_COND on the axis index.
    }
    let idx = cylinder_axis_index as usize;
    let mut cylinder_axis = Vector3::ZERO;
    cylinder_axis[idx] = 1.0;

    // First check if they are parallel.
    let normal = rel / rel_l;
    let crs = normal.cross(cylinder_axis);
    let crs_l = crs.length();

    let axis_dir = if crs_l < CMP_EPSILON {
        let mut side_axis = Vector3::ZERO;
        side_axis[(idx + 1) % 3] = 1.0; // Any side axis OK.
        side_axis
    } else {
        crs / crs_l
    };

    let dist = axis_dir.dot(from);
    if dist >= radius {
        return None; // Too far away.
    }

    // Convert to 2D.
    let w2 = radius * radius - dist * dist;
    if w2 < CMP_EPSILON {
        return None; // Avoid numerical error.
    }
    let size = Vector2::new(w2.sqrt(), height * 0.5);

    let side_dir = axis_dir.cross(cylinder_axis).normalized();

    let from2d = Vector2::new(side_dir.dot(from), from[idx]);
    let to2d = Vector2::new(side_dir.dot(to), to[idx]);

    let mut min = 0.0;
    let mut max = 1.0;
    let mut hit_axis: Option<usize> = None;

    for i in 0..2 {
        let seg_from = from2d[i];
        let seg_to = to2d[i];
        let box_begin = -size[i];
        let box_end = size[i];
        let (cmin, cmax);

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
        }

        if cmin > min {
            min = cmin;
            hit_axis = Some(i);
        }
        if cmax < max {
            max = cmax;
        }
        if max < min {
            return None;
        }
    }

    // Convert to 3D again.
    let result = from + rel * min;
    let mut res_normal = result;

    if hit_axis == Some(0) {
        res_normal[idx] = 0.0;
    } else {
        let mut axis_side = (idx + 1) % 3;
        res_normal[axis_side] = 0.0;
        axis_side = (axis_side + 1) % 3;
        res_normal[axis_side] = 0.0;
    }

    res_normal = res_normal.normalized();

    Some((result, res_normal))
}

/// Segment-vs-convex-hull intersection (Godot
/// `Geometry3D::segment_intersects_convex`); `planes` are the hull's
/// planes (any finite representation). Returns `(intersection, normal)`
/// of the front-facing plane entered first.
pub fn segment_intersects_convex(
    from: Vector3,
    to: Vector3,
    planes: &[Plane],
) -> Option<(Vector3, Vector3)> {
    let mut min = -1e20;
    let mut max = 1e20;

    let rel = to - from;
    let rel_l = rel.length();
    if rel_l < CMP_EPSILON {
        return None;
    }

    let dir = rel / rel_l;
    let mut min_index: Option<usize> = None;

    for (i, p) in planes.iter().enumerate() {
        let den = p.normal.dot(dir);

        if den.abs() <= CMP_EPSILON {
            if p.is_point_over(from) {
                return None; // Separating plane.
            }
            continue; // Ignore parallel plane.
        }

        let dist = -p.distance_to(from) / den;

        if den > 0.0 {
            // Backwards facing plane.
            if dist < max {
                max = dist;
            }
        } else if dist > min {
            // Front facing plane.
            min = dist;
            min_index = Some(i);
        }
    }

    if max <= min || min < 0.0 || min > rel_l {
        return None; // No intersection.
    }
    let min_index = min_index?; // Upstream: min_index == -1 → no hit.

    Some((from + dir * min, planes[min_index].normal))
}

/// Closest point on the capped segment `[a, b]` (Godot
/// `Geometry3D::get_closest_point_to_segment`).
pub fn get_closest_point_to_segment(point: Vector3, a: Vector3, b: Vector3) -> Vector3 {
    let p = point - a;
    let n = b - a;
    let l2 = n.length_squared();
    if l2 < 1e-20 {
        return a; // Both points are the same, just give any.
    }

    let d = n.dot(p) / l2;

    if d <= 0.0 {
        a // Before first point.
    } else if d >= 1.0 {
        b // After last point.
    } else {
        a + n * d // Inside.
    }
}

/// Closest point on the *infinite* line through `a` and `b` (Godot
/// `Geometry3D::get_closest_point_to_segment_uncapped`).
pub fn get_closest_point_to_segment_uncapped(point: Vector3, a: Vector3, b: Vector3) -> Vector3 {
    let p = point - a;
    let n = b - a;
    let l2 = n.length_squared();
    if l2 < 1e-20 {
        return a; // Both points are the same, just give any.
    }

    let d = n.dot(p) / l2;
    a + n * d
}

/// Whether `point` lies inside the triangle `v1/v2/v3` as projected
/// onto its plane (Godot `Geometry3D::point_in_projected_triangle`).
pub fn point_in_projected_triangle(point: Vector3, v1: Vector3, v2: Vector3, v3: Vector3) -> bool {
    let face_n = (v1 - v3).cross(v1 - v2);

    let n1 = (point - v3).cross(point - v2);
    if face_n.dot(n1) < 0.0 {
        return false;
    }

    let n2 = (v1 - v3).cross(v1 - point);
    if face_n.dot(n2) < 0.0 {
        return false;
    }

    let n3 = (v1 - point).cross(v1 - v2);
    face_n.dot(n3) >= 0.0
}

/// Barycentric coordinates `(u, v, w)` of `pos` w.r.t. triangle
/// `a/b/c` (Godot `Geometry3D::triangle_get_barycentric_coords`);
/// a degenerate triangle yields `Vector3::ZERO`.
pub fn triangle_get_barycentric_coords(
    a: Vector3,
    b: Vector3,
    c: Vector3,
    pos: Vector3,
) -> Vector3 {
    let v0 = b - a;
    let v1 = c - a;
    let v2 = pos - a;

    let d00 = v0.dot(v0);
    let d01 = v0.dot(v1);
    let d11 = v1.dot(v1);
    let d20 = v2.dot(v0);
    let d21 = v2.dot(v1);
    let denom = d00 * d11 - d01 * d01;
    if denom == 0.0 {
        return Vector3::ZERO; // Invalid triangle.
    }
    let v = (d11 * d20 - d01 * d21) / denom;
    let w = (d00 * d21 - d01 * d20) / denom;
    let u = 1.0 - v - w;
    Vector3::new(u, v, w)
}

/// Sphere-vs-triangle contact test (Godot
/// `Geometry3D::triangle_sphere_intersection_test`); returns
/// `(triangle_contact, sphere_contact)` when the sphere touches the
/// triangle.
///
/// Note: like upstream, once an edge reaches the "within cylinder
/// radius but past both vertex spheres" state the loop breaks instead
/// of trying the remaining edges — kept verbatim for parity.
pub fn triangle_sphere_intersection_test(
    triangle_a: Vector3,
    triangle_b: Vector3,
    triangle_c: Vector3,
    normal: Vector3,
    sphere_pos: Vector3,
    sphere_radius: f32,
) -> Option<(Vector3, Vector3)> {
    let d = normal.dot(sphere_pos) - normal.dot(triangle_a);

    if d > sphere_radius || d < -sphere_radius {
        return None; // Not touching the plane of the face.
    }

    let contact = sphere_pos - normal * d;

    // 2nd) Test inside triangle.
    if point_in_projected_triangle(contact, triangle_a, triangle_b, triangle_c) {
        return Some((contact, sphere_pos - normal * sphere_radius));
    }

    // 3rd) Test inside edge cylinders.
    let verts = [triangle_a, triangle_b, triangle_c, triangle_a];

    for i in 0..3 {
        let n1 = verts[i] - verts[i + 1];
        let n2 = sphere_pos - verts[i + 1];

        let axis = n1.cross(n2).cross(n1).normalized();

        let ad = axis.dot(n2);
        if ad.abs() > sphere_radius {
            continue; // No chance with this edge, too far away.
        }

        // 4th) Test inside edge points.
        let sphere_at = n1.dot(n2);
        if sphere_at >= 0.0 && sphere_at < n1.dot(n1) {
            return Some((
                sphere_pos - axis * axis.dot(n2),
                sphere_pos - axis * sphere_radius,
            ));
        }

        let r2 = sphere_radius * sphere_radius;

        if n2.length_squared() < r2 {
            let n = (sphere_pos - verts[i + 1]).normalized();
            return Some((verts[i + 1], sphere_pos - n * sphere_radius));
        }

        if n2.distance_squared_to(n1) < r2 {
            let n = (sphere_pos - verts[i]).normalized();
            return Some((verts[i], sphere_pos - n * sphere_radius));
        }

        break; // Upstream gives up on further edges here (parity).
    }

    None
}

/// Clips `polygon` against `plane`, keeping the side the plane's
/// normal points away from (Godot `Geometry3D::clip_polygon`); the
/// result is the input when fully inside and empty when fully
/// outside.
pub fn clip_polygon(polygon: &[Vector3], plane: Plane) -> Vec<Vector3> {
    const LOC_INSIDE: i32 = 1;
    const LOC_BOUNDARY: i32 = 0;
    const LOC_OUTSIDE: i32 = -1;

    if polygon.is_empty() {
        return polygon.to_vec();
    }

    let mut location_cache = Vec::with_capacity(polygon.len());
    let mut inside_count = 0;
    let mut outside_count = 0;

    for point in polygon {
        let dist = plane.distance_to(*point);
        if dist < -CMP_POINT_IN_PLANE_EPSILON {
            location_cache.push(LOC_INSIDE);
            inside_count += 1;
        } else if dist > CMP_POINT_IN_PLANE_EPSILON {
            location_cache.push(LOC_OUTSIDE);
            outside_count += 1;
        } else {
            location_cache.push(LOC_BOUNDARY);
        }
    }

    if outside_count == 0 {
        return polygon.to_vec(); // No changes.
    } else if inside_count == 0 {
        return Vec::new(); // Empty.
    }

    let mut previous = polygon.len() - 1;
    let mut clipped = Vec::new();

    for (index, loc) in location_cache.iter().copied().enumerate() {
        if loc == LOC_OUTSIDE {
            if location_cache[previous] == LOC_INSIDE {
                let v1 = polygon[previous];
                let v2 = polygon[index];

                let segment = v1 - v2;
                let den = plane.normal.dot(segment);
                let dist = -(plane.distance_to(v1) / den);
                clipped.push(v1 + segment * dist);
            }
        } else {
            let v1 = polygon[index];
            if loc == LOC_INSIDE && location_cache[previous] == LOC_OUTSIDE {
                let v2 = polygon[previous];
                let segment = v1 - v2;
                let den = plane.normal.dot(segment);
                let dist = -(plane.distance_to(v1) / den);
                clipped.push(v1 + segment * dist);
            }

            clipped.push(v1);
        }

        previous = index;
    }

    clipped
}

/// Builds the six axis-aligned box planes (Godot
/// `Geometry3D::build_box_planes`).
pub fn build_box_planes(extents: Vector3) -> Vec<Plane> {
    vec![
        Plane::new(Vector3::new(1.0, 0.0, 0.0), extents.x),
        Plane::new(Vector3::new(-1.0, 0.0, 0.0), extents.x),
        Plane::new(Vector3::new(0.0, 1.0, 0.0), extents.y),
        Plane::new(Vector3::new(0.0, -1.0, 0.0), extents.y),
        Plane::new(Vector3::new(0.0, 0.0, 1.0), extents.z),
        Plane::new(Vector3::new(0.0, 0.0, -1.0), extents.z),
    ]
}

/// Builds the side + cap planes of a cylinder (Godot
/// `Geometry3D::build_cylinder_planes`). `axis` is the upstream
/// `Vector3::Axis` discriminant (0..=2); out-of-range → empty (silent
/// `ERR_FAIL_INDEX_V`).
pub fn build_cylinder_planes(radius: f32, height: f32, sides: usize, axis: usize) -> Vec<Plane> {
    if axis >= 3 {
        return Vec::new();
    }
    let mut planes = Vec::new();
    let sides_step = core::f32::consts::TAU / sides as f32;
    for i in 0..sides {
        let mut normal = Vector3::ZERO;
        normal[(axis + 1) % 3] = (i as f32 * sides_step).cos();
        normal[(axis + 2) % 3] = (i as f32 * sides_step).sin();
        planes.push(Plane::new(normal, radius));
    }
    let mut axis_vec = Vector3::ZERO;
    axis_vec[axis] = 1.0;
    planes.push(Plane::new(axis_vec, height * 0.5));
    planes.push(Plane::new(-axis_vec, height * 0.5));
    planes
}

/// Builds the latitude/longitude hull planes of a sphere (Godot
/// `Geometry3D::build_sphere_planes`); axis convention as
/// [`build_cylinder_planes`].
pub fn build_sphere_planes(radius: f32, lats: usize, lons: usize, axis: usize) -> Vec<Plane> {
    if axis >= 3 {
        return Vec::new();
    }
    let mut planes = Vec::new();
    let mut axis_vec = Vector3::ZERO;
    axis_vec[axis] = 1.0;
    let mut axis_neg = Vector3::ZERO;
    axis_neg[(axis + 1) % 3] = 1.0;
    axis_neg[(axis + 2) % 3] = 1.0;
    axis_neg[axis] = -1.0;
    let lon_step = core::f32::consts::TAU / lons as f32;
    for i in 0..lons {
        let mut normal = Vector3::ZERO;
        normal[(axis + 1) % 3] = (i as f32 * lon_step).cos();
        normal[(axis + 2) % 3] = (i as f32 * lon_step).sin();
        planes.push(Plane::new(normal, radius));
        for j in 1..=lats {
            let plane_normal = normal.lerp(axis_vec, j as f32 / lats as f32).normalized();
            planes.push(Plane::new(plane_normal, radius));
            planes.push(Plane::new(plane_normal * axis_neg, radius));
        }
    }
    planes
}

/// Builds the side + hemisphere band planes of a capsule (Godot
/// `Geometry3D::build_capsule_planes`); axis convention as
/// [`build_cylinder_planes`].
pub fn build_capsule_planes(
    radius: f32,
    height: f32,
    sides: usize,
    lats: usize,
    axis: usize,
) -> Vec<Plane> {
    if axis >= 3 {
        return Vec::new();
    }
    let mut planes = Vec::new();
    let mut axis_vec = Vector3::ZERO;
    axis_vec[axis] = 1.0;
    let mut axis_neg = Vector3::ZERO;
    axis_neg[(axis + 1) % 3] = 1.0;
    axis_neg[(axis + 2) % 3] = 1.0;
    axis_neg[axis] = -1.0;
    let sides_step = core::f32::consts::TAU / sides as f32;
    for i in 0..sides {
        let mut normal = Vector3::ZERO;
        normal[(axis + 1) % 3] = (i as f32 * sides_step).cos();
        normal[(axis + 2) % 3] = (i as f32 * sides_step).sin();
        planes.push(Plane::new(normal, radius));
        for j in 1..=lats {
            let plane_normal = normal.lerp(axis_vec, j as f32 / lats as f32).normalized();
            let position = axis_vec * height * 0.5 + plane_normal * radius;
            planes.push(Plane::from_normal_point(plane_normal, position));
            planes.push(Plane::from_normal_point(
                plane_normal * axis_neg,
                position * axis_neg,
            ));
        }
    }
    planes
}

/// All corner points implied by every unique triple of `planes` that
/// mutually intersect and survive every other plane's half-space test
/// (Godot `Geometry3D::compute_convex_mesh_points`).
pub fn compute_convex_mesh_points(planes: &[Plane]) -> Vec<Vector3> {
    let count = planes.len();
    let mut points = Vec::new();
    // Iterate through every unique combination of any three planes.
    for i in (0..count).rev() {
        for j in (0..i).rev() {
            for k in (0..j).rev() {
                // The point where these planes all cross (if they do).
                if let Some(point) = planes[i].intersect_3(planes[j], planes[k]) {
                    // Any *other* plane excluding it (wrong side) discards
                    // the point.
                    let mut excluded = false;
                    for (n, plane) in planes.iter().enumerate() {
                        if n != i && n != j && n != k {
                            let dp = plane.normal.dot(point);
                            if dp - plane.d > CMP_EPSILON {
                                excluded = true;
                                break;
                            }
                        }
                    }
                    if !excluded {
                        points.push(point);
                    }
                }
            }
        }
    }
    points
}

/// Indexed convex mesh with per-face planes and edge adjacency (Godot
/// `Geometry3D::MeshData`); [`MeshFace`]/[`MeshEdge`] are the upstream
/// nested `MeshData::Face`/`MeshData::Edge` types.
#[derive(Debug, Default, Clone)]
pub struct MeshData {
    /// Convex polygon faces: supporting plane + indices into
    /// [`MeshData::vertices`], wound to match `plane.normal`.
    pub faces: Vec<MeshFace>,
    /// Undirected edges with the two incident face indices
    /// (`-1` = unset, upstream contract).
    pub edges: Vec<MeshEdge>,
    /// Vertex pool referenced by `faces`/`edges`.
    pub vertices: Vec<Vector3>,
}

/// One convex polygon face of a [`MeshData`] (Godot
/// `Geometry3D::MeshData::Face`).
#[derive(Debug, Clone)]
pub struct MeshFace {
    /// Supporting plane of the face.
    pub plane: Plane,
    /// Vertex indices into [`MeshData::vertices`].
    pub indices: Vec<i32>,
}

/// One undirected edge of a [`MeshData`] (Godot
/// `Geometry3D::MeshData::Edge`).
#[derive(Debug, Clone)]
pub struct MeshEdge {
    /// First endpoint (lower index not required).
    pub vertex_a: i32,
    /// Second endpoint.
    pub vertex_b: i32,
    /// Incident face index (`-1` when unset).
    pub face_a: i32,
    /// Opposite incident face index (`-1` when unset).
    pub face_b: i32,
}

impl MeshData {
    /// Drops unreferenced vertices and renumbers all face/edge indices
    /// into compact first-seen order (Godot
    /// `MeshData::optimize_vertices`).
    pub fn optimize_vertices(&mut self) {
        let mut vtx_remap: HashMap<i32, i32> = HashMap::new();
        for face in &mut self.faces {
            for index in &mut face.indices {
                let ni = match vtx_remap.get(index) {
                    Some(&ni) => ni,
                    None => {
                        let ni = vtx_remap.len() as i32;
                        vtx_remap.insert(*index, ni);
                        ni
                    }
                };
                *index = ni;
            }
        }
        for edge in &mut self.edges {
            for vertex in [&mut edge.vertex_a, &mut edge.vertex_b] {
                let ni = match vtx_remap.get(vertex) {
                    Some(&ni) => ni,
                    None => {
                        let ni = vtx_remap.len() as i32;
                        vtx_remap.insert(*vertex, ni);
                        ni
                    }
                };
                *vertex = ni;
            }
        }
        // Compact the pool: only referenced vertices survive, in
        // first-seen order (upstream drops unreferenced entries).
        let mut new_vertices = vec![Vector3::ZERO; vtx_remap.len()];
        for (i, vertex) in self.vertices.iter().enumerate() {
            if let Some(&ni) = vtx_remap.get(&(i as i32)) {
                new_vertices[ni as usize] = *vertex;
            }
        }
        self.vertices = new_vertices;
    }
}

/// Re-solves a hull corner as the intersection of its three closest
/// supporting planes (CodeRabbit 4930326658). Returns `None` when the
/// vertex does not sit convincingly on three planes or the system is
/// singular; the caller then keeps the raw point.
fn snap_corner(vertex: Vector3, planes: &[Plane]) -> Option<Vector3> {
    // Three planes with the smallest |distance|.
    let mut best: [usize; 3] = [0; 3];
    let mut bestd = [f32::INFINITY; 3];
    for (j, plane) in planes.iter().enumerate() {
        let d = plane.distance_to(vertex).abs();
        if d < bestd[2] {
            if d < bestd[1] {
                best[2] = best[1];
                bestd[2] = bestd[1];
                if d < bestd[0] {
                    best[1] = best[0];
                    bestd[1] = bestd[0];
                    best[0] = j;
                    bestd[0] = d;
                } else {
                    best[1] = j;
                    bestd[1] = d;
                }
            } else {
                best[2] = j;
                bestd[2] = d;
            }
        }
    }
    // A genuine corner lies on all three of its supporting planes.
    // Copies err by <= ~1.2e-4 at the 1024 clip scale; distinct planes
    // of a thin hull stay >= ~5e-4 away — 2.5e-4 separates the bands
    // (raising the *weld* threshold alone merges thin-hull corners,
    // CR #4915157409).
    if bestd[2] > 2.5e-4 {
        return None;
    }
    // Canonical plane order: both copies of a corner must feed the
    // solver bit-identical input regardless of distance ranking.
    best.sort_unstable();
    let mut m = [
        [
            planes[best[0]].normal.x,
            planes[best[0]].normal.y,
            planes[best[0]].normal.z,
            planes[best[0]].d,
        ],
        [
            planes[best[1]].normal.x,
            planes[best[1]].normal.y,
            planes[best[1]].normal.z,
            planes[best[1]].d,
        ],
        [
            planes[best[2]].normal.x,
            planes[best[2]].normal.y,
            planes[best[2]].normal.z,
            planes[best[2]].d,
        ],
    ];
    for col in 0..3 {
        let mut piv = col;
        for r in col + 1..3 {
            if m[r][col].abs() > m[piv][col].abs() {
                piv = r;
            }
        }
        if m[piv][col].abs() < 1e-6 {
            return None;
        }
        m.swap(col, piv);
        let pivot_row = m[col];
        for (r, row) in m.iter_mut().enumerate() {
            if r == col {
                continue;
            }
            let f = row[col] / pivot_row[col];
            for (k, &pv) in pivot_row.iter().enumerate().skip(col) {
                row[k] -= f * pv;
            }
        }
    }
    let x = m[0][3] / m[0][0];
    let y = m[1][3] / m[1][1];
    let z = m[2][3] / m[2][2];
    if !x.is_finite() || !y.is_finite() || !z.is_finite() {
        return None;
    }
    let solved = Vector3::new(x, y, z);
    // Never jump somewhere unrelated to the computed point.
    if solved.distance_to(vertex) > 1e-3 {
        return None;
    }
    Some(solved)
}

/// Builds a convex mesh from half-space intersections (Godot
/// `Geometry3D::build_convex_mesh`): each plane is clipped against all
/// others into a clockwise face. Audit fix over upstream: face edges
/// store the actual face index in `MeshEdge::face_a`/`face_b` (the
/// C++ writes the local vertex-slot index there).
pub fn build_convex_mesh(planes: &[Plane]) -> MeshData {
    let mut mesh = MeshData::default();
    // Should compute this from the actual plane (upstream TODO): a fixed
    // 1024 truncates hulls larger than that (CR #4915157373 — box with
    // extents (2048,1,1) has side faces stopping at ±1024). Grow with
    // the farthest plane center, keeping 1024 as the upstream floor so
    // small hulls clip exactly as before.
    let mut subplane_size = 1024.0f32;
    for q in planes {
        subplane_size = subplane_size.max(q.get_center().length() * 2.0);
    }
    for (i, &p) in planes.iter().enumerate() {
        let mut ref_axis = Vector3::new(0.0, 1.0, 0.0);
        if p.normal.dot(ref_axis).abs() > 0.95 {
            ref_axis = Vector3::new(0.0, 0.0, 1.0); // Change axis.
        }
        let right = p.normal.cross(ref_axis).normalized();
        let up = p.normal.cross(right).normalized();
        let center = p.get_center();
        // Make a quad clockwise.
        let mut vertices = vec![
            center - up * subplane_size + right * subplane_size,
            center - up * subplane_size - right * subplane_size,
            center + up * subplane_size - right * subplane_size,
            center + up * subplane_size + right * subplane_size,
        ];
        for (j, &clip) in planes.iter().enumerate() {
            if j == i {
                continue;
            }
            // Skip only constraints proven redundant: the 0.95 dot-product
            // filter dropped valid cuts of near-parallel planes (CR
            // #4915157390 — (0.96,0.28,0)·p <= 1 left vertices violating
            // it by 0.24). A plane with no vertex in front cannot change
            // the polygon; the clip loop below is a no-op for it anyway.
            if vertices.iter().all(|v| clip.distance_to(*v) <= CMP_EPSILON) {
                continue;
            }
            if vertices.len() < 3 {
                break;
            }
            let mut new_vertices = Vec::new();
            for k in 0..vertices.len() {
                let k_n = (k + 1) % vertices.len();
                let edge0_a = vertices[k];
                let edge1_a = vertices[k_n];
                let dist0 = clip.distance_to(edge0_a);
                let dist1 = clip.distance_to(edge1_a);
                if dist0 <= 0.0 {
                    // Behind plane.
                    new_vertices.push(vertices[k]);
                }
                // Check for different sides and non coplanar.
                if dist0 * dist1 < 0.0 {
                    // Calculate intersection.
                    let rel = edge1_a - edge0_a;
                    let den = clip.normal.dot(rel);
                    if is_zero_approx(den) {
                        continue; // Point too short.
                    }
                    let dist = -(clip.normal.dot(edge0_a) - clip.d) / den;
                    let inters = edge0_a + rel * dist;
                    new_vertices.push(inters);
                }
            }
            vertices = new_vertices;
        }
        if vertices.len() < 3 {
            continue;
        }
        // Result is a clockwise face.
        let mut face = MeshFace {
            plane: p,
            indices: Vec::new(),
        };
        for &raw_vertex in &vertices {
            // Path-dependent copies of one corner differ by up to
            // ~1.2e-4 (1024-scale arithmetic) — more than the 1e-5 weld
            // could bridge — while distinct thin-hull corners sit only
            // ~5e-4 apart. Snap each vertex onto the exact intersection
            // of its supporting triple first, so copies become
            // bit-identical and the tight weld can stay tight
            // (CodeRabbit 4930326658).
            let vertex = snap_corner(raw_vertex, planes).unwrap_or(raw_vertex);
            let mut idx = -1;
            for (k, &stored) in mesh.vertices.iter().enumerate() {
                // Tight weld: 1e-3 merged corners 5e-4 apart on thin
                // hulls (CR #4915157409); intersection points computed
                // in different clip rounds agree to ~1e-5.
                if stored.distance_to(vertex) < 1e-5 {
                    idx = k as i32;
                    break;
                }
            }
            if idx == -1 {
                idx = mesh.vertices.len() as i32;
                mesh.vertices.push(vertex);
            }
            face.indices.push(idx);
        }
        let face_id = mesh.faces.len() as i32;
        for (j, &a) in face.indices.iter().enumerate() {
            let b = face.indices[(j + 1) % face.indices.len()];
            let mut found_idx = -1;
            for (k, edge) in mesh.edges.iter().enumerate() {
                if (edge.vertex_a == a && edge.vertex_b == b)
                    || (edge.vertex_b == a && edge.vertex_a == b)
                {
                    found_idx = k as i32;
                    break;
                }
            }
            if found_idx >= 0 {
                mesh.edges[found_idx as usize].face_b = face_id;
                continue;
            }
            mesh.edges.push(MeshEdge {
                vertex_a: a,
                vertex_b: b,
                face_a: face_id,
                face_b: -1,
            });
        }
        mesh.faces.push(face);
    }
    mesh
}

/// Tetrahedralizes a point set into flat index quadruples (Godot
/// `Geometry3D::tetrahedralize_delaunay`).
pub fn tetrahedralize_delaunay(points: &[Vector3]) -> Vec<i32> {
    let tetr = crate::delaunay_3d::Delaunay3D::tetrahedralize(points);
    let mut tetrahedrons = Vec::with_capacity(4 * tetr.len());
    for simplex in tetr.iter() {
        for &p in simplex.points.iter() {
            tetrahedrons.push(p as i32);
        }
    }
    tetrahedrons
}

// Cell flag bits (Godot `_CellFlags` in `geometry_3d.cpp`): low pair =
// solid/exterior, middle = flood-walk step, high = backtrack origin.
// The step/prev encoding is a3-bit walk state packed into one byte;
// `CELL_STEP_* + CELL_PREV_*` maxes at 252, so the `+4` step bump
// never overflows `u8`.
const CELL_SOLID: u8 = 1;
const CELL_EXTERIOR: u8 = 2;
const CELL_STEP_MASK: u8 = 0x1C;
const CELL_STEP_NONE: u8 = 0; // upstream `0 << 2`
const CELL_STEP_Y_POS: u8 = 1 << 2;
const CELL_STEP_Y_NEG: u8 = 2 << 2;
const CELL_STEP_X_POS: u8 = 3 << 2;
const CELL_STEP_X_NEG: u8 = 4 << 2;
const CELL_STEP_Z_POS: u8 = 5 << 2;
const CELL_STEP_Z_NEG: u8 = 6 << 2;
const CELL_STEP_DONE: u8 = 7 << 2;
const CELL_PREV_MASK: u8 = 0xE0;
const CELL_PREV_Y_POS: u8 = 1 << 5;
const CELL_PREV_Y_NEG: u8 = 2 << 5;
const CELL_PREV_X_POS: u8 = 3 << 5;
const CELL_PREV_X_NEG: u8 = 4 << 5;
const CELL_PREV_Z_POS: u8 = 5 << 5;
const CELL_PREV_Z_NEG: u8 = 6 << 5;
const CELL_PREV_FIRST: u8 = 7 << 5;

/// Flat index of cell `(x, y, z)` in a `dims`-shaped grid.
#[inline]
fn cell_index(x: i32, y: i32, z: i32, dims: [i32; 3]) -> usize {
    ((x as usize * dims[1] as usize + y as usize) * dims[2] as usize) + z as usize
}

/// `SPLIT_DIV` macro from `_plot_face`: halve a region along one axis.
fn split_div(i: i32, div: i32, v: i32, len: i32) -> (i32, i32) {
    if div == 1 {
        (v, 1)
    } else if i == 0 {
        (v, len / 2)
    } else {
        (v + len / 2, len - len / 2)
    }
}

/// Recursively marks every leaf cell the face passes through as
/// SOLID (Godot `_plot_face`).
fn plot_face(
    cells: &mut [u8],
    origin: [i32; 3],
    len: [i32; 3],
    voxelsize: Vector3,
    face: &Face3,
    dims: [i32; 3],
) {
    let mut aabb = AABB {
        position: Vector3::new(origin[0] as f32, origin[1] as f32, origin[2] as f32),
        size: Vector3::new(len[0] as f32, len[1] as f32, len[2] as f32),
    };
    aabb.position *= voxelsize;
    aabb.size *= voxelsize;
    if !face.intersects_aabb(aabb) {
        return;
    }
    if len == [1, 1, 1] {
        cells[cell_index(origin[0], origin[1], origin[2], dims)] = CELL_SOLID;
        return;
    }
    let div = [
        if len[0] > 1 { 2 } else { 1 },
        if len[1] > 1 { 2 } else { 1 },
        if len[2] > 1 { 2 } else { 1 },
    ];
    for i in 0..div[0] {
        let (ox, lx) = split_div(i, div[0], origin[0], len[0]);
        for j in 0..div[1] {
            let (oy, ly) = split_div(j, div[1], origin[1], len[1]);
            for k in 0..div[2] {
                let (oz, lz) = split_div(k, div[2], origin[2], len[2]);
                plot_face(cells, [ox, oy, oz], [lx, ly, lz], voxelsize, face, dims);
            }
        }
    }
}

/// Flood walk from a border cell marking every reachable non-solid
/// cell EXTERIOR with backtracking breadcrumbs (Godot `_mark_outside`;
/// the `ERR_FAIL` bounds guards become silent returns).
fn mark_outside(cells: &mut [u8], dims: [i32; 3], start: [i32; 3]) {
    let idx = cell_index(start[0], start[1], start[2], dims);
    if cells[idx] & 3 != 0 {
        return; // Nothing to do, already used and/or visited.
    }
    cells[idx] = CELL_PREV_FIRST;
    let mut p = start;
    loop {
        let ic = cell_index(p[0], p[1], p[2], dims);
        let mut c = cells[ic];
        if c & CELL_STEP_MASK == CELL_STEP_NONE {
            // Haven't been in here, mark as outside.
            c |= CELL_EXTERIOR;
        }
        if c & CELL_STEP_MASK != CELL_STEP_DONE {
            // If not done, increase step.
            c += 1 << 2;
        }
        cells[ic] = c;
        if c & CELL_STEP_MASK == CELL_STEP_DONE {
            // Go back.
            match c & CELL_PREV_MASK {
                CELL_PREV_FIRST => return,
                CELL_PREV_Y_POS => {
                    p[1] += 1;
                    if p[1] >= dims[1] {
                        return;
                    }
                }
                CELL_PREV_Y_NEG => {
                    p[1] -= 1;
                    if p[1] < 0 {
                        return;
                    }
                }
                CELL_PREV_X_POS => {
                    p[0] += 1;
                    if p[0] >= dims[0] {
                        return;
                    }
                }
                CELL_PREV_X_NEG => {
                    p[0] -= 1;
                    if p[0] < 0 {
                        return;
                    }
                }
                CELL_PREV_Z_POS => {
                    p[2] += 1;
                    if p[2] >= dims[2] {
                        return;
                    }
                }
                CELL_PREV_Z_NEG => {
                    p[2] -= 1;
                    if p[2] < 0 {
                        return;
                    }
                }
                _ => return, // ERR_FAIL(): corrupt breadcrumb
            }
            continue;
        }
        let mut next = p;
        let prev = match c & CELL_STEP_MASK {
            CELL_STEP_Y_POS => {
                next[1] += 1;
                CELL_PREV_Y_NEG
            }
            CELL_STEP_Y_NEG => {
                next[1] -= 1;
                CELL_PREV_Y_POS
            }
            CELL_STEP_X_POS => {
                next[0] += 1;
                CELL_PREV_X_NEG
            }
            CELL_STEP_X_NEG => {
                next[0] -= 1;
                CELL_PREV_X_POS
            }
            CELL_STEP_Z_POS => {
                next[2] += 1;
                CELL_PREV_Z_NEG
            }
            CELL_STEP_Z_NEG => {
                next[2] -= 1;
                CELL_PREV_Z_POS
            }
            _ => return, // ERR_FAIL(): corrupt step
        };
        if next[0] < 0
            || next[0] >= dims[0]
            || next[1] < 0
            || next[1] >= dims[1]
            || next[2] < 0
            || next[2] >= dims[2]
        {
            continue;
        }
        if cells[cell_index(next[0], next[1], next[2], dims)] & 3 != 0 {
            continue;
        }
        p = next;
        cells[cell_index(p[0], p[1], p[2], dims)] |= prev;
    }
}

/// `vert` macro from `_build_faces`: cube corner from a 3-bit index.
fn vert(m_idx: u8) -> Vector3 {
    Vector3::new(
        ((m_idx & 4) >> 2) as f32,
        ((m_idx & 2) >> 1) as f32,
        (m_idx & 1) as f32,
    )
}

/// Emits the boundary quads (two triangles each) of an interior cell
/// whose neighbor is exterior or out of bounds (Godot `_build_faces`;
/// `ERR_FAIL_INDEX` becomes a silent return).
fn build_faces(cells: &[u8], x: i32, y: i32, z: i32, dims: [i32; 3], faces: &mut Vec<Face3>) {
    if x < 0 || x >= dims[0] || y < 0 || y >= dims[1] || z < 0 || z >= dims[2] {
        return;
    }
    if cells[cell_index(x, y, z, dims)] & CELL_EXTERIOR != 0 {
        return;
    }
    const INDICES: [[u8; 4]; 6] = [
        [7, 6, 4, 5],
        [7, 3, 2, 6],
        [7, 5, 1, 3],
        [0, 2, 3, 1],
        [0, 1, 5, 4],
        [0, 4, 6, 2],
    ];
    for (i, quad) in INDICES.iter().enumerate() {
        let i = i as i32;
        let disp_x = x + if i % 3 == 0 {
            if i < 3 {
                1
            } else {
                -1
            }
        } else {
            0
        };
        let disp_y = y + if (i - 1) % 3 == 0 {
            if i < 3 {
                1
            } else {
                -1
            }
        } else {
            0
        };
        let disp_z = z + if (i - 2) % 3 == 0 {
            if i < 3 {
                1
            } else {
                -1
            }
        } else {
            0
        };
        let mut plot = false;
        if disp_x < 0 || disp_x >= dims[0] {
            plot = true;
        }
        if disp_y < 0 || disp_y >= dims[1] {
            plot = true;
        }
        if disp_z < 0 || disp_z >= dims[2] {
            plot = true;
        }
        if !plot && cells[cell_index(disp_x, disp_y, disp_z, dims)] & CELL_EXTERIOR != 0 {
            plot = true;
        }
        if !plot {
            continue;
        }
        let mut face_points = [Vector3::ZERO; 4];
        for (j, &idx) in quad.iter().enumerate() {
            face_points[j] = vert(idx) + Vector3::new(x as f32, y as f32, z as f32);
        }
        faces.push(Face3::new(face_points[0], face_points[1], face_points[2]));
        faces.push(Face3::new(face_points[2], face_points[3], face_points[0]));
    }
}

/// Creates a "wrap" that encloses the given geometry (Godot
/// `Geometry3D::wrap_geometry`): voxelizes the input faces onto an
/// adaptive grid, flood-fills the exterior, and returns the interior
/// boundary faces in global coordinates together with the voxel-size
/// length (upstream `r_error` out-param; infallible, so no `Option`).
pub fn wrap_geometry(p_array: &[Face3]) -> (Vec<Face3>, f32) {
    const MIN_SIZE: f32 = 1.0;
    const MAX_LENGTH: i32 = 20;
    let mut global_aabb = AABB::default();
    for (i, face) in p_array.iter().enumerate() {
        if i == 0 {
            global_aabb = face.get_aabb();
        } else {
            global_aabb.merge_with(face.get_aabb());
        }
    }
    global_aabb.grow_by(0.01); // Avoid numerical error.

    // Determine amount of cells in grid axis.
    let div_x = if global_aabb.size.x / MIN_SIZE < MAX_LENGTH as f32 {
        (global_aabb.size.x / MIN_SIZE) as i32 + 1
    } else {
        MAX_LENGTH
    };
    let div_y = if global_aabb.size.y / MIN_SIZE < MAX_LENGTH as f32 {
        (global_aabb.size.y / MIN_SIZE) as i32 + 1
    } else {
        MAX_LENGTH
    };
    let div_z = if global_aabb.size.z / MIN_SIZE < MAX_LENGTH as f32 {
        (global_aabb.size.z / MIN_SIZE) as i32 + 1
    } else {
        MAX_LENGTH
    };
    let mut voxelsize = global_aabb.size;
    voxelsize.x /= div_x as f32;
    voxelsize.y /= div_y as f32;
    voxelsize.z /= div_z as f32;
    let dims = [div_x, div_y, div_z];
    let mut cells = vec![0u8; (div_x as usize) * (div_y as usize) * (div_z as usize)];

    // Plot faces into cells.
    for face in p_array.iter() {
        let mut f = *face;
        for vertex in f.vertex.iter_mut() {
            *vertex -= global_aabb.position;
        }
        plot_face(
            &mut cells,
            [0, 0, 0],
            [div_x, div_y, div_z],
            voxelsize,
            &f,
            dims,
        );
    }

    // Determine which cells connect to the outside by traversing the
    // border and flood-filling.
    for i in 0..div_x {
        for j in 0..div_y {
            mark_outside(&mut cells, dims, [i, j, 0]);
            mark_outside(&mut cells, dims, [i, j, div_z - 1]);
        }
    }
    for i in 0..div_z {
        for j in 0..div_y {
            mark_outside(&mut cells, dims, [0, j, i]);
            mark_outside(&mut cells, dims, [div_x - 1, j, i]);
        }
    }
    for i in 0..div_x {
        for j in 0..div_z {
            mark_outside(&mut cells, dims, [i, 0, j]);
            mark_outside(&mut cells, dims, [i, div_y - 1, j]);
        }
    }

    // Build faces for the inside-outside cell divisors.
    let mut wrapped_faces: Vec<Face3> = Vec::new();
    for i in 0..div_x {
        for j in 0..div_y {
            for k in 0..div_z {
                build_faces(&cells, i, j, k, dims, &mut wrapped_faces);
            }
        }
    }

    // Transform face vertices to global coords.
    for face in wrapped_faces.iter_mut() {
        for vertex in face.vertex.iter_mut() {
            *vertex = *vertex * voxelsize + global_aabb.position;
        }
    }
    let error = voxelsize.length();
    (wrapped_faces, error)
}

/// 1D squared-distance transform (Felzenszwalb) in place over `n`
/// samples with element stride `stride`, starting at `base` (Godot
/// `edt` in `geometry_3d.cpp`). `n == 0` returns early: upstream's
/// `z[1]` write would be out of bounds there (UB); the `k > 0` pop
/// guard mirrors upstream's `z[0] = -BIG_VAL` floor, which makes the
/// extra pop unreachable for finite `s`.
fn edt(f: &mut [f32], base: usize, stride: usize, n: usize) {
    const BIG_VAL: f32 = 1e20;
    if n == 0 {
        return;
    }
    let mut d = vec![0.0f32; n];
    let mut v = vec![0usize; n + 1];
    let mut z = vec![0.0f32; n + 2];
    let mut k = 0usize;
    v[0] = 0;
    z[0] = -BIG_VAL;
    z[1] = BIG_VAL;
    for q in 1..n {
        let mut s = ((f[base + q * stride] + (q * q) as f32)
            - (f[base + v[k] * stride] + (v[k] * v[k]) as f32))
            / (2.0 * (q as f32 - v[k] as f32));
        while k > 0 && s <= z[k] {
            k -= 1;
            s = ((f[base + q * stride] + (q * q) as f32)
                - (f[base + v[k] * stride] + (v[k] * v[k]) as f32))
                / (2.0 * (q as f32 - v[k] as f32));
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = BIG_VAL;
    }
    k = 0;
    for (q, dq) in d.iter_mut().enumerate() {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        // Signed difference: the winning site may sit left of q (e.g.
        // a late site with f = 0 beats site 0 with f = BIG_VAL), which
        // upstream's `int` arithmetic handles and `usize` would not.
        let diff = q as i32 - v[k] as i32;
        *dq = (diff * diff) as f32 + f[base + v[k] * stride];
    }
    for (i, val) in d.into_iter().enumerate() {
        f[base + i * stride] = val;
    }
}

/// Exact euclidean distance field over a binary voxel grid (Godot
/// `Geometry3D::generate_edf`): distance in cells from every voxel to
/// the nearest solid voxel; `p_negative` inverts the solid mask.
/// Size mismatch or negative extents → empty (silent
/// `ERR_FAIL_COND_V`; upstream would index with wrapped `uint32`
/// multipliers on negative sizes).
pub fn generate_edf(p_voxels: &[bool], p_size: Vector3i, p_negative: bool) -> Vec<u32> {
    if p_size.x < 0 || p_size.y < 0 || p_size.z < 0 {
        return Vec::new();
    }
    let float_count = (p_size.x as u32)
        .wrapping_mul(p_size.y as u32)
        .wrapping_mul(p_size.z as u32) as usize;
    if p_voxels.len() != float_count {
        return Vec::new();
    }
    let mut work_memory = vec![1e20f32; float_count];
    let y_mult = p_size.x as usize;
    let z_mult = y_mult * p_size.y as usize;

    // Plot solid cells.
    for (i, &voxel) in p_voxels.iter().enumerate() {
        let mut plot = voxel;
        if p_negative {
            plot = !plot;
        }
        if plot {
            work_memory[i] = 0.0;
        }
    }

    // Process in each direction: xy->z, xz->y, yz->x.
    for i in 0..p_size.x as usize {
        for j in 0..p_size.y as usize {
            edt(&mut work_memory, i + j * y_mult, z_mult, p_size.z as usize);
        }
    }
    for i in 0..p_size.x as usize {
        for j in 0..p_size.z as usize {
            edt(&mut work_memory, i + j * z_mult, y_mult, p_size.y as usize);
        }
    }
    for i in 0..p_size.y as usize {
        for j in 0..p_size.z as usize {
            edt(
                &mut work_memory,
                i * y_mult + j * z_mult,
                1,
                p_size.x as usize,
            );
        }
    }

    work_memory.iter().map(|&w| w.sqrt() as u32).collect()
}

/// 8-bit signed distance field from two distance fields (Godot
/// `Geometry3D::generate_sdf8`): `positive - negative` clamped to
/// `i8`. Size mismatch → empty (silent `ERR_FAIL_COND_V`).
pub fn generate_sdf8(p_positive: &[u32], p_negative: &[u32]) -> Vec<i8> {
    if p_positive.len() != p_negative.len() {
        return Vec::new();
    }
    let mut sdf8 = Vec::with_capacity(p_positive.len());
    for (&pos, &neg) in p_positive.iter().zip(p_negative.iter()) {
        // Widen before subtracting: `u32::MAX` as i32 is -1, which used to
        // invert all-solid/all-empty results (CodeRabbit 4930326676).
        let diff = i64::from(pos) - i64::from(neg);
        sdf8.push(diff.clamp(-128, 127) as i8);
    }
    sdf8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::is_equal_approx;

    fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3::new(x, y, z)
    }

    /// Unit triangle in the z = 0 plane.
    fn tri() -> (Vector3, Vector3, Vector3) {
        (v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0))
    }

    #[test]
    fn ray_and_segment_vs_triangle() {
        let (v0, v1, v2) = tri();
        // Ray from above, pointing down: hits the triangle interior.
        let hit = ray_intersects_triangle(v(0.25, 0.25, 1.0), v(0.0, 0.0, -1.0), v0, v1, v2);
        let p = hit.expect("ray should hit");
        assert!(is_equal_approx(p.z, 0.0));
        // Parallel ray misses.
        let miss = ray_intersects_triangle(v(0.0, 0.0, 1.0), v(1.0, 0.0, 0.0), v0, v1, v2);
        assert!(miss.is_none());
        // Ray pointing away misses (t <= 0.00001).
        assert!(
            ray_intersects_triangle(v(0.25, 0.25, 1.0), v(0.0, 0.0, 1.0), v0, v1, v2).is_none()
        );

        // Segment crossing the plane inside the triangle.
        let s = segment_intersects_triangle(v(0.25, 0.25, 1.0), v(0.25, 0.25, -1.0), v0, v1, v2)
            .expect("segment should hit");
        assert!(is_equal_approx(s.z, 0.0));
        // Segment stopping short of the plane misses.
        assert!(
            segment_intersects_triangle(v(0.25, 0.25, 1.0), v(0.25, 0.25, 0.5), v0, v1, v2)
                .is_none()
        );
        // Segment past the triangle in-plane misses (v out of range).
        assert!(
            segment_intersects_triangle(v(2.0, 2.0, 1.0), v(2.0, 2.0, -1.0), v0, v1, v2).is_none()
        );
    }

    #[test]
    fn segment_vs_sphere() {
        // Segment through the unit sphere centered at origin.
        let (res, norm) =
            segment_intersects_sphere(v(-2.0, 0.0, 0.0), v(2.0, 0.0, 0.0), v(0.0, 0.0, 0.0), 1.0)
                .expect("should hit");
        // First hit entering the sphere.
        assert!(is_equal_approx(res.x, -1.0));
        assert!(is_equal_approx(norm.x, -1.0));
        // Degenerate segment.
        let degenerate =
            segment_intersects_sphere(v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0), 1.0);
        assert!(degenerate.is_none());
        // Segment stops before the sphere.
        assert!(segment_intersects_sphere(
            v(-2.0, 0.0, 0.0),
            v(-1.5, 0.0, 0.0),
            v(0.0, 0.0, 0.0),
            1.0
        )
        .is_none());
        // Segment passes beside the sphere.
        assert!(segment_intersects_sphere(
            v(-2.0, 5.0, 0.0),
            v(2.0, 5.0, 0.0),
            v(0.0, 0.0, 0.0),
            1.0
        )
        .is_none());
    }

    #[test]
    fn segment_vs_cylinder() {
        // Vertical segment through the z-axis cylinder r = 1, h = 2.
        let hit = segment_intersects_cylinder(v(0.0, 0.0, -3.0), v(0.0, 0.0, 3.0), 2.0, 1.0, 2)
            .expect("should hit");
        let (res, _) = hit;
        assert!(is_equal_approx(res.z, -1.0));
        // Segment far outside the radius.
        assert!(
            segment_intersects_cylinder(v(5.0, 0.0, -3.0), v(5.0, 0.0, 3.0), 2.0, 1.0, 2).is_none()
        );
        // Out-of-range axis → silent failure.
        assert!(
            segment_intersects_cylinder(v(0.0, 0.0, -3.0), v(0.0, 0.0, 3.0), 2.0, 1.0, 3).is_none()
        );
        // Degenerate segment.
        assert!(
            segment_intersects_cylinder(v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0), 2.0, 1.0, 2).is_none()
        );
    }

    #[test]
    fn segment_vs_convex_box() {
        // Unit box [-1, 1]^3 as six planes with outward normals.
        let planes = [
            Plane::from_normal_point(v(1.0, 0.0, 0.0), v(1.0, 0.0, 0.0)),
            Plane::from_normal_point(v(-1.0, 0.0, 0.0), v(-1.0, 0.0, 0.0)),
            Plane::from_normal_point(v(0.0, 1.0, 0.0), v(0.0, 1.0, 0.0)),
            Plane::from_normal_point(v(0.0, -1.0, 0.0), v(0.0, -1.0, 0.0)),
            Plane::from_normal_point(v(0.0, 0.0, 1.0), v(0.0, 0.0, 1.0)),
            Plane::from_normal_point(v(0.0, 0.0, -1.0), v(0.0, 0.0, -1.0)),
        ];
        // Segment entering through the -x face.
        let (res, norm) = segment_intersects_convex(v(-3.0, 0.0, 0.0), v(3.0, 0.0, 0.0), &planes)
            .expect("should hit");
        assert!(is_equal_approx(res.x, -1.0));
        assert!(is_equal_approx(norm.x, -1.0));
        // Segment entirely outside a face (parallel + over) misses.
        assert!(segment_intersects_convex(v(-3.0, 5.0, 0.0), v(3.0, 5.0, 0.0), &planes).is_none());
        // Degenerate segment.
        let miss = segment_intersects_convex(v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0), &planes);
        assert!(miss.is_none());
    }

    #[test]
    fn closest_points_between_segments() {
        // Perpendicular crossing segments share the origin.
        let (ps, qt) = get_closest_points_between_segments(
            v(-1.0, 0.0, 0.0),
            v(1.0, 0.0, 0.0),
            v(0.0, -1.0, 0.0),
            v(0.0, 1.0, 0.0),
        );
        assert!(ps.distance_to(qt) < 1e-5);
        assert!(ps.length() < 1e-5);
        // Parallel segments: distance = vertical gap.
        let d = get_closest_distance_between_segments(
            v(0.0, 0.0, 0.0),
            v(1.0, 0.0, 0.0),
            v(0.0, 2.0, 0.0),
            v(1.0, 2.0, 0.0),
        );
        assert!(is_equal_approx(d, 2.0));
        // Disjoint collinear segments: distance = gap along the line.
        let d = get_closest_distance_between_segments(
            v(0.0, 0.0, 0.0),
            v(1.0, 0.0, 0.0),
            v(3.0, 0.0, 0.0),
            v(4.0, 0.0, 0.0),
        );
        assert!(is_equal_approx(d, 2.0));
    }

    #[test]
    fn closest_point_capped_vs_uncapped() {
        let a = v(0.0, 0.0, 0.0);
        let b = v(1.0, 0.0, 0.0);
        // Beyond the end: capped clamps to b, uncapped projects past it.
        assert_eq!(get_closest_point_to_segment(v(2.0, 1.0, 0.0), a, b), b);
        let uncapped = get_closest_point_to_segment_uncapped(v(2.0, 1.0, 0.0), a, b);
        assert!(is_equal_approx(uncapped.x, 2.0));
        // Mid-segment: both give the projection.
        let mid = get_closest_point_to_segment(v(0.5, 3.0, 0.0), a, b);
        assert!(is_equal_approx(mid.x, 0.5));
        assert!(is_equal_approx(mid.y, 0.0));
        // Degenerate segment gives an endpoint.
        assert_eq!(get_closest_point_to_segment(v(9.0, 9.0, 9.0), a, a), a);
        let uncapped = get_closest_point_to_segment_uncapped(v(9.0, 9.0, 9.0), a, a);
        assert_eq!(uncapped, a);
    }

    #[test]
    fn point_in_triangle_and_barycentric() {
        let (v0, v1, v2) = tri();
        assert!(point_in_projected_triangle(v(0.2, 0.2, 5.0), v0, v1, v2));
        assert!(!point_in_projected_triangle(v(0.9, 0.9, 5.0), v0, v1, v2));
        assert!(!point_in_projected_triangle(v(-0.1, 0.5, 5.0), v0, v1, v2));

        let bary = triangle_get_barycentric_coords(v0, v1, v2, v(0.25, 0.25, 0.0));
        assert!(is_equal_approx(bary.x, 0.5));
        assert!(is_equal_approx(bary.y, 0.25));
        assert!(is_equal_approx(bary.z, 0.25));
        // Degenerate triangle → ZERO.
        assert_eq!(
            triangle_get_barycentric_coords(v0, v0, v0, v(1.0, 1.0, 1.0)),
            Vector3::ZERO
        );
    }

    #[test]
    fn triangle_sphere_contacts() {
        let (v0, v1, v2) = tri();
        let normal = v(0.0, 0.0, 1.0);
        // Sphere hovering over the triangle interior.
        let (tri_contact, sph_contact) =
            triangle_sphere_intersection_test(v0, v1, v2, normal, v(0.25, 0.25, 0.5), 1.0)
                .expect("should touch");
        assert!(is_equal_approx(tri_contact.z, 0.0));
        assert!(is_equal_approx(sph_contact.z, -0.5));
        // Sphere far above the plane misses.
        assert!(
            triangle_sphere_intersection_test(v0, v1, v2, normal, v(0.25, 0.25, 5.0), 1.0)
                .is_none()
        );
        // Sphere beside the triangle but within the plane band and the
        // first edge's vertex sphere: hits the vertex.
        let (tri_contact, _) =
            triangle_sphere_intersection_test(v0, v1, v2, normal, v(1.2, 0.0, 0.0), 0.5)
                .expect("should touch near vertex");
        assert!(tri_contact.distance_to(v1) < 1e-5);
    }

    #[test]
    fn clip_polygon_against_plane() {
        // Unit square in the z = 0 plane, clipped by x = 0.5 (normal +x
        // keeps the x <= 0.5 side).
        let square = [
            v(0.0, 0.0, 0.0),
            v(1.0, 0.0, 0.0),
            v(1.0, 1.0, 0.0),
            v(0.0, 1.0, 0.0),
        ];
        let plane = Plane::from_normal_point(v(1.0, 0.0, 0.0), v(0.5, 0.0, 0.0));
        let clipped = clip_polygon(&square, plane);
        assert_eq!(clipped.len(), 4);
        for p in &clipped {
            assert!(p.x <= 0.5 + CMP_POINT_IN_PLANE_EPSILON);
        }
        // Fully inside → unchanged.
        let inside_plane = Plane::from_normal_point(v(1.0, 0.0, 0.0), v(5.0, 0.0, 0.0));
        assert_eq!(clip_polygon(&square, inside_plane), square.to_vec());
        // Fully outside → empty.
        let outside_plane = Plane::from_normal_point(v(-1.0, 0.0, 0.0), v(5.0, 0.0, 0.0));
        assert!(clip_polygon(&square, outside_plane).is_empty());
        // Empty input → empty.
        assert!(clip_polygon(&[], plane).is_empty());
    }

    #[test]
    fn build_planes_families() {
        // Box: six axis planes with extent distances.
        let box_planes = build_box_planes(Vector3::new(1.0, 2.0, 3.0));
        assert_eq!(box_planes.len(), 6);
        assert_eq!(box_planes[0].normal, Vector3::new(1.0, 0.0, 0.0));
        assert!((box_planes[0].d - 1.0).abs() < 1e-6);
        assert!((box_planes[5].d - 3.0).abs() < 1e-6);
        // Cylinder: side planes + two caps; out-of-range axis → empty.
        let cyl = build_cylinder_planes(1.0, 2.0, 4, 0);
        assert_eq!(cyl.len(), 6);
        assert!(build_cylinder_planes(1.0, 2.0, 4, 3).is_empty());
        assert_eq!(cyl[4].normal, Vector3::new(1.0, 0.0, 0.0));
        assert!((cyl[4].d - 1.0).abs() < 1e-6);
        // Sphere: lons × (1 + 2×lats) planes.
        let sph = build_sphere_planes(1.0, 1, 2, 2);
        assert_eq!(sph.len(), 6); // 2 × (1 + 2×1)
        assert!(build_sphere_planes(1.0, 1, 2, 9).is_empty());
        // Capsule: sides × (1 + 2×lats) planes.
        let cap = build_capsule_planes(1.0, 2.0, 4, 1, 2);
        assert_eq!(cap.len(), 12); // 4 × (1 + 2×1)
    }

    #[test]
    fn compute_convex_mesh_points_box() {
        let planes = build_box_planes(Vector3::ONE);
        let points = compute_convex_mesh_points(&planes);
        assert_eq!(points.len(), 8, "box corners: {points:?}");
        for p in points.iter() {
            assert!((p.x.abs() - 1.0).abs() < 1e-4, "x {}", p.x);
            assert!((p.y.abs() - 1.0).abs() < 1e-4, "y {}", p.y);
            assert!((p.z.abs() - 1.0).abs() < 1e-4, "z {}", p.z);
        }
    }

    #[test]
    fn build_convex_mesh_rotated_box_is_closed() {
        // Regression (CodeRabbit 4930326658): on rotated planes the
        // 1024-scale clip arithmetic gives copies of one corner up to
        // ~1.2e-4 apart — past the 1e-5 weld — leaving extra vertices
        // and edges with `face_b = -1`. A closed box must have exactly
        // 8 vertices, 12 edges, and two incident faces per edge.
        fn rot(v: Vector3) -> Vector3 {
            // Ry(37°) then Rx(23°).
            let (sy, cy) = (37f32.to_radians().sin(), 37f32.to_radians().cos());
            let x = v.x * cy + v.z * sy;
            let z0 = -v.x * sy + v.z * cy;
            let (sx, cx) = (23f32.to_radians().sin(), 23f32.to_radians().cos());
            let y = v.y * cx - z0 * sx;
            let z = v.y * sx + z0 * cx;
            Vector3::new(x, y, z)
        }
        let planes: Vec<Plane> = build_box_planes(Vector3::ONE)
            .iter()
            .map(|p| Plane::new(rot(p.normal), p.d))
            .collect();
        let mesh = build_convex_mesh(&planes);
        assert_eq!(mesh.faces.len(), 6, "one face per box side");
        assert_eq!(mesh.vertices.len(), 8, "closed box has 8 corners");
        assert_eq!(mesh.edges.len(), 12, "closed box has 12 edges");
        for edge in mesh.edges.iter() {
            assert!(
                edge.face_a >= 0 && edge.face_a < mesh.faces.len() as i32,
                "face_a {}",
                edge.face_a
            );
            assert!(
                edge.face_b >= 0 && edge.face_b < mesh.faces.len() as i32,
                "every edge is shared by two faces, got face_b {}",
                edge.face_b
            );
            assert_ne!(edge.face_a, edge.face_b);
        }
    }

    #[test]
    fn build_convex_mesh_box() {
        let mesh = build_convex_mesh(&build_box_planes(Vector3::ONE));
        assert_eq!(mesh.faces.len(), 6, "one face per box side");
        assert_eq!(mesh.vertices.len(), 8, "deduped corners");
        assert_eq!(mesh.edges.len(), 12, "cube edge count");
        // Audit-fix regression: face ids are real face indices, not
        // local vertex slots (upstream bug), and every edge is shared
        // by exactly two distinct faces.
        for edge in mesh.edges.iter() {
            assert!(
                edge.face_a >= 0 && edge.face_a < mesh.faces.len() as i32,
                "face_a {}",
                edge.face_a
            );
            assert!(
                edge.face_b >= 0 && edge.face_b < mesh.faces.len() as i32,
                "face_b {}",
                edge.face_b
            );
            assert_ne!(edge.face_a, edge.face_b);
        }
        for face in mesh.faces.iter() {
            assert_eq!(face.indices.len(), 4, "quad side: {:?}", face.indices);
        }
    }

    #[test]
    fn optimize_vertices_remap() {
        // Sparse first-seen order + one unreferenced vertex to drop.
        let mut mesh = MeshData {
            faces: vec![
                MeshFace {
                    plane: Plane::new(Vector3::new(0.0, 1.0, 0.0), 1.0),
                    indices: vec![2, 0, 1],
                },
                MeshFace {
                    plane: Plane::new(Vector3::new(0.0, -1.0, 0.0), 1.0),
                    indices: vec![0, 2, 3],
                },
            ],
            edges: vec![MeshEdge {
                vertex_a: 3,
                vertex_b: 1,
                face_a: 0,
                face_b: 1,
            }],
            vertices: vec![
                Vector3::new(0.0, 0.0, 0.0),
                Vector3::new(1.0, 0.0, 0.0),
                Vector3::new(0.0, 0.0, 1.0),
                Vector3::new(1.0, 0.0, 1.0),
                Vector3::new(9.0, 9.0, 9.0), // never referenced
            ],
        };
        mesh.optimize_vertices();
        // First-seen: 2→0, 0→1, 1→2, then 3→3.
        assert_eq!(mesh.faces[0].indices, vec![0, 1, 2]);
        assert_eq!(mesh.faces[1].indices, vec![1, 0, 3]);
        assert_eq!(mesh.edges[0].vertex_a, 3);
        assert_eq!(mesh.edges[0].vertex_b, 2);
        assert_eq!(mesh.vertices.len(), 4, "unreferenced vertex dropped");
        assert_eq!(mesh.vertices[0], Vector3::new(0.0, 0.0, 1.0));
        assert_eq!(mesh.vertices[3], Vector3::new(1.0, 0.0, 1.0));
    }

    #[test]
    fn tetrahedralize_delaunay_flat_indices() {
        let pts = [
            Vector3::new(-1.0, -1.0, -1.0),
            Vector3::new(1.0, -1.0, -1.0),
            Vector3::new(1.0, 1.0, -1.0),
            Vector3::new(-1.0, 1.0, -1.0),
            Vector3::new(0.0, 0.0, 1.0),
        ];
        let flat = tetrahedralize_delaunay(&pts);
        assert!(!flat.is_empty());
        assert_eq!(flat.len() % 4, 0, "flat quadruples: {flat:?}");
        for &idx in flat.iter() {
            assert!(
                idx >= 0 && (idx as usize) < pts.len(),
                "index {idx} out of range"
            );
        }
    }

    /// Unit-cube surface as 12 triangles (quad → two tris per face).
    fn cube_surface() -> Vec<Face3> {
        let s = [
            Vector3::new(0.0, 0.0, 0.0),
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(1.0, 1.0, 0.0),
            Vector3::new(0.0, 1.0, 0.0),
            Vector3::new(0.0, 0.0, 1.0),
            Vector3::new(1.0, 0.0, 1.0),
            Vector3::new(1.0, 1.0, 1.0),
            Vector3::new(0.0, 1.0, 1.0),
        ];
        let quads = [
            [0usize, 3, 2, 1],
            [4, 5, 6, 7],
            [0, 1, 5, 4],
            [3, 7, 6, 2],
            [0, 4, 7, 3],
            [1, 2, 6, 5],
        ];
        let mut faces = Vec::new();
        for q in quads.iter() {
            faces.push(Face3::new(s[q[0]], s[q[1]], s[q[2]]));
            faces.push(Face3::new(s[q[2]], s[q[3]], s[q[0]]));
        }
        faces
    }

    #[test]
    fn wrap_geometry_cube() {
        let (wrapped, error) = wrap_geometry(&cube_surface());
        assert!(!wrapped.is_empty(), "wrap must produce faces");
        assert!(error > 0.0, "voxel diagonal is the r_error value");
        // The wrapped surface stays within the grown input AABB
        // (±0.02 = the 0.01 grow plus one voxel of slack).
        for face in wrapped.iter() {
            for v in face.vertex.iter() {
                assert!((-0.02..=1.02).contains(&v.x), "x {}", v.x);
                assert!((-0.02..=1.02).contains(&v.y), "y {}", v.y);
                assert!((-0.02..=1.02).contains(&v.z), "z {}", v.z);
            }
        }
    }

    #[test]
    fn wrap_geometry_empty() {
        // Empty input: single-cell grid, everything exterior → no faces.
        let (wrapped, _) = wrap_geometry(&[]);
        assert!(wrapped.is_empty());
    }

    #[test]
    fn generate_edf_and_sdf8() {
        // 3×1×1 line with the solid cell at x=0 → distances 0,1,2.
        let voxels = [true, false, false];
        let edf = generate_edf(&voxels, Vector3i::new(3, 1, 1), false);
        assert_eq!(edf, vec![0, 1, 2]);
        // negative=true inverts the mask → solid at x=1 and x=2, so
        // the nearest-solid distances are 1,0,0.
        let edf_neg = generate_edf(&voxels, Vector3i::new(3, 1, 1), true);
        assert_eq!(edf_neg, vec![1, 0, 0]);
        // Size mismatch → empty.
        assert!(generate_edf(&voxels, Vector3i::new(4, 1, 1), false).is_empty());
        // sdf8 = clamp(pos - neg, -128, 127).
        let sdf = generate_sdf8(&[0, 1, 4], &[4, 1, 0]);
        assert_eq!(sdf, vec![-4, 0, 4]);
        assert!(generate_sdf8(&[1], &[1, 2]).is_empty());
    }

    #[test]
    fn convex_mesh_seed_quad_covers_large_hulls() {
        // regression (CodeRabbit #4915157373): fixed ±1024 seed quad
        // truncated side faces of a (2048,1,1) box.
        let planes = build_box_planes(v(2048.0, 1.0, 1.0));
        let mesh = build_convex_mesh(&planes);
        assert_eq!(mesh.faces.len(), 6, "faces: {:?}", mesh.faces.len());
        let max_x = mesh.vertices.iter().fold(0.0f32, |m, p| m.max(p.x.abs()));
        assert!(
            max_x > 2047.0,
            "side faces stop at {max_x}, expected reach ±2048"
        );
        for p in &mesh.vertices {
            assert!(p.x.abs() <= 2048.0 + 1e-3, "x outside hull: {}", p.x);
        }
    }

    #[test]
    fn convex_mesh_clips_near_parallel_plane() {
        // regression (CodeRabbit #4915157390): dot>0.95 filter skipped
        // (0.96,0.28,0)·p <= 1, leaving vertices that violate it.
        let mut planes = build_box_planes(Vector3::ONE);
        planes.push(Plane::new(v(0.96, 0.28, 0.0).normalized(), 1.0));
        let mesh = build_convex_mesh(&planes);
        assert!(mesh.faces.len() >= 7, "faces: {}", mesh.faces.len());
        let cut = Plane::new(v(0.96, 0.28, 0.0).normalized(), 1.0);
        for p in &mesh.vertices {
            assert!(
                cut.distance_to(*p) <= 1e-4,
                "vertex {p:?} violates cutting plane by {}",
                cut.distance_to(*p)
            );
        }
    }

    #[test]
    fn convex_mesh_weld_keeps_thin_hull_corners_distinct() {
        // regression (CodeRabbit #4915157409): 1e-3 weld merged corners
        // 5e-4 apart on a (1,1,0.00025) slab → repeated ring indices.
        let planes = build_box_planes(v(1.0, 1.0, 0.00025));
        let mesh = build_convex_mesh(&planes);
        assert_eq!(mesh.faces.len(), 6, "faces: {}", mesh.faces.len());
        for f in &mesh.faces {
            assert!(f.indices.len() >= 3, "degenerate ring: {:?}", f.indices);
            for w in f.indices.windows(2) {
                assert_ne!(w[0], w[1], "repeated index in ring {:?}", f.indices);
            }
            let n = f.indices.len();
            assert_ne!(f.indices[0], f.indices[n - 1], "closed repeat");
            // No zero-length edges.
            for w in f.indices.windows(2) {
                let a = mesh.vertices[w[0] as usize];
                let b = mesh.vertices[w[1] as usize];
                assert!(a.distance_to(b) > 1e-6, "zero-length edge {a:?} {b:?}");
            }
        }
    }

    #[test]
    fn generate_sdf8_widens_before_subtracting() {
        // Regression (CodeRabbit 4930326676): `u32::MAX` cast to i32 is
        // -1, which inverted all-solid/all-empty cells.
        // All-solid pair: positive = 0, negative = u32::MAX → -128.
        assert_eq!(generate_sdf8(&[0], &[u32::MAX]), vec![-128]);
        // All-empty pair: positive = u32::MAX, negative = 0 → +127.
        assert_eq!(generate_sdf8(&[u32::MAX], &[0]), vec![127]);
        // Small distances keep their exact values.
        assert_eq!(generate_sdf8(&[10, 3], &[4, 3]), vec![6, 0]);
        assert_eq!(generate_sdf8(&[2, 9], &[5, 20]), vec![-3, -11]);
    }
}
