//! `Array` — the Variant-backed array (`core/variant/array.h`).
//!
//! Upstream `Array` shares its storage between copies (CoW-backed
//! `Vector<Variant>`); here sharing is plain `Rc<RefCell<…>>` —
//! clones observe each other's mutations, matching the reference
//! semantics GDScript relies on. Copy-on-write is intentionally not
//! reproduced (same decision as `CowData` → `Vec` in ADR-011);
//! mutation is runtime-checked by `RefCell` instead of the upstream
//! write-proxy.
//!
//! Method surface ported from `array.cpp` @ `f2547cf`: content
//! equality/ordering, `assign`/`append_array`, `resize`/`reserve`/
//! `insert`/`fill`/`erase`/`remove_at`, `find`/`rfind`/`count`/
//! `has` (string-like equality via `StringLikeVariantComparator`),
//! `front`/`back`/`pop_*`, `min`/`max` (registered `OP_LESS`/
//! `OP_GREATER` — invalid pairs yield `Nil`), `sort`/`bsearch`
//! (registered-`OP_LESS` comparator, invalid → "not before"),
//! `reverse`/`duplicate`/`slice`/`shuffle`/`pick_random`.
//!
//! Silent error paths follow the crate convention: upstream
//! `ERR_FAIL_*` prints and leaves state untouched — the port just
//! leaves state untouched (returns `Error`/`Nil`/`-1` where
//! upstream does).
//!
//! Deferred with the Variant phase (documented, not faked): the
//! `Callable`-based surface (`find_custom`, `rfind_custom`,
//! `filter`, `map`, `reduce`, `any`, `all`, `sort_custom`,
//! `bsearch_custom`), typed-array metadata (`set_typed`,
//! `is_typed` + `assign` conversions), read-only arrays,
//! `hash`/`recursive_hash`, `recursive_duplicate` (needs the
//! Resource system), and the `variant_call.cpp` method-call
//! surface.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::Rc;

use core_templates::Error;

use crate::evaluate::{evaluate, Operator};
use crate::variant::{string_like_eq, Variant};

/// Reference-shared Variant array (upstream `Array`).
#[derive(Debug, Clone)]
pub struct Array {
    inner: Rc<RefCell<Vec<Variant>>>,
}

