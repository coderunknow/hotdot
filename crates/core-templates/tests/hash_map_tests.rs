//! Golden ports of Godot `tests/core/templates/test_hash_map.cpp`
//! (upstream @ f2547cf). `Iterator` handles are key identities here;
//! `map[k]` panics on missing keys for shared index (C++ inserts on
//! the non-const operator[] — covered by `IndexMut`/`get_or_insert_
//! default` in the golden `Sort` case).

use core_templates::HashMap;

#[test]
fn hash_map_list_initialization() {
    let map: HashMap<i32, &str> = [(0, "A"), (1, "B"), (2, "C"), (3, "D"), (4, "E")]
        .into_iter()
        .collect();
    assert_eq!(map.size(), 5);
    assert_eq!(map[&0], "A");
    assert_eq!(map[&1], "B");
    assert_eq!(map[&2], "C");
    assert_eq!(map[&3], "D");
    assert_eq!(map[&4], "E");
}

#[test]
fn hash_map_list_initialization_with_existing_elements() {
    let map: HashMap<i32, &str> = [(0, "A"), (0, "B"), (0, "C"), (0, "D"), (0, "E")]
        .into_iter()
        .collect();
    assert_eq!(map.size(), 1);
    assert_eq!(map[&0], "E");
}

#[test]
fn hash_map_insert_element() {
    let mut map: HashMap<i32, i32> = HashMap::new();
    let e = map.insert(42, 84);
    assert_eq!(e.key(), &42);
    assert_eq!(map[&42], 84);
    assert!(map.has(&42));
    assert!(map.find(&42).is_some());
}

#[test]
fn hash_map_overwrite_element() {
    let mut map: HashMap<i32, i32> = HashMap::new();
    map.insert(42, 84);
    map.insert(42, 1234);
    assert_eq!(map[&42], 1234);
}

#[test]
fn hash_map_erase_via_element() {
    let mut map: HashMap<i32, i32> = HashMap::new();
    let e = map.insert(42, 84);
    assert!(map.remove(&e));
    assert!(!map.has(&42));
    assert!(map.find(&42).is_none());
}

#[test]
fn hash_map_erase_via_key() {
    let mut map: HashMap<i32, i32> = HashMap::new();
    map.insert(42, 84);
    assert!(map.erase(&42));
    assert!(!map.has(&42));
    assert!(map.find(&42).is_none());
    assert!(!map.erase(&42));
}

#[test]
fn hash_map_size() {
    let mut map: HashMap<i32, i32> = HashMap::new();
    map.insert(42, 84);
    map.insert(123, 84);
    map.insert(123, 84);
    map.insert(0, 84);
    map.insert(123485, 84);
    assert_eq!(map.size(), 4);
}

#[test]
fn hash_map_iteration() {
    let mut map: HashMap<i32, i32> = HashMap::new();
    map.insert(42, 84);
    map.insert(123, 12385);
    map.insert(0, 12934);
    map.insert(123485, 1238888);
    map.insert(123, 111111);
    let expected = [(42, 84), (123, 111111), (0, 12934), (123485, 1238888)];
    let got: Vec<(i32, i32)> = map.iter().map(|(k, v)| (*k, *v)).collect();
    assert_eq!(got, expected);
}

#[test]
fn hash_map_const_iteration() {
    let mut map: HashMap<i32, i32> = HashMap::new();
    map.insert(42, 84);
    map.insert(123, 12385);
    map.insert(0, 12934);
    map.insert(123485, 1238888);
    map.insert(123, 111111);
    let const_map = map.clone();
    // The golden pushes a fifth pair into its expected Vector that
    // the four-element range-for never consumes; the copy iterates
    // the four unique entries in insertion order, same as `map`.
    let expected = [(42, 84), (123, 111111), (0, 12934), (123485, 1238888)];
    let got: Vec<(i32, i32)> = const_map.iter().map(|(k, v)| (*k, *v)).collect();
    assert_eq!(got, expected);
}

