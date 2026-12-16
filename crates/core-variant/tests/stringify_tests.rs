//! Slice-6 tests for `Variant::stringify`/`Display` — golden
//! strings pinned against `variant.cpp`'s `stringify` and the
//! per-type `operator String` bodies @ `f2547cf`, plus the
//! `String::num`/`num_real` formatting rules.

use core_math::{
    Basis, Color, Plane, Projection, Quaternion, Rect2, Rect2i, Transform2D, Transform3D, Vector2,
    Vector2i, Vector3, Vector4i,
};
use core_string::{GString, NodePath, StringName};
use core_variant::variant::{PackedByteArray, PackedFloat32Array, PackedStringArray};
use core_variant::{Array, Dictionary, Variant};

fn s(text: &str) -> Variant {
    Variant::from(GString::from(text))
}

// ---------------------------------------------------------------------------
// scalars: num / num_real formatting
// ---------------------------------------------------------------------------

#[test]
fn scalar_stringify_matches_upstream_shapes() {
    assert_eq!(Variant::Nil.to_string(), "<null>");
    assert_eq!(Variant::from(true).to_string(), "true");
    assert_eq!(Variant::from(false).to_string(), "false");
    assert_eq!(Variant::from(42_i64).to_string(), "42");
    assert_eq!(Variant::from(-7_i64).to_string(), "-7");
    // num_real(trailing): integral values keep ".0".
    assert_eq!(Variant::from(5.0).to_string(), "5.0");
    assert_eq!(Variant::from(-5.0).to_string(), "-5.0");
    assert_eq!(Variant::from(0.0).to_string(), "0.0");
    // Non-integral values take the %.Nlf + trailing-zero strip.
    assert_eq!(Variant::from(5.5).to_string(), "5.5");
    assert_eq!(Variant::from(100.5).to_string(), "100.5");
    assert_eq!(
        Variant::from(0.000_000_1).to_string(),
        "0.0000001",
        "14-decimal budget then strip"
    );
    assert_eq!(
        Variant::from(1.0 / 3.0).to_string(),
        "0.33333333333333",
        "14 significant decimals, no strip"
    );
    // nan / inf via the num() preamble.
    assert_eq!(Variant::from(f64::NAN).to_string(), "nan");
    assert_eq!(Variant::from(f64::INFINITY).to_string(), "inf");
    assert_eq!(Variant::from(f64::NEG_INFINITY).to_string(), "-inf");
    // Strings stringify raw at the top level.
    assert_eq!(s("hi").to_string(), "hi");
}

// ---------------------------------------------------------------------------
// math types: per-type operator String bodies
// ---------------------------------------------------------------------------

#[test]
fn vector_and_rect_stringify() {
    assert_eq!(
        Variant::from(Vector2::new(1.5, -2.0)).to_string(),
        "(1.5, -2.0)",
        "real_t components: 6-decimal num_real with trailing .0"
    );
    assert_eq!(Variant::from(Vector2i::new(1, -2)).to_string(), "(1, -2)");
    assert_eq!(
        Variant::from(Vector3::new(0.0, 0.0, 0.0)).to_string(),
        "(0.0, 0.0, 0.0)"
    );
    assert_eq!(
        Variant::from(Vector4i::new(1, 2, 3, 4)).to_string(),
        "(1, 2, 3, 4)"
    );
    // Rect2 prints position/size as vectors in the P:/S: shape.
    let r = Rect2::new(Vector2::new(1.0, 2.0), Vector2::new(3.0, 4.0));
    assert_eq!(
        Variant::from(r).to_string(),
        "[P: (1.0, 2.0), S: (3.0, 4.0)]"
    );
    let ri = Rect2i::from(r);
    assert_eq!(Variant::from(ri).to_string(), "[P: (1, 2), S: (3, 4)]");
}

#[test]
fn plane_quaternion_and_color_trailing_rules() {
    // Plane: D uses trailing = false → "5" not "5.0".
    let plane = Plane::new(Vector3::new(0.0, 1.0, 0.0), 5.0);
    assert_eq!(
        Variant::from(plane).to_string(),
        "[N: (0.0, 1.0, 0.0), D: 5]"
    );
    // Quaternion identity: all components integral + trailing =
    // false → bare integers.
    assert_eq!(
        Variant::from(Quaternion::default()).to_string(),
        "(0, 0, 0, 1)"
    );
    // Color uses num(x, 4) — four decimals, then the strip.
    assert_eq!(
        Variant::from(Color::default()).to_string(),
        "(0.0, 0.0, 0.0, 1.0)"
    );
    assert_eq!(
        Variant::from(Color::new(0.5, 0.0, 0.0, 1.0)).to_string(),
        "(0.5, 0.0, 0.0, 1.0)"
    );
}

#[test]
fn basis_transforms_and_projection_stringify() {
    assert_eq!(
        Variant::from(Basis::default()).to_string(),
        "[X: (1.0, 0.0, 0.0), Y: (0.0, 1.0, 0.0), Z: (0.0, 0.0, 1.0)]"
    );
    assert_eq!(
        Variant::from(Transform3D::default()).to_string(),
        "[X: (1.0, 0.0, 0.0), Y: (0.0, 1.0, 0.0), Z: (0.0, 0.0, 1.0), O: (0.0, 0.0, 0.0)]"
    );
    assert_eq!(
        Variant::from(Transform2D::default()).to_string(),
        "[X: (1.0, 0.0), Y: (0.0, 1.0), O: (0.0, 0.0)]"
    );
    assert_eq!(
        Variant::from(Projection::default()).to_string(),
        concat!(
            "[X: (1.0, 0.0, 0.0, 0.0), Y: (0.0, 1.0, 0.0, 0.0), ",
            "Z: (0.0, 0.0, 1.0, 0.0), W: (0.0, 0.0, 0.0, 1.0)]"
        )
    );
}

