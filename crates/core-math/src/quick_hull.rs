//! Port of Godot `core/math/quick_hull.{h,cpp}` — `QuickHull::build`,
//! the incremental convex hull of a point cloud into [`MeshData`].
//!
//! Porting conventions: upstream `Error` returns become `Option`
//! (`None` = `ERR_CANT_CREATE` on a degenerate point set, or the
//! unreachable `ERR_BUG` "no point outside" branch); the
//! `debug_stop_after` debug hook is not ported; Godot `List` semantics
//! are reimplemented as a `Vec` with a partition invariant (faces with
//! no pending points sit at the front, the working face at the back);
//! edge maps are `BTreeMap` so mesh ordering is deterministic across
//! runs (upstream `HashMap` iteration order is arbitrary).

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::aabb::AABB;
use crate::geometry3d::{MeshData, MeshEdge, MeshFace};
use crate::math::{CMP_EPSILON, UNIT_EPSILON};
use crate::plane::Plane;
use crate::vector3::Vector3;

/// Godot `QuickHull` namespace (static-only class).
pub struct QuickHull;

/// Working face during hull expansion (Godot `QuickHull::Face`).
#[derive(Debug, Clone)]
struct Face {
    plane: Plane,
    vertices: [i32; 3],
    points_over: Vec<i32>,
}

impl Face {
    fn new(plane: Plane, vertices: [i32; 3]) -> Self {
        Face {
            plane,
            vertices,
            points_over: Vec::new(),
        }
    }
}

/// Undirected edge key with sorted endpoints (Godot `QuickHull::Edge`
/// swaps the pair in its constructor so `vertices[0] <= vertices[1]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Edge {
    a: i32,
    b: i32,
}

impl Edge {
    fn new(a: i32, b: i32) -> Self {
        if a > b {
            Edge { a: b, b: a }
        } else {
            Edge { a, b }
        }
    }
}

/// Left/right face incidences of an edge (Godot `FaceConnect`; the
/// side assignment follows whether the unsorted endpoint `a` survived
/// the sort into `Edge::a`).
#[derive(Debug, Default, Clone, Copy)]
struct FaceConnect {
    left: Option<usize>,
    right: Option<usize>,
}

/// Bit key for snapped-point deduplication; `-0.0` and `0.0` must map
/// to the same key.
fn fbits(v: f32) -> u32 {
    if v == 0.0 {
        0.0f32.to_bits()
    } else {
        v.to_bits()
    }
}

