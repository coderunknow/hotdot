//! `Dictionary` — the Variant-backed map (`core/variant/dictionary.h`).
//!
//! Upstream `Dictionary` is a hash map keyed by `Variant` with
//! `StringLikeVariantComparator` key semantics (semantic float keys,
//! NaN == NaN, plus String ↔ StringName key interop) — this port
//! keeps a `Vec` of entries and preserves **insertion order** (a
//! deterministic superset of upstream's unspecified order; recorded
//! as a deviation in ADR-011 lineage — same choice as the `HashMap`
//! container). Key lookups use the string-like equality helper
//! (`variant::string_like_eq`) so String and StringName keys are
//! interchangeable, matching upstream's comparator-keyed hash map.
//!
//! Method surface ported from `dictionary.cpp` @ `f2547cf`:
//! `get_valid`/`get(key, default)`/`get_or_add`, `has_all`,
//! `find_key`, `sort` (registered `OP_LESS` on keys), `merge`/
//! `merged`, `keys`/`values`, `duplicate`/`assign`, indexed key/
//! value access, and `reserve`.
//!
//! Deferred with the Variant phase (documented, not faked):
//! typed-dictionary metadata, read-only dictionaries,
//! `hash`/`recursive_hash`, the `variant_call.cpp` method-call
//! surface, and O(1) hashing (current lookup is linear — fine for
//! engine-startup-scale dictionaries, revisit with the allocator).

use std::cell::RefCell;
use std::rc::Rc;

