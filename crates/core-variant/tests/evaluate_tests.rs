//! Slice-2 tests for `core-variant::evaluate`: the registered
//! operator table mirrors `variant_op.cpp` @ `f2547cf` — including
//! its validity domain (unregistered operand pairs return
//! `valid = false`), its failure messages, and its no-overflow
//! integer helpers. Numbers here are checked against those source
//! registrations, not against GDScript convenience behavior.

use core_math::{Vector2, Vector2i, Vector3};
use core_string::{GString, StringName};
use core_variant::variant::PackedInt64Array;
use core_variant::{evaluate, evaluate_unchecked, Array, Dictionary, Operator, Variant};

fn ev(op: Operator, a: Variant, b: Variant) -> (Variant, bool) {
    evaluate(op, &a, &b)
}

// ---------------------------------------------------------------------------
// equality / ordering domains
// ---------------------------------------------------------------------------

#[test]
fn equality_follows_registered_pairs_not_partial_eq() {
    // int/float mix is registered (Equal<int64_t, double> …).
    assert_eq!(
        ev(Operator::Equal, Variant::from(1_i64), Variant::from(1.0)),
        (Variant::from(true), true)
    );
    assert_eq!(
        ev(Operator::Equal, Variant::from(1_i64), Variant::from(2.0)),
        (Variant::from(false), true)
    );
    // (NIL, NIL) → AlwaysTrue.
    assert_eq!(
        ev(Operator::Equal, Variant::nil(), Variant::nil()),
        (Variant::from(true), true)
    );
    // Cross-type pairs outside the table are INVALID, not `false`
    // (`(STRING, VECTOR2)` has no registration).
    assert_eq!(
        ev(
            Operator::Equal,
            Variant::from("a"),
            Variant::from(Vector2::ZERO)
        ),
        (Variant::nil(), false)
    );
    assert_eq!(
        ev(Operator::Equal, Variant::from(1_i64), Variant::from("a")),
        (Variant::nil(), false)
    );
    // NOT_EQUAL mirrors the same domain with inverted values.
    assert_eq!(
        ev(Operator::NotEqual, Variant::nil(), Variant::nil()),
        (Variant::from(false), true)
    );
    assert_eq!(
        ev(Operator::NotEqual, Variant::from(1_i64), Variant::from(1.0)),
        (Variant::from(false), true)
    );
    assert_eq!(
        ev(Operator::NotEqual, Variant::from(1_i64), Variant::from("a")),
        (Variant::nil(), false)
    );
}

#[test]
fn equality_treats_null_objects_as_nil() {
    // EqualObjectNil: validated pointer null ⇔ id 0.
    assert_eq!(
        ev(Operator::Equal, Variant::Object(0), Variant::nil()),
        (Variant::from(true), true)
    );
    assert_eq!(
        ev(Operator::Equal, Variant::nil(), Variant::Object(0)),
        (Variant::from(true), true)
    );
    assert_eq!(
        ev(Operator::Equal, Variant::Object(7), Variant::nil()),
        (Variant::from(false), true)
    );
    // EqualObject compares ids.
    assert_eq!(
        ev(Operator::Equal, Variant::Object(3), Variant::Object(3)),
        (Variant::from(true), true)
    );
    assert_eq!(
        ev(Operator::Equal, Variant::Object(3), Variant::Object(4)),
        (Variant::from(false), true)
    );
    // (OBJECT, INT) is not registered.
    assert_eq!(
        ev(Operator::Equal, Variant::Object(3), Variant::from(3_i64)),
        (Variant::nil(), false)
    );
}

#[test]
fn string_family_cross_equality_uses_text_value() {
    // register_string_op(OP_EQUAL) covers String×StringName both ways.
    let sn = Variant::from(StringName::from_str("abc"));
    let gs = Variant::from(GString::from("abc"));
    assert_eq!(
        ev(Operator::Equal, gs.clone(), sn.clone()),
        (Variant::from(true), true)
    );
    assert_eq!(ev(Operator::Equal, sn, gs), (Variant::from(true), true));
    // …and `in` for substrings: `b.find(a) != -1`.
    assert_eq!(
        ev(Operator::In, Variant::from("ell"), Variant::from("hello")),
        (Variant::from(true), true)
    );
    assert_eq!(
        ev(Operator::In, Variant::from("z"), Variant::from("hello")),
        (Variant::from(false), true)
    );
}

