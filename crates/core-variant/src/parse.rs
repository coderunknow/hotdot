//! Slice 7a/7b: Variant literal parsing — a faithful *subset* of
//! upstream `variant_parser` (`core/variant/variant_parser.cpp`
//! @ `f2547cf`): tokenizer + value grammar for scalars
//! (`null`/`nil`/`true`/`false`/`inf`/`-inf`/`nan`, ints with the
//! documented `0x` extension, floats with exponent), quoted
//! strings (upstream `\b\t\n\f\r` + `\uXXXX`/`\UXXXXXX` escapes,
//! plus the braced `\u{…}` extension), `&"…"`/`@"…"` StringName
//! prefixes, `#RRGGBB[AA]` color literals, arrays, dictionaries,
//! and the full numeric constructor set (`Vector2/3/4`(+`i`),
//! `Rect2`(+`i`), `Transform2D`, `Plane`, `Quaternion`, `AABB`,
//! `Basis`, `Transform3D`, `Projection`, `Color` — with the
//! upstream compat aliases `Matrix32`/`Quat`/`Rect3`/`Matrix3`/
//! `Transform`), `NodePath("…")`, `RID` (empty or numeric),
//! empty `Signal()`/`Callable()`, and every `Packed*Array`
//! constructor (comma lists; `PackedByteArray` also accepts the
//! upstream base64 single-string form).
//!
//! Documented extensions beyond upstream: `0x` hex integers,
//! braced `\u{…}` escapes, and `StringName("…")` (upstream spells
//! StringName only as `&"…"`).
//!
//! Safety deviation (documented): nesting deeper than
//! [`MAX_PARSE_DEPTH`] is rejected with a parse error. Upstream's
//! parser has no cap (its `MAX_RECURSION` guards only the Writer
//! side) and would recurse until the C++ stack dies; Rust frames
//! are larger, so a public parse API must not crash on hostile
//! input.
//!
//! Trailing commas (`[1, 2,]`) are accepted — upstream's grammar
//! rejects them; a documented superset on this corner.
//!
//! String escapes carry upstream's UTF-16 surrogate rules:
//! `\uD800`-range leads pair with a following trail into one
//! codepoint; unpaired leads/trails fail with upstream's exact
//! messages. Deferred to later slices (recorded in the port
//! matrix): scene attribute (`attr=`) grammar and resource-ref
//! field values (`ExtResource(...)` / `SubResource(...)` — they
//! need an engine `ResourceParser`). Section headers are covered
//! by [`parse_tag`] / [`parse_simple_tag`]. This module is NOT a
//! complete port.

use crate::dictionary::Dictionary;
use crate::variant::Variant;
use core_math::{Color, Vector2, Vector2i, Vector3, Vector3i, Vector4, Vector4i};
use core_string::{GString, NodePath, StringName};
use std::str::FromStr;

/// Maximum constructor/array/dictionary nesting accepted by
/// [`parse`] (aligned with upstream's `MAX_RECURSION` = 1024 —
/// see the module docs for why we cap where upstream does not).
pub const MAX_PARSE_DEPTH: u32 = 1024;

/// Parse failure with the byte offset where scanning stopped plus
/// 1-based line/column (upstream `VariantParser::ParseError`
/// carries message + line/column; the byte offset is kept as the
/// Rust-side exact locator).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Human-readable failure reason.
    pub message: String,
    /// Byte offset in the input where scanning stopped.
    pub position: usize,
    /// 1-based line of `position` (counted on `\n`).
    pub line: usize,
    /// 1-based column of `position` within its line, counted in
    /// characters (not bytes, so UTF-8 text reports what editors
    /// show).
    pub column: usize,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} (line {}, column {})",
            self.message, self.line, self.column
        )
    }
}

impl std::error::Error for ParseError {}

/// Parses one Variant literal from `text` (upstream
/// `VariantParser::parse_value` grammar, subset as documented on
/// the module). The whole input must be consumed — trailing
/// non-whitespace is an error, matching upstream's end-of-stream
/// expectation for a single value.
pub fn parse(text: &str) -> Result<Variant, ParseError> {
    let mut p = Parser {
        bytes: text.as_bytes(),
        pos: 0,
        depth: 0,
    };
    p.skip_ws();
    let value = p.parse_value()?;
    p.skip_ws();
    if p.pos != p.bytes.len() {
        return Err(p.err("unexpected trailing characters"));
    }
    Ok(value)
}

impl Variant {
    /// See [`parse`]: one Variant literal (slice 7a/7b subset —
    /// deferrals listed on the module).
    pub fn parse(text: &str) -> Result<Variant, ParseError> {
        parse(text)
    }
}

/// One `[name field=value ...]` section header (upstream
/// `VariantParser::Tag`): the tag name (including `.suffix` /
/// `: suffix` parts) plus its field dictionary. Field values use
/// the [`parse`] value grammar — resource-ref values
/// (`ExtResource`/`SubResource`) are a documented deferral.
#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    /// Tag name without brackets (e.g. `gd_scene`, `node`,
    /// `someprop.Android`).
    pub name: String,
    /// `id = value` pairs in source order.
    pub fields: Dictionary,
}