impl QuickHull {
    /// Builds the convex hull of `points` (Godot `QuickHull::build`).
    /// Returns `None` when the point set is degenerate (empty or all
    /// points equal → upstream `ERR_CANT_CREATE`).
    pub fn build(points: &[Vector3]) -> Option<MeshData> {
        /* CREATE AABB VOLUME */
        let mut aabb = AABB::default();
        for (i, &p) in points.iter().enumerate() {
            if i == 0 {
                aabb.position = p;
            } else {
                aabb.expand_to(p);
            }
        }
        if aabb.size == Vector3::ZERO {
            return None;
        }

        // Snap-dedupe: only the first occurrence of a snapped point is
        // valid (upstream `valid_cache`).
        let mut valid_points = Vec::with_capacity(points.len());
        let mut valid_cache: HashSet<[u32; 3]> = HashSet::new();
        for &p in points {
            let sp = p.snappedf(0.0001);
            let key = [fbits(sp.x), fbits(sp.y), fbits(sp.z)];
            valid_points.push(valid_cache.insert(key));
        }

        /* CREATE INITIAL SIMPLEX */
        let longest_axis = aabb.get_longest_axis_index();
        // First two vertices are the most distant along that axis.
        let mut simplex = [0usize; 4];
        {
            let (mut max, mut min) = (0.0f32, 0.0f32);
            for (i, &valid) in valid_points.iter().enumerate() {
                if !valid {
                    continue;
                }
                let d = points[i][longest_axis];
                if i == 0 || d < min {
                    simplex[0] = i;
                    min = d;
                }
                if i == 0 || d > max {
                    simplex[1] = i;
                    max = d;
                }
            }
        }

        // Third vertex: furthest from the line through the first two.
        {
            let mut maxd = 0.0;
            let rel12 = points[simplex[0]] - points[simplex[1]];
            for (i, &valid) in valid_points.iter().enumerate() {
                if !valid {
                    continue;
                }
                let n = rel12
                    .cross(points[simplex[0]] - points[i])
                    .cross(rel12)
                    .normalized();
                let d = (n.dot(points[simplex[0]]) - n.dot(points[i])).abs();
                if i == 0 || d > maxd {
                    maxd = d;
                    simplex[2] = i;
                }
            }
            // Reject inputs whose points are all collinear: no third
            // vertex off the seed line (CR #4915157443). Non-finite
            // maxd covers NaN distances from zero-length normals.
            if !maxd.is_finite() || maxd <= CMP_EPSILON {
                return None;
            }
        }

        // Fourth vertex: furthest from the simplex plane.
        {
            let mut maxd = 0.0;
            let plane =
                Plane::from_points(points[simplex[0]], points[simplex[1]], points[simplex[2]]);
            for (i, &valid) in valid_points.iter().enumerate() {
                if !valid {
                    continue;
                }
                let d = plane.distance_to(points[i]).abs();
                if i == 0 || d > maxd {
                    maxd = d;
                    simplex[3] = i;
                }
            }
            // Reject planar inputs: no fourth vertex off the seed plane
            // would leave repeated vertices in the faces (CR #4915157443).
            if !maxd.is_finite() || maxd <= CMP_EPSILON {
                return None;
            }
        }

        // Center of the simplex — a point guaranteed inside the hull.
        let mut center = Vector3::ZERO;
        for &idx in simplex.iter() {
            center += points[idx];
        }
        center /= 4.0;

        /* ADD FACES */
        const FACE_ORDER: [[usize; 3]; 4] = [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]];
        let mut faces: Vec<Face> = Vec::with_capacity(4);
        for order in FACE_ORDER.iter() {
            let mut vertices = [
                simplex[order[0]] as i32,
                simplex[order[1]] as i32,
                simplex[order[2]] as i32,
            ];
            let mut plane = Plane::from_points(
                points[vertices[0] as usize],
                points[vertices[1] as usize],
                points[vertices[2] as usize],
            );
            if plane.is_point_over(center) {
                // Flip face to clockwise if facing inwards.
                vertices.swap(0, 1);
                plane = -plane;
            }
            faces.push(Face::new(plane, vertices));
        }

        let over_tolerance = 3.0 * UNIT_EPSILON * (aabb.size.x + aabb.size.y + aabb.size.z);

        /* COMPUTE AVAILABLE VERTICES */
        for (i, &valid) in valid_points.iter().enumerate() {
            if i == simplex[0] || i == simplex[1] || i == simplex[2] || i == simplex[3] {
                continue;
            }
            if !valid {
                continue;
            }
            for face in faces.iter_mut() {
                if face.plane.distance_to(points[i]) > over_tolerance {
                    face.points_over.push(i as i32);
                    break;
                }
            }
        }
        // Sort so faces with pending points sit at the back (upstream
        // `List::sort` ordered by `points_over.size()`, stable).
        faces.sort_by_key(|f| f.points_over.len());