/// Registered `OP_LESS` as a one-sided "should `a` sort before `b`"
/// test — invalid pairs evaluate to `false`, exactly like upstream
/// `_ArrayVariantSort` and the `Vector::bisect` comparator used by
/// `Array::sort`/`Array::bsearch`.
fn less(a: &Variant, b: &Variant) -> bool {
    let (r, valid) = evaluate(Operator::Less, a, b);
    valid && r == Variant::Bool(true)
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

    /// Prepends a value (upstream `push_front`).
    pub fn push_front(&mut self, value: Variant) {
        self.inner.borrow_mut().insert(0, value);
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

    /// Content equality with recursion into nested containers
    /// (upstream `Array::recursive_equal`): shared storage is
    /// trivially equal; nested containers walk through
    /// `recursive_equal_at` with the upstream
    /// `MAX_RECURSION` (1024) cap so self-referential arrays
    /// terminate instead of overflowing the stack (R19).
    #[must_use]
    pub fn recursive_equal(&self, other: &Array) -> bool {
        self.recursive_equal_at(other, 0)
    }

    /// Copies `other`'s elements into this array's storage
    /// (upstream untyped `assign` fast path). Identity is kept —
    /// every handle sharing this buffer observes the replacement.
    pub fn assign(&mut self, other: &Array) {
        if Rc::ptr_eq(&self.inner, &other.inner) {
            return;
        }
        *self.inner.borrow_mut() = other.inner.borrow().clone();
    }

    /// Appends every element of `other` (upstream `append_array`).
    /// The source is snapshotted first, so `a.append_array(&a)`
    /// doubles the contents — matching upstream's index-resolving
    /// `CowData::append`.
    pub fn append_array(&mut self, other: &Array) {
        let source = other.inner.borrow().clone();
        self.inner.borrow_mut().extend(source);
    }

    /// Resizes to `new_size` elements: growth pads with `Nil`
    /// (upstream untyped `resize_initialized`), shrinking truncates
    /// (upstream `Array::resize`).
    pub fn resize(&mut self, new_size: i64) -> Error {
        if new_size < 0 {
            return Error::InvalidParameter;
        }
        let mut inner = self.inner.borrow_mut();
        let new_size = new_size as usize;
        if new_size < inner.len() {
            inner.truncate(new_size);
        } else {
            inner.resize(new_size, Variant::Nil);
        }
        Error::Ok
    }

    /// Reserves capacity (upstream `Array::reserve`); the exact
    /// capacity is not observable, mirroring the upstream hint.
    pub fn reserve(&mut self, additional: i64) -> Error {
        if additional < 0 {
            return Error::InvalidParameter;
        }
        self.inner.borrow_mut().reserve(additional as usize);
        Error::Ok
    }

    /// Inserts `value` at `pos` (upstream `insert`): negative
    /// positions count from the end, out-of-range positions leave
    /// the array untouched and return `Error::InvalidParameter`.
    pub fn insert(&mut self, pos: i64, value: Variant) -> Error {
        let mut inner = self.inner.borrow_mut();
        let len = inner.len() as i64;
        let pos = if pos < 0 { len + pos } else { pos };
        if pos < 0 || pos > len {
            return Error::InvalidParameter;
        }
        inner.insert(pos as usize, value);
        Error::Ok
    }

    /// Overwrites every element with `value` (upstream `fill`).
    pub fn fill(&mut self, value: Variant) {
        let mut inner = self.inner.borrow_mut();
        for slot in inner.iter_mut() {
            *slot = value.clone();
        }
    }

    /// Removes the **first** element equal to `value` (upstream
    /// `Array::erase` → `Vector::erase` → `find` uses plain
    /// `Variant::operator==`, unlike the string-like `find` below).
    pub fn erase(&mut self, value: &Variant) {
        let mut inner = self.inner.borrow_mut();
        if let Some(idx) = inner.iter().position(|v| v == value) {
            inner.remove(idx);
        }
    }

    /// First element (upstream `front`); `Nil` when empty.
    #[must_use]
    pub fn front(&self) -> Variant {
        self.inner.borrow().first().cloned().unwrap_or(Variant::Nil)
    }

    /// Last element (upstream `back`); `Nil` when empty.
    #[must_use]
    pub fn back(&self) -> Variant {
        self.inner.borrow().last().cloned().unwrap_or(Variant::Nil)
    }

    /// Index of the first element matching `value`, scanning from
    /// `from` (upstream `find`): `from < 0` → `-1` (no
    /// from-the-end semantics here, unlike `rfind`). Equality is
    /// `StringLikeVariantComparator` — String and StringName match
    /// each other by value.
    #[must_use]
    pub fn find(&self, value: &Variant, from: i64) -> i64 {
        let inner = self.inner.borrow();
        if inner.is_empty() || from < 0 {
            return -1;
        }
        let mut i = from as usize;
        while i < inner.len() {
            if string_like_eq(&inner[i], value) {
                return i as i64;
            }
            i += 1;
        }
        -1
    }

    /// Index of the last element matching `value`, scanning
    /// backwards from `from` (upstream `rfind`): negative `from`
    /// counts from the end, out-of-range `from` clamps to the last
    /// element. String-like equality, like `find`.
    #[must_use]
    pub fn rfind(&self, value: &Variant, from: i64) -> i64 {
        let inner = self.inner.borrow();
        if inner.is_empty() {
            return -1;
        }
        let len = inner.len() as i64;
        let mut from = if from < 0 { len + from } else { from };
        if from < 0 || from >= len {
            from = len - 1;
        }
        let mut i = from;
        while i >= 0 {
            if string_like_eq(&inner[i as usize], value) {
                return i;
            }
            i -= 1;
        }
        -1
    }

    /// Number of elements matching `value` (upstream `count`),
    /// string-like equality.
    #[must_use]
    pub fn count(&self, value: &Variant) -> usize {
        self.inner
            .borrow()
            .iter()
            .filter(|v| string_like_eq(v, value))
            .count()
    }

    /// Whether any element matches `value` (upstream `has` →
    /// `find != -1`), string-like equality.
    #[must_use]
    pub fn has(&self, value: &Variant) -> bool {
        self.find(value, 0) != -1
    }

    /// Removes the element at `pos` (upstream `remove_at`):
    /// negative positions count from the end, out-of-range positions
    /// are a silent no-op.
    pub fn remove_at(&mut self, pos: i64) {
        let mut inner = self.inner.borrow_mut();
        let len = inner.len() as i64;
        let pos = if pos < 0 { len + pos } else { pos };
        if pos < 0 || pos >= len {
            return;
        }
        inner.remove(pos as usize);
    }

    /// Removes and returns the last element (upstream `pop_back`);
    /// `Nil` when empty.
    #[must_use]
    pub fn pop_back(&mut self) -> Variant {
        let mut inner = self.inner.borrow_mut();
        inner.pop().unwrap_or(Variant::Nil)
    }

    /// Removes and returns the first element (upstream
    /// `pop_front`); `Nil` when empty.
    #[must_use]
    pub fn pop_front(&mut self) -> Variant {
        let mut inner = self.inner.borrow_mut();
        if inner.is_empty() {
            Variant::Nil
        } else {
            inner.remove(0)
        }
    }

    /// Removes and returns the element at `pos` (upstream
    /// `pop_at`): negative positions count from the end; empty
    /// arrays and out-of-range positions return `Nil` and leave the
    /// array untouched.
    #[must_use]
    pub fn pop_at(&mut self, pos: i64) -> Variant {
        let mut inner = self.inner.borrow_mut();
        if inner.is_empty() {
            return Variant::Nil;
        }
        let len = inner.len() as i64;
        let pos = if pos < 0 { len + pos } else { pos };
        if pos < 0 || pos >= len {
            return Variant::Nil;
        }
        inner.remove(pos as usize)
    }

    /// Smallest element under registered `OP_LESS` (upstream
    /// `Array::min`): `Nil` for an empty array or as soon as any
    /// comparison is an unregistered (invalid) pair.
    #[must_use]
    pub fn min(&self) -> Variant {
        let inner = self.inner.borrow();
        if inner.is_empty() {
            return Variant::Nil;
        }
        let mut best = 0usize;
        for i in 1..inner.len() {
            let (r, valid) = evaluate(Operator::Less, &inner[i], &inner[best]);
            if !valid {
                return Variant::Nil;
            }
            if r == Variant::Bool(true) {
                best = i;
            }
        }
        inner[best].clone()
    }

    /// Largest element under registered `OP_GREATER` (upstream
    /// `Array::max`): `Nil` for an empty array or an invalid
    /// comparison pair.
    #[must_use]
    pub fn max(&self) -> Variant {
        let inner = self.inner.borrow();
        if inner.is_empty() {
            return Variant::Nil;
        }
        let mut best = 0usize;
        for i in 1..inner.len() {
            let (r, valid) = evaluate(Operator::Greater, &inner[i], &inner[best]);
            if !valid {
                return Variant::Nil;
            }
            if r == Variant::Bool(true) {
                best = i;
            }
        }
        inner[best].clone()
    }

    /// Stable-sorts in place with the registered `OP_LESS`
    /// comparator (upstream `Array::sort` → `_ArrayVariantSort`):
    /// unregistered pairs are "not before" either way, so they keep
    /// their relative order.
    pub fn sort(&mut self) {
        let mut inner = self.inner.borrow_mut();
        inner.sort_by(|a, b| {
            if less(a, b) {
                Ordering::Less
            } else {
                Ordering::Equal
            }
        });
    }

    /// Binary search over a sorted array (upstream `Array::bsearch`
    /// → `Vector::bisect` with the `_ArrayVariantSort` comparator):
    /// returns the insertion index — with `before` the first
    /// position that is not less than `value`, otherwise the position
    /// after any equal run.
    #[must_use]
    pub fn bsearch(&self, value: &Variant, before: bool) -> i64 {
        let inner = self.inner.borrow();
        let mut lo: i64 = 0;
        let mut hi: i64 = inner.len() as i64;
        if before {
            while lo < hi {
                let mid = (lo + hi) / 2;
                if less(&inner[mid as usize], value) {
                    lo = mid + 1;
                } else {
                    hi = mid;
                }
            }
        } else {
            while lo < hi {
                let mid = (lo + hi) / 2;
                if less(value, &inner[mid as usize]) {
                    hi = mid;
                } else {
                    lo = mid + 1;
                }
            }
        }
        lo
    }

    /// Reverses the elements in place (upstream `Array::reverse`).
    pub fn reverse(&mut self) {
        self.inner.borrow_mut().reverse();
    }

    /// Independent copy (upstream `Array::duplicate`): a fresh
    /// buffer whose elements are cloned. With `deep`, nested
    /// `Array`/`Dictionary` elements are recursively rebuilt —
    /// shallow copies share those nested buffers, exactly like
    /// upstream's reference-counted copy.
    #[must_use]
    pub fn duplicate(&self, deep: bool) -> Array {
        let mut out = Array::new();
        for v in self.inner.borrow().iter() {
            out.push_back(if deep { v.duplicate(true) } else { v.clone() });
        }
        out
    }

    /// Window copy (upstream `Array::slice`): clamps negative
    /// bounds, walks `begin..end` by `step`, returns a fresh array.
    /// `step == 0`, empty inputs, and bounds that contradict the
    /// step direction return an empty array (upstream
    /// `ERR_FAIL_*_MSG` paths — silent here per crate convention).
    #[must_use]
    pub fn slice(&self, begin: i64, end: i64, step: i64, deep: bool) -> Array {
        let mut result = Array::new();
        if step == 0 {
            return result;
        }
        let s = self.size() as i64;
        if s == 0 || (begin < -s && step < 0) || (begin >= s && step > 0) {
            return result;
        }
        let begin = begin.clamp(-s, s - 1);
        let begin = if begin < 0 { begin + s } else { begin };
        let end = end.clamp(-s - 1, s);
        let end = if end < 0 { end + s } else { end };
        if (step > 0 && begin > end) || (step < 0 && begin < end) {
            return result;
        }
        let span = end - begin;
        let result_size = span / step + i64::from(span % step != 0);
        let mut src = begin;
        for _ in 0..result_size {
            let v = self.get(src as usize).unwrap_or(Variant::Nil);
            result.push_back(if deep { v.duplicate(true) } else { v });
            src += step;
        }
        result
    }

    /// Fisher–Yates shuffle (upstream `Array::shuffle`) over the
    /// global `Math::rand()` stream.
    pub fn shuffle(&mut self) {
        let mut inner = self.inner.borrow_mut();
        let n = inner.len();
        if n < 2 {
            return;
        }
        for i in (1..n).rev() {
            let j = (core_math::rand() % (i as u32 + 1)) as usize;
            inner.swap(i, j);
        }
    }

    /// Uniformly random element (upstream `Array::pick_random`);
    /// `Nil` when empty.
    #[must_use]
    pub fn pick_random(&self) -> Variant {
        let inner = self.inner.borrow();
        if inner.is_empty() {
            return Variant::Nil;
        }
        inner[(core_math::rand() % inner.len() as u32) as usize].clone()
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
        self.recursive_equal_at(other, 0)
    }
}

impl Array {
    /// Depth-carrying half of upstream `recursive_equal`
    /// (`array.cpp`): shared storage short-circuits to `true`,
    /// sizes must match, then the `MAX_RECURSION` (1024) cap
    /// returns `true` (upstream ERR_PRINTs at the cap; silent
    /// here — documented). Element comparisons release the
    /// `RefCell` borrow first: a self-referential fixture shares
    /// storage with its own descendants, and recursing while
    /// holding the borrow would panic. R19.
    pub(crate) fn recursive_equal_at(&self, other: &Array, depth: i32) -> bool {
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
        mine.iter()
            .zip(theirs.iter())
            .all(|(x, y)| x.eq_depth(y, depth))
    }
}

/// Lexicographic ordering (upstream `Array::operator<`: element
/// pairs first, then length). Never `None`: elements that neither
/// side considers less compare as equal — upstream's two-way
/// `false` means `<=`/`>=` both hold, which the default trait
/// methods reproduce from this `Equal` bucket (documented
/// divergence from the Rust convention of `None` for
/// incomparable values, e.g. NaN-bearing arrays).
impl PartialOrd for Array {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        let a = Variant::Array(self.clone());
        let b = Variant::Array(other.clone());
        if less(&a, &b) {
            Some(Ordering::Less)
        } else if less(&b, &a) {
            Some(Ordering::Greater)
        } else {
            Some(Ordering::Equal)
        }
    }
}