// ---------------------------------------------------------------------------
// containers: clean elements, quoting, recursion guard
// ---------------------------------------------------------------------------

#[test]
fn array_stringify_quotes_nested_strings() {
    let arr: Variant = vec![
        Variant::from(1_i64),
        Variant::from(2.5),
        s("a\"b"),
        Variant::from(StringName::from_str("nm")),
        Variant::from(NodePath::from_str("a/b")),
    ]
    .into_iter()
    .collect::<Array>()
    .into();
    assert_eq!(
        arr.to_string(),
        "[1, 2.5, \"a\\\"b\", &\"nm\", ^\"a/b\"]",
        "stringify_variant_clean wraps string-likes per upstream"
    );
}

#[test]
fn dictionary_stringify_uses_spaced_braces() {
    let mut d = Dictionary::new();
    d.set(s("k"), Variant::from(1_i64));
    d.set(Variant::from(2_i64), s("v"));
    assert_eq!(d.to_string(), "{ \"k\": 1, 2: \"v\" }");
    // Empty dictionaries keep the spaces.
    assert_eq!(Dictionary::new().to_string(), "{  }");
}

#[test]
fn packed_stringify_quotes_string_elements() {
    let p = Variant::PackedStringArray(PackedStringArray(vec![GString::from("hi")]));
    assert_eq!(p.to_string(), "[\"hi\"]");
    let b = Variant::PackedByteArray(PackedByteArray(vec![1, 2]));
    assert_eq!(b.to_string(), "[1, 2]");
    let f = Variant::PackedFloat32Array(PackedFloat32Array(vec![1.5]));
    assert_eq!(f.to_string(), "[1.5]");
}

#[test]
fn self_referential_containers_stringify_terminate() {
    // Upstream's MAX_RECURSION depth is 1024; Rust's stringify
    // frames are larger than C++'s, so run the guard check on a
    // thread with headroom (the guard itself — not the stack — is
    // what makes cyclic structures safe).
    let handle = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(|| {
            let mut cyclic = Array::new();
            let share = cyclic.clone();
            cyclic.push_back(Variant::Array(share));
            Variant::Array(cyclic).to_string()
        })
        .expect("spawn stringify thread");
    let text = handle.join().expect("stringify completes");
    assert!(text.contains("[...]"), "depth guard trips at MAX_RECURSION");
    assert!(
        text.len() < 4096,
        "walk stops at the guard instead of looping: {} bytes",
        text.len()
    );
}

// ---------------------------------------------------------------------------
// stubs, Display, convert integration
// ---------------------------------------------------------------------------

#[test]
fn stub_and_id_stringify_shapes() {
    assert_eq!(
        Variant::from(core_templates::RID::from_uint64(42)).to_string(),
        "RID(42)"
    );
    assert_eq!(Variant::Object(0).to_string(), "<Object#null>");
    assert_eq!(Variant::Object(5).to_string(), "<Object#5>");
    assert_eq!(
        Variant::Callable(core_variant::CallableStub { id: 7 }).to_string(),
        "<Callable#7>"
    );
    assert_eq!(
        Variant::Signal(core_variant::SignalStub { id: 7 }).to_string(),
        "<Signal#7>"
    );
}

#[test]
fn display_impls_delegate_to_stringify() {
    assert_eq!(format!("{}", Variant::from(5_i64)), "5");
    let arr: Array = vec![Variant::from(1_i64)].into_iter().collect();
    assert_eq!(format!("{arr}"), "[1]");
    let mut d = Dictionary::new();
    d.set(s("a"), Variant::from(true));
    assert_eq!(format!("{d}"), "{ \"a\": true }");
}

#[test]
fn convert_string_targets_now_stringify() {
    // Identity still short-circuits the deferral logic.
    assert_eq!(s("x").convert(core_variant::Type::String), Some(s("x")));
    // Whitelisted pairs go through stringify (operator String).
    assert_eq!(
        Variant::from(42_i64).convert(core_variant::Type::String),
        Some(s("42"))
    );
    assert_eq!(
        Variant::from(Vector2::new(1.5, 2.5)).convert(core_variant::Type::String),
        Some(s("(1.5, 2.5)"))
    );
    // Array → PackedStringArray stringifies each element.
    let arr: Variant = vec![Variant::from(1_i64), s("a")]
        .into_iter()
        .collect::<Array>()
        .into();
    assert_eq!(
        arr.convert(core_variant::Type::PackedStringArray),
        Some(Variant::PackedStringArray(PackedStringArray(vec![
            GString::from("1"),
            GString::from("a"),
        ])))
    );
    // Remaining deferrals stay blocked.
    assert_eq!(Variant::Nil.convert(core_variant::Type::String), None);
    assert_eq!(s("#fff").convert(core_variant::Type::Color), None);
    assert_eq!(Variant::Object(3).convert(core_variant::Type::Rid), None);
}

#[test]
fn packed_color_array_stringifies_elements_as_colors() {
    let colors = Variant::PackedColorArray(core_variant::variant::PackedColorArray(vec![
        Color::new(0.5, 0.0, 0.0, 1.0),
        Color::default(),
    ]));
    assert_eq!(
        colors.to_string(),
        "[(0.5, 0.0, 0.0, 1.0), (0.0, 0.0, 0.0, 1.0)]",
        concat!(
            "packed colors take the Color num(x,4) body; packed arrays ",
            "do not bump the depth counter (upstream comment)"
        )
    );
}
