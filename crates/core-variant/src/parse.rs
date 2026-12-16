//! Slice 7a: Variant literal parsing — a faithful *subset* of
//! upstream `variant_parser` (`core/variant/variant_parser.cpp`
//! @ `f2547cf`): tokenize + parse scalars (null/bool/int/float),
//! quoted strings with the upstream escape set, arrays,
//! dictionaries, and the `Vector2/3/4`(+`i`)/`Color`
//! constructors. Every other constructor or token shape fails
//! with an `unsupported …` [`ParseError`] and is deferred to 7b
//! (`RID`/`Basis`/`Transform*`/`Projection`/`Quaternion`/packed
//! arrays/callables, attribute access, expression operators) —
//! recorded in the port matrix; this module is NOT a complete
//! port. `StringName("…")`/`NodePath("…")` (single string
//! argument) are included.

use crate::variant::Variant;
use core_math::{Color, Vector2, Vector2i, Vector3, Vector3i, Vector4, Vector4i};
use core_string::GString;
use std::str::FromStr;

/// Parse failure with the byte offset where scanning stopped
/// (upstream `VariantParser::ParseError` carries a message +
/// line/column; a byte offset is the Rust-side equivalent).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Human-readable failure reason.
    pub message: String,
    /// Byte offset in the input where scanning stopped.
    pub position: usize,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (byte {})", self.message, self.position)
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
    /// See [`parse`]: one Variant literal, subset grammar
    /// (slice 7a — deferrals listed on the module).
    pub fn parse(text: &str) -> Result<Variant, ParseError> {
        parse(text)
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn err(&self, message: &str) -> ParseError {
        ParseError {
            message: message.to_string(),
            position: self.pos,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn expect(&mut self, byte: u8) -> Result<(), ParseError> {
        if self.peek() == Some(byte) {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.err(&format!("expected `{}`", byte as char)))
        }
    }

    /// Identifier run `[A-Za-z_][A-Za-z0-9_]*` (constructor names,
    /// `null`, `true`, `false`).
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
        self.skip_ws();
        match self.peek() {
            None => Err(self.err("unexpected end of input")),
            Some(b'"') => self.parse_string().map(Variant::from),
            Some(b'[') => self.parse_array(),
            Some(b'{') => self.parse_dictionary(),
            Some(c) if c == b'-' || c.is_ascii_digit() => self.parse_number(),
            Some(c) if c.is_ascii_alphabetic() || c == b'_' => self.parse_ident_value(),
            Some(c) => Err(self.err(&format!("unexpected character `{}`", c as char))),
        }
    }

    fn parse_ident_value(&mut self) -> Result<Variant, ParseError> {
        let name = self.ident()?;
        match name {
            "null" => Ok(Variant::Nil),
            "true" => Ok(Variant::from(true)),
            "false" => Ok(Variant::from(false)),
            // Constructors share the `Name(args)` shape.
            "Vector2" | "Vector2i" | "Vector3" | "Vector3i" | "Vector4" | "Vector4i" | "Color"
            | "StringName" | "NodePath" => self.parse_constructor(name),
            other => Err(ParseError {
                message: format!(
                    "unsupported constructor or literal `{other}` (slice 7a defers this)"
                ),
                position: self.pos,
            }),
        }
    }

    /// `Name(v1, v2, …)` for the slice-7a constructor set.
    fn parse_constructor(&mut self, name: &str) -> Result<Variant, ParseError> {
        self.expect(b'(')?;
        let mut args: Vec<Variant> = Vec::new();
        loop {
            self.skip_ws();
            if self.peek() == Some(b')') {
                self.pos += 1;
                break;
            }
            args.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b')') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(self.err("expected `,` or `)` in constructor")),
            }
        }
        let f = |v: &Variant, i: usize| -> Result<f32, ParseError> {
            match v {
                Variant::Float(x) => Ok(*x as f32),
                Variant::Int(x) => Ok(*x as f32),
                _ => Err(ParseError {
                    message: format!("constructor argument {i} must be a number"),
                    position: self.pos,
                }),
            }
        };
        let i = |v: &Variant, idx: usize| -> Result<i64, ParseError> {
            match v {
                Variant::Int(x) => Ok(*x),
                Variant::Float(x) if x.fract() == 0.0 => Ok(*x as i64),
                _ => Err(ParseError {
                    message: format!("constructor argument {idx} must be an integer"),
                    position: self.pos,
                }),
            }
        };
        let need = |args: &[Variant], n: usize| -> Result<(), ParseError> {
            if args.len() == n {
                Ok(())
            } else {
                Err(ParseError {
                    message: format!(
                        "constructor `{name}` expects {n} arguments, got {}",
                        args.len()
                    ),
                    position: self.pos,
                })
            }
        };
        match name {
            "Vector2" => {
                need(&args, 2)?;
                Ok(Variant::from(Vector2::new(
                    f(&args[0], 0)?,
                    f(&args[1], 1)?,
                )))
            }
            "Vector2i" => {
                need(&args, 2)?;
                Ok(Variant::from(Vector2i::new(
                    i(&args[0], 0)? as i32,
                    i(&args[1], 1)? as i32,
                )))
            }
            "Vector3" => {
                need(&args, 3)?;
                Ok(Variant::from(Vector3::new(
                    f(&args[0], 0)?,
                    f(&args[1], 1)?,
                    f(&args[2], 2)?,
                )))
            }
            "Vector3i" => {
                need(&args, 3)?;
                Ok(Variant::from(Vector3i::new(
                    i(&args[0], 0)? as i32,
                    i(&args[1], 1)? as i32,
                    i(&args[2], 2)? as i32,
                )))
            }
            "Vector4" => {
                need(&args, 4)?;
                Ok(Variant::from(Vector4::new(
                    f(&args[0], 0)?,
                    f(&args[1], 1)?,
                    f(&args[2], 2)?,
                    f(&args[3], 3)?,
                )))
            }
            "Vector4i" => {
                need(&args, 4)?;
                Ok(Variant::from(Vector4i::new(
                    i(&args[0], 0)? as i32,
                    i(&args[1], 1)? as i32,
                    i(&args[2], 2)? as i32,
                    i(&args[3], 3)? as i32,
                )))
            }
            // Single-string constructors: `StringName("x")`,
            // `NodePath("a/b")` (upstream text format).
            "StringName" | "NodePath" => {
                need(&args, 1)?;
                let text = match &args[0] {
                    Variant::String(g) => g.to_string(),
                    _ => {
                        return Err(ParseError {
                            message: format!("constructor `{name}` expects a string argument"),
                            position: self.pos,
                        })
                    }
                };
                if name == "StringName" {
                    Ok(Variant::from(core_string::StringName::from_str(
                        text.as_str(),
                    )))
                } else {
                    Ok(Variant::from(core_string::NodePath::from_str(
                        text.as_str(),
                    )))
                }
            }
            // upstream `Color(r, g, b[, a])` — alpha defaults to 1.
            "Color" => {
                if !(3..=4).contains(&args.len()) {
                    return Err(ParseError {
                        message: format!(
                            "constructor `Color` expects 3 or 4 arguments, got {}",
                            args.len()
                        ),
                        position: self.pos,
                    });
                }
                let a = if args.len() == 4 {
                    f(&args[3], 3)?
                } else {
                    1.0
                };
                Ok(Variant::from(Color::new(
                    f(&args[0], 0)?,
                    f(&args[1], 1)?,
                    f(&args[2], 2)?,
                    a,
                )))
            }
            _ => unreachable!("parse_ident_value gates the constructor set"),
        }
    }

    /// Number token: optional sign, then either `0x…` hex, or a
    /// decimal integer, or a float (fraction/exponent). Integer
    /// overflow falls back to a float (upstream `to_int` saturates
    /// differently; documented subset behavior).
    fn parse_number(&mut self) -> Result<Variant, ParseError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        // Hex integers: 0x…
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
            let digits = text.trim_start_matches('-').trim_start_matches("0x");
            return i64::from_str_radix(digits, 16)
                .map(|v| Variant::from(if text.starts_with('-') { -v } else { v }))
                .or_else(|_| {
                    // Fall back to float on overflow.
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
            // Only a float if digits follow the dot (`1.foo` is
            // not valid — upstream tokenizes `.name` separately).
            if matches!(self.bytes.get(self.pos + 1), Some(c) if c.is_ascii_digit()) {
                is_float = true;
                self.pos += 1;
                while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    self.pos += 1;
                }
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

    /// Quoted string with the upstream C escapes plus
    /// `\u{…}` code-point escapes.
    fn parse_string(&mut self) -> Result<GString, ParseError> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            let c = match self.peek() {
                None => return Err(self.err("unterminated string")),
                Some(c) => c,
            };
            self.pos += 1;
            match c {
                b'"' => return Ok(GString::from(out.as_str())),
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
                            // `\u{XXXX}` — upstream accepts the
                            // braced hex form.
                            self.expect(b'{')?;
                            let start = self.pos;
                            while matches!(self.peek(), Some(c) if c.is_ascii_hexdigit()) {
                                self.pos += 1;
                            }
                            let hex = std::str::from_utf8(&self.bytes[start..self.pos])
                                .map_err(|_| self.err("invalid utf-8"))?;
                            self.expect(b'}')?;
                            let code = u32::from_str_radix(hex, 16)
                                .map_err(|_| self.err("invalid unicode escape"))?;
                            out.push(
                                char::from_u32(code)
                                    .ok_or_else(|| self.err("invalid code point"))?,
                            );
                        }
                        other => {
                            return Err(ParseError {
                                message: format!("unknown escape `\\{}`", other as char),
                                position: self.pos,
                            })
                        }
                    }
                }
                other => {
                    // Multi-byte UTF-8 sequences pass through intact.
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

    fn parse_array(&mut self) -> Result<Variant, ParseError> {
        self.expect(b'[')?;
        let mut items = crate::array::Array::new();
        loop {
            self.skip_ws();
            if self.peek() == Some(b']') {
                self.pos += 1;
                break;
            }
            items.push_back(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(self.err("expected `,` or `]` in array")),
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
                _ => return Err(self.err("expected `,` or `}` in dictionary")),
            }
        }
        Ok(Variant::Dictionary(dict))
    }
}

fn utf8_len(first: u8) -> usize {
    match first {
        0x00..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        _ => 4,
    }
}
