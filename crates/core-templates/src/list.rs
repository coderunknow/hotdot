//! Godot `core/templates/list.h` — ordered storage as a doubly linked
//! list with pointer-stable element handles.
//!
//! Port notes (Phase 1.4):
//! - Upstream elements are heap nodes handed out as raw pointers; here
//!   each node lives in an arena slot and `Element` is a
//!   `(list-id, slot)` handle. Slots are tombstoned on erase and
//!   recycled, so live handles stay valid across push/pop/swap/move —
//!   the same "elements are pointer stable" guarantee.
//! - The list-id half of a handle reproduces the upstream foreign-list
//!   checks (`CRASH_COND`/`ERR_FAIL_COND(p_element->data != _data)`):
//!   `insert_*` panics (upstream CRASH), `erase`/`swap`/`move_*`
//!   return `false`/no-op (upstream ERR_FAIL).
//! - `get(index)` panics on out-of-bounds (upstream `CRASH_COND`),
//!   matching the Vector port's crash-on-OOB-get decision.
//! - `pop_*` on an empty list is a silent no-op (upstream `ERR_FAIL`
//!   without a crash), `insert_*(None, v)` appends (upstream null
//!   anchor is `push_back` for both before/after).
//! - `reverse` swaps *values* between mirrored positions (upstream
//!   `SWAP(F->value, B->value)`) — handles keep their slots.
//! - `sort` is a stable merge sort (upstream `SortList` merge; equal
//!   elements keep their relative order — a stronger guarantee, same
//!   as the `Vector::sort` decision).
//! - `Element::erase()` on a dead handle panics instead of the
//!   upstream use-after-free UB.
//! - Deferred: `transfer_to_back` (needs the allocation/transfer
//!   machinery used by the SceneTree queue — revisit with Allocator),
//!   copy/move `operator=` surface via `Clone`/`FromIterator`.

use std::sync::atomic::{AtomicU64, Ordering};

/// Monotonic tag so a handle can tell which list owns its slot.
static NEXT_LIST_ID: AtomicU64 = AtomicU64::new(1);
/// Process-wide node generations: never repeat across slot reuse
/// or `clear`, so a stale handle can never resolve to a
/// replacement node (CodeRabbit finding).
static NEXT_NODE_GEN: AtomicU64 = AtomicU64::new(1);

/// Stable reference to one node of a [`List`] (upstream
/// `List<T>::Element *`).
#[derive(Debug)]
pub struct Element {
    list: u64,
    idx: usize,
    /// Generation of the node this handle was issued for; checked
    /// by both resolvers (stale handles never match a reused slot).
    gen: u64,
}

impl Clone for Element {
    fn clone(&self) -> Self {
        *self
    }
}
impl Copy for Element {}

impl PartialEq for Element {
    fn eq(&self, other: &Self) -> bool {
        self.list == other.list && self.idx == other.idx && self.gen == other.gen
    }
}
impl Eq for Element {}

impl std::hash::Hash for Element {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.list.hash(state);
        self.idx.hash(state);
        self.gen.hash(state);
    }
}

struct Node<T> {
    /// `None` only while the slot is free: removal takes the value
    /// out so dropped resources are released immediately (upstream
    /// deletes the node on erase), not on slot reuse/clear/drop.
    value: Option<T>,
    prev: Option<usize>,
    next: Option<usize>,
    alive: bool,
    /// Alloc-time generation (never repeats — see `NEXT_NODE_GEN`).
    gen: u64,
}

/// Doubly linked list (upstream `List<T, A>`).
pub struct List<T> {
    id: u64,
    nodes: Vec<Node<T>>,
    free: Vec<usize>,
    head: Option<usize>,
    tail: Option<usize>,
    len: usize,
}

impl<T> Default for List<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> List<T> {
    /// Creates an empty list.
    pub fn new() -> Self {
        List {
            id: NEXT_LIST_ID.fetch_add(1, Ordering::Relaxed),
            nodes: Vec::new(),
            free: Vec::new(),
            head: None,
            tail: None,
            len: 0,
        }
    }

    /// Returns the number of elements (upstream `size()`).
    pub fn size(&self) -> usize {
        self.len
    }

    /// Returns whether the list is empty (upstream `is_empty()`).
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn handle(&self, idx: usize) -> Element {
        Element {
            list: self.id,
            idx,
            gen: self.nodes[idx].gen,
        }
    }

