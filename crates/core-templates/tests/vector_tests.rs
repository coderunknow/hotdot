//! Golden tests ported from Godot `tests/core/templates/test_vector.cpp`
//! @ `f2547cf`.
//!
//! Adaptations (documented, not faked):
//! - "To byte array" cases are deferred with `to_byte_array`
//!   (needs a byte-view trait; see `vector.rs` module docs).
//! - "Cyclic Reference" exercises C++ destructor/CoW ordering and
//!   has no Rust equivalent (no copy-on-write, `Drop` cannot
//!   observe backing storage).
//! - "Sort custom" uses a local case-insensitive comparator; the
//!   upstream `NaturalNoCaseComparator` depends on natural
//!   string comparison, deferred with the string extras.

use core_templates::Vector;

fn five() -> Vector<i64> {
    let mut v = Vector::new();
    for i in 0..5 {
        v.push_back(i);
    }
    v
}

#[test]
fn list_initialization() {
    let vector = Vector::from(vec![0, 1, 2, 3, 4]);

    assert_eq!(vector.size(), 5);
    assert_eq!(vector[0], 0);
    assert_eq!(vector[1], 1);
    assert_eq!(vector[2], 2);
    assert_eq!(vector[3], 3);
    assert_eq!(vector[4], 4);
}

#[test]
fn push_back_status_matches_upstream_error_polarity() {
    // Upstream `Vector::push_back` returns CowData's `Error`; `OK`
    // (0) converts to `false`, so success is `false` — pinned so the
    // counter-intuitive polarity cannot "be fixed" by accident.
    let mut v: core_templates::Vector<i32> = core_templates::Vector::new();
    assert!(!v.push_back(1), "success must be false (OK == 0)");
    assert!(!v.append(2), "append inherits the polarity");
}

#[test]
fn push_back_and_append() {
    let mut vector = Vector::new();
    vector.push_back(0);
    vector.push_back(1);
    vector.push_back(2);
    vector.push_back(3);
    // Alias for `push_back`.
    vector.append(4);

    assert_eq!(vector[0], 0);
    assert_eq!(vector[1], 1);
    assert_eq!(vector[2], 2);
    assert_eq!(vector[3], 3);
    assert_eq!(vector[4], 4);
}

#[test]
fn append_array() {
    let mut vector = Vector::new();
    vector.push_back(1);
    vector.push_back(2);

    let mut vector_other = Vector::new();
    vector_other.push_back(128);
    vector_other.push_back(129);
    vector.append_array(&vector_other);

    assert_eq!(vector.size(), 4);
    assert_eq!(vector[0], 1);
    assert_eq!(vector[1], 2);
    assert_eq!(vector[2], 128);
    assert_eq!(vector[3], 129);
}

#[test]
fn insert() {
    let mut vector = Vector::new();
    vector.insert(0, 2);
    vector.insert(0, 8);
    vector.insert(2, 5);
    vector.insert(1, 5);
    vector.insert(0, -2);

    assert_eq!(vector.size(), 5);
    assert_eq!(vector[0], -2);
    assert_eq!(vector[1], 8);
    assert_eq!(vector[2], 5);
    assert_eq!(vector[3], 2);
    assert_eq!(vector[4], 5);
}

#[test]
fn ordered_insert() {
    let mut vector = Vector::new();
    vector.ordered_insert(2);
    vector.ordered_insert(8);
    vector.ordered_insert(5);
    vector.ordered_insert(5);
    vector.ordered_insert(-2);

    assert_eq!(vector.size(), 5);
    assert_eq!(vector[0], -2);
    assert_eq!(vector[1], 2);
    assert_eq!(vector[2], 5);
    assert_eq!(vector[3], 5);
    assert_eq!(vector[4], 8);
}

#[test]
fn insert_and_ordered_insert() {
    let mut vector = Vector::new();
    vector.ordered_insert(2);
    vector.ordered_insert(8);
    vector.insert(0, 5);
    vector.ordered_insert(5);
    vector.insert(1, -2);

    assert_eq!(vector.size(), 5);
    assert_eq!(vector[0], 5);
    assert_eq!(vector[1], -2);
    assert_eq!(vector[2], 2);
    assert_eq!(vector[3], 5);
    assert_eq!(vector[4], 8);
}

#[test]
fn fill_large_array_and_modify_it() {
    let mut vector = Vector::new();
    vector.resize(1_000_000);
    vector.fill(0x60d07);

    vector[200] = 0;
    assert_eq!(vector.size(), 1_000_000);
    assert_eq!(vector[0], 0x60d07);
    assert_eq!(vector[200], 0);
    assert_eq!(vector[499_999], 0x60d07);
    assert_eq!(vector[999_999], 0x60d07);
    vector.remove_at(200);
    assert_eq!(vector[200], 0x60d07);

    vector.clear();
    assert_eq!(vector.size(), 0);
}

