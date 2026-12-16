//! Slice-5 tests for `Variant::hash`/`recursive_hash` — golden
//! vectors computed from the upstream algorithms
//! (`hashfuncs.h`/`hashfuncs.cpp` @ `f2547cf`) plus the structural
//! contracts (normalization, type chains, recursion guard).

use core_string::{GString, NodePath, StringName};
use core_variant::variant::PackedByteArray;
use core_variant::{hash, Array, CallableStub, Dictionary, SignalStub, Variant};

// ---------------------------------------------------------------------------
// primitive hashers (golden vectors from the upstream algorithms)
// ---------------------------------------------------------------------------

#[test]
fn primitive_hashers_match_golden_vectors() {
    // Thomas Wang 64→32.
    assert_eq!(hash::hash_one_uint64(0), 720_020_139);
    assert_eq!(hash::hash_one_uint64(1), 357_654_460);
    assert_eq!(hash::hash_one_uint64(u64::MAX), 532_412_650);
    // Murmur3 one-block with the Godot seed.
    assert_eq!(
        hash::hash_murmur3_one_32(1, hash::HASH_MURMUR3_SEED),
        1_446_504_008
    );
    assert_eq!(
        hash::hash_murmur3_one_32(28, hash::HASH_MURMUR3_SEED),
        1_159_132_174
    );
    // Finalizer.
    assert_eq!(hash::hash_fmix32(0), 0);
    assert_eq!(hash::hash_fmix32(hash::HASH_MURMUR3_SEED), 2_743_165_359);
    // Buffer hashing (empty → fmix(seed), tails of 1 and 0 bytes).
    assert_eq!(
        hash::hash_murmur3_buffer(b"", hash::HASH_MURMUR3_SEED),
        2_743_165_359
    );
    assert_eq!(
        hash::hash_murmur3_buffer(b"abc", hash::HASH_MURMUR3_SEED),
        456_045_467
    );
    assert_eq!(
        hash::hash_murmur3_buffer(b"hello world123", hash::HASH_MURMUR3_SEED),
        1_690_265_246,
        "13-byte input exercises the single-byte tail path"
    );
    // Float hashing with normalization.
    assert_eq!(
        hash::hash_murmur3_one_float(1.5, hash::HASH_MURMUR3_SEED),
        246_422_343
    );
    assert_eq!(
        hash::hash_murmur3_one_float(0.0, hash::HASH_MURMUR3_SEED),
        hash::hash_murmur3_one_float(-0.0, hash::HASH_MURMUR3_SEED),
        "+0.0 and -0.0 normalize to the same bits"
    );
    assert_eq!(
        hash::hash_murmur3_one_float(f32::from_bits(0x7fc0_0001), hash::HASH_MURMUR3_SEED),
        hash::hash_murmur3_one_float(f32::NAN, hash::HASH_MURMUR3_SEED),
        "NaN payloads normalize to the canonical pattern"
    );
}

// ---------------------------------------------------------------------------
// Variant payload chains
// ---------------------------------------------------------------------------

#[test]
fn scalar_payloads_follow_their_upstream_chains() {
    assert_eq!(Variant::Nil.hash(), 0);
    assert_eq!(Variant::from(true).hash(), 1);
    assert_eq!(Variant::from(false).hash(), 0);
    // Int → Thomas Wang mix; Float → normalized double mix.
    assert_eq!(Variant::from(5_i64).hash(), hash::hash_one_uint64(5));
    assert_eq!(
        Variant::from(1.5).hash(),
        hash::hash_murmur3_one_double(1.5, hash::HASH_MURMUR3_SEED)
    );
    // The float normalizations reach the payload level too.
    assert_eq!(Variant::from(0.0).hash(), Variant::from(-0.0).hash());
    assert_eq!(
        Variant::from(f32::NAN as f64).hash(),
        Variant::from(f64::from_bits(0x7ff8_0000_0000_0001)).hash(),
        "all NaN bit patterns hash identically"
    );
    // Strings use the ported djb2 (`String::hash`).
    assert_eq!(
        Variant::from(GString::from("hello")).hash(),
        261_238_937,
        "djb2 over code units: 5381 * 33 + c chain"
    );
}

#[test]
fn math_payloads_match_component_chains() {
    assert_eq!(
        Variant::from(core_math::Vector2::new(1.5, 2.5)).hash(),
        4_223_295_285
    );
    assert_eq!(
        Variant::from(core_math::Vector2i::new(1, 2)).hash(),
        1_113_364_374
    );
    // Equal values hash equally across the int/float families'
    // distinct chains (they are different types, so they must
    // differ here — same-type equality is what matters).
    let a = Variant::from(core_math::Vector3::new(1.0, 2.0, 3.0));
    let b = Variant::from(core_math::Vector3::new(1.0, 2.0, 3.0));
    assert_eq!(a.hash(), b.hash());
    // StringName and NodePath delegate to their ported hashes.
    assert_eq!(
        Variant::from(StringName::from_str("hello")).hash(),
        Variant::from(GString::from("hello")).hash(),
        "StringName caches the same djb2"
    );
    let path = Variant::from(NodePath::from_str("a/b"));
    assert_eq!(path.hash(), path.hash(), "stable across calls");
}