    /// Validates a handle against this list and its liveness.
    /// Returns `None` for foreign lists (upstream ERR_FAIL/CRASH is
    /// decided by the caller) and panics for dead slots (upstream
    /// use-after-free UB — documented crash instead).
    fn resolve(&self, elem: Element) -> Option<usize> {
        if elem.list != self.id {
            return None;
        }
        let node = self
            .nodes
            .get(elem.idx)
            .unwrap_or_else(|| panic!("List: element handle out of range"));
        assert!(
            node.gen == elem.gen,
            "List: stale element handle (slot reused)"
        );
        assert!(node.alive, "List: use of an erased element handle");
        Some(elem.idx)
    }

    /// Lenient variant for fallible operations (`erase`/`swap`/
    /// `move_*`): `None` for foreign *or* already-erased handles
    /// (upstream ERR_FAIL → false/no-op; the freed-pointer case is UB
    /// there and fails safe here).
    fn resolve_lenient(&self, elem: Element) -> Option<usize> {
        if elem.list != self.id {
            return None;
        }
        let node = self.nodes.get(elem.idx)?;
        if !node.alive || node.gen != elem.gen {
            return None;
        }
        Some(elem.idx)
    }

    fn alloc_slot(&mut self, value: T) -> usize {
        let gen = NEXT_NODE_GEN.fetch_add(1, Ordering::Relaxed);
        if let Some(idx) = self.free.pop() {
            let node = &mut self.nodes[idx];
            node.value = Some(value);
            node.prev = None;
            node.next = None;
            node.alive = true;
            node.gen = gen;
            idx
        } else {
            self.nodes.push(Node {
                value: Some(value),
                prev: None,
                next: None,
                alive: true,
                gen,
            });
            self.nodes.len() - 1
        }
    }

    /// Stores a new element at the end; returns its handle (upstream
    /// `push_back`).
    pub fn push_back(&mut self, value: T) -> Element {
        let idx = self.alloc_slot(value);
        self.nodes[idx].prev = self.tail;
        if let Some(t) = self.tail {
            self.nodes[t].next = Some(idx);
        } else {
            self.head = Some(idx);
        }
        self.tail = Some(idx);
        self.len += 1;
        self.handle(idx)
    }

    /// Stores a new element at the beginning; returns its handle
    /// (upstream `push_front`).
    pub fn push_front(&mut self, value: T) -> Element {
        let idx = self.alloc_slot(value);
        self.nodes[idx].next = self.head;
        if let Some(h) = self.head {
            self.nodes[h].prev = Some(idx);
        } else {
            self.tail = Some(idx);
        }
        self.head = Some(idx);
        self.len += 1;
        self.handle(idx)
    }

    /// Removes the last element (upstream `pop_back`; no-op when
    /// empty).
    pub fn pop_back(&mut self) {
        if let Some(t) = self.tail {
            let _ = self.erase_index(t);
        }
    }

    /// Removes the first element (upstream `pop_front`; no-op when
    /// empty).
    pub fn pop_front(&mut self) {
        if let Some(h) = self.head {
            let _ = self.erase_index(h);
        }
    }

    /// Inserts after `anchor` (upstream `insert_after`); `None`
    /// appends (null anchor → `push_back`). Panics for a handle from
    /// another list (upstream `CRASH_COND`).
    pub fn insert_after(&mut self, anchor: Option<Element>, value: T) -> Element {
        let idx = match anchor {
            None => return self.push_back(value),
            Some(e) => {
                let a = self
                    .resolve(e)
                    .unwrap_or_else(|| panic!("List: insert_after with a foreign element"));
                a
            }
        };
        let new = self.alloc_slot(value);
        self.nodes[new].prev = Some(idx);
        self.nodes[new].next = self.nodes[idx].next;
        match self.nodes[idx].next {
            Some(n) => self.nodes[n].prev = Some(new),
            None => self.tail = Some(new),
        }
        self.nodes[idx].next = Some(new);
        self.len += 1;
        self.handle(new)
    }

    /// Inserts before `anchor` (upstream `insert_before`); `None`
    /// appends (null anchor → `push_back`). Panics for a handle from
    /// another list (upstream `CRASH_COND`).
    pub fn insert_before(&mut self, anchor: Option<Element>, value: T) -> Element {
        let idx = match anchor {
            None => return self.push_back(value),
            Some(e) => {
                let a = self
                    .resolve(e)
                    .unwrap_or_else(|| panic!("List: insert_before with a foreign element"));
                a
            }
        };
        let new = self.alloc_slot(value);
        self.nodes[new].next = Some(idx);
        self.nodes[new].prev = self.nodes[idx].prev;
        match self.nodes[idx].prev {
            Some(p) => self.nodes[p].next = Some(new),
            None => self.head = Some(new),
        }
        self.nodes[idx].prev = Some(new);
        self.len += 1;
        self.handle(new)
    }

