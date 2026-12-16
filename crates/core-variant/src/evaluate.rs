//! `Variant::evaluate` — the operator table port
//! (`core/variant/variant_op.cpp` + `variant_op.h` @ `f2547cf`).
//!
//! Every `(op, type_a, type_b)` registration from upstream is
//! mirrored: **unregistered pairs return `(Nil, valid=false)`**,
//! exactly like a null evaluator slot. In particular:
//!
//! - `OP_EQUAL`/`OP_NOT_EQUAL` are only registered for same-type
//!   pairs, the int/float mix, the String/StringName family,
//!   object↔nil, and `X ↔ nil` for every type — a cross-type pair
//!   like `"a" == Vector2()` is *invalid* here, not `false`.
//! - evaluate-`OP_EQUAL` is **not** `PartialEq`: `1 == 1.0` is
//!   `true` through the registered int/float evaluator, while
//!   `Variant::operator==` (`hash_compare`) type-checks first and
//!   returns `false`. Null objects compare equal to `NIL`
//!   (`EqualObjectNil` → validated pointer is null → id 0).
//! - `OP_NOT` is `a == default_of_type` for every registered type
//!   (`is_zero`); `OP_POSITIVE`/`OP_NEGATE` accept only
//!   `{Int, Float, Vector*, Quaternion, Plane, Color}`.
//! - `OP_AND`/`OP_OR`/`OP_XOR` are registered only over
//!   `{NIL, BOOL, INT, FLOAT, OBJECT}` with truthiness coercion
//!   (nil=false, bool itself, int/float≠0, object id≠0). `(nil,
//!   nil)` is registered **only for `OP_OR`** (→ `false`); for
//!   AND/XOR it is an unregistered (invalid) slot.
//! - Failure messages: division → `"Division by zero error"`,
//!   modulo → `"Modulo by zero error"` (both `valid=false`).
//!   Shifts with a negative operand → `"Invalid operands for bit
//!   shifting. Only positive operands are supported."` — upstream
//!   only checks this in `DEBUG_ENABLED` builds; the port applies
//!   it always (deterministic, avoids Rust's shift panics) —
//!   documented deviation.
//! - `OP_LESS` etc. compare only the registered operand pairs
//!   (same-type + int/float); cross-type ordering by type id lives
//!   in `Variant::operator<` (used for nested Array elements
//!   below), not in evaluate — unregistered pairs are invalid.
//! - Integer `/` and `%` use upstream `division_no_overflow`
//!   (`b == -1` → wrapping negation) and `modulo_no_overflow`
//!   (`b == -1` → `0`); shifts use wrapping semantics for
//!   `b >= 64` (x86 hardware behavior of the C++ UB) after the
//!   negative-operand guard.
//! - Float→int casts in `OP_POWER` use Rust's saturating `as`
//!   where the C++ cast is UB (x86 yields `i64::MIN` for
//!   NaN/inf) — documented micro-deviation.
//!
//! Deferred from this slice (returns invalid, documented in the
//! crate docs): `OP_MODULE` string formatting (`String::sprintf`),
//! transform xform multiplications (`OperatorEvaluatorXForm*`),
//! `in Object` property checks (no Object implementation yet).

use core_math::{Vector2, Vector2i, Vector3, Vector3i, Vector4, Vector4i};
use core_string::GString;

use crate::array::Array;
use crate::variant::Variant;

/// Upstream `Variant::Operator` — order mirrors the C++ enum
/// (`variant.h:572` @ `f2547cf`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum Operator {
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Add,
    Subtract,
    Multiply,
    Divide,
    Negate,
    Positive,
    /// Upstream `OP_MODULE` (`%`).
    Modulo,
    Power,
    ShiftLeft,
    ShiftRight,
    BitAnd,
    BitOr,
    BitXor,
    BitNegate,
    And,
    Or,
    Xor,
    Not,
    In,
    /// Upstream `OP_MAX` (25).
    Max,
}

const DIV_ZERO: &str = "Division by zero error";
const MOD_ZERO: &str = "Modulo by zero error";
const SHIFT_MSG: &str = "Invalid operands for bit shifting. Only positive operands are supported.";

fn invalid() -> (Variant, bool) {
    (Variant::Nil, false)
}

fn ok(v: Variant) -> (Variant, bool) {
    (v, true)
}

fn err(msg: &str) -> (Variant, bool) {
    (Variant::String(GString::from(msg)), false)
}

/// Truthiness for the logic-operator operand set
/// (`{NIL, BOOL, INT, FLOAT, OBJECT}` — the only types upstream
/// registers for AND/OR/XOR).
fn truthy(v: &Variant) -> Option<bool> {
    match v {
        Variant::Nil => Some(false),
        Variant::Bool(b) => Some(*b),
        Variant::Int(i) => Some(*i != 0),
        Variant::Float(f) => Some(*f != 0.0),
        Variant::Object(id) => Some(*id != 0),
        _ => None,
    }
}

