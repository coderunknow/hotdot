//! Port of Godot's `core/templates/vector.h` @ `f2547cf`.
//!
//! `Vector<T>` wraps `Vec<T>` and preserves the upstream API
//! shape: `i64` indices, silent error paths (`ERR_FAIL_*`
//! equivalents return without effect), `T()`-free indexing (out of
//! bounds panics, matching upstream `CRASH_BAD_INDEX` in
//! `CowData::get`/`get_m`), and the exact `find`/`rfind`/`slice`/
//! `bisect` index arithmetic.
//!
//! Port decisions (differences from C++, all safe-Rust forced):
//!
//! - **Copy-on-write**: `Vec` value semantics replace `CowData`;
//!   copies are explicit in Rust (see crate docs).
//! - **`resize`/`resize_initialized`**: new elements are
//!   `T::default()`-filled. Upstream leaves trivial types
//!   uninitialized (`resize_uninitialized`); Rust cannot expose
//!   uninitialized memory, so that variant also default-fills and
//!   is kept as an alias with this note.
//! - **`sort`**: Rust's stable sort replaces the upstream
//!   `SortArray` quicksort (unstable). Sortedness matches;
//!   equal-element order is deterministic here (stronger
//!   guarantee, documented deviation).
//! - **`to_byte_array`**: deferred — needs a safe byte-view trait
//!   (`bytemuck`-class) not yet accepted in `05-dependencies.md`.
//! - **Span/iterator surface**: mapped to Rust slices
//!   (`as_slice`, `iter`, `IntoIterator`).

use crate::Error;

/// Array container (upstream `Vector<T>`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Vector<T> {
    data: Vec<T>,
}

/// Sentinel for "no index" (upstream `find` returns `-1`).
const NOT_FOUND: i64 = -1;

impl<T> Vector<T> {
    /// Empty vector (upstream default constructor).
    #[must_use]
    pub fn new() -> Self {
        Self { data: Vec::new() }
    }

    /// Upstream `size()` — `int64_t` count of elements.
    #[must_use]
    pub fn size(&self) -> i64 {
        self.data.len() as i64
    }

    /// Upstream `capacity()` (`CowData::USize` is `uint64_t`).
    #[must_use]
    pub fn capacity(&self) -> u64 {
        self.data.capacity() as u64
    }

    /// Upstream `clear()`.
    pub fn clear(&mut self) {
        self.data.clear();
    }

    /// Upstream `is_empty()`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Upstream `push_back` — returns `false` on success: the C++
    /// signature returns `CowData::push_back`'s `Error`, and `OK`
    /// converts to `false` (`vector.h:75`, `error_list.h`). Rust
    /// allocation cannot fail, so the status is a constant `OK`
    /// (CodeRabbit: polarity must match upstream, not intuition).
    pub fn push_back(&mut self, p_elem: T) -> bool {
        self.data.push(p_elem);
        false
    }

    /// Upstream `append` (alias of `push_back`).
    pub fn append(&mut self, p_elem: T) -> bool {
        self.push_back(p_elem)
    }

    /// Upstream `remove_at`: silent on out-of-bounds
    /// (`ERR_FAIL_INDEX`).
    pub fn remove_at(&mut self, p_index: i64) {
        if p_index < 0 || p_index as usize >= self.data.len() {
            return;
        }
        self.data.remove(p_index as usize);
    }

    /// Upstream `erase`: removes the first occurrence, returns
    /// whether anything was removed.
    pub fn erase(&mut self, p_val: &T) -> bool
    where
        T: PartialEq,
    {
        if let Some(idx) = self.data.iter().position(|x| x == p_val) {
            self.data.remove(idx);
            true
        } else {
            false
        }
    }

    /// Upstream `reverse()`.
    pub fn reverse(&mut self) {
        self.data.reverse();
    }

    /// Out-of-bounds panics, matching upstream `CRASH_BAD_INDEX`
    /// in `CowData::get`.
    #[must_use]
    pub fn get(&self, p_index: i64) -> &T {
        &self.data[p_index as usize]
    }

    /// Mutable element access; panics out of bounds like upstream
    /// `CowData::get_m` (the write proxy's `CRASH_BAD_INDEX`).
    pub fn get_mut(&mut self, p_index: i64) -> &mut T {
        &mut self.data[p_index as usize]
    }

    /// Upstream `set`: silent on out-of-bounds (`ERR_FAIL_INDEX`
    /// in `CowData::set`).
    pub fn set(&mut self, p_index: i64, p_elem: T) {
        if p_index < 0 || p_index as usize >= self.data.len() {
            return;
        }
        self.data[p_index as usize] = p_elem;
    }

