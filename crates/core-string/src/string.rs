//! Godot `String` (UTF-32) port — storage, constructors, comparisons,
//! search, and encoding conversions (upstream `core/string/ustring.h` /
//! `ustring.cpp` @ `f2547cf`).

use crate::ucaps;

/// Error codes mirroring Godot's `Error` for the string conversion
/// APIs (upstream `ERR_INVALID_DATA` / `ERR_PARSE_ERROR` /
/// `ERR_INVALID_PARAMETER`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Success (upstream `OK`).
    Ok,
    /// Input data invalid (upstream `ERR_INVALID_DATA`).
    InvalidData,
    /// Input could not be parsed (upstream `ERR_PARSE_ERROR`).
    ParseError,
    /// Parameter out of range (upstream `ERR_INVALID_PARAMETER`).
    InvalidParameter,
}

/// Replacement character inserted for invalid sequences (upstream
/// `String::_replacement_char` = `0xfffd`).
const REPLACEMENT_CHAR: u32 = 0xfffd;

/// Godot `String`: a UTF-32 code-unit array with value semantics.
///
/// Upstream stores `char32_t` in a copy-on-write `CowData` with a
/// trailing NUL; the port keeps a plain `Vec<u32>` without the NUL
/// (all value-level behavior — `length()`, comparisons, indexing —
/// is identical; only the C-pointer `size()`/`get_data()` contract is
/// not exposed).
#[derive(Debug, Clone, Default)]
pub struct GString {
    pub(crate) data: Vec<u32>,
}

/// Godot `CharString`: NUL-free byte buffer holding a UTF-8 (or
/// ASCII/latin1) encoding (upstream `CharStringT<char>`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CharString {
    data: Vec<u8>,
}

/// Godot `Char16String`: UTF-16 code-unit buffer (upstream
/// `CharStringT<char16_t>`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Char16String {
    data: Vec<u16>,
}

