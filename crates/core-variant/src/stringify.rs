//! `Variant::stringify` + `Display` — the `operator String`
//! surface (`variant.cpp` @ `f2547cf` + `String::num`/
//! `String::num_real` from `ustring.cpp`).
//!
//! Number formatting mirrors upstream exactly: `num` is `%.Nlf`
//! with the nan/inf preamble and the **trailing-zero strip**
//! (keeping one zero after the period), `num_real` shortcuts
//! integral values through `itos` (+ `.0` when `trailing`), and
//! the decimal budget starts at 14 (double) / 6 (single-precision
//! `real_t` components) minus `floor(log10(abs))` for magnitudes
//! over 10 — clamped to `MAX_DECIMALS = 32`.
//!
//! Documented deviations: `Object` stringifies as
//! `<Object#null>`/`<Object#id>` (upstream calls the live
//! `Object::to_string()`, deferred with the Object phase) and
//! `Callable`/`Signal` as id placeholders (upstream formats
//! object+method / name+object pairs). Float rendering shares
//! Rust's and glibc's round-half-to-even decimal rounding; libm
//! `log10` ULP differences could in principle shift a decimal
//! budget at exact powers of ten, but those inputs are integral
//! and take the `itos` path first (documented "text fmt
//! exactness" matrix risk). Rust's frames are larger than C++'s:
//! stringifying structures near `MAX_RECURSION_DEPTH` needs stack
//! headroom (the guard itself still terminates cycles — the test
//! spawns a 64 MiB thread for the 1024-deep walk).

use std::fmt;

use crate::array::Array;
use crate::dictionary::Dictionary;
use crate::variant::Variant;

/// Upstream `MAX_RECURSION` guard for nested containers in
/// `stringify` (same 1024 as `MAX_RECURSION_DEPTH`).
const MAX_RECURSION: i32 = 1024;

/// Upstream `MAX_DECIMALS` (`ustring.cpp`).
const MAX_DECIMALS: i32 = 32;

/// Upstream `String::num(p_num, p_decimals)`: `%.Nlf` with the
/// nan/inf branches, the automatic decimal adjustment for
/// `p_decimals < 0`, the `MAX_DECIMALS` clamp, and the
/// trailing-zero strip (one zero survives after the period).
fn num(value: f64, decimals: i32) -> String {
    if value.is_nan() {
        return "nan".to_string();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-inf" } else { "inf" }.to_string();
    }
    let mut decimals = decimals;
    if decimals < 0 {
        decimals = 14;
        let abs = value.abs();
        if abs > 10.0 {
            decimals -= abs.log10().floor() as i32;
        }
    }
    if decimals > MAX_DECIMALS {
        decimals = MAX_DECIMALS;
    }
    let mut out = format!("{:.*}", decimals as usize, value);
    strip_trailing_zeros(&mut out);
    out
}

/// Upstream's "Destroy trailing zeroes, except one after period"
/// pass over the `snprintf` buffer.
fn strip_trailing_zeros(s: &mut String) {
    if !s.contains('.') {
        return;
    }
    // `format!` output is pure ASCII; the walk only ever pops the
    // final byte, so byte indices track `String` length exactly.
    let mut z = s.len() - 1;
    while z > 0 {
        match s.as_bytes()[z] {
            b'0' => {
                s.pop();
            }
            b'.' => {
                // Keep exactly one zero after the period.
                s.push('0');
                break;
            }
            _ => break,
        }
        z -= 1;
    }
}

/// Upstream `String::num_real(double, p_trailing)` (the `Variant`
/// FLOAT payload is always a double).
fn num_real_f64(value: f64, trailing: bool) -> String {
    if value.is_nan() || value.is_infinite() {
        return num(value, 0);
    }
    // Integral values print through itos (the C++ cast truncates
    // toward zero; Rust's saturating `as` only diverges for
    // |x| >= 2^63, which upstream leaves as UB — documented).
    let int = value as i64;
    if (int as f64) == value {
        let mut s = int.to_string();
        if trailing {
            s.push_str(".0");
        }
        return s;
    }
    let mut decimals = 14;
    let abs = value.abs();
    if abs > 10.0 {
        decimals -= abs.log10().floor() as i32;
    }
    num(value, decimals)
}

