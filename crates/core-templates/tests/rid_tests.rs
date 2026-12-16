//! Golden tests ported from Godot `tests/core/templates/test_rid.cpp`
//! @ `f2547cf`. The `RID_Owner` thread-safety case requires the
//! allocator (`rid_owner.h`), which is deferred with the resource
//! phases.

use core_templates::RID;

#[test]
fn default_constructor() {
    let rid = RID::default();
    assert_eq!(rid.get_id(), 0);
}

#[test]
fn factory_method() {
    let rid = RID::from_uint64(1);
    assert_eq!(rid.get_id(), 1);
}

#[test]
fn operators() {
    let rid = RID::from_uint64(1);

    let rid_zero = RID::from_uint64(0);
    let rid_one = RID::from_uint64(1);
    let rid_two = RID::from_uint64(2);

    assert!(rid != rid_zero);
    assert!(rid == rid_one);
    assert!(rid != rid_two);

    assert!(!(rid < rid_zero));
    assert!(!(rid < rid_one));
    assert!(rid < rid_two);

    assert!(!(rid <= rid_zero));
    assert!(rid <= rid_one);
    assert!(rid <= rid_two);

    assert!(rid > rid_zero);
    assert!(!(rid > rid_one));
    assert!(!(rid > rid_two));

    assert!(rid >= rid_zero);
    assert!(rid >= rid_one);
    assert!(!(rid >= rid_two));

    assert!(rid != rid_zero);
    assert!(!(rid != rid_one));
    assert!(rid != rid_two);
}

#[test]
fn is_valid_and_is_null() {
    let rid_zero = RID::from_uint64(0);
    let rid_one = RID::from_uint64(1);

    assert!(!rid_zero.is_valid());
    assert!(rid_zero.is_null());

    assert!(rid_one.is_valid());
    assert!(!rid_one.is_null());
}

#[test]
fn get_local_index() {
    assert_eq!(RID::from_uint64(1).get_local_index(), 1);
    assert_eq!(
        RID::from_uint64(4_294_967_295).get_local_index(),
        4_294_967_295
    );
    assert_eq!(RID::from_uint64(4_294_967_297).get_local_index(), 1);
}
