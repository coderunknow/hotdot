//! Port of Godot `core/math/delaunay_3d.h` — `Delaunay3D::tetrahedralize`,
//! a Bowyer–Watson tetrahedralization with a 16³ acceleration grid.
//!
//! Documented deviations from upstream: the R128 fixed-point backend
//! (`thirdparty/misc/r128.h`) is replaced by `f64` — inputs are first
//! quantized to a 16-bit grid and the containment slack is `1e-10`,
//! both far inside f64 precision (~1e-15 relative); the intrusive
//! `List`/`memnew` structures become an `Option`-slotted `Vec` arena
//! with cell vectors (creation-order iteration matches upstream list
//! order, so output order is deterministic).

use std::collections::HashMap;

use crate::aabb::AABB;
use crate::plane::Plane;
use crate::vector3::{Vector3, Vector3i};

const ACCEL_GRID_SIZE: i32 = 16;
/// A power of two smaller than the 23 bit significand of a float.
const QUANTIZATION_MAX: i32 = 1 << 16;

const TRIANGLE_ORDER: [[usize; 3]; 4] = [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]];

/// Godot `Delaunay3D` namespace (static-only class).
pub struct Delaunay3D;

/// One tetrahedron of the triangulation (Godot
/// `Delaunay3D::OutputSimplex`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputSimplex {
    /// Vertex indices into the input point set (unordered).
    pub points: [u32; 4],
}

/// Working simplex: four point indices, its circum-sphere (f64, see
/// module doc), and the acceleration-grid cells it occupies.
#[derive(Debug, Clone)]
struct Simplex {
    points: [u32; 4],
    circum_center: [f64; 3],
    circum_r2: f64,
    grid_positions: Vec<Vector3i>,
}

impl Simplex {
    fn new(a: u32, b: u32, c: u32, d: u32) -> Self {
        Simplex {
            points: [a, b, c, d],
            circum_center: [0.0; 3],
            circum_r2: 0.0,
            grid_positions: Vec::new(),
        }
    }
}

/// Boundary triangle with sorted indices + reuse "bad" flag (Godot
/// `Delaunay3D::Triangle`; the map key covers only the three indices).
#[derive(Debug, Clone, Copy)]
struct Triangle {
    triangle: [u32; 3],
    bad: bool,
}

impl Triangle {
    fn new(mut a: u32, mut b: u32, mut c: u32) -> Self {
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        if b > c {
            std::mem::swap(&mut b, &mut c);
        }
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        Triangle {
            triangle: [a, b, c],
            bad: false,
        }
    }
}

/// Circumsphere of the simplex's four points. The only part of the
/// algorithm where there may be precision errors — upstream runs it in
/// R128; f64 suffices for the quantized inputs (module doc).
fn circum_sphere_compute(points: &[Vector3], simplex: &mut Simplex) {
    let v0 = points[simplex.points[0] as usize];
    let v1 = points[simplex.points[1] as usize];
    let v2 = points[simplex.points[2] as usize];
    let v3 = points[simplex.points[3] as usize];
    let (v0_x, v0_y, v0_z) = (v0.x as f64, v0.y as f64, v0.z as f64);
    let (v1_x, v1_y, v1_z) = (v1.x as f64, v1.y as f64, v1.z as f64);
    let (v2_x, v2_y, v2_z) = (v2.x as f64, v2.y as f64, v2.z as f64);
    let (v3_x, v3_y, v3_z) = (v3.x as f64, v3.y as f64, v3.z as f64);

    // The rows of the "unrolled" 3x3 matrix.
    let row1_x = v1_x - v0_x;
    let row1_y = v1_y - v0_y;
    let row1_z = v1_z - v0_z;
    let row2_x = v2_x - v0_x;
    let row2_y = v2_y - v0_y;
    let row2_z = v2_z - v0_z;
    let row3_x = v3_x - v0_x;
    let row3_y = v3_y - v0_y;
    let row3_z = v3_z - v0_z;

    let sq_length1 = row1_x * row1_x + row1_y * row1_y + row1_z * row1_z;
    let sq_length2 = row2_x * row2_x + row2_y * row2_y + row2_z * row2_z;
    let sq_length3 = row3_x * row3_x + row3_y * row3_y + row3_z * row3_z;

    // Determinant of said matrix, then the tetrahedron volume.
    let determinant = row1_x * (row2_y * row3_z - row3_y * row2_z)
        - row2_x * (row1_y * row3_z - row3_y * row1_z)
        + row3_x * (row1_y * row2_z - row2_y * row1_z);
    let volume = determinant / 6.0;
    let i12volume = 1.0 / (volume * 12.0);

    let center_x = v0_x
        + i12volume
            * ((row2_y * row3_z - row3_y * row2_z) * sq_length1
                - (row1_y * row3_z - row3_y * row1_z) * sq_length2
                + (row1_y * row2_z - row2_y * row1_z) * sq_length3);
    let center_y = v0_y
        + i12volume
            * (-(row2_x * row3_z - row3_x * row2_z) * sq_length1
                + (row1_x * row3_z - row3_x * row1_z) * sq_length2
                - (row1_x * row2_z - row2_x * row1_z) * sq_length3);
    let center_z = v0_z
        + i12volume
            * ((row2_x * row3_y - row3_x * row2_y) * sq_length1
                - (row1_x * row3_y - row3_x * row1_y) * sq_length2
                + (row1_x * row2_y - row2_x * row1_y) * sq_length3);

    // Once the center is known, the radius is the distance to any vertex.
    let rel1_x = center_x - v0_x;
    let rel1_y = center_y - v0_y;
    let rel1_z = center_z - v0_z;

    simplex.circum_center = [center_x, center_y, center_z];
    simplex.circum_r2 = rel1_x * rel1_x + rel1_y * rel1_y + rel1_z * rel1_z;
}

