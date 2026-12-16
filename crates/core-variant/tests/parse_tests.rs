//! Slice-7a tests for `Variant::parse` — the documented subset of
//! upstream `variant_parser`: scalars, strings, arrays,
//! dictionaries, and the Vector/Color constructors.

use core_math::{Color, Vector2, Vector3i, Vector4};
use core_variant::variant::Variant;
use core_variant::{Array, Dictionary};

#[test]
fn parses_scalars() {
    assert_eq!(Variant::parse("null").unwrap(), Variant::Nil);
    assert_eq!(Variant::parse("true").unwrap(), Variant::from(true));
    assert_eq!(Variant::parse("false").unwrap(), Variant::from(false));
    assert_eq!(Variant::parse("42").unwrap(), Variant::from(42_i64));
    assert_eq!(Variant::parse("-7").unwrap(), Variant::from(-7_i64));
    assert_eq!(Variant::parse("0x2A").unwrap(), Variant::from(42_i64));
    assert_eq!(Variant::parse("-0x10").unwrap(), Variant::from(-16_i64));
    assert_eq!(Variant::parse("3.5").unwrap(), Variant::from(3.5));
    assert_eq!(Variant::parse("1e3").unwrap(), Variant::from(1000.0));
    assert_eq!(Variant::parse("-0.25").unwrap(), Variant::from(-0.25));
    // Integer overflow falls back to float (documented subset).
    assert_eq!(
        Variant::parse("99999999999999999999").unwrap(),
        Variant::from(1e20)
    );
}

