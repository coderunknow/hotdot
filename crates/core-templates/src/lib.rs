//! Port of Godot's `core/templates/` containers @ `f2547cf`.
//!
//! Phase 1.4 (roadmap row 5). Delivered here:
//!
//! - [`RID`] — resource identifier value type (`core/templates/rid.h`).
//! - [`Vector<T>`] — array container with Godot semantics
//!   (`core/templates/vector.h`).
//! - [`List<T>`] — doubly-linked list (`core/templates/list.h`).
//! - [`HashMap<K, V>`] — hash map (`core/templates/hash_map.h`).
//! - [`ResourceUid`] + [`id_to_text`]/[`text_to_id`] — pure UID
//!   text codec and id registry (`core/io/resource_uid.*`); cache
//!   I/O and singleton deferred.
//!
//! Port decisions (recorded in `docs/rust-port/07-decisions.md` as
//! the phase progresses):
//!
//! - **CowData** has no Rust equivalent: `Vec` already provides
//!   value semantics without copy-on-write (Rust copies are
//!   explicit). `Vector<T>` wraps `Vec<T>` and keeps the Godot
//!   API shape (i64 indices, silent error paths).
//! - **Array / Dictionary** are Variant-backed upstream
//!   (`Vector<Variant>` / ordered map of `Variant`s) and move to
//!   Phase 2 with the Variant core — not faked here.
//! - **ResourceUID** (id allocation + cache file I/O + singleton)
//!   depends on Object/HashMap/file infrastructure; its pure text
//!   encoding arrives with this phase, the singleton after.
//!
//! Crate conventions match `core-string`: `deny(unsafe_code)`,
//! missing-docs, clippy warnings as errors, Godot-shaped
//! `i64` indices, silent error paths for engine-style misuse.

#![deny(unsafe_code, missing_docs)]
#![deny(clippy::all)]
// Pedantic lints stay off: the Godot `i64` index surface triggers
// cast lints by design (bounds-checked `as` conversions).
#![allow(clippy::doc_markdown)]

pub mod hash_map;
pub mod list;
pub mod resource_uid;
pub mod rid;
pub mod vector;

pub use hash_map::{Element as MapElement, HashMap};
pub use list::{Element as ListElement, List};
pub use resource_uid::{id_to_text, text_to_id, ResourceUid, INVALID_ID};
pub use rid::RID;
pub use vector::Vector;

/// Engine error codes mirrored from `core/error/error_list.h`
/// (subset used by the containers; the full enum stays with the
/// Variant/core phases).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(missing_docs)]
pub enum Error {
    /// Success.
    #[default]
    Ok,
    /// Generic failure.
    Failed,
    /// Unavailable / out of resources.
    Unavailable,
    /// Null parameter or reference.
    NullParameter,
    /// Invalid parameter.
    InvalidParameter,
    /// Out of bounds.
    OutOfBounds,
    /// Out of memory.
    OutOfMemory,
}

impl Error {
    /// Upstream `OK` check helper.
    #[must_use]
    pub fn is_ok(self) -> bool {
        self == Error::Ok
    }
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let s = match self {
            Error::Ok => "OK",
            Error::Failed => "FAILED",
            Error::Unavailable => "UNAVAILABLE",
            Error::NullParameter => "NULL_PARAMETER",
            Error::InvalidParameter => "INVALID_PARAMETER",
            Error::OutOfBounds => "OUT_OF_BOUNDS",
            Error::OutOfMemory => "OUT_OF_MEMORY",
        };
        f.write_str(s)
    }
}
