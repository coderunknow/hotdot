//! Slice-8 tests for `Variant::to_literal` (upstream
//! `VariantWriter::write`): golden serialization forms + the
//! parse↔write round-trip property.

use core_math::{
    Basis, Color, Plane, Projection, Quaternion, Rect2, Rect2i, Transform2D, Transform3D, Vector2,
    Vector2i, Vector3, Vector3i, Vector4, Vector4i, AABB,
};
use core_string::{GString, NodePath, StringName};
use core_variant::variant::{
    PackedByteArray, PackedFloat32Array, PackedFloat64Array, PackedInt32Array, PackedInt64Array,
    PackedStringArray, PackedVector2Array, PackedVector3Array,
};
use core_variant::{Array, Dictionary, Variant};

#[test]
fn literal_scalar_goldens() {
    assert_eq!(Variant::Nil.to_literal(), "null");
    assert_eq!(Variant::from(true).to_literal(), "true");
    assert_eq!(Variant::from(42_i64).to_literal(), "42");
    // rtos_fix: integral floats keep ".0" via the FLOAT rule.
    assert_eq!(Variant::from(5.0).to_literal(), "5.0");
    // -0.0 is written as 0 → "0.0" (upstream git-noise rule).
    assert_eq!(Variant::from(-0.0).to_literal(), "0.0");
    assert_eq!(Variant::from(0.5).to_literal(), "0.5");
    assert_eq!(Variant::from(f64::INFINITY).to_literal(), "inf");
    assert_eq!(Variant::from(f64::NEG_INFINITY).to_literal(), "-inf");
    assert_eq!(Variant::from(f64::NAN).to_literal(), "nan");
    // Strings use c_escape_multiline: only \ and " escaped —
    // newlines stay literal.
    let s = Variant::from(GString::from("a\"b\nc"));
    assert_eq!(s.to_literal(), "\"a\\\"b\nc\"");
    assert_eq!(
        Variant::from(StringName::from_str("nm")).to_literal(),
        "&\"nm\""
    );
    assert_eq!(
        Variant::from(NodePath::from_str("a/b")).to_literal(),
        "NodePath(\"a/b\")"
    );
}

#[test]
fn literal_math_constructor_goldens() {
    assert_eq!(
        Variant::from(Vector2::new(1.5, -2.0)).to_literal(),
        "Vector2(1.5, -2)"
    );
    assert_eq!(
        Variant::from(Vector3i::new(1, 2, 3)).to_literal(),
        "Vector3i(1, 2, 3)"
    );
    assert_eq!(
        Variant::from(Color::new(0.5, 0.0, 0.0, 1.0)).to_literal(),
        "Color(0.5, 0, 0, 1)"
    );
    assert_eq!(
        Variant::from(Plane::new(Vector3::new(0.0, 1.0, 0.0), 5.0)).to_literal(),
        "Plane(0, 1, 0, 5)"
    );
    assert_eq!(
        Variant::from(Basis::default()).to_literal(),
        "Basis(1, 0, 0, 0, 1, 0, 0, 0, 1)"
    );
    assert_eq!(
        Variant::from(Transform2D::IDENTITY).to_literal(),
        "Transform2D(1, 0, 0, 1, 0, 0)"
    );
    assert_eq!(
        Variant::from(Rect2::new(Vector2::new(1.0, 2.0), Vector2::new(3.0, 4.0))).to_literal(),
        "Rect2(1, 2, 3, 4)"
    );
    assert_eq!(
        Variant::from(Quaternion::default()).to_literal(),
        "Quaternion(0, 0, 0, 1)"
    );
}