impl GString {
    /// The empty string (upstream `String::EMPTY`).
    pub fn empty() -> &'static GString {
        use std::sync::OnceLock;
        static EMPTY: OnceLock<GString> = OnceLock::new();
        EMPTY.get_or_init(GString::default)
    }

    /// Builds a string from raw UTF-32 code units (no validation —
    /// upstream `append_utf32_unchecked`).
    pub fn from_utf32_unchecked(units: &[u32]) -> GString {
        GString {
            data: units.to_vec(),
        }
    }

    /// Builds a string from UTF-32 code units, replacing invalid
    /// scalars (lone surrogates / > 0x10ffff) with U+FFFD
    /// (upstream `append_utf32`).
    pub fn utf32(units: &[u32]) -> GString {
        let mut out = Vec::with_capacity(units.len());
        for &c in units {
            if c > 0x10FFFF || (0xD800..=0xDFFF).contains(&c) {
                out.push(REPLACEMENT_CHAR);
            } else {
                out.push(c);
            }
        }
        GString { data: out }
    }

    /// Decodes a UTF-8 byte slice (upstream `String::utf8` static).
    pub fn utf8(bytes: &[u8]) -> GString {
        let mut s = GString::default();
        let _ = s.append_utf8(bytes);
        s
    }

    /// Decodes UTF-16 code units (upstream `String::utf16` static).
    pub fn utf16(units: &[u16]) -> GString {
        let mut s = GString::default();
        let _ = s.append_utf16(units, true);
        s
    }

    /// Builds a string from a Rust `&str` (always valid UTF-8; maps
    /// one `char` → one `char32_t`, matching upstream latin1/utf8
    /// paths for ASCII and the UTF-8 decoder for the rest).
    pub fn from_str(s: &str) -> GString {
        GString {
            data: s.chars().map(|c| c as u32).collect(),
        }
    }

    /// Single-character string (upstream `String::chr`): invalid
    /// scalars (lone surrogates / > 0x10FFFF) become U+FFFD via the
    /// validating `append_utf32` path.
    pub fn chr(p_char: u32) -> GString {
        let mut s = GString::default();
        let _ = s.append_utf32(&[p_char]);
        s
    }

    /// Number of characters excluding any terminator
    /// (upstream `length()`).
    pub fn length(&self) -> i64 {
        self.data.len() as i64
    }

    /// True when the string has no characters (upstream `is_empty`).
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Character at `index`; out-of-range reads yield 0 (upstream
    /// `operator[]` returns the null sentinel at `size()`; the port
    /// clamps all out-of-range reads to 0 / returns `None` from
    /// [`GString::get`]).
    pub fn get(&self, index: i64) -> Option<u32> {
        if index < 0 {
            return None;
        }
        self.data.get(index as usize).copied()
    }

    /// Sets the character at `index` (upstream `set`); no-op when
    /// out of range.
    pub fn set(&mut self, index: i64, p_elem: u32) {
        if let Some(slot) = self.data.get_mut(index as usize) {
            *slot = p_elem;
        }
    }

    /// Removes the character at `index` (upstream `remove_at`);
    /// no-op when out of range.
    pub fn remove_at(&mut self, index: i64) {
        if index >= 0 && (index as usize) < self.data.len() {
            self.data.remove(index as usize);
        }
    }

    /// Clears the string (upstream `clear`).
    pub fn clear(&mut self) {
        self.data.clear();
    }

    /// Borrowed view of the code units (upstream `ptr()` /
    /// `span()`; excludes any terminator).
    pub fn span(&self) -> &[u32] {
        &self.data
    }

    /// Appends UTF-32 units with validation (upstream
    /// `append_utf32`); returns `Err` when any unit was replaced.
    pub fn append_utf32(&mut self, p_cstr: &[u32]) -> Result<(), Error> {
        let mut result = Ok(());
        for &c in p_cstr {
            if c > 0x10FFFF || (0xD800..=0xDFFF).contains(&c) {
                self.data.push(REPLACEMENT_CHAR);
                result = Err(Error::InvalidData);
            } else {
                self.data.push(c);
            }
        }
        result
    }

    /// Appends UTF-32 units without validation (upstream
    /// `append_utf32_unchecked`).
    pub fn append_utf32_unchecked(&mut self, p_span: &[u32]) {
        self.data.extend_from_slice(p_span);
    }

    /// Appends a latin1 byte range (upstream `append_latin1`):
    /// bytes map 1:1 to code points.
    pub fn append_latin1(&mut self, p_cstr: &[u8]) {
        self.data.extend(p_cstr.iter().map(|&b| b as u32));
    }

    /// Builds a string from a latin1 byte range (upstream
    /// `String::latin1` static).
    pub fn latin1(p_cstr: &[u8]) -> GString {
        let mut s = GString::default();
        s.append_latin1(p_cstr);
        s
    }

    /// Appends an ASCII byte range (upstream `append_ascii`):
    /// bytes > 127 are replaced with U+FFFD and `Err` is returned.
    pub fn append_ascii(&mut self, p_range: &[u8]) -> Result<(), Error> {
        let mut result = Ok(());
        for &b in p_range {
            if b > 127 {
                self.data.push(REPLACEMENT_CHAR);
                result = Err(Error::InvalidData);
            } else {
                self.data.push(b as u32);
            }
        }
        result
    }

    /// Builds a string from an ASCII byte range (upstream
    /// `String::ascii` static).
    pub fn ascii(p_range: &[u8]) -> GString {
        let mut s = GString::default();
        let _ = s.append_ascii(p_range);
        s
    }

    /// Appends a UTF-8 byte slice (upstream `append_utf8`): BOM is
    /// skipped; malformed sequences become U+FFFD with the upstream
    /// consumption sizes (including the 3.9 truncated-sequence rule).
    /// Embedded NUL bytes stop the scan (upstream `*ptrtmp` loop).
    pub fn append_utf8(&mut self, p_utf8: &[u8]) -> Result<(), Error> {
        if p_utf8.is_empty() {
            return Ok(());
        }

        // HANDLE BOM (Byte Order Mark)
        let mut bytes = p_utf8;
        if bytes.len() >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF {
            bytes = &bytes[3..];
        }

        let mut result = Ok(());
        let mut i = 0usize;
        while i < bytes.len() && bytes[i] != 0 {
            let c = bytes[i];
            let mut unicode = REPLACEMENT_CHAR;
            let mut size = 1usize;

            if c & 0b1000_0000 == 0 {
                unicode = c as u32;
                if unicode > 0x7F {
                    unicode = REPLACEMENT_CHAR;
                    result = Err(Error::InvalidData);
                }
            } else if c & 0b1110_0000 == 0b1100_0000 {
                if i + 1 >= bytes.len() {
                    result = Err(Error::InvalidData);
                } else {
                    let c2 = bytes[i + 1];
                    if c2 & 0b1100_0000 == 0b1000_0000 {
                        unicode = (((c & 0b0001_1111) as u32) << 6) | ((c2 & 0b0011_1111) as u32);
                        if unicode < 0x80 {
                            unicode = REPLACEMENT_CHAR;
                            result = Err(Error::InvalidData);
                        } else if unicode > 0x7FF {
                            unicode = REPLACEMENT_CHAR;
                            result = Err(Error::InvalidData);
                        } else {
                            size = 2;
                        }
                    } else {
                        result = Err(Error::InvalidData);
                    }
                }
            } else if c & 0b1111_0000 == 0b1110_0000 {
                let range_min: u8 = if c == 0xE0 { 0xA0 } else { 0x80 };
                let range_max: u8 = if c == 0xED { 0x9F } else { 0xBF };
                let c2 = if i + 1 < bytes.len() { bytes[i + 1] } else { 0 };
                let c3 = if i + 2 < bytes.len() { bytes[i + 2] } else { 0 };
                let c2_valid = c2 != 0 && c2 >= range_min && c2 <= range_max;
                let c3_valid = c3 != 0 && (c3 & 0b1100_0000) == 0b1000_0000;

                if c2_valid && c3_valid {
                    unicode = (((c & 0b0000_1111) as u32) << 12)
                        | (((c2 & 0b0011_1111) as u32) << 6)
                        | ((c3 & 0b0011_1111) as u32);
                    if unicode < 0x800 {
                        unicode = REPLACEMENT_CHAR;
                        result = Err(Error::InvalidData);
                    } else if unicode > 0xFFFF {
                        unicode = REPLACEMENT_CHAR;
                        result = Err(Error::InvalidData);
                    } else {
                        size = 3;
                    }
                } else {
                    // Unicode 3.9: a truncated 3-byte sequence whose
                    // third byte exists but is not a continuation
                    // consumes TWO bytes as one U+FFFD; otherwise the
                    // bad leading byte alone is consumed.
                    if c2 != 0 && c2_valid && c3 != 0 {
                        size = 2;
                    }
                    result = Err(Error::InvalidData);
                }
            } else if c & 0b1111_1000 == 0b1111_0000 {
                let range_min: u8 = if c == 0xF0 { 0x90 } else { 0x80 };
                let range_max: u8 = if c == 0xF4 { 0x8F } else { 0xBF };
                let c2 = if i + 1 < bytes.len() { bytes[i + 1] } else { 0 };
                let c3 = if i + 2 < bytes.len() { bytes[i + 2] } else { 0 };
                let c4 = if i + 3 < bytes.len() { bytes[i + 3] } else { 0 };
                let c2_valid = c2 != 0 && c2 >= range_min && c2 <= range_max;
                let c3_valid = c3 != 0 && (c3 & 0b1100_0000) == 0b1000_0000;
                let c4_valid = c4 != 0 && (c4 & 0b1100_0000) == 0b1000_0000;

                if c2_valid && c3_valid && c4_valid {
                    unicode = (((c & 0b0000_0111) as u32) << 18)
                        | (((c2 & 0b0011_1111) as u32) << 12)
                        | (((c3 & 0b0011_1111) as u32) << 6)
                        | ((c4 & 0b0011_1111) as u32);
                    if unicode < 0x10000 {
                        unicode = REPLACEMENT_CHAR;
                        result = Err(Error::InvalidData);
                    } else if unicode > 0x10FFFF {
                        unicode = REPLACEMENT_CHAR;
                        result = Err(Error::InvalidData);
                    } else {
                        size = 4;
                    }
                } else {
                    // Truncated-sequence rule (Unicode 3.9): consume
                    // the longest prefix whose last byte is present
                    // but malformed (2 or 3 bytes → one U+FFFD).
                    if c2 != 0 && c2_valid {
                        if c3 == 0 {
                            // Missing continuation byte.
                        } else if !c3_valid {
                            size = 2;
                        } else if c4 == 0 {
                            // Missing continuation byte.
                        } else {
                            size = 3;
                        }
                    }
                    result = Err(Error::InvalidData);
                }
            } else {
                // Invalid UTF-8 leading byte.
                result = Err(Error::InvalidData);
            }

            self.data.push(unicode);
            i += size;
        }
        result
    }

    /// Encodes to UTF-8 (upstream `CharString String::utf8()`),
    /// including the upstream 5/6-byte over-long forms for exotic
    /// code points and the U+FFFD fallback above 0x7fffffff.
    pub fn to_utf8(&self) -> CharString {
        let mut out: Vec<u8> = Vec::with_capacity(self.data.len());
        for &c in &self.data {
            if c <= 0x7F {
                out.push(c as u8);
            } else if c <= 0x7FF {
                out.push((0xC0 | ((c >> 6) & 0x1F)) as u8);
                out.push((0x80 | (c & 0x3F)) as u8);
            } else if c <= 0xFFFF {
                out.push((0xE0 | ((c >> 12) & 0x0F)) as u8);
                out.push((0x80 | ((c >> 6) & 0x3F)) as u8);
                out.push((0x80 | (c & 0x3F)) as u8);
            } else if c <= 0x001F_FFFF {
                out.push((0xF0 | ((c >> 18) & 0x07)) as u8);
                out.push((0x80 | ((c >> 12) & 0x3F)) as u8);
                out.push((0x80 | ((c >> 6) & 0x3F)) as u8);
                out.push((0x80 | (c & 0x3F)) as u8);
            } else if c <= 0x03FF_FFFF {
                out.push((0xF8 | ((c >> 24) & 0x03)) as u8);
                out.push((0x80 | ((c >> 18) & 0x3F)) as u8);
                out.push((0x80 | ((c >> 12) & 0x3F)) as u8);
                out.push((0x80 | ((c >> 6) & 0x3F)) as u8);
                out.push((0x80 | (c & 0x3F)) as u8);
            } else if c <= 0x7FFF_FFFF {
                out.push((0xFC | ((c >> 30) & 0x01)) as u8);
                out.push((0x80 | ((c >> 24) & 0x3F)) as u8);
                out.push((0x80 | ((c >> 18) & 0x3F)) as u8);
                out.push((0x80 | ((c >> 12) & 0x3F)) as u8);
                out.push((0x80 | ((c >> 6) & 0x3F)) as u8);
                out.push((0x80 | (c & 0x3F)) as u8);
            } else {
                // Non scalar value: emit UTF-8 of U+FFFD.
                out.push(0xEF);
                out.push(0xBF);
                out.push(0xBD);
            }
        }
        CharString { data: out }
    }

    /// Appends a UTF-16 code-unit slice (upstream `append_utf16`):
    /// BOM (`0xFEFF`/`0xFFFE`) selects byte order, surrogate pairs
    /// decode to scalar values, unpaired surrogates are stored as-is
    /// (upstream keeps the raw code unit) and flag `Err`.
    pub fn append_utf16(
        &mut self,
        p_utf16: &[u16],
        p_default_little_endian: bool,
    ) -> Result<(), Error> {
        if p_utf16.is_empty() {
            return Ok(());
        }

        let mut byteswap = !p_default_little_endian;
        let mut units = p_utf16;

        // HANDLE BOM (Byte Order Mark)
        let first = units[0];
        let mut has_bom = false;
        if first == 0xFEFF {
            has_bom = true;
            byteswap = false;
        } else if first == 0xFFFE {
            has_bom = true;
            byteswap = true;
        }
        if has_bom {
            units = &units[1..];
        }

        let swap16 = |v: u16| -> u16 { v.swap_bytes() };
        let mut decode_error = false;

        // Pass 1: count output size (upstream two-pass).
        let mut str_size: i64 = 0;
        {
            let mut skip = false;
            for &u in units {
                if u == 0 {
                    break;
                }
                let c = if byteswap { swap16(u) } else { u } as u32;
                if c & 0xFFFF_FC00 == 0xD800 {
                    // lead surrogate
                    if skip {
                        decode_error = true;
                    }
                    skip = true;
                } else if c & 0xFFFF_FC00 == 0xDC00 {
                    // trail surrogate
                    if skip {
                        str_size -= 1;
                    } else {
                        decode_error = true;
                    }
                    skip = false;
                } else {
                    skip = false;
                }
                str_size += 1;
            }
            if skip {
                decode_error = true;
            }
        }

        if str_size == 0 {
            // Upstream returns OK here even when a decode error was
            // flagged (empty output wins).
            self.data.clear();
            return Ok(());
        }

        // Pass 2: decode.
        let mut out: Vec<u32> = Vec::with_capacity(str_size as usize);
        let mut skip = false;
        let mut c_prev: u32 = 0;
        let mut cstr_size = units.iter().take_while(|&&u| u != 0).count();
        for &u in units.iter() {
            if cstr_size == 0 {
                break;
            }
            let c = if byteswap { swap16(u) } else { u } as u32;
            if c & 0xFFFF_FC00 == 0xD800 {
                // lead surrogate
                if skip {
                    out.push(c_prev); // unpaired, store as is
                }
                skip = true;
            } else if c & 0xFFFF_FC00 == 0xDC00 {
                // trail surrogate
                if skip {
                    // decode pair
                    out.push((c_prev << 10) + c - ((0xD800u32 << 10) + 0xDC00 - 0x10000));
                } else {
                    out.push(c); // unpaired, store as is
                }
                skip = false;
            } else {
                out.push(c);
                skip = false;
            }
            cstr_size -= 1;
            c_prev = c;
        }
        if skip {
            out.push(c_prev);
        }

        self.data.extend(out);
        if decode_error {
            Err(Error::ParseError)
        } else {
            Ok(())
        }
    }

    /// Encodes to UTF-16 (upstream `Char16String String::utf16()`).
    pub fn to_utf16(&self) -> Char16String {
        let mut out: Vec<u16> = Vec::with_capacity(self.data.len());
        for &c in &self.data {
            if c <= 0xFFFF {
                out.push(c as u16);
            } else if c <= 0x10FFFF {
                let v = c - 0x10000;
                out.push((0xD800 + (v >> 10)) as u16);
                out.push((0xDC00 + (v & 0x3FF)) as u16);
            } else {
                out.push(REPLACEMENT_CHAR as u16);
            }
        }
        Char16String { data: out }
    }

    /// UTF-8 byte vector (upstream `to_utf8_buffer`).
    pub fn to_utf8_buffer(&self) -> Vec<u8> {
        self.to_utf8().as_bytes().to_vec()
    }

    /// ASCII/latin1 byte vector — one byte per code unit, truncating
    /// values > 255 (upstream `to_ascii_buffer` drops non-ASCII).
    pub fn to_ascii_buffer(&self) -> Vec<u8> {
        self.data
            .iter()
            .map(|&c| if c <= 0xFF { c as u8 } else { 0 })
            .collect()
    }

    /// Character at `index` (upstream `unicode_at`); 0 when out of
    /// range.
    pub fn unicode_at(&self, idx: i64) -> u32 {
        self.get(idx).unwrap_or(0)
    }

    // ------------------------------------------------------------------
    // Comparisons
    // ------------------------------------------------------------------

    /// Case-sensitive equality (upstream `operator==`).
    pub fn eq_str(&self, other: &GString) -> bool {
        self.data == other.data
    }

    /// Lexicographic compare on code units (upstream `str_compare`
    /// used by `operator<`).
    pub fn cmp_str(&self, other: &GString) -> std::cmp::Ordering {
        self.data.cmp(&other.data)
    }

    /// Case-sensitive compare returning -1/0/1 (upstream
    /// `casecmp_to`).
    pub fn casecmp_to(&self, p_str: &GString) -> i8 {
        if self.is_empty() && p_str.is_empty() {
            return 0;
        }
        if self.is_empty() {
            return -1;
        }
        if p_str.is_empty() {
            return 1;
        }
        let mut this = self.data.iter();
        let mut that = p_str.data.iter();
        loop {
            match (this.next(), that.next()) {
                (None, None) => return 0,
                (None, Some(_)) => return -1,
                (Some(_), None) => return 1,
                (Some(a), Some(b)) => {
                    if a < b {
                        return -1;
                    } else if a > b {
                        return 1;
                    }
                }
            }
        }
    }

    /// Case-insensitive compare returning -1/0/1 (upstream
    /// `nocasecmp_to`, via the `ucaps` upper mapping).
    pub fn nocasecmp_to(&self, p_str: &GString) -> i8 {
        if self.is_empty() && p_str.is_empty() {
            return 0;
        }
        if self.is_empty() {
            return -1;
        }
        if p_str.is_empty() {
            return 1;
        }
        let mut this = self.data.iter();
        let mut that = p_str.data.iter();
        loop {
            match (this.next(), that.next()) {
                (None, None) => return 0,
                (None, Some(_)) => return -1,
                (Some(_), None) => return 1,
                (Some(a), Some(b)) => {
                    let ua = ucaps::find_upper(*a);
                    let ub = ucaps::find_upper(*b);
                    if ua < ub {
                        return -1;
                    } else if ua > ub {
                        return 1;
                    }
                }
            }
        }
    }

    /// Natural (numeric-aware) case-sensitive compare (upstream
    /// `naturalcasecmp_to`).
    pub fn naturalcasecmp_to(&self, p_str: &GString) -> i8 {
        naturalcasecmp_to_base(&self.data, &p_str.data, false)
    }

    /// Natural case-insensitive compare (upstream
    /// `naturalnocasecmp_to`).
    pub fn naturalnocasecmp_to(&self, p_str: &GString) -> i8 {
        naturalcasecmp_to_base(&self.data, &p_str.data, true)
    }

    /// File-name natural compare: `_` sorts before everything except
    /// `.` (upstream `filecasecmp_to`).
    pub fn filecasecmp_to(&self, p_str: &GString) -> i8 {
        let (a, i, j) = file_cmp_common(&self.data, &p_str.data);
        if a != 0 {
            return a;
        }
        naturalcasecmp_to_base_from(&self.data, &p_str.data, i, j, false)
    }

    /// File-name natural compare, case-insensitive (upstream
    /// `filenocasecmp_to`).
    pub fn filenocasecmp_to(&self, p_str: &GString) -> i8 {
        let (a, i, j) = file_cmp_common(&self.data, &p_str.data);
        if a != 0 {
            return a;
        }
        naturalcasecmp_to_base_from(&self.data, &p_str.data, i, j, true)
    }

    // ------------------------------------------------------------------
    // Search
    // ------------------------------------------------------------------

    /// First index of `p_str` at or after `p_from`, or -1 (upstream
    /// `find`). Negative `p_from` counts from the end like upstream.
    pub fn find(&self, p_str: &GString, p_from: i64) -> i64 {
        let str_len = p_str.length();
        let len = self.length();
        let mut from = p_from;
        if from < 0 {
            from = len - str_len + from + 1;
        }
        if from < 0 || from > len - str_len || p_str.is_empty() {
            return -1;
        }
        if str_len == 1 {
            return self.find_char(p_str.data[0], from);
        }
        find_sequence(&self.data, &p_str.data, from as usize)
    }

    /// Convenience: `find` starting at 0.
    pub fn find_from(&self, p_str: &GString) -> i64 {
        self.find(p_str, 0)
    }

    /// First index of `p_char` at or after `p_from`, or -1 (upstream
    /// `find_char`). Negative `p_from` counts from the end.
    pub fn find_char(&self, p_char: u32, p_from: i64) -> i64 {
        let mut from = p_from;
        if from < 0 {
            from = self.length() + from;
        }
        if from < 0 || from >= self.length() {
            return -1;
        }
        self.data[from as usize..]
            .iter()
            .position(|&c| c == p_char)
            .map(|p| p as i64 + from)
            .unwrap_or(-1)
    }

    /// Case-insensitive `find` (upstream `findn`).
    pub fn findn(&self, p_str: &GString, p_from: i64) -> i64 {
        let str_len = p_str.length();
        let len = self.length();
        let mut from = p_from;
        if from < 0 {
            from = len - str_len + from + 1;
        }
        if from < 0 || from > len - str_len || p_str.is_empty() {
            return -1;
        }
        let mut i = from;
        while i <= len - str_len {
            if strings_equal_lower(&self.data[i as usize..], &p_str.data, str_len as usize) {
                return i;
            }
            i += 1;
        }
        -1
    }

    /// Last index of `p_str` at or before `p_from`, or -1 (upstream
    /// `rfind`). The default `p_from = -1` starts at the last
    /// possible position.
    pub fn rfind(&self, p_str: &GString, p_from: i64) -> i64 {
        let str_len = p_str.length();
        let len = self.length();
        let mut from = p_from;
        if from < 0 {
            from = len - str_len + from + 1;
        }
        if from < 0 || from > len - str_len || p_str.is_empty() {
            return -1;
        }
        if str_len == 1 {
            return self.rfind_char(p_str.data[0], from);
        }
        rfind_sequence(&self.data, &p_str.data, from as usize)
    }

    /// Last index of `p_char` at or before `p_from`, or -1 (upstream
    /// `rfind_char`). Negative `p_from` counts from the end.
    pub fn rfind_char(&self, p_char: u32, p_from: i64) -> i64 {
        let mut from = p_from;
        if from < 0 {
            from = self.length() + from;
        }
        if from < 0 || from >= self.length() {
            return -1;
        }
        let end = from as usize + 1;
        self.data[..end]
            .iter()
            .rposition(|&c| c == p_char)
            .map(|p| p as i64)
            .unwrap_or(-1)
    }

    /// Case-insensitive `rfind` (upstream `rfindn`).
    pub fn rfindn(&self, p_str: &GString, p_from: i64) -> i64 {
        let str_len = p_str.length();
        let len = self.length();
        let mut from = p_from;
        if from < 0 {
            from = len - str_len + from + 1;
        }
        if from < 0 || from > len - str_len || p_str.is_empty() {
            return -1;
        }
        let mut i = from;
        while i >= 0 {
            if strings_equal_lower(&self.data[i as usize..], &p_str.data, str_len as usize) {
                return i;
            }
            i -= 1;
        }
        -1
    }

    /// First index matching any key (upstream `findmk`); the matched
    /// key index is returned through `r_key` when provided.
    pub fn findmk(&self, p_keys: &[GString], p_from: i64, r_key: Option<&mut i64>) -> i64 {
        if p_from < 0 || p_keys.is_empty() || self.is_empty() {
            return -1;
        }
        let len = self.length();
        let mut i = p_from;
        while i < len {
            for (k, key) in p_keys.iter().enumerate() {
                let str_len = key.length();
                if i + str_len > len {
                    continue;
                }
                if self.data[i as usize..(i + str_len) as usize] == key.data {
                    if let Some(slot) = r_key.as_deref_mut() {
                        *slot = k as i64;
                    }
                    return i;
                }
            }
            i += 1;
        }
        -1
    }

    /// True when `p_str` occurs (upstream `contains`).
    pub fn contains(&self, p_str: &GString) -> bool {
        self.find(p_str, 0) != -1
    }

    /// True when `p_chr` occurs (upstream `contains_char`).
    pub fn contains_char(&self, p_chr: u32) -> bool {
        self.find_char(p_chr, 0) != -1
    }

    /// True when `p_str` occurs, case-insensitive (upstream
    /// `containsn`).
    pub fn containsn(&self, p_str: &GString) -> bool {
        self.findn(p_str, 0) != -1
    }

    /// Code-unit djb2 hash (upstream `String::hash()` — note: this
    /// variant ADDS the character, unlike `hashfuncs.h::hash_djb2`
    /// which XORs; both are reproduced upstream).
    pub fn hash(&self) -> u32 {
        let mut hashv: u32 = 5381;
        for &c in &self.data {
            hashv = hashv.wrapping_mul(33).wrapping_add(c);
        }
        hashv
    }

    /// Static djb2 hash over a code-unit slice (upstream
    /// `String::hash(cstr, len)`).
    pub fn hash_slice(units: &[u32]) -> u32 {
        let mut hashv: u32 = 5381;
        for &c in units {
            hashv = hashv.wrapping_mul(33).wrapping_add(c);
        }
        hashv
    }

    /// Static djb2 hash over bytes (upstream `String::hash(char*,
    /// len)` — byte values are zero-extended).
    pub fn hash_bytes(bytes: &[u8]) -> u32 {
        let mut hashv: u32 = 5381;
        for &b in bytes {
            hashv = hashv.wrapping_mul(33).wrapping_add(b as u32);
        }
        hashv
    }

    /// Hex-encode a byte buffer (upstream `hex_encode_buffer`).
    pub fn hex_encode_buffer(p_buffer: &[u8]) -> GString {
        const HEX: [u8; 16] = *b"0123456789abcdef";
        let mut out = Vec::with_capacity(p_buffer.len() * 2);
        for &b in p_buffer {
            out.push(HEX[(b >> 4) as usize] as u32);
            out.push(HEX[(b & 0xF) as usize] as u32);
        }
        GString { data: out }
    }
}