/// Strict circum-sphere containment test (Godot `simplex_contains`).
fn simplex_contains(points: &[Vector3], simplex: &Simplex, vertex: u32) -> bool {
    let v = points[vertex as usize];
    let rel2_x = simplex.circum_center[0] - v.x as f64;
    let rel2_y = simplex.circum_center[1] - v.y as f64;
    let rel2_z = simplex.circum_center[2] - v.z as f64;
    let radius2 = rel2_x * rel2_x + rel2_y * rel2_y + rel2_z * rel2_z;
    // When this tolerance is too big, it can result in overlapping
    // simplices. When it's too small, large amounts of planar
    // simplices are created.
    radius2 < (simplex.circum_r2 - 0.0000000001)
}

/// True when any face-plane of the simplex passes within 0.001 of the
/// opposite vertex (Godot `simplex_is_coplanar`).
fn simplex_is_coplanar(points: &[Vector3], simplex: &Simplex) -> bool {
    // Checking every possible distance like this is overkill, but only
    // checking one is not enough. If the simplex is almost planar the
    // face vectors can be practically collinear, which makes Plane
    // unreliable.
    for i in 0..4 {
        let p = Plane::from_points(
            points[simplex.points[i] as usize],
            points[simplex.points[(i + 1) % 4] as usize],
            points[simplex.points[(i + 2) % 4] as usize],
        );
        // This tolerance should not be smaller than the one used with
        // Plane::has_point() when creating the LightmapGI probe BSP tree.
        if p.distance_to(points[simplex.points[(i + 3) % 4] as usize])
            .abs()
            < 0.001
        {
            return true;
        }
    }
    false
}

