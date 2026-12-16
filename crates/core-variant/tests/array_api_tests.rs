//! Slice-3 tests for the `Array` method surface: ordering,
//! equality, mutation helpers, registered-less `sort`/`min`/`max`/
//! `bsearch`, `slice`/`duplicate` window semantics, and the
//! string-like `find` family — all pinned against `array.cpp` /
//! `vector.h` @ `f2547cf`.

use core_templates::Error;
use core_variant::{Array, Variant};

fn ints(vals: &[i64]) -> Array {
    vals.iter().map(|&v| Variant::from(v)).collect()
}

// ---------------------------------------------------------------------------
// equality / ordering
// ---------------------------------------------------------------------------

#[test]
fn ordering_matches_upstream_operator_lt() {
    // Element-wise first, then length (array.cpp `operator<`).
    assert!(ints(&[1, 2]) < ints(&[1, 3]));
    assert!(ints(&[1]) < ints(&[1, 1]));
    assert_ne!(
        ints(&[1, 1]).partial_cmp(&ints(&[1])),
        Some(std::cmp::Ordering::Less),
    );
    // Nested elements compare with type-id-first
    // `Variant::operator<` — Int sorts before Float regardless of
    // value (same rule the evaluate Less path uses for arrays).
    let a: Array = vec![Variant::from(1_i64)].into_iter().collect();
    let b: Array = vec![Variant::from(0.0)].into_iter().collect();
    let outer_a: Array = vec![Variant::Array(a.clone())].into_iter().collect();
    let outer_b: Array = vec![Variant::Array(b.clone())].into_iter().collect();
    assert!(outer_a < outer_b);
}

#[test]
fn ordering_with_nan_elements_is_never_none() {
    // Upstream two-way `false` on NaN means `<=` and `>=` both
    // hold; the port returns `Equal` from `partial_cmp` (never
    // `None`) so the default trait methods reproduce that.
    let a: Array = vec![Variant::from(f64::NAN)].into_iter().collect();
    let b: Array = vec![Variant::from(1.0)].into_iter().collect();
    assert_ne!(a.partial_cmp(&b), Some(std::cmp::Ordering::Less));
    assert_ne!(b.partial_cmp(&a), Some(std::cmp::Ordering::Less));
    assert!(a <= b);
    assert!(a >= b);
}

#[test]
fn recursive_equal_is_content_based_and_instance_aware() {
    let a = ints(&[1, 2]);
    let b = ints(&[1, 2]);
    assert!(a.recursive_equal(&b));
    assert!(a.recursive_equal(&a));
    assert!(!a.recursive_equal(&ints(&[1, 2, 3])));
    // Nested content participates (deep equality without `deep`).
    let nested_a: Array = vec![Variant::Array(ints(&[1]))].into_iter().collect();
    let nested_b: Array = vec![Variant::Array(ints(&[1]))].into_iter().collect();
    assert!(nested_a.recursive_equal(&nested_b));
}

#[test]
fn assign_replaces_content_for_every_shared_handle() {
    let mut a = ints(&[1]);
    let handle = a.clone();
    a.assign(&ints(&[9, 8]));
    assert_eq!(handle.size(), 2, "assign writes through the shared buffer");
    assert_eq!(handle.get(0), Some(Variant::from(9_i64)));
    // Self-assign is a no-op (upstream guard).
    a.assign(&a.clone());
    assert_eq!(a.size(), 2);
}

// ---------------------------------------------------------------------------
// mutation helpers
// ---------------------------------------------------------------------------