#[test]
fn copy_creation() {
    let vector = five();

    let mut vector_other = vector.clone();
    vector_other.remove_at(0);
    assert_eq!(vector_other[0], 1);
    assert_eq!(vector_other[1], 2);
    assert_eq!(vector_other[2], 3);
    assert_eq!(vector_other[3], 4);

    // Make sure the original vector isn't modified.
    assert_eq!(vector[0], 0);
    assert_eq!(vector[1], 1);
    assert_eq!(vector[2], 2);
    assert_eq!(vector[3], 3);
    assert_eq!(vector[4], 4);
}

#[test]
fn duplicate() {
    let vector = five();

    let mut vector_other = vector.duplicate();
    vector_other.remove_at(0);
    assert_eq!(vector_other[0], 1);
    assert_eq!(vector_other[1], 2);
    assert_eq!(vector_other[2], 3);
    assert_eq!(vector_other[3], 4);

    // Make sure the original vector isn't modified.
    assert_eq!(vector[0], 0);
    assert_eq!(vector[1], 1);
    assert_eq!(vector[2], 2);
    assert_eq!(vector[3], 3);
    assert_eq!(vector[4], 4);
}

#[test]
fn get_and_set() {
    let mut vector = five();

    assert_eq!(*vector.get(0), 0);
    assert_eq!(*vector.get(1), 1);
    vector.set(2, 256);
    assert_eq!(*vector.get(2), 256);
    assert_eq!(*vector.get(3), 3);

    // Invalid (but should not crash): setting out of bounds.
    vector.set(6, 500);

    assert_eq!(*vector.get(4), 4);
}

#[test]
fn slice() {
    let vector = five();

    let slice0 = vector.slice(0, 0);
    assert_eq!(slice0.size(), 0);

    let slice1 = vector.slice(1, 3);
    assert_eq!(slice1.size(), 2);
    assert_eq!(slice1[0], 1);
    assert_eq!(slice1[1], 2);

    let slice2 = vector.slice(1, -1);
    assert_eq!(slice2.size(), 3);
    assert_eq!(slice2[0], 1);
    assert_eq!(slice2[1], 2);
    assert_eq!(slice2[2], 3);

    let slice3 = vector.slice_from(3);
    assert_eq!(slice3.size(), 2);
    assert_eq!(slice3[0], 3);
    assert_eq!(slice3[1], 4);

    let slice4 = vector.slice(2, -2);
    assert_eq!(slice4.size(), 1);
    assert_eq!(slice4[0], 2);

    let slice5 = vector.slice_from(-2);
    assert_eq!(slice5.size(), 2);
    assert_eq!(slice5[0], 3);
    assert_eq!(slice5[1], 4);

    let slice6 = vector.slice(2, 42);
    assert_eq!(slice6.size(), 3);
    assert_eq!(slice6[0], 2);
    assert_eq!(slice6[1], 3);
    assert_eq!(slice6[2], 4);

    // Expected to fail (begin > end) — yields empty.
    let slice7 = vector.slice(5, 1);
    assert_eq!(slice7.size(), 0);
}

#[test]
fn find_and_has() {
    let mut vector = Vector::new();
    for v in [3, 1, 4, 0, 2] {
        vector.push_back(v);
    }

    assert_eq!(vector[0], 3);
    assert_eq!(vector[1], 1);
    assert_eq!(vector[2], 4);
    assert_eq!(vector[3], 0);
    assert_eq!(vector[4], 2);

    assert_eq!(vector.find_from0(&0), 3);
    assert_eq!(vector.find_from0(&1), 1);
    assert_eq!(vector.find_from0(&2), 4);
    assert_eq!(vector.find_from0(&3), 0);
    assert_eq!(vector.find_from0(&4), 2);

    assert_eq!(vector.find_from0(&-1), -1);
    assert_eq!(vector.find_from0(&5), -1);

    assert!(vector.has(&0));
    assert!(vector.has(&1));
    assert!(vector.has(&2));
    assert!(vector.has(&3));
    assert!(vector.has(&4));

    assert!(!vector.has(&-1));
    assert!(!vector.has(&5));
}

#[test]
fn remove_at() {
    let mut vector = five();

    vector.remove_at(0);
    assert_eq!(vector[0], 1);
    assert_eq!(vector[1], 2);
    assert_eq!(vector[2], 3);
    assert_eq!(vector[3], 4);

    vector.remove_at(2);
    assert_eq!(vector[0], 1);
    assert_eq!(vector[1], 2);
    assert_eq!(vector[2], 4);

    vector.remove_at(1);
    assert_eq!(vector[0], 1);
    assert_eq!(vector[1], 4);

    vector.remove_at(0);
    assert_eq!(vector[0], 4);
}

