//! `Dictionary` — the Variant-backed map (`core/variant/dictionary.h`).
//!
//! Upstream `Dictionary` is a hash map keyed by `Variant` with
//! `hash_compare` semantics (semantic float keys, NaN == NaN) — the
//! matrix records upstream **iteration order as UNKNOWN** (no
//! documented guarantee). This
//! port stores entries in a `Vec` and preserves **insertion order**
//! (a deterministic superset of upstream guarantees; recorded as a
//! deviation in ADR-011 lineage — same choice as the `HashMap`
//! container). Key lookup uses [`Variant`]'s semantic equality, so
//! float keys behave like upstream's hash_compare.
//!
//! Deferred with the Variant phase: the full method surface
//! (`variant_call`), `sort`/`duplicate`/`hash`, typed-dictionary
//! metadata, and O(1) hashing (current lookup is linear — fine for
//! engine-startup-scale dictionaries, revisit with the allocator).

use std::cell::RefCell;
use std::rc::Rc;

use crate::variant::Variant;

/// Reference-shared Variant dictionary (upstream `Dictionary`).
#[derive(Debug, Clone)]
pub struct Dictionary {
    inner: Rc<RefCell<Vec<(Variant, Variant)>>>,
}

impl Dictionary {
    /// Creates an empty dictionary (upstream default constructor).
    #[must_use]
    pub fn new() -> Self {
        Dictionary {
            inner: Rc::new(RefCell::new(Vec::new())),
        }
    }

    /// Number of entries (upstream `size`).
    #[must_use]
    pub fn size(&self) -> usize {
        self.inner.borrow().len()
    }

    /// Whether the dictionary is empty (upstream `is_empty`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.inner.borrow().is_empty()
    }

    /// Whether `key` is present (upstream `has`), semantic Variant
    /// comparison.
    #[must_use]
    pub fn has(&self, key: &Variant) -> bool {
        self.inner.borrow().iter().any(|(k, _)| k == key)
    }

    /// Value for `key` (upstream `get`); `None` when absent.
    #[must_use]
    pub fn get(&self, key: &Variant) -> Option<Variant> {
        self.inner
            .borrow()
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    }

    /// Inserts or overwrites `key` (upstream `operator[]` on write /
    /// `insert`). Existing keys keep their iteration position.
    pub fn set(&mut self, key: Variant, value: Variant) {
        let mut inner = self.inner.borrow_mut();
        match inner.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = value,
            None => inner.push((key, value)),
        }
    }

    /// Removes `key` (upstream `erase`); returns whether it existed.
    pub fn erase(&mut self, key: &Variant) -> bool {
        let mut inner = self.inner.borrow_mut();
        let before = inner.len();
        inner.retain(|(k, _)| k != key);
        inner.len() != before
    }

    /// Removes all entries (upstream `clear`).
    pub fn clear(&mut self) {
        self.inner.borrow_mut().clear();
    }

    /// Iterates `(key, value)` in insertion order (upstream
    /// iteration order is unspecified — insertion order is a
    /// documented strengthening).
    pub fn iter(&self) -> Vec<(Variant, Variant)> {
        self.inner.borrow().clone()
    }
}

impl Default for Dictionary {
    fn default() -> Self {
        Self::new()
    }
}

impl FromIterator<(Variant, Variant)> for Dictionary {
    fn from_iter<I: IntoIterator<Item = (Variant, Variant)>>(iter: I) -> Self {
        let mut dict = Dictionary::new();
        for (k, v) in iter {
            dict.set(k, v);
        }
        dict
    }
}

/// Content equality (upstream `Dictionary::operator==` compares
/// entries regardless of which instance owns them).
impl PartialEq for Dictionary {
    fn eq(&self, other: &Self) -> bool {
        let a = self.inner.borrow();
        let b = other.inner.borrow();
        a.len() == b.len()
            && a.iter()
                .all(|(k, v)| b.iter().any(|(k2, v2)| k == k2 && v == v2))
    }
}
