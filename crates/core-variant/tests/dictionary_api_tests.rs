//! Slice-3 tests for the `Dictionary` method surface: string-like
//! key interop, `get_*` variants, `find_key`/`has_all`, key sorting
//! with the registered `OP_LESS`, merge/duplicate/assign
//! semantics, and insertion-ordered access — pinned against
//! `dictionary.cpp` @ `f2547cf`.

use core_string::{GString, StringName};
use core_variant::{Array, Dictionary, Variant};

fn s(key: &str) -> Variant {
    Variant::from(GString::from(key))
}

fn sn(key: &str) -> Variant {
    Variant::from(StringName::from_str(key))
}

// ---------------------------------------------------------------------------
// key lookups
// ---------------------------------------------------------------------------

#[test]
fn string_and_stringname_keys_are_interchangeable() {
    // Upstream keys its hash map with StringLikeVariantComparator:
    // a String key is found (and erased) through a StringName probe
    // and vice versa.
    let mut d = Dictionary::new();
    d.set(s("health"), Variant::from(100_i64));
    assert!(d.has(&sn("health")));
    assert_eq!(d.get(&sn("health")), Some(Variant::from(100_i64)));
    assert_eq!(d.get_valid(&sn("health")), Variant::from(100_i64));
    // Overwriting through the other string type updates the SAME
    // entry and keeps its iteration position.
    d.set(sn("health"), Variant::from(80_i64));
    assert_eq!(d.size(), 1);
    assert_eq!(d.keys().get(0), Some(s("health")));
    assert!(d.erase(&sn("health")), "erase also matches by value");
    assert_eq!(d.size(), 0);
    assert!(!d.has(&s("health")));
}

#[test]
fn get_default_and_get_or_add() {
    let mut d = Dictionary::new();
    d.set(s("a"), Variant::from(1_i64));
    assert_eq!(
        d.get_default(&s("a"), Variant::from(-1_i64)),
        Variant::from(1_i64),
        "present keys ignore the default"
    );
    assert_eq!(
        d.get_default(&s("b"), Variant::from(-1_i64)),
        Variant::from(-1_i64),
        "absent keys yield the default"
    );
    assert_eq!(
        d.get_or_add(s("b"), Variant::from(7_i64)),
        Variant::from(7_i64),
        "first call inserts the default"
    );
    assert_eq!(
        d.get_or_add(s("b"), Variant::from(9_i64)),
        Variant::from(7_i64),
        "second call returns the stored value"
    );
    assert_eq!(d.get_valid(&s("missing")), Variant::Nil);
}

#[test]
fn has_all_and_find_key() {
    let mut d = Dictionary::new();
    d.set(s("x"), Variant::from(1_i64));
    d.set(s("y"), Variant::from(2_i64));
    let both: Array = vec![s("x"), s("y")].into_iter().collect();
    let partial: Array = vec![s("x"), s("z")].into_iter().collect();
    assert!(d.has_all(&both));
    assert!(!d.has_all(&partial));
    // find_key scans values in insertion order (plain equality).
    assert_eq!(d.find_key(&Variant::from(2_i64)), s("y"));
    assert_eq!(d.find_key(&Variant::from(99_i64)), Variant::Nil);
}

// ---------------------------------------------------------------------------
// ordering / bulk operations
// ---------------------------------------------------------------------------

#[test]
fn sort_orders_keys_with_registered_less() {
    let mut d = Dictionary::new();
    d.set(s("c"), Variant::from(3_i64));
    d.set(s("a"), Variant::from(1_i64));
    d.set(s("b"), Variant::from(2_i64));
    d.sort();
    let keys = d.keys();
    assert_eq!(keys.get(0), Some(s("a")));
    assert_eq!(keys.get(1), Some(s("b")));
    assert_eq!(keys.get(2), Some(s("c")));
    // Values ride along with their keys.
    assert_eq!(d.get_value_at_index(0), Variant::from(1_i64));
    // Unregistered key pairs (Int vs String) are "not before"
    // either way — stable order survives.
    let mut mixed = Dictionary::new();
    mixed.set(Variant::from(2_i64), Variant::from("two"));
    mixed.set(s("a"), Variant::from("aye"));
    mixed.set(Variant::from(1_i64), Variant::from("one"));
    mixed.sort();
    assert_eq!(mixed.get_key_at_index(0), Variant::from(2_i64));
    assert_eq!(mixed.get_key_at_index(1), s("a"));
    assert_eq!(mixed.get_key_at_index(2), Variant::from(1_i64));
}