/// Parses one full tag starting at optional whitespace + `[` and
/// ending at the matching `]` (upstream
/// `VariantParser::_parse_tag`, `p_simple_tag=false`). Returns the
/// tag and the number of bytes consumed so a stream caller can
/// continue after the header.
pub fn parse_tag(text: &str) -> Result<(Tag, usize), ParseError> {
    let mut p = Parser {
        bytes: text.as_bytes(),
        pos: 0,
        depth: 0,
    };
    p.skip_ws();
    p.expect(b'[')?;
    let name = p
        .ident()
        .map_err(|_| p.err("Expected identifier (tag name)"))?
        .to_string();
    let mut tag = Tag {
        name,
        fields: Dictionary::new(),
    };
    // While the name is still being extended by `.part` /
    // `: part`, tokens belong to the name (upstream `parsing_tag`).
    let mut parsing_tag = true;
    loop {
        p.skip_ws();
        match p.peek() {
            None => {
                return Err(p.err(&format!("Unexpected EOF while parsing tag '{}'", tag.name)));
            }
            Some(b']') => {
                p.pos += 1;
                break;
            }
            Some(c) if parsing_tag && (c == b'.' || c == b':') => {
                p.pos += 1;
                tag.name.push(c as char);
                let part = p
                    .ident()
                    .map_err(|_| p.err("Expected identifier"))?
                    .to_string();
                tag.name.push_str(&part);
            }
            _ => {
                parsing_tag = false;
                let id = p
                    .ident()
                    .map_err(|_| p.err("Expected identifier"))?
                    .to_string();
                p.skip_ws();
                if p.peek() != Some(b'=') {
                    return Err(p.err("Expected '=' after identifier"));
                }
                p.pos += 1;
                p.skip_ws();
                let value = p.parse_value()?;
                tag.fields
                    .set(Variant::from(GString::from(id.as_str())), value);
            }
        }
    }
    Ok((tag, p.pos))
}

/// Parses one simple tag: `[raw text]` where `\]` does not end
/// the tag (backslashes are kept verbatim, matching upstream's
/// `p_simple_tag` loop), edges whitespace-stripped. Returns the
/// name and bytes consumed.
pub fn parse_simple_tag(text: &str) -> Result<(String, usize), ParseError> {
    let mut p = Parser {
        bytes: text.as_bytes(),
        pos: 0,
        depth: 0,
    };
    p.skip_ws();
    p.expect(b'[')?;
    let start = p.pos;
    let mut escaping = false;
    loop {
        let c = match p.peek() {
            None => return Err(p.err("Unexpected EOF while parsing simple tag")),
            Some(c) => c,
        };
        p.pos += 1;
        if c == b']' {
            if escaping {
                escaping = false;
            } else {
                break;
            }
        } else {
            // Non-']' chars: only a backslash starts an escape
            // (upstream toggles the flag exactly this way).
            escaping = c == b'\\';
        }
    }
    let raw =
        std::str::from_utf8(&p.bytes[start..p.pos - 1]).map_err(|_| p.err("invalid utf-8"))?;
    let name = raw.trim_matches([' ', '\t', '\n', '\r']).to_string();
    Ok((name, p.pos))
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    /// Current nesting depth of `parse_value` (see
    /// [`MAX_PARSE_DEPTH`]); incremented on entry, decremented on
    /// exit so sibling values are not charged for a previous
    /// child's depth.
    depth: u32,
}

/// 1-based (line, column) of byte `pos` in `bytes`: lines split
/// on `\n`, column counted in characters so multi-byte UTF-8
/// reports the editor-visible column.
fn line_column(bytes: &[u8], pos: usize) -> (usize, usize) {
    let head = &bytes[..pos.min(bytes.len())];
    let line = head.iter().filter(|&&b| b == b'\n').count() + 1;
    let column = match head.iter().rposition(|&b| b == b'\n') {
        Some(nl) => {
            std::str::from_utf8(&head[nl + 1..])
                .map(|s| s.chars().count())
                .unwrap_or(head.len() - nl - 1)
                + 1
        }
        None => {
            std::str::from_utf8(head)
                .map(|s| s.chars().count())
                .unwrap_or(head.len())
                + 1
        }
    };
    (line, column)
}

impl<'a> Parser<'a> {
    fn err(&self, message: &str) -> ParseError {
        let (line, column) = line_column(self.bytes, self.pos);
        ParseError {
            message: message.to_string(),
            position: self.pos,
            line,
            column,
        }
    }

    /// Pushes one escaped codepoint with upstream's UTF-16
    /// surrogate rules (variant_parser.cpp @f2547cf:357-401):
    /// a pending lead (`prev`) waits for the next escape; a trail
    /// combines with it; anything else after a lead — including
    /// raw text and the closing quote (checked by the caller) —
    /// fails with upstream's exact messages.
    fn push_string_code(
        &self,
        out: &mut String,
        prev: &mut u32,
        code: u32,
    ) -> Result<(), ParseError> {
        if code & 0xffff_fc00 == 0xd800 {
            if *prev == 0 {
                *prev = code;
                return Ok(());
            }
            return Err(self.err("Invalid UTF-16 sequence in string, unpaired lead surrogate"));
        }
        if code & 0xffff_fc00 == 0xdc00 {
            if *prev == 0 {
                return Err(self.err("Invalid UTF-16 sequence in string, unpaired trail surrogate"));
            }
            let combined = (*prev << 10) + code - ((0xd800u32 << 10) + 0xdc00 - 0x10000);
            *prev = 0;
            out.push(char::from_u32(combined).ok_or_else(|| self.err("invalid code point"))?);
            return Ok(());
        }
        if *prev != 0 {
            return Err(self.err("Invalid UTF-16 sequence in string, unpaired lead surrogate"));
        }
        out.push(char::from_u32(code).ok_or_else(|| self.err("invalid code point"))?);
        Ok(())
    }

