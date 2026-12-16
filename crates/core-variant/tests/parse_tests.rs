//! Slice-7a tests for `Variant::parse` — the documented subset of
//! upstream `variant_parser`: scalars, strings, arrays,
//! dictionaries, and the Vector/Color constructors.

use core_math::{Color, Vector2, Vector2i, Vector3, Vector3i, Vector4};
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
    // Upstream requires exactly 4 Color arguments (no alpha default).
    assert_eq!(
        Variant::parse("Color(0.5, 0, 0, 0.25)").unwrap(),
        Variant::from(Color::new(0.5, 0.0, 0.0, 0.25))
    );
    let e = Variant::parse("Color(1, 0, 0)").unwrap_err();
    assert!(e.message.contains("Expected 4 arguments"), "{e:?}");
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
    assert!(e.message.contains("Unterminated string"), "{e:?}");
    let e = Variant::parse("1 2").unwrap_err();
    assert!(e.message.contains("trailing"), "{e:?}");
    assert_eq!(e.position, 2);
    let e = Variant::parse("").unwrap_err();
    assert!(e.message.contains("end of input"), "{e:?}");
    let e = Variant::parse("[1, 2").unwrap_err();
    assert!(
        e.message.contains("Unexpected EOF while parsing array"),
        "{e:?}"
    );
    // Unknown identifiers still fail with the upstream-style message.
    let e = Variant::parse("Foo(1)").unwrap_err();
    assert!(e.message.contains("Unexpected identifier"), "{e:?}");
    // Separator/EOF/value-start messages carry upstream's exact text
    // (message-parity audit, R29).
    let e = Variant::parse("[1 2]").unwrap_err();
    assert_eq!(e.message, "Expected ','");
    let e = Variant::parse("{1 2}").unwrap_err();
    assert_eq!(e.message, "Expected ':'");
    let e = Variant::parse("{1: 2 3}").unwrap_err();
    assert_eq!(e.message, "Expected '}' or ','");
    // Upstream checks EOF only at the loop top: a missing colon
    // after the key reports the colon first; `{1: 2,` + EOF hits
    // the loop-top EOF message.
    let e = Variant::parse("{1").unwrap_err();
    assert_eq!(e.message, "Expected ':'");
    let e = Variant::parse("{1: 2,").unwrap_err();
    assert_eq!(e.message, "Unexpected EOF while parsing dictionary");
    let e = Variant::parse("]").unwrap_err();
    assert_eq!(e.message, "Expected value, got ']'");
    // EOF after a value reports the constructor separator first
    // (upstream get_token returns TK_EOF to the ','/')' check);
    // EOF at an argument position reports the value error.
    let e = Variant::parse("Vector2(1").unwrap_err();
    assert_eq!(e.message, "Expected ',' or ')' in constructor");
    let e = Variant::parse("Vector2(1,").unwrap_err();
    assert_eq!(e.message, "Expected value, got 'EOF'");
    let e = Variant::parse("NodePath(1)").unwrap_err();
    assert_eq!(e.message, "Expected string as argument for NodePath()");
    let e = Variant::parse("PackedByteArray([1])").unwrap_err();
    assert_eq!(
        e.message,
        "Expected base64 string, or list of numbers in constructor"
    );
    // Signal()/Callable() load as empty; anything else errors.
    let e = Variant::parse("Signal(1)").unwrap_err();
    assert!(e.message.contains("Expected ')'"), "{e:?}");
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
    assert!(e.message.contains("Expected string"), "{e:?}");
}

// ---------------------------------------------------------------------------
// slice 7b: full constructor set, literals, prefixes, packed arrays
// ---------------------------------------------------------------------------

#[test]
fn parses_extended_scalar_literals() {
    assert_eq!(Variant::parse("nil").unwrap(), Variant::Nil);
    assert_eq!(Variant::parse("inf").unwrap(), Variant::from(f64::INFINITY));
    assert_eq!(
        Variant::parse("-inf").unwrap(),
        Variant::from(f64::NEG_INFINITY)
    );
    assert_eq!(
        Variant::parse("inf_neg").unwrap(),
        Variant::from(f64::NEG_INFINITY)
    );
    let nan = Variant::parse("nan").unwrap();
    assert!(matches!(nan, Variant::Float(x) if x.is_nan()));
}