#[test]
fn merge_honors_overwrite_and_merged_returns_a_copy() {
    let mut base = Dictionary::new();
    base.set(s("a"), Variant::from(1_i64));
    base.set(s("b"), Variant::from(2_i64));
    let mut other = Dictionary::new();
    other.set(s("b"), Variant::from(20_i64));
    other.set(s("c"), Variant::from(3_i64));

    // Without overwrite: existing values stay. `duplicate(false)`
    // gives an independent buffer — a plain `clone()` would share
    // with `base` (reference semantics, same as upstream).
    let mut kept = base.duplicate(false);
    kept.merge(&other, false);
    assert_eq!(kept.get(&s("b")), Some(Variant::from(2_i64)));
    assert_eq!(kept.get(&s("c")), Some(Variant::from(3_i64)));
    assert_eq!(kept.size(), 3);

    // With overwrite: incoming values win.
    let mut over = base.duplicate(false);
    over.merge(&other, true);
    assert_eq!(over.get(&s("b")), Some(Variant::from(20_i64)));
    assert_eq!(over.size(), 3);

    // A clone shares the buffer, so merging through it is visible
    // on the original (upstream Dictionary copy is a reference).
    let mut handle = base.clone();
    handle.merge(&other, true);
    assert_eq!(
        base.get(&s("b")),
        Some(Variant::from(20_i64)),
        "cloned handles observe the merge"
    );

    // merged() duplicates first, so it returns a fresh dictionary
    // without touching the receiver's entries further.
    let fresh_base = {
        let mut d = Dictionary::new();
        d.set(s("a"), Variant::from(1_i64));
        d.set(s("b"), Variant::from(2_i64));
        d
    };
    let merged = fresh_base.merged(&other, true);
    assert_eq!(fresh_base.get(&s("b")), Some(Variant::from(2_i64)));
    assert_eq!(merged.get(&s("b")), Some(Variant::from(20_i64)));
    // Self-merge is snapshot-safe.
    let mut alone = Dictionary::new();
    alone.set(s("k"), Variant::from(1_i64));
    alone.merge(&alone.clone(), true);
    assert_eq!(alone.size(), 1);
}

#[test]
fn keys_values_and_indexed_access_keep_insertion_order() {
    let mut d = Dictionary::new();
    d.set(s("first"), Variant::from(1_i64));
    d.set(s("second"), Variant::from(2_i64));
    d.set(s("third"), Variant::from(3_i64));
    // Overwriting an existing key keeps its position.
    d.set(s("first"), Variant::from(10_i64));

    let keys = d.keys();
    let values = d.values();
    assert_eq!(keys.size(), 3);
    assert_eq!(keys.get(0), Some(s("first")));
    assert_eq!(keys.get(2), Some(s("third")));
    assert_eq!(values.get(0), Some(Variant::from(10_i64)));
    assert_eq!(d.get_key_at_index(1), s("second"));
    assert_eq!(d.get_value_at_index(2), Variant::from(3_i64));
    // Out of range (and negative) → Nil, like upstream ERR_FAIL.
    assert_eq!(d.get_key_at_index(3), Variant::Nil);
    assert_eq!(d.get_value_at_index(-1), Variant::Nil);
}

// ---------------------------------------------------------------------------
// copies / equality
// ---------------------------------------------------------------------------