    /// Fails when a lead surrogate is still pending (raw text or
    /// end of string followed it — upstream's trailing check).
    fn check_no_pending_lead(&self, prev: u32) -> Result<(), ParseError> {
        if prev != 0 {
            return Err(self.err("Invalid UTF-16 sequence in string, unpaired lead surrogate"));
        }
        Ok(())
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    /// Upstream `Expected '(' in constructor` (ctor `(` sites;
    /// `expect` covers the bare `Expected 'x'` forms).
    fn expect_ctor_open(&mut self) -> Result<(), ParseError> {
        if self.peek() == Some(b'(') {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.err("Expected '(' in constructor"))
        }
    }

    /// Upstream `Expected ')' in constructor` (single-arg ctor
    /// close sites).
    fn expect_ctor_close(&mut self) -> Result<(), ParseError> {
        if self.peek() == Some(b')') {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.err("Expected ')' in constructor"))
        }
    }

    fn expect(&mut self, byte: u8) -> Result<(), ParseError> {
        if self.peek() == Some(byte) {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.err(&format!("Expected '{}'", byte as char)))
        }
    }

    /// Identifier run `[A-Za-z_][A-Za-z0-9_]*`.
    fn ident(&mut self) -> Result<&'a str, ParseError> {
        let start = self.pos;
        match self.peek() {
            Some(c) if c.is_ascii_alphabetic() || c == b'_' => {}
            _ => return Err(self.err("expected identifier")),
        }
        while matches!(self.peek(), Some(c) if c.is_ascii_alphanumeric() || c == b'_') {
            self.pos += 1;
        }
        std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| self.err("invalid utf-8"))
    }

    fn parse_value(&mut self) -> Result<Variant, ParseError> {
        self.depth += 1;
        if self.depth > MAX_PARSE_DEPTH {
            self.depth -= 1;
            return Err(self.err("maximum parse recursion depth reached"));
        }
        let result = self.parse_value_inner();
        self.depth -= 1;
        result
    }

    fn parse_value_inner(&mut self) -> Result<Variant, ParseError> {
        self.skip_ws();
        match self.peek() {
            None => Err(self.err("unexpected end of input")),
            Some(b'"') => self.parse_string().map(Variant::from),
            // StringName literals: `&"…"` (+ 3.x `@"…"` compat).
            Some(b'&') | Some(b'@') => {
                let marker = self.peek().expect("checked above");
                self.pos += 1;
                if self.peek() != Some(b'"') {
                    return Err(self.err(&format!("Expected '\"' after '{}'", marker as char)));
                }
                let text = self.parse_string()?;
                Ok(Variant::from(StringName::from_str(
                    text.to_string().as_str(),
                )))
            }
            // `#RRGGBB[AA]` color literal (upstream TK_COLOR).
            Some(b'#') => self.parse_color_literal(),
            Some(b'[') => self.parse_array(),
            Some(b'{') => self.parse_dictionary(),
            Some(c) if c.is_ascii_digit() => self.parse_number(),
            // `-inf` is an identifier with a leading minus in the
            // upstream tokenizer; `-<digit>` is a number.
            Some(b'-') => match self.bytes.get(self.pos + 1) {
                Some(c) if c.is_ascii_digit() => self.parse_number(),
                Some(c) if c.is_ascii_alphabetic() || *c == b'_' => {
                    self.pos += 1;
                    let name = self.ident()?;
                    match name {
                        "inf" => Ok(Variant::from(f64::NEG_INFINITY)),
                        other => Err(self.err(&format!("Unexpected identifier '-{other}'"))),
                    }
                }
                // Upstream get_token turns `-` + junk into
                // "Unexpected character" (the number lex fails the
                // digit check, the ident lex fails the first char).
                _ => Err(self.err("Unexpected character")),
            },
            Some(c) if c.is_ascii_alphabetic() || c == b'_' => self.parse_ident_value(),
            // Tokens that lex fine but cannot start a value hit
            // upstream parse_value's else: "Expected value, got
            // '<tk_name>'". Everything else never lexes
            // (get_token's "Unexpected character").
            Some(c @ (b']' | b'}' | b')' | b',' | b'.' | b'=' | b':')) => {
                Err(self.err(&format!("Expected value, got '{}'", c as char)))
            }
            Some(_) => Err(self.err("Unexpected character")),
        }
    }

    fn parse_ident_value(&mut self) -> Result<Variant, ParseError> {
        let name = self.ident()?;
        match name {
            // Upstream accepts both `null` and `nil`.
            "null" | "nil" => Ok(Variant::Nil),
            "true" => Ok(Variant::from(true)),
            "false" => Ok(Variant::from(false)),
            "inf" => Ok(Variant::from(f64::INFINITY)),
            "inf_neg" => Ok(Variant::from(f64::NEG_INFINITY)),
            "nan" => Ok(Variant::from(f64::NAN)),
            _ => self.parse_constructor(name),
        }
    }

    /// `Name(args)` — every constructor in the slice-7b set plus
    /// upstream's compatibility aliases. Unknown identifiers fall
    /// through to the upstream-style error.
    fn parse_constructor(&mut self, name: &str) -> Result<Variant, ParseError> {
        // Compat aliases collapse before argument parsing so error
        // messages name the canonical constructor.
        let canonical = match name {
            "Matrix32" => "Transform2D",
            "Quat" => "Quaternion",
            "Rect3" => "AABB",
            "Matrix3" => "Basis",
            "Transform" => "Transform3D",
            "ByteArray" | "PoolByteArray" => "PackedByteArray",
            "IntArray" | "PoolIntArray" | "PackedIntArray" => "PackedInt32Array",
            "PoolRealArray" | "PackedRealArray" | "FloatArray" => "PackedFloat32Array",
            "StringArray" | "PoolStringArray" => "PackedStringArray",
            "Vector2Array" | "PoolVector2Array" => "PackedVector2Array",
            "Vector3Array" | "PoolVector3Array" => "PackedVector3Array",
            "Vector4Array" | "PoolVector4Array" => "PackedVector4Array",
            "ColorArray" | "PoolColorArray" => "PackedColorArray",
            other => other,
        };
        match canonical {
            "Vector2" | "Vector2i" | "Rect2" | "Rect2i" | "Vector3" | "Vector3i" | "Vector4"
            | "Vector4i" | "Transform2D" | "Plane" | "Quaternion" | "AABB" | "Basis"
            | "Transform3D" | "Projection" | "Color" | "PackedInt32Array" | "PackedInt64Array"
            | "PackedFloat32Array" | "PackedFloat64Array" | "PackedVector2Array"
            | "PackedVector3Array" | "PackedVector4Array" | "PackedColorArray" => {
                let args = self.parse_numeric_args()?;
                self.build_numeric(canonical, &args)
            }
            "PackedByteArray" => self.parse_packed_byte_array(),
            "PackedStringArray" => self.parse_packed_string_array(),
            "NodePath" | "StringName" => {
                self.expect_ctor_open()?;
                let arg = self.parse_value()?;
                self.skip_ws();
                self.expect_ctor_close()?;
                let text = match arg {
                    Variant::String(g) => g.to_string(),
                    _ => {
                        return Err(
                            self.err(&format!("Expected string as argument for {canonical}()"))
                        )
                    }
                };
                if canonical == "NodePath" {
                    Ok(Variant::from(NodePath::from_str(text.as_str())))
                } else {
                    // Extension: upstream only spells StringName as `&"…"`.
                    Ok(Variant::from(StringName::from_str(text.as_str())))
                }
            }
            // `RID()` = empty; `RID(n)` = numeric id.
            "RID" => {
                self.expect_ctor_open()?;
                self.skip_ws();
                if self.peek() == Some(b')') {
                    self.pos += 1;
                    return Ok(Variant::from(core_templates::RID::from_uint64(0)));
                }
                let arg = self.parse_value()?;
                let id = match arg {
                    Variant::Int(v) => v as u64,
                    Variant::Float(v) => v as u64,
                    _ => return Err(self.err("Expected number as argument or ')'")),
                };
                self.skip_ws();
                self.expect_ctor_close()?;
                Ok(Variant::from(core_templates::RID::from_uint64(id)))
            }
            // Upstream parses `Signal()`/`Callable()` as empty
            // values; anything between the parens is an error.
            "Signal" | "Callable" => {
                self.expect_ctor_open()?;
                self.skip_ws();
                if self.peek() != Some(b')') {
                    return Err(self.err(&format!("Expected ')' — {canonical}() loads as empty")));
                }
                self.pos += 1;
                if canonical == "Signal" {
                    Ok(Variant::Signal(crate::variant::SignalStub { id: 0 }))
                } else {
                    Ok(Variant::Callable(crate::variant::CallableStub { id: 0 }))
                }
            }
            other => Err(self.err(&format!("Unexpected identifier '{other}'"))),
        }
    }

    /// Comma-separated numeric argument list inside `(...)`
    /// (upstream `_parse_construct<T>`): empty is allowed here and
    /// rejected by the per-constructor arity check.
    fn parse_numeric_args(&mut self) -> Result<Vec<f64>, ParseError> {
        self.expect_ctor_open()?;
        let mut args = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b')') {
            self.pos += 1;
            return Ok(args);
        }
        loop {
            if self.peek().is_none() {
                return Err(self.err("Expected value, got 'EOF'"));
            }
            let value = self.parse_value()?;
            args.push(self.arg_f64(&value)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b')') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(self.err("Expected ',' or ')' in constructor")),
            }
        }
        Ok(args)
    }

    fn arg_f64(&self, v: &Variant) -> Result<f64, ParseError> {
        match v {
            Variant::Float(x) => Ok(*x),
            Variant::Int(x) => Ok(*x as f64),
            _ => Err(self.err("Expected number in constructor")),
        }
    }

    fn arity(&self, args: &[f64], n: usize) -> Result<(), ParseError> {
        if args.len() == n {
            Ok(())
        } else {
            Err(self.err(&format!("Expected {n} arguments for constructor")))
        }
    }

    /// Builds the numeric-constructor payload. Integer-typed
    /// constructors truncate toward zero (upstream pushes doubles
    /// into `Vector<int32_t>` via a C++ cast).
    fn build_numeric(&self, name: &str, args: &[f64]) -> Result<Variant, ParseError> {
        let i32at = |idx: usize| -> i32 { args[idx] as i32 };
        match name {
            "Vector2" => {
                self.arity(args, 2)?;
                Ok(Variant::from(Vector2::new(args[0] as f32, args[1] as f32)))
            }
            "Vector2i" => {
                self.arity(args, 2)?;
                Ok(Variant::from(Vector2i::new(i32at(0), i32at(1))))
            }
            "Rect2" => {
                self.arity(args, 4)?;
                Ok(Variant::from(core_math::Rect2::new(
                    Vector2::new(args[0] as f32, args[1] as f32),
                    Vector2::new(args[2] as f32, args[3] as f32),
                )))
            }
            "Rect2i" => {
                self.arity(args, 4)?;
                Ok(Variant::from(core_math::Rect2i::new(
                    Vector2i::new(i32at(0), i32at(1)),
                    Vector2i::new(i32at(2), i32at(3)),
                )))
            }
            "Vector3" => {
                self.arity(args, 3)?;
                Ok(Variant::from(Vector3::new(
                    args[0] as f32,
                    args[1] as f32,
                    args[2] as f32,
                )))
            }
            "Vector3i" => {
                self.arity(args, 3)?;
                Ok(Variant::from(Vector3i::new(i32at(0), i32at(1), i32at(2))))
            }
            "Vector4" => {
                self.arity(args, 4)?;
                Ok(Variant::from(Vector4::new(
                    args[0] as f32,
                    args[1] as f32,
                    args[2] as f32,
                    args[3] as f32,
                )))
            }
            "Vector4i" => {
                self.arity(args, 4)?;
                Ok(Variant::from(Vector4i::new(
                    i32at(0),
                    i32at(1),
                    i32at(2),
                    i32at(3),
                )))
            }
            // Column order matches upstream: `m[0]`, `m[1]`, `m[2]`
            // are the x/y/origin columns of Transform2D.
            "Transform2D" => {
                self.arity(args, 6)?;
                Ok(Variant::from(core_math::Transform2D::from_elements(
                    args[0] as f32,
                    args[1] as f32,
                    args[2] as f32,
                    args[3] as f32,
                    args[4] as f32,
                    args[5] as f32,
                )))
            }
            "Plane" => {
                self.arity(args, 4)?;
                Ok(Variant::from(core_math::Plane::new(
                    Vector3::new(args[0] as f32, args[1] as f32, args[2] as f32),
                    args[3] as f32,
                )))
            }
            "Quaternion" => {
                self.arity(args, 4)?;
                Ok(Variant::from(core_math::Quaternion::new(
                    args[0] as f32,
                    args[1] as f32,
                    args[2] as f32,
                    args[3] as f32,
                )))
            }
            "AABB" => {
                self.arity(args, 6)?;
                Ok(Variant::from(core_math::AABB::new(
                    Vector3::new(args[0] as f32, args[1] as f32, args[2] as f32),
                    Vector3::new(args[3] as f32, args[4] as f32, args[5] as f32),
                )))
            }
            // Row-major, identical to Godot's 9-`real_t` ctor
            // (`rows[0][0]..rows[2][2]`).
            "Basis" => {
                self.arity(args, 9)?;
                Ok(Variant::from(core_math::Basis::from_elements(
                    args[0] as f32,
                    args[1] as f32,
                    args[2] as f32,
                    args[3] as f32,
                    args[4] as f32,
                    args[5] as f32,
                    args[6] as f32,
                    args[7] as f32,
                    args[8] as f32,
                )))
            }
            "Transform3D" => {
                self.arity(args, 12)?;
                Ok(Variant::from(core_math::Transform3D::new(
                    core_math::Basis::from_elements(
                        args[0] as f32,
                        args[1] as f32,
                        args[2] as f32,
                        args[3] as f32,
                        args[4] as f32,
                        args[5] as f32,
                        args[6] as f32,
                        args[7] as f32,
                        args[8] as f32,
                    ),
                    Vector3::new(args[9] as f32, args[10] as f32, args[11] as f32),
                )))
            }
            // Four column vectors, matching upstream's
            // `Projection(v0..v3)` column constructor.
            "Projection" => {
                self.arity(args, 16)?;
                Ok(Variant::from(core_math::Projection::from_columns(
                    Vector4::new(
                        args[0] as f32,
                        args[1] as f32,
                        args[2] as f32,
                        args[3] as f32,
                    ),
                    Vector4::new(
                        args[4] as f32,
                        args[5] as f32,
                        args[6] as f32,
                        args[7] as f32,
                    ),
                    Vector4::new(
                        args[8] as f32,
                        args[9] as f32,
                        args[10] as f32,
                        args[11] as f32,
                    ),
                    Vector4::new(
                        args[12] as f32,
                        args[13] as f32,
                        args[14] as f32,
                        args[15] as f32,
                    ),
                )))
            }
            // Upstream requires exactly 4 arguments (no alpha
            // default — `Color(1, 0, 0)` is a parse error there).
            "Color" => {
                self.arity(args, 4)?;
                Ok(Variant::from(Color::new(
                    args[0] as f32,
                    args[1] as f32,
                    args[2] as f32,
                    args[3] as f32,
                )))
            }
            // Packed numeric arrays: flat comma lists chunked by
            // the element width — upstream truncates a trailing
            // partial group with integer division (documented
            // quirk, preserved here).
            "PackedInt32Array" => Ok(Variant::PackedInt32Array(crate::variant::PackedInt32Array(
                args.iter().map(|&x| x as i32).collect(),
            ))),
            "PackedInt64Array" => Ok(Variant::PackedInt64Array(crate::variant::PackedInt64Array(
                args.iter().map(|&x| x as i64).collect(),
            ))),
            "PackedFloat32Array" => Ok(Variant::PackedFloat32Array(
                crate::variant::PackedFloat32Array(args.iter().map(|&x| x as f32).collect()),
            )),
            "PackedFloat64Array" => Ok(Variant::PackedFloat64Array(
                crate::variant::PackedFloat64Array(args.to_vec()),
            )),
            "PackedVector2Array" => {
                let n = args.len() / 2;
                Ok(Variant::PackedVector2Array(
                    crate::variant::PackedVector2Array(
                        (0..n)
                            .map(|i| Vector2::new(args[i * 2] as f32, args[i * 2 + 1] as f32))
                            .collect(),
                    ),
                ))
            }
            "PackedVector3Array" => {
                let n = args.len() / 3;
                Ok(Variant::PackedVector3Array(
                    crate::variant::PackedVector3Array(
                        (0..n)
                            .map(|i| {
                                Vector3::new(
                                    args[i * 3] as f32,
                                    args[i * 3 + 1] as f32,
                                    args[i * 3 + 2] as f32,
                                )
                            })
                            .collect(),
                    ),
                ))
            }
            "PackedVector4Array" => {
                let n = args.len() / 4;
                Ok(Variant::PackedVector4Array(
                    crate::variant::PackedVector4Array(
                        (0..n)
                            .map(|i| {
                                Vector4::new(
                                    args[i * 4] as f32,
                                    args[i * 4 + 1] as f32,
                                    args[i * 4 + 2] as f32,
                                    args[i * 4 + 3] as f32,
                                )
                            })
                            .collect(),
                    ),
                ))
            }
            "PackedColorArray" => {
                let n = args.len() / 4;
                Ok(Variant::PackedColorArray(crate::variant::PackedColorArray(
                    (0..n)
                        .map(|i| {
                            Color::new(
                                args[i * 4] as f32,
                                args[i * 4 + 1] as f32,
                                args[i * 4 + 2] as f32,
                                args[i * 4 + 3] as f32,
                            )
                        })
                        .collect(),
                )))
            }
            _ => unreachable!("canonical gates the numeric set"),
        }
    }

    /// `PackedByteArray("base64…")` or a comma list of numbers
    /// (elements cast to `u8` like upstream's `Vector<uint8_t>`).
    fn parse_packed_byte_array(&mut self) -> Result<Variant, ParseError> {
        self.expect_ctor_open()?;
        self.skip_ws();
        match self.peek() {
            Some(b'"') => {
                let text = self.parse_string()?;
                self.skip_ws();
                self.expect_ctor_close()?;
                let decoded = base64_decode(text.to_string().as_str())
                    .ok_or_else(|| self.err("Invalid base64-encoded string"))?;
                Ok(Variant::PackedByteArray(crate::variant::PackedByteArray(
                    decoded,
                )))
            }
            _ => {
                let mut out = Vec::new();
                self.skip_ws();
                if self.peek() == Some(b')') {
                    self.pos += 1;
                    return Ok(Variant::PackedByteArray(crate::variant::PackedByteArray(
                        out,
                    )));
                }
                // Upstream: only TK_STRING (base64), TK_NUMBER or a
                // stor_fix identifier (inf/nan) may follow '(';
                // anything else reports the base64/list message.
                let starts_list = matches!(
                    self.peek(),
                    Some(c)
                        if c.is_ascii_digit() || c == b'-' || c.is_ascii_alphabetic() || c == b'_'
                );
                if !starts_list {
                    return Err(
                        self.err("Expected base64 string, or list of numbers in constructor")
                    );
                }
                loop {
                    let value = self.parse_value()?;
                    out.push(self.arg_f64(&value)? as u8);
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.pos += 1,
                        Some(b')') => {
                            self.pos += 1;
                            break;
                        }
                        _ => return Err(self.err("Expected ',' or ')' in constructor")),
                    }
                }
                Ok(Variant::PackedByteArray(crate::variant::PackedByteArray(
                    out,
                )))
            }
        }
    }

    /// `PackedStringArray("a", "b", …)` — every element must be a
    /// string (upstream checks `TK_STRING` per element).
    fn parse_packed_string_array(&mut self) -> Result<Variant, ParseError> {
        self.expect_ctor_open()?;
        let mut out = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b')') {
            self.pos += 1;
            return Ok(Variant::PackedStringArray(
                crate::variant::PackedStringArray(out),
            ));
        }
        loop {
            self.skip_ws();
            let value = self.parse_value()?;
            match value {
                Variant::String(g) => out.push(g),
                _ => return Err(self.err("Expected string")),
            }
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b')') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(self.err("Expected ',' or ')'")),
            }
        }
        Ok(Variant::PackedStringArray(
            crate::variant::PackedStringArray(out),
        ))
    }

    /// `#` + hex digits → upstream `Color::html` rules: 3/4
    /// digits are nibbles (`#rgb`/`#rgba`), 6/8 are byte pairs,
    /// any other length yields `Color()` (upstream also
    /// `ERR_PRINT`s; we stay silent — documented).
    fn parse_color_literal(&mut self) -> Result<Variant, ParseError> {
        self.expect(b'#')?;
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_hexdigit()) {
            self.pos += 1;
        }
        let hex = &self.bytes[start..self.pos];
        let nibble = |b: u8| -> f32 {
            (match b {
                b'0'..=b'9' => b - b'0',
                b'a'..=b'f' => b - b'a' + 10,
                _ => b - b'A' + 10,
            }) as f32
        };
        let byte = |i: usize| -> f32 { (nibble(hex[i]) * 16.0 + nibble(hex[i + 1])) / 255.0 };
        let color = match hex.len() {
            3 => Color::new(
                nibble(hex[0]) / 15.0,
                nibble(hex[1]) / 15.0,
                nibble(hex[2]) / 15.0,
                1.0,
            ),
            4 => Color::new(
                nibble(hex[0]) / 15.0,
                nibble(hex[1]) / 15.0,
                nibble(hex[2]) / 15.0,
                nibble(hex[3]) / 15.0,
            ),
            6 => Color::new(byte(0), byte(2), byte(4), 1.0),
            8 => Color::new(byte(0), byte(2), byte(4), byte(6)),
            _ => Color::default(),
        };
        Ok(Variant::from(color))
    }

    /// Number token: optional sign, then either `0x…` hex
    /// (extension — upstream's tokenizer has no hex), or a
    /// decimal integer, or a float (fraction/exponent). Integer
    /// overflow falls back to a float.
    fn parse_number(&mut self) -> Result<Variant, ParseError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        if self.bytes.get(self.pos..self.pos + 2) == Some(b"0x") {
            self.pos += 2;
            let digits = self.pos;
            while matches!(self.peek(), Some(c) if c.is_ascii_hexdigit()) {
                self.pos += 1;
            }
            if digits == self.pos {
                return Err(self.err("expected hex digits after `0x`"));
            }
            let text = std::str::from_utf8(&self.bytes[start..self.pos])
                .map_err(|_| self.err("invalid utf-8"))?;
            let negative = text.starts_with('-');
            let digits = text.trim_start_matches('-').trim_start_matches("0x");
            return i64::from_str_radix(digits, 16)
                .map(|v| Variant::from(if negative { -v } else { v }))
                .or_else(|_| {
                    f64::from_str(text)
                        .map(Variant::from)
                        .map_err(|_| self.err("invalid number"))
                });
        }
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            self.pos += 1;
        }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            // Any dot after digits enters the decimal state —
            // upstream's tokenizer does not require a digit after
            // the dot (`1.` is the float 1.0; `1.foo` leaves
            // `foo` as trailing garbage for the caller).
            is_float = true;
            self.pos += 1;
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            let mut lookahead = self.pos + 1;
            if matches!(self.bytes.get(lookahead), Some(b'+' | b'-')) {
                lookahead += 1;
            }
            if matches!(self.bytes.get(lookahead), Some(c) if c.is_ascii_digit()) {
                is_float = true;
                self.pos = lookahead;
                while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    self.pos += 1;
                }
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| self.err("invalid utf-8"))?;
        if text.is_empty() || text == "-" {
            return Err(self.err("expected number"));
        }
        if !is_float {
            if let Ok(v) = i64::from_str(text) {
                return Ok(Variant::from(v));
            }
        }
        f64::from_str(text)
            .map(Variant::from)
            .map_err(|_| self.err("invalid number"))
    }

    /// Quoted string. Escapes: upstream `\b \t \n \f \r` plus
    /// `\uXXXX` (4 hex) / `\UXXXXXX` (6 hex); the braced
    /// `\u{…}` form is a documented extension. Unknown escapes
    /// are errors (upstream's `default:` keeps the raw character —
    /// we reject, which is stricter and safer; documented).
    fn parse_string(&mut self) -> Result<GString, ParseError> {
        self.expect(b'"')?;
        let mut out = String::new();
        // Pending UTF-16 lead surrogate (0 = none); see
        // `push_string_code`.
        let mut prev: u32 = 0;
        loop {
            let c = match self.peek() {
                None => return Err(self.err("Unterminated string")),
                Some(c) => c,
            };
            self.pos += 1;
            match c {
                b'"' => {
                    self.check_no_pending_lead(prev)?;
                    return Ok(GString::from(out.as_str()));
                }
                b'\\' => {
                    let esc = self.peek().ok_or_else(|| self.err("unterminated escape"))?;
                    self.pos += 1;
                    match esc {
                        b'a' => out.push('\u{7}'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'v' => out.push('\u{b}'),
                        b'\\' => out.push('\\'),
                        b'"' => out.push('"'),
                        b'\'' => out.push('\''),
                        b'0' => out.push('\0'),
                        b'u' => {
                            if self.peek() == Some(b'{') {
                                // Extension: braced `\u{…}` (the
                                // slice-7a spelling; kept for compat).
                                self.pos += 1;
                                let start = self.pos;
                                while matches!(self.peek(), Some(c) if c.is_ascii_hexdigit()) {
                                    self.pos += 1;
                                }
                                let hex = std::str::from_utf8(&self.bytes[start..self.pos])
                                    .map_err(|_| self.err("invalid utf-8"))?;
                                self.expect(b'}')?;
                                let code = u32::from_str_radix(hex, 16)
                                    .map_err(|_| self.err("invalid unicode escape"))?;
                                // Extension form: direct codepoint
                                // push (no surrogate pairing — the
                                // braced spelling is ours, not
                                // upstream's).
                                out.push(
                                    char::from_u32(code)
                                        .ok_or_else(|| self.err("invalid code point"))?,
                                );
                            } else {
                                // Upstream `\uXXXX` (exactly 4 hex).
                                let code = self.read_hex(4)?;
                                self.push_string_code(&mut out, &mut prev, code)?;
                            }
                        }
                        b'U' => {
                            // Upstream `\UXXXXXX` (exactly 6 hex).
                            let code = self.read_hex(6)?;
                            self.push_string_code(&mut out, &mut prev, code)?;
                        }
                        // Upstream's `default:` keeps the escaped
                        // character verbatim (`\q` → `q`); mirror it
                        // instead of rejecting.
                        other => {
                            // Upstream routes verbatim escapes
                            // through the same surrogate check.
                            if other < 0x80 {
                                self.push_string_code(&mut out, &mut prev, u32::from(other))?;
                            } else {
                                self.check_no_pending_lead(prev)?;
                                let start = self.pos - 1;
                                let len = utf8_len(other);
                                let end = (start + len).min(self.bytes.len());
                                let chunk = std::str::from_utf8(&self.bytes[start..end])
                                    .map_err(|_| self.err("invalid utf-8 in string"))?;
                                out.push_str(chunk);
                                self.pos = end;
                            }
                        }
                    }
                }
                other => {
                    // Multi-byte UTF-8 sequences pass through intact.
                    // Raw text can never be a surrogate (UTF-8), so
                    // only a pending lead can fail here.
                    self.check_no_pending_lead(prev)?;
                    if other < 0x80 {
                        out.push(other as char);
                    } else {
                        let start = self.pos - 1;
                        let len = utf8_len(other);
                        let end = (start + len).min(self.bytes.len());
                        let chunk = std::str::from_utf8(&self.bytes[start..end])
                            .map_err(|_| self.err("invalid utf-8 in string"))?;
                        out.push_str(chunk);
                        self.pos = end;
                    }
                }
            }
        }
    }

    /// Exactly `n` hex digits (upstream `\u`/`\U` form).
    fn read_hex(&mut self, n: usize) -> Result<u32, ParseError> {
        let start = self.pos;
        for _ in 0..n {
            if !matches!(self.peek(), Some(c) if c.is_ascii_hexdigit()) {
                return Err(self.err("Malformed hex constant in string"));
            }
            self.pos += 1;
        }
        let hex = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| self.err("invalid utf-8"))?;
        u32::from_str_radix(hex, 16).map_err(|_| self.err("Malformed hex constant in string"))
    }

    fn parse_array(&mut self) -> Result<Variant, ParseError> {
        self.expect(b'[')?;
        let mut items = crate::array::Array::new();
        loop {
            self.skip_ws();
            if self.peek() == Some(b']') {
                self.pos += 1;
                break;
            }
            // Upstream checks `is_eof` at the loop top before the
            // token fetch, so a truncated array reports the array
            // context, not a generic value error.
            if self.peek().is_none() {
                return Err(self.err("Unexpected EOF while parsing array"));
            }
            items.push_back(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                // After a value only ',' is tolerated ('}' handled
                // above); EOF after a value lands here as well.
                None => return Err(self.err("Unexpected EOF while parsing array")),
                _ => return Err(self.err("Expected ','")),
            }
        }
        Ok(Variant::Array(items))
    }

    fn parse_dictionary(&mut self) -> Result<Variant, ParseError> {
        self.expect(b'{')?;
        let mut dict = crate::dictionary::Dictionary::new();
        loop {
            self.skip_ws();
            if self.peek() == Some(b'}') {
                self.pos += 1;
                break;
            }
            if self.peek().is_none() {
                return Err(self.err("Unexpected EOF while parsing dictionary"));
            }
            let key = self.parse_value()?;
            self.skip_ws();
            self.expect(b':')?;
            let value = self.parse_value()?;
            dict.set(key, value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                None => return Err(self.err("Unexpected EOF while parsing dictionary")),
                _ => return Err(self.err("Expected '}' or ','")),
            }
        }
        Ok(Variant::Dictionary(dict))
    }
}

