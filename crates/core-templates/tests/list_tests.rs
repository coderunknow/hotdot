//! Golden ports of Godot `tests/core/templates/test_list.cpp`
//! (upstream @ f2547cf), plus semantic cases for the documented
//! deviations: `Element` handles are `(list-id, slot)` instead of raw
//! pointers (foreign-list checks preserved), dead-handle access panics
//! instead of UB, and the Variant/Color swap case is expressed with
//! `String` values (Variant lands with Phase 2).

use core_templates::list::{Element, List};

fn populate_integers(list: &mut List<i32>, num: usize) -> Vec<Element> {
    list.clear();
    (0..num as i32).map(|i| list.push_back(i)).collect()
}

fn compare_lists<T: PartialEq + std::fmt::Debug>(result: &List<T>, expected: &List<T>) {
    assert_eq!(result.size(), expected.size(), "size mismatch");
    let mut r = result.front();
    let mut e = expected.front();
    for _ in 0..result.size() {
        let (re, ee) = (
            r.expect("result chain ended early"),
            e.expect("expected chain ended early"),
        );
        assert_eq!(result.element(re), expected.element(ee));
        r = result.element_next(re);
        e = expected.element_next(ee);
    }
    assert!(r.is_none());
    assert!(e.is_none());
    let mut r = result.back();
    let mut e = expected.back();
    for _ in 0..result.size() {
        let (re, ee) = (
            r.expect("result chain ended early"),
            e.expect("expected chain ended early"),
        );
        assert_eq!(result.element(re), expected.element(ee));
        r = result.element_prev(re);
        e = expected.element_prev(ee);
    }
    assert!(r.is_none());
    assert!(e.is_none());
}

#[test]
fn list_initialization() {
    let list: List<i32> = [0, 1, 2, 3, 4].into_iter().collect();
    assert_eq!(list.size(), 5);
    assert_eq!(list.get(0), &0);
    assert_eq!(list.get(1), &1);
    assert_eq!(list.get(2), &2);
    assert_eq!(list.get(3), &3);
    assert_eq!(list.get(4), &4);
}

#[test]
fn list_push_pop_back() {
    let mut list: List<&str> = List::new();
    let mut n = list.push_back("A");
    assert_eq!(list.element(n), &"A");
    n = list.push_back("B");
    assert_eq!(list.element(n), &"B");
    n = list.push_back("C");
    assert_eq!(list.element(n), &"C");
    assert_eq!(list.size(), 3);
    assert!(!list.is_empty());

    let mut v;
    v = *list.element(list.back().unwrap());
    list.pop_back();
    assert_eq!(v, "C");
    v = *list.element(list.back().unwrap());
    list.pop_back();
    assert_eq!(v, "B");
    v = *list.element(list.back().unwrap());
    list.pop_back();
    assert_eq!(v, "A");

    assert_eq!(list.size(), 0);
    assert!(list.is_empty());
    assert!(list.back().is_none());
    assert!(list.front().is_none());
}

#[test]
fn list_push_pop_front() {
    let mut list: List<&str> = List::new();
    let mut n = list.push_front("A");
    assert_eq!(list.element(n), &"A");
    n = list.push_front("B");
    assert_eq!(list.element(n), &"B");
    n = list.push_front("C");
    assert_eq!(list.element(n), &"C");
    assert_eq!(list.size(), 3);
    assert!(!list.is_empty());

    let mut v;
    v = *list.element(list.front().unwrap());
    list.pop_front();
    assert_eq!(v, "C");
    v = *list.element(list.front().unwrap());
    list.pop_front();
    assert_eq!(v, "B");
    v = *list.element(list.front().unwrap());
    list.pop_front();
    assert_eq!(v, "A");

    assert_eq!(list.size(), 0);
    assert!(list.is_empty());
    assert!(list.back().is_none());
    assert!(list.front().is_none());
}

#[test]
fn list_set_and_get() {
    let mut list: List<&str> = List::new();
    list.push_back("A");
    let n = list.front().unwrap();
    assert_eq!(list.element(n), &"A");
    list.set(n, "X");
    assert_eq!(list.element(n), &"X");
}