/// Upstream `Variant::evaluate` — returns `(r_ret, r_valid)`.
#[must_use]
pub fn evaluate(op: Operator, a: &Variant, b: &Variant) -> (Variant, bool) {
    use Operator::*;
    match op {
        Equal => eval_equal(a, b),
        NotEqual => {
            let (v, valid) = eval_equal(a, b);
            if !valid {
                return invalid();
            }
            match v {
                Variant::Bool(b) => ok(Variant::Bool(!b)),
                _ => unreachable!("eval_equal returns Bool when valid"),
            }
        }
        Less => eval_cmp(a, b, |o| o.is_lt()),
        LessEqual => eval_cmp(a, b, |o| !o.is_gt()),
        Greater => eval_cmp(a, b, |o| o.is_gt()),
        GreaterEqual => eval_cmp(a, b, |o| !o.is_lt()),
        Add => eval_add(a, b),
        Subtract => eval_sub(a, b),
        Multiply => eval_mul(a, b),
        Divide => eval_div(a, b),
        Negate => {
            if !matches!(b, Variant::Nil) {
                return invalid();
            }
            eval_unary(a, negate)
        }
        Positive => {
            if !matches!(b, Variant::Nil) {
                return invalid();
            }
            eval_unary(a, positive)
        }
        Modulo => eval_mod(a, b),
        Power => eval_pow(a, b),
        ShiftLeft => eval_shift(a, b, true),
        ShiftRight => eval_shift(a, b, false),
        BitAnd => eval_bit(a, b, |x, y| x & y),
        BitOr => eval_bit(a, b, |x, y| x | y),
        BitXor => eval_bit(a, b, |x, y| x ^ y),
        BitNegate => {
            if !matches!(b, Variant::Nil) {
                return invalid();
            }
            eval_unary(a, |v| match v {
                Variant::Int(i) => Some(Variant::Int(!*i)),
                _ => None,
            })
        }
        And => eval_logic(a, b, false, |x, y| x && y),
        Or => eval_logic(a, b, true, |x, y| x || y),
        Xor => eval_logic(a, b, false, |x, y| x ^ y),
        Not => {
            if !matches!(b, Variant::Nil) {
                return invalid();
            }
            // Registered for every real type with `b = NIL`.
            ok(Variant::Bool(a.is_zero()))
        }
        In => eval_in(a, b),
        Max => invalid(),
    }
}

/// Convenience wrapper: upstream inline `evaluate(op, a, b)` which
/// discards the validity flag.
#[must_use]
pub fn evaluate_unchecked(op: Operator, a: &Variant, b: &Variant) -> Variant {
    evaluate(op, a, b).0
}

// ---------------------------------------------------------------------------
// equality
// ---------------------------------------------------------------------------

fn is_string_family(v: &Variant) -> bool {
    matches!(v, Variant::String(_) | Variant::StringName(_))
}

fn as_gstr(v: &Variant) -> GString {
    match v {
        Variant::String(s) => s.clone(),
        Variant::StringName(s) => s.string().clone(),
        _ => unreachable!("string family checked by caller"),
    }
}

/// Registered `OP_EQUAL` domain: `(nil,nil)`, same-type, int/float
/// mix, String/StringName family (all four combinations), object
/// pairs, and `X ↔ nil` for every other type. Everything else is
/// an unregistered slot (valid=false).
fn eval_equal(a: &Variant, b: &Variant) -> (Variant, bool) {
    match (a, b) {
        (Variant::Nil, Variant::Nil) => ok(Variant::Bool(true)),
        (Variant::Object(x), Variant::Object(y)) => ok(Variant::Bool(x == y)),
        (Variant::Object(x), Variant::Nil) => ok(Variant::Bool(*x == 0)),
        (Variant::Nil, Variant::Object(x)) => ok(Variant::Bool(*x == 0)),
        (Variant::Int(i), Variant::Float(f)) => ok(Variant::Bool(*i as f64 == *f)),
        (Variant::Float(f), Variant::Int(i)) => ok(Variant::Bool(*f == *i as f64)),
        _ if is_string_family(a) && is_string_family(b) => {
            ok(Variant::Bool(as_gstr(a) == as_gstr(b)))
        }
        _ if a.get_type() == b.get_type() => ok(Variant::Bool(a == b)),
        // `X ↔ nil` for every remaining type (`AlwaysFalse`).
        (Variant::Nil, _) | (_, Variant::Nil) => ok(Variant::Bool(false)),
        // Cross-type pairs other than the registered ones.
        _ => invalid(),
    }
}

// ---------------------------------------------------------------------------
// comparisons
// ---------------------------------------------------------------------------

/// Registered `OP_LESS`-family operand pairs: same-type for
/// BOOL/INT/FLOAT/STRING/STRING_NAME/Vector*/RID/Array plus the
/// int/float mix. Everything else is an unregistered slot.
fn cmp_pair(a: &Variant, b: &Variant) -> Option<std::cmp::Ordering> {
    match (a, b) {
        (Variant::Bool(x), Variant::Bool(y)) => Some(x.cmp(y)),
        (Variant::Int(x), Variant::Int(y)) => Some(x.cmp(y)),
        (Variant::Int(x), Variant::Float(y)) => (*x as f64).partial_cmp(y),
        (Variant::Float(x), Variant::Int(y)) => x.partial_cmp(&(*y as f64)),
        (Variant::Float(x), Variant::Float(y)) => x.partial_cmp(y),
        (Variant::String(x), Variant::String(y)) => Some(x.cmp(y)),
        (Variant::StringName(x), Variant::StringName(y)) => Some(x.cmp(y)),
        (Variant::Vector2(x), Variant::Vector2(y)) => Some(lex2f(*x, *y)),
        (Variant::Vector2i(x), Variant::Vector2i(y)) => Some(lex2i(*x, *y)),
        (Variant::Vector3(x), Variant::Vector3(y)) => Some(lex3f(*x, *y)),
        (Variant::Vector3i(x), Variant::Vector3i(y)) => Some(lex3i(*x, *y)),
        (Variant::Vector4(x), Variant::Vector4(y)) => Some(lex4f(*x, *y)),
        (Variant::Vector4i(x), Variant::Vector4i(y)) => Some(lex4i(*x, *y)),
        (Variant::Rid(x), Variant::Rid(y)) => Some(x.cmp(y)),
        (Variant::Array(x), Variant::Array(y)) => Some(array_cmp(x, y)),
        _ => None,
    }
}