    /// Upstream `find` with negative-from arithmetic (mirrors the
    /// `Vector::find` formula exactly).
    #[must_use]
    pub fn find(&self, p_val: &T, p_from: i64) -> i64
    where
        T: PartialEq,
    {
        let mut from = p_from;
        if from < 0 {
            from += self.size();
        }
        if from < 0 || from >= self.size() {
            return NOT_FOUND;
        }
        self.data[from as usize..]
            .iter()
            .position(|x| x == p_val)
            .map_or(NOT_FOUND, |i| i as i64 + from)
    }

    /// Upstream `find` with default `p_from = 0`.
    #[must_use]
    pub fn find_from0(&self, p_val: &T) -> i64
    where
        T: PartialEq,
    {
        self.find(p_val, 0)
    }

    /// Upstream `rfind` with negative-from arithmetic.
    #[must_use]
    pub fn rfind(&self, p_val: &T, p_from: i64) -> i64
    where
        T: PartialEq,
    {
        let mut from = p_from;
        if from < 0 {
            from += self.size();
        }
        if from < 0 || from >= self.size() {
            return NOT_FOUND;
        }
        self.data[..=from as usize]
            .iter()
            .rposition(|x| x == p_val)
            .map_or(NOT_FOUND, |i| i as i64)
    }

    /// Upstream `rfind` with default `p_from = -1` (last element).
    #[must_use]
    pub fn rfind_last(&self, p_val: &T) -> i64
    where
        T: PartialEq,
    {
        self.rfind(p_val, -1)
    }

    /// Upstream `count`.
    #[must_use]
    pub fn count(&self, p_val: &T) -> i64
    where
        T: PartialEq,
    {
        self.data.iter().filter(|x| *x == p_val).count() as i64
    }

    /// Upstream `has`.
    #[must_use]
    pub fn has(&self, p_val: &T) -> bool
    where
        T: PartialEq,
    {
        self.data.contains(p_val)
    }

    /// Upstream `insert`: `InvalidParameter` when `p_pos` is out
    /// of `[0, size]` (`ERR_FAIL_INDEX_V` in `CowData::insert`).
    pub fn insert(&mut self, p_pos: i64, p_val: T) -> Error {
        if p_pos < 0 || p_pos as usize > self.data.len() {
            return Error::InvalidParameter;
        }
        self.data.insert(p_pos as usize, p_val);
        Error::Ok
    }

    /// Upstream `reserve`: `InvalidParameter` on negative size.
    pub fn reserve(&mut self, p_size: i64) -> Error {
        if p_size < 0 {
            return Error::InvalidParameter;
        }
        self.data.reserve(p_size as usize);
        Error::Ok
    }

    /// Upstream `reserve_exact`.
    pub fn reserve_exact(&mut self, p_size: i64) -> Error {
        if p_size < 0 {
            return Error::InvalidParameter;
        }
        self.data.reserve_exact(p_size as usize);
        Error::Ok
    }

    /// Upstream `slice` with the exact `CLAMP` + negative-index
    /// arithmetic; `p_end` defaults to upstream
    /// `CowData::MAX_INT` (`i64::MAX`). `begin > end` yields the
    /// empty vector (`ERR_FAIL_COND_V`).
    #[must_use]
    pub fn slice(&self, p_begin: i64, p_end: i64) -> Vector<T>
    where
        T: Clone,
    {
        let s = self.size();

        let mut begin = p_begin.clamp(-s, s);
        if begin < 0 {
            begin += s;
        }
        let mut end = p_end.clamp(-s, s);
        if end < 0 {
            end += s;
        }

        if begin > end {
            return Vector::new();
        }

        let result_size = end - begin;
        Vector {
            data: self.data[begin as usize..(begin + result_size) as usize].to_vec(),
        }
    }

    /// Upstream `slice` with default end (`i64::MAX`).
    #[must_use]
    pub fn slice_from(&self, p_begin: i64) -> Vector<T>
    where
        T: Clone,
    {
        self.slice(p_begin, i64::MAX)
    }

    /// Upstream `duplicate()`.
    #[must_use]
    pub fn duplicate(&self) -> Self
    where
        T: Clone,
    {
        self.clone()
    }

    /// Borrow the contents as a slice (Rust-native bridge for the
    /// upstream `Span`/`ptr()` surface).
    #[must_use]
    pub fn as_slice(&self) -> &[T] {
        &self.data
    }

