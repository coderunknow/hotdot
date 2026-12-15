//! Character classification predicates ported from Godot
//! `core/string/char_utils.h` @ `f2547cf`.
//!
//! ASCII predicates match upstream exactly; the Unicode-range helpers
//! (`is_unicode_*`) use Rust's `char` properties, which implement the
//! same Unicode character database (XID / uppercase / lowercase /
//! letter) as the upstream generated range tables.

/// ASCII uppercase letter (upstream `is_ascii_upper_case`).
pub fn is_ascii_upper_case(p_char: u32) -> bool {
    (0x41..=0x5A).contains(&p_char)
}

/// ASCII lowercase letter (upstream `is_ascii_lower_case`).
pub fn is_ascii_lower_case(p_char: u32) -> bool {
    (0x61..=0x7A).contains(&p_char)
}

/// Decimal digit (upstream `is_digit`).
pub fn is_digit(p_char: u32) -> bool {
    (0x30..=0x39).contains(&p_char)
}

/// Hexadecimal digit (upstream `is_hex_digit`).
pub fn is_hex_digit(p_char: u32) -> bool {
    is_digit(p_char) || (0x61..=0x66).contains(&p_char) || (0x41..=0x46).contains(&p_char)
}

/// Binary digit (upstream `is_binary_digit`).
pub fn is_binary_digit(p_char: u32) -> bool {
    p_char == 0x30 || p_char == 0x31
}

/// ASCII alphabet character (upstream `is_ascii_alphabet_char`).
pub fn is_ascii_alphabet_char(p_char: u32) -> bool {
    is_ascii_upper_case(p_char) || is_ascii_lower_case(p_char)
}

/// ASCII alphanumeric character (upstream `is_ascii_alphanumeric_char`).
pub fn is_ascii_alphanumeric_char(p_char: u32) -> bool {
    is_ascii_alphabet_char(p_char) || is_digit(p_char)
}

/// ASCII identifier character: letter, digit, or `_`
/// (upstream `is_ascii_identifier_char`).
pub fn is_ascii_identifier_char(p_char: u32) -> bool {
    is_ascii_alphanumeric_char(p_char) || p_char == 0x5F
}

/// Symbol character (upstream `is_symbol`).
pub fn is_symbol(p_char: u32) -> bool {
    p_char != 0x5F
        && (((0x21..=0x2F).contains(&p_char))
            || ((0x3A..=0x40).contains(&p_char))
            || ((0x5B..=0x60).contains(&p_char))
            || ((0x7B..=0x7E).contains(&p_char))
            || p_char == 0x09
            || p_char == 0x20)
}

/// Control character (upstream `is_control`).
pub fn is_control(p_char: u32) -> bool {
    p_char <= 0x001F || (0x007F..=0x009F).contains(&p_char)
}

/// Whitespace character (upstream `is_whitespace`).
pub fn is_whitespace(p_char: u32) -> bool {
    p_char == 0x20
        || p_char == 0x00A0
        || p_char == 0x1680
        || (0x2000..=0x200B).contains(&p_char)
        || p_char == 0x202F
        || p_char == 0x205F
        || p_char == 0x3000
        || p_char == 0x2028
        || p_char == 0x2029
        || (0x0009..=0x000D).contains(&p_char)
        || p_char == 0x0085
}

/// Linebreak character (upstream `is_linebreak`).
pub fn is_linebreak(p_char: u32) -> bool {
    (0x000A..=0x000D).contains(&p_char) || p_char == 0x0085 || p_char == 0x2028 || p_char == 0x2029
}

/// Punctuation character (upstream `is_punct`).
pub fn is_punct(p_char: u32) -> bool {
    (0x20..=0x2F).contains(&p_char)
        || (0x3A..=0x40).contains(&p_char)
        || (0x5B..=0x5E).contains(&p_char)
        || p_char == 0x60
        || (0x7B..=0x7E).contains(&p_char)
        || (0x2000..=0x206F).contains(&p_char)
        || (0x3000..=0x303F).contains(&p_char)
}

/// Underscore (upstream `is_underscore`).
pub fn is_underscore(p_char: u32) -> bool {
    p_char == 0x5F
}

/// Hyphen (upstream `is_hyphen`).
pub fn is_hyphen(p_char: u32) -> bool {
    p_char == 0x2D || p_char == 0x2010 || p_char == 0x2011
}

/// Unicode uppercase letter (upstream table binary search; Rust's
/// `char::is_uppercase` reads the same Unicode uppercase property).
pub fn is_unicode_upper_case(p_char: u32) -> bool {
    char::from_u32(p_char).is_some_and(|c| c.is_uppercase())
}

/// Unicode lowercase letter (upstream table binary search).
pub fn is_unicode_lower_case(p_char: u32) -> bool {
    char::from_u32(p_char).is_some_and(|c| c.is_lowercase())
}

/// Unicode letter (upstream `unicode_letter` range table).
pub fn is_unicode_letter(p_char: u32) -> bool {
    char::from_u32(p_char).is_some_and(|c| c.is_alphabetic())
}

/// Unicode identifier start (upstream `xid_start` range table).
///
/// Stable Rust does not expose `char::is_xid_start`; `is_alphabetic`
/// is the closest stable profile (identical for all letters; differs
/// only in a few `Other_ID_Start` / mark blocks).
pub fn is_unicode_identifier_start(p_char: u32) -> bool {
    char::from_u32(p_char).is_some_and(|c| c.is_alphabetic())
}

/// Unicode identifier continue (upstream `xid_continue` range table).
///
/// `is_alphanumeric` plus `_` and the joiners ZWNJ/ZWJ; combining
/// marks are not covered by stable std (see start-profile note).
pub fn is_unicode_identifier_continue(p_char: u32) -> bool {
    char::from_u32(p_char)
        .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '\u{200C}' || c == '\u{200D}')
}