#[test]
fn remove_at_and_find() {
    let mut vector = five();

    assert_eq!(vector.size(), 5);

    vector.remove_at(0);
    assert_eq!(vector.size(), 4);

    assert_eq!(vector.find_from0(&0), -1);
    assert_ne!(vector.find_from0(&1), -1);
    assert_ne!(vector.find_from0(&2), -1);
    assert_ne!(vector.find_from0(&3), -1);
    assert_ne!(vector.find_from0(&4), -1);

    vector.remove_at(vector.find_from0(&3));
    assert_eq!(vector.size(), 3);
    assert_eq!(vector.find_from0(&3), -1);
    assert_ne!(vector.find_from0(&1), -1);
    assert_ne!(vector.find_from0(&2), -1);
    assert_ne!(vector.find_from0(&4), -1);

    vector.remove_at(vector.find_from0(&2));
    assert_eq!(vector.size(), 2);
    assert_eq!(vector.find_from0(&2), -1);
    assert_ne!(vector.find_from0(&1), -1);
    assert_ne!(vector.find_from0(&4), -1);

    vector.remove_at(vector.find_from0(&4));
    assert_eq!(vector.size(), 1);
    assert_eq!(vector.find_from0(&4), -1);
    assert_ne!(vector.find_from0(&1), -1);

    vector.remove_at(0);
    assert!(vector.is_empty());
    assert_eq!(vector.size(), 0);
}

#[test]
fn erase() {
    let mut vector = Vector::new();
    for v in [1, 3, 0, 2, 4] {
        vector.push_back(v);
    }

    assert_eq!(vector.find_from0(&2), 3);

    vector.erase(&2);

    assert_eq!(vector.find_from0(&2), -1);
    assert_eq!(vector.size(), 4);
}

#[test]
fn size_resize_reserve() {
    let mut vector = Vector::new();
    assert!(vector.is_empty());
    assert_eq!(vector.size(), 0);

    vector.resize(10);
    assert_eq!(vector.size(), 10);

    vector.resize(5);
    assert_eq!(vector.size(), 5);

    vector.remove_at(0);
    vector.remove_at(0);
    vector.remove_at(0);
    assert_eq!(vector.size(), 2);

    vector.clear();
    assert_eq!(vector.size(), 0);
    assert!(vector.is_empty());

    vector.push_back(0);
    vector.push_back(0);
    vector.push_back(0);
    assert_eq!(vector.size(), 3);

    vector.push_back(0);
    assert_eq!(vector.size(), 4);
}

#[test]
fn sort() {
    let mut vector = Vector::new();
    for v in [2, 8, -4, 5] {
        vector.push_back(v);
    }
    vector.sort();

    assert_eq!(vector.size(), 4);
    assert_eq!(vector[0], -4);
    assert_eq!(vector[1], 2);
    assert_eq!(vector[2], 5);
    assert_eq!(vector[3], 8);
}

#[test]
fn sort_custom() {
    // Case-insensitive comparator (stand-in for upstream
    // `NaturalNoCaseComparator`; see module docs).
    fn no_case(a: &&str, b: &&str) -> bool {
        a.to_lowercase() < b.to_lowercase()
    }

    let mut vector: Vector<&str> = Vector::new();
    for v in [
        "world", "World", "Hello", "10Hello", "12Hello", "01Hello", "1Hello", ".Hello",
    ] {
        vector.push_back(v);
    }
    vector.sort_custom(no_case);

    assert_eq!(vector.size(), 8);
    // ASCII case-insensitive order (the upstream golden uses
    // natural digit-run ordering via `NaturalNoCaseComparator`,
    // deferred with the string extras — see module docs). Ties
    // ("world" vs "World") resolve by stable input order —
    // documented deviation from upstream's unstable quicksort.
    assert_eq!(vector[0], ".Hello");
    assert_eq!(vector[1], "01Hello");
    assert_eq!(vector[2], "10Hello");
    assert_eq!(vector[3], "12Hello");
    assert_eq!(vector[4], "1Hello");
    assert_eq!(vector[5], "Hello");
    assert_eq!(vector[6], "world");
    assert_eq!(vector[7], "World");
}

#[test]
fn search() {
    let mut vector = Vector::new();
    for v in [1, 2, 3, 5, 8] {
        vector.push_back(v);
    }
    assert_eq!(vector.bsearch(&2, true), 1);
    assert_eq!(vector.bsearch(&2, false), 2);
    assert_eq!(vector.bsearch(&5, true), 3);
    assert_eq!(vector.bsearch(&5, false), 4);
}

#[test]
fn operators() {
    let mut vector = Vector::new();
    for v in [2, 8, -4, 5] {
        vector.push_back(v);
    }

    let mut vector_other = Vector::new();
    for v in [2, 8, -4, 5] {
        vector_other.push_back(v);
    }

    assert_eq!(vector, vector_other);

    vector_other.push_back(10);
    assert_ne!(vector, vector_other);
}

#[test]
fn find_negative_from() {
    // `find`/`rfind` negative-from arithmetic (Vector::find
    // formula; upstream covers it via Span tests).
    let vector = five();

    assert_eq!(vector.find(&4, -1), 4);
    assert_eq!(vector.find(&3, -2), 3);
    assert_eq!(vector.find(&3, -10), -1); // -10 + 5 = -5 → out of range
    assert_eq!(vector.rfind_last(&3), 3);
    assert_eq!(vector.rfind(&1, 1), 1);
    assert_eq!(vector.rfind(&2, 0), -1); // 2 is past index 0
}
