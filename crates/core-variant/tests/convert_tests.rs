//! Slice-4 tests for `Variant::can_convert` /
//! `can_convert_strict` / `convert` — pinned against the tables
//! and conversion operators in `variant.cpp` @ `f2547cf`.

use core_math::{
    Color, Projection, Rect2, Rect2i, Transform2D, Transform3D, Vector2, Vector2i, Vector3,
};
use core_string::{GString, NodePath, StringName};
use core_variant::variant::{
    PackedByteArray, PackedFloat64Array, PackedInt64Array, PackedStringArray, PackedVector2Array,
};
use core_variant::{Type, Variant};

fn s(text: &str) -> Variant {
    Variant::from(GString::from(text))
}

// ---------------------------------------------------------------------------
// can_convert tables
// ---------------------------------------------------------------------------

#[test]
fn can_convert_follows_the_upstream_rule_structure() {
    use Type::*;
    // Identity and anything → Nil.
    assert!(Variant::can_convert(Callable, Callable));
    assert!(Variant::can_convert(Vector2, Nil));
    // Nil → Object only.
    assert!(Variant::can_convert(Nil, Object));
    assert!(!Variant::can_convert(Nil, Bool));
    assert!(!Variant::can_convert(Nil, Array));
    // String is the lone blacklist: everything except Object.
    assert!(Variant::can_convert(Vector2, String));
    assert!(Variant::can_convert(Dictionary, String));
    assert!(!Variant::can_convert(Object, String));
    // Whitelisted numeric pairs (with String parsing).
    assert!(Variant::can_convert(String, Int));
    assert!(Variant::can_convert(Int, Float));
    assert!(Variant::can_convert(Bool, String));
    // Vector int↔float pairs only — no cross-dimension leaks.
    assert!(Variant::can_convert(Vector2i, Vector2));
    assert!(!Variant::can_convert(Vector3, Vector2));
    assert!(!Variant::can_convert(Int, Vector2));
    // Transform/Basis/Quaternion cluster.
    assert!(Variant::can_convert(Transform3D, Transform2D));
    assert!(Variant::can_convert(Quaternion, Basis));
    assert!(Variant::can_convert(Basis, Transform3D));
    assert!(!Variant::can_convert(Plane, Transform3D));
    // Containers: Array ↔ packed, never Color/Dictionary paths.
    assert!(Variant::can_convert(PackedInt64Array, Array));
    assert!(Variant::can_convert(Array, PackedByteArray));
    assert!(!Variant::can_convert(Array, Color));
    assert!(!Variant::can_convert(Dictionary, Array));
    assert!(Variant::can_convert(Int, Color));
    // No conversions into Plane/Callable/Signal/Dictionary.
    assert!(!Variant::can_convert(Int, Plane));
    assert!(!Variant::can_convert(Int, Callable));
    assert!(!Variant::can_convert(Array, Dictionary));
    // RID ← Object, Object ← Nil.
    assert!(Variant::can_convert(Object, Rid));
    assert!(!Variant::can_convert(Int, Rid));
}

#[test]
fn can_convert_strict_drops_the_string_conveniences() {
    use Type::*;
    // String parsing leaves Bool/Int/Float…
    assert!(Variant::can_convert(String, Int));
    assert!(!Variant::can_convert_strict(String, Int));
    assert!(Variant::can_convert(String, Bool));
    assert!(!Variant::can_convert_strict(String, Bool));
    assert!(Variant::can_convert(String, Float));
    assert!(!Variant::can_convert_strict(String, Float));
    // …and String itself becomes a whitelist of
    // {NodePath, StringName} (so Vector2 → String closes too).
    assert!(Variant::can_convert(Vector2, String));
    assert!(!Variant::can_convert_strict(Vector2, String));
    assert!(Variant::can_convert_strict(NodePath, String));
    assert!(Variant::can_convert_strict(StringName, String));
    // Everything else matches the loose table.
    assert_eq!(
        Variant::can_convert(Int, Color),
        Variant::can_convert_strict(Int, Color)
    );
    assert_eq!(
        Variant::can_convert(Vector2i, Vector2),
        Variant::can_convert_strict(Vector2i, Vector2)
    );
    assert_eq!(
        Variant::can_convert(Nil, Object),
        Variant::can_convert_strict(Nil, Object)
    );
}