/// Godot `Vector2::operator<`: first differing component decides.
fn lex2f(a: Vector2, b: Vector2) -> std::cmp::Ordering {
    lex_few(&[a.x, a.y], &[b.x, b.y])
}

/// Lexicographic float-vector compare matching the nested ternary
/// in Godot's `operator<`: stop at the first component that
/// differs, `x < y` decides; a NaN component makes both directions
/// false → `Equal`.
fn lex_few(a: &[f32], b: &[f32]) -> std::cmp::Ordering {
    for (x, y) in a.iter().zip(b) {
        if x != y {
            if *x < *y {
                return std::cmp::Ordering::Less;
            }
            if *y < *x {
                return std::cmp::Ordering::Greater;
            }
            return std::cmp::Ordering::Equal;
        }
    }
    std::cmp::Ordering::Equal
}

fn lex3f(a: Vector3, b: Vector3) -> std::cmp::Ordering {
    lex_few(&[a.x, a.y, a.z], &[b.x, b.y, b.z])
}

fn lex4f(a: Vector4, b: Vector4) -> std::cmp::Ordering {
    lex_few(&[a.x, a.y, a.z, a.w], &[b.x, b.y, b.z, b.w])
}

fn lex2i(a: Vector2i, b: Vector2i) -> std::cmp::Ordering {
    (a.x, a.y).cmp(&(b.x, b.y))
}

fn lex3i(a: Vector3i, b: Vector3i) -> std::cmp::Ordering {
    (a.x, a.y, a.z).cmp(&(b.x, b.y, b.z))
}

fn lex4i(a: Vector4i, b: Vector4i) -> std::cmp::Ordering {
    (a.x, a.y, a.z, a.w).cmp(&(b.x, b.y, b.z, b.w))
}

/// `Variant::operator<` (used for nested Array elements): type id
/// decides first; same type falls back to the value comparison,
/// treating same-type unordered payloads (Dictionary, …) as equal
/// (documented approximation for exotic elements).
fn variant_ord(x: &Variant, y: &Variant) -> std::cmp::Ordering {
    let ta = x.get_type() as usize;
    let tb = y.get_type() as usize;
    if ta != tb {
        return ta.cmp(&tb);
    }
    cmp_pair(x, y).unwrap_or(std::cmp::Ordering::Equal)
}

/// Upstream `Array::operator<` — lexicographic element compare
/// (each element via `Variant::operator<`), shorter prefix sorts
/// first.
fn array_cmp(x: &Array, y: &Array) -> std::cmp::Ordering {
    let n = x.size().min(y.size());
    for i in 0..n {
        let xi = x.get(i).unwrap_or(Variant::Nil);
        let yi = y.get(i).unwrap_or(Variant::Nil);
        let ord = variant_ord(&xi, &yi);
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
    }
    x.size().cmp(&y.size())
}

fn eval_cmp(
    a: &Variant,
    b: &Variant,
    pick: impl Fn(std::cmp::Ordering) -> bool,
) -> (Variant, bool) {
    match cmp_pair(a, b) {
        None => invalid(),
        Some(ord) => ok(Variant::Bool(pick(ord))),
    }
}

// ---------------------------------------------------------------------------
// arithmetic
// ---------------------------------------------------------------------------

fn as_f(v: &Variant) -> Option<f64> {
    match v {
        Variant::Int(i) => Some(*i as f64),
        Variant::Float(f) => Some(*f),
        _ => None,
    }
}

fn gstr_cat(a: &GString, b: &GString) -> GString {
    GString::from(format!("{a}{b}").as_str())
}

/// Clone `x` and append `y` (the upstream CoW-copy-then-append).
fn join_vec<T: Clone>(x: &[T], y: &[T]) -> Vec<T> {
    let mut v = x.to_vec();
    v.extend_from_slice(y);
    v
}