    /// Finds the first element holding `value` (upstream `find`).
    pub fn find<Q>(&self, value: &Q) -> Option<Element>
    where
        T: std::borrow::Borrow<Q>,
        Q: Eq + ?Sized,
    {
        let mut cur = self.head;
        while let Some(i) = cur {
            if matches!(&self.nodes[i].value, Some(v) if v.borrow() == value) {
                return Some(self.handle(i));
            }
            cur = self.nodes[i].next;
        }
        None
    }

    fn erase_index(&mut self, idx: usize) -> bool {
        if !self.nodes[idx].alive {
            return false;
        }
        let prev = self.nodes[idx].prev;
        let next = self.nodes[idx].next;
        match prev {
            Some(p) => self.nodes[p].next = next,
            None => self.head = next,
        }
        match next {
            Some(n) => self.nodes[n].prev = prev,
            None => self.tail = prev,
        }
        self.nodes[idx].alive = false;
        self.nodes[idx].prev = None;
        self.nodes[idx].next = None;
        // Take the payload out so it drops as soon as this call
        // returns (upstream deletes the node), not when the slot
        // is reused or the list dies. Links/liveness/length above
        // are already consistent before the drop runs.
        let removed = self.nodes[idx].value.take();
        self.free.push(idx);
        self.len -= 1;
        drop(removed);
        true
    }

    /// Erases the given element (upstream `erase(Element *)`).
    /// Returns `false` for foreign or already-erased handles
    /// (upstream ERR_FAIL → false).
    pub fn erase(&mut self, elem: Element) -> bool {
        match self.resolve_lenient(elem) {
            None => false,
            Some(idx) => self.erase_index(idx),
        }
    }

    /// Erases the first element holding `value` (upstream
    /// `erase(const T &)`); false when not found.
    pub fn erase_value<Q>(&mut self, value: &Q) -> bool
    where
        T: std::borrow::Borrow<Q>,
        Q: Eq + ?Sized,
    {
        match self.find(value) {
            Some(e) => self.erase(e),
            None => false,
        }
    }

