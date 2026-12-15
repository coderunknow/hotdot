//! `Array` — the Variant-backed array (`core/variant/array.h`).
//!
//! Upstream `Array` shares its storage between copies (CoW-backed
//! `Vector<Variant>`); here sharing is plain `Rc<RefCell<…>>` —
//! clones observe each other's mutations, matching the reference
//! semantics GDScript relies on. Copy-on-write is intentionally not
//! reproduced (same decision as `CowData` → `Vec` in ADR-011);
//! mutation is runtime-checked by `RefCell` instead of the upstream
//! write-proxy. Deferred with the Variant phase: typed-array
//! element/type metadata (`typed_array.h`), `sort`, `bsearch`,
//! `resize`, `find`, and the method-call surface
//! (`variant_call.cpp`).

use std::cell::RefCell;
use std::rc::Rc;

use crate::variant::Variant;

/// Reference-shared Variant array (upstream `Array`).
#[derive(Debug, Clone)]
pub struct Array {
    inner: Rc<RefCell<Vec<Variant>>>,
}

impl Array {
    /// Creates an empty array (upstream default constructor).
    #[must_use]
    pub fn new() -> Self {
        Array {
            inner: Rc::new(RefCell::new(Vec::new())),
        }
    }

    /// Number of elements (upstream `size`).
    #[must_use]
    pub fn size(&self) -> usize {
        self.inner.borrow().len()
    }

    /// Whether the array is empty (upstream `is_empty`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.inner.borrow().is_empty()
    }

    /// Appends a value (upstream `push_back`).
    pub fn push_back(&mut self, value: Variant) {
        self.inner.borrow_mut().push(value);
    }

    /// Shared access by index (upstream `operator[]`); `None` when
    /// out of bounds — upstream prints an error and returns null.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<Variant> {
        self.inner.borrow().get(index).cloned()
    }

    /// Replaces the value at `index`; silent no-op when out of
    /// bounds (upstream `ERR_FAIL_INDEX` on `set`).
    pub fn set(&mut self, index: usize, value: Variant) {
        let mut inner = self.inner.borrow_mut();
        if let Some(slot) = inner.get_mut(index) {
            *slot = value;
        }
    }

    /// Removes all elements (upstream `clear`).
    pub fn clear(&mut self) {
        self.inner.borrow_mut().clear();
    }
}

impl Default for Array {
    fn default() -> Self {
        Self::new()
    }
}

impl FromIterator<Variant> for Array {
    fn from_iter<I: IntoIterator<Item = Variant>>(iter: I) -> Self {
        let array = Array::new();
        array.inner.borrow_mut().extend(iter);
        array
    }
}

/// Element-wise value equality (upstream `Array::operator==`
/// compares contents even between distinct arrays).
impl PartialEq for Array {
    fn eq(&self, other: &Self) -> bool {
        *self.inner.borrow() == *other.inner.borrow()
    }
}