impl Delaunay3D {
    /// Tetrahedralizes `points` (Godot `Delaunay3D::tetrahedralize`).
    /// Duplicate quantized points are skipped; coplanar or
    /// root-touching simplices are filtered from the output.
    pub fn tetrahedralize(p_points: &[Vector3]) -> Vec<OutputSimplex> {
        let point_count = p_points.len() as u32;
        let mut points: Vec<Vector3> = Vec::with_capacity(p_points.len() + 4);
        let proportions;
        {
            let mut rect = AABB::default();
            for (i, &point) in p_points.iter().enumerate() {
                if i == 0 {
                    rect.position = point;
                } else {
                    rect.expand_to(point);
                }
            }
            let longest_axis = rect.size[rect.get_longest_axis_index()];
            proportions = Vector3::new(longest_axis, longest_axis, longest_axis) / rect.size;

            for &src in p_points.iter() {
                // Scale points to the unit cube to better utilize f64
                // precision and quantize to stabilize triangulation
                // over a wide range of distances.
                let scaled = (src - rect.position) / longest_axis * QUANTIZATION_MAX as f32;
                points.push(Vector3::from(Vector3i::from(scaled)) / QUANTIZATION_MAX as f32);
            }

            const DELTA_MAX: f32 = core::f32::consts::SQRT_2 * 100.0;
            let center = Vector3::new(0.5, 0.5, 0.5);

            // The larger the root simplex is, the more likely it is
            // that the triangulation is convex. If it's not absolutely
            // huge, there can be missing simplices for the outermost
            // faces of the point cloud at low point densities.
            points.push(center + Vector3::new(0.0, 1.0, 0.0) * DELTA_MAX);
            points.push(center + Vector3::new(0.0, -1.0, 1.0) * DELTA_MAX);
            points.push(center + Vector3::new(1.0, -1.0, -1.0) * DELTA_MAX);
            points.push(center + Vector3::new(-1.0, -1.0, -1.0) * DELTA_MAX);
        }

        // Acceleration grid: cell → simplex indices (upstream holds
        // intrusive list elements; within-cell order is irrelevant to
        // the Bowyer–Watson set).
        let cell_count = (ACCEL_GRID_SIZE as usize).pow(3);
        let mut acceleration_grid: Vec<Vec<usize>> = vec![Vec::new(); cell_count];
        let cell = |x: i32, y: i32, z: i32| -> usize {
            ((x as usize * ACCEL_GRID_SIZE as usize + y as usize) * ACCEL_GRID_SIZE as usize)
                + z as usize
        };

        let mut simplices: Vec<Option<Simplex>> = Vec::new();
        {
            // Create the root simplex spanning all input points.
            let root_idx = simplices.len();
            // Root simplex references the four synthetic points that
            // follow the input pool (upstream writes `point_count + 0`
            // for the first index).
            let mut root = Simplex::new(
                point_count,
                point_count + 1,
                point_count + 2,
                point_count + 3,
            );
            for x in 0..ACCEL_GRID_SIZE {
                for y in 0..ACCEL_GRID_SIZE {
                    for z in 0..ACCEL_GRID_SIZE {
                        acceleration_grid[cell(x, y, z)].push(root_idx);
                        root.grid_positions.push(Vector3i::new(x, y, z));
                    }
                }
            }
            circum_sphere_compute(&points, &mut root);
            simplices.push(Some(root));
        }

        let mut triangles_inserted: HashMap<[u32; 3], usize> = HashMap::new();
        let mut triangles: Vec<Triangle> = Vec::new();

        // Last input index per point (CodeRabbit 4930326632): the old
        // forward scan was O(n²) — ~1.25B equality checks for 50k distinct
        // sites. One pass records the last occurrence; the main loop keeps
        // its original order and processes only indices that still hold the
        // record (later duplicates win, upstream semantics). f32 `==`
        // semantics are preserved: -0.0 and +0.0 share a normalized key,
        // and NaN never equals anything so NaN points bypass the map.
        fn point_key(p: Vector3) -> [u32; 3] {
            let norm = |v: f32| {
                if v == 0.0 {
                    0.0f32.to_bits()
                } else {
                    v.to_bits()
                }
            };
            [norm(p.x), norm(p.y), norm(p.z)]
        }
        let is_nan = |p: Vector3| p.x.is_nan() || p.y.is_nan() || p.z.is_nan();
        let mut last_index: HashMap<[u32; 3], usize> = HashMap::with_capacity(point_count as usize);
        for (i, &p) in points[..point_count as usize].iter().enumerate() {
            if !is_nan(p) {
                last_index.insert(point_key(p), i);
            }
        }

        for i in 0..point_count {
            // Skip points whose position duplicates a later point (the
            // later one is processed instead, upstream semantics).
            let p = points[i as usize];
            if !is_nan(p) && last_index.get(&point_key(p)) != Some(&(i as usize)) {
                continue;
            }

            let grid_pos =
                Vector3i::from(points[i as usize] * proportions * ACCEL_GRID_SIZE as f32)
                    .clampi(0, ACCEL_GRID_SIZE - 1);

            // Scan the point's cell; simplices containing the point are
            // deleted mid-walk (snapshot keeps the walk stable).
            let members = acceleration_grid[cell(grid_pos.x, grid_pos.y, grid_pos.z)].clone();
            for simplex_idx in members {
                let hit = simplices[simplex_idx]
                    .as_ref()
                    .is_some_and(|s| simplex_contains(&points, s, i));
                if !hit {
                    continue;
                }
                let simplex = simplices[simplex_idx].take().unwrap();
                for order in TRIANGLE_ORDER.iter() {
                    let t = Triangle::new(
                        simplex.points[order[0]],
                        simplex.points[order[1]],
                        simplex.points[order[2]],
                    );
                    if let Some(&p) = triangles_inserted.get(&t.triangle) {
                        // Bowyer–Watson: triangles shared by any
                        // retriangulated simplex are never reused.
                        triangles[p].bad = true;
                    } else {
                        triangles_inserted.insert(t.triangle, triangles.len());
                        triangles.push(t);
                    }
                }
                for gp in simplex.grid_positions {
                    let list = &mut acceleration_grid[cell(gp.x, gp.y, gp.z)];
                    if let Some(pos) = list.iter().position(|&s| s == simplex_idx) {
                        list.remove(pos);
                    }
                }
            }

            for triangle in triangles.iter_mut() {
                if triangle.bad {
                    continue;
                }
                let mut new_simplex = Simplex::new(
                    triangle.triangle[0],
                    triangle.triangle[1],
                    triangle.triangle[2],
                    i,
                );
                circum_sphere_compute(&points, &mut new_simplex);
                let center = Vector3::new(
                    new_simplex.circum_center[0] as f32,
                    new_simplex.circum_center[1] as f32,
                    new_simplex.circum_center[2] as f32,
                );
                let radius2 = new_simplex.circum_r2.sqrt() as f32 + 0.0001;
                let extents = Vector3::new(radius2, radius2, radius2);
                let from =
                    Vector3i::from((center - extents) * proportions * ACCEL_GRID_SIZE as f32)
                        .clampi(0, ACCEL_GRID_SIZE - 1);
                let to = Vector3i::from((center + extents) * proportions * ACCEL_GRID_SIZE as f32)
                    .clampi(0, ACCEL_GRID_SIZE - 1);
                let new_idx = simplices.len();
                simplices.push(Some(new_simplex));
                let registered = simplices[new_idx].as_mut().unwrap();
                for x in from.x..=to.x {
                    for y in from.y..=to.y {
                        for z in from.z..=to.z {
                            acceleration_grid[cell(x, y, z)].push(new_idx);
                            registered.grid_positions.push(Vector3i::new(x, y, z));
                        }
                    }
                }
            }

            triangles.clear();
            triangles_inserted.clear();
        }

        // Keep only simplices made of real input points that are not
        // coplanar (upstream filters the root-touching ones first).
        let mut ret_simplices = Vec::new();
        for simplex in simplices.into_iter().flatten() {
            let invalid = simplex.points.iter().any(|&p| p >= point_count);
            if invalid || simplex_is_coplanar(p_points, &simplex) {
                continue;
            }
            ret_simplices.push(OutputSimplex {
                points: simplex.points,
            });
        }
        ret_simplices
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn cube_points() -> Vec<Vector3> {
        let mut pts = Vec::new();
        for x in [-1.0f32, 1.0] {
            for y in [-1.0f32, 1.0] {
                for z in [-1.0f32, 1.0] {
                    pts.push(Vector3::new(x, y, z));
                }
            }
        }
        pts
    }

    /// Output indices are input-array positions; compare the geometric
    /// content (sorted vertex coordinates per simplex, normalized so
    /// -0.0 == 0.0) so streams with different array layouts can be
    /// equated.
    fn geometric_simplices(pts: &[Vector3], out: &[OutputSimplex]) -> Vec<Vec<[f32; 3]>> {
        let norm = |v: f32| if v == 0.0 { 0.0 } else { v };
        let mut geom: Vec<Vec<[f32; 3]>> = out
            .iter()
            .map(|s| {
                let mut q: Vec<[f32; 3]> = s
                    .points
                    .iter()
                    .map(|&i| {
                        let p = pts[i as usize];
                        [norm(p.x), norm(p.y), norm(p.z)]
                    })
                    .collect();
                q.sort_by(|a, b| {
                    a[0].partial_cmp(&b[0])
                        .unwrap()
                        .then(a[1].partial_cmp(&b[1]).unwrap())
                        .then(a[2].partial_cmp(&b[2]).unwrap())
                });
                q
            })
            .collect();
        geom.sort_by(|a, b| {
            for (x, y) in a.iter().zip(b.iter()) {
                let ord = x[0]
                    .partial_cmp(&y[0])
                    .unwrap()
                    .then(x[1].partial_cmp(&y[1]).unwrap())
                    .then(x[2].partial_cmp(&y[2]).unwrap());
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
            std::cmp::Ordering::Equal
        });
        geom
    }

    #[test]
    fn duplicate_points_keep_last_occurrence() {
        // Regression (CodeRabbit 4930326632): last-occurrence dedup via
        // the new index map must yield the same geometry as processing
        // the deduped sequence directly. -0.0 duplicates 0.0 under f32
        // `==`, so the normalized key must too. (Array layouts differ —
        // the duplicate occupies an extra slot — hence geometric compare.)
        let a = Vector3::new(0.0, 0.0, 0.0);
        let b = Vector3::new(1.0, 0.0, 0.0);
        let c = Vector3::new(0.0, 1.0, 0.0);
        let d = Vector3::new(0.0, 0.0, 1.0);
        let e = Vector3::new(1.0, 1.0, 0.0);

        let with_dup = [a, b, c, d, e, Vector3::new(-0.0, 0.0, 0.0)];
        // `a` is processed last in both streams.
        let deduped = [b, c, d, e, a];
        let out_dup = Delaunay3D::tetrahedralize(&with_dup);
        let out_control = Delaunay3D::tetrahedralize(&deduped);
        assert!(!out_control.is_empty(), "control must tetrahedralize");
        assert_eq!(
            geometric_simplices(&with_dup, &out_dup),
            geometric_simplices(&deduped, &out_control)
        );
        // Geometry alone cannot tell index 5 from index 0 (identical
        // coordinates): the output must reference the LAST occurrence
        // and never the dropped first one (CodeRabbit duplicate-point
        // finding).
        let used: std::collections::HashSet<u32> = out_dup
            .iter()
            .flat_map(|s| s.points.iter())
            .copied()
            .collect();
        assert!(used.contains(&5), "must keep the last occurrence (index 5)");
        assert!(
            !used.contains(&0),
            "must drop the first occurrence (index 0)"
        );
    }

    #[test]
    fn nan_points_do_not_break_dedup() {
        // NaN never equals anything: it must bypass the dedup map exactly
        // as the old scan did (no skip of the *other* points, no panic).
        // NaN input still degrades the circum-sphere math upstream-style,
        // so only crash-freedom is asserted here.
        let mut pts = cube_points();
        pts.push(Vector3::new(f32::NAN, 0.0, 0.0));
        let _ = Delaunay3D::tetrahedralize(&pts);
    }

    #[test]
    fn tetrahedralize_cube() {
        let pts = cube_points();
        let result = Delaunay3D::tetrahedralize(&pts);
        assert!(!result.is_empty(), "cube must tetrahedralize");
        let mut seen = HashSet::new();
        for simplex in result.iter() {
            // All indices valid, distinct, and unique across output.
            let mut key = simplex.points;
            for &p in key.iter() {
                assert!((p as usize) < pts.len(), "index {p} out of range");
            }
            key.sort_unstable();
            for w in key.windows(2) {
                assert_ne!(w[0], w[1], "duplicate vertex in {key:?}");
            }
            assert!(seen.insert(key), "duplicate simplex {key:?}");
            // No input point strictly inside the circum-sphere
            // (Delaunay property; 1e-3 slack covers the 16-bit input
            // quantization, whose error is ~1.5e-5).
            let mut probe = Simplex::new(
                simplex.points[0],
                simplex.points[1],
                simplex.points[2],
                simplex.points[3],
            );
            circum_sphere_compute(&pts, &mut probe);
            for (j, p) in pts.iter().enumerate() {
                if simplex.points.contains(&(j as u32)) {
                    continue;
                }
                let rel_x = probe.circum_center[0] - p.x as f64;
                let rel_y = probe.circum_center[1] - p.y as f64;
                let rel_z = probe.circum_center[2] - p.z as f64;
                let r2 = rel_x * rel_x + rel_y * rel_y + rel_z * rel_z;
                assert!(
                    r2 >= probe.circum_r2 - 1e-3,
                    "point {p:?} inside circum-sphere of {simplex:?}"
                );
            }
        }
    }

    #[test]
    fn tetrahedralize_planar_and_empty() {
        // A flat cloud: every input-only simplex is coplanar and gets
        // filtered → empty output (root simplices are rejected by the
        // point-count check).
        let flat: Vec<Vector3> = [
            (0.0, 0.0),
            (1.0, 0.0),
            (1.0, 1.0),
            (0.0, 1.0),
            (0.5, 0.25),
            (0.25, 0.75),
        ]
        .iter()
        .map(|&(x, y)| Vector3::new(x, y, 0.0))
        .collect();
        assert!(Delaunay3D::tetrahedralize(&flat).is_empty());
        // Empty input → empty output.
        assert!(Delaunay3D::tetrahedralize(&[]).is_empty());
    }
}
