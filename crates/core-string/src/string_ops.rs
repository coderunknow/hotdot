//! `GString` operations ported from Godot `core/string/ustring.cpp`
//! @ `f2547cf`: editing, slicing/splitting, case, numbers, and path
//! helpers.
//!
//! Deferred (documented, not faked): `format`/`sprintf` (need
//! `Variant`, Phase 2), `num_scientific` (upstream grisu2 formatter),
//! MD5/SHA text+buffer (crypto), URI/XML/JSON/C escapes, and the
//! identifier validators that depend on the full Unicode
//! identifier tables beyond `char_utils`.

use super::string::GString;
use crate::char_utils;
use crate::ucaps;

impl GString {
    // ------------------------------------------------------------------
    // Substring / editing
    // ------------------------------------------------------------------

    /// Substring of `p_chars` characters from `p_from` (upstream
    /// `substr`); `p_chars == -1` means "to the end". Out-of-range
    /// inputs return the empty string.
    pub fn substr(&self, p_from: i64, p_chars: i64) -> GString {
        let mut p_chars = p_chars;
        if p_chars == -1 {
            p_chars = self.length() - p_from;
        }
        if self.is_empty() || p_from < 0 || p_from >= self.length() || p_chars <= 0 {
            return GString::default();
        }
        if p_from + p_chars > self.length() {
            p_chars = self.length() - p_from;
        }
        if p_from == 0 && p_chars >= self.length() {
            return self.clone();
        }
        GString::from_utf32_unchecked(self.data_slice(p_from, p_from + p_chars))
    }

    /// First `p_len` characters (upstream `left`); negative lengths
    /// return the empty string.
    pub fn left(&self, p_len: i64) -> GString {
        if p_len < 0 {
            return GString::default();
        }
        self.substr(0, p_len)
    }

    /// Last `p_len` characters (upstream `right`); negative lengths
    /// return the empty string.
    pub fn right(&self, p_len: i64) -> GString {
        if p_len < 0 {
            return GString::default();
        }
        self.substr(self.length() - p_len, p_len)
    }

    /// Returns a copy with `p_string` inserted at `p_at_pos`
    /// (upstream `insert`).
    pub fn insert(&self, p_at_pos: i64, p_string: &GString) -> GString {
        if p_string.is_empty() || p_at_pos < 0 {
            return self.clone();
        }
        let at = p_at_pos.min(self.length());
        let mut out = Vec::with_capacity(self.data.len() + p_string.data.len());
        out.extend_from_slice(&self.data[..at as usize]);
        out.extend_from_slice(&p_string.data);
        out.extend_from_slice(&self.data[at as usize..]);
        GString::from_utf32_unchecked(&out)
    }

    /// Returns a copy with `p_chars` characters removed starting at
    /// `p_pos` (upstream `erase`); negative inputs return the empty
    /// string (upstream `ERR_FAIL`).
    pub fn erase(&self, p_pos: i64, p_chars: i64) -> GString {
        if p_pos < 0 || p_chars < 0 {
            return GString::default();
        }
        self.left(p_pos) + &self.substr(p_pos + p_chars, -1)
    }

    /// Returns a copy with every occurrence of `p_char` removed
    /// (upstream `remove_char`).
    pub fn remove_char(&self, p_what: u32) -> GString {
        if p_what == 0 || self.is_empty() {
            return self.clone();
        }
        if !self.data.contains(&p_what) {
            return self.clone();
        }
        GString::from_utf32_unchecked(
            &self
                .data
                .iter()
                .copied()
                .filter(|&c| c != p_what)
                .collect::<Vec<u32>>(),
        )
    }

    /// Returns a copy with every character of `p_chars` removed
    /// (upstream `remove_chars`).
    pub fn remove_chars(&self, p_chars: &GString) -> GString {
        if p_chars.is_empty() || self.is_empty() {
            return self.clone();
        }
        GString::from_utf32_unchecked(
            &self
                .data
                .iter()
                .copied()
                .filter(|c| !p_chars.data.contains(c))
                .collect::<Vec<u32>>(),
        )
    }

    // ------------------------------------------------------------------
    // Replace
    // ------------------------------------------------------------------

    /// Replaces every occurrence of `p_key` with `p_with` (upstream
    /// `replace`).
    pub fn replace(&self, p_key: &GString, p_with: &GString) -> GString {
        if p_key.is_empty() || self.is_empty() {
            return self.clone();
        }
        let mut out: Vec<u32> = Vec::with_capacity(self.data.len());
        let mut i = 0usize;
        let key_len = p_key.data.len();
        while i < self.data.len() {
            if i + key_len <= self.data.len() && self.data[i..i + key_len] == p_key.data {
                out.extend_from_slice(&p_with.data);
                i += key_len;
            } else {
                out.push(self.data[i]);
                i += 1;
            }
        }
        GString::from_utf32_unchecked(&out)
    }

    /// Replaces the first occurrence of `p_key` with `p_with`
    /// (upstream `replace_first`).
    pub fn replace_first(&self, p_key: &GString, p_with: &GString) -> GString {
        let pos = self.find(p_key, 0);
        if pos < 0 {
            return self.clone();
        }
        let old_length = self.data.len();
        let key_length = p_key.data.len();
        let mut out: Vec<u32> = Vec::with_capacity(old_length + p_with.data.len());
        out.extend_from_slice(&self.data[..pos as usize]);
        out.extend_from_slice(&p_with.data);
        let tail = (pos as usize) + key_length;
        if tail != old_length {
            out.extend_from_slice(&self.data[tail..]);
        }
        GString::from_utf32_unchecked(&out)
    }

    /// Case-insensitive replace of every occurrence (upstream
    /// `replacen`).
    pub fn replacen(&self, p_key: &GString, p_with: &GString) -> GString {
        if p_key.is_empty() || self.is_empty() {
            return self.clone();
        }
        let mut out: Vec<u32> = Vec::with_capacity(self.data.len());
        let key_len = p_key.data.len();
        let mut i = 0usize;
        while i < self.data.len() {
            let matches = i + key_len <= self.data.len()
                && upper_eq_slice(&self.data[i..i + key_len], &p_key.data);
            if matches {
                out.extend_from_slice(&p_with.data);
                i += key_len;
            } else {
                out.push(self.data[i]);
                i += 1;
            }
        }
        GString::from_utf32_unchecked(&out)
    }

    /// Replaces every occurrence of `p_key` with `p_with`
    /// (upstream `replace_char`); a NUL `p_with` returns `self`
    /// (upstream `ERR_FAIL`).
    pub fn replace_char(&self, p_key: u32, p_with: u32) -> GString {
        if p_with == 0 || p_key == 0 || self.is_empty() {
            return self.clone();
        }
        GString::from_utf32_unchecked(
            &self
                .data
                .iter()
                .map(|&c| if c == p_key { p_with } else { c })
                .collect::<Vec<u32>>(),
        )
    }