#[test]
fn list_insert_before() {
    let mut list: List<&str> = List::new();
    let a = list.push_back("A");
    let b = list.push_back("B");
    let c = list.push_back("C");
    list.insert_before(Some(b), "I");
    assert_eq!(list.element(list.element_next(a).unwrap()), &"I");
    let c_prev_prev = list.element_prev(list.element_prev(c).unwrap()).unwrap();
    assert_eq!(list.element(c_prev_prev), &"I");
    assert_eq!(
        list.element(list.element_next(list.front().unwrap()).unwrap()),
        &"I"
    );
    let back_prev_prev = list
        .element_prev(list.element_prev(list.back().unwrap()).unwrap())
        .unwrap();
    assert_eq!(list.element(back_prev_prev), &"I");
}

#[test]
fn list_insert_after() {
    let mut list: List<&str> = List::new();
    let a = list.push_back("A");
    let b = list.push_back("B");
    let c = list.push_back("C");
    list.insert_after(Some(b), "I");
    assert_eq!(
        list.element(list.element_next(list.element_next(a).unwrap()).unwrap()),
        &"I"
    );
    assert_eq!(list.element(list.element_prev(c).unwrap()), &"I");
    assert_eq!(
        list.element(
            list.element_next(list.element_next(list.front().unwrap()).unwrap())
                .unwrap()
        ),
        &"I"
    );
    assert_eq!(
        list.element(list.element_prev(list.back().unwrap()).unwrap()),
        &"I"
    );
}

#[test]
fn list_insert_before_null() {
    // Upstream null anchor → push_back for insert_before.
    let mut list: List<&str> = List::new();
    let a = list.push_back("A");
    let b = list.push_back("B");
    let c = list.push_back("C");
    list.insert_before(None, "I");
    assert_eq!(list.element(list.element_next(a).unwrap()), &"B");
    assert_eq!(list.element(b), &"B");
    let c_prev_prev = list.element_prev(list.element_prev(c).unwrap()).unwrap();
    assert_eq!(list.element(c_prev_prev), &"A");
    assert_eq!(
        list.element(list.element_next(list.front().unwrap()).unwrap()),
        &"B"
    );
    let back_prev_prev = list
        .element_prev(list.element_prev(list.back().unwrap()).unwrap())
        .unwrap();
    assert_eq!(list.element(back_prev_prev), &"B");
    assert_eq!(list.element(list.back().unwrap()), &"I");
}

#[test]
fn list_insert_after_null() {
    // Upstream null anchor → push_back for insert_after as well.
    let mut list: List<&str> = List::new();
    let a = list.push_back("A");
    let b = list.push_back("B");
    let c = list.push_back("C");
    list.insert_after(None, "I");
    assert_eq!(list.element(list.element_next(a).unwrap()), &"B");
    assert_eq!(list.element(b), &"B");
    let c_prev_prev = list.element_prev(list.element_prev(c).unwrap()).unwrap();
    assert_eq!(list.element(c_prev_prev), &"A");
    assert_eq!(
        list.element(list.element_next(list.front().unwrap()).unwrap()),
        &"B"
    );
    let back_prev_prev = list
        .element_prev(list.element_prev(list.back().unwrap()).unwrap())
        .unwrap();
    assert_eq!(list.element(back_prev_prev), &"B");
    assert_eq!(list.element(list.back().unwrap()), &"I");
}

#[test]
fn list_find() {
    let mut list: List<i32> = List::new();
    let n = populate_integers(&mut list, 10);
    for i in 0..10i32 {
        let found = list.find(&i).expect("missing");
        assert_eq!(list.element(n[i as usize]), list.element(found));
    }
}

