//! Slice 8: `Variant::to_literal` — a port of upstream
//! `VariantWriter::write` (`core/variant/variant_parser.cpp`
//! @ `f2547cf`): the serialization form used by `.tscn`/`.tres`
//! files. Constructor syntax for math types (`Vector2(1, 2)`),
//! `null` for Nil, quoted strings, sorted multi-line dictionaries,
//! base64 `PackedByteArray`. This is deliberately DIFFERENT from
//! [`crate::stringify`] (the `operator String`/Display form):
//! writer output round-trips through [`crate::parse`], stringify
//! output does not for math types.
//!
//! Upstream parameters not ported (documented deferrals):
//! - `p_compat` — the `inf_neg`-era spelling; we always write the
//!   modern form (upstream default `p_compat=false` for new
//!   files anyway).
//! - `p_pretty_print` — only affects object property blocks
//!   upstream, which we defer with all object serialization:
//!   `Variant::Object` writes `null` (upstream's own fallback
//!   when there is no resource path — object ids do not
//!   serialize without an engine).
//! - Typed containers (`Array[int](…)` / `Dictionary[…](…)`) —
//!   typed arrays are deferred with the rest of the typed-
//!   container work.
//! - `EncodeResourceFunc` / `Resource("uid", "path")` references.
//!
//! Float formatting follows `rtos_fix`: `-0.0` is written as
//! `0` (git-noise rule), float32-exact values print with float32
//! shortest-round-trip digits, otherwise float64 — Rust's `{}`
//! uses the same shortest-round-trip family as upstream's grisu2
//! `num_scientific`; extreme magnitudes may differ in exponent
//! spelling (documented formatting risk, same class as the
//! `stringify` `log10` note) but always re-parse to the same
//! value.

use crate::stringify::c_escape;
use crate::variant::Variant;

/// Upstream `VariantWriter::write(…, p_pretty_print=false,
/// p_compat=false)` for one value.
pub fn to_literal(value: &Variant) -> String {
    write_at(value, 0)
}

impl Variant {
    /// See [`to_literal`]: the `.tscn` serialization form
    /// (round-trips through [`Variant::parse`]).
    pub fn to_literal(&self) -> String {
        write_at(self, 0)
    }
}

/// Upstream `rtos_fix(p_value, p_compat=false)`:
/// `-0.0 → "0"` (avoid git/svn noise), float32-exact values via
/// float32 shortest digits, else float64 shortest digits.
fn rtos_fix(value: f64) -> String {
    // Upstream routes nan/inf through `num(v, 0)`; Rust's `{}`
    // would print "NaN"/"inf" — spell them upstream's way.
    if value.is_nan() {
        return "nan".to_string();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-inf" } else { "inf" }.to_string();
    }
    if value == 0.0 {
        // Covers -0.0 too (git-noise rule).
        return "0".to_string();
    }
    if (value as f32) as f64 == value {
        format!("{}", value as f32)
    } else {
        format!("{value}")
    }
}

/// Upstream FLOAT case: `rtos_fix` + append `.0` so the token
/// re-parses as a float literal (skipped for inf/nan and anything
/// already carrying `.`/`e`).
fn write_float(value: f64) -> String {
    let mut text = rtos_fix(value);
    if text != "inf"
        && text != "-inf"
        && text != "nan"
        && !text.contains('.')
        && !text.contains('e')
        && !text.contains('E')
    {
        text.push_str(".0");
    }
    text
}

/// Upstream `c_escape` (full set) — used for StringName, NodePath
/// and PackedStringArray elements; plain Strings use
/// `c_escape_multiline` (only `\` and `"`).
fn c_escape_full(text: &str) -> String {
    c_escape(text)
}

/// Upstream `c_escape_multiline`: only `\` and `"` are escaped —
/// newlines stay literal inside the quotes.
fn c_escape_multiline(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            other => out.push(other),
        }
    }
    out
}