    /// Replaces every character contained in `p_keys` with `p_with`
    /// (upstream `replace_chars`).
    pub fn replace_chars(&self, p_keys: &GString, p_with: u32) -> GString {
        if p_with == 0 || p_keys.is_empty() || self.is_empty() {
            return self.clone();
        }
        GString::from_utf32_unchecked(
            &self
                .data
                .iter()
                .map(|&c| if p_keys.data.contains(&c) { p_with } else { c })
                .collect::<Vec<u32>>(),
        )
    }

    /// Repeats the string `p_count` times (upstream `repeat`);
    /// non-positive counts yield the empty string.
    pub fn repeat(&self, p_count: i64) -> GString {
        if p_count <= 0 || self.is_empty() {
            return GString::default();
        }
        let mut out = Vec::with_capacity(self.data.len() * p_count as usize);
        for _ in 0..p_count {
            out.extend_from_slice(&self.data);
        }
        GString::from_utf32_unchecked(&out)
    }

    /// Reversed copy (upstream `reverse`).
    pub fn reverse(&self) -> GString {
        GString::from_utf32_unchecked(&self.data.iter().copied().rev().collect::<Vec<u32>>())
    }

    // ------------------------------------------------------------------
    // Case
    // ------------------------------------------------------------------

    /// Upper-case mapping of a single character (upstream
    /// `char_uppercase`).
    pub fn char_uppercase(p_char: u32) -> u32 {
        ucaps::find_upper(p_char)
    }

    /// Lower-case mapping of a single character (upstream
    /// `char_lowercase`).
    pub fn char_lowercase(p_char: u32) -> u32 {
        ucaps::find_lower(p_char)
    }

    /// Upper-cased copy (upstream `to_upper`).
    pub fn to_upper(&self) -> GString {
        GString::from_utf32_unchecked(
            &self
                .data
                .iter()
                .map(|&c| ucaps::find_upper(c))
                .collect::<Vec<u32>>(),
        )
    }

    /// Lower-cased copy (upstream `to_lower`).
    pub fn to_lower(&self) -> GString {
        GString::from_utf32_unchecked(
            &self
                .data
                .iter()
                .map(|&c| ucaps::find_lower(c))
                .collect::<Vec<u32>>(),
        )
    }

    // ------------------------------------------------------------------
    // Edges / padding
    // ------------------------------------------------------------------

    /// Strips whitespace (code units ≤ 32) from the chosen edges
    /// (upstream `strip_edges`).
    pub fn strip_edges(&self, p_left: bool, p_right: bool) -> GString {
        let len = self.length();
        let mut beg = 0i64;
        let mut end = len;
        if p_left {
            for i in 0..len {
                if self[i] <= 32 {
                    beg += 1;
                } else {
                    break;
                }
            }
        }
        if p_right {
            let mut i = len - 1;
            while i >= 0 {
                if self[i] <= 32 {
                    end -= 1;
                } else {
                    break;
                }
                i -= 1;
            }
        }
        if beg == 0 && end == len {
            return self.clone();
        }
        self.substr(beg, end - beg)
    }

    /// Drops characters with code units < 32 (upstream
    /// `strip_escapes`).
    pub fn strip_escapes(&self) -> GString {
        GString::from_utf32_unchecked(
            &self
                .data
                .iter()
                .copied()
                .filter(|&c| c >= 32)
                .collect::<Vec<u32>>(),
        )
    }

    /// Removes leading characters contained in `p_chars` (upstream
    /// `lstrip`).
    pub fn lstrip(&self, p_chars: &GString) -> GString {
        let len = self.length();
        let mut beg = 0i64;
        while beg < len && p_chars.find_char(self.get(beg).unwrap_or(0), 0) != -1 {
            beg += 1;
        }
        self.substr(beg, len - beg)
    }

    /// Removes trailing characters contained in `p_chars` (upstream
    /// `rstrip`).
    pub fn rstrip(&self, p_chars: &GString) -> GString {
        let len = self.length();
        let mut end = len;
        while end > 0 && p_chars.find_char(self.get(end - 1).unwrap_or(0), 0) != -1 {
            end -= 1;
        }
        self.substr(0, end)
    }

    /// Removes a leading `p_prefix` if present (upstream
    /// `trim_prefix`).
    pub fn trim_prefix(&self, p_prefix: &GString) -> GString {
        if self.begins_with(p_prefix) {
            return self.substr(p_prefix.length(), -1);
        }
        self.clone()
    }

    /// Removes a trailing `p_suffix` if present (upstream
    /// `trim_suffix`).
    pub fn trim_suffix(&self, p_suffix: &GString) -> GString {
        if self.ends_with(p_suffix) {
            return self.left(self.length() - p_suffix.length());
        }
        self.clone()
    }

    /// Left-pads to `p_min_length` with repeats of `p_character`
    /// (upstream `lpad`).
    pub fn lpad(&self, p_min_length: i64, p_character: &GString) -> GString {
        let mut s = self.clone();
        let padding = p_min_length - s.length();
        if padding > 0 {
            s = p_character.repeat(padding) + &s;
        }
        s
    }

    /// Right-pads to `p_min_length` with repeats of `p_character`
    /// (upstream `rpad`).
    pub fn rpad(&self, p_min_length: i64, p_character: &GString) -> GString {
        let mut s = self.clone();
        let padding = p_min_length - s.length();
        if padding > 0 {
            s = s + &p_character.repeat(padding);
        }
        s
    }

    /// Pads the decimal fraction to `p_digits` digits (upstream
    /// `pad_decimals`).
    pub fn pad_decimals(&self, p_digits: i64) -> GString {
        let mut s = self.clone();
        let mut c = s.find_char(b'.' as u32, 0);
        if c == -1 {
            if p_digits <= 0 {
                return s;
            }
            s = s + &GString::from_str(".");
            c = s.length() - 1;
        } else if p_digits <= 0 {
            return s.substr(0, c);
        }
        if s.length() - (c + 1) > p_digits {
            s.substr(0, c + p_digits + 1)
        } else {
            let zeros_to_add = p_digits - s.length() + (c + 1);
            s + &GString::from_str("0").repeat(zeros_to_add)
        }
    }