// ---------------------------------------------------------------------------
// convert: numerics and truthiness
// ---------------------------------------------------------------------------

#[test]
fn convert_numeric_domains_match_the_to_int_to_float_operators() {
    // Int ↔ Float.
    assert_eq!(
        Variant::from(5_i64).convert(Type::Float),
        Some(Variant::from(5.0))
    );
    assert_eq!(
        Variant::from(5.9).convert(Type::Int),
        Some(Variant::from(5_i64)),
        "float → int truncates toward zero"
    );
    assert_eq!(
        Variant::from(-5.9).convert(Type::Int),
        Some(Variant::from(-5_i64))
    );
    // Bool bridges both ways.
    assert_eq!(
        Variant::from(true).convert(Type::Int),
        Some(Variant::from(1_i64))
    );
    assert_eq!(
        Variant::from(7_i64).convert(Type::Bool),
        Some(Variant::from(true))
    );
    assert_eq!(
        Variant::from(0_i64).convert(Type::Bool),
        Some(Variant::from(false))
    );
    assert_eq!(
        Variant::from(0.0).convert(Type::Bool),
        Some(Variant::from(false))
    );
    // `operator bool` is `!is_zero()` — non-empty strings and NaN
    // are truthy.
    assert_eq!(
        s("x").convert(Type::Bool),
        Some(Variant::from(true)),
        "non-empty string is truthy (is_zero gate)"
    );
    assert_eq!(
        Variant::from(f64::NAN).convert(Type::Bool),
        Some(Variant::from(true))
    );
    // `Nil` converts to `Object` only — the raw operators' "nil →
    // 0" leniency is not an implicit conversion (upstream
    // `can_convert` table); it lives behind the utility surface
    // deferred with `variant_call`.
    assert_eq!(Variant::Nil.convert(Type::Int), None);
    assert_eq!(Variant::Nil.convert(Type::Float), None);
    assert_eq!(Variant::Nil.convert(Type::Bool), None);
}

#[test]
fn convert_parses_strings_with_upstream_to_int_to_float() {
    assert_eq!(
        s("42abc").convert(Type::Int),
        Some(Variant::from(42_i64)),
        "parse stops at the first non-digit"
    );
    assert_eq!(s("-17").convert(Type::Int), Some(Variant::from(-17_i64)));
    assert_eq!(s("abc").convert(Type::Int), Some(Variant::from(0_i64)));
    assert_eq!(
        s("3.5").convert(Type::Float),
        Some(Variant::from(3.5)),
        "String::to_float"
    );
    assert_eq!(s("").convert(Type::Int), Some(Variant::from(0_i64)));
}

#[test]
fn convert_identity_and_nil_target() {
    let v = Variant::from(Vector2::new(1.0, 2.0));
    assert_eq!(v.convert(Type::Vector2), Some(v.clone()));
    // Any type → Nil, even ones with no other conversions.
    assert_eq!(
        Variant::Callable(core_variant::CallableStub { id: 7 }).convert(Type::Nil),
        Some(Variant::Nil)
    );
    // Nil → Object yields the null object id (id 0).
    assert_eq!(Variant::Nil.convert(Type::Object), Some(Variant::Object(0)));
    assert_eq!(
        Variant::Object(5).convert(Type::Object),
        Some(Variant::Object(5))
    );
}

#[test]
fn convert_rejects_unregistered_pairs() {
    assert_eq!(Variant::from(1_i64).convert(Type::Vector2), None);
    assert_eq!(s("a").convert(Type::Array), None);
    assert_eq!(Variant::from(1_i64).convert(Type::Dictionary), None);
    assert_eq!(Variant::from(1_i64).convert(Type::Callable), None);
    // Plane only converts to itself (and Nil).
    assert_eq!(
        Variant::from(1_i64).convert(Type::Plane),
        None,
        "no conversion entries for Plane"
    );
    assert_eq!(
        Variant::Nil.convert(Type::Plane),
        None,
        "Nil converts to Object only"
    );
}

// ---------------------------------------------------------------------------
// convert: strings, names, paths, colors, rid
// ---------------------------------------------------------------------------