impl PartialEq for GString {
    fn eq(&self, other: &Self) -> bool {
        self.data == other.data
    }
}
impl Eq for GString {}

impl PartialOrd for GString {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for GString {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.data.cmp(&other.data)
    }
}

impl std::ops::Add<GString> for GString {
    type Output = GString;
    fn add(mut self, rhs: GString) -> GString {
        self.data.extend_from_slice(&rhs.data);
        self
    }
}

impl std::ops::Add<&GString> for GString {
    type Output = GString;
    fn add(mut self, rhs: &GString) -> GString {
        self.data.extend_from_slice(&rhs.data);
        self
    }
}

impl std::hash::Hash for GString {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.data.hash(state);
    }
}

impl From<&str> for GString {
    fn from(s: &str) -> Self {
        GString::from_str(s)
    }
}

impl std::fmt::Display for GString {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for &c in &self.data {
            write!(f, "{}", char::from_u32(c).unwrap_or(char::REPLACEMENT_CHARACTER))?;
        }
        Ok(())
    }
}

impl std::ops::Index<i64> for GString {
    type Output = u32;
    fn index(&self, index: i64) -> &u32 {
        static NULL: u32 = 0;
        if index < 0 || index as usize >= self.data.len() {
            &NULL
        } else {
            &self.data[index as usize]
        }
    }
}