    /// Zero-pads the integer part to `p_digits` digits (upstream
    /// `pad_zeros`).
    pub fn pad_zeros(&self, p_digits: i64) -> GString {
        let s = self.clone();
        let mut end = s.find_char(b'.' as u32, 0);
        if end == -1 {
            end = s.length();
        }
        if end == 0 {
            return s;
        }
        let mut begin = 0i64;
        while begin < end && !char_utils::is_digit(s.get(begin).unwrap_or(0)) {
            begin += 1;
        }
        let zeros_to_add = p_digits - (end - begin);
        if zeros_to_add <= 0 {
            s
        } else {
            s.insert(begin, &GString::from_str("0").repeat(zeros_to_add))
        }
    }

    // ------------------------------------------------------------------
    // Slicing / splitting
    // ------------------------------------------------------------------

    /// Number of slices when splitting by `p_splitter` (upstream
    /// `get_slice_count`).
    pub fn get_slice_count(&self, p_splitter: &GString) -> i64 {
        if self.is_empty() || p_splitter.is_empty() {
            return 0;
        }
        let mut pos = 0i64;
        let mut slices = 1i64;
        while {
            pos = self.find(p_splitter, pos);
            pos >= 0
        } {
            slices += 1;
            pos += p_splitter.length();
        }
        slices
    }

    /// Slice `p_slice` of the string split by `p_splitter` (upstream
    /// `get_slice`).
    pub fn get_slice(&self, p_splitter: &GString, p_slice: i64) -> GString {
        if self.is_empty() || p_splitter.is_empty() || p_slice < 0 {
            return GString::default();
        }
        if self.find(p_splitter, 0) == -1 {
            return self.clone();
        }
        let mut pos = 0i64;
        let mut prev_pos = 0i64;
        let mut i = 0i64;
        loop {
            pos = self.find(p_splitter, pos);
            if pos == -1 {
                pos = self.length();
            }
            if p_slice == i {
                return self.substr(prev_pos, pos - prev_pos);
            }
            if pos == self.length() {
                break;
            }
            pos += p_splitter.length();
            prev_pos = pos;
            i += 1;
        }
        GString::default()
    }

    /// Slice `p_slice` of the string split by the character
    /// `p_splitter` (upstream `get_slicec`).
    pub fn get_slicec(&self, p_splitter: u32, p_slice: i64) -> GString {
        if self.is_empty() || p_slice < 0 {
            return GString::default();
        }
        let mut i = 0i64;
        let mut prev = 0i64;
        let mut count = 0i64;
        loop {
            let c = self.get(i).unwrap_or(0);
            if i >= self.length() || c == p_splitter {
                if p_slice == count {
                    return self.substr(prev, i - prev);
                } else if i >= self.length() {
                    return GString::default();
                } else {
                    count += 1;
                    prev = i + 1;
                }
            }
            i += 1;
        }
    }

    /// Splits by `p_splitter` (upstream `split`); an empty splitter
    /// splits per character. `p_maxsplit <= 0` means no limit.
    pub fn split(
        &self,
        p_splitter: &GString,
        p_allow_empty: bool,
        p_maxsplit: i64,
    ) -> Vec<GString> {
        let mut ret: Vec<GString> = Vec::new();
        if self.is_empty() {
            if p_allow_empty {
                ret.push(GString::default());
            }
            return ret;
        }
        let mut from = 0i64;
        let len = self.length();
        loop {
            let end = if p_splitter.is_empty() {
                from + 1
            } else {
                let e = self.find(p_splitter, from);
                if e < 0 {
                    len
                } else {
                    e
                }
            };
            if p_allow_empty || end > from {
                if p_maxsplit <= 0 {
                    ret.push(self.substr(from, end - from));
                } else {
                    if p_maxsplit == ret.len() as i64 {
                        ret.push(self.substr(from, len - from));
                        break;
                    }
                    ret.push(self.substr(from, end - from));
                }
            }
            if end == len {
                break;
            }
            from = end + p_splitter.length();
        }
        ret
    }

    /// Splits by whitespace runs (code units < 33), honoring
    /// `p_maxsplit` (upstream `split_spaces`).
    pub fn split_spaces(&self, p_maxsplit: i64) -> Vec<GString> {
        let mut ret: Vec<GString> = Vec::new();
        let len = self.length();
        if len == 0 {
            return ret;
        }
        let mut from = 0i64;
        let mut i = 0i64;
        let mut inside = false;
        loop {
            let empty = self[i] < 33;
            if i == 0 {
                inside = !empty;
            }
            if !empty && !inside {
                inside = true;
                from = i;
            }
            if empty && inside {
                if p_maxsplit > 0 && p_maxsplit == ret.len() as i64 {
                    ret.push(self.substr(from, -1));
                    break;
                }
                ret.push(self.substr(from, i - from));
                inside = false;
            }
            if i == len {
                break;
            }
            i += 1;
        }
        ret
    }

    /// Reverse split (upstream `rsplit`): splits from the end; the
    /// result is reversed back to left-to-right order.
    pub fn rsplit(
        &self,
        p_splitter: &GString,
        p_allow_empty: bool,
        p_maxsplit: i64,
    ) -> Vec<GString> {
        let mut ret: Vec<GString> = Vec::new();
        let len = self.length();
        let mut remaining_len = len;
        loop {
            if remaining_len < p_splitter.length()
                || (p_maxsplit > 0 && p_maxsplit == ret.len() as i64)
            {
                if p_allow_empty || remaining_len > 0 {
                    ret.push(self.substr(0, remaining_len));
                }
                break;
            }
            let left_edge = if p_splitter.is_empty() {
                let mut e = remaining_len - 1;
                if e == 0 {
                    e -= 1; // skip to the < 0 condition
                }
                e
            } else {
                self.rfind(p_splitter, remaining_len - p_splitter.length())
            };
            if left_edge < 0 {
                ret.push(self.substr(0, remaining_len));
                break;
            }
            let substr_start = left_edge + p_splitter.length();
            if p_allow_empty || substr_start < remaining_len {
                ret.push(self.substr(substr_start, remaining_len - substr_start));
            }
            remaining_len = left_edge;
        }
        ret.reverse();
        ret
    }

    /// Splits into floats (upstream `split_floats`); unparsable /
    /// empty slices become `0.0`.
    pub fn split_floats(&self, p_splitter: &GString, p_allow_empty: bool) -> Vec<f64> {
        let mut ret: Vec<f64> = Vec::new();
        let len = self.length();
        if len == 0 {
            return ret;
        }
        let mut from = 0i64;
        loop {
            let mut end = self.find(p_splitter, from);
            if end < 0 {
                end = len;
            }
            if p_allow_empty || end > from {
                ret.push(self.substr(from, end - from).to_float());
            }
            if end == len {
                break;
            }
            from = end + p_splitter.length();
        }
        ret
    }