fn eval_add(a: &Variant, b: &Variant) -> (Variant, bool) {
    use crate::variant::{
        PackedByteArray as PB, PackedColorArray as PC, PackedFloat32Array as PF32,
        PackedFloat64Array as PF64, PackedInt32Array as PI32, PackedInt64Array as PI64,
        PackedStringArray as PS, PackedVector2Array as PV2, PackedVector3Array as PV3,
        PackedVector4Array as PV4,
    };
    use Variant::*;
    match (a, b) {
        (Int(x), Int(y)) => ok(Int(x.wrapping_add(*y))),
        (Int(_), Float(_)) | (Float(_), Int(_)) | (Float(_), Float(_)) => {
            ok(Float(as_f(a).unwrap() + as_f(b).unwrap()))
        }
        (String(_), String(_))
        | (String(_), StringName(_))
        | (StringName(_), String(_))
        | (StringName(_), StringName(_)) => ok(String(gstr_cat(&as_gstr(a), &as_gstr(b)))),
        (Vector2(x), Vector2(y)) => ok(Vector2(*x + *y)),
        (Vector2i(x), Vector2i(y)) => ok(Vector2i(*x + *y)),
        (Vector3(x), Vector3(y)) => ok(Vector3(*x + *y)),
        (Vector3i(x), Vector3i(y)) => ok(Vector3i(*x + *y)),
        (Vector4(x), Vector4(y)) => ok(Vector4(*x + *y)),
        (Vector4i(x), Vector4i(y)) => ok(Vector4i(*x + *y)),
        (Quaternion(x), Quaternion(y)) => ok(Quaternion(*x + *y)),
        (Color(x), Color(y)) => ok(Color(*x + *y)),
        (Array(x), Array(y)) => {
            // Upstream copies the left array (CoW detaches) then
            // appends the right. `Array` shares storage via `Rc`,
            // so cloning the handle would mutate the operand —
            // build a fresh buffer instead.
            let mut out = crate::array::Array::new();
            for i in 0..x.size() {
                if let Some(v) = x.get(i) {
                    out.push_back(v);
                }
            }
            for i in 0..y.size() {
                if let Some(v) = y.get(i) {
                    out.push_back(v);
                }
            }
            ok(Array(out))
        }
        (PackedByteArray(x), PackedByteArray(y)) => {
            ok(Variant::PackedByteArray(PB(join_vec(&x.0, &y.0))))
        }
        (PackedInt32Array(x), PackedInt32Array(y)) => {
            ok(Variant::PackedInt32Array(PI32(join_vec(&x.0, &y.0))))
        }
        (PackedInt64Array(x), PackedInt64Array(y)) => {
            ok(Variant::PackedInt64Array(PI64(join_vec(&x.0, &y.0))))
        }
        (PackedFloat32Array(x), PackedFloat32Array(y)) => {
            ok(Variant::PackedFloat32Array(PF32(join_vec(&x.0, &y.0))))
        }
        (PackedFloat64Array(x), PackedFloat64Array(y)) => {
            ok(Variant::PackedFloat64Array(PF64(join_vec(&x.0, &y.0))))
        }
        (PackedStringArray(x), PackedStringArray(y)) => {
            ok(Variant::PackedStringArray(PS(join_vec(&x.0, &y.0))))
        }
        (PackedVector2Array(x), PackedVector2Array(y)) => {
            ok(Variant::PackedVector2Array(PV2(join_vec(&x.0, &y.0))))
        }
        (PackedVector3Array(x), PackedVector3Array(y)) => {
            ok(Variant::PackedVector3Array(PV3(join_vec(&x.0, &y.0))))
        }
        (PackedColorArray(x), PackedColorArray(y)) => {
            ok(Variant::PackedColorArray(PC(join_vec(&x.0, &y.0))))
        }
        (PackedVector4Array(x), PackedVector4Array(y)) => {
            ok(Variant::PackedVector4Array(PV4(join_vec(&x.0, &y.0))))
        }
        _ => invalid(),
    }
}

fn eval_sub(a: &Variant, b: &Variant) -> (Variant, bool) {
    use Variant::*;
    match (a, b) {
        (Int(x), Int(y)) => ok(Int(x.wrapping_sub(*y))),
        (Int(_), Float(_)) | (Float(_), Int(_)) | (Float(_), Float(_)) => {
            ok(Float(as_f(a).unwrap() - as_f(b).unwrap()))
        }
        (Vector2(x), Vector2(y)) => ok(Vector2(*x - *y)),
        (Vector2i(x), Vector2i(y)) => ok(Vector2i(*x - *y)),
        (Vector3(x), Vector3(y)) => ok(Vector3(*x - *y)),
        (Vector3i(x), Vector3i(y)) => ok(Vector3i(*x - *y)),
        (Vector4(x), Vector4(y)) => ok(Vector4(*x - *y)),
        (Vector4i(x), Vector4i(y)) => ok(Vector4i(*x - *y)),
        (Quaternion(x), Quaternion(y)) => ok(Quaternion(*x - *y)),
        (Color(x), Color(y)) => ok(Color(*x - *y)),
        _ => invalid(),
    }
}