impl CharString {
    /// Number of bytes excluding any terminator (upstream
    /// `CharString::length`).
    pub fn length(&self) -> i64 {
        self.data.len() as i64
    }

    /// True when empty (upstream `CharString::is_empty`).
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Borrowed bytes (upstream `get_data` / `ptr`).
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }

    /// Decodes as UTF-8 with replacement (lossy) — convenience over
    /// the raw bytes.
    pub fn to_string_lossy(&self) -> String {
        String::from_utf8_lossy(&self.data).into_owned()
    }
}

impl Char16String {
    /// Number of code units excluding any terminator (upstream
    /// `Char16String::length`).
    pub fn length(&self) -> i64 {
        self.data.len() as i64
    }

    /// True when empty (upstream `Char16String::is_empty`).
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Borrowed UTF-16 code units (upstream `get_data` / `ptr`).
    pub fn as_units(&self) -> &[u16] {
        &self.data
    }
}

// ---------------------------------------------------------------------------
// Internal helpers (upstream static functions)
// ---------------------------------------------------------------------------

/// Forward substring search (upstream `Span::find_sequence`).
fn find_sequence(haystack: &[u32], needle: &[u32], from: usize) -> i64 {
    if needle.is_empty() || from > haystack.len() {
        return -1;
    }
    let last = haystack.len() - needle.len();
    let mut i = from;
    while i <= last {
        if &haystack[i..i + needle.len()] == needle {
            return i as i64;
        }
        i += 1;
    }
    -1
}