    /// Splits into floats by any of `p_splitters` (upstream
    /// `split_floats_mk`).
    pub fn split_floats_mk(&self, p_splitters: &[GString], p_allow_empty: bool) -> Vec<f64> {
        let mut ret: Vec<f64> = Vec::new();
        let len = self.length();
        if len == 0 {
            return ret;
        }
        // Empty delimiters would match at every position with length 0
        // and spin forever (`from = end + 0`); drop them so a nonempty
        // delimiter still wins at its actual position (CodeRabbit
        // 4930326745). With none left there is simply no split.
        let splitters: Vec<GString> = p_splitters
            .iter()
            .filter(|s| s.length() > 0)
            .cloned()
            .collect();
        let mut from = 0i64;
        loop {
            let mut idx: i64 = 0;
            let mut end = self.findmk(&splitters, from, Some(&mut idx));
            let mut spl_len = 1i64;
            if end < 0 {
                end = len;
            } else {
                spl_len = splitters[idx as usize].length();
            }
            if p_allow_empty || end > from {
                ret.push(self.substr(from, end - from).to_float());
            }
            if end == len {
                break;
            }
            from = end + spl_len;
        }
        ret
    }

    /// Splits into ints (upstream `split_ints`); unparsable / empty
    /// slices become `0`.
    pub fn split_ints(&self, p_splitter: &GString, p_allow_empty: bool) -> Vec<i64> {
        let mut ret: Vec<i64> = Vec::new();
        let len = self.length();
        if len == 0 {
            return ret;
        }
        let mut from = 0i64;
        loop {
            let mut end = self.find(p_splitter, from);
            if end < 0 {
                end = len;
            }
            if p_allow_empty || end > from {
                ret.push(GString::to_int_slice(
                    &self.data[from as usize..end as usize],
                    -1,
                    false,
                ));
            }
            if end == len {
                break;
            }
            from = end + p_splitter.length();
        }
        ret
    }

    /// Splits into ints by any of `p_splitters` (upstream
    /// `split_ints_mk`).
    pub fn split_ints_mk(&self, p_splitters: &[GString], p_allow_empty: bool) -> Vec<i64> {
        let mut ret: Vec<i64> = Vec::new();
        let len = self.length();
        if len == 0 {
            return ret;
        }
        // Same empty-delimiter guard as `split_floats_mk` (CodeRabbit
        // 4930326745).
        let splitters: Vec<GString> = p_splitters
            .iter()
            .filter(|s| s.length() > 0)
            .cloned()
            .collect();
        let mut from = 0i64;
        loop {
            let mut idx: i64 = 0;
            let mut end = self.findmk(&splitters, from, Some(&mut idx));
            let mut spl_len = 1i64;
            if end < 0 {
                end = len;
            } else {
                spl_len = splitters[idx as usize].length();
            }
            if p_allow_empty || end > from {
                ret.push(GString::to_int_slice(
                    &self.data[from as usize..end as usize],
                    -1,
                    false,
                ));
            }
            if end == len {
                break;
            }
            from = end + spl_len;
        }
        ret
    }

    /// Joins `p_parts` with `self` as separator (upstream `join`).
    pub fn join(&self, p_parts: &[GString]) -> GString {
        let mut out: Vec<u32> = Vec::new();
        for (i, part) in p_parts.iter().enumerate() {
            if i > 0 {
                out.extend_from_slice(&self.data);
            }
            out.extend_from_slice(&part.data);
        }
        GString::from_utf32_unchecked(&out)
    }

    // ------------------------------------------------------------------
    // Counting / matching
    // ------------------------------------------------------------------

    /// Counts non-overlapping occurrences of `p_string` in
    /// `[p_from, p_to)` (upstream `count`); `p_to == 0` means "to the
    /// end".
    pub fn count(&self, p_string: &GString, p_from: i64, p_to: i64) -> i64 {
        self.count_inner(p_string, p_from, p_to, false)
    }

    /// Case-insensitive occurrence count (upstream `countn`).
    pub fn countn(&self, p_string: &GString, p_from: i64, p_to: i64) -> i64 {
        self.count_inner(p_string, p_from, p_to, true)
    }

    fn count_inner(&self, p_string: &GString, p_from: i64, p_to: i64, ci: bool) -> i64 {
        if p_string.is_empty() {
            return 0;
        }
        let len = self.length();
        let slen = p_string.length();
        if len < slen {
            return 0;
        }
        if p_from < 0 || p_to < 0 {
            return 0;
        }
        let mut p_to = p_to;
        if p_to == 0 {
            p_to = len;
        } else if p_from >= p_to {
            return 0;
        }
        let str = if p_from == 0 && p_to == len {
            self.clone()
        } else {
            self.substr(p_from, p_to - p_from)
        };
        let mut c = 0i64;
        let mut idx = 0i64;
        loop {
            idx = if ci {
                str.findn(p_string, idx)
            } else {
                str.find(p_string, idx)
            };
            if idx == -1 {
                break;
            }
            idx += slen;
            c += 1;
        }
        c
    }