#[test]
fn list_erase_by_value() {
    let mut list: List<i32> = List::new();
    let n = populate_integers(&mut list, 4);
    assert_eq!(
        list.element(
            list.element_next(list.element_next(list.front().unwrap()).unwrap())
                .unwrap()
        ),
        &2
    );
    let erased = list.erase_value(&2); // 0, 1, 3.
    assert!(erased);
    assert_eq!(list.size(), 3);
    assert_eq!(list.element(list.front().unwrap()), &0);
    assert_eq!(
        list.element(
            list.element_next(list.element_next(list.front().unwrap()).unwrap())
                .unwrap()
        ),
        &3
    );
    assert_eq!(list.element(list.back().unwrap()), &3);
    assert_eq!(
        list.element(list.element_prev(list.back().unwrap()).unwrap()),
        &1
    );
    assert_eq!(list.element(list.element_next(n[1]).unwrap()), &3);
    assert_eq!(list.element(list.element_prev(n[3]).unwrap()), &1);

    let erased = list.erase_value(&9000); // Doesn't exist.
    assert!(!erased);
}

#[test]
fn list_erase_by_element() {
    let mut list: List<i32> = List::new();
    let n = populate_integers(&mut list, 4);
    let erased = list.erase(n[2]);
    assert!(erased);
    assert_eq!(list.size(), 3);
    assert_eq!(list.element(list.element_next(n[1]).unwrap()), &3);
    assert_eq!(list.element(list.element_prev(n[3]).unwrap()), &1);
    // Erased handle is dead: further erase reports false (upstream
    // would be UB on the freed pointer; we fail safe).
    assert!(!list.erase(n[2]));
}

#[test]
fn list_element_erase() {
    // Upstream `Element::erase()` — same as list.erase(elem) here.
    let mut list: List<i32> = List::new();
    let n = populate_integers(&mut list, 4);
    assert!(list.erase(n[2]));
    assert_eq!(list.size(), 3);
    assert_eq!(list.element(list.element_next(n[1]).unwrap()), &3);
    assert_eq!(list.element(list.element_prev(n[3]).unwrap()), &1);
}

#[test]
fn list_clear() {
    let mut list: List<i32> = List::new();
    let _n = populate_integers(&mut list, 100);
    list.clear();
    assert_eq!(list.size(), 0);
    assert!(list.is_empty());
}

#[test]
fn list_invert() {
    let mut list: List<i32> = List::new();
    let _n = populate_integers(&mut list, 4);
    list.reverse();
    assert_eq!(list.element(list.front().unwrap()), &3);
    assert_eq!(
        list.element(list.element_next(list.front().unwrap()).unwrap()),
        &2
    );
    assert_eq!(
        list.element(list.element_prev(list.back().unwrap()).unwrap()),
        &1
    );
    assert_eq!(list.element(list.back().unwrap()), &0);
}

#[test]
fn list_move_to_front() {
    let mut list: List<i32> = List::new();
    let n = populate_integers(&mut list, 4);
    list.move_to_front(n[3]);
    assert_eq!(list.element(list.front().unwrap()), &3);
    assert_eq!(list.element(list.back().unwrap()), &2);
}

#[test]
fn list_move_to_back() {
    let mut list: List<i32> = List::new();
    let n = populate_integers(&mut list, 4);
    list.move_to_back(n[0]);
    assert_eq!(list.element(list.back().unwrap()), &0);
    assert_eq!(list.element(list.front().unwrap()), &1);
}

#[test]
fn list_move_before() {
    let mut list: List<i32> = List::new();
    let n = populate_integers(&mut list, 4);
    list.move_before(n[3], Some(n[1]));
    let front_next = list.element_next(list.front().unwrap()).unwrap();
    assert_eq!(list.element(front_next), list.element(n[3]));
}