        /* BUILD HULL */
        // Pop the furthest pending point of the back face, find the lit
        // faces and horizon edges, grow new faces, redistribute.
        loop {
            if faces.is_empty() {
                break;
            }
            let work_idx = faces.len() - 1;
            if faces[work_idx].points_over.is_empty() {
                break;
            }
            // Vertex most outside the working face.
            let (chosen, v) = {
                let work = &faces[work_idx];
                let (mut next, mut next_d) = (-1i32, 0.0f32);
                for (i, &po) in work.points_over.iter().enumerate() {
                    let d = work.plane.distance_to(points[po as usize]);
                    if d > next_d {
                        next_d = d;
                        next = i as i32;
                    }
                }
                if next == -1 {
                    return None; // Upstream ERR_BUG (unreachable: points_over non-empty).
                }
                let chosen = work.points_over[next as usize];
                (chosen, points[chosen as usize])
            };

            // Lit faces (facing the chosen point) and their edges.
            let mut lit_faces: Vec<usize> = Vec::new();
            let mut lit_edges: BTreeMap<Edge, FaceConnect> = BTreeMap::new();
            for (idx, face) in faces.iter().enumerate() {
                if face.plane.distance_to(v) > 0.0 {
                    lit_faces.push(idx);
                    for (i, &a) in face.vertices.iter().enumerate() {
                        let b = face.vertices[(i + 1) % 3];
                        let edge = Edge::new(a, b);
                        let connect = lit_edges.entry(edge).or_default();
                        if edge.a == a {
                            connect.left = Some(idx);
                        } else {
                            connect.right = Some(idx);
                        }
                    }
                }
            }

            // New faces hang off horizon edges (exactly one lit side).
            let new_start = faces.len();
            for (edge, connect) in lit_edges.iter() {
                if connect.left.is_some() && connect.right.is_some() {
                    continue; // Interior edge, not on the horizon.
                }
                let mut vertices = [chosen, edge.a, edge.b];
                let mut plane = Plane::from_points(
                    points[chosen as usize],
                    points[edge.a as usize],
                    points[edge.b as usize],
                );
                if plane.is_point_over(center) {
                    // Flip face to clockwise if facing inwards.
                    vertices.swap(0, 1);
                    plane = -plane;
                }
                faces.push(Face::new(plane, vertices));
            }

            // Redistribute lit faces' pending points onto the new faces
            // (the chosen point itself is consumed).
            for &lit in lit_faces.iter() {
                let pending = faces[lit].points_over.clone();
                for &po in pending.iter() {
                    if po == chosen {
                        continue;
                    }
                    let p = points[po as usize];
                    for face in faces.iter_mut().skip(new_start) {
                        if face.plane.distance_to(p) > over_tolerance {
                            face.points_over.push(po);
                            break;
                        }
                    }
                }
            }

            // Drop lit faces; park empty faces at the front so the back
            // remains the working face (upstream `move_to_front`).
            let mut lit_mask = vec![false; new_start];
            for &idx in lit_faces.iter() {
                lit_mask[idx] = true;
            }
            let old_faces = std::mem::take(&mut faces);
            let mut front = Vec::with_capacity(old_faces.len());
            let mut back = Vec::with_capacity(old_faces.len());
            for (idx, face) in old_faces.into_iter().enumerate() {
                if idx < new_start && lit_mask[idx] {
                    continue;
                }
                if face.points_over.is_empty() {
                    front.push(face);
                } else {
                    back.push(face);
                }
            }
            faces = front;
            faces.extend(back);
        }

        /* CREATE MESHDATA */
        // Adjacency map again over the final faces.
        let mut ret_edges: BTreeMap<Edge, FaceConnect> = BTreeMap::new();
        let mut ret_faces: Vec<Option<MeshFace>> = Vec::with_capacity(faces.len());
        for face in faces.iter() {
            let mesh_face = MeshFace {
                plane: face.plane,
                indices: face.vertices.to_vec(),
            };
            let face_idx = ret_faces.len();
            ret_faces.push(Some(mesh_face));
            for (i, &a) in face.vertices.iter().enumerate() {
                let b = face.vertices[(i + 1) % 3];
                let edge = Edge::new(a, b);
                let connect = ret_edges.entry(edge).or_default();
                if edge.a == a {
                    connect.left = Some(face_idx);
                } else {
                    connect.right = Some(face_idx);
                }
            }
        }