    /// Wildcard match (`*`/`?`) case-sensitively (upstream `match`).
    /// Note: `?` never matches `.` (upstream quirk).
    pub fn r#match(&self, p_wildcard: &GString) -> bool {
        if p_wildcard.is_empty() || self.is_empty() {
            return false;
        }
        wildcard_match(&p_wildcard.data, &self.data, true)
    }

    /// Wildcard match case-insensitively (upstream `matchn`).
    pub fn matchn(&self, p_wildcard: &GString) -> bool {
        if p_wildcard.is_empty() || self.is_empty() {
            return false;
        }
        wildcard_match(&p_wildcard.data, &self.data, false)
    }

    /// True when the string starts with `p_string` (upstream
    /// `begins_with`); the empty prefix always matches.
    pub fn begins_with(&self, p_string: &GString) -> bool {
        let l = p_string.length();
        if l > self.length() {
            return false;
        }
        if l == 0 {
            return true;
        }
        self.data[..l as usize] == p_string.data
    }

    /// True when the string ends with `p_string` (upstream
    /// `ends_with`).
    pub fn ends_with(&self, p_string: &GString) -> bool {
        let l = p_string.length();
        if l > self.length() {
            return false;
        }
        if l == 0 {
            return true;
        }
        self.data[self.data.len() - l as usize..] == p_string.data
    }

    /// True when enclosed by `p_string` on both ends (upstream
    /// `is_enclosed_in`).
    pub fn is_enclosed_in(&self, p_string: &GString) -> bool {
        self.begins_with(p_string) && self.ends_with(p_string)
    }

    /// True when wrapped in `"` or `'` (upstream `is_quoted`).
    pub fn is_quoted(&self) -> bool {
        self.is_enclosed_in(&GString::from_str("\""))
            || self.is_enclosed_in(&GString::from_str("'"))
    }

    /// True when every character of `self` appears in order inside
    /// `p_string` (upstream `is_subsequence_of`).
    pub fn is_subsequence_of(&self, p_string: &GString) -> bool {
        base_is_subsequence_of(self, p_string, false)
    }

    /// Case-insensitive subsequence test (upstream
    /// `is_subsequence_ofn`).
    pub fn is_subsequence_ofn(&self, p_string: &GString) -> bool {
        base_is_subsequence_of(self, p_string, true)
    }

    /// True when no Unicode uppercase letter occurs (upstream
    /// `is_lowercase`).
    pub fn is_lowercase(&self) -> bool {
        !self
            .data
            .iter()
            .any(|&c| char_utils::is_unicode_upper_case(c))
    }

    /// Bigram similarity in `[0, 1]` (upstream `similarity`).
    pub fn similarity(&self, p_string: &GString) -> f32 {
        if self.is_empty() || p_string.is_empty() {
            return 0.0;
        }
        let src_size = self.length() - 1;
        let tgt_size = p_string.length() - 1;
        if src_size <= 0 || tgt_size <= 0 {
            return 0.0;
        }
        let sum = src_size + tgt_size;
        let mut inter = 0i64;
        for i in 0..src_size {
            let i0 = self.get(i).unwrap_or(0);
            let i1 = self.get(i + 1).unwrap_or(0);
            for j in 0..tgt_size {
                if i0 == p_string.get(j).unwrap_or(0) && i1 == p_string.get(j + 1).unwrap_or(0) {
                    inter += 1;
                    break;
                }
            }
        }
        (2.0 * inter as f32) / sum as f32
    }

    // ------------------------------------------------------------------
    // Numbers
    // ------------------------------------------------------------------

    /// Fixed-decimal formatting (upstream `String::num`): default 14
    /// decimals scaled by magnitude, capped at 32, trailing zeros
    /// stripped (one kept after `.`); `NaN`/`inf` become
    /// `nan`/`inf`/`-inf`.
    pub fn num(p_num: f64, p_decimals: i64) -> GString {
        if p_num.is_nan() {
            return GString::from_str("nan");
        }
        if p_num.is_infinite() {
            return GString::from_str(if p_num.is_sign_negative() {
                "-inf"
            } else {
                "inf"
            });
        }
        let mut decimals = p_decimals;
        if decimals < 0 {
            decimals = 14;
            let abs_num = p_num.abs();
            if abs_num > 10.0 {
                decimals -= (abs_num.log10().floor()) as i64;
            }
        }
        if decimals > 32 {
            decimals = 32;
        }
        // Upstream: `%.{d}lf` for 0..31, two-digit form for larger,
        // and `%lf` (6 decimals) when the magnitude-scaled default
        // went negative (huge magnitudes).
        let s = if decimals < 0 {
            format!("{p_num:.6}")
        } else {
            format!("{:.*}", decimals as usize, p_num)
        };
        GString::from_str(&strip_trailing_zeros(&s))
    }

    /// Integer formatting in `p_base` 2..=36 (upstream `num_int64`);
    /// an out-of-range base returns the empty string (upstream
    /// `ERR_FAIL`).
    pub fn num_int64(p_num: i64, p_base: i64, p_capitalize_hex: bool) -> GString {
        if !(2..=36).contains(&p_base) {
            return GString::default();
        }
        let mut n = p_num;
        let mut chars = 0i64;
        loop {
            n /= p_base;
            chars += 1;
            if n == 0 {
                break;
            }
        }
        if p_num < 0 {
            chars += 1;
        }
        let mut out = vec![0u32; chars as usize];
        let mut c = chars;
        n = p_num;
        loop {
            let modv = (n % p_base).unsigned_abs() as u32;
            c -= 1;
            if modv >= 10 {
                let a = if p_capitalize_hex { b'A' } else { b'a' };
                out[c as usize] = (a + (modv - 10) as u8) as u32;
            } else {
                out[c as usize] = (b'0' + modv as u8) as u32;
            }
            n /= p_base;
            if n == 0 {
                break;
            }
        }
        if p_num < 0 {
            out[0] = b'-' as u32;
        }
        GString::from_utf32_unchecked(&out)
    }

    /// Unsigned formatting in `p_base` 2..=36 (upstream
    /// `num_uint64`).
    pub fn num_uint64(p_num: u64, p_base: i64, p_capitalize_hex: bool) -> GString {
        if !(2..=36).contains(&p_base) {
            return GString::default();
        }
        let mut n = p_num;
        let mut chars = 0i64;
        loop {
            n /= p_base as u64;
            chars += 1;
            if n == 0 {
                break;
            }
        }
        let mut out = vec![0u32; chars as usize];
        let mut c = chars;
        n = p_num;
        loop {
            let modv = (n % p_base as u64) as u32;
            c -= 1;
            if modv >= 10 {
                let a = if p_capitalize_hex { b'A' } else { b'a' };
                out[c as usize] = (a + (modv - 10) as u8) as u32;
            } else {
                out[c as usize] = (b'0' + modv as u8) as u32;
            }
            n /= p_base as u64;
            if n == 0 {
                break;
            }
        }
        GString::from_utf32_unchecked(&out)
    }

    /// "Real" formatting: integers keep a `.0` when `p_trailing`
    /// (upstream `num_real`).
    pub fn num_real(p_num: f64, p_trailing: bool) -> GString {
        if p_num.is_nan() || p_num.is_infinite() {
            return GString::num(p_num, 0);
        }
        if p_num == (p_num as i64) as f64 {
            let base = GString::num_int64(p_num as i64, 10, false);
            return if p_trailing {
                base + &GString::from_str(".0")
            } else {
                base
            };
        }
        let mut decimals: i64 = 14;
        let abs_num = p_num.abs();
        if abs_num > 10.0 {
            decimals -= (abs_num.log10().floor()) as i64;
        }
        GString::num(p_num, decimals)
    }

    /// Decimal string → `i64` (upstream `String::to_int` via
    /// `_to_int`): digits accumulate in `u64` up to the first `.`,
    /// `-` toggles the sign only while no digits are seen, other
    /// characters are ignored; overflow saturates to
    /// `i64::MAX`/`i64::MIN`.
    pub fn to_int(&self) -> i64 {
        if self.is_empty() {
            return 0;
        }
        let dot = self.find_char(b'.' as u32, 0);
        let to = if dot >= 0 { dot } else { self.length() };
        to_int_upstream(&self.data[..to as usize])
    }

    /// Static decimal parse (upstream `String::to_int(char32_t*,
    /// len)`); `p_len < 0` means "to the end".
    pub fn to_int_slice(p_str: &[u32], p_len: i64, p_clamp: bool) -> i64 {
        let limit = if p_len < 0 {
            p_str.len()
        } else {
            (p_len as usize).min(p_str.len())
        };
        if limit == 0 || p_str.is_empty() {
            return 0;
        }
        let mut integer: u64 = 0;
        let mut sign: i64 = 1;
        let mut reading_int = false;
        let mut done = false;
        let mut i = 0usize;
        while i < limit && !done {
            let c = p_str[i];
            i += 1;
            if !reading_int {
                if char_utils::is_digit(c) {
                    reading_int = true;
                    // fallthrough into READING_INT below
                } else if c == b'-' as u32 {
                    sign = -1;
                    reading_int = true;
                    continue;
                } else if c == b'+' as u32 {
                    sign = 1;
                    reading_int = true;
                    continue;
                } else {
                    // READING_SIGN: unknown character — skip it and
                    // keep waiting for the sign/digits.
                    continue;
                }
            }
            if char_utils::is_digit(c) {
                let digit = u64::from(c - b'0' as u32);
                // Sign-specific magnitude bound (CodeRabbit 4930326759):
                // positive ≤ i64::MAX, negative ≤ i64::MAX + 1 so the
                // exact minimum "-9223372036854775808" parses. The old
                // `integer > MAX / 10` precheck admitted the prefix of
                // "9223372036854775808" and then overflowed on digit 8.
                let bound: u64 = if sign == -1 {
                    i64::MAX as u64 + 1
                } else {
                    i64::MAX as u64
                };
                if integer > bound / 10 || (integer == bound / 10 && digit > bound % 10) {
                    // Upstream ERR_FAIL (clamped and not) returns the
                    // same signed limit; only the dropped message
                    // differs.
                    let _ = p_clamp;
                    return if sign == 1 { i64::MAX } else { i64::MIN };
                }
                integer = integer * 10 + digit;
            } else {
                done = true;
            }
        }
        if sign == -1 {
            if integer == (1u64 << 63) {
                i64::MIN
            } else {
                -(integer as i64)
            }
        } else {
            integer as i64
        }
    }

    /// Hex string → `i64` (upstream `hex_to_int`): optional sign,
    /// optional `0x` prefix, hex digits.
    pub fn hex_to_int(&self) -> i64 {
        let data = &self.data;
        let mut i = 0usize;
        let mut sign: i64 = 1;
        if !data.is_empty() && data[0] == b'-' as u32 {
            sign = -1;
            i = 1;
        }
        if i + 1 < data.len()
            && data[i] == b'0' as u32
            && (data[i + 1] == b'x' as u32 || data[i + 1] == b'X' as u32)
        {
            i += 2;
        }
        // Upstream: any invalid notation character aborts with 0;
        // overflow saturates to the signed limits (with the
        // INT64_MIN special case).
        let mut hex: i64 = 0;
        while i < data.len() {
            let c = ucaps::find_lower(data[i]);
            let digit = if char_utils::is_digit(c) {
                (c - b'0' as u32) as i64
            } else if (b'a'..=b'f').contains(&(c as u8)) {
                (c - b'a' as u32 + 10) as i64
            } else {
                return 0;
            };
            let overflow = (hex > i64::MAX / 16
                && (sign == 1 || (sign == -1 && hex != (i64::MAX >> 4) + 1)))
                || (sign == -1 && hex == (i64::MAX >> 4) + 1 && digit > 0);
            if overflow {
                return if sign == 1 { i64::MAX } else { i64::MIN };
            }
            hex = hex.wrapping_mul(16).wrapping_add(digit);
            i += 1;
        }
        hex.wrapping_mul(sign)
    }

    /// Binary string → `i64` (upstream `bin_to_int`): optional sign,
    /// optional `0b` prefix, binary digits.
    pub fn bin_to_int(&self) -> i64 {
        let data = &self.data;
        let mut i = 0usize;
        let mut sign: i64 = 1;
        if !data.is_empty() && data[0] == b'-' as u32 {
            sign = -1;
            i = 1;
        } else if !data.is_empty() && data[0] == b'+' as u32 {
            i = 1;
        }
        if i + 1 < data.len()
            && data[i] == b'0' as u32
            && (data[i + 1] == b'b' as u32 || data[i + 1] == b'B' as u32)
        {
            i += 2;
        }
        // Upstream: any non-binary character aborts with 0;
        // overflow saturates to the signed limits.
        let mut binary: i64 = 0;
        while i < data.len() {
            let c = ucaps::find_lower(data[i]);
            if c != b'0' as u32 && c != b'1' as u32 {
                return 0;
            }
            let digit = (c - b'0' as u32) as i64;
            let overflow = (binary > i64::MAX / 2
                && (sign == 1 || (sign == -1 && binary != (i64::MAX >> 1) + 1)))
                || (sign == -1 && binary == (i64::MAX >> 1) + 1 && digit > 0);
            if overflow {
                return if sign == 1 { i64::MAX } else { i64::MIN };
            }
            binary = binary.wrapping_mul(2).wrapping_add(digit);
            i += 1;
        }
        binary.wrapping_mul(sign)
    }

    /// Float parse accepting a valid numeric prefix (upstream
    /// `built_in_strtod` via `String::to_float`); empty → 0.0.
    pub fn to_float(&self) -> f64 {
        if self.is_empty() {
            return 0.0;
        }
        built_in_strtod(&self.data)
    }

    /// True when the string looks numeric (upstream `is_numeric`):
    /// optional leading `-`, digits and at most one `.`.
    pub fn is_numeric(&self) -> bool {
        if self.length() == 0 {
            return false;
        }
        let mut s = 0usize;
        if self.data[0] == b'-' as u32 {
            s = 1;
        }
        let mut dot = false;
        for &c in &self.data[s..] {
            if c == b'.' as u32 {
                if dot {
                    return false;
                }
                dot = true;
            } else if !char_utils::is_digit(c) {
                return false;
            }
        }
        true
    }

    /// True for `[+-]?digits` (upstream `is_valid_int`).
    pub fn is_valid_int(&self) -> bool {
        let data = &self.data;
        let mut i = 0usize;
        if !data.is_empty() && (data[0] == b'-' as u32 || data[0] == b'+' as u32) {
            i = 1;
        }
        if i >= data.len() {
            return false;
        }
        data[i..].iter().all(|&c| char_utils::is_digit(c))
    }

    /// True for a decimal float with optional sign and exponent
    /// (upstream `is_valid_float`).
    pub fn is_valid_float(&self) -> bool {
        let data = &self.data;
        let mut i = 0usize;
        if !data.is_empty() && (data[0] == b'-' as u32 || data[0] == b'+' as u32) {
            i = 1;
        }
        let mut digits = 0usize;
        while i < data.len() && char_utils::is_digit(data[i]) {
            i += 1;
            digits += 1;
        }
        if i < data.len() && data[i] == b'.' as u32 {
            i += 1;
            while i < data.len() && char_utils::is_digit(data[i]) {
                i += 1;
                digits += 1;
            }
        }
        if digits == 0 {
            return false;
        }
        if i < data.len() && (data[i] == b'e' as u32 || data[i] == b'E' as u32) {
            i += 1;
            if i < data.len() && (data[i] == b'-' as u32 || data[i] == b'+' as u32) {
                i += 1;
            }
            let mut exp_digits = 0usize;
            while i < data.len() && char_utils::is_digit(data[i]) {
                i += 1;
                exp_digits += 1;
            }
            if exp_digits == 0 {
                return false;
            }
        }
        i == data.len()
    }

    /// True for hex with optional `0x`/`0X` prefix when
    /// `p_with_prefix` (upstream `is_valid_hex_number`).
    pub fn is_valid_hex_number(&self, p_with_prefix: bool) -> bool {
        let data = &self.data;
        let mut i = 0usize;
        if !data.is_empty() && (data[0] == b'-' as u32 || data[0] == b'+' as u32) {
            i = 1;
        }
        if p_with_prefix {
            if i + 1 >= data.len()
                || data[i] != b'0' as u32
                || (data[i + 1] != b'x' as u32 && data[i + 1] != b'X' as u32)
            {
                return false;
            }
            i += 2;
        }
        if i >= data.len() {
            return false;
        }
        data[i..].iter().all(|&c| char_utils::is_hex_digit(c))
    }

    // ------------------------------------------------------------------
    // Paths
    // ------------------------------------------------------------------

    /// File name including extension (upstream `get_file`).
    pub fn get_file(&self) -> GString {
        let mut slash_pos = -1i64;
        let mut i = 0i64;
        while i < self.length() {
            if self[i] == b'/' as u32 || self[i] == b'\\' as u32 {
                slash_pos = i;
            }
            i += 1;
        }
        if slash_pos == -1 {
            return self.clone();
        }
        self.substr(slash_pos + 1, -1)
    }

    /// Directory part (upstream `get_base_dir`): URL scheme / Windows
    /// drive / UNC / unix-root base detection, then the last separator
    /// of the remainder.
    pub fn get_base_dir(&self) -> GString {
        let mut end = 0i64;

        // URL scheme style base.
        let mut basepos = self.find(&GString::from_str("://"), 0);
        if basepos != -1 {
            end = basepos + 3;
        }

        // Windows top level directory base.
        if end == 0 {
            basepos = self.find(&GString::from_str(":/"), 0);
            if basepos == -1 {
                basepos = self.find(&GString::from_str(":\\"), 0);
            }
            if basepos != -1 {
                end = basepos + 2;
            }
        }

        // Windows UNC network share path.
        if end == 0 && self.is_network_share_path() {
            basepos = self.find_char(b'/' as u32, 2);
            if basepos == -1 {
                basepos = self.find_char(b'\\' as u32, 2);
            }
            if basepos != -1 {
                let servpos = self.find_char(b'/' as u32, basepos + 1);
                let servpos = if servpos == -1 {
                    self.find_char(b'\\' as u32, basepos + 1)
                } else {
                    servpos
                };
                if servpos != -1 {
                    end = servpos + 1;
                }
            }
        }

        // Unix root directory base.
        if end == 0 && self.begins_with(&GString::from_str("/")) {
            end = 1;
        }

        let rs;
        let mut base = GString::default();
        if end != 0 {
            rs = self.substr(end, -1);
            base = self.substr(0, end);
        } else {
            rs = self.clone();
        }
        let sep = rs
            .rfind_char(b'/' as u32, -1)
            .max(rs.rfind_char(b'\\' as u32, -1));
        if sep == -1 {
            return base;
        }
        base + &rs.substr(0, sep)
    }

    /// Joins a path segment (upstream `path_join`): inserts `/`
    /// unless the base already ends with `/` or the file already
    /// starts with `/`.
    pub fn path_join(&self, p_file: &GString) -> GString {
        if self.is_empty() {
            return p_file.clone();
        }
        let last = self.data[self.data.len() - 1];
        if last == b'/' as u32 || (!p_file.is_empty() && p_file.data[0] == b'/' as u32) {
            return self.clone() + p_file;
        }
        self.clone() + &GString::from_str("/") + p_file
    }

    /// True for absolute paths (upstream `is_absolute_path`): a
    /// leading `/` or `\\`, or any `:/` / `:\\` occurrence.
    pub fn is_absolute_path(&self) -> bool {
        if self.length() > 1 {
            self.data[0] == b'/' as u32
                || self.data[0] == b'\\' as u32
                || self.find(&GString::from_str(":/"), 0) != -1
                || self.find(&GString::from_str(":\\"), 0) != -1
        } else if self.length() == 1 {
            self.data[0] == b'/' as u32 || self.data[0] == b'\\' as u32
        } else {
            false
        }
    }

    /// True when the path is relative (upstream `is_relative_path`
    /// = `!is_absolute_path()` — empty paths are relative).
    pub fn is_relative_path(&self) -> bool {
        !self.is_absolute_path()
    }

    /// True for `//` or `\\` shares (upstream
    /// `is_network_share_path`).
    pub fn is_network_share_path(&self) -> bool {
        self.begins_with(&GString::from_str("//")) || self.begins_with(&GString::from_str("\\\\"))
    }

    /// Extension after the last `.` of the file part (upstream
    /// `get_extension`); empty when none.
    pub fn get_extension(&self) -> GString {
        let file = self.get_file();
        let mut dot_pos = -1i64;
        let mut i = 0i64;
        while i < file.length() {
            if file[i] == b'.' as u32 {
                dot_pos = i;
            }
            i += 1;
        }
        if dot_pos == -1 {
            return GString::default();
        }
        file.substr(dot_pos + 1, -1)
    }

    /// File name without extension (upstream `get_basename`).
    pub fn get_basename(&self) -> GString {
        let file = self.get_file();
        let mut dot_pos = -1i64;
        let mut i = 0i64;
        while i < file.length() {
            if file[i] == b'.' as u32 {
                dot_pos = i;
            }
            i += 1;
        }
        if dot_pos == -1 {
            return file;
        }
        file.substr(0, dot_pos)
    }

    /// True when the extension matches (case-insensitive; upstream
    /// `has_extension` compares `get_extension().to_lower()`).
    pub fn has_extension(&self, p_ext: &GString) -> bool {
        self.get_extension().to_lower() == p_ext.to_lower()
    }
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