#[test]
fn list_sort() {
    let mut result: List<&str> = ["D", "B", "A", "C"].into_iter().collect();
    result.sort();
    let expected: List<&str> = ["A", "B", "C", "D"].into_iter().collect();
    compare_lists(&result, &expected);

    let mut empty_result: List<i32> = List::new();
    empty_result.sort();
    let empty_expected: List<i32> = List::new();
    compare_lists(&empty_result, &empty_expected);

    let mut one_result: List<i32> = [1].into_iter().collect();
    one_result.sort();
    let one_expected: List<i32> = [1].into_iter().collect();
    compare_lists(&one_result, &one_expected);

    let mut reversed_result: List<f32> = [2.0, 1.5, 1.0].into_iter().collect();
    reversed_result.sort();
    let reversed_expected: List<f32> = [1.0, 1.5, 2.0].into_iter().collect();
    compare_lists(&reversed_result, &reversed_expected);

    let mut already_sorted: List<i32> = [1, 2, 3, 4, 5].into_iter().collect();
    already_sorted.sort();
    let already_expected: List<i32> = [1, 2, 3, 4, 5].into_iter().collect();
    compare_lists(&already_sorted, &already_expected);

    let mut with_duplicates: List<i32> = [1, 2, 3, 1, 2, 3].into_iter().collect();
    with_duplicates.sort();
    let dup_expected: List<i32> = [1, 1, 2, 2, 3, 3].into_iter().collect();
    compare_lists(&with_duplicates, &dup_expected);
}

#[test]
fn list_swap_adjacent_front_and_back() {
    let mut list: List<i32> = List::new();
    let n = populate_integers(&mut list, 2);
    list.swap(list.front().unwrap(), list.back().unwrap());
    assert!(list.element_prev(list.front().unwrap()).is_none());
    assert_ne!(
        list.front().unwrap(),
        list.element_next(list.front().unwrap()).unwrap()
    );
    assert_eq!(list.front().unwrap(), n[1]);
    assert_eq!(list.back().unwrap(), n[0]);
    assert!(list.element_next(list.back().unwrap()).is_none());
    assert_ne!(
        list.back().unwrap(),
        list.element_prev(list.back().unwrap()).unwrap()
    );
}

#[test]
fn list_swap_first_adjacent_pair() {
    let mut list: List<i32> = List::new();
    let n = populate_integers(&mut list, 4);
    list.swap(n[0], n[1]);
    assert!(list.element_prev(list.front().unwrap()).is_none());
    assert_ne!(
        list.front().unwrap(),
        list.element_next(list.front().unwrap()).unwrap()
    );
    assert_eq!(list.front().unwrap(), n[1]);
    assert_eq!(list.element_next(list.front().unwrap()).unwrap(), n[0]);
    assert_eq!(list.element_prev(list.back().unwrap()).unwrap(), n[2]);
    assert_eq!(list.back().unwrap(), n[3]);
    assert!(list.element_next(list.back().unwrap()).is_none());
    assert_ne!(
        list.back().unwrap(),
        list.element_prev(list.back().unwrap()).unwrap()
    );
}

#[test]
fn list_swap_middle_adjacent_pair() {
    let mut list: List<i32> = List::new();
    let n = populate_integers(&mut list, 4);
    list.swap(n[1], n[2]);
    assert!(list.element_prev(list.front().unwrap()).is_none());
    assert_eq!(list.front().unwrap(), n[0]);
    assert_eq!(list.element_next(list.front().unwrap()).unwrap(), n[2]);
    assert_eq!(list.element_prev(list.back().unwrap()).unwrap(), n[1]);
    assert_eq!(list.back().unwrap(), n[3]);
    assert!(list.element_next(list.back().unwrap()).is_none());
}

#[test]
fn list_swap_last_adjacent_pair() {
    let mut list: List<i32> = List::new();
    let n = populate_integers(&mut list, 4);
    list.swap(n[2], n[3]);
    assert!(list.element_prev(list.front().unwrap()).is_none());
    assert_eq!(list.front().unwrap(), n[0]);
    assert_eq!(list.element_next(list.front().unwrap()).unwrap(), n[1]);
    assert_eq!(list.element_prev(list.back().unwrap()).unwrap(), n[3]);
    assert_eq!(list.back().unwrap(), n[2]);
    assert!(list.element_next(list.back().unwrap()).is_none());
}