fn eval_mul(a: &Variant, b: &Variant) -> (Variant, bool) {
    use Variant::*;
    match (a, b) {
        (Int(x), Int(y)) => ok(Int(x.wrapping_mul(*y))),
        (Int(_), Float(_)) | (Float(_), Int(_)) | (Float(_), Float(_)) => {
            ok(Float(as_f(a).unwrap() * as_f(b).unwrap()))
        }
        // int × vector (both orders).
        (Int(i), Vector2(v)) => ok(Vector2(*v * (*i as f32))),
        (Vector2(v), Int(i)) => ok(Vector2(*v * (*i as f32))),
        (Int(i), Vector2i(v)) => ok(Vector2i(*v * (*i as i32))),
        (Vector2i(v), Int(i)) => ok(Vector2i(*v * (*i as i32))),
        (Int(i), Vector3(v)) => ok(Vector3(*v * (*i as f32))),
        (Vector3(v), Int(i)) => ok(Vector3(*v * (*i as f32))),
        (Int(i), Vector3i(v)) => ok(Vector3i(*v * (*i as i32))),
        (Vector3i(v), Int(i)) => ok(Vector3i(*v * (*i as i32))),
        (Int(i), Vector4(v)) => ok(Vector4(*v * (*i as f32))),
        (Vector4(v), Int(i)) => ok(Vector4(*v * (*i as f32))),
        (Int(i), Vector4i(v)) => ok(Vector4i(*v * (*i as i32))),
        (Vector4i(v), Int(i)) => ok(Vector4i(*v * (*i as i32))),
        // float × vector (both orders); int-vector × float widens
        // to the float vector (Vector2i * double → Vector2).
        (Float(f), Vector2(v)) => ok(Vector2(*v * (*f as f32))),
        (Vector2(v), Float(f)) => ok(Vector2(*v * (*f as f32))),
        (Float(f), Vector2i(v)) => ok(Vector2(core_math::Vector2::from(*v) * (*f as f32))),
        (Vector2i(v), Float(f)) => ok(Vector2(core_math::Vector2::from(*v) * (*f as f32))),
        (Float(f), Vector3(v)) => ok(Vector3(*v * (*f as f32))),
        (Vector3(v), Float(f)) => ok(Vector3(*v * (*f as f32))),
        (Float(f), Vector3i(v)) => ok(Vector3(core_math::Vector3::from(*v) * (*f as f32))),
        (Vector3i(v), Float(f)) => ok(Vector3(core_math::Vector3::from(*v) * (*f as f32))),
        (Float(f), Vector4(v)) => ok(Vector4(*v * (*f as f32))),
        (Vector4(v), Float(f)) => ok(Vector4(*v * (*f as f32))),
        (Float(f), Vector4i(v)) => ok(Vector4(core_math::Vector4::from(*v) * (*f as f32))),
        (Vector4i(v), Float(f)) => ok(Vector4(core_math::Vector4::from(*v) * (*f as f32))),
        // componentwise vector × vector (same type).
        (Vector2(x), Vector2(y)) => ok(Vector2(*x * *y)),
        (Vector2i(x), Vector2i(y)) => ok(Vector2i(*x * *y)),
        (Vector3(x), Vector3(y)) => ok(Vector3(core_math::Vector3::new(
            x.x * y.x,
            x.y * y.y,
            x.z * y.z,
        ))),
        (Vector3i(x), Vector3i(y)) => ok(Vector3i(core_math::Vector3i::new(
            x.x * y.x,
            x.y * y.y,
            x.z * y.z,
        ))),
        (Vector4(x), Vector4(y)) => ok(Vector4(core_math::Vector4::new(
            x.x * y.x,
            x.y * y.y,
            x.z * y.z,
            x.w * y.w,
        ))),
        (Vector4i(x), Vector4i(y)) => ok(Vector4i(core_math::Vector4i::new(
            x.x * y.x,
            x.y * y.y,
            x.z * y.z,
            x.w * y.w,
        ))),
        // quaternion (both scalar orders + composition).
        (Quaternion(x), Quaternion(y)) => ok(Quaternion(*x * *y)),
        (Quaternion(v), Int(i)) => ok(Quaternion(*v * (*i as f32))),
        (Int(i), Quaternion(v)) => ok(Quaternion(*v * (*i as f32))),
        (Quaternion(v), Float(f)) => ok(Quaternion(*v * (*f as f32))),
        (Float(f), Quaternion(v)) => ok(Quaternion(*v * (*f as f32))),
        // color.
        (Color(x), Color(y)) => ok(Color(*x * *y)),
        (Color(v), Int(i)) => ok(Color(*v * (*i as f32))),
        (Int(i), Color(v)) => ok(Color(*v * (*i as f32))),
        (Color(v), Float(f)) => ok(Color(*v * (*f as f32))),
        (Float(f), Color(v)) => ok(Color(*v * (*f as f32))),
        // transforms / basis / projection (composition + scale;
        // scalar is always the RIGHT operand upstream).
        (Transform2D(x), Transform2D(y)) => ok(Transform2D(*x * *y)),
        (Transform2D(v), Int(i)) => ok(Transform2D(*v * (*i as f32))),
        (Transform2D(v), Float(f)) => ok(Transform2D(*v * (*f as f32))),
        (Transform3D(x), Transform3D(y)) => ok(Transform3D(*x * *y)),
        (Transform3D(v), Int(i)) => ok(Transform3D(*v * (*i as f32))),
        (Transform3D(v), Float(f)) => ok(Transform3D(*v * (*f as f32))),
        (Basis(x), Basis(y)) => ok(Basis(*x * *y)),
        (Basis(v), Int(i)) => ok(Basis(*v * (*i as f32))),
        (Basis(v), Float(f)) => ok(Basis(*v * (*f as f32))),
        (Projection(x), Projection(y)) => ok(Projection(*x * *y)),
        // XForm products (Transform × Vector/Rect2/packed and the
        // inverse orders) need the transform phases — deferred.
        _ => invalid(),
    }
}

/// Upstream vector `operator/` = per-component
/// `Math::division_no_overflow` (`b == -1` → wrapping negation, so
/// `i32::MIN / -1` cannot panic). Callers zero-guard first.
fn div_nip<const N: usize>(v: [i32; N], b: [i32; N]) -> [i32; N] {
    std::array::from_fn(|k| {
        if b[k] == -1 {
            v[k].wrapping_neg()
        } else {
            v[k] / b[k]
        }
    })
}