#[test]
fn insert_accepts_negative_positions_and_rejects_out_of_range() {
    let mut a = ints(&[1, 2, 3]);
    // Negative counts from the end: -1 inserts before the last.
    assert_eq!(a.insert(-1, Variant::from(99)), Error::Ok);
    assert_eq!(
        (0..a.size()).map(|i| a.get(i)).collect::<Vec<_>>(),
        vec![
            Some(Variant::from(1_i64)),
            Some(Variant::from(2_i64)),
            Some(Variant::from(99_i64)),
            Some(Variant::from(3_i64)),
        ]
    );
    // Position == len appends; beyond that fails untouched.
    assert_eq!(a.insert(a.size() as i64, Variant::from(7)), Error::Ok);
    let before = a.size();
    assert_eq!(a.insert(99, Variant::from(0)), Error::InvalidParameter);
    assert_eq!(a.insert(-99, Variant::from(0)), Error::InvalidParameter);
    assert_eq!(a.size(), before, "failed inserts leave the array untouched");
}

#[test]
fn resize_pads_with_nil_truncates_and_rejects_negative() {
    let mut a = ints(&[1, 2]);
    assert_eq!(a.resize(4), Error::Ok);
    assert_eq!(a.get(2), Some(Variant::Nil));
    assert_eq!(a.get(3), Some(Variant::Nil));
    assert_eq!(a.resize(1), Error::Ok);
    assert_eq!(a.size(), 1);
    assert_eq!(a.resize(-1), Error::InvalidParameter);
    assert_eq!(a.reserve(-1), Error::InvalidParameter);
    assert_eq!(a.reserve(8), Error::Ok);
}

#[test]
fn erase_removes_only_the_first_plain_equality_match() {
    let mut a = ints(&[1, 2, 1]);
    a.erase(&Variant::from(1_i64));
    assert_eq!(a.size(), 2);
    assert_eq!(a.get(0), Some(Variant::from(2_i64)), "second 1 survives");
    // Upstream `erase` → `Vector::find` uses plain `==`, NOT the
    // string-like comparator: a StringName probe does not remove a
    // String element (unlike `find`/`has` below).
    let mut s: Array = vec![Variant::from(core_string::GString::from("k"))]
        .into_iter()
        .collect();
    s.erase(&Variant::from(core_string::StringName::from_str("k")));
    assert_eq!(s.size(), 1, "erase stays on Variant::operator==");
}

#[test]
fn find_count_has_use_string_like_equality() {
    // String ↔ StringName match by value (StringLikeVariantComparator).
    let a: Array = vec![
        Variant::from(1_i64),
        Variant::from(core_string::GString::from("k")),
    ]
    .into_iter()
    .collect();
    let probe = Variant::from(core_string::StringName::from_str("k"));
    assert_eq!(a.find(&probe, 0), 1);
    assert_eq!(a.count(&probe), 1);
    assert!(a.has(&probe));
    // Plain-equality elements still match themselves.
    assert_eq!(a.find(&Variant::from(1_i64), 0), 0);
    // `find` has no from-the-end semantics: negative `from` → -1.
    assert_eq!(a.find(&probe, -1), -1);
    // Scanning starts at `from`.
    assert_eq!(a.find(&Variant::from(1_i64), 1), -1);
}

#[test]
fn rfind_clamps_and_counts_negative_from_from_the_end() {
    let a = ints(&[1, 2, 3, 2]);
    assert_eq!(a.rfind(&Variant::from(2_i64), 100), 3, "clamps to last");
    assert_eq!(a.rfind(&Variant::from(2_i64), -1), 3, "from the end");
    assert_eq!(a.rfind(&Variant::from(2_i64), -3), 1, "within window");
    assert_eq!(a.rfind(&Variant::from(9_i64), 0), -1);
}

#[test]
fn pop_variants_follow_upstream_nil_semantics() {
    let mut a = ints(&[1, 2, 3]);
    assert_eq!(a.pop_back(), Variant::from(3_i64));
    assert_eq!(a.pop_front(), Variant::from(1_i64));
    assert_eq!(a.pop_at(-1), Variant::from(2_i64));
    assert_eq!(a.size(), 0);
    assert_eq!(a.pop_back(), Variant::Nil, "empty pops yield Nil");
    assert_eq!(a.pop_at(0), Variant::Nil);
    let mut b = ints(&[1, 2]);
    assert_eq!(b.pop_at(5), Variant::Nil, "OOB leaves the array alone");
    assert_eq!(b.size(), 2);
    assert_eq!(b.front(), Variant::from(1_i64));
    assert_eq!(b.back(), Variant::from(2_i64));
    b.push_front(Variant::from(0));
    assert_eq!(b.front(), Variant::from(0_i64));
    let empty = Array::new();
    assert_eq!(empty.front(), Variant::Nil);
    assert_eq!(empty.back(), Variant::Nil);
    assert_eq!(empty.pick_random(), Variant::Nil);
}

