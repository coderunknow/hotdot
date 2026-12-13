//! Godot-compatible math primitives — Phases 1.1–1.2 (roadmap `docs/rust-port/03-roadmap.md`).
//!
//! This crate ports `core/math/*` from Godot 4.9-dev (commit `f2547cf`).
//! Currently implemented: `Vector2`/`Vector2i`, `Vector3`/`Vector3i`,
//! `Vector4`/`Vector4i`, `Rect2`/`Rect2i`, `AABB`, `Plane`
//! (`vector2.rs`, `vector3.rs`, `vector4.rs`, `rect.rs`, `aabb.rs`,
//! `plane.rs`) with Godot's operator semantics, method sets, and edge-case
//! behavior (e.g. `normalized()` of the zero vector returns zero; integer
//! division truncates toward zero; `sign()` maps `-0.0` to `0.0`;
//! `Rect2.intersects` is strict — edge-touching does not count).
//!
//! Fidelity status: unit tests encode the documented Godot semantics;
//! differential golden tests against the C++ baseline run per subsystem
//! before it can be marked `validated` in
//! `docs/rust-port/04-port-matrix.md`. Deferred (pending source audit, not
//! faked): `is_zero_approx`/`is_equal_approx` (CMP_EPSILON policy),
//! `Vector3::slerp`/`cubic_interpolate`/`outer`, octahedral encodings,
//! exact negative-size edge behavior for `Rect2`/`AABB`.
//!
//! Precision: single-precision (`real_t` = `f32`), matching the default Godot
//! build. The `precision=double` build variant is a future feature flag.
#![deny(unsafe_code, missing_docs)]

mod aabb;
mod plane;
mod rect;
mod vector2;
mod vector3;
mod vector4;

pub use aabb::AABB;
pub use plane::{Plane, CMP_EPSILON};
pub use rect::{Rect2, Rect2i};
pub use vector2::{Vector2, Vector2i};
pub use vector3::{Vector3, Vector3i};
pub use vector4::{Vector4, Vector4i};