/// Upstream vector `operator%` = per-component
/// `Math::modulo_no_overflow` (`b == -1` → 0). Callers zero-guard
/// first.
fn rem_nip<const N: usize>(v: [i32; N], b: [i32; N]) -> [i32; N] {
    std::array::from_fn(|k| if b[k] == -1 { 0 } else { v[k] % b[k] })
}

fn eval_div(a: &Variant, b: &Variant) -> (Variant, bool) {
    use Variant::*;
    match (a, b) {
        (Int(x), Int(y)) => {
            if *y == 0 {
                return err(DIV_ZERO);
            }
            // Upstream `Math::division_no_overflow`: `b == -1` →
            // two's-complement negation (no UB on `MIN / -1`),
            // otherwise truncating division.
            let r = if *y == -1 { x.wrapping_neg() } else { x / y };
            ok(Int(r))
        }
        (Int(_), Float(_)) | (Float(_), Int(_)) | (Float(_), Float(_)) => {
            ok(Float(as_f(a).unwrap() / as_f(b).unwrap()))
        }
        (Vector2(x), Vector2(y)) => ok(Vector2(*x / *y)),
        (Vector2(x), Float(f)) => ok(Vector2(*x / (*f as f32))),
        (Vector2(x), Int(i)) => ok(Vector2(*x / (*i as f32))),
        (Vector2i(x), Vector2i(y)) => {
            if y.x == 0 || y.y == 0 {
                return err(DIV_ZERO);
            }
            let d = div_nip([x.x, x.y], [y.x, y.y]);
            ok(Vector2i(core_math::Vector2i::new(d[0], d[1])))
        }
        (Vector2i(x), Float(f)) => {
            if *f == 0.0 {
                return err(DIV_ZERO);
            }
            ok(Vector2(core_math::Vector2::from(*x) / (*f as f32)))
        }
        (Vector2i(x), Int(i)) => {
            // DivNZ guards the int64 payload, then `operator/`
            // takes an `int32_t` (C++ narrowing). A payload that
            // narrows to 0 would be C++ UB upstream — reported as
            // division-by-zero instead (documented).
            if *i as i32 == 0 {
                return err(DIV_ZERO);
            }
            let s = *i as i32;
            let d = div_nip([x.x, x.y], [s, s]);
            ok(Vector2i(core_math::Vector2i::new(d[0], d[1])))
        }
        (Vector3(x), Vector3(y)) => ok(Vector3(core_math::Vector3::new(
            x.x / y.x,
            x.y / y.y,
            x.z / y.z,
        ))),
        (Vector3(x), Float(f)) => ok(Vector3(*x / (*f as f32))),
        (Vector3(x), Int(i)) => ok(Vector3(*x / (*i as f32))),
        (Vector3i(x), Vector3i(y)) => {
            if y.x == 0 || y.y == 0 || y.z == 0 {
                return err(DIV_ZERO);
            }
            let d = div_nip([x.x, x.y, x.z], [y.x, y.y, y.z]);
            ok(Vector3i(core_math::Vector3i::new(d[0], d[1], d[2])))
        }
        (Vector3i(x), Float(f)) => {
            if *f == 0.0 {
                return err(DIV_ZERO);
            }
            ok(Vector3(core_math::Vector3::from(*x) / (*f as f32)))
        }
        (Vector3i(x), Int(i)) => {
            if *i as i32 == 0 {
                return err(DIV_ZERO);
            }
            let s = *i as i32;
            let d = div_nip([x.x, x.y, x.z], [s, s, s]);
            ok(Vector3i(core_math::Vector3i::new(d[0], d[1], d[2])))
        }
        (Vector4(x), Vector4(y)) => ok(Vector4(core_math::Vector4::new(
            x.x / y.x,
            x.y / y.y,
            x.z / y.z,
            x.w / y.w,
        ))),
        (Vector4(x), Float(f)) => ok(Vector4(*x / (*f as f32))),
        (Vector4(x), Int(i)) => ok(Vector4(*x / (*i as f32))),
        (Vector4i(x), Vector4i(y)) => {
            if y.x == 0 || y.y == 0 || y.z == 0 || y.w == 0 {
                return err(DIV_ZERO);
            }
            let d = div_nip([x.x, x.y, x.z, x.w], [y.x, y.y, y.z, y.w]);
            ok(Vector4i(core_math::Vector4i::new(d[0], d[1], d[2], d[3])))
        }
        (Vector4i(x), Float(f)) => {
            if *f == 0.0 {
                return err(DIV_ZERO);
            }
            ok(Vector4(core_math::Vector4::from(*x) / (*f as f32)))
        }
        (Vector4i(x), Int(i)) => {
            if *i as i32 == 0 {
                return err(DIV_ZERO);
            }
            let s = *i as i32;
            let d = div_nip([x.x, x.y, x.z, x.w], [s, s, s, s]);
            ok(Vector4i(core_math::Vector4i::new(d[0], d[1], d[2], d[3])))
        }
        // Scalar here is always the RIGHT operand upstream.
        (Transform2D(v), Int(i)) => ok(Transform2D(*v / (*i as f32))),
        (Transform2D(v), Float(f)) => ok(Transform2D(*v / (*f as f32))),
        (Transform3D(v), Int(i)) => ok(Transform3D(*v / (*i as f32))),
        (Transform3D(v), Float(f)) => ok(Transform3D(*v / (*f as f32))),
        (Basis(v), Int(i)) => ok(Basis(*v / (*i as f32))),
        (Basis(v), Float(f)) => ok(Basis(*v / (*f as f32))),
        (Quaternion(v), Float(f)) => ok(Quaternion(*v / (*f as f32))),
        (Quaternion(v), Int(i)) => ok(Quaternion(*v / (*i as f32))),
        (Color(x), Color(y)) => ok(Color(*x / *y)),
        (Color(x), Float(f)) => ok(Color(*x / (*f as f32))),
        (Color(x), Int(i)) => ok(Color(*x / (*i as f32))),
        _ => invalid(),
    }
}