#[test]
fn remove_at_negative_and_out_of_range() {
    let mut a = ints(&[1, 2, 3]);
    a.remove_at(-1);
    assert_eq!(a.size(), 2, "negative removes from the end");
    a.remove_at(99);
    assert_eq!(a.size(), 2, "OOB is a silent no-op");
    a.fill(Variant::from(7));
    assert_eq!(a.count(&Variant::from(7_i64)), 2);
}

// ---------------------------------------------------------------------------
// registered-less algorithms
// ---------------------------------------------------------------------------

#[test]
fn min_max_follow_registered_less_and_nil_out_on_invalid_pairs() {
    let a = ints(&[3, 1, 2]);
    assert_eq!(a.min(), Variant::from(1_i64));
    assert_eq!(a.max(), Variant::from(3_i64));
    // int/float mix is a registered pair.
    let mixed: Array = vec![Variant::from(5_i64), Variant::from(-0.5)]
        .into_iter()
        .collect();
    assert_eq!(mixed.min(), Variant::from(-0.5));
    // Invalid comparison → Nil (upstream returns Variant()).
    let bad: Array = vec![
        Variant::from(1_i64),
        Variant::from(core_string::GString::from("k")),
    ]
    .into_iter()
    .collect();
    assert_eq!(bad.min(), Variant::Nil);
    assert_eq!(bad.max(), Variant::Nil);
    assert_eq!(Array::new().min(), Variant::Nil);
    assert_eq!(Array::new().max(), Variant::Nil);
}

#[test]
fn sort_uses_registered_less_and_keeps_invalid_pairs_in_place() {
    let mut a = ints(&[3, 1, 2]);
    a.sort();
    assert_eq!(
        (0..a.size()).map(|i| a.get(i)).collect::<Vec<_>>(),
        vec![
            Some(Variant::from(1_i64)),
            Some(Variant::from(2_i64)),
            Some(Variant::from(3_i64)),
        ]
    );
    // Unregistered pairs (Int vs String) are "not before" either
    // way — stable sort leaves their relative order untouched.
    let mut bad: Array = vec![
        Variant::from(2_i64),
        Variant::from(core_string::GString::from("k")),
        Variant::from(1_i64),
    ]
    .into_iter()
    .collect();
    bad.sort();
    assert_eq!(bad.get(0), Some(Variant::from(2_i64)));
    assert_eq!(
        bad.get(1),
        Some(Variant::from(core_string::GString::from("k")))
    );
    assert_eq!(bad.get(2), Some(Variant::from(1_i64)));
}

#[test]
fn bsearch_splits_equal_runs_by_the_before_flag() {
    let a = ints(&[1, 2, 2, 3]);
    let two = Variant::from(2_i64);
    assert_eq!(a.bsearch(&two, true), 1, "first equal position");
    assert_eq!(a.bsearch(&two, false), 3, "past the equal run");
    assert_eq!(a.bsearch(&Variant::from(9_i64), true), 4);
    assert_eq!(a.bsearch(&Variant::from(0_i64), false), 0);
}

// ---------------------------------------------------------------------------
// windows / copies / randomness
// ---------------------------------------------------------------------------