impl GString {
    /// Borrowed sub-slice `[from, to)` without validation (internal).
    fn data_slice(&self, from: i64, to: i64) -> &[u32] {
        &self.data[from as usize..to as usize]
    }
}

/// Upstream `_base_is_subsequence_of`.
fn base_is_subsequence_of(this: &GString, p_string: &GString, ci: bool) -> bool {
    // Upstream: the empty string is a subsequence of anything; the
    // target (`p_string`) is scanned while `this` advances on match
    // (case-insensitive compares use the LOWER mapping).
    if this.is_empty() {
        return true;
    }
    if this.length() > p_string.length() {
        return false;
    }
    let mut src = 0i64;
    let mut tgt = 0i64;
    while src < this.length() && tgt < p_string.length() {
        let a = this.get(src).unwrap_or(0);
        let b = p_string.get(tgt).unwrap_or(0);
        let same = if ci {
            ucaps::find_lower(a) == ucaps::find_lower(b)
        } else {
            a == b
        };
        if same {
            src += 1;
            if src == this.length() {
                return true;
            }
        }
        tgt += 1;
    }
    false
}

/// Upstream `_wildcard_match` (note: `?` never matches `.`).
///
/// Iterative two-row DP (CodeRabbit 4930326773): the recursive
/// backtracking form revisits the same (pattern, text) positions through
/// different `*` paths — combinatorial blow-up and stack growth on short
/// adversarial inputs. DP is O(pattern × text) time / O(text) space and
/// preserves the exact rules (`?` never matches `.`; case folding via
/// `ucaps::find_upper`).
fn wildcard_match(p_pattern: &[u32], p_string: &[u32], p_case_sensitive: bool) -> bool {
    let n = p_string.len();
    // `prev[j]` = pattern prefix so far matches string prefix of len j.
    let mut prev = vec![false; n + 1];
    prev[0] = true; // empty pattern matches empty text
    for &pat in p_pattern {
        let mut curr = vec![false; n + 1];
        match pat {
            0x2A => {
                // '*': consume nothing (prev[j]) or one more char (curr[j-1]).
                curr[0] = prev[0];
                for j in 1..=n {
                    curr[j] = prev[j] || curr[j - 1];
                }
            }
            0x3F => {
                // '?': exactly one char, never '.'.
                for j in 1..=n {
                    curr[j] = prev[j - 1] && p_string[j - 1] != b'.' as u32;
                }
            }
            pat => {
                for j in 1..=n {
                    let s = p_string[j - 1];
                    let same = if p_case_sensitive {
                        s == pat
                    } else {
                        ucaps::find_upper(s) == ucaps::find_upper(pat)
                    };
                    curr[j] = prev[j - 1] && same;
                }
            }
        }
        prev = curr;
    }
    prev[n]
}