    /// Removes all elements (upstream `clear`).
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.free.clear();
        self.head = None;
        self.tail = None;
        self.len = 0;
    }

    /// Returns the first element handle (upstream `front()`).
    pub fn front(&self) -> Option<Element> {
        self.head.map(|i| self.handle(i))
    }

    /// Returns the last element handle (upstream `back()`).
    pub fn back(&self) -> Option<Element> {
        self.tail.map(|i| self.handle(i))
    }

    /// Next element after `elem` (upstream `Element::next()`).
    pub fn element_next(&self, elem: Element) -> Option<Element> {
        let idx = self.resolve(elem)?;
        self.nodes[idx].next.map(|i| self.handle(i))
    }

    /// Previous element before `elem` (upstream `Element::prev()`).
    pub fn element_prev(&self, elem: Element) -> Option<Element> {
        let idx = self.resolve(elem)?;
        self.nodes[idx].prev.map(|i| self.handle(i))
    }

    /// Shared access to an element's value (upstream `Element::get()`).
    pub fn element(&self, elem: Element) -> &T {
        let idx = self
            .resolve(elem)
            .unwrap_or_else(|| panic!("List: element() with a foreign handle"));
        self.nodes[idx]
            .value
            .as_ref()
            .expect("List: live node without a value")
    }

    /// Mutable access to an element's value (upstream `Element::get()`
    /// non-const / `set`).
    pub fn element_mut(&mut self, elem: Element) -> &mut T {
        let idx = self
            .resolve(elem)
            .unwrap_or_else(|| panic!("List: element_mut() with a foreign handle"));
        self.nodes[idx]
            .value
            .as_mut()
            .expect("List: live node without a value")
    }

    /// Replaces an element's value (upstream `Element::set()`).
    pub fn set(&mut self, elem: Element, value: T) {
        *self.element_mut(elem) = value;
    }

    /// Random access by index (upstream `get(int)`); panics on any
    /// bad index, negative included (upstream `CRASH_BAD_INDEX`).
    /// Godot-shaped `i64` index per crate convention.
    pub fn get(&self, index: i64) -> &T {
        let idx = self.index_of(index);
        self.nodes[idx]
            .value
            .as_ref()
            .expect("List: live node without a value")
    }

    /// Mutable random access (upstream non-const `get(int)`); panics
    /// on any bad index, negative included.
    pub fn get_mut(&mut self, index: i64) -> &mut T {
        let idx = self.index_of(index);
        self.nodes[idx]
            .value
            .as_mut()
            .expect("List: live node without a value")
    }

    fn index_of(&self, index: i64) -> usize {
        assert!(
            (0..self.len as i64).contains(&index),
            "List: index {} out of bounds for size {}",
            index,
            self.len
        );
        let mut cur = self.head.expect("List: index into an empty list");
        for _ in 0..index {
            cur = self.nodes[cur].next.expect("List: list chain broken");
        }
        cur
    }

    /// Swaps the positions of two elements (upstream `swap`), with
    /// the same adjacency handling for neighboring pairs. No-op for
    /// equal or foreign handles (upstream ERR_FAIL).
    pub fn swap(&mut self, left: Element, right: Element) {
        if left == right {
            return;
        }
        let (l, r) = match (self.resolve_lenient(left), self.resolve_lenient(right)) {
            (Some(l), Some(r)) => (l, r),
            _ => return,
        };
        let a_prev = self.nodes[l].prev;
        let a_next = self.nodes[l].next;
        let b_prev = self.nodes[r].prev;
        let b_next = self.nodes[r].next;

        if let Some(p) = a_prev {
            self.nodes[p].next = Some(r);
        } else {
            self.head = Some(r);
        }
        if let Some(p) = b_prev {
            self.nodes[p].next = Some(l);
        } else {
            self.head = Some(l);
        }
        if let Some(n) = a_next {
            self.nodes[n].prev = Some(r);
        } else {
            self.tail = Some(r);
        }
        if let Some(n) = b_next {
            self.nodes[n].prev = Some(l);
        } else {
            self.tail = Some(l);
        }
        self.nodes[l].prev = if a_next == Some(r) { Some(r) } else { b_prev };
        self.nodes[l].next = if b_next == Some(l) { Some(r) } else { b_next };
        self.nodes[r].prev = if b_next == Some(l) { Some(l) } else { a_prev };
        self.nodes[r].next = if a_next == Some(r) { Some(l) } else { a_next };
    }

    /// Moves `elem` to the end (upstream `move_to_back`); no-op when
    /// it is already last or the handle is foreign.
    pub fn move_to_back(&mut self, elem: Element) {
        let idx = match self.resolve_lenient(elem) {
            None => return,
            Some(i) => i,
        };
        if self.nodes[idx].next.is_none() {
            return;
        }
        self.unlink(idx);
        self.nodes[idx].prev = self.tail;
        self.nodes[idx].next = None;
        match self.tail {
            Some(t) => self.nodes[t].next = Some(idx),
            None => self.head = Some(idx),
        }
        self.tail = Some(idx);
    }

    /// Moves `elem` to the front (upstream `move_to_front`); no-op
    /// when it is already first or the handle is foreign.
    pub fn move_to_front(&mut self, elem: Element) {
        let idx = match self.resolve_lenient(elem) {
            None => return,
            Some(i) => i,
        };
        if self.nodes[idx].prev.is_none() {
            return;
        }
        self.unlink(idx);
        self.nodes[idx].next = self.head;
        self.nodes[idx].prev = None;
        match self.head {
            Some(h) => self.nodes[h].prev = Some(idx),
            None => self.tail = Some(idx),
        }
        self.head = Some(idx);
    }

    /// Moves `elem` to just before `where` (upstream `move_before`);
    /// `None` moves it to the back (upstream null `p_where`).
    pub fn move_before(&mut self, elem: Element, where_: Option<Element>) {
        let idx = match self.resolve_lenient(elem) {
            None => return,
            Some(i) => i,
        };
        let target = match where_ {
            None => {
                self.move_to_back(elem);
                return;
            }
            Some(w) => match self.resolve_lenient(w) {
                None => return,
                Some(t) => t,
            },
        };
        if idx == target {
            return;
        }
        self.unlink(idx);
        self.nodes[idx].next = Some(target);
        self.nodes[idx].prev = self.nodes[target].prev;
        match self.nodes[target].prev {
            Some(p) => self.nodes[p].next = Some(idx),
            None => self.head = Some(idx),
        }
        self.nodes[target].prev = Some(idx);
    }

    /// Detaches `idx` from the chain without touching liveness or the
    /// size cache.
    fn unlink(&mut self, idx: usize) {
        let prev = self.nodes[idx].prev;
        let next = self.nodes[idx].next;
        match prev {
            Some(p) => self.nodes[p].next = next,
            None => self.head = next,
        }
        match next {
            Some(n) => self.nodes[n].prev = prev,
            None => self.tail = prev,
        }
        self.nodes[idx].prev = None;
        self.nodes[idx].next = None;
    }

    /// Reverses the list by swapping values between mirrored
    /// positions (upstream `reverse`) — handles keep their slots.
    pub fn reverse(&mut self)
    where
        T: Sized,
    {
        let mut f = self.head;
        let mut b = self.tail;
        for _ in 0..self.len / 2 {
            let (fi, bi) = (f.expect("chain"), b.expect("chain"));
            // Upstream `SWAP(F->value, B->value)` — values move,
            // handles keep their slots and links stay untouched.
            let (lo, hi) = if fi < bi { (fi, bi) } else { (bi, fi) };
            let (left, right) = self.nodes.split_at_mut(hi);
            std::mem::swap(&mut left[lo].value, &mut right[0].value);
            f = self.nodes[fi].next;
            b = self.nodes[bi].prev;
        }
    }

    /// Sorts ascending with a stable merge sort (upstream `sort()` /
    /// `SortList`). `PartialOrd` instead of `Ord` mirrors the C++
    /// `operator<`: NaN keys compare as equal, so they keep their
    /// insertion position (documented deviation — Rust's `Ord`
    /// blanket would otherwise exclude `f32`, which upstream sorts).
    pub fn sort(&mut self)
    where
        T: PartialOrd,
    {
        if self.len < 2 {
            return;
        }
        // Collect alive indices in order, sort by value (stable),
        // relink.
        let mut order: Vec<usize> = Vec::with_capacity(self.len);
        let mut cur = self.head;
        while let Some(i) = cur {
            order.push(i);
            cur = self.nodes[i].next;
        }
        order.sort_by(|&a, &b| {
            self.nodes[a]
                .value
                .partial_cmp(&self.nodes[b].value)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        self.relink(&order);
    }

    /// Sorts with a custom comparator (upstream `sort_custom`).
    pub fn sort_custom<F>(&mut self, mut compare: F)
    where
        F: FnMut(&T, &T) -> std::cmp::Ordering,
    {
        if self.len < 2 {
            return;
        }
        let mut order: Vec<usize> = Vec::with_capacity(self.len);
        let mut cur = self.head;
        while let Some(i) = cur {
            order.push(i);
            cur = self.nodes[i].next;
        }
        order.sort_by(|&a, &b| {
            let va = self.nodes[a]
                .value
                .as_ref()
                .expect("List: live node without a value");
            let vb = self.nodes[b]
                .value
                .as_ref()
                .expect("List: live node without a value");
            compare(va, vb)
        });
        self.relink(&order);
    }

    /// Rebuilds head/tail/neighbor links for the given node order.
    fn relink(&mut self, order: &[usize]) {
        debug_assert_eq!(order.len(), self.len);
        let mut prev: Option<usize> = None;
        for &i in order {
            self.nodes[i].prev = prev;
            prev = Some(i);
        }
        self.head = order.first().copied();
        self.tail = order.last().copied();
        let mut next: Option<usize> = None;
        for &i in order.iter().rev() {
            self.nodes[i].next = next;
            next = Some(i);
        }
    }

    /// Iterates handles front to back.
    pub fn iter(&self) -> ListIter<'_, T> {
        ListIter {
            list: self,
            cur: self.head,
        }
    }
}

/// Iterator over [`Element`] handles (front to back).
pub struct ListIter<'a, T> {
    list: &'a List<T>,
    cur: Option<usize>,
}

impl<T> Iterator for ListIter<'_, T> {
    type Item = Element;
    fn next(&mut self) -> Option<Element> {
        let cur = self.cur?;
        self.cur = self.list.nodes[cur].next;
        Some(self.list.handle(cur))
    }
}

impl<T> FromIterator<T> for List<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut list = List::new();
        for v in iter {
            list.push_back(v);
        }
        list
    }
}

impl<T: Clone> Clone for List<T> {
    /// Deep copy (upstream copy `operator=`).
    fn clone(&self) -> Self {
        self.iter().map(|e| self.element(e).clone()).collect()
    }
}

impl<T: PartialEq> PartialEq for List<T> {
    /// Element-wise value equality (order matters), matching the
    /// golden `compare_lists` helper.
    fn eq(&self, other: &Self) -> bool {
        if self.len != other.len {
            return false;
        }
        self.iter()
            .zip(other.iter())
            .all(|(a, b)| self.element(a) == other.element(b))
    }
}

impl<T: std::fmt::Debug> std::fmt::Debug for List<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.iter().map(|e| self.element(e)))
            .finish()
    }
}