use crate::array::Array;
use crate::evaluate::{evaluate, Operator};
use crate::variant::{string_like_eq, Type, Variant};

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

    /// Whether `key` is present (upstream `has`), string-like key
    /// comparison (`StringLikeVariantComparator`).
    #[must_use]
    pub fn has(&self, key: &Variant) -> bool {
        self.inner
            .borrow()
            .iter()
            .any(|(k, _)| string_like_eq(k, key))
    }

    /// Value for `key` (upstream `get_valid` → `Nil` when absent,
    /// here `None` for the slice-1 option style).
    #[must_use]
    pub fn get(&self, key: &Variant) -> Option<Variant> {
        self.find_entry(key).map(|(_, v)| v.clone())
    }

    /// Value for `key` as a `Variant` (upstream `get_valid`);
    /// `Nil` when absent.
    #[must_use]
    pub fn get_valid(&self, key: &Variant) -> Variant {
        self.get(key).unwrap_or(Variant::Nil)
    }

    /// Value for `key`, or `default` when absent (upstream
    /// `Dictionary::get(key, default)`).
    #[must_use]
    pub fn get_default(&self, key: &Variant, default: Variant) -> Variant {
        self.get(key).unwrap_or(default)
    }

    /// Returns the stored value, inserting `default` first when the
    /// key is absent (upstream `Dictionary::get_or_add`).
    pub fn get_or_add(&mut self, key: Variant, default: Variant) -> Variant {
        if let Some(v) = self.get(&key) {
            return v;
        }
        self.set(key.clone(), default.clone());
        default
    }

    /// Inserts or overwrites `key` (upstream `operator[]` on write /
    /// `insert`). Existing keys keep their iteration position;
    /// String and StringName keys alias the same entry, matching
    /// upstream's string-like key comparator.
    pub fn set(&mut self, key: Variant, value: Variant) {
        let mut inner = self.inner.borrow_mut();
        match inner.iter_mut().find(|(k, _)| string_like_eq(k, &key)) {
            Some(entry) => entry.1 = value,
            None => inner.push((key, value)),
        }
    }

    /// Removes `key` (upstream `erase`); returns whether it existed.
    pub fn erase(&mut self, key: &Variant) -> bool {
        let mut inner = self.inner.borrow_mut();
        let before = inner.len();
        inner.retain(|(k, _)| !string_like_eq(k, key));
        inner.len() != before
    }

    /// Removes all entries (upstream `clear`).
    pub fn clear(&mut self) {
        self.inner.borrow_mut().clear();
    }

    /// Whether every key in `keys` is present (upstream
    /// `Dictionary::has_all`).
    #[must_use]
    pub fn has_all(&self, keys: &Array) -> bool {
        (0..keys.size()).all(|i| match keys.get(i) {
            Some(k) => self.has(&k),
            None => false,
        })
    }

    /// First key whose value equals `value` (upstream
    /// `Dictionary::find_key`, plain value equality in insertion
    /// order); `Nil` when absent.
    #[must_use]
    pub fn find_key(&self, value: &Variant) -> Variant {
        let inner = self.inner.borrow();
        inner
            .iter()
            .find(|(_, v)| v == value)
            .map(|(k, _)| k.clone())
            .unwrap_or(Variant::Nil)
    }

    /// Sorts entries by key with the registered `OP_LESS`
    /// comparator (upstream `Dictionary::sort` →
    /// `_DictionaryVariantSort`): unregistered pairs are "not
    /// before" either way and keep their relative order.
    pub fn sort(&mut self) {
        let mut inner = self.inner.borrow_mut();
        // Total order for `sort_by`: ask Less both ways (upstream
        // `StringLikeVariantOrder` is a real comparator — returning
        // only Less/Equal would violate the std contract and only
        // work by luck of the current sort algorithm).
        inner.sort_by(|a, b| {
            let (a_less_b, ok1) = evaluate(Operator::Less, &a.0, &b.0);
            let (b_less_a, ok2) = evaluate(Operator::Less, &b.0, &a.0);
            if ok1 && a_less_b == Variant::Bool(true) {
                std::cmp::Ordering::Less
            } else if ok2 && b_less_a == Variant::Bool(true) {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        });
    }

    /// Inserts every entry of `other` (upstream
    /// `Dictionary::merge`): with `overwrite`, existing values are
    /// replaced; otherwise existing keys keep their values. The
    /// source is snapshotted, so `a.merge(&a, …)` is safe.
    pub fn merge(&mut self, other: &Dictionary, overwrite: bool) {
        let source = other.inner.borrow().clone();
        for (k, v) in source {
            if overwrite || !self.has(&k) {
                self.set(k, v);
            }
        }
    }

    /// `duplicate` plus `merge` (upstream `Dictionary::merged`).
    #[must_use]
    pub fn merged(&self, other: &Dictionary, overwrite: bool) -> Dictionary {
        let mut out = self.duplicate(false);
        out.merge(other, overwrite);
        out
    }

    /// Keys in insertion order (upstream `Dictionary::keys`).
    #[must_use]
    pub fn keys(&self) -> Array {
        self.inner.borrow().iter().map(|(k, _)| k.clone()).collect()
    }

    /// Values in insertion order (upstream `Dictionary::values`).
    #[must_use]
    pub fn values(&self) -> Array {
        self.inner.borrow().iter().map(|(_, v)| v.clone()).collect()
    }

    /// Key at `index` in insertion order (upstream
    /// `Dictionary::get_key_at_index`); `Nil` when out of range.
    #[must_use]
    pub fn get_key_at_index(&self, index: i64) -> Variant {
        if index < 0 {
            return Variant::Nil;
        }
        self.inner
            .borrow()
            .get(index as usize)
            .map(|(k, _)| k.clone())
            .unwrap_or(Variant::Nil)
    }

    /// Value at `index` in insertion order (upstream
    /// `Dictionary::get_value_at_index`); `Nil` when out of range.
    #[must_use]
    pub fn get_value_at_index(&self, index: i64) -> Variant {
        if index < 0 {
            return Variant::Nil;
        }
        self.inner
            .borrow()
            .get(index as usize)
            .map(|(_, v)| v.clone())
            .unwrap_or(Variant::Nil)
    }

    /// Reserves capacity (upstream `Dictionary::reserve`); the
    /// exact capacity is not observable, mirroring the upstream
    /// hint.
    pub fn reserve(&mut self, additional: i64) {
        if additional > 0 {
            self.inner.borrow_mut().reserve(additional as usize);
        }
    }

    /// Copies `other`'s entries into this dictionary's storage
    /// (upstream untyped `assign` fast path); identity is kept, so
    /// every handle sharing this buffer observes the replacement.
    pub fn assign(&mut self, other: &Dictionary) {
        if Rc::ptr_eq(&self.inner, &other.inner) {
            return;
        }
        *self.inner.borrow_mut() = other.inner.borrow().clone();
    }

    /// Independent copy (upstream `Dictionary::duplicate`): a fresh
    /// buffer with cloned entries. With `deep`, nested container
    /// keys and values are recursively rebuilt; shallow copies
    /// share those nested buffers, like upstream's reference-counted
    /// copy.
    #[must_use]
    pub fn duplicate(&self, deep: bool) -> Dictionary {
        let mut out = Dictionary::new();
        for (k, v) in self.inner.borrow().iter() {
            out.set(k.duplicate(deep), v.duplicate(deep));
        }
        out
    }

    /// Iterates `(key, value)` in insertion order (upstream
    /// iteration order is unspecified — insertion order is a
    /// documented strengthening).
    pub fn iter(&self) -> Vec<(Variant, Variant)> {
        self.inner.borrow().clone()
    }

    /// String-like key lookup shared by `has`/`get`/`set`/`erase`.
    fn find_entry(&self, key: &Variant) -> Option<(Variant, Variant)> {
        self.inner
            .borrow()
            .iter()
            .find(|(k, _)| string_like_eq(k, key))
            .cloned()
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

/// Content equality (upstream `Dictionary::operator==` →
/// `recursive_equal` finds each key with the string-like comparator
/// and compares values semantically, regardless of which instance
/// owns the entries).
impl PartialEq for Dictionary {
    fn eq(&self, other: &Self) -> bool {
        self.recursive_equal_at(other, 0)
    }
}

impl Dictionary {
    /// Depth-carrying half of upstream `Dictionary::recursive_equal`
    /// (`dictionary.cpp`):
    /// shared-storage short-circuit, size check, `MAX_RECURSION`
    /// (1024) cap returning `true` (silent vs upstream's
    /// ERR_PRINT — documented), then order-independent key lookup
    /// (`has` semantics via `string_like_eq`) with values compared
    /// through `Variant::eq_depth`. The `RefCell` borrows are
    /// released before recursing: self-referential fixtures share
    /// storage with their own descendants. Slice-7/R19.
    pub(crate) fn recursive_equal_at(&self, other: &Dictionary, depth: i32) -> bool {
        if Rc::ptr_eq(&self.inner, &other.inner) {
            return true;
        }
        let (mine, theirs) = {
            let a = self.inner.borrow();
            let b = other.inner.borrow();
            if a.len() != b.len() {
                return false;
            }
            if depth > 1024 {
                return true;
            }
            (a.clone(), b.clone())
        };
        let depth = depth + 1;
        mine.iter().all(|(k, v)| {
            theirs
                .iter()
                .any(|(k2, v2)| string_like_eq_depth(k, k2, depth) && v.eq_depth(v2, depth))
        })
    }
}

/// `string_like_eq` with the `recursive_equal` depth carried into
/// non-string payloads: container keys must not reset the upstream
/// `MAX_RECURSION` counter (a plain `==` fallback would recurse
/// forever on self-referential key structures). String-like pairs
/// keep the exact slice-3 comparator.
fn string_like_eq_depth(left: &Variant, right: &Variant, depth: i32) -> bool {
    let stringly = matches!(
        (left.get_type(), right.get_type()),
        (
            Type::String | Type::StringName | Type::NodePath,
            Type::String | Type::StringName | Type::NodePath
        )
    );
    if stringly {
        string_like_eq(left, right)
    } else {
        left.eq_depth(right, depth)
    }
}