fn eval_mod(a: &Variant, b: &Variant) -> (Variant, bool) {
    use Variant::*;
    match (a, b) {
        (Int(x), Int(y)) => {
            if *y == 0 {
                return err(MOD_ZERO);
            }
            // Upstream `Math::modulo_no_overflow`: `b == -1` → 0.
            let r = if *y == -1 { 0 } else { x % y };
            ok(Int(r))
        }
        (Vector2i(x), Vector2i(y)) => {
            if y.x == 0 || y.y == 0 {
                return err(MOD_ZERO);
            }
            let d = rem_nip([x.x, x.y], [y.x, y.y]);
            ok(Vector2i(core_math::Vector2i::new(d[0], d[1])))
        }
        (Vector2i(x), Int(i)) => {
            if *i as i32 == 0 {
                return err(MOD_ZERO);
            }
            let s = *i as i32;
            let d = rem_nip([x.x, x.y], [s, s]);
            ok(Vector2i(core_math::Vector2i::new(d[0], d[1])))
        }
        (Vector3i(x), Vector3i(y)) => {
            if y.x == 0 || y.y == 0 || y.z == 0 {
                return err(MOD_ZERO);
            }
            let d = rem_nip([x.x, x.y, x.z], [y.x, y.y, y.z]);
            ok(Vector3i(core_math::Vector3i::new(d[0], d[1], d[2])))
        }
        (Vector3i(x), Int(i)) => {
            if *i as i32 == 0 {
                return err(MOD_ZERO);
            }
            let s = *i as i32;
            let d = rem_nip([x.x, x.y, x.z], [s, s, s]);
            ok(Vector3i(core_math::Vector3i::new(d[0], d[1], d[2])))
        }
        (Vector4i(x), Vector4i(y)) => {
            if y.x == 0 || y.y == 0 || y.z == 0 || y.w == 0 {
                return err(MOD_ZERO);
            }
            let d = rem_nip([x.x, x.y, x.z, x.w], [y.x, y.y, y.z, y.w]);
            ok(Vector4i(core_math::Vector4i::new(d[0], d[1], d[2], d[3])))
        }
        (Vector4i(x), Int(i)) => {
            if *i as i32 == 0 {
                return err(MOD_ZERO);
            }
            let s = *i as i32;
            let d = rem_nip([x.x, x.y, x.z, x.w], [s, s, s, s]);
            ok(Vector4i(core_math::Vector4i::new(d[0], d[1], d[2], d[3])))
        }
        // String formatting (`"%.2f" % x`) needs String::sprintf —
        // deferred with the string-extras phase (documented).
        _ => invalid(),
    }
}

fn eval_pow(a: &Variant, b: &Variant) -> (Variant, bool) {
    // Upstream: `R(Math::pow((double)a, (double)b))` — int results
    // truncate the double. Rust's `as` saturates where the C++
    // float→int cast is UB (x86 yields `i64::MIN` for NaN/inf) —
    // documented micro-deviation in the module docs.
    match (a, b) {
        (Variant::Int(x), Variant::Int(y)) => ok(Variant::Int((*x as f64).powf(*y as f64) as i64)),
        (Variant::Int(_), Variant::Float(_))
        | (Variant::Float(_), Variant::Int(_))
        | (Variant::Float(_), Variant::Float(_)) => {
            let p = as_f(a).unwrap().powf(as_f(b).unwrap());
            ok(Variant::Float(p))
        }
        _ => invalid(),
    }
}

fn eval_shift(a: &Variant, b: &Variant, left: bool) -> (Variant, bool) {
    let (x, y) = match (a, b) {
        (Variant::Int(x), Variant::Int(y)) => (*x, *y),
        _ => return invalid(),
    };
    // Upstream DEBUG_ENABLED guard, applied unconditionally here.
    if y < 0 || x < 0 {
        return err(SHIFT_MSG);
    }
    let sh = y as u32;
    let r = if left {
        // C++ UB for shift >= 64; x86 masks the count to 6 bits —
        // `wrapping_shl` reproduces that hardware behavior.
        x.wrapping_shl(sh)
    } else {
        // Upstream guards `a < 0`, so `a >= 0`: arithmetic and
        // logical shifts coincide here.
        x.wrapping_shr(sh)
    };
    ok(Variant::Int(r))
}

fn eval_bit(a: &Variant, b: &Variant, f: impl Fn(i64, i64) -> i64) -> (Variant, bool) {
    match (a, b) {
        (Variant::Int(x), Variant::Int(y)) => ok(Variant::Int(f(*x, *y))),
        _ => invalid(),
    }
}

