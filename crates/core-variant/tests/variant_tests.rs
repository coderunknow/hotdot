//! Slice-1 tests for `core-variant`: type tags, names, constructors,
//! semantic equality (`hash_compare`), `is_zero`, and reference
//! sharing. The operator set lives in `evaluate_tests.rs` (slice 2);
//! conversions arrive in a later slice — never assume them.

use core_string::GString;
use core_templates::RID;
use core_variant::{Array, CallableStub, Dictionary, SignalStub, Type, Variant, VARIANT_MAX};

#[test]
fn type_ids_follow_upstream_enum_order() {
    // Discriminants mirror variant.h's `enum Type` for wire
    // compatibility (.res/.tscn field encoding).
    assert_eq!(Type::Nil as usize, 0);
    assert_eq!(Type::Bool as usize, 1);
    assert_eq!(Type::Int as usize, 2);
    assert_eq!(Type::Float as usize, 3);
    assert_eq!(Type::String as usize, 4);
    assert_eq!(Type::Vector2 as usize, 5);
    assert_eq!(Type::Transform2D as usize, 11);
    assert_eq!(Type::Projection as usize, 19);
    assert_eq!(Type::Color as usize, 20);
    assert_eq!(Type::StringName as usize, 21);
    assert_eq!(Type::Rid as usize, 23);
    assert_eq!(Type::Object as usize, 24);
    assert_eq!(Type::Array as usize, 28);
    assert_eq!(Type::PackedByteArray as usize, 29);
    assert_eq!(Type::PackedVector4Array as usize, 38);
    assert_eq!(Type::VariantMax as usize, VARIANT_MAX);
    assert_eq!(VARIANT_MAX, 39, "38 payload types + VARIANT_MAX");
}

#[test]
fn type_names_roundtrip_for_every_type() {
    let all = [
        Type::Nil,
        Type::Bool,
        Type::Int,
        Type::Float,
        Type::String,
        Type::Vector2,
        Type::Vector2i,
        Type::Rect2,
        Type::Rect2i,
        Type::Vector3,
        Type::Vector3i,
        Type::Transform2D,
        Type::Vector4,
        Type::Vector4i,
        Type::Plane,
        Type::Quaternion,
        Type::Aabb,
        Type::Basis,
        Type::Transform3D,
        Type::Projection,
        Type::Color,
        Type::StringName,
        Type::NodePath,
        Type::Rid,
        Type::Object,
        Type::Callable,
        Type::Signal,
        Type::Dictionary,
        Type::Array,
        Type::PackedByteArray,
        Type::PackedInt32Array,
        Type::PackedInt64Array,
        Type::PackedFloat32Array,
        Type::PackedFloat64Array,
        Type::PackedStringArray,
        Type::PackedVector2Array,
        Type::PackedVector3Array,
        Type::PackedColorArray,
        Type::PackedVector4Array,
        Type::VariantMax,
    ];
    for t in all {
        let name = t.type_name();
        assert_eq!(Type::from_type_name(name), t, "roundtrip for {name}");
    }
    // Exact upstream spellings.
    assert_eq!(Type::Nil.type_name(), "Nil");
    assert_eq!(Type::Bool.type_name(), "bool");
    assert_eq!(Type::Aabb.type_name(), "AABB");
    assert_eq!(Type::Transform3D.type_name(), "Transform3D");
    assert_eq!(Type::PackedVector4Array.type_name(), "PackedVector4Array");
    // Unknown names map to the VARIANT_MAX sentinel.
    assert_eq!(Type::from_type_name("nope"), Type::VariantMax);
}

#[test]
fn constructors_tag_correct_types() {
    let cases: Vec<(Variant, Type)> = vec![
        (Variant::nil(), Type::Nil),
        (true.into(), Type::Bool),
        (42_i64.into(), Type::Int),
        (2.5_f64.into(), Type::Float),
        (GString::from("hi").into(), Type::String),
        (SignalStub { id: 9 }.into(), Type::Signal),
        ("literal".into(), Type::String),
        (RID::default().into(), Type::Rid),
        (CallableStub { id: 7 }.into(), Type::Callable),
        (Array::new().into(), Type::Array),
        (Dictionary::new().into(), Type::Dictionary),
        (
            core_variant::variant::PackedByteArray(vec![1, 2]).into(),
            Type::PackedByteArray,
        ),
    ];
    for (v, expected) in cases {
        assert_eq!(v.get_type(), expected);
    }
}

#[test]
fn equality_is_type_strict_and_semantic() {
    // Cross-type never equal (hash_compare early-out).
    assert_ne!(Variant::from(1_i64), Variant::from(1.0_f64));
    assert_ne!(Variant::nil(), Variant::from(false));
    // Same-type structural.
    assert_eq!(Variant::from(7_i64), Variant::from(7_i64));
    assert_ne!(Variant::from(7_i64), Variant::from(8_i64));
    assert_eq!(Variant::from("a"), Variant::from("a"));
    // Semantic float equality: NaN == NaN (hash_compare with
    // semantic_comparison = true), infinities by value.
    assert_eq!(Variant::from(f64::NAN), Variant::from(f64::NAN));
    assert_ne!(Variant::from(f64::NAN), Variant::from(0.0));
    assert_eq!(Variant::from(f64::INFINITY), Variant::from(f64::INFINITY));
    // Vector payloads use is_same (NaN-aware components).
    let a = Variant::from(core_math::Vector3::new(f32::NAN, 1.0, 2.0));
    let b = Variant::from(core_math::Vector3::new(f32::NAN, 1.0, 2.0));
    assert_eq!(a, b, "Vector3::is_same treats NaN components as equal");
    // Packed float arrays compare element-wise semantically.
    let p1 = Variant::from(core_variant::variant::PackedFloat32Array(vec![f32::NAN]));
    let p2 = Variant::from(core_variant::variant::PackedFloat32Array(vec![f32::NAN]));
    assert_eq!(p1, p2);
}