/// Backward substring search starting at `from` (upstream
/// `Span::rfind_sequence`).
fn rfind_sequence(haystack: &[u32], needle: &[u32], from: usize) -> i64 {
    if needle.is_empty() || from > haystack.len() {
        return -1;
    }
    let last = haystack.len() - needle.len();
    let mut i = from.min(last);
    loop {
        if &haystack[i..i + needle.len()] == needle {
            return i as i64;
        }
        if i == 0 {
            break;
        }
        i -= 1;
    }
    -1
}

/// Case-insensitive prefix equality of `needle_len` units (upstream
/// `strings_equal_lower`).
fn strings_equal_lower(src: &[u32], needle: &[u32], needle_len: usize) -> bool {
    if src.len() < needle_len {
        return false;
    }
    (0..needle_len).all(|i| ucaps::find_upper(src[i]) == ucaps::find_upper(needle[i]))
}

/// Digit run comparison for natural sorting (upstream
/// `natural_cmp_common`): compares numeric runs by length after
/// stripping leading zeros, then lexicographically.
fn natural_cmp_common(this: &[u32], that: &[u32]) -> (i8, usize, usize) {
    let mut ti = 0usize;
    let mut th = 0usize;
    while ti < this.len() && crate::char_utils::is_digit(this[ti]) {
        ti += 1;
    }
    while th < that.len() && crate::char_utils::is_digit(that[th]) {
        th += 1;
    }
    let mut this_start = 0usize;
    let mut that_start = 0usize;
    while this_start < ti && this[this_start] == b'0' as u32 {
        this_start += 1;
    }
    while that_start < th && that[that_start] == b'0' as u32 {
        that_start += 1;
    }
    let this_len = ti - this_start;
    let that_len = th - that_start;
    if this_len < that_len {
        return (-1, ti, th);
    } else if this_len > that_len {
        return (1, ti, th);
    }
    let mut a = this_start;
    let mut b = that_start;
    while a < ti && b < th {
        if this[a] < that[b] {
            return (-1, ti, th);
        } else if this[a] > that[b] {
            return (1, ti, th);
        }
        a += 1;
        b += 1;
    }
    (0, ti, th)
}