#[test]
fn less_is_registered_for_same_type_and_int_float_only() {
    // (INT, FLOAT) numeric mix.
    assert_eq!(
        ev(Operator::Less, Variant::from(1_i64), Variant::from(2.0)),
        (Variant::from(true), true)
    );
    assert_eq!(
        ev(Operator::Less, Variant::from(2_i64), Variant::from(1.5)),
        (Variant::from(false), true)
    );
    // Vector ordering is lexicographic first component wins
    // (Godot `Vector2::operator<`).
    assert_eq!(
        ev(
            Operator::Less,
            Variant::from(Vector2::new(1.0, 2.0)),
            Variant::from(Vector2::new(1.0, 3.0))
        ),
        (Variant::from(true), true)
    );
    assert_eq!(
        ev(
            Operator::Less,
            Variant::from(Vector2::new(2.0, 0.0)),
            Variant::from(Vector2::new(1.0, 5.0))
        ),
        (Variant::from(false), true)
    );
    // Cross-type ordering (STRING, INT) is not registered.
    assert_eq!(
        ev(Operator::Less, Variant::from("a"), Variant::from(1_i64)),
        (Variant::nil(), false)
    );
    // Bool ordering: false < true.
    assert_eq!(
        ev(Operator::Less, Variant::from(false), Variant::from(true)),
        (Variant::from(true), true)
    );
}

#[test]
fn array_less_is_lexicographic_with_type_id_fallback() {
    fn arr(items: &[Variant]) -> Variant {
        let mut a = Array::new();
        for i in items {
            a.push_back(i.clone());
        }
        Variant::from(a)
    }
    let one_two = arr(&[Variant::from(1_i64), Variant::from(2_i64)]);
    let one_three = arr(&[Variant::from(1_i64), Variant::from(3_i64)]);
    let one = arr(&[Variant::from(1_i64)]);
    assert_eq!(
        ev(Operator::Less, one_two.clone(), one_three),
        (Variant::from(true), true)
    );
    // Shorter prefix sorts first.
    assert_eq!(
        ev(Operator::Less, one.clone(), one_two.clone()),
        (Variant::from(true), true)
    );
    assert_eq!(
        ev(Operator::Less, one_two.clone(), one.clone()),
        (Variant::from(false), true)
    );
    // Nested elements use `Variant::operator<` = type id first:
    // INT (2) < FLOAT (3), so [1] < [0.0] even though 1 > 0.0.
    let float_zero = arr(&[Variant::from(0.0_f64)]);
    assert_eq!(
        ev(Operator::Less, one, float_zero),
        (Variant::from(true), true)
    );
}

// ---------------------------------------------------------------------------
// arithmetic
// ---------------------------------------------------------------------------

#[test]
fn add_covers_numeric_promotion_strings_vectors_and_containers() {
    assert_eq!(
        ev(Operator::Add, Variant::from(1_i64), Variant::from(2_i64)),
        (Variant::from(3_i64), true)
    );
    assert_eq!(
        ev(Operator::Add, Variant::from(1_i64), Variant::from(2.5_f64)),
        (Variant::from(3.5_f64), true)
    );
    assert_eq!(
        ev(
            Operator::Add,
            Variant::from(GString::from("ab")),
            Variant::from(GString::from("cd"))
        ),
        (Variant::from(GString::from("abcd")), true)
    );
    assert_eq!(
        ev(
            Operator::Add,
            Variant::from(Vector2::new(1.0, 1.0)),
            Variant::from(Vector2::new(2.0, 3.0))
        ),
        (Variant::from(Vector2::new(3.0, 4.0)), true)
    );
    // Array append clones the left side (upstream CoW copy).
    let mut left = Array::new();
    left.push_back(Variant::from(1_i64));
    let mut right = Array::new();
    right.push_back(Variant::from(2_i64));
    let out = ev(
        Operator::Add,
        Variant::from(left.clone()),
        Variant::from(right),
    );
    match out {
        (Variant::Array(a), true) => {
            assert_eq!(a.size(), 2);
            assert_eq!(left.size(), 1, "left operand must stay unchanged");
        }
        other => panic!("expected array append, got {other:?}"),
    }
    // Mixed types are invalid.
    assert_eq!(
        ev(Operator::Add, Variant::from(true), Variant::from(true)),
        (Variant::nil(), false)
    );
}

