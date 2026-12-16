//! Section-header tests for `parse_tag` / `parse_simple_tag` —
//! upstream `VariantParser::_parse_tag` (`[gd_scene …]`,
//! `[node …]`), both the full grammar and the `p_simple_tag`
//! variant. Resource-ref field values (`ExtResource`/
//! `SubResource`) are a documented deferral and are pinned by
//! `resource_ref_field_values_remain_deferred`.

use core_math::Vector2;
use core_string::GString;
use core_variant::parse::{parse_simple_tag, parse_tag};
use core_variant::variant::Variant;

#[test]
fn parses_gd_scene_tag_with_integer_fields() {
    let text = "[gd_scene load_steps=2 format=3]";
    let (tag, consumed) = parse_tag(text).unwrap();
    assert_eq!(tag.name, "gd_scene");
    assert_eq!(consumed, text.len());
    assert_eq!(
        tag.fields.get(&Variant::from(GString::from("load_steps"))),
        Some(Variant::from(2_i64))
    );
    assert_eq!(
        tag.fields.get(&Variant::from(GString::from("format"))),
        Some(Variant::from(3_i64))
    );
}

#[test]
fn parses_node_tag_with_string_fields_and_value_grammar() {
    // Field values run through the regular `parse` value grammar:
    // strings, negatives, booleans, and constructors all work.
    let text = "[node name=\"Player\" type=\"Node2D\" index=-1 pause=true pos=Vector2(1, 2)]";
    let (tag, consumed) = parse_tag(text).unwrap();
    assert_eq!(tag.name, "node");
    assert_eq!(consumed, text.len());
    assert_eq!(
        tag.fields.get(&Variant::from(GString::from("name"))),
        Some(Variant::from(GString::from("Player")))
    );
    assert_eq!(
        tag.fields.get(&Variant::from(GString::from("index"))),
        Some(Variant::from(-1_i64))
    );
    assert_eq!(
        tag.fields.get(&Variant::from(GString::from("pause"))),
        Some(Variant::from(true))
    );
    assert_eq!(
        tag.fields.get(&Variant::from(GString::from("pos"))),
        Some(Variant::from(Vector2::new(1.0, 2.0)))
    );
}

#[test]
fn extends_tag_name_with_dot_and_colon_parts() {
    // Upstream `parsing_tag`: `.part` / `:part` before the first
    // field belong to the name ([someprop.Android] style tags).
    let (tag, _) = parse_tag("[someprop.Android]").unwrap();
    assert_eq!(tag.name, "someprop.Android");
    assert!(tag.fields.is_empty());

    let (tag, _) = parse_tag("[p:q]").unwrap();
    assert_eq!(tag.name, "p:q");

    // After the first field starts, dots are no longer name parts.
    let (tag, _) = parse_tag("[a.b c=1]").unwrap();
    assert_eq!(tag.name, "a.b");
    assert_eq!(
        tag.fields.get(&Variant::from(GString::from("c"))),
        Some(Variant::from(1_i64))
    );
}

#[test]
fn tag_consumes_only_up_to_bracket_close() {
    // Stream callers continue after the header: consumed covers
    // leading whitespace, the tag, and nothing past `]`.
    let text = "\n  [solo]\nnext line";
    let (tag, consumed) = parse_tag(text).unwrap();
    assert_eq!(tag.name, "solo");
    assert!(tag.fields.is_empty());
    assert_eq!(&text[..consumed], "\n  [solo]");
}

#[test]
fn tag_errors_carry_upstream_messages() {
    // Exact upstream strings (variant_parser.cpp `_parse_tag`).
    let err = parse_tag("[gd_scene").unwrap_err();
    assert_eq!(err.message, "Unexpected EOF while parsing tag 'gd_scene'");
    assert_eq!(err.line, 1);
    assert_eq!(err.column, 10);

    let err = parse_tag("[]").unwrap_err();
    assert_eq!(err.message, "Expected identifier (tag name)");

    let err = parse_tag("[a b]").unwrap_err();
    assert_eq!(err.message, "Expected '=' after identifier");

    let err = parse_tag("[123]").unwrap_err();
    assert_eq!(err.message, "Expected identifier (tag name)");
}

#[test]
fn parses_simple_tag_with_escapes_and_edge_stripping() {
    // `p_simple_tag`: raw text to the first unescaped `]`;
    // backslashes are kept verbatim (upstream appends every char,
    // the escape flag only delays the terminator); edges are
    // whitespace-stripped afterwards.
    let (name, consumed) = parse_simple_tag("[ hello world ]").unwrap();
    assert_eq!(name, "hello world");
    assert_eq!(consumed, "[ hello world ]".len());

    let (name, consumed) = parse_simple_tag("[a\\]b]").unwrap();
    assert_eq!(name, "a\\]b");
    assert_eq!(consumed, "[a\\]b]".len());

    let (name, _) = parse_simple_tag("[ \t x \n]").unwrap();
    assert_eq!(name, "x");

    let err = parse_simple_tag("[no end").unwrap_err();
    assert_eq!(err.message, "Unexpected EOF while parsing simple tag");
}

#[test]
fn resource_ref_field_values_remain_deferred() {
    // `ExtResource(...)`/`SubResource(...)` values need an engine
    // `ResourceParser` (documented deferral, port matrix R16/R22):
    // today they surface as an unknown-identifier error from the
    // value grammar instead of silently parsing wrong.
    let err = parse_tag("[e script=ExtResource(\"1_x\")]").unwrap_err();
    assert!(
        err.message.contains("Unexpected identifier"),
        "unexpected error: {}",
        err.message
    );
}
