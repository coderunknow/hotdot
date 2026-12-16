//! Port of Godot's `core/variant/` (Phase 2, roadmap row 2.1).
//!
//! Delivered here:
//!
//! - [`Variant`] — the tagged value union covering all upstream
//!   `Variant::Type` ids (`variant.h` @ `f2547cf`), with
//!   constructors, type introspection, semantic equality, and
//!   `is_zero`.
//! - [`Array`] / [`Dictionary`] — the Variant-backed containers
//!   (reference semantics via `Rc`, matching upstream sharing).
//! - [`mod@evaluate`] — `Variant::evaluate`: the registered operator
//!   table (`OP_ADD`…`OP_IN`) with upstream validity semantics
//!   (unregistered operand pairs return `valid=false`) and
//!   upstream failure messages.
//!
//! Slice status (never labeled complete prematurely):
//!
//! - **This slice:** type enum + payloads, `get_type`,
//!   `get_type_name`/`get_type_by_name`, primitive constructors,
//!   semantic `==` (NaN == NaN, per `hash_compare`), `is_zero`,
//!   `evaluate` operator table (with the deferred pieces listed in
//!   [`mod@evaluate`]'s module docs: string `sprintf` formatting,
//!   transform xform products, `in Object` property checks).
//! - **Deferred:** conversions (`can_convert`/`VariantCaster`),
//!   `hash()`/`recursive_hash`, binary encode/decode (`.res`
//!   field encoding), text parse (`variant_parser`), `variant_call`
//!   method surface, Callable/Signal/Object behavior (payloads are
//!   id-only stubs until the Object/Callable phases), packed-array
//!   methods beyond storage.
//!
//! Crate conventions match the rest of the port: `deny(unsafe_code)`,
//! `missing_docs`, clippy warnings as errors, Godot-shaped `i64`
//! indices, silent error paths for engine-style misuse.

#![deny(unsafe_code, missing_docs)]
#![deny(clippy::all)]
// Pedantic lints stay off: the Godot `i64` index surface triggers
// cast lints by design (bounds-checked `as` conversions).
#![allow(clippy::doc_markdown)]

pub mod array;
pub mod convert;
pub mod dictionary;
pub mod evaluate;
pub mod hash;
pub mod parse;
pub mod stringify;
pub mod variant;
pub mod write;

pub use array::Array;
pub use dictionary::Dictionary;
pub use evaluate::{evaluate, evaluate_unchecked, Operator};
pub use variant::{CallableStub, SignalStub, Type, Variant, VARIANT_MAX};
