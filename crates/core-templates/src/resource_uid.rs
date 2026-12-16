//! Godot `core::ResourceUID` — pure text encoding and the in-memory
//! id ↔ path registry (`core/io/resource_uid.h/.cpp` @ `f2547cf`).
//!
//! Port notes (Phase 1.4 tail):
//! - **In scope (pure, no I/O)**: `id_to_text` / `text_to_id`
//!   (base-34 `uid://` codec) and the id↔path registry.
//! - **Deferred** (documented in the roadmap): `create_id` (needs the
//!   crypto RNG), cache file load/save (`uid_cache.bin`), the
//!   singleton, reverse cache, and `uid_to_path`/`path_to_uid`/
//!   `ensure_path` (all consult the file-backed cache).
//! - Codec faithfully mirrors upstream, including its two decode
//!   quirks: the alphabet is `a`–`y` + `0`–`8` (34 symbols; encode
//!   never emits `z` or `9`, but decode maps `z`→25 — colliding with
//!   `0` — and `9`→34, which is exactly `base`, so `uid://9` and
//!   `uid://ba` decode to the same id). Negative ids encode as
//!   `uid://<invalid>`; decoding masks to `0x7FFF_FFFF_FFFF_FFFF`
//!   (upstream `ID(uid & 0x7FFFFFFFFFFFFFFF)`), so the result is
//!   never negative and never exceeds `i64::MAX`.
//! - `text_to_id("uid://")` (empty body) returns `0`, matching the
//!   upstream loop that never runs.
//! - The registry stores paths as `String`; upstream keeps UTF-8
//!   `CharString` blobs for memory (no behavioral difference —
//!   recorded as a deviation).

use crate::HashMap;

/// Upstream `ResourceUID::INVALID_ID`.
pub const INVALID_ID: i64 = -1;

/// Upstream `uuid_characters`: 34 symbols, `a`–`y` then `0`–`8`.
const UUID_CHARACTERS: [u8; 34] = *b"abcdefghijklmnopqrstuvwxy012345678";
// NOTE: the literal is exactly a..y (25 letters — no 'z') + 0..8
// (9 digits) = 34 symbols, matching upstream `uuid_characters`.

/// Upstream `max_uuid_number_length` (13 chars cover `i64::MAX`).
const MAX_UUID_NUMBER_LENGTH: usize = 13;

/// Upstream `ResourceUID::id_to_text`.
#[must_use]
pub fn id_to_text(id: i64) -> String {
    if id < 0 {
        return "uid://<invalid>".to_string();
    }
    let mut id = id;
    let mut tmp = [0u8; MAX_UUID_NUMBER_LENGTH];
    let mut tmp_size = 0;
    loop {
        let c = id % i64::from(UUID_CHARACTERS.len() as u32);
        tmp[tmp_size] = UUID_CHARACTERS[c as usize];
        id /= i64::from(UUID_CHARACTERS.len() as u32);
        tmp_size += 1;
        if id == 0 {
            break;
        }
    }
    let mut out = String::with_capacity(6 + tmp_size);
    out.push_str("uid://");
    // The loop filled `tmp` least-significant-first; recopy reversed.
    for i in 0..tmp_size {
        out.push(char::from(tmp[tmp_size - i - 1]));
    }
    out
}

/// Upstream `ResourceUID::text_to_id`.
#[must_use]
pub fn text_to_id(text: &str) -> i64 {
    const CHAR_COUNT: i64 = (b'z' - b'a') as i64; // 25 — upstream value.
    const BASE: i64 = CHAR_COUNT + (b'9' - b'0') as i64; // 34.
    if !text.starts_with("uid://") || text == "uid://<invalid>" {
        return INVALID_ID;
    }
    let mut uid: u64 = 0;
    for &c in text.as_bytes().iter().skip(6) {
        uid = uid.wrapping_mul(BASE as u64);
        if c.is_ascii_lowercase() {
            uid = uid.wrapping_add(i64::from(c - b'a') as u64);
        } else if c.is_ascii_digit() {
            uid = uid.wrapping_add((i64::from(c - b'0') + CHAR_COUNT) as u64);
        } else {
            return INVALID_ID;
        }
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        (uid & 0x7FFF_FFFF_FFFF_FFFF) as i64
    }
}

/// In-memory id ↔ path registry (upstream `unique_ids` operations
/// minus cache I/O, singleton, and `create_id`).
#[derive(Default, Debug, Clone)]
pub struct ResourceUid {
    ids: HashMap<i64, String>,
    paths: HashMap<String, i64>,
}

impl ResourceUid {
    /// Creates an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers `id → path` (upstream `add_id`). Upstream
    /// `ERR_FAIL_COND(unique_ids.has(p_id))` rejects a duplicate id
    /// before any mutation (resource_uid.cpp @f2547cf:155) — a
    /// second `add_id` for a live id is a no-op here too.
    pub fn add_id(&mut self, id: i64, path: &str) {
        if self.ids.has(&id) {
            return;
        }
        self.ids.insert(id, path.to_string());
        self.paths.insert(path.to_string(), id);
    }

    /// Replaces the path for an existing id (upstream `set_id` keeps
    /// the id registered and refreshes both directions). Requires
    /// the id to exist (upstream `ERR_FAIL_COND(!unique_ids.has())`).
    pub fn set_id(&mut self, id: i64, path: &str) {
        let Some(old) = self.ids.get(&id).cloned() else {
            return;
        };
        if old != path {
            // Only clear the old reverse entry when it still points
            // at this id — another id may share the old path.
            if self.paths.get(old.as_str()) == Some(&id) {
                self.paths.erase(old.as_str());
            }
        }
        self.ids.insert(id, path.to_string());
        self.paths.insert(path.to_string(), id);
    }

    /// Whether `id` is registered (upstream `has_id`).
    #[must_use]
    pub fn has_id(&self, id: i64) -> bool {
        self.ids.has(&id)
    }

    /// Path for `id`, empty when unknown (upstream `get_id_path`).
    #[must_use]
    pub fn get_id_path(&self, id: i64) -> String {
        self.ids.get(&id).cloned().unwrap_or_default()
    }

    /// Id registered for `path`, [`INVALID_ID`] when unknown
    /// (upstream `get_path_id`).
    #[must_use]
    pub fn get_path_id(&self, path: &str) -> i64 {
        self.paths.get(path).copied().unwrap_or(INVALID_ID)
    }

    /// Unregisters an id (upstream `remove_id`).
    pub fn remove_id(&mut self, id: i64) {
        let removed = self.ids.get(&id).cloned();
        if let Some(path) = removed {
            self.ids.erase(&id);
            // Only clear the reverse entry when it still points here
            // (a newer registration may have replaced it).
            if self.paths.get(path.as_str()) == Some(&id) {
                self.paths.erase(path.as_str());
            }
        }
    }

    /// Number of registered ids.
    #[must_use]
    pub fn size(&self) -> usize {
        self.ids.size()
    }

    /// Clears the registry (upstream `clear`).
    pub fn clear(&mut self) {
        self.ids.clear();
        self.paths.clear();
    }
}