/// Upstream `String::num_real(float, p_trailing)` — the overload
/// selected for `real_t` (single precision) vector components:
/// decimal budget starts at 6, not 14.
fn num_real_f32(value: f32, trailing: bool) -> String {
    let value = f64::from(value);
    if value.is_nan() || value.is_infinite() {
        return num(value, 0);
    }
    let int = value as i64;
    if (int as f32) as f64 == value {
        let mut s = int.to_string();
        if trailing {
            s.push_str(".0");
        }
        return s;
    }
    let mut decimals = 6;
    let abs = value.abs();
    if abs > 10.0 {
        decimals -= abs.log10().floor() as i32;
    }
    num(value, decimals)
}

/// Upstream `String::c_escape()` (single-pass, same result as the
/// upstream sequential `replace` chain).
pub(crate) fn c_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\u{7}' => out.push_str("\\a"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{b}' => out.push_str("\\v"),
            '\'' => out.push_str("\\'"),
            '"' => out.push_str("\\\""),
            _ => out.push(c),
        }
    }
    out
}

/// Upstream `stringify_variant_clean`: stringify, then wrap
/// string-likes in quotes (`&` for StringName, `^` for NodePath)
/// so nested containers stay unambiguous.
pub(crate) fn stringify_variant_clean(v: &Variant, recursion_count: i32) -> String {
    let s = v.stringify_at(recursion_count);
    match v {
        Variant::String(_) => format!("\"{}\"", c_escape(&s)),
        Variant::StringName(_) => format!("&\"{}\"", c_escape(&s)),
        Variant::NodePath(_) => format!("^\"{}\"", c_escape(&s)),
        _ => s,
    }
}

/// `[a, b, c]` over `stringify_variant_clean` (upstream
/// `stringify_vector`).
fn stringify_vector(elements: &[Variant], recursion_count: i32) -> String {
    let mut out = String::from("[");
    for (i, e) in elements.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&stringify_variant_clean(e, recursion_count));
    }
    out.push(']');
    out
}

impl Variant {
    /// Upstream `Variant::operator String()` → `stringify(0)`.
    #[must_use]
    pub fn stringify(&self) -> String {
        self.stringify_at(0)
    }

