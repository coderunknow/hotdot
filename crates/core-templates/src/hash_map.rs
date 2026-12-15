//! Godot `core/templates/hash_map.h` — hash map that **remembers
//! insertion order and iterates by it**.
//!
//! Port notes (Phase 1.4):
//! - Upstream keeps an open-addressing hash table for lookup plus a
//!   separate doubly-linked list for insertion-order iteration. Here
//!   the ordered storage is a `Vec` of entries and a
//!   `std::collections::HashMap` maps keys to slots — same observable
//!   semantics (insert appends, overwrite keeps the position, erase
//!   preserves the relative order of the rest, `sort` reorders the
//!   iteration order by key).
//! - `K: Clone` mirrors C++ copy semantics: the key is stored in the
//!   entry and again in the lookup table (one extra copy buys the
//!   standard `Borrow<Q>` lookup ergonomics, e.g. `&str` keys into a
//!   `String`-keyed map, which an `Rc` wrapper would lose).
//! - [`Element`] handles carry the key (upstream `Iterator` points at
//!   the unique node): `remove(&element)` stays valid across other
//!   erases.
//! - Deviation: `erase`/`remove` are O(n) (order-preserving `Vec`
//!   shift + index rebuild) where upstream is O(1) — documented,
//!   engine-scale revisit when the allocation layer lands.
//! - `operator[]` is split into [`std::ops::Index`] (existing keys;
//!   panic when missing — Rust's shared `index` cannot insert) and
//!   [`std::ops::IndexMut`]
//!   (inserts a default for missing keys, `V: Default`), matching the
//!   C++ non-const behavior for the golden `map[k] = v` case.
//! - `sort` uses `PartialOrd` (NaN keys compare equal and keep their
//!   position), mirroring C++ `operator<` like the `List` port.
//! - Deferred with the allocator/Variant phases: custom
//!   `Hasher`/`Comparator` template parameters (upstream defaults
//!   are equivalent to `Hash`/`Eq` + `<`), `KeyValue` struct
//!   (iteration yields `(&K, &V)`).

use std::borrow::Borrow;
use std::collections::HashMap as StdHashMap;
use std::hash::Hash;

/// Stable handle to one entry (upstream `HashMap::Iterator`).
/// Identity is the key: keys are unique and never mutated in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element<K> {
    key: K,
}

impl<K> Element<K> {
    /// The entry's key (upstream `e->key`).
    pub fn key(&self) -> &K {
        &self.key
    }
}

/// Insertion-ordered hash map (upstream `HashMap<TKey, TValue>`).
/// `Clone` mirrors the upstream copy constructor; equality is
/// insertion-order-sensitive (see the derived `entries` compare in
/// tests via iteration), while `Debug` prints insertion order.
#[derive(Clone)]
pub struct HashMap<K, V> {
    /// Insertion-ordered entries; slot = index.
    entries: Vec<(K, V)>,
    /// Key → slot.
    lookup: StdHashMap<K, usize>,
}

impl<K, V> Default for HashMap<K, V>
where
    K: Clone + Eq + Hash,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V> HashMap<K, V>