        // Merge coplanar neighbors through shared edges (upstream
        // "fill faces"); tombstones replace list erasure.
        let mut e_idx = 0usize;
        while e_idx < ret_faces.len() {
            if ret_faces[e_idx].is_none() {
                e_idx += 1;
                continue;
            }
            let mut i = 0usize;
            while i < ret_faces[e_idx].as_ref().unwrap().indices.len() {
                let (a, b) = {
                    let f = ret_faces[e_idx].as_ref().unwrap();
                    let n = f.indices.len();
                    (f.indices[i], f.indices[(i + 1) % n])
                };
                let edge = Edge::new(a, b);
                let connect = match ret_edges.get(&edge) {
                    Some(connect) => *connect,
                    None => {
                        i += 1;
                        continue;
                    }
                };
                let o_idx = if connect.left == Some(e_idx) {
                    connect.right
                } else {
                    connect.left
                };
                let o_idx = match o_idx {
                    Some(o) if o != e_idx => o,
                    _ => {
                        i += 1;
                        continue;
                    }
                };
                let coplanar = ret_faces[o_idx]
                    .as_ref()
                    .unwrap()
                    .plane
                    .is_equal_approx(ret_faces[e_idx].as_ref().unwrap().plane);
                if coplanar {
                    // Splice the absorbed face's ring in after `a`, but
                    // build it on the side first: accept the merge only
                    // when the result is a SIMPLE ring (all vertices
                    // distinct, >= 3). Pinched or double-shared splices
                    // would otherwise leave a repeated vertex and an edge
                    // incident twice to one face (CodeRabbit #4915157463
                    // — square pyramid base). Fallback: leave the facets
                    // separate, exactly as the review suggests.
                    let o_indices = ret_faces[o_idx].as_ref().unwrap().indices.clone();
                    let o_size = o_indices.len();
                    let mut inserts: Vec<i32> = Vec::new();
                    'merge: for (j, &o_idx_j) in o_indices.iter().enumerate() {
                        if o_idx_j == a {
                            for k in 0..o_size {
                                let idx = o_indices[(k + j) % o_size];
                                let idxn = o_indices[(k + j + 1) % o_size];
                                if idx == b && idxn == a {
                                    break; // Already have b!
                                }
                                if idx != a {
                                    inserts.push(idx);
                                }
                            }
                            break 'merge;
                        }
                    }
                    let e_indices = ret_faces[e_idx].as_ref().unwrap().indices.clone();
                    let mut candidate = e_indices.clone();
                    let insert_at = i + 1;
                    for (off, &v) in inserts.iter().enumerate() {
                        candidate.insert(insert_at + off, v);
                    }
                    let mut seen = std::collections::HashSet::new();
                    let simple = candidate.len() >= 3 && candidate.iter().all(|&v| seen.insert(v));
                    if simple && !inserts.is_empty() {
                        ret_faces[e_idx].as_mut().unwrap().indices = candidate;
                        // Repoint every edge of the spliced segment from
                        // the absorbed face to the merged face.
                        for pos in i..(i + inserts.len() + 1) {
                            let n = ret_faces[e_idx].as_ref().unwrap().indices.len();
                            let idx = ret_faces[e_idx].as_ref().unwrap().indices[pos];
                            let idxn = ret_faces[e_idx].as_ref().unwrap().indices[(pos + 1) % n];
                            let edge2 = Edge::new(idx, idxn);
                            if let Some(connect2) = ret_edges.get_mut(&edge2) {
                                if connect2.left == Some(o_idx) {
                                    connect2.left = Some(e_idx);
                                } else if connect2.right == Some(o_idx) {
                                    connect2.right = Some(e_idx);
                                }
                            }
                        }
                        // Sever remaining connections to the absorbed face.
                        for connect in ret_edges.values_mut() {
                            if connect.left == Some(o_idx) {
                                connect.left = None;
                            }
                            if connect.right == Some(o_idx) {
                                connect.right = None;
                            }
                        }
                        ret_edges.remove(&edge);
                        ret_faces[o_idx] = None;
                    }
                }
                i += 1;
            }
            e_idx += 1;
        }

        // Fill the output mesh; edges with a missing side (absorbed or
        // nulled) are dropped, as upstream ERR_CONTINUE does.
        let mut mesh = MeshData::default();
        let mut face_indices: HashMap<usize, i32> = HashMap::new();
        for (idx, face) in ret_faces.iter().enumerate() {
            if let Some(face) = face {
                face_indices.insert(idx, mesh.faces.len() as i32);
                mesh.faces.push(face.clone());
            }
        }
        for (edge, connect) in ret_edges.iter() {
            let left = connect.left.and_then(|i| face_indices.get(&i).copied());
            let right = connect.right.and_then(|i| face_indices.get(&i).copied());
            let (Some(face_a), Some(face_b)) = (left, right) else {
                continue;
            };
            mesh.edges.push(MeshEdge {
                vertex_a: edge.a,
                vertex_b: edge.b,
                face_a,
                face_b,
            });
        }
        // Upstream keeps the full input pool (duplicates included).
        mesh.vertices = points.to_vec();
        Some(mesh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn quick_hull_cube() {
        let pts = cube_points();
        let mesh = QuickHull::build(&pts).expect("cube hull");
        assert_eq!(mesh.vertices.len(), 8, "full input pool kept");
        assert_eq!(mesh.faces.len(), 6, "coplanar triangles merge into quads");
        assert_eq!(mesh.edges.len(), 12, "cube edge count");
        for face in mesh.faces.iter() {
            assert_eq!(face.indices.len(), 4, "merged quads: {:?}", face.indices);
            // Outward orientation: the cube center is strictly inside.
            assert!(face.plane.distance_to(Vector3::ZERO) < 0.0);
            for &vi in face.indices.iter() {
                let v = mesh.vertices[vi as usize];
                assert!(face.plane.distance_to(v).abs() < 1e-3, "{v:?} off {face:?}");
            }
        }
        // No input point may fall outside any hull plane.
        for p in pts.iter() {
            for face in mesh.faces.iter() {
                assert!(
                    face.plane.distance_to(*p) <= 1e-3,
                    "{p:?} outside {:?}",
                    face.plane
                );
            }
        }
    }

    #[test]
    fn quick_hull_tetrahedron() {
        let pts = [
            Vector3::new(0.0, 0.0, 0.0),
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(0.0, 1.0, 0.0),
            Vector3::new(0.0, 0.0, 1.0),
        ];
        let mesh = QuickHull::build(&pts).expect("tetra hull");
        assert_eq!(mesh.faces.len(), 4);
        assert_eq!(mesh.edges.len(), 6);
        assert_eq!(mesh.vertices.len(), 4);
        let inside = Vector3::new(0.1, 0.1, 0.1);
        for face in mesh.faces.iter() {
            assert_eq!(face.indices.len(), 3);
            assert!(
                face.plane.distance_to(inside) < 0.0,
                "face not outward: {:?}",
                face.plane
            );
        }
    }

    #[test]
    fn quick_hull_degenerate() {
        assert!(QuickHull::build(&[]).is_none());
        assert!(QuickHull::build(&[Vector3::new(1.0, 2.0, 3.0)]).is_none());
        let same = [Vector3::new(0.5, 0.5, 0.5); 4];
        assert!(QuickHull::build(&same).is_none());
    }

    #[test]
    fn quick_hull_sphere_cloud() {
        // Deterministic Fibonacci-sphere sample: every input point must
        // lie inside every hull plane within tolerance.
        let mut pts = Vec::new();
        let n = 40;
        for i in 0..n {
            let t = i as f32 / n as f32;
            let y = 1.0 - 2.0 * t;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let theta = i as f32 * 2.399963; // golden angle
            pts.push(Vector3::new(r * theta.cos(), y, r * theta.sin()) * 1.5);
        }
        let mesh = QuickHull::build(&pts).expect("sphere hull");
        assert_eq!(mesh.vertices.len(), n);
        assert!(mesh.faces.len() >= 8, "non-trivial hull");
        for p in pts.iter() {
            for face in mesh.faces.iter() {
                assert!(
                    face.plane.distance_to(*p) <= 0.01,
                    "{p:?} outside {:?}",
                    face.plane
                );
            }
        }
    }

    #[test]
    fn quick_hull_rejects_non_spanning_simplex() {
        // regression (CodeRabbit #4915157443): coplanar input must not
        // produce faces with repeated vertices.
        let planar = [
            Vector3::ZERO,
            Vector3::RIGHT,
            Vector3::UP,
            Vector3::new(1.0, 1.0, 0.0),
        ];
        assert!(QuickHull::build(&planar).is_none(), "planar input");
        let collinear = [
            Vector3::ZERO,
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(2.0, 0.0, 0.0),
            Vector3::new(3.0, 0.0, 0.0),
        ];
        assert!(QuickHull::build(&collinear).is_none(), "collinear input");
        // Three non-collinear but coplanar points (CR repro).
        let tri = [Vector3::ZERO, Vector3::RIGHT, Vector3::UP];
        assert!(QuickHull::build(&tri).is_none(), "coplanar triangle");
    }

    #[test]
    fn quick_hull_pyramid_merge_keeps_rings_simple() {
        // regression (CodeRabbit #4915157463): the base-center fan must
        // merge without repeated ring vertices or double-incident edges;
        // non-simple splices fall back to separate facets.
        let pts = vec![
            Vector3::new(0.0, 0.0, 0.0), // base center, on the surface
            Vector3::new(0.0, 4.0, 0.0), // apex
            Vector3::new(-1.0, 0.0, -1.0),
            Vector3::new(1.0, 0.0, -1.0),
            Vector3::new(1.0, 0.0, 1.0),
            Vector3::new(-1.0, 0.0, 1.0),
        ];
        let mesh = QuickHull::build(&pts).expect("pyramid hull");
        for f in &mesh.faces {
            assert!(f.indices.len() >= 3, "degenerate ring {:?}", f.indices);
            let mut seen = std::collections::HashSet::new();
            for &vi in &f.indices {
                assert!(seen.insert(vi), "repeated vertex in {:?}", f.indices);
            }
        }
        for e in &mesh.edges {
            assert_ne!(
                e.face_a, e.face_b,
                "edge {}-{} incident twice to face {}",
                e.vertex_a, e.vertex_b, e.face_a
            );
        }
        // 4 sides + base as one merged quad or up to 4 separate facets.
        assert!(
            (5..=8).contains(&mesh.faces.len()),
            "faces {}",
            mesh.faces.len()
        );
    }
}