    /// Upstream `Variant::stringify(p_recursion_count)` — the
    /// per-type display chains (see the module docs for the
    /// deviation notes).
    #[must_use]
    pub fn stringify_at(&self, recursion_count: i32) -> String {
        match self {
            Variant::Nil => "<null>".to_string(),
            Variant::Bool(b) => b.to_string(),
            Variant::Int(i) => i.to_string(),
            Variant::Float(f) => num_real_f64(*f, true),
            Variant::String(s) => s.to_string(),
            Variant::Vector2(v) => {
                format!("({}, {})", num_real_f32(v.x, true), num_real_f32(v.y, true))
            }
            Variant::Vector2i(v) => format!("({}, {})", v.x, v.y),
            Variant::Rect2(r) => format!(
                "[P: ({}, {}), S: ({}, {})]",
                num_real_f32(r.position.x, true),
                num_real_f32(r.position.y, true),
                num_real_f32(r.size.x, true),
                num_real_f32(r.size.y, true)
            ),
            Variant::Rect2i(r) => format!(
                "[P: ({}, {}), S: ({}, {})]",
                r.position.x, r.position.y, r.size.x, r.size.y
            ),
            Variant::Transform2D(t) => format!(
                "[X: ({}, {}), Y: ({}, {}), O: ({}, {})]",
                num_real_f32(t.columns[0].x, true),
                num_real_f32(t.columns[0].y, true),
                num_real_f32(t.columns[1].x, true),
                num_real_f32(t.columns[1].y, true),
                num_real_f32(t.columns[2].x, true),
                num_real_f32(t.columns[2].y, true)
            ),
            Variant::Vector3(v) => format!(
                "({}, {}, {})",
                num_real_f32(v.x, true),
                num_real_f32(v.y, true),
                num_real_f32(v.z, true)
            ),
            Variant::Vector3i(v) => format!("({}, {}, {})", v.x, v.y, v.z),
            Variant::Vector4(v) => format!(
                "({}, {}, {}, {})",
                num_real_f32(v.x, true),
                num_real_f32(v.y, true),
                num_real_f32(v.z, true),
                num_real_f32(v.w, true)
            ),
            Variant::Vector4i(v) => format!("({}, {}, {}, {})", v.x, v.y, v.z, v.w),
            Variant::Plane(p) => format!(
                "[N: ({}, {}, {}), D: {}]",
                num_real_f32(p.normal.x, true),
                num_real_f32(p.normal.y, true),
                num_real_f32(p.normal.z, true),
                // Plane's `D` and the quaternion components use
                // `trailing = false` upstream.
                num_real_f32(p.d, false)
            ),
            Variant::Quaternion(q) => format!(
                "({}, {}, {}, {})",
                num_real_f32(q.x, false),
                num_real_f32(q.y, false),
                num_real_f32(q.z, false),
                num_real_f32(q.w, false)
            ),
            Variant::Aabb(a) => format!(
                "[P: ({}, {}, {}), S: ({}, {}, {})]",
                num_real_f32(a.position.x, true),
                num_real_f32(a.position.y, true),
                num_real_f32(a.position.z, true),
                num_real_f32(a.size.x, true),
                num_real_f32(a.size.y, true),
                num_real_f32(a.size.z, true)
            ),
            Variant::Basis(b) => format!(
                "[X: {}, Y: {}, Z: {}]",
                vec3_string(b.get_column(0)),
                vec3_string(b.get_column(1)),
                vec3_string(b.get_column(2))
            ),
            Variant::Transform3D(t) => format!(
                "[X: {}, Y: {}, Z: {}, O: {}]",
                vec3_string(t.basis.get_column(0)),
                vec3_string(t.basis.get_column(1)),
                vec3_string(t.basis.get_column(2)),
                vec3_string(t.origin)
            ),
            Variant::Projection(p) => format!(
                "[X: {}, Y: {}, Z: {}, W: {}]",
                vec4_string(p.columns[0]),
                vec4_string(p.columns[1]),
                vec4_string(p.columns[2]),
                vec4_string(p.columns[3])
            ),
            Variant::Color(c) => format!(
                "({}, {}, {}, {})",
                num(f64::from(c.r), 4),
                num(f64::from(c.g), 4),
                num(f64::from(c.b), 4),
                num(f64::from(c.a), 4)
            ),
            Variant::StringName(s) => s.to_string(),
            Variant::NodePath(p) => p.to_string(),
            Variant::Rid(r) => format!("RID({})", r.get_id()),
            // Upstream prints `<Object#null>` for the null id and
            // calls `Object::to_string()` otherwise — the stub
            // only carries the id (documented deferral).
            Variant::Object(id) => {
                if *id == 0 {
                    "<Object#null>".to_string()
                } else {
                    format!("<Object#{id}>")
                }
            }
            // Upstream formats object+method / name+object pairs;
            // the stubs only carry ids (documented deferral).
            Variant::Callable(c) => format!("<Callable#{}>", c.id),
            Variant::Signal(s) => format!("<Signal#{}>", s.id),
            Variant::Dictionary(d) => {
                if recursion_count > MAX_RECURSION {
                    return "{ ... }".to_string();
                }
                let next = recursion_count + 1;
                // Leading/trailing spaces distinguish `{}` from
                // `[]` on fonts with similar glyphs (upstream
                // comment). Order is insertion order — the
                // documented strengthening over upstream's
                // unspecified hash order.
                let mut out = String::from("{ ");
                for (i, (k, v)) in d.iter().iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(&stringify_variant_clean(k, next));
                    out.push_str(": ");
                    out.push_str(&stringify_variant_clean(v, next));
                }
                out.push_str(" }");
                out
            }
            Variant::Array(a) => {
                if recursion_count > MAX_RECURSION {
                    return "[...]".to_string();
                }
                let elements: Vec<Variant> = (0..a.size())
                    .map(|i| a.get(i).unwrap_or(Variant::Nil))
                    .collect();
                stringify_vector(&elements, recursion_count + 1)
            }
            // Packed arrays cannot recurse; the recursion count is
            // not bumped (upstream comment).
            Variant::PackedByteArray(crate::variant::PackedByteArray(v)) => {
                let elements: Vec<Variant> =
                    v.iter().map(|&x| Variant::Int(i64::from(x))).collect();
                stringify_vector(&elements, recursion_count)
            }
            Variant::PackedInt32Array(crate::variant::PackedInt32Array(v)) => {
                let elements: Vec<Variant> =
                    v.iter().map(|&x| Variant::Int(i64::from(x))).collect();
                stringify_vector(&elements, recursion_count)
            }
            Variant::PackedInt64Array(crate::variant::PackedInt64Array(v)) => {
                let elements: Vec<Variant> = v.iter().map(|&x| Variant::Int(x)).collect();
                stringify_vector(&elements, recursion_count)
            }
            Variant::PackedFloat32Array(crate::variant::PackedFloat32Array(v)) => {
                let elements: Vec<Variant> =
                    v.iter().map(|&x| Variant::Float(f64::from(x))).collect();
                stringify_vector(&elements, recursion_count)
            }
            Variant::PackedFloat64Array(crate::variant::PackedFloat64Array(v)) => {
                let elements: Vec<Variant> = v.iter().map(|&x| Variant::Float(x)).collect();
                stringify_vector(&elements, recursion_count)
            }
            Variant::PackedStringArray(crate::variant::PackedStringArray(v)) => {
                let elements: Vec<Variant> = v.iter().map(|s| Variant::String(s.clone())).collect();
                stringify_vector(&elements, recursion_count)
            }
            Variant::PackedVector2Array(crate::variant::PackedVector2Array(v)) => {
                let elements: Vec<Variant> = v.iter().map(|x| Variant::Vector2(*x)).collect();
                stringify_vector(&elements, recursion_count)
            }
            Variant::PackedVector3Array(crate::variant::PackedVector3Array(v)) => {
                let elements: Vec<Variant> = v.iter().map(|x| Variant::Vector3(*x)).collect();
                stringify_vector(&elements, recursion_count)
            }
            Variant::PackedColorArray(crate::variant::PackedColorArray(v)) => {
                let elements: Vec<Variant> = v.iter().map(|x| Variant::Color(*x)).collect();
                stringify_vector(&elements, recursion_count)
            }
            Variant::PackedVector4Array(crate::variant::PackedVector4Array(v)) => {
                let elements: Vec<Variant> = v.iter().map(|x| Variant::Vector4(*x)).collect();
                stringify_vector(&elements, recursion_count)
            }
        }
    }
}

/// `Vector3` display helper (`Vector3::operator String`).
fn vec3_string(v: core_math::Vector3) -> String {
    format!(
        "({}, {}, {})",
        num_real_f32(v.x, true),
        num_real_f32(v.y, true),
        num_real_f32(v.z, true)
    )
}

/// `Vector4` display helper (`Vector4::operator String`).
fn vec4_string(v: core_math::Vector4) -> String {
    format!(
        "({}, {}, {}, {})",
        num_real_f32(v.x, true),
        num_real_f32(v.y, true),
        num_real_f32(v.z, true),
        num_real_f32(v.w, true)
    )
}

impl fmt::Display for Variant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.stringify())
    }
}

impl fmt::Display for Array {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&Variant::Array(self.clone()).stringify())
    }
}

impl fmt::Display for Dictionary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&Variant::Dictionary(self.clone()).stringify())
    }
}
