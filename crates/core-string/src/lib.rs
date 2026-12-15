//! Rust port of Godot's core string types (`core/string/` @ `f2547cf`).
//!
//! - [`GString`] — Godot's `String` (UTF-32 code-unit array with
//!   value semantics; upstream uses a copy-on-write `CowData`, the port
//!   uses a plain `Vec<u32>` so clones are deep — observable behavior
//!   is identical for value-semantics tests).
//! - [`CharString`] / [`Char16String`] — byte-buffer encodings
//!   (upstream `CharStringT<char>` / `CharStringT<char16_t>`).
//! - [`StringName`] — interned string handle (upstream refcounted
//!   global table; the port shares `Arc` entries via a `Mutex` map).
//! - [`NodePath`] — node/property path with copy-on-write `Data`.
//! - [`translation`] — `ETR`/`RTR`/`TPL`-style identity hooks
//!   (no `TranslationServer` in the port; see module docs).
//!
//! Porting conventions (docs/rust-port): silent early-returns mirror
//! upstream `ERR_FAIL_*` (error text dropped, return codes kept),
//! `String`-formatting/`Variant`-tied APIs are deferred until the
//! Variant phase, and Unicode case tables come from upstream
//! `ucaps.h`.

#![deny(unsafe_code)]
#![deny(missing_docs)]

pub mod char_utils;
pub mod node_path;
pub mod string;
pub mod string_name;
pub mod translation;
pub mod ucaps;

mod string_ops;

pub use node_path::NodePath;
pub use string::{Char16String, CharString, Error, GString};
pub use string_name::StringName;
pub use translation::{etr, etrn, gname, pname, rtr, rtrn, tpl, ttrc};