#[test]
fn hash_map_sort() {
    let mut hashmap: HashMap<i32, i32> = HashMap::new();
    let shuffled_ints = [6, 1, 9, 8, 3, 0, 4, 5, 7, 2];
    for i in shuffled_ints {
        hashmap[&i] = i;
    }
    hashmap.sort();
    let mut i = 0;
    for (k, _v) in hashmap.iter() {
        assert_eq!(*k, i);
        i += 1;
    }
    hashmap.sort_by(|ak, _av, bk, _bv| bk.cmp(ak));
    for (k, _v) in hashmap.iter() {
        i -= 1;
        assert_eq!(*k, i);
    }
}

#[test]
fn hash_map_remove_handle_survives_other_erases() {
    // Element handles are key identities (upstream node pointers stay
    // valid while other entries are removed).
    let mut map: HashMap<i32, i32> = HashMap::new();
    let e0 = map.insert(0, 10);
    let _e1 = map.insert(1, 11);
    let _e2 = map.insert(2, 12);
    assert!(map.erase(&1));
    assert!(map.erase(&2));
    assert!(map.remove(&e0));
    assert_eq!(map.size(), 0);
}

#[test]
fn hash_map_insertion_order_kept_across_overwrite_and_erase() {
    // Overwrite keeps position; erase preserves the relative order of
    // the remaining entries (upstream element-list semantics).
    let mut map: HashMap<i32, i32> = HashMap::new();
    map.insert(1, 1);
    map.insert(2, 2);
    map.insert(3, 3);
    map.insert(4, 4);
    map.insert(2, 22); // overwrite: position kept
    map.erase(&3); // remaining: 1, 2, 4
    let got: Vec<(i32, i32)> = map.iter().map(|(k, v)| (*k, *v)).collect();
    assert_eq!(got, [(1, 1), (2, 22), (4, 4)]);
}

#[test]
fn hash_map_stale_handle_cannot_erase_replacement() {
    // CodeRabbit finding: after erase+reinsert at the same key the
    // OLD handle must not delete the new entry.
    let mut map: HashMap<i32, i32> = HashMap::new();
    let old = map.insert(7, 1);
    assert!(map.remove(&old));
    let replacement = map.insert(7, 2);
    assert!(!map.remove(&old), "stale handle is inert");
    assert_eq!(map.get(&7), Some(&2), "replacement survives");
    assert!(map.remove(&replacement), "current handle works");
    assert!(map.is_empty());
}

#[test]
fn hash_map_handle_from_another_map_is_inert() {
    let mut a: HashMap<i32, i32> = HashMap::new();
    let mut b: HashMap<i32, i32> = HashMap::new();
    let ha = a.insert(7, 1);
    let _hb = b.insert(7, 1);
    assert!(!b.remove(&ha), "foreign handle cannot erase");
    assert!(a.has(&7) && b.has(&7));
}

#[test]
fn hash_map_handle_identity_survives_overwrite_sort_and_erases() {
    let mut map: HashMap<i32, i32> = HashMap::new();
    let e = map.insert(5, 1);
    map.insert(5, 2); // overwrite keeps identity
    let _other = map.insert(6, 3);
    map.sort();
    assert!(map.remove(&e), "identity survives overwrite + sort");
    assert_eq!(map.get(&5), None);
    assert_eq!(map.get(&6), Some(&3));
}

#[test]
fn hash_map_clone_gets_fresh_map_identity() {
    // Self-audit: a cloned map must not accept handles issued by
    // the original (they would otherwise share map_id + serials).
    let mut a: HashMap<i32, i32> = HashMap::new();
    let h = a.insert(1, 1);
    let mut b = a.clone();
    assert!(!b.remove(&h), "original's handle is inert in the clone");
    assert!(b.has(&1));
    // Handles issued inside the clone still work there.
    let hb = b.find(&1).expect("present");
    assert!(b.remove(&hb));
    assert!(a.has(&1), "original unaffected");
}