/// Upstream `_to_int`: accumulate digits in `u64` up to `p_to`
/// characters; `-` toggles the sign only while `integer == 0`;
/// non-digits are ignored; saturates on overflow.
fn to_int_upstream(data: &[u32]) -> i64 {
    let mut integer: u64 = 0;
    let mut digits: u32 = 0;
    let mut positive = true;
    for &c in data {
        if char_utils::is_digit(c) {
            if digits > 18 {
                let overflow = integer > i64::MAX as u64 / 10
                    || (integer == i64::MAX as u64 / 10
                        && ((positive && c > b'7' as u32) || (!positive && c > b'8' as u32)));
                if overflow {
                    return if positive { i64::MAX } else { i64::MIN };
                }
            }
            integer = integer
                .wrapping_mul(10)
                .wrapping_add((c - b'0' as u32) as u64);
            digits += 1;
        } else if integer == 0 && c == b'-' as u32 {
            positive = !positive;
        }
    }
    if positive {
        integer as i64
    } else {
        (integer.wrapping_neg()) as i64
    }
}

/// Case-insensitive code-unit slice equality via the `ucaps` upper
/// mapping (used by `replacen`).
fn upper_eq_slice(a: &[u32], b: &[u32]) -> bool {
    a.len() == b.len() && (0..a.len()).all(|k| ucaps::find_upper(a[k]) == ucaps::find_upper(b[k]))
}