where
    K: Clone + Eq + Hash,
{
    /// Creates an empty map (upstream default constructor).
    pub fn new() -> Self {
        HashMap {
            entries: Vec::new(),
            lookup: StdHashMap::new(),
        }
    }

    /// Number of entries (upstream `size()`).
    pub fn size(&self) -> usize {
        self.entries.len()
    }

    /// Whether the map is empty (upstream `is_empty()`).
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Inserts `(key, value)`; an existing key is overwritten in
    /// place, keeping its iteration position (upstream `insert`).
    /// Returns a stable handle for [`remove`](Self::remove).
    pub fn insert(&mut self, key: K, value: V) -> Element<K> {
        match self.lookup.get(&key) {
            Some(&idx) => {
                self.entries[idx].1 = value;
            }
            None => {
                let idx = self.entries.len();
                self.lookup.insert(key.clone(), idx);
                self.entries.push((key.clone(), value));
            }
        }
        Element { key }
    }

    /// Whether `key` is present (upstream `has`).
    pub fn has<Q>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        self.slot_of(key).is_some()
    }

    /// Handle for `key` when present (upstream `find` returning a
    /// truthy `Iterator`).
    pub fn find<Q>(&self, key: &Q) -> Option<Element<K>>
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        let idx = self.slot_of(key)?;
        Some(Element {
            key: self.entries[idx].0.clone(),
        })
    }

    fn slot_of<Q>(&self, key: &Q) -> Option<usize>
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        self.lookup.get(key).copied()
    }

    /// Shared access to a value (upstream `get`/const `operator[]`);
    /// `None` when absent.
    pub fn get<Q>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        let idx = self.slot_of(key)?;
        Some(&self.entries[idx].1)
    }

    /// Mutable access to a value (upstream non-const `get`);
    /// `None` when absent.
    pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        let idx = self.slot_of(key)?;
        Some(&mut self.entries[idx].1)
    }

    /// Returns the value for `key`, inserting `default` first when
    /// missing (upstream `operator[]` non-const behavior).
    pub fn get_or_insert_default(&mut self, key: K) -> &mut V
    where
        V: Default,
    {
        let idx = match self.lookup.get(&key) {
            Some(&idx) => idx,
            None => {
                let idx = self.entries.len();
                self.lookup.insert(key.clone(), idx);
                self.entries.push((key, V::default()));
                idx
            }
        };
        &mut self.entries[idx].1
    }

    /// Removes the entry behind `elem` (upstream `remove(Iterator)`).
    /// Returns `false` when the handle no longer matches a live entry.
    pub fn remove(&mut self, elem: &Element<K>) -> bool {
        match self.slot_of(&elem.key) {
            None => false,
            Some(idx) => {
                self.remove_slot(idx);
                true
            }
        }
    }

    /// Removes `key` (upstream `erase(key)`); false when absent.
    pub fn erase<Q>(&mut self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        match self.slot_of(key) {
            None => false,
            Some(idx) => {
                self.remove_slot(idx);
                true
            }
        }
    }

    /// Order-preserving removal: shift later entries down and rebuild
    /// the key → slot index (documented O(n) vs upstream O(1)).
    fn remove_slot(&mut self, idx: usize) {
        let (removed_key, _) = self.entries.remove(idx);
        self.lookup.remove(&removed_key);
        for (slot, (k, _)) in self.entries.iter().enumerate() {
            self.lookup.insert(k.clone(), slot);
        }
    }

    /// Removes all entries (upstream `clear`).
    pub fn clear(&mut self) {
        self.entries.clear();
        self.lookup.clear();
    }

    /// Iterates `(key, value)` in insertion order (upstream range-for
    /// over the element list).
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.iter().map(|(k, v)| (k, v))
    }

    /// Reorders iteration by ascending key (upstream `sort()`),
    /// keeping the hash lookup in sync. NaN keys compare equal and
    /// keep their relative order.
    pub fn sort(&mut self)
    where
        K: PartialOrd,
    {
        self.entries
            .sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        self.reindex();
    }

    /// Reorders iteration with a custom comparator over
    /// `(key, value)` pairs (upstream `sort_custom`).
    pub fn sort_by<F>(&mut self, mut compare: F)
    where
        F: FnMut(&K, &V, &K, &V) -> std::cmp::Ordering,
    {
        self.entries.sort_by(|a, b| compare(&a.0, &a.1, &b.0, &b.1));
        self.reindex();
    }

    fn reindex(&mut self) {
        self.lookup.clear();
        for (slot, (k, _)) in self.entries.iter().enumerate() {
            self.lookup.insert(k.clone(), slot);
        }
    }
}

impl<K, V> std::ops::Index<&K> for HashMap<K, V>
where
    K: Clone + Eq + Hash,
{
    type Output = V;
    /// Panics when the key is missing (Rust's shared `index` cannot
    /// insert like the C++ non-const `operator[]` — use
    /// [`get_or_insert_default`](Self::get_or_insert_default) for
    /// the insert-on-miss behavior).
    fn index(&self, key: &K) -> &V {
        self.get(key)
            .unwrap_or_else(|| panic!("HashMap: missing key for index"))
    }
}

impl<K, V> std::ops::IndexMut<&K> for HashMap<K, V>
where
    K: Clone + Eq + Hash,
    V: Default,
{
    /// Inserts a default value when the key is missing (upstream
    /// non-const `operator[]`), then returns the mutable slot.
    fn index_mut(&mut self, key: &K) -> &mut V {
        if self.slot_of(key).is_none() {
            self.insert(key.clone(), V::default());
        }
        let idx = self.slot_of(key).expect("just inserted");
        &mut self.entries[idx].1
    }
}

impl<K, V> FromIterator<(K, V)> for HashMap<K, V>
where
    K: Clone + Eq + Hash,
{
    /// Builds the map from pairs; duplicate keys keep the last value
    /// (golden "initialization with existing elements").
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
        let mut map = HashMap::new();
        for (k, v) in iter {
            map.insert(k, v);
        }
        map
    }
}

impl<K, V> std::fmt::Debug for HashMap<K, V>
where
    K: std::fmt::Debug,
    V: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map()
            .entries(self.entries.iter().map(|(k, v)| (k, v)))
            .finish()
    }
}
