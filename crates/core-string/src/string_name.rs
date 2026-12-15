//! Godot `StringName` (interned string handle) @ `f2547cf`.
//!
//! Upstream keeps a global hash table of `_Data` nodes with
//! reference counting; the port interns through a process-wide
//! `Mutex<HashMap<GString, Weak<_Data>>>` and shares entries via
//! `Arc`. Equality is pointer equality on the interned entry (the
//! "real magic" in upstream `operator==`), so two `StringName`s
//! built from equal text are the same value while both are alive.
//!
//! The upstream `p_static` / `static_count` bookkeeping only feeds
//! exit-time leak reporting and is not observable; it is accepted
//! for API fidelity and ignored. Upstream `setup`/`cleanup`,
//! `SNAME`, and debug-reference ranking are out of scope for the
//! port (no global teardown exists without `unsafe`).

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Weak};
use std::sync::{Mutex, OnceLock};

use crate::string::GString;

/// Shared interned payload (upstream `StringName::_Data`).
struct StringNameData {
    name: GString,
    hash: u32,
}

fn intern_table() -> &'static Mutex<HashMap<GString, Weak<StringNameData>>> {
    static TABLE: OnceLock<Mutex<HashMap<GString, Weak<StringNameData>>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Empty string hash (upstream `StringName::get_empty_hash`).
fn empty_hash() -> u32 {
    GString::hash_bytes(b"")
}

/// Interned string handle with value semantics (upstream
/// `StringName`). Cloning shares the interned entry, matching
/// upstream refcounted copies.
#[derive(Clone)]
pub struct StringName {
    inner: Option<Arc<StringNameData>>,
}

impl Drop for StringNameData {
    fn drop(&mut self) {
        // Reclaim the intern entry when the last handle expires (CodeRabbit
        // 4930326727; upstream removes individual entries on final release
        // in `string_name.cpp`). A newer entry for the same text may have
        // already replaced ours — only remove when the stored weak still
        // points at this allocation.
        let mut table = intern_table().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(weak) = table.get(&self.name) {
            if weak.as_ptr() == std::ptr::from_ref(self) {
                table.remove(&self.name);
            }
        }
    }
}

impl StringName {
    /// Introspection: number of live intern entries (test/diagnostic aid;
    /// upstream exposes no equivalent — used to prove reclamation).
    pub fn interned_count() -> usize {
        intern_table()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    /// Introspection: whether the table still holds an entry for `p_name`
    /// (live or dead weak). Unlike a plain lookup this distinguishes
    /// "reclaimed" from "left behind", so tests can prove reclamation
    /// without racing other tests' counts.
    pub fn intern_entry_exists(p_name: &GString) -> bool {
        intern_table()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains_key(p_name)
    }
}

impl StringName {
    /// The shared empty `StringName` (upstream `StringName::EMPTY`).
    pub const EMPTY: StringName = StringName { inner: None };

    /// Builds a `StringName`, interning `p_name` (upstream
    /// `StringName(const String &, bool p_static)`). Empty input
    /// yields the empty name; `p_static` is accepted for fidelity
    /// and ignored (see module docs).
    pub fn from_gstring(p_name: &GString, p_static: bool) -> Self {
        let _ = p_static;
        if p_name.is_empty() {
            return StringName::EMPTY;
        }
        let mut table = intern_table().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = table.get(p_name).and_then(|w| w.upgrade()) {
            return StringName {
                inner: Some(existing),
            };
        }
        let data = Arc::new(StringNameData {
            name: p_name.clone(),
            hash: p_name.hash(),
        });
        table.insert(p_name.clone(), Arc::downgrade(&data));
        StringName { inner: Some(data) }
    }

    /// Convenience constructor from Rust `&str` (upstream
    /// `StringName(const char *, bool)`); infallible, unlike
    /// `FromStr`, hence the inherent method.
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(p_name: &str) -> Self {
        StringName::from_gstring(&GString::from_str(p_name), false)
    }

    /// Static-constructor variant (upstream `p_static = true`).
    pub fn from_str_static(p_name: &str) -> Self {
        StringName::from_gstring(&GString::from_str(p_name), true)
    }

    /// Upstream `operator bool`: false only for the empty name.
    pub fn is_empty(&self) -> bool {
        self.inner.is_none()
    }

    /// Upstream `length()`.
    pub fn length(&self) -> i64 {
        match &self.inner {
            Some(d) => d.name.length(),
            None => 0,
        }
    }

    /// Upstream `operator[]`; out-of-range (and empty) reads yield
    /// `0`, matching the NUL sentinel of upstream `String::operator[]`.
    pub fn get(&self, p_index: i64) -> u32 {
        match &self.inner {
            Some(d) => d.name.get(p_index).unwrap_or(0),
            None => 0,
        }
    }

    /// Upstream `is_node_unique_name`: names starting with `%`
    /// (`UNIQUE_NODE_PREFIX`).
    pub fn is_node_unique_name(&self) -> bool {
        match &self.inner {
            Some(d) => d.name.get(0) == Some(b'%' as u32),
            None => false,
        }
    }

    /// Upstream `hash()`: cached djb2 of the name, or the empty
    /// hash for the empty `StringName`.
    pub fn hash(&self) -> u32 {
        match &self.inner {
            Some(d) => d.hash,
            None => empty_hash(),
        }
    }

    /// Upstream `string()`: the interned text (empty `GString` for
    /// the empty name).
    pub fn string(&self) -> &GString {
        static EMPTY_STRING: GString = GString { data: Vec::new() };
        match &self.inner {
            Some(d) => &d.name,
            None => &EMPTY_STRING,
        }
    }

    /// Upstream content comparison against a `String`:
    /// `operator==(const String &)`.
    pub fn eq_str(&self, p_name: &GString) -> bool {
        match &self.inner {
            Some(d) => d.name == *p_name,
            None => p_name.is_empty(),
        }
    }

    /// Upstream `data_unique_pointer`: identity of the interned
    /// entry as an opaque pointer (upstream `const void *`).
    pub fn data_unique_pointer(&self) -> *const () {
        match &self.inner {
            Some(d) => Arc::as_ptr(d).cast::<()>(),
            None => std::ptr::null(),
        }
    }

    /// Alphabetical comparison helper (upstream
    /// `StringName::AlphCompare::compare`): lexicographic `str_compare`.
    pub fn alph_compare(a: &StringName, b: &StringName) -> bool {
        *a.string() < *b.string()
    }
}

impl PartialEq for StringName {
    fn eq(&self, other: &Self) -> bool {
        // Upstream: pointer equality on the interned `_Data`.
        match (&self.inner, &other.inner) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Eq for StringName {}

impl PartialOrd for StringName {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for StringName {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Upstream compares `_data` pointers (null sorts first).
        self.data_unique_pointer().cmp(&other.data_unique_pointer())
    }
}

impl Hash for StringName {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Upstream `StringName` is hashed via its cached string
        // hash in containers that hash the value.
        self.hash().hash(state);
    }
}

impl PartialEq<GString> for StringName {
    fn eq(&self, other: &GString) -> bool {
        self.eq_str(other)
    }
}

impl PartialEq<str> for StringName {
    fn eq(&self, other: &str) -> bool {
        self.eq_str(&GString::from_str(other))
    }
}

impl PartialEq<&str> for StringName {
    fn eq(&self, other: &&str) -> bool {
        self.eq_str(&GString::from_str(other))
    }
}

impl std::fmt::Debug for StringName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self}")
    }
}

impl std::fmt::Display for StringName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.string())
    }
}