#[test]
fn convert_string_targets_stringify_but_blocked_pairs_stay_none() {
    // Identity first…
    assert_eq!(
        s("hi").convert(Type::String),
        Some(s("hi")),
        "String → String is identity"
    );
    // Whitelisted targets take the stringify path (slice 6).
    assert_eq!(Variant::from(1_i64).convert(Type::String), Some(s("1")));
    assert_eq!(
        Variant::from(Vector2::ZERO).convert(Type::String),
        Some(s("(0.0, 0.0)"))
    );
    assert_eq!(
        Variant::from(NodePath::from_str("a/b")).convert(Type::String),
        Some(s("a/b")),
        "NodePath → String via operator String"
    );
    // Still blocked: no Color text parser (documented deferral).
    assert_eq!(Variant::Nil.convert(Type::String), None);
}

#[test]
fn convert_stringname_and_nodepath() {
    assert_eq!(
        s("abc").convert(Type::StringName),
        Some(Variant::from(StringName::from_str("abc")))
    );
    // `Nil` reaches only `Object` under the gate (raw
    // `operator StringName` would yield an empty name).
    assert_eq!(Variant::Nil.convert(Type::StringName), None);
    assert_eq!(
        s("a/b").convert(Type::NodePath),
        Some(Variant::from(NodePath::from_str("a/b")))
    );
    assert_eq!(
        Variant::from(StringName::from_str("x")).convert(Type::StringName),
        Some(Variant::from(StringName::from_str("x"))),
        "identity"
    );
}

#[test]
fn convert_color_rid_and_deferrals() {
    // Int → Color::hex.
    let c = Variant::from(0xff00ff00_u32 as i64).convert(Type::Color);
    assert_eq!(c, Some(Variant::Color(Color::hex(0xff00ff00))));
    // Identity passthrough; `Nil` is gate-blocked (Object only).
    assert_eq!(Variant::Nil.convert(Type::Color), None);
    // Documented deferrals.
    assert_eq!(s("#fff").convert(Type::Color), None, "Color parse deferred");
    assert_eq!(
        Variant::Object(3).convert(Type::Rid),
        None,
        "Object → Rid needs the Object system"
    );
    // `Nil` → Rid is gate-blocked too (can_convert routes `Nil`
    // to `Object` only).
    assert_eq!(Variant::Nil.convert(Type::Rid), None);
}

// ---------------------------------------------------------------------------
// convert: vectors, rects, transforms
// ---------------------------------------------------------------------------

#[test]
fn convert_vector_int_float_pairs_truncate() {
    assert_eq!(
        Variant::from(Vector2::new(1.7, -2.3)).convert(Type::Vector2i),
        Some(Variant::from(Vector2i::new(1, -2))),
        "float → int truncates toward zero"
    );
    assert_eq!(
        Variant::from(Vector2i::new(3, 4)).convert(Type::Vector2),
        Some(Variant::from(Vector2::new(3.0, 4.0)))
    );
    let v3 = Variant::from(Vector3::new(1.5, 2.5, 3.5));
    assert_eq!(
        v3.convert(Type::Vector3i),
        Some(Variant::from(core_math::Vector3i::new(1, 2, 3)))
    );
    // Rect pairs.
    let r = Rect2::new(Vector2::new(1.0, 2.0), Vector2::new(3.0, 4.0));
    assert_eq!(
        Variant::from(Rect2i::from(r)).convert(Type::Rect2),
        Some(Variant::from(r))
    );
    // Cross-dimension stays blocked even though the raw operators
    // could truncate.
    assert_eq!(
        Variant::from(Vector3::new(1.0, 2.0, 3.0)).convert(Type::Vector2),
        None
    );
}

#[test]
fn convert_transform_cluster_round_trips() {
    // Transform3D → Transform2D on an identity basis.
    let t3 = Transform3D::default();
    let t2 = Variant::from(t3).convert(Type::Transform2D);
    assert_eq!(
        t2,
        Some(Variant::Transform2D(Transform2D::default())),
        "identity 3D maps to identity 2D"
    );
    // And back.
    assert_eq!(
        Variant::from(Transform2D::default()).convert(Type::Transform3D),
        Some(Variant::from(t3))
    );
    // Basis ↔ Quaternion (identity).
    assert_eq!(
        Variant::from(core_math::Basis::default()).convert(Type::Quaternion),
        Some(Variant::from(core_math::Quaternion::default()))
    );
    assert_eq!(
        Variant::from(core_math::Quaternion::default()).convert(Type::Basis),
        Some(Variant::from(core_math::Basis::default()))
    );
    // Transform3D ↔ Projection round trip.
    assert_eq!(
        Variant::from(t3).convert(Type::Projection),
        Some(Variant::from(Projection::from(t3)))
    );
    assert_eq!(
        Variant::from(Projection::from(t3)).convert(Type::Transform3D),
        Some(Variant::from(t3))
    );
}