/// Natural compare core (upstream `naturalcasecmp_to_base` /
/// `naturalnocasecmp_to_base`).
fn naturalcasecmp_to_base(this: &[u32], that: &[u32], case_insensitive: bool) -> i8 {
    naturalcasecmp_to_base_from(this, that, 0, 0, case_insensitive)
}

/// Natural compare starting at `(i, j)` (used by the file-name
/// comparators after the leading-`_` pass advances both strings).
fn naturalcasecmp_to_base_from(
    this: &[u32],
    that: &[u32],
    mut i: usize,
    mut j: usize,
    case_insensitive: bool,
) -> i8 {
    let map = |c: u32| -> u32 {
        if case_insensitive {
            ucaps::find_upper(c)
        } else {
            c
        }
    };

    // Leading '.' handling (upstream loop).
    while (i < this.len() && this[i] == b'.' as u32) || (j < that.len() && that[j] == b'.' as u32) {
        if !(i < this.len() && this[i] == b'.' as u32) {
            return 1;
        }
        i += 1;
        if !(j < that.len() && that[j] == b'.' as u32) {
            return -1;
        }
        j += 1;
        if j >= that.len() {
            return 1;
        }
        if i >= this.len() {
            return -1;
        }
    }

    while i < this.len() {
        if j >= that.len() {
            return 1;
        }
        if crate::char_utils::is_digit(this[i]) {
            if !crate::char_utils::is_digit(that[j]) {
                return -1;
            }
            let (ret, ti, tj) = natural_cmp_common(&this[i..], &that[j..]);
            if ret != 0 {
                return ret;
            }
            i += ti;
            j += tj;
        } else if crate::char_utils::is_digit(that[j]) {
            return 1;
        } else {
            let a = map(this[i]);
            let b = map(that[j]);
            if a < b {
                return -1;
            } else if a > b {
                return 1;
            }
            i += 1;
            j += 1;
        }
    }
    if j < that.len() {
        return -1;
    }
    0
}

/// Leading `_` comparison for file sorting (upstream
/// `file_cmp_common`); returns the verdict and the consumed
/// positions.
fn file_cmp_common(this: &[u32], that: &[u32]) -> (i8, usize, usize) {
    let mut i = 0usize;
    let mut j = 0usize;
    while (i < this.len() && this[i] == b'_' as u32 && j < that.len())
        || (i < this.len() && j < that.len() && that[j] == b'_' as u32)
    {
        if this[i] != b'_' as u32 {
            return (if this[i] == b'.' as u32 { -1 } else { 1 }, i, j);
        } else if that[j] != b'_' as u32 {
            return (if that[j] == b'.' as u32 { 1 } else { -1 }, i, j);
        }
        i += 1;
        j += 1;
    }
    (0, i, j)
}