// ---------------------------------------------------------------------------
// unary
// ---------------------------------------------------------------------------

fn eval_unary(a: &Variant, f: impl Fn(&Variant) -> Option<Variant>) -> (Variant, bool) {
    match f(a) {
        Some(v) => ok(v),
        None => invalid(),
    }
}

fn negate(v: &Variant) -> Option<Variant> {
    use Variant::*;
    match v {
        Int(i) => Some(Int(i.wrapping_neg())),
        Float(f) => Some(Float(-*f)),
        Vector2(x) => Some(Vector2(-*x)),
        Vector2i(x) => Some(Vector2i(-*x)),
        Vector3(x) => Some(Vector3(-*x)),
        Vector3i(x) => Some(Vector3i(-*x)),
        Vector4(x) => Some(Vector4(-*x)),
        Vector4i(x) => Some(Vector4i(-*x)),
        Quaternion(x) => Some(Quaternion(-*x)),
        Plane(p) => Some(Plane(core_math::Plane::new(-p.normal, -p.d))),
        Color(c) => Some(Color(-*c)),
        _ => None,
    }
}

/// `OP_POSITIVE` accepts the same type set as `OP_NEGATE`
/// (`OperatorEvaluatorPos` registrations).
fn positive(v: &Variant) -> Option<Variant> {
    use Variant::*;
    match v {
        Int(_) | Float(_) | Vector2(_) | Vector2i(_) | Vector3(_) | Vector3i(_) | Vector4(_)
        | Vector4i(_) | Quaternion(_) | Plane(_) | Color(_) => Some(v.clone()),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// logic
// ---------------------------------------------------------------------------

fn eval_logic(
    a: &Variant,
    b: &Variant,
    nil_nil_valid: bool,
    f: impl Fn(bool, bool) -> bool,
) -> (Variant, bool) {
    // `(nil, nil)` is registered only for `OP_OR` (AlwaysFalse);
    // AND/XOR have no `(nil, nil)` slot → invalid.
    if matches!(a, Variant::Nil) && matches!(b, Variant::Nil) {
        return if nil_nil_valid {
            ok(Variant::Bool(f(false, false)))
        } else {
            invalid()
        };
    }
    match (truthy(a), truthy(b)) {
        (Some(x), Some(y)) => ok(Variant::Bool(f(x, y))),
        _ => invalid(),
    }
}

// ---------------------------------------------------------------------------
// containment (`in`)
// ---------------------------------------------------------------------------

fn eval_in(a: &Variant, b: &Variant) -> (Variant, bool) {
    use Variant::*;
    match (a, b) {
        // substring / substring-name: `b.find(a) != -1`.
        (String(_), String(_))
        | (String(_), StringName(_))
        | (StringName(_), String(_))
        | (StringName(_), StringName(_)) => ok(Bool(as_gstr(b).contains(&as_gstr(a)))),
        // `key in dictionary` — registered for every type.
        (_, Dictionary(d)) => ok(Bool(d.has(a))),
        // `value in array` — registered for every type (semantic
        // Variant find).
        (_, Array(arr)) => {
            let mut found = false;
            for i in 0..arr.size() {
                if arr.get(i).as_ref() == Some(a) {
                    found = true;
                    break;
                }
            }
            ok(Bool(found))
        }
        // numeric membership in packed arrays (exact upstream
        // operand pairs — e.g. Vector2i is NOT registered for
        // PackedVector2Array).
        (Int(i), PackedByteArray(p)) => ok(Bool(p.0.contains(&(*i as u8)))),
        (Float(f), PackedByteArray(p)) => ok(Bool(p.0.contains(&(*f as u8)))),
        (Int(i), PackedInt32Array(p)) => ok(Bool(p.0.contains(&(*i as i32)))),
        (Float(f), PackedInt32Array(p)) => ok(Bool(p.0.contains(&(*f as i32)))),
        (Int(i), PackedInt64Array(p)) => ok(Bool(p.0.contains(i))),
        (Float(f), PackedInt64Array(p)) => ok(Bool(p.0.contains(&(*f as i64)))),
        (Int(i), PackedFloat32Array(p)) => ok(Bool(p.0.contains(&(*i as f32)))),
        (Float(f), PackedFloat32Array(p)) => ok(Bool(p.0.contains(&(*f as f32)))),
        (Int(i), PackedFloat64Array(p)) => ok(Bool(p.0.contains(&(*i as f64)))),
        (Float(f), PackedFloat64Array(p)) => ok(Bool(p.0.contains(f))),
        (String(_), PackedStringArray(p)) => ok(Bool(p.0.iter().any(|s| *s == as_gstr(a)))),
        (StringName(_), PackedStringArray(p)) => ok(Bool(p.0.iter().any(|s| *s == as_gstr(a)))),
        (Vector2(v), PackedVector2Array(p)) => ok(Bool(p.0.contains(v))),
        (Vector3(v), PackedVector3Array(p)) => ok(Bool(p.0.contains(v))),
        (Color(v), PackedColorArray(p)) => ok(Bool(p.0.contains(v))),
        (Vector4(v), PackedVector4Array(p)) => ok(Bool(p.0.contains(v))),
        // `property in object` needs the Object phase (deferred).
        (String(_), Object(_)) | (StringName(_), Object(_)) => invalid(),
        _ => invalid(),
    }
}