    /// Mutable slice bridge (upstream `ptrw()`).
    #[must_use]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.data
    }

    /// Upstream `sort` (`Comparator<T>` = `operator<`).
    pub fn sort(&mut self)
    where
        T: Ord,
    {
        self.data.sort();
    }

    /// Upstream `sort_custom` with a comparator equivalent to the
    /// C++ `Comparator` functor (returns true when a should sort
    /// before b). Rust's stable sort is used — see module docs.
    pub fn sort_custom<F>(&mut self, mut p_compare: F)
    where
        F: FnMut(&T, &T) -> bool,
    {
        self.data.sort_by(|a, b| {
            if p_compare(a, b) {
                std::cmp::Ordering::Less
            } else if p_compare(b, a) {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        });
    }

    /// Upstream `ordered_insert`: bisect then insert (inserts
    /// after existing equal elements, upstream `bisect(p, false)`).
    pub fn ordered_insert(&mut self, p_val: T)
    where
        T: Ord,
    {
        let idx = self.bisect(&p_val, false);
        let _ = self.insert(idx, p_val);
    }

    /// Iterate elements (upstream `ConstIterator`).
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.data.iter()
    }

    /// Mutable iteration (upstream `Iterator`).
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.data.iter_mut()
    }
}

impl<T: Clone> Vector<T> {
    /// Upstream `fill`.
    pub fn fill(&mut self, p_elem: T) {
        for slot in &mut self.data {
            *slot = p_elem.clone();
        }
    }

    /// Upstream `append_array(const Vector<T> &)`.
    pub fn append_array(&mut self, p_other: &Vector<T>) {
        self.data.extend_from_slice(&p_other.data);
    }

    /// Upstream `resize`: `InvalidParameter` on negative size;
    /// new elements are `T::default()` (see module docs).
    pub fn resize(&mut self, p_size: i64) -> Error
    where
        T: Default,
    {
        if p_size < 0 {
            return Error::InvalidParameter;
        }
        let new_len = p_size as usize;
        if new_len > self.data.len() {
            self.data.resize_with(new_len, T::default);
        } else {
            self.data.truncate(new_len);
        }
        Error::Ok
    }

    /// Upstream `resize_initialized` (identical in the port — see
    /// module docs).
    pub fn resize_initialized(&mut self, p_size: i64) -> Error
    where
        T: Default,
    {
        self.resize(p_size)
    }

    /// Upstream `resize_uninitialized`: upstream leaves new
    /// trivial elements untouched; Rust default-fills (see module
    /// docs).
    pub fn resize_uninitialized(&mut self, p_size: i64) -> Error
    where
        T: Default,
    {
        self.resize(p_size)
    }
}

impl<T: Ord> Vector<T> {
    /// Upstream `bsearch` with `Comparator<T>`.
    #[must_use]
    pub fn bsearch(&self, p_value: &T, p_before: bool) -> i64 {
        self.bisect(p_value, p_before)
    }

    /// Upstream `Span::bisect`: `p_before = true` → first index
    /// whose element is not less than `p_value` (lower bound);
    /// `false` → first index whose element is greater (upper
    /// bound).
    #[must_use]
    pub fn bisect(&self, p_value: &T, p_before: bool) -> i64 {
        let mut lo: i64 = 0;
        let mut hi: i64 = self.size();
        if p_before {
            while lo < hi {
                let mid = (lo + hi) / 2;
                if self.data[mid as usize] < *p_value {
                    lo = mid + 1;
                } else {
                    hi = mid;
                }
            }
        } else {
            while lo < hi {
                let mid = (lo + hi) / 2;
                if *p_value < self.data[mid as usize] {
                    hi = mid;
                } else {
                    lo = mid + 1;
                }
            }
        }
        lo
    }
}

impl<T: Clone> Vector<T> {
    /// Upstream `bsearch_custom` (comparator + value forms).
    #[must_use]
    pub fn bsearch_custom<F>(&self, p_value: &T, p_before: bool, mut p_compare: F) -> i64
    where
        F: FnMut(&T, &T) -> bool,
    {
        let mut lo: i64 = 0;
        let mut hi: i64 = self.size();
        if p_before {
            while lo < hi {
                let mid = (lo + hi) / 2;
                if p_compare(&self.data[mid as usize], p_value) {
                    lo = mid + 1;
                } else {
                    hi = mid;
                }
            }
        } else {
            while lo < hi {
                let mid = (lo + hi) / 2;
                if p_compare(p_value, &self.data[mid as usize]) {
                    hi = mid;
                } else {
                    lo = mid + 1;
                }
            }
        }
        lo
    }
}

impl<T> From<Vec<T>> for Vector<T> {
    fn from(p_vec: Vec<T>) -> Self {
        Self { data: p_vec }
    }
}

impl<T> From<Vector<T>> for Vec<T> {
    fn from(p_vector: Vector<T>) -> Self {
        p_vector.data
    }
}

impl<T> IntoIterator for Vector<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.data.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a Vector<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.data.iter()
    }
}

impl<T> std::ops::Index<i64> for Vector<T> {
    type Output = T;

    fn index(&self, p_index: i64) -> &Self::Output {
        &self.data[p_index as usize]
    }
}

impl<T> std::ops::IndexMut<i64> for Vector<T> {
    fn index_mut(&mut self, p_index: i64) -> &mut Self::Output {
        &mut self.data[p_index as usize]
    }
}
