//! Tests for the pure `ResourceUID` text codec and registry
//! (`core/io/resource_uid.cpp` @ f2547cf). Cache-file I/O, the
//! singleton, and `create_id` are deferred (documented in the
//! module docs).

use core_templates::{id_to_text, text_to_id, ResourceUid, INVALID_ID};

#[test]
fn id_to_text_known_values() {
    // Upstream comment: "Max 0x7FFFFFFFFFFFFFFF (uid://d4n4ub6itg400)
    // size is 13 characters."
    assert_eq!(id_to_text(0), "uid://a");
    assert_eq!(id_to_text(-1), "uid://<invalid>");
    assert_eq!(id_to_text(-42), "uid://<invalid>");
    let max = id_to_text(i64::MAX);
    assert!(max.starts_with("uid://"));
    assert_eq!(max.len(), 6 + 13, "13 payload chars: {max}");
}

#[test]
fn text_to_id_known_values() {
    assert_eq!(text_to_id("uid://a"), 0);
    assert_eq!(text_to_id("uid://<invalid>"), INVALID_ID);
    assert_eq!(text_to_id("not-a-uid"), INVALID_ID);
    assert_eq!(text_to_id("uid://A"), INVALID_ID, "uppercase rejected");
    assert_eq!(text_to_id("uid://a_b"), INVALID_ID, "underscore rejected");
    // Empty body decodes to 0 (upstream loop never runs).
    assert_eq!(text_to_id("uid://"), 0);
}

#[test]
fn roundtrip_all_short_ids() {
    // Every id the 1- and 2-char codecs can produce round-trips.
    for id in 0..34_i64 * 34 {
        let text = id_to_text(id);
        assert_eq!(text_to_id(&text), id, "id {id} -> {text}");
    }
}

#[test]
fn roundtrip_random_ids() {
    // Deterministic pseudo-random ids across the positive i64 range.
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..10_000 {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let id = ((state >> 1) & 0x7FFF_FFFF_FFFF_FFFF) as i64;
        let text = id_to_text(id);
        assert_eq!(text_to_id(&text), id, "id {id} -> {text}");
        assert!(text.len() <= 6 + 13);
    }
}

#[test]
fn decode_quirks_match_upstream() {
    // Upstream decode maps 'z' -> 25 (encode never emits it) and
    // '9' -> 34 == base (so uid://9 and uid://ba share an id).
    assert_eq!(
        text_to_id("uid://z"),
        text_to_id("uid://0"),
        "z collides with 0"
    );
    assert_eq!(
        text_to_id("uid://9"),
        text_to_id("uid://ba"),
        "9 == base carry"
    );
    assert_eq!(text_to_id("uid://9"), 34);
}

#[test]
fn mask_keeps_ids_non_negative() {
    // Decoded ids are always masked to the positive 63-bit range.
    assert_eq!(text_to_id(&id_to_text(i64::MAX)), i64::MAX);
    let decoded = text_to_id("uid://zzzzzzzzzzzzz");
    // The u64 -> i64 conversion is only safe because the mask clears
    // bit 63; a negative result would mean the mask regressed.
    assert!(
        decoded >= 0,
        "mask must keep the id non-negative: {decoded}"
    );
}

#[test]
fn registry_add_get_remove() {
    let mut reg = ResourceUid::new();
    reg.add_id(1, "res://a.tres");
    reg.add_id(2, "res://b.tres");
    assert!(reg.has_id(1));
    assert_eq!(reg.get_id_path(1), "res://a.tres");
    assert_eq!(reg.get_path_id("res://b.tres"), 2);
    assert_eq!(reg.get_path_id("res://missing"), INVALID_ID);
    assert_eq!(reg.get_id_path(99), "");
    reg.remove_id(1);
    assert!(!reg.has_id(1));
    assert_eq!(reg.get_path_id("res://a.tres"), INVALID_ID);
    assert_eq!(reg.size(), 1);
    reg.clear();
    assert_eq!(reg.size(), 0);
}

#[test]
fn registry_set_repoints_reverse_lookup() {
    let mut reg = ResourceUid::new();
    reg.add_id(7, "res://old.tres");
    reg.set_id(7, "res://new.tres");
    assert_eq!(reg.get_id_path(7), "res://new.tres");
    assert_eq!(reg.get_path_id("res://new.tres"), 7);
    assert_eq!(reg.get_path_id("res://old.tres"), INVALID_ID);
    // Re-pointing a path to a new id updates the reverse map.
    reg.add_id(8, "res://shared.tres");
    reg.add_id(9, "res://shared.tres");
    assert_eq!(reg.get_path_id("res://shared.tres"), 9);
    assert_eq!(reg.get_id_path(8), "res://shared.tres");
}

#[test]
fn registry_add_rejects_duplicate_id() {
    // Upstream `ERR_FAIL_COND(unique_ids.has(p_id))`: a second
    // add_id for a live id must not mutate either map (the stale
    // reverse entry was the reported bug).
    let mut reg = ResourceUid::new();
    reg.add_id(7, "res://old.tres");
    reg.add_id(7, "res://new.tres");
    assert_eq!(reg.get_id_path(7), "res://old.tres");
    assert_eq!(reg.get_path_id("res://old.tres"), 7);
    assert_eq!(reg.get_path_id("res://new.tres"), INVALID_ID);
    // set_id still replaces both directions for valid replacements.
    reg.set_id(7, "res://new.tres");
    assert_eq!(reg.get_id_path(7), "res://new.tres");
    assert_eq!(reg.get_path_id("res://new.tres"), 7);
    assert_eq!(reg.get_path_id("res://old.tres"), INVALID_ID);
}

#[test]
fn registry_set_id_keeps_shared_reverse_entry() {
    // Repointing id 8 must not erase id 9's reverse entry when both
    // shared the old path.
    let mut reg = ResourceUid::new();
    reg.add_id(8, "res://shared.tres");
    reg.add_id(9, "res://shared.tres");
    reg.set_id(8, "res://other.tres");
    assert_eq!(reg.get_path_id("res://shared.tres"), 9);
    assert_eq!(reg.get_id_path(9), "res://shared.tres");
}