#[test]
fn parses_strings_with_upstream_escapes() {
    assert_eq!(
        Variant::parse(r#""hi""#).unwrap(),
        Variant::from(core_string::GString::from("hi"))
    );
    assert_eq!(
        Variant::parse(r#""a\nb\tc\"d\\e\0""#).unwrap(),
        Variant::from(core_string::GString::from("a\nb\tc\"d\\e\0"))
    );
    assert_eq!(
        Variant::parse(r#""\u{1F600}""#).unwrap(),
        Variant::from(core_string::GString::from("\u{1F600}"))
    );
    // Multi-byte UTF-8 passes through.
    assert_eq!(
        Variant::parse("\"tiếng Việt\"").unwrap(),
        Variant::from(core_string::GString::from("tiếng Việt"))
    );
}

#[test]
fn parses_arrays_and_dictionaries() {
    let v = Variant::parse(r#"[1, "a", [2.5], null]"#).unwrap();
    let arr = match v {
        Variant::Array(a) => a,
        other => panic!("expected array, got {other:?}"),
    };
    assert_eq!(arr.size(), 4);
    assert_eq!(arr.get(0), Some(Variant::from(1_i64)));
    assert_eq!(arr.get(3), Some(Variant::Nil));
    let inner = match arr.get(2) {
        Some(Variant::Array(a)) => a,
        other => panic!("expected inner array, got {other:?}"),
    };
    assert_eq!(inner.get(0), Some(Variant::from(2.5)));

    assert_eq!(Variant::parse("[]").unwrap(), Variant::Array(Array::new()));
    assert_eq!(
        Variant::parse("{}").unwrap(),
        Variant::Dictionary(Dictionary::new())
    );

    let d = match Variant::parse(r#"{ "a": 1, 2: true }"#).unwrap() {
        Variant::Dictionary(d) => d,
        other => panic!("expected dictionary, got {other:?}"),
    };
    assert_eq!(d.size(), 2);
    assert_eq!(
        d.get(&Variant::from(core_string::GString::from("a"))),
        Some(Variant::from(1_i64))
    );
    assert_eq!(d.get(&Variant::from(2_i64)), Some(Variant::from(true)));
}

#[test]
fn parses_vector_and_color_constructors() {
    assert_eq!(
        Variant::parse("Vector2(1.5, -2)").unwrap(),
        Variant::from(Vector2::new(1.5, -2.0))
    );
    assert_eq!(
        Variant::parse("Vector3i(1, 2, 3)").unwrap(),
        Variant::from(Vector3i::new(1, 2, 3))
    );
    assert_eq!(
        Variant::parse("Vector4(1, 2, 3, 4)").unwrap(),
        Variant::from(Vector4::new(1.0, 2.0, 3.0, 4.0))
    );
    // Color(r, g, b) defaults alpha to 1 (upstream).
    assert_eq!(
        Variant::parse("Color(1, 0, 0)").unwrap(),
        Variant::from(Color::new(1.0, 0.0, 0.0, 1.0))
    );
    assert_eq!(
        Variant::parse("Color(0.5, 0, 0, 0.25)").unwrap(),
        Variant::from(Color::new(0.5, 0.0, 0.0, 0.25))
    );
}

#[test]
fn whitespace_between_tokens_is_ignored() {
    assert_eq!(
        Variant::parse("  [ 1 ,\n 2 ]  ").unwrap(),
        Variant::parse("[1,2]").unwrap()
    );
}

#[test]
fn parse_errors_carry_position_and_reason() {
    let e = Variant::parse(r#""unterminated"#).unwrap_err();
    assert!(e.message.contains("unterminated"), "{e:?}");
    let e = Variant::parse("1 2").unwrap_err();
    assert!(e.message.contains("trailing"), "{e:?}");
    assert_eq!(e.position, 2);
    let e = Variant::parse("").unwrap_err();
    assert!(e.message.contains("end of input"), "{e:?}");
    let e = Variant::parse("[1, 2").unwrap_err();
    assert!(e.message.contains("expected"), "{e:?}");
    // Slice-7a/7b deferrals surface as Unsupported-style messages.
    let e = Variant::parse("RID(5)").unwrap_err();
    assert!(e.message.contains("unsupported"), "{e:?}");
    let e = Variant::parse("Basis(1, 0, 0, 0, 1, 0, 0, 0, 1)").unwrap_err();
    assert!(e.message.contains("unsupported"), "{e:?}");
}

#[test]
fn parse_round_trips_stringify_for_supported_values() {
    // parse(stringify(v)) == v for the slice-7a grammar: the two
    // halves of the text-protocol subset agree.
    let values = [
        Variant::Nil,
        Variant::from(true),
        Variant::from(-42_i64),
        Variant::from(2.5),
        Variant::from(core_string::GString::from("hi")),
        // Math types are excluded here on purpose: they stringify
        // to the display form `(1.5, -2.0)`, which the literal
        // grammar does not accept (upstream is the same — display
        // ≠ literal). Their round trip is `parse(constructor) == v`,
        // covered by `parses_vector_and_color_constructors`.
        {
            let mut a = Array::new();
            a.push_back(Variant::from(1_i64));
            a.push_back(Variant::from(core_string::GString::from("x")));
            Variant::Array(a)
        },
        {
            let mut d = Dictionary::new();
            d.set(
                Variant::from(core_string::GString::from("k")),
                Variant::from(2.5),
            );
            Variant::Dictionary(d)
        },
    ];
    for v in values {
        // Display and grammar deliberately differ at top level:
        // stringify prints Nil as `<null>` and Strings raw, while
        // the literal grammar (and upstream variant_parser) spells
        // them `null` and `"quoted"`. Container elements already
        // go through `stringify_variant_clean`, which quotes them.
        let text = match &v {
            Variant::Nil => "null".to_string(),
            Variant::String(s) => format!("\"{s}\""),
            other => other.to_string(),
        };
        let back =
            Variant::parse(&text).unwrap_or_else(|e| panic!("parse of {text:?} failed: {e}"));
        assert_eq!(back, v, "round trip of {text:?}");
    }
}

#[test]
fn parses_stringname_and_nodepath_constructors() {
    assert_eq!(
        Variant::parse(r#"StringName("nm")"#).unwrap(),
        Variant::from(core_string::StringName::from_str("nm"))
    );
    assert_eq!(
        Variant::parse(r#"NodePath("a/b")"#).unwrap(),
        Variant::from(core_string::NodePath::from_str("a/b"))
    );
    // Wrong argument type is a parse error, not a panic.
    let e = Variant::parse("NodePath(5)").unwrap_err();
    assert!(e.message.contains("string argument"), "{e:?}");
}