#[test]
fn slice_handles_steps_negative_bounds_and_error_paths() {
    let a = ints(&[0, 1, 2, 3, 4, 5]);
    let win = a.slice(1, 4, 1, false);
    assert_eq!(win.size(), 3);
    assert_eq!(win.get(0), Some(Variant::from(1_i64)));
    assert_eq!(win.get(2), Some(Variant::from(3_i64)));
    // Negative bounds count from the end.
    let tail = a.slice(-3, -1, 1, false);
    assert_eq!(tail.size(), 2);
    assert_eq!(tail.get(0), Some(Variant::from(3_i64)));
    // Step 2 skips.
    let stepped = a.slice(0, 6, 2, false);
    assert_eq!(stepped.size(), 3);
    assert_eq!(stepped.get(1), Some(Variant::from(2_i64)));
    // Reverse step.
    let rev = a.slice(4, 1, -1, false);
    assert_eq!(rev.size(), 3);
    assert_eq!(rev.get(0), Some(Variant::from(4_i64)));
    // Error paths → empty (upstream ERR_FAIL messages, silent here).
    assert_eq!(a.slice(0, 4, 0, false).size(), 0, "step cannot be zero");
    let empty = Array::new();
    assert_eq!(empty.slice(0, 3, 1, false).size(), 0, "empty → empty");
    assert_eq!(a.slice(99, 100, 1, false).size(), 0, "begin past end");
    // Decreasing bounds with a positive step → empty.
    assert_eq!(a.slice(4, 1, 1, false).size(), 0);
}

#[test]
fn duplicate_is_independent_and_deep_rebuilds_nested_buffers() {
    let nested = ints(&[1]);
    let outer: Array = vec![Variant::Array(nested.clone())].into_iter().collect();
    // Shallow: nested buffers stay shared (upstream CoW copy).
    let shallow = outer.duplicate(false);
    assert_eq!(shallow.size(), 1);
    if let Some(Variant::Array(inner)) = shallow.get(0) {
        let mut inner = inner;
        inner.push_back(Variant::from(2));
        assert_eq!(
            nested.size(),
            2,
            "shallow duplicate shares the nested buffer"
        );
        assert_eq!(outer.get(0), Some(Variant::Array(nested.clone())));
        assert_eq!(inner.size(), 2);
    } else {
        panic!("expected nested Array");
    }
    // Deep: rebuild on a fresh outer so the shallow mutation above
    // does not leak into this check.
    let fresh: Array = vec![Variant::Array(ints(&[1]))].into_iter().collect();
    let deep = fresh.duplicate(true);
    if let Some(Variant::Array(mut inner)) = deep.get(0) {
        inner.push_back(Variant::from(3));
        match fresh.get(0) {
            Some(Variant::Array(orig)) => {
                assert_eq!(orig.size(), 1, "deep duplicate detached the nested buffer");
            }
            other => panic!("expected nested Array, got {other:?}"),
        }
    } else {
        panic!("expected nested Array");
    }
    // Top-level independence.
    let mut src = ints(&[1]);
    let copy = src.duplicate(false);
    src.push_back(Variant::from(2));
    assert_eq!(copy.size(), 1, "duplicate always allocates a new buffer");
}

#[test]
fn append_array_snapshots_even_when_self_referential() {
    let mut a = ints(&[1, 2]);
    a.append_array(&a.clone());
    assert_eq!(a.size(), 4, "self-append doubles, like CowData::append");
    assert_eq!(a.get(3), Some(Variant::from(2_i64)));
    let b = ints(&[7]);
    a.append_array(&b);
    assert_eq!(a.size(), 5);
    assert_eq!(a.get(4), Some(Variant::from(7_i64)));
}

#[test]
fn shuffle_and_pick_random_preserve_the_multiset() {
    let mut a = ints(&[1, 2, 3, 4, 5]);
    let before = a.count(&Variant::from(3_i64));
    a.shuffle();
    assert_eq!(a.size(), 5);
    assert_eq!(a.count(&Variant::from(3_i64)), before, "multiset preserved");
    // n < 2 is a no-op; empty pick_random → Nil (covered elsewhere).
    let mut one = ints(&[9]);
    one.shuffle();
    assert_eq!(one.get(0), Some(Variant::from(9_i64)));
    let picked = a.pick_random();
    assert!(a.has(&picked), "pick_random returns an element");
}