#[test]
fn literal_round_trips_through_parse() {
    // The core property: parse(to_literal(v)) == v for every
    // payload the writer serializes faithfully. Object and
    // non-zero Signal/Callable stubs are excluded by design
    // (documented deferrals — they write null/empty).
    let values: Vec<Variant> = vec![
        Variant::Nil,
        Variant::from(true),
        Variant::from(-42_i64),
        Variant::from(5.0),
        Variant::from(-0.0),
        Variant::from(0.1),
        Variant::from(1.0 / 3.0),
        Variant::from(1e20),
        Variant::from(1e-7),
        Variant::from(f64::INFINITY),
        Variant::from(f64::NAN),
        Variant::from(GString::from("hi \"quoted\"\nsecond line")),
        Variant::from(StringName::from_str("nm")),
        Variant::from(NodePath::from_str("a/b")),
        Variant::from(Vector2::new(1.5, -2.5)),
        Variant::from(Vector2i::new(-1, 2)),
        Variant::from(Vector3::new(0.1, 2.0, -3.5)),
        Variant::from(Vector3i::new(1, 2, 3)),
        Variant::from(Vector4::new(1.0, 2.0, 3.0, 4.5)),
        Variant::from(Vector4i::new(1, 2, 3, 4)),
        Variant::from(Rect2::new(Vector2::new(0.5, 1.5), Vector2::new(2.5, 3.5))),
        Variant::from(Rect2i::new(Vector2i::new(1, 2), Vector2i::new(3, 4))),
        Variant::from(Plane::new(Vector3::new(0.0, 1.0, 0.0), 5.5)),
        Variant::from(Quaternion::new(0.0, 0.5, 0.5, 0.0)),
        Variant::from(AABB::new(
            Vector3::new(1.0, 2.0, 3.0),
            Vector3::new(4.0, 5.0, 6.0),
        )),
        Variant::from(Basis::default()),
        Variant::from(Transform2D::IDENTITY),
        Variant::from(Transform3D::default()),
        Variant::from(Projection::default()),
        Variant::from(Color::new(0.5, 0.25, 0.0, 1.0)),
        Variant::from(core_templates::RID::from_uint64(0)),
        Variant::from(core_templates::RID::from_uint64(42)),
        Variant::Signal(core_variant::variant::SignalStub { id: 0 }),
        Variant::Callable(core_variant::variant::CallableStub { id: 0 }),
        Variant::PackedByteArray(PackedByteArray(vec![1, 2, 3, 250])),
        Variant::PackedByteArray(PackedByteArray(vec![])),
        Variant::PackedInt32Array(PackedInt32Array(vec![1, -2])),
        Variant::PackedInt64Array(PackedInt64Array(vec![i64::MIN, i64::MAX])),
        Variant::PackedFloat32Array(PackedFloat32Array(vec![0.5, -1.5])),
        Variant::PackedFloat64Array(PackedFloat64Array(vec![0.1, 1e-7])),
        Variant::PackedStringArray(PackedStringArray(vec![
            GString::from("a"),
            GString::from("b\"c"),
        ])),
        Variant::PackedVector2Array(PackedVector2Array(vec![
            Vector2::new(1.5, 2.5),
            Vector2::new(-3.0, 0.0),
        ])),
        Variant::PackedVector3Array(PackedVector3Array(vec![Vector3::new(1.0, 2.0, 3.0)])),
        Variant::PackedVector4Array(core_variant::variant::PackedVector4Array(vec![
            Vector4::new(1.0, 2.0, 3.0, 4.0),
        ])),
        Variant::PackedColorArray(core_variant::variant::PackedColorArray(vec![Color::new(
            0.25, 0.5, 0.75, 1.0,
        )])),
        {
            let mut a = Array::new();
            a.push_back(Variant::from(1_i64));
            a.push_back(Variant::from(GString::from("x")));
            let mut inner = Array::new();
            inner.push_back(Variant::from(2.5));
            a.push_back(Variant::Array(inner));
            Variant::Array(a)
        },
        Variant::Array(Array::new()),
        {
            let mut d = Dictionary::new();
            d.set(Variant::from(GString::from("k")), Variant::from(2.5));
            d.set(Variant::from(1_i64), Variant::from(GString::from("v")));
            Variant::Dictionary(d)
        },
        Variant::Dictionary(Dictionary::new()),
    ];
    for v in values {
        let text = v.to_literal();
        let back =
            Variant::parse(&text).unwrap_or_else(|e| panic!("parse of {text:?} failed: {e}"));
        assert_eq!(back, v, "round trip of {text:?}");
    }
}

#[test]
fn dictionary_writer_sorts_keys_and_multilines() {
    let mut d = Dictionary::new();
    d.set(Variant::from(GString::from("b")), Variant::from(1_i64));
    d.set(Variant::from(GString::from("a")), Variant::from(2_i64));
    let text = Variant::Dictionary(d.clone()).to_literal();
    assert_eq!(text, "{\n\"a\": 2,\n\"b\": 1\n}", "sorted, multi-line");
    // Empty dictionaries stay `{}` (upstream avoids the line break).
    assert_eq!(Variant::Dictionary(Dictionary::new()).to_literal(), "{}");
    // The golden text re-parses to an equal dictionary.
    assert_eq!(Variant::parse(&text).unwrap(), Variant::Dictionary(d));
}

#[test]
fn writer_depth_guard_emits_empty_containers() {
    // 1025 nested frames overflow libtest's default 2 MiB stack in
    // debug builds — same large-stack pattern as the stringify
    // guard test.
    let text = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(|| {
            let mut cyclic = Array::new();
            let share = cyclic.clone();
            cyclic.push_back(Variant::Array(share));
            Variant::Array(cyclic).to_literal()
        })
        .expect("spawn")
        .join()
        .expect("join");
    assert!(text.contains("[]"), "cap writes [] like upstream: {text}");
    assert!(text.len() < 4096, "terminates: {} bytes", text.len());
}

#[test]
fn packed_byte_writer_emits_base64() {
    // Golden matches upstream non-compat form; "AQID" = [1, 2, 3].
    assert_eq!(
        Variant::PackedByteArray(PackedByteArray(vec![1, 2, 3])).to_literal(),
        "PackedByteArray(\"AQID\")"
    );
    assert_eq!(
        Variant::PackedByteArray(PackedByteArray(vec![])).to_literal(),
        "PackedByteArray()"
    );
}