#[test]
fn parses_hex_color_literals() {
    // Color::html rules: 6 digits = bytes, 3 = nibbles, 8 = +alpha.
    assert_eq!(
        Variant::parse("#ff0000").unwrap(),
        Variant::from(Color::new(1.0, 0.0, 0.0, 1.0))
    );
    assert_eq!(
        Variant::parse("#f00").unwrap(),
        Variant::from(Color::new(1.0, 0.0, 0.0, 1.0))
    );
    assert_eq!(
        Variant::parse("#0000ff80").unwrap(),
        Variant::from(Color::new(0.0, 0.0, 1.0, 128.0 / 255.0))
    );
    // Invalid digit counts fall back to Color() like upstream html().
    assert_eq!(
        Variant::parse("#12345").unwrap(),
        Variant::from(Color::default())
    );
}

#[test]
fn parses_stringname_prefix_literals() {
    assert_eq!(
        Variant::parse(r#"&"nm""#).unwrap(),
        Variant::from(core_string::StringName::from_str("nm"))
    );
    // 3.x compatibility spelling.
    assert_eq!(
        Variant::parse(r#"@"nm""#).unwrap(),
        Variant::from(core_string::StringName::from_str("nm"))
    );
    let e = Variant::parse("&x").unwrap_err();
    assert!(e.message.contains("Expected"), "{e:?}");
}

#[test]
fn parses_math_and_transform_constructors() {
    use core_math::{
        Basis, Plane, Projection, Quaternion, Rect2, Rect2i, Transform2D, Transform3D, AABB,
    };
    assert_eq!(
        Variant::parse("Rect2(1, 2, 3, 4)").unwrap(),
        Variant::from(Rect2::new(Vector2::new(1.0, 2.0), Vector2::new(3.0, 4.0)))
    );
    assert_eq!(
        Variant::parse("Rect2i(1, 2, 3, 4)").unwrap(),
        Variant::from(Rect2i::new(Vector2i::new(1, 2), Vector2i::new(3, 4)))
    );
    assert_eq!(
        Variant::parse("Plane(0, 1, 0, 5)").unwrap(),
        Variant::from(Plane::new(Vector3::new(0.0, 1.0, 0.0), 5.0))
    );
    assert_eq!(
        Variant::parse("Quaternion(0, 0, 0, 1)").unwrap(),
        Variant::from(Quaternion::new(0.0, 0.0, 0.0, 1.0))
    );
    assert_eq!(
        Variant::parse("AABB(0, 0, 0, 1, 1, 1)").unwrap(),
        Variant::from(AABB::new(Vector3::ZERO, Vector3::new(1.0, 1.0, 1.0)))
    );
    assert_eq!(
        Variant::parse("Basis(1, 0, 0, 0, 1, 0, 0, 0, 1)").unwrap(),
        Variant::from(Basis::default())
    );
    assert_eq!(
        Variant::parse("Transform2D(1, 0, 0, 1, 0, 0)").unwrap(),
        Variant::from(Transform2D::IDENTITY)
    );
    assert_eq!(
        Variant::parse("Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0)").unwrap(),
        Variant::from(Transform3D::default())
    );
    assert_eq!(
        Variant::parse("Projection(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)").unwrap(),
        Variant::from(Projection::default())
    );
    // Compat aliases collapse to the canonical constructors.
    assert_eq!(
        Variant::parse("Quat(0, 0, 0, 1)").unwrap(),
        Variant::parse("Quaternion(0, 0, 0, 1)").unwrap()
    );
    assert_eq!(
        Variant::parse("Transform(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0)").unwrap(),
        Variant::parse("Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0)").unwrap()
    );
    // Arity errors carry the upstream message.
    let e = Variant::parse("Plane(1, 2, 3)").unwrap_err();
    assert!(e.message.contains("Expected 4 arguments"), "{e:?}");
}

#[test]
fn parses_rid_signal_and_callable() {
    use core_templates::RID;
    assert_eq!(
        Variant::parse("RID()").unwrap(),
        Variant::from(RID::from_uint64(0))
    );
    assert_eq!(
        Variant::parse("RID(42)").unwrap(),
        Variant::from(RID::from_uint64(42))
    );
    let s = Variant::parse("Signal()").unwrap();
    assert!(matches!(s, Variant::Signal(stub) if stub.id == 0));
    let c = Variant::parse("Callable()").unwrap();
    assert!(matches!(c, Variant::Callable(stub) if stub.id == 0));
}

#[test]
fn parses_packed_array_constructors() {
    // Flat numeric lists (element-width chunking for vectors/colors).
    assert_eq!(
        Variant::parse("PackedByteArray(1, 2, 255)").unwrap(),
        Variant::PackedByteArray(core_variant::variant::PackedByteArray(vec![1, 2, 255]))
    );
    assert_eq!(
        Variant::parse("PackedInt32Array(1, -2)").unwrap(),
        Variant::PackedInt32Array(core_variant::variant::PackedInt32Array(vec![1, -2]))
    );
    assert_eq!(
        Variant::parse("PackedFloat64Array(1.5, 2.5)").unwrap(),
        Variant::PackedFloat64Array(core_variant::variant::PackedFloat64Array(vec![1.5, 2.5]))
    );
    assert_eq!(
        Variant::parse("PackedStringArray(\"a\", \"b\")").unwrap(),
        Variant::PackedStringArray(core_variant::variant::PackedStringArray(vec![
            core_string::GString::from("a"),
            core_string::GString::from("b"),
        ]))
    );
    // Vector arrays chunk by width; a trailing partial group is
    // dropped exactly like upstream's integer division.
    assert_eq!(
        Variant::parse("PackedVector2Array(1, 2, 3, 4, 9)").unwrap(),
        Variant::PackedVector2Array(core_variant::variant::PackedVector2Array(vec![
            Vector2::new(1.0, 2.0),
            Vector2::new(3.0, 4.0),
        ]))
    );
    assert_eq!(
        Variant::parse("PackedColorArray(1, 0, 0, 1)").unwrap(),
        Variant::PackedColorArray(core_variant::variant::PackedColorArray(vec![Color::new(
            1.0, 0.0, 0.0, 1.0
        )]))
    );
    // Base64 single-string form for PackedByteArray (upstream
    // `_parse_byte_array`): "AQID" = [1, 2, 3].
    assert_eq!(
        Variant::parse(r#"PackedByteArray("AQID")"#).unwrap(),
        Variant::PackedByteArray(core_variant::variant::PackedByteArray(vec![1, 2, 3]))
    );
    let e = Variant::parse(r#"PackedByteArray("!!!")"#).unwrap_err();
    assert!(e.message.contains("base64"), "{e:?}");
    // Padded quads (the pad-bit regression the writer exposed):
    // "QUI=" = [65, 66], "Zg==" = [102], data after "=" rejected.
    assert_eq!(
        Variant::parse(r#"PackedByteArray("QUI=")"#).unwrap(),
        Variant::PackedByteArray(core_variant::variant::PackedByteArray(vec![65, 66]))
    );
    assert_eq!(
        Variant::parse(r#"PackedByteArray("Zg==")"#).unwrap(),
        Variant::PackedByteArray(core_variant::variant::PackedByteArray(vec![102]))
    );
    assert!(Variant::parse(r#"PackedByteArray("ab=c")"#).is_err());
    // Compat alias.
    assert_eq!(
        Variant::parse("ByteArray(7)").unwrap(),
        Variant::parse("PackedByteArray(7)").unwrap()
    );
}

#[test]
fn parses_utf16_surrogate_pairs_and_rejects_unpaired() {
    // Pair combines into one codepoint (upstream vp.cpp @f2547cf
    // 357-401): lead waits for the trail, then they merge.
    assert_eq!(
        Variant::parse(r#""\uD83D\uDE00""#).unwrap(),
        Variant::from(core_string::GString::from("\u{1F600}"))
    );
    // The 6-hex `\U` form feeds the same pairing logic.
    assert_eq!(
        Variant::parse(r#""\U00D83D\uDE00""#).unwrap(),
        Variant::from(core_string::GString::from("\u{1F600}"))
    );

    // Unpaired lead followed by raw text → upstream's exact message.
    let e = Variant::parse(r#""\uD800x""#).unwrap_err();
    assert!(e.message.contains("unpaired lead surrogate"), "{e:?}");
    // Lone trail with nothing pending.
    let e = Variant::parse(r#""\uDE00""#).unwrap_err();
    assert!(e.message.contains("unpaired trail surrogate"), "{e:?}");
    // Lead then the closing quote.
    let e = Variant::parse(r#""\uD83D""#).unwrap_err();
    assert!(e.message.contains("unpaired lead surrogate"), "{e:?}");
    // Lead then a normal escape (also a raw-codepoint push).
    let e = Variant::parse(r#""\uD800\n""#).unwrap_err();
    assert!(e.message.contains("unpaired lead surrogate"), "{e:?}");
    // Lead then another lead.
    let e = Variant::parse(r#""\uD800\uD800""#).unwrap_err();
    assert!(e.message.contains("unpaired lead surrogate"), "{e:?}");
}

#[test]
fn parse_errors_carry_line_and_column() {
    // Line/column are 1-based and derived from the byte position.
    // The identifier is consumed first, so the error lands after
    // `boom` (byte 8): line 3, column 7 within `  boom`.
    let e = Variant::parse("\n\n  boom").unwrap_err();
    assert_eq!(e.position, 8);
    assert_eq!(e.line, 3);
    assert_eq!(e.column, 7);
    assert!(e.message.contains("Unexpected identifier"), "{e:?}");

    // Trailing garbage starts a new line: line 2, column 1.
    let e = Variant::parse("null\nx").unwrap_err();
    assert_eq!(e.position, 5);
    assert_eq!(e.line, 2);
    assert_eq!(e.column, 1);

    // Columns count characters, not bytes: the two 2-byte `é`
    // chars inside the string push `x` to byte 7 while the
    // visible column is only 6.
    let e = Variant::parse("\"éé\" x").unwrap_err();
    assert_eq!(e.position, 7);
    assert_eq!(e.line, 1);
    assert_eq!(e.column, 6);

    // Display follows upstream's "message (line L, column C)" shape.
    let text = e.to_string();
    assert!(text.contains("line 1, column 6"), "{text}");
}

#[test]
fn parses_upstream_string_hex_escapes() {
    // \uXXXX (4 hex) and \UXXXXXX (6 hex) are the upstream forms;
    // \u{…} remains as a documented extension.
    assert_eq!(
        Variant::parse(r#""\u00e9""#).unwrap(),
        Variant::from(core_string::GString::from("é"))
    );
    assert_eq!(
        Variant::parse(r#""\U01F600""#).unwrap(),
        Variant::from(core_string::GString::from("😀"))
    );
    assert_eq!(
        Variant::parse(r#""\u{1F600}""#).unwrap(),
        Variant::from(core_string::GString::from("\u{1F600}"))
    );
    // Unknown escapes keep the raw character (upstream default).
    assert_eq!(
        Variant::parse(r#""a\qb""#).unwrap(),
        Variant::from(core_string::GString::from("aqb"))
    );
    // Malformed hex is an error.
    let e = Variant::parse(r#""\u12""#).unwrap_err();
    assert!(e.message.contains("hex"), "{e:?}");
}

#[test]
fn parse_depth_cap_and_edge_tokens() {
    // 2000-deep nesting ends in a clean parse error, not a stack
    // overflow — documented safety deviation (upstream's parser is
    // uncapped and would recurse until the C++ stack dies). Like
    // the stringify guard test, the 1024-deep debug walk runs on
    // a thread with stack headroom.
    let handle = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(|| {
            let deep = "[".repeat(2000) + &"]".repeat(2000);
            Variant::parse(&deep).unwrap_err()
        })
        .expect("spawn parse thread");
    let e = handle.join().expect("parse completes");
    assert!(e.message.contains("recursion"), "{e:?}");

    // Wide-but-shallow siblings are not charged for a previous
    // child's depth (depth is decremented on exit).
    let wide = format!("[{}]", vec!["1"; 2000].join(", "));
    let v = Variant::parse(&wide).unwrap();
    assert!(matches!(v, Variant::Array(a) if a.size() == 2000));

    // Token edge cases.
    let e = Variant::parse("+5").unwrap_err();
    assert!(e.message.contains("Unexpected character"), "{e:?}");
    assert_eq!(Variant::parse("1.").unwrap(), Variant::from(1.0));
    let e = Variant::parse("Vector2()").unwrap_err();
    assert!(e.message.contains("Expected 2"), "{e:?}");
    // Constructor arguments must be numbers (upstream
    // `_parse_construct` rejects non-number tokens).
    assert!(Variant::parse("Vector2(Vector2(1, 2), 3)").is_err());
    // Bare '#' falls back to Color() like upstream html().
    assert_eq!(
        Variant::parse("#").unwrap(),
        Variant::from(Color::default())
    );
    // Trailing commas are accepted (documented superset).
    assert!(Variant::parse("[1, 2,]").is_ok());
}