fn write_at(value: &Variant, depth: i32) -> String {
    match value {
        Variant::Nil => "null".to_string(),
        Variant::Bool(b) => b.to_string(),
        Variant::Int(i) => i.to_string(),
        Variant::Float(f) => write_float(*f),
        Variant::String(s) => format!("\"{}\"", c_escape_multiline(&s.to_string())),
        Variant::StringName(n) => format!("&\"{}\"", c_escape_full(&n.to_string())),
        Variant::NodePath(p) => {
            format!("NodePath(\"{}\")", c_escape_full(&p.to_string()))
        }

        // Math types — constructor syntax, component order equal
        // to the parser's argument order (round-trip).
        Variant::Vector2(v) => format!(
            "Vector2({}, {})",
            rtos_fix(v.x as f64),
            rtos_fix(v.y as f64)
        ),
        Variant::Vector2i(v) => format!("Vector2i({}, {})", v.x, v.y),
        Variant::Rect2(r) => format!(
            "Rect2({}, {}, {}, {})",
            rtos_fix(r.position.x as f64),
            rtos_fix(r.position.y as f64),
            rtos_fix(r.size.x as f64),
            rtos_fix(r.size.y as f64)
        ),
        Variant::Rect2i(r) => format!(
            "Rect2i({}, {}, {}, {})",
            r.position.x, r.position.y, r.size.x, r.size.y
        ),
        Variant::Vector3(v) => format!(
            "Vector3({}, {}, {})",
            rtos_fix(v.x as f64),
            rtos_fix(v.y as f64),
            rtos_fix(v.z as f64)
        ),
        Variant::Vector3i(v) => format!("Vector3i({}, {}, {})", v.x, v.y, v.z),
        Variant::Vector4(v) => format!(
            "Vector4({}, {}, {}, {})",
            rtos_fix(v.x as f64),
            rtos_fix(v.y as f64),
            rtos_fix(v.z as f64),
            rtos_fix(v.w as f64)
        ),
        Variant::Vector4i(v) => format!("Vector4i({}, {}, {}, {})", v.x, v.y, v.z, v.w),
        Variant::Plane(p) => format!(
            "Plane({}, {}, {}, {})",
            rtos_fix(p.normal.x as f64),
            rtos_fix(p.normal.y as f64),
            rtos_fix(p.normal.z as f64),
            rtos_fix(p.d as f64)
        ),
        Variant::Quaternion(q) => format!(
            "Quaternion({}, {}, {}, {})",
            rtos_fix(q.x as f64),
            rtos_fix(q.y as f64),
            rtos_fix(q.z as f64),
            rtos_fix(q.w as f64)
        ),
        Variant::Aabb(a) => format!(
            "AABB({}, {}, {}, {}, {}, {})",
            rtos_fix(a.position.x as f64),
            rtos_fix(a.position.y as f64),
            rtos_fix(a.position.z as f64),
            rtos_fix(a.size.x as f64),
            rtos_fix(a.size.y as f64),
            rtos_fix(a.size.z as f64)
        ),
        // Row-major, matching upstream's `m3.rows[i][j]` loop and
        // the parser's `Basis::from_elements` order.
        Variant::Basis(b) => {
            let mut parts = Vec::with_capacity(9);
            for row in &b.rows {
                for component in [row.x, row.y, row.z] {
                    parts.push(rtos_fix(component as f64));
                }
            }
            format!("Basis({})", parts.join(", "))
        }
        Variant::Transform2D(t) => {
            let mut parts = Vec::with_capacity(6);
            // Upstream writes `m3.columns[i][j]` — column order.
            for column in &t.columns {
                for component in [column.x, column.y] {
                    parts.push(rtos_fix(component as f64));
                }
            }
            format!("Transform2D({})", parts.join(", "))
        }
        Variant::Transform3D(t) => {
            let mut parts = Vec::with_capacity(12);
            for row in &t.basis.rows {
                for component in [row.x, row.y, row.z] {
                    parts.push(rtos_fix(component as f64));
                }
            }
            for component in [t.origin.x, t.origin.y, t.origin.z] {
                parts.push(rtos_fix(component as f64));
            }
            format!("Transform3D({})", parts.join(", "))
        }
        // Upstream writes `t.columns[i][j]` — column-major.
        Variant::Projection(p) => {
            let mut parts = Vec::with_capacity(16);
            for column in &p.columns {
                for component in [column.x, column.y, column.z, column.w] {
                    parts.push(rtos_fix(component as f64));
                }
            }
            format!("Projection({})", parts.join(", "))
        }
        Variant::Color(c) => format!(
            "Color({}, {}, {}, {})",
            rtos_fix(c.r as f64),
            rtos_fix(c.g as f64),
            rtos_fix(c.b as f64),
            rtos_fix(c.a as f64)
        ),

        Variant::Rid(rid) => {
            let id = rid.get_id();
            if id == 0 {
                "RID()".to_string()
            } else {
                format!("RID({id})")
            }
        }
        // Serialized as empty upstream — a non-zero stub id does
        // not round-trip (documented: Callable/Signal identity
        // needs the engine).
        Variant::Signal(_) => "Signal()".to_string(),
        Variant::Callable(_) => "Callable()".to_string(),
        // No engine → no validated object → upstream's `null`
        // fallback (resource paths need `EncodeResourceFunc`).
        Variant::Object(_) => "null".to_string(),

        Variant::Array(items) => {
            // Upstream caps at MAX_RECURSION (1024) and writes `[]`
            // (silent here vs upstream ERR_PRINT — documented).
            if depth > 1024 {
                return "[]".to_string();
            }
            let parts: Vec<String> = (0..items.size())
                .map(|i| match items.get(i) {
                    Some(v) => write_at(&v, depth + 1),
                    None => "null".to_string(),
                })
                .collect();
            format!("[{}]", parts.join(", "))
        }
        Variant::Dictionary(dict) => {
            if depth > 1024 {
                return "{}".to_string();
            }
            let key_array = dict.keys();
            let mut keys: Vec<Variant> = (0..key_array.size())
                .filter_map(|i| key_array.get(i))
                .collect();
            // Upstream sorts keys with `StringLikeVariantOrder`
            // before writing (insertion order is NOT preserved by
            // the writer).
            keys.sort_by(|a, b| {
                let (a_less_b, ok1) =
                    crate::evaluate::evaluate(crate::evaluate::Operator::Less, a, b);
                let (b_less_a, ok2) =
                    crate::evaluate::evaluate(crate::evaluate::Operator::Less, b, a);
                if ok1 && a_less_b == Variant::Bool(true) {
                    std::cmp::Ordering::Less
                } else if ok2 && b_less_a == Variant::Bool(true) {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Equal
                }
            });
            if keys.is_empty() {
                return "{}".to_string();
            }
            let entries: Vec<String> = keys
                .iter()
                .map(|k| {
                    let v = dict.get(k).unwrap_or(Variant::Nil);
                    format!("{}: {}", write_at(k, depth + 1), write_at(&v, depth + 1))
                })
                .collect();
            format!("{{\n{}\n}}", entries.join(",\n"))
        }

        // Packed arrays: base64 for bytes (upstream non-compat),
        // comma lists elsewhere.
        Variant::PackedByteArray(p) => {
            if p.0.is_empty() {
                "PackedByteArray()".to_string()
            } else {
                format!("PackedByteArray(\"{}\")", base64_encode(&p.0))
            }
        }
        Variant::PackedInt32Array(p) => {
            let parts: Vec<String> = p.0.iter().map(|v| v.to_string()).collect();
            format!("PackedInt32Array({})", parts.join(", "))
        }
        Variant::PackedInt64Array(p) => {
            let parts: Vec<String> = p.0.iter().map(|v| v.to_string()).collect();
            format!("PackedInt64Array({})", parts.join(", "))
        }
        Variant::PackedFloat32Array(p) => {
            let parts: Vec<String> = p.0.iter().map(|v| rtos_fix(f64::from(*v))).collect();
            format!("PackedFloat32Array({})", parts.join(", "))
        }
        Variant::PackedFloat64Array(p) => {
            let parts: Vec<String> = p.0.iter().map(|v| rtos_fix(*v)).collect();
            format!("PackedFloat64Array({})", parts.join(", "))
        }
        Variant::PackedStringArray(p) => {
            let parts: Vec<String> =
                p.0.iter()
                    .map(|s| format!("\"{}\"", c_escape_full(&s.to_string())))
                    .collect();
            format!("PackedStringArray({})", parts.join(", "))
        }
        Variant::PackedVector2Array(p) => {
            let parts: Vec<String> =
                p.0.iter()
                    .map(|v| format!("{}, {}", rtos_fix(v.x as f64), rtos_fix(v.y as f64)))
                    .collect();
            format!("PackedVector2Array({})", parts.join(", "))
        }
        Variant::PackedVector3Array(p) => {
            let parts: Vec<String> =
                p.0.iter()
                    .map(|v| {
                        format!(
                            "{}, {}, {}",
                            rtos_fix(v.x as f64),
                            rtos_fix(v.y as f64),
                            rtos_fix(v.z as f64)
                        )
                    })
                    .collect();
            format!("PackedVector3Array({})", parts.join(", "))
        }
        Variant::PackedVector4Array(p) => {
            let parts: Vec<String> =
                p.0.iter()
                    .map(|v| {
                        format!(
                            "{}, {}, {}, {}",
                            rtos_fix(v.x as f64),
                            rtos_fix(v.y as f64),
                            rtos_fix(v.z as f64),
                            rtos_fix(v.w as f64)
                        )
                    })
                    .collect();
            format!("PackedVector4Array({})", parts.join(", "))
        }
        Variant::PackedColorArray(p) => {
            let parts: Vec<String> =
                p.0.iter()
                    .map(|c| {
                        format!(
                            "{}, {}, {}, {}",
                            rtos_fix(c.r as f64),
                            rtos_fix(c.g as f64),
                            rtos_fix(c.b as f64),
                            rtos_fix(c.a as f64)
                        )
                    })
                    .collect();
            format!("PackedColorArray({})", parts.join(", "))
        }
    }
}

/// Standard base64 with `=` padding (upstream
/// `CryptoCore::b64_encode_str`).
fn base64_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[(triple >> 18) as usize & 63] as char);
        out.push(ALPHABET[(triple >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(triple >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[triple as usize & 63] as char
        } else {
            '='
        });
    }
    out
}