#[test]
fn list_swap_first_cross_pair() {
    let mut list: List<i32> = List::new();
    let n = populate_integers(&mut list, 4);
    list.swap(n[0], n[2]);
    assert!(list.element_prev(list.front().unwrap()).is_none());
    assert_eq!(list.front().unwrap(), n[2]);
    assert_eq!(list.element_next(list.front().unwrap()).unwrap(), n[1]);
    assert_eq!(list.element_prev(list.back().unwrap()).unwrap(), n[0]);
    assert_eq!(list.back().unwrap(), n[3]);
    assert!(list.element_next(list.back().unwrap()).is_none());
}

#[test]
fn list_swap_last_cross_pair() {
    let mut list: List<i32> = List::new();
    let n = populate_integers(&mut list, 4);
    list.swap(n[1], n[3]);
    assert!(list.element_prev(list.front().unwrap()).is_none());
    assert_eq!(list.front().unwrap(), n[0]);
    assert_eq!(list.element_next(list.front().unwrap()).unwrap(), n[3]);
    assert_eq!(list.element_prev(list.back().unwrap()).unwrap(), n[2]);
    assert_eq!(list.back().unwrap(), n[1]);
    assert!(list.element_next(list.back().unwrap()).is_none());
}

#[test]
fn list_swap_edges() {
    let mut list: List<i32> = List::new();
    let n = populate_integers(&mut list, 4);
    list.swap(n[1], n[3]);
    assert!(list.element_prev(list.front().unwrap()).is_none());
    assert_eq!(list.front().unwrap(), n[0]);
    assert_eq!(list.element_next(list.front().unwrap()).unwrap(), n[3]);
    assert_eq!(list.element_prev(list.back().unwrap()).unwrap(), n[2]);
    assert_eq!(list.back().unwrap(), n[1]);
    assert!(list.element_next(list.back().unwrap()).is_none());
}

#[test]
fn list_swap_middle_values_check() {
    let mut list: List<&str> = List::new();
    let n1 = list.push_back("Still");
    let n2 = list.push_back("waiting");
    let n3 = list.push_back("for");
    let n4 = list.push_back("Godot.");
    assert_eq!(list.element(n1), &"Still");
    assert_eq!(list.element(n4), &"Godot.");
    assert_eq!(list.element(list.front().unwrap()), &"Still");
    assert_eq!(
        list.element(list.element_next(list.front().unwrap()).unwrap()),
        &"waiting"
    );
    assert_eq!(
        list.element(list.element_prev(list.back().unwrap()).unwrap()),
        &"for"
    );
    assert_eq!(list.element(list.back().unwrap()), &"Godot.");

    list.swap(n2, n3);
    assert_eq!(
        list.element(list.element_next(list.front().unwrap()).unwrap()),
        &"for"
    );
    assert_eq!(
        list.element(list.element_prev(list.back().unwrap()).unwrap()),
        &"waiting"
    );
}

#[test]
fn list_swap_front_and_back_values_check() {
    // Upstream uses List<Variant> (str + Color); Phase 2 ports
    // Variant — two distinct &'static str values exercise the same
    // element-identity/value-movement semantics.
    let mut list: List<&str> = List::new();
    let n_str = list.push_back("Godot");
    let n_color = list.push_back("Blue");
    assert_eq!(list.element(list.front().unwrap()), &"Godot");
    assert_eq!(list.element(list.back().unwrap()), &"Blue");
    list.swap(n_str, n_color);
    assert_eq!(list.element(list.front().unwrap()), &"Blue");
    assert_eq!(list.element(list.back().unwrap()), &"Godot");
}

#[test]
fn list_swap_adjacent_back_and_front_no_infinite_loop() {
    let mut list: List<i32> = List::new();
    let n = populate_integers(&mut list, 2);
    list.swap(n[1], n[0]);
    let mut it = list.front();
    let mut steps = 0;
    while let Some(e) = it {
        let prev_it = it;
        it = list.element_next(e);
        if it == prev_it {
            panic!("Infinite loop detected.");
        }
        steps += 1;
        assert!(steps <= 4, "chain grew unexpectedly");
    }
}