// ---------------------------------------------------------------------------
// convert: Array ↔ packed
// ---------------------------------------------------------------------------

#[test]
fn convert_array_to_packed_casts_each_element() {
    let arr: Variant = vec![
        Variant::from(1_i64),
        Variant::from(2.9),
        Variant::from(true),
        s("7"),
    ]
    .into_iter()
    .collect::<core_variant::Array>()
    .into();
    assert_eq!(
        arr.convert(Type::PackedInt64Array),
        Some(Variant::PackedInt64Array(PackedInt64Array(vec![
            1, 2, 1, 7
        ]))),
        "each element goes through _to_int"
    );
    assert_eq!(
        arr.convert(Type::PackedFloat64Array),
        Some(Variant::PackedFloat64Array(PackedFloat64Array(vec![
            1.0, 2.9, 1.0, 7.0
        ])))
    );
    assert_eq!(
        arr.convert(Type::PackedByteArray),
        Some(Variant::PackedByteArray(PackedByteArray(vec![1, 2, 1, 7])))
    );
    // Vector elements wrap naturally.
    let vecs: Variant = vec![Variant::from(Vector2::new(1.0, 2.0))]
        .into_iter()
        .collect::<core_variant::Array>()
        .into();
    assert_eq!(
        vecs.convert(Type::PackedVector2Array),
        Some(Variant::PackedVector2Array(PackedVector2Array(vec![
            Vector2::new(1.0, 2.0)
        ])))
    );
    // Color elements: Int → hex works; String needs the deferred
    // parse, so the whole conversion bails.
    let ints: Variant = vec![Variant::from(0xff_i64)]
        .into_iter()
        .collect::<core_variant::Array>()
        .into();
    assert_eq!(
        ints.convert(Type::PackedColorArray),
        Some(Variant::PackedColorArray(
            core_variant::variant::PackedColorArray(vec![Color::hex(0xff)])
        ))
    );
    let strs: Variant = vec![s("#fff")]
        .into_iter()
        .collect::<core_variant::Array>()
        .into();
    assert_eq!(strs.convert(Type::PackedColorArray), None);
}

#[test]
fn convert_packed_to_array_wraps_natural_variant_types() {
    let p = Variant::PackedInt64Array(PackedInt64Array(vec![5, -2]));
    assert_eq!(
        p.convert(Type::Array),
        Some(
            vec![Variant::from(5_i64), Variant::from(-2_i64)]
                .into_iter()
                .collect::<core_variant::Array>()
                .into()
        )
    );
    let bytes = Variant::PackedByteArray(PackedByteArray(vec![255]));
    assert_eq!(
        bytes.convert(Type::Array),
        Some(
            vec![Variant::from(255_i64)]
                .into_iter()
                .collect::<core_variant::Array>()
                .into()
        )
    );
    let strings = Variant::PackedStringArray(PackedStringArray(vec![GString::from("hi")]));
    assert_eq!(
        strings.convert(Type::Array),
        Some(
            vec![s("hi")]
                .into_iter()
                .collect::<core_variant::Array>()
                .into()
        ),
        "PackedString → Array needs no stringify"
    );
    // Identity and the documented Array → PackedString deferral.
    let arr: Variant = vec![s("x")]
        .into_iter()
        .collect::<core_variant::Array>()
        .into();
    assert_eq!(arr.convert(Type::Array), Some(arr.clone()));
    assert_eq!(
        arr.convert(Type::PackedStringArray),
        Some(Variant::PackedStringArray(PackedStringArray(vec![
            GString::from("x"),
        ]))),
        "Array → PackedStringArray stringifies (slice 6)"
    );
}
