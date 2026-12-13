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
//! dependent types, not faked): octahedral `Vector3` encodings,
//! `project`/`refract`, exact negative-size `Rect2`/`AABB` edge
//! behavior, `Vector`-container xform overloads (Phase 1.4),
//! `Projection`/`Color` (next batch), `String` formatting, and
//! differential edge-case validation of `looking_at`/`interpolate_with`.
//!
//! Precision: single-precision (`real_t` = `f32`), matching the default Godot
//! build. The `precision=double` build variant is a future feature flag.
#![deny(unsafe_code, missing_docs)]

mod aabb;
mod basis;
mod color;
mod math;
mod ok_color;
mod projection;
mod plane;
mod quaternion;
mod rect;
mod transform2d;
mod transform3d;
mod vector2;
mod vector3;
mod vector4;

pub use aabb::AABB;
pub use basis::Basis;
pub use color::Color;
pub use math::{
    acos, angle_difference, asin, ceil, cubic_interpolate, cubic_interpolate_in_time, deg_to_rad,
    floor, fmod, fposmod, inverse_lerp, is_equal_approx, is_equal_approx_with_tol, is_finite,
    is_same, is_zero_approx, lerp, lerp_angle, posmod_i64, pow, rad_to_deg, remap, round, signf,
    smoothstep, snapped, wrapf, wrapi, EulerOrder, CMP_EPSILON, CMP_EPSILON2, SQRT12,
    UNIT_EPSILON,
};
pub use plane::Plane;
pub use projection::{Planes, Projection};
pub use quaternion::Quaternion;
pub use rect::{Rect2, Rect2i};
pub use transform2d::Transform2D;
pub use transform3d::Transform3D;
pub use vector2::{Vector2, Vector2i};
pub use vector3::{Vector3, Vector3i};
pub use vector4::{Vector4, Vector4i};