/// Standard base64 decode with `=` padding (upstream
/// `CryptoCore::b64_decode` for the `PackedByteArray("…")` form).
fn base64_decode(input: &str) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let bytes = input.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.chunks(4) {
        let pad = chunk.iter().filter(|&&c| c == b'=').count();
        if pad > 2 {
            return None;
        }
        let mut acc = 0u32;
        let mut seen_pad = false;
        for (i, &c) in chunk.iter().enumerate() {
            if c == b'=' {
                // Padding only at the tail of the quad.
                if i < 2 {
                    return None;
                }
                seen_pad = true;
                continue;
            }
            if seen_pad {
                // Data after padding is malformed.
                return None;
            }
            acc = (acc << 6) | u32::from(val(c)?);
        }
        // Padded quads carry (4 - pad) * 6 bits; the low 2 * pad
        // bits are pad zeros that must be shifted off before the
        // `keep` output bytes are taken from the top (e.g.
        // "g==" → 12 bits → byte = acc >> 4).
        let keep = 3 - pad;
        let bits = (4 - pad) * 6;
        for k in 0..keep {
            let shift = bits - 8 * (k + 1);
            out.push(((acc >> shift) & 0xFF) as u8);
        }
    }
    Some(out)
}

fn utf8_len(first: u8) -> usize {
    match first {
        0x00..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        _ => 4,
    }
}