#[test]
fn is_zero_matches_default_constructed_values() {
    assert!(Variant::nil().is_zero());
    assert!(Variant::from(false).is_zero());
    assert!(!Variant::from(true).is_zero());
    assert!(Variant::from(0_i64).is_zero());
    assert!(Variant::from(0.0_f64).is_zero());
    assert!(Variant::from(GString::from("")).is_zero());
    assert!(!Variant::from("x").is_zero());
    assert!(Variant::from(Array::new()).is_zero());
    assert!(Variant::from(Dictionary::new()).is_zero());
    assert!(Variant::from(core_math::Vector2::ZERO).is_zero());
    assert!(!Variant::from(core_math::Vector2::new(0.0, 1.0)).is_zero());
    assert!(Variant::from(core_variant::variant::PackedInt64Array::default()).is_zero());
}

#[test]
fn array_and_dictionary_share_storage_between_clones() {
    // Upstream reference semantics: clones observe mutations.
    let mut a = Array::new();
    a.push_back(Variant::from(1_i64));
    let mut b = a.clone();
    b.push_back(Variant::from(2_i64));
    assert_eq!(a.size(), 2, "Array clone must share storage");
    assert_eq!(b.get(1), Some(Variant::from(2_i64)));

    // Equality is by CONTENT across distinct instances.
    let c: Array = [Variant::from(1_i64), Variant::from(2_i64)]
        .into_iter()
        .collect();
    assert_eq!(a, c);

    let mut d = Dictionary::new();
    d.set(Variant::from("k"), Variant::from(1_i64));
    let mut e = d.clone();
    e.set(Variant::from("k2"), Variant::from(2_i64));
    assert_eq!(d.size(), 2, "Dictionary clone must share storage");
    assert!(e.has(&Variant::from("k")));
    // Content equality across instances.
    let f: Dictionary = [
        (Variant::from("k"), Variant::from(1_i64)),
        (Variant::from("k2"), Variant::from(2_i64)),
    ]
    .into_iter()
    .collect();
    assert_eq!(d, f);
}

#[test]
fn dictionary_semantic_keys_and_erase() {
    // Float keys compare semantically (NaN == NaN like hash_compare).
    let mut map = Dictionary::new();
    map.set(Variant::from(f64::NAN), Variant::from(1_i64));
    assert!(map.has(&Variant::from(f64::NAN)));
    assert_eq!(
        map.get(&Variant::from(f64::NAN)),
        Some(Variant::from(1_i64))
    );
    // Overwrite keeps position.
    map.set(Variant::from(1.0_f64), Variant::from(2_i64));
    map.set(Variant::from(1.0_f64), Variant::from(3_i64));
    assert_eq!(map.size(), 2);
    assert_eq!(map.get(&Variant::from(1.0_f64)), Some(Variant::from(3_i64)));
    assert!(map.erase(&Variant::from(1.0_f64)));
    assert!(!map.erase(&Variant::from(1.0_f64)));
    assert_eq!(map.size(), 1);
}

#[test]
fn self_referential_equality_terminates_at_the_recursion_cap() {
    // Two SEPARATE structurally-identical cyclic arrays: the
    // upstream `recursive_equal` MAX_RECURSION cap (1024) returns
    // `true` at the cap instead of recursing forever
    // (array.cpp/dictionary.cpp @f2547cf; R19). The old body
    // overflowed the stack on this input.
    let mut a1 = Array::new();
    a1.push_back(Variant::Array(a1.clone()));
    let mut a2 = Array::new();
    a2.push_back(Variant::Array(a2.clone()));
    assert_eq!(Variant::Array(a1.clone()), Variant::Array(a2.clone()));
    // Shared storage short-circuits before any recursion.
    assert_eq!(a1, a1.clone());
    // The size check still fires before the cap: different shapes
    // differ even when one side is cyclic.
    let empty = Array::new();
    assert_ne!(Variant::Array(a1), Variant::Array(empty));
}

#[test]
fn self_referential_dictionary_equality_terminates_at_the_cap() {
    let mut d1 = Dictionary::new();
    let self_key = Variant::Dictionary(d1.clone());
    d1.set(self_key, Variant::from(1_i64));
    let mut d2 = Dictionary::new();
    let self_key2 = Variant::Dictionary(d2.clone());
    d2.set(self_key2, Variant::from(1_i64));
    assert_eq!(
        Variant::Dictionary(d1.clone()),
        Variant::Dictionary(d2.clone())
    );
    // Different value under the same cyclic key still differs.
    let mut d3 = Dictionary::new();
    let self_key3 = Variant::Dictionary(d3.clone());
    d3.set(self_key3, Variant::from(2_i64));
    assert_ne!(Variant::Dictionary(d1), Variant::Dictionary(d3));
}

#[test]
fn deep_finite_equality_hits_the_cap_and_returns_true() {
    // Two separate 1100-deep (finite) nested arrays: the
    // MAX_RECURSION cap returns `true` at 1024 exactly like
    // upstream recursive_equal — and, unlike the pre-R19 body,
    // this cannot overflow the stack.
    fn build(seed: i64) -> Variant {
        let mut v = Variant::from(seed);
        for i in 0..1100 {
            let mut a = Array::new();
            a.push_back(v);
            a.push_back(Variant::from(i));
            v = Variant::Array(a);
        }
        v
    }
    let a = build(7);
    let b = build(7);
    assert_eq!(a, b, "cap returns true for equal deep structures");
}