/// Upstream trailing-zero stripping for `String::num` (keeps one
/// digit after the period).
fn strip_trailing_zeros(s: &str) -> String {
    let mut buf = s.to_string();
    if !buf.contains('.') {
        return buf;
    }
    while buf.ends_with('0') {
        buf.pop();
    }
    if buf.ends_with('.') {
        buf.push('0');
    }
    buf
}

/// Upstream `built_in_strtod`: parse the longest valid numeric
/// prefix (`[-+]digits[.digits][(e|E)[+-]digits]`, `inf`, `nan`)
/// with correctly-rounded `f64` conversion.
fn built_in_strtod(data: &[u32]) -> f64 {
    let mut i = 0usize;
    // Leading whitespace is accepted upstream (strtod contract).
    while i < data.len() && data[i] <= 32 {
        i += 1;
    }
    let start = i;
    if i < data.len() && (data[i] == b'+' as u32 || data[i] == b'-' as u32) {
        i += 1;
    }
    let mut digits = 0usize;
    while i < data.len() && char_utils::is_digit(data[i]) {
        i += 1;
        digits += 1;
    }
    if i < data.len() && data[i] == b'.' as u32 {
        i += 1;
        while i < data.len() && char_utils::is_digit(data[i]) {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        // inf / nan (upstream strtod accepts both).
        let rest: Vec<u32> = data[start..].to_vec();
        let lower: Vec<u32> = rest.iter().map(|&c| ucaps::find_lower(c)).collect();
        if lower.starts_with(&[b'i' as u32, b'n' as u32, b'f' as u32]) {
            return if start > 0 && data[0] == b'-' as u32 {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            };
        }
        if lower.starts_with(&[b'n' as u32, b'a' as u32, b'n' as u32]) {
            return f64::NAN;
        }
        return 0.0;
    }
    if i < data.len() && (data[i] == b'e' as u32 || data[i] == b'E' as u32) {
        let save = i;
        let mut j = i + 1;
        if j < data.len() && (data[j] == b'+' as u32 || data[j] == b'-' as u32) {
            j += 1;
        }
        let mut exp_digits = 0usize;
        while j < data.len() && char_utils::is_digit(data[j]) {
            j += 1;
            exp_digits += 1;
        }
        if exp_digits > 0 {
            i = j;
        } else {
            i = save;
        }
    }
    let text: String = data[start..i]
        .iter()
        .map(|&c| char::from_u32(c).unwrap_or('\0'))
        .collect();
    text.parse::<f64>().unwrap_or(0.0)
}