#[test]
fn list_foreign_handle_checks() {
    // Upstream CRASH_COND/ERR_FAIL on `p_element->data != _data`.
    let mut a: List<i32> = List::new();
    let mut b: List<i32> = List::new();
    let fa = a.push_back(1);
    let fb = b.push_back(2);
    // Foreign insert crashes (upstream CRASH_COND).
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut a2: List<i32> = List::new();
        a2.push_back(1);
        a2.insert_before(Some(fb), 9);
    }));
    assert!(result.is_err(), "foreign insert_before must panic");
    // Foreign erase/swap/move fail soft (upstream ERR_FAIL).
    assert!(!a.erase(fb));
    a.swap(fa, fb);
    assert_eq!(a.size(), 1);
    a.move_to_front(fb);
    a.move_to_back(fb);
    a.move_before(fb, Some(fa));
    assert_eq!(a.size(), 1);
    // Foreign read panics (documented).
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| a.element(fb)));
    assert!(result.is_err());
}

#[test]
fn list_stability_of_sort_custom() {
    // Equal keys keep insertion order (documented stable guarantee).
    let mut list: List<(i32, &str)> = List::new();
    list.push_back((1, "a"));
    list.push_back((0, "x"));
    list.push_back((1, "b"));
    list.push_back((0, "y"));
    list.push_back((1, "c"));
    list.sort_custom(|a, b| a.0.cmp(&b.0));
    let keys: Vec<&str> = list.iter().map(|e| list.element(e).1).collect();
    assert_eq!(keys, ["x", "y", "a", "b", "c"]);
}

#[test]
fn list_get_oob_panics_like_crash_bad_index() {
    // Upstream `CRASH_BAD_INDEX` fires for negative AND too-large
    // indices; `get` takes Godot-shaped i64 per crate convention.
    let list: List<i32> = [10, 20].into_iter().collect();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| list.get(-1)));
    assert!(result.is_err(), "negative index must panic");
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| list.get(2)));
    assert!(result.is_err(), "index == size must panic");
    assert_eq!(list.get(1), &20);
}

#[test]
fn list_stale_handle_cannot_touch_reused_slot() {
    // CodeRabbit finding: after erase + push_back the OLD handle
    // must not erase/read the replacement node (slot reuse restores
    // `alive`, so liveness alone cannot distinguish them).
    let mut list = List::new();
    let old = list.push_back("A");
    assert!(list.erase(old));
    let replacement = list.push_back("B");
    assert!(!list.erase(old), "stale handle is inert after reuse");
    assert_eq!(list.size(), 1);
    assert_eq!(*list.element(replacement), "B");
    // Strict reads through the stale handle fail (panic = the
    // documented use-after-free crash), so only lenient ops are
    // checked here; the current handle still works.
    assert!(list.erase(replacement));
    assert_eq!(list.size(), 0);
}

#[test]
fn list_erase_drops_payload_before_returning() {
    // CodeRabbit finding: removal must release the payload (like
    // upstream's node delete), not keep it in the tombstone until
    // slot reuse/clear/drop.
    use std::cell::Cell;
    use std::rc::Rc;
    struct Dropper(Rc<Cell<u32>>);
    impl Drop for Dropper {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }
    let drops = Rc::new(Cell::new(0));
    let mut list = List::new();
    list.push_back(Dropper(Rc::clone(&drops)));
    assert_eq!(drops.get(), 0);
    list.pop_back();
    assert_eq!(drops.get(), 1, "payload dropped by the time pop returns");
    assert_eq!(list.size(), 0);
    // clear() releases any remaining payloads immediately too.
    list.push_back(Dropper(Rc::clone(&drops)));
    list.clear();
    assert_eq!(drops.get(), 2, "clear drops payloads");
}

#[test]
fn list_handle_survives_clear_reuse() {
    // Generation is process-wide: a handle issued before clear()
    // can never resolve to a node allocated afterwards.
    let mut list = List::new();
    let old = list.push_back(1);
    list.clear();
    let fresh = list.push_back(2);
    assert_ne!(old, fresh, "generations differ after clear");
    // Lenient ops with the pre-clear handle are inert.
    assert!(!list.erase(old));
    assert_eq!(list.size(), 1);
    assert_eq!(*list.element(fresh), 2);
}