#[test]
fn duplicate_is_independent_and_deep_rebuilds_nested_containers() {
    let inner = {
        let mut i = Dictionary::new();
        i.set(s("deep"), Variant::from(1_i64));
        i
    };
    let mut outer = Dictionary::new();
    outer.set(s("nest"), Variant::from(inner.clone()));

    // Shallow: the nested dictionary stays shared.
    let shallow = outer.duplicate(false);
    if let Some(Variant::Dictionary(mut nested)) = shallow.get(&s("nest")) {
        nested.set(s("deep"), Variant::from(2_i64));
        assert_eq!(
            inner.get(&s("deep")),
            Some(Variant::from(2_i64)),
            "shallow duplicate shares the nested buffer"
        );
    } else {
        panic!("expected nested Dictionary");
    }
    // Deep: the nested dictionary is rebuilt.
    let deep = outer.duplicate(true);
    if let Some(Variant::Dictionary(mut nested)) = deep.get(&s("nest")) {
        nested.set(s("deep"), Variant::from(3_i64));
        assert_eq!(
            inner.get(&s("deep")),
            Some(Variant::from(2_i64)),
            "deep duplicate detached the nested buffer"
        );
    } else {
        panic!("expected nested Dictionary");
    }
    // Top-level independence.
    outer.set(s("extra"), Variant::from(true));
    assert_eq!(shallow.size(), 1, "duplicate allocates a fresh buffer");
}

#[test]
fn assign_replaces_entries_for_every_shared_handle() {
    let mut a = Dictionary::new();
    a.set(s("old"), Variant::from(1_i64));
    let handle = a.clone();
    let mut src = Dictionary::new();
    src.set(s("new"), Variant::from(2_i64));
    a.assign(&src);
    assert_eq!(handle.size(), 1, "assign writes through the shared buffer");
    assert_eq!(handle.get(&s("new")), Some(Variant::from(2_i64)));
    assert_eq!(handle.get(&s("old")), None);
    // Self-assign is a no-op.
    a.assign(&a.clone());
    assert_eq!(a.size(), 1);
}

#[test]
fn content_equality_uses_string_like_keys() {
    let mut a = Dictionary::new();
    a.set(s("k"), Variant::from(1_i64));
    let mut b = Dictionary::new();
    b.set(sn("k"), Variant::from(1_i64));
    assert_eq!(a, b, "String and StringName keys find each other");
    b.set(sn("k"), Variant::from(2_i64));
    assert_ne!(a, b, "value mismatch still distinguishes");
    let mut c = Dictionary::new();
    c.set(s("k"), Variant::from(1_i64));
    c.set(s("extra"), Variant::from(0_i64));
    assert_ne!(a, c, "size mismatch distinguishes");
}

#[test]
fn reserve_and_clear_round_out_the_surface() {
    let mut d = Dictionary::new();
    d.reserve(64);
    d.reserve(-1); // no-op, like upstream's capacity hint
    d.set(s("a"), Variant::from(1_i64));
    assert_eq!(d.size(), 1);
    d.clear();
    assert!(d.is_empty());
    assert_eq!(d.iter().len(), 0);
}

fn sorted_keys(input: &[i64]) -> Vec<i64> {
    let mut d = Dictionary::new();
    for (i, &k) in input.iter().enumerate() {
        d.set(Variant::from(k), Variant::from(i as i64));
    }
    d.sort();
    let arr = d.keys();
    let mut keys = Vec::new();
    for i in 0..arr.size() {
        match arr.get(i) {
            Some(Variant::Int(x)) => keys.push(x),
            other => panic!("unexpected key {other:?}"),
        }
    }
    keys
}

#[test]
fn dict_sort_is_a_total_order() {
    let cases: Vec<Vec<i64>> = vec![
        vec![3, 1, 2],
        vec![5, 4, 3, 2, 1],
        vec![1, 2, 3, 4, 5],
        vec![2, 9, 1, 8, 3, 7],
        vec![10, -5, 7, 0, 42, 6, 3],
        vec![100, 50, 75, 25, 80, 60, 90, 10, 95, 5, 45, 35, 85, 15, 70],
        vec![7, 6, 5, 4, 3, 2, 1, 0],
        vec![0, 7, 1, 6, 2, 5, 3, 4],
    ];
    for case in cases {
        let mut want = case.clone();
        want.sort();
        let got = sorted_keys(&case);
        assert_eq!(got, want, "input {case:?}");
    }
}