#[test]
fn div_and_mod_guard_zero_with_upstream_messages() {
    // Truncating integer division, no-overflow helpers.
    assert_eq!(
        ev(Operator::Divide, Variant::from(7_i64), Variant::from(2_i64)),
        (Variant::from(3_i64), true)
    );
    assert_eq!(
        ev(
            Operator::Divide,
            Variant::from(-7_i64),
            Variant::from(2_i64)
        ),
        (Variant::from(-3_i64), true)
    );
    assert_eq!(
        ev(
            Operator::Divide,
            Variant::from(i64::MIN),
            Variant::from(-1_i64)
        ),
        (Variant::from(i64::MIN), true),
        "division_no_overflow(MIN, -1) wraps to MIN"
    );
    // Float division: no zero guard.
    assert_eq!(
        ev(
            Operator::Divide,
            Variant::from(7.0_f64),
            Variant::from(0.0_f64)
        ),
        (Variant::from(f64::INFINITY), true)
    );
    // Zero guards + exact messages.
    let (r, ok) = ev(Operator::Divide, Variant::from(7_i64), Variant::from(0_i64));
    assert!(!ok);
    assert_eq!(r, Variant::from(GString::from("Division by zero error")));
    let (r, ok) = ev(Operator::Modulo, Variant::from(7_i64), Variant::from(0_i64));
    assert!(!ok);
    assert_eq!(r, Variant::from(GString::from("Modulo by zero error")));
    // modulo_no_overflow: b == -1 → 0 (even for MIN).
    assert_eq!(
        ev(Operator::Modulo, Variant::from(7_i64), Variant::from(3_i64)),
        (Variant::from(1_i64), true)
    );
    assert_eq!(
        ev(
            Operator::Modulo,
            Variant::from(7_i64),
            Variant::from(-1_i64)
        ),
        (Variant::from(0_i64), true)
    );
    assert_eq!(
        ev(
            Operator::Modulo,
            Variant::from(i64::MIN),
            Variant::from(-1_i64)
        ),
        (Variant::from(0_i64), true)
    );
}

#[test]
fn int_vector_div_mod_guards_every_component() {
    // (VECTOR2I, VECTOR2I): DivNZ guards any zero component.
    let (r, ok) = ev(
        Operator::Divide,
        Variant::from(Vector2i::new(7, 8)),
        Variant::from(Vector2i::new(2, 0)),
    );
    assert!(!ok);
    assert_eq!(r, Variant::from(GString::from("Division by zero error")));
    assert_eq!(
        ev(
            Operator::Divide,
            Variant::from(Vector2i::new(7, 8)),
            Variant::from(Vector2i::new(2, 2))
        ),
        (Variant::from(Vector2i::new(3, 4)), true)
    );
    // operator/ = division_no_overflow per component: MIN / -1 wraps.
    assert_eq!(
        ev(
            Operator::Divide,
            Variant::from(Vector2i::new(i32::MIN, 5)),
            Variant::from(Vector2i::new(-1, 1))
        ),
        (Variant::from(Vector2i::new(i32::MIN, 5)), true)
    );
    // (VECTOR2I, FLOAT) widens to Vector2.
    assert_eq!(
        ev(
            Operator::Divide,
            Variant::from(Vector2i::new(4, 6)),
            Variant::from(2.0_f64)
        ),
        (Variant::from(Vector2::new(2.0, 3.0)), true)
    );
    // (VECTOR2I, INT) narrows the int64 payload to int32 first;
    // a payload narrowing to 0 is reported as division by zero
    // (would be C++ UB upstream — documented).
    assert_eq!(
        ev(
            Operator::Divide,
            Variant::from(Vector2i::new(7, 8)),
            Variant::from(2_i64)
        ),
        (Variant::from(Vector2i::new(3, 4)), true)
    );
    let (r, ok) = ev(
        Operator::Divide,
        Variant::from(Vector2i::new(7, 8)),
        Variant::from(1_i64 << 32),
    );
    assert!(!ok);
    assert_eq!(r, Variant::from(GString::from("Division by zero error")));
    // OP_MODULE: vector mod with modulo_no_overflow components.
    assert_eq!(
        ev(
            Operator::Modulo,
            Variant::from(Vector2i::new(7, 8)),
            Variant::from(Vector2i::new(3, 5))
        ),
        (Variant::from(Vector2i::new(1, 3)), true)
    );
    let (r, ok) = ev(
        Operator::Modulo,
        Variant::from(Vector2i::new(7, 8)),
        Variant::from(Vector2i::new(3, 0)),
    );
    assert!(!ok);
    assert_eq!(r, Variant::from(GString::from("Modulo by zero error")));
}