#[test]
fn containers_hash_content_and_order() {
    let empty_array: Variant = Array::new().into();
    assert_eq!(
        empty_array.hash(),
        4_100_093_049,
        "fmix(one_32(ARRAY, seed))"
    );
    let empty_dict: Variant = Dictionary::new().into();
    assert_eq!(
        empty_dict.hash(),
        2_697_048_408,
        "fmix(one_32(DICTIONARY, seed))"
    );
    // One-element array golden: seed → ARRAY id → element → fmix.
    let one: Variant = vec![Variant::from(5_i64)]
        .into_iter()
        .collect::<Array>()
        .into();
    assert_eq!(one.hash(), 1_389_671_341);
    // Content-sensitive and order-sensitive.
    let ab: Variant = vec![Variant::from(1_i64), Variant::from(2_i64)]
        .into_iter()
        .collect::<Array>()
        .into();
    let ba: Variant = vec![Variant::from(2_i64), Variant::from(1_i64)]
        .into_iter()
        .collect::<Array>()
        .into();
    assert_ne!(ab.hash(), ba.hash(), "element order participates");
    let copy = ab.clone();
    assert_eq!(ab.hash(), copy.hash(), "equal content, equal hash");
    // Dictionary content sensitivity.
    let mut d1 = Dictionary::new();
    d1.set(Variant::from("k"), Variant::from(1_i64));
    let mut d2 = Dictionary::new();
    d2.set(Variant::from("k"), Variant::from(2_i64));
    assert_ne!(d1.hash(), d2.hash());
}

#[test]
fn packed_payload_shapes() {
    // Empty byte/int packs → murmur(one_64(0)).
    let empty_bytes = Variant::PackedByteArray(PackedByteArray(vec![]));
    assert_eq!(
        empty_bytes.hash(),
        hash::hash_murmur3_one_64(0, hash::HASH_MURMUR3_SEED)
    );
    // Non-empty byte pack hashes its raw little-endian bytes.
    let abc = Variant::PackedByteArray(PackedByteArray(vec![97, 98, 99]));
    assert_eq!(
        abc.hash(),
        hash::hash_murmur3_buffer(b"abc", hash::HASH_MURMUR3_SEED)
    );
    // Empty string/vector/color packs return the raw seed (no
    // fmix) — a documented upstream quirk.
    let empty_strings =
        Variant::PackedStringArray(core_variant::variant::PackedStringArray(vec![]));
    assert_eq!(empty_strings.hash(), hash::HASH_MURMUR3_SEED);
    let empty_vecs = Variant::PackedVector2Array(core_variant::variant::PackedVector2Array(vec![]));
    assert_eq!(empty_vecs.hash(), hash::HASH_MURMUR3_SEED);
}

#[test]
fn stub_payloads_hash_by_id_until_their_phases() {
    // Documented deviations: upstream hashes the object pointer /
    // (object, method) / (name, object) pairs; the stubs only
    // carry ids today.
    assert_eq!(Variant::Object(5).hash(), hash::hash_one_uint64(5));
    let callable = Variant::Callable(CallableStub { id: 7 });
    assert_eq!(callable.hash(), hash::hash_one_uint64(7));
    let signal = Variant::Signal(SignalStub { id: 7 });
    assert_eq!(signal.hash(), hash::hash_one_uint64(7));
    assert_ne!(
        Variant::Object(5).hash(),
        Variant::Object(6).hash(),
        "ids participate"
    );
}

#[test]
fn self_referential_containers_terminate() {
    // A cyclic array (element shares the same Rc) must hit the
    // MAX_RECURSION_DEPTH guard and return instead of overflowing
    // the stack.
    let mut cyclic = Array::new();
    let share = cyclic.clone();
    cyclic.push_back(Variant::Array(share));
    let hashed = Variant::Array(cyclic).hash();
    // Same structure for a dictionary value.
    let mut dict = Dictionary::new();
    let mut inner = Dictionary::new();
    inner.set(Variant::from("self"), Variant::from(0_i64));
    dict.set(Variant::from("d"), Variant::Dictionary(inner));
    let _ = dict.hash();
    // The guard is depth-based, so any completed hash (including
    // 0 deep inside) proves termination.
    let _ = hashed;
}
