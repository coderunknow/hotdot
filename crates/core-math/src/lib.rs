//! Godot-compatible math primitives — Phases 1.1–1.2 (roadmap `docs/rust-port/03-roadmap.md`).
//!
//! This crate ports `core/math/*` from Godot 4.9-dev (commit `f2547cf`).
//! Currently implemented: `Vector2`/`Vector2i`, `Vector3`/`Vector3i`,
//! `Vector4`/`Vector4i`, `Rect2`/`Rect2i`, `AABB`, `Plane`,
//! `Transform2D`, `Quaternion`, `Basis`, `Transform3D`, `Projection`,
//! `Color`, plus a growing set of `Math::*` free functions (`math.rs`)
//! — each method documented with its upstream Godot name.
//!
//! Fidelity status: unit tests encode the documented Godot semantics;
//! differential golden tests against the C++ baseline run per subsystem
//! before it can be marked `validated` in
//! `docs/rust-port/04-port-matrix.md`. Deferred (pending source audit or
//! dependent types, not faked): exact negative-size `Rect2`/`AABB` edge
//! behavior, `Vector`-container xform overloads (Phase 1.4),
//! `String` formatting, and differential edge-case validation of
//! `looking_at`/`interpolate_with`.
//!
//! Precision: single-precision (`real_t` = `f32`), matching the default Godot
//! build. The `precision=double` build variant is a future feature flag.
#![deny(unsafe_code, missing_docs)]

mod a_star;
mod aabb;
mod basis;
mod bvh;
mod color;
mod delaunay_2d;
mod delaunay_3d;
mod face3;
mod fastnoise_lite;
mod geometry2d;
mod geometry3d;
mod math;
mod ok_color;
mod plane;
mod projection;
mod quaternion;
mod quick_hull;
mod random_number_generator;
mod random_pcg;
mod rect;
mod transform2d;
mod transform3d;
mod transform_interpolator;
mod triangulate;
mod vector2;
mod vector3;
mod vector4;

pub use a_star::{AStar2D, AStar3D};
pub use aabb::AABB;
pub use basis::Basis;
pub use bvh::{
    BvhAbb, BvhHandle, BvhManager, BvhTree, CheckPairCallback, CullParams, IntersectResult,
    PairCallback, PairToken, Segment, UnpairCallback,
};
pub use color::Color;
pub use delaunay_2d::{Delaunay2D, Edge, Triangle};
pub use delaunay_3d::{Delaunay3D, OutputSimplex};
pub use face3::Face3;
pub use fastnoise_lite::{
    CellularDistanceFunction, CellularReturnType, DomainWarpFractalType, DomainWarpType,
    FastNoiseLite, FastNoiseLiteEngine, FractalType, Noise, NoiseType, RotationType3D,
};
pub use geometry2d::Geometry2D;
pub use geometry3d::{
    build_box_planes, build_capsule_planes, build_convex_mesh, build_cylinder_planes,
    build_sphere_planes, clip_polygon, compute_convex_mesh_points, generate_edf, generate_sdf8,
    get_closest_distance_between_segments, get_closest_point_to_segment,
    get_closest_point_to_segment_uncapped, get_closest_points_between_segments,
    point_in_projected_triangle, ray_intersects_triangle, segment_intersects_convex,
    segment_intersects_cylinder, segment_intersects_sphere, segment_intersects_triangle,
    tetrahedralize_delaunay, triangle_get_barycentric_coords, triangle_sphere_intersection_test,
    wrap_geometry, MeshData, MeshEdge, MeshFace,
};
pub use math::{
    abs, acos, acosh, angle_difference, asin, asinh, atan, atan2, atanh, ceil, cos, cosh,
    cubic_interpolate, cubic_interpolate_angle, cubic_interpolate_angle_in_time,
    cubic_interpolate_in_time, db_to_linear, deg_to_rad, division_no_overflow,
    division_no_overflow_i32, division_round_up, division_round_up_i32, division_round_up_u32,
    division_round_up_u64, ease, exp, fast_ftoi, floor, fmod, fposmod, fposmodp, fract,
    half_to_float, halfbits_to_floatbits, inverse_lerp, is_equal_approx, is_equal_approx_with_tol,
    is_finite, is_inf, is_nan, is_same, is_zero_approx, larger_prime, lerp, lerp_angle,
    linear_to_db, log, log1p, log2, make_half_float, modf, modulo_no_overflow,
    modulo_no_overflow_i32, move_toward, pingpong, posmod_i64, pow, rad_to_deg,
    range_step_decimals, remap, rotate_toward, round, signf, sin, sinc, sincn, sinh, smoothstep,
    snap_scalar, snap_scalar_separation, snapped, sqrt, step_decimals, tan, tanh, wrapf, wrapi,
    ClockDirection, EulerOrder, CMP_EPSILON, CMP_EPSILON2, CMP_POINT_IN_PLANE_EPSILON, SQRT12,
    UNIT_EPSILON,
};
pub use plane::Plane;
pub use projection::{Planes, Projection};
pub use quaternion::Quaternion;
pub use quick_hull::QuickHull;
pub use random_number_generator::RandomNumberGenerator;
pub use random_pcg::{
    rand, rand_from_seed, randd, randf, randfn, random, random_f64, random_i32, randomize, seed,
    RandomPCG,
};
pub use rect::{Rect2, Rect2i, Side};
pub use transform2d::Transform2D;
pub use transform3d::Transform3D;
pub use transform_interpolator::{Method, TransformInterpolator};
pub use vector2::{Vector2, Vector2i};
pub use vector3::{Vector3, Vector3i};
pub use vector4::{Vector4, Vector4i};