#[test]
fn power_shift_and_bit_ops_match_upstream_evaluators() {
    // POW: (INT, INT) truncates the double back to int.
    assert_eq!(
        ev(Operator::Power, Variant::from(2_i64), Variant::from(10_i64)),
        (Variant::from(1024_i64), true)
    );
    let (r, ok) = ev(
        Operator::Power,
        Variant::from(2_i64),
        Variant::from(0.5_f64),
    );
    assert!(ok);
    assert_eq!(r, Variant::from(2.0_f64.powf(0.5)));
    assert_eq!(
        ev(Operator::Power, Variant::from(4_i64), Variant::from(-1_i64)),
        (Variant::from(0_i64), true)
    );
    // SHIFT: negative operands are rejected (DEBUG guard, applied
    // unconditionally here) with the upstream message.
    assert_eq!(
        ev(
            Operator::ShiftLeft,
            Variant::from(1_i64),
            Variant::from(4_i64)
        ),
        (Variant::from(16_i64), true)
    );
    assert_eq!(
        ev(
            Operator::ShiftRight,
            Variant::from(8_i64),
            Variant::from(2_i64)
        ),
        (Variant::from(2_i64), true)
    );
    let (r, ok) = ev(
        Operator::ShiftLeft,
        Variant::from(-1_i64),
        Variant::from(1_i64),
    );
    assert!(!ok);
    assert_eq!(
        r,
        Variant::from(GString::from(
            "Invalid operands for bit shifting. Only positive operands are supported."
        ))
    );
    let (_, ok) = ev(
        Operator::ShiftRight,
        Variant::from(8_i64),
        Variant::from(-1_i64),
    );
    assert!(!ok);
    // BIT ops are INT-only.
    assert_eq!(
        ev(
            Operator::BitAnd,
            Variant::from(12_i64),
            Variant::from(10_i64)
        ),
        (Variant::from(8_i64), true)
    );
    assert_eq!(
        ev(
            Operator::BitOr,
            Variant::from(12_i64),
            Variant::from(10_i64)
        ),
        (Variant::from(14_i64), true)
    );
    assert_eq!(
        ev(
            Operator::BitXor,
            Variant::from(12_i64),
            Variant::from(10_i64)
        ),
        (Variant::from(6_i64), true)
    );
    // BitNegate = !i (two's complement).
    assert_eq!(
        ev(Operator::BitNegate, Variant::from(5_i64), Variant::nil()),
        (Variant::from(-6_i64), true)
    );
    // Non-int operands are invalid.
    assert_eq!(
        ev(Operator::BitAnd, Variant::from(true), Variant::from(true)),
        (Variant::nil(), false)
    );
}

// ---------------------------------------------------------------------------
// logic / unary
// ---------------------------------------------------------------------------

#[test]
fn logic_operators_use_truthiness_over_the_registered_type_set() {
    // {NIL, BOOL, INT, FLOAT, OBJECT} only.
    assert_eq!(
        ev(Operator::And, Variant::from(true), Variant::from(1_i64)),
        (Variant::from(true), true)
    );
    assert_eq!(
        ev(Operator::And, Variant::from(0_i64), Variant::from(2.5_f64)),
        (Variant::from(false), true)
    );
    assert_eq!(
        ev(Operator::Or, Variant::from(false), Variant::from(0_i64)),
        (Variant::from(false), true)
    );
    assert_eq!(
        ev(Operator::Or, Variant::from(false), Variant::from(3_i64)),
        (Variant::from(true), true)
    );
    assert_eq!(
        ev(Operator::Xor, Variant::from(true), Variant::from(1_i64)),
        (Variant::from(false), true)
    );
    // (NIL, NIL) is registered ONLY for OP_OR → false.
    assert_eq!(
        ev(Operator::Or, Variant::nil(), Variant::nil()),
        (Variant::from(false), true)
    );
    assert_eq!(
        ev(Operator::And, Variant::nil(), Variant::nil()),
        (Variant::nil(), false)
    );
    assert_eq!(
        ev(Operator::Xor, Variant::nil(), Variant::nil()),
        (Variant::nil(), false)
    );
    // Strings are outside the operand set.
    assert_eq!(
        ev(Operator::And, Variant::from("a"), Variant::from(true)),
        (Variant::nil(), false)
    );
    // Objects: id ≠ 0 is truthy.
    assert_eq!(
        ev(Operator::And, Variant::Object(2), Variant::Object(0)),
        (Variant::from(false), true)
    );
}

#[test]
fn unary_ops_are_nil_second_operand_and_type_gated() {
    // OP_NOT = `a == default` for every registered type.
    assert_eq!(
        ev(Operator::Not, Variant::nil(), Variant::nil()),
        (Variant::from(true), true)
    );
    assert_eq!(
        ev(Operator::Not, Variant::from(0_i64), Variant::nil()),
        (Variant::from(true), true)
    );
    assert_eq!(
        ev(Operator::Not, Variant::from(5_i64), Variant::nil()),
        (Variant::from(false), true)
    );
    assert_eq!(
        ev(
            Operator::Not,
            Variant::from(GString::from("")),
            Variant::nil()
        ),
        (Variant::from(true), true)
    );
    assert_eq!(
        ev(Operator::Not, Variant::from(Vector3::ZERO), Variant::nil()),
        (Variant::from(true), true)
    );
    // Unary registrations carry `b = NIL`; a non-nil right operand
    // misses the table slot.
    assert_eq!(
        ev(Operator::Not, Variant::from(5_i64), Variant::from(1_i64)),
        (Variant::nil(), false)
    );
    // OP_NEGATE type set: numbers, vectors, quaternion, plane, color.
    assert_eq!(
        ev(Operator::Negate, Variant::from(5_i64), Variant::nil()),
        (Variant::from(-5_i64), true)
    );
    assert_eq!(
        ev(
            Operator::Negate,
            Variant::from(Vector2::new(1.0, -2.0)),
            Variant::nil()
        ),
        (Variant::from(Vector2::new(-1.0, 2.0)), true)
    );
    assert_eq!(
        ev(
            Operator::Negate,
            Variant::from(GString::from("x")),
            Variant::nil()
        ),
        (Variant::nil(), false)
    );
    assert_eq!(
        ev(Operator::Negate, Variant::from(5_i64), Variant::from(1_i64)),
        (Variant::nil(), false)
    );
    // OP_POSITIVE accepts the same set, rejects others.
    assert_eq!(
        ev(Operator::Positive, Variant::from(-5_i64), Variant::nil()),
        (Variant::from(-5_i64), true)
    );
    assert_eq!(
        ev(
            Operator::Positive,
            Variant::from(GString::from("x")),
            Variant::nil()
        ),
        (Variant::nil(), false)
    );
}

// ---------------------------------------------------------------------------
// containment
// ---------------------------------------------------------------------------

#[test]
fn in_checks_arrays_dictionaries_packed_and_string_find() {
    // value in array — registered for every type, semantic ==.
    let mut a = Array::new();
    a.push_back(Variant::from(1_i64));
    a.push_back(Variant::from(GString::from("two")));
    assert_eq!(
        ev(Operator::In, Variant::from(1_i64), Variant::from(a.clone())),
        (Variant::from(true), true)
    );
    assert_eq!(
        ev(Operator::In, Variant::from(9_i64), Variant::from(a.clone())),
        (Variant::from(false), true)
    );
    assert_eq!(
        ev(
            Operator::In,
            Variant::from(GString::from("two")),
            Variant::from(a)
        ),
        (Variant::from(true), true)
    );
    // key in dictionary — registered for every type.
    let mut d = Dictionary::new();
    d.set(Variant::from(GString::from("k")), Variant::from(1_i64));
    assert_eq!(
        ev(
            Operator::In,
            Variant::from(GString::from("k")),
            Variant::from(d.clone())
        ),
        (Variant::from(true), true)
    );
    assert_eq!(
        ev(
            Operator::In,
            Variant::from(GString::from("nope")),
            Variant::from(d)
        ),
        (Variant::from(false), true)
    );
    // packed numeric membership uses the exact upstream operand pairs.
    let p = Variant::from(PackedInt64Array(vec![4_i64, 5, 6]));
    assert_eq!(
        ev(Operator::In, Variant::from(5_i64), p.clone()),
        (Variant::from(true), true)
    );
    assert_eq!(
        ev(Operator::In, Variant::from(7_i64), p),
        (Variant::from(false), true)
    );
    // (VECTOR2I, PACKED_VECTOR2_ARRAY) is NOT registered upstream.
    let pv = Variant::from(core_variant::variant::PackedVector2Array(vec![
        Vector2::new(1.0, 2.0),
    ]));
    assert_eq!(
        ev(Operator::In, Variant::from(Vector2i::new(1, 2)), pv),
        (Variant::nil(), false)
    );
    // `in Object` (property lookup) is deferred with the Object
    // phase — reported invalid, documented.
    assert_eq!(
        ev(
            Operator::In,
            Variant::from(GString::from("prop")),
            Variant::Object(1)
        ),
        (Variant::nil(), false)
    );
}

#[test]
fn unchecked_wrapper_discards_validity() {
    // Unregistered pair: unchecked yields the nil placeholder.
    assert_eq!(
        evaluate_unchecked(Operator::Add, &Variant::from(true), &Variant::from(true)),
        Variant::nil()
    );
    assert_eq!(
        evaluate_unchecked(Operator::Add, &Variant::from(1_i64), &Variant::from(2_i64)),
        Variant::from(3_i64)
    );
}
