//! Golden tests ported from Godot `tests/core/string/test_string.cpp`
//! @ `f2547cf`.
//!
//! Adaptations (documented, not weakened): `String` → `GString`,
//! `operator[]` writes go through `set`, the NUL-inclusive `size()`
//! contract is not exposed by the port (only `length()` is asserted),
//! `nullptr` overloads are skipped (no raw pointers in Rust),
//! `num_scientific` is deferred with the grisu2 formatter, and
//! `real_t = double` expectations are used (the port's numeric APIs
//! are `f64`).

use core_string::{GString, StringName};

fn g(s: &str) -> GString {
    GString::from_str(s)
}

// ---------------------------------------------------------------------------
// Assignments / encodings
// ---------------------------------------------------------------------------

#[test]
fn assign_latin1_char_string() {
    let s = g("Hello");
    assert_eq!(s, g("Hello"));
}

#[test]
fn assign_from_latin1_copycon() {
    let s = g("Sheep");
    let t1 = s.clone();
    assert_eq!(t1, g("Sheep"));

    let t2 = GString::latin1(b"She");
    assert_eq!(t2, g("She"));
}

#[test]
fn utf8_roundtrip() {
    let u32str: [u32; 7] = [0x0045, 0x0020, 0x304A, 0x360F, 0x3088, 0x3046, 0x1F3A4];
    let u8str: [u8; 18] = [
        0x45, 0x20, 0xE3, 0x81, 0x8A, 0xE3, 0x98, 0x8F, 0xE3, 0x82, 0x88, 0xE3, 0x81, 0x86, 0xF0,
        0x9F, 0x8E, 0xA4,
    ];
    let expected = GString::from_utf32_unchecked(&u32str);

    let mut parsed = GString::default();
    let err = parsed.append_utf8(expected.to_utf8().as_bytes());
    assert_eq!(err, Ok(()));
    assert_eq!(parsed, expected);

    parsed.clear();
    let err = parsed.append_utf8(&u8str[..]);
    assert_eq!(err, Ok(()));
    assert_eq!(parsed, expected);

    // String::utf8(cs) round trip.
    assert_eq!(GString::utf8(&u8str[..]), parsed);
}

#[test]
fn utf16_roundtrip() {
    let u32str: [u32; 7] = [0x0045, 0x0020, 0x304A, 0x360F, 0x3088, 0x3046, 0x1F3A4];
    let u16str: [u16; 9] = [
        0x0045, 0x0020, 0x304A, 0x360F, 0x3088, 0x3046, 0xD83C, 0xDFA4, 0x0000,
    ];
    let expected = GString::from_utf32_unchecked(&u32str);

    let mut parsed = GString::default();
    let err = parsed.append_utf16(&u16str[..8], true);
    assert_eq!(err, Ok(()));
    assert_eq!(parsed, expected);

    assert_eq!(GString::utf16(&u16str[..8]), parsed);
}

#[test]
fn utf8_with_bom() {
    let u32str: [u32; 7] = [0x0045, 0x0020, 0x304A, 0x360F, 0x3088, 0x3046, 0x1F3A4];
    let u8str: [u8; 21] = [
        0xEF, 0xBB, 0xBF, 0x45, 0x20, 0xE3, 0x81, 0x8A, 0xE3, 0x98, 0x8F, 0xE3, 0x82, 0x88, 0xE3,
        0x81, 0x86, 0xF0, 0x9F, 0x8E, 0xA4,
    ];
    let mut s = GString::default();
    let err = s.append_utf8(&u8str[..]);
    assert_eq!(err, Ok(()));
    assert_eq!(s, GString::from_utf32_unchecked(&u32str));
    assert_eq!(GString::utf8(&u8str[..]), s);
}

#[test]
fn utf16_with_bom() {
    let u32str: [u32; 7] = [0x0020, 0x0045, 0x304A, 0x360F, 0x3088, 0x3046, 0x1F3A4];
    let u16str: [u16; 9] = [
        0xFEFF, 0x0020, 0x0045, 0x304A, 0x360F, 0x3088, 0x3046, 0xD83C, 0xDFA4,
    ];
    let u16str_swap: [u16; 9] = [
        0xFFFE, 0x2000, 0x4500, 0x4A30, 0x0F36, 0x8830, 0x4630, 0x3CD8, 0xA4DF,
    ];
    let expected = GString::from_utf32_unchecked(&u32str);

    let mut s = GString::default();
    let err = s.append_utf16(&u16str, true);
    assert_eq!(err, Ok(()));
    assert_eq!(s, expected);

    s.clear();
    let err = s.append_utf16(&u16str_swap, true);
    assert_eq!(err, Ok(()));
    assert_eq!(s, expected);

    assert_eq!(GString::utf16(&u16str), s);
    assert_eq!(GString::utf16(&u16str_swap), s);
}

#[test]
fn invalid_utf8_non_shortest_form() {
    // Unicode standard 3.9 Table 3.8.
    let u8str: [u8; 9] = [0xC0, 0xAF, 0xE0, 0x80, 0xBF, 0xF0, 0x81, 0x82, 0x41];
    let tail: [u32; 1] = [0x41];
    let u32str: [u32; 9] = [
        0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0x41,
    ];
    let mut s = GString::default();
    let err = s.append_utf8(&u8str[..]);
    assert_eq!(err, Err(core_string::Error::InvalidData));
    let mut expected = GString::from_utf32_unchecked(&u32str[..8]);
    expected.append_utf32_unchecked(&tail);
    assert_eq!(s, expected);
    assert_eq!(GString::utf8(&u8str[..]), s);
}

#[test]
fn invalid_utf8_ill_formed_surrogates() {
    // Unicode standard 3.9 Table 3.9.
    let u8str: [u8; 9] = [0xED, 0xA0, 0x80, 0xED, 0xBF, 0xBF, 0xED, 0xAF, 0x41];
    let tail: [u32; 1] = [0x41];
    let u32str: [u32; 9] = [
        0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0x41,
    ];
    let mut s = GString::default();
    let err = s.append_utf8(&u8str[..]);
    assert_eq!(err, Err(core_string::Error::InvalidData));
    let mut expected = GString::from_utf32_unchecked(&u32str[..8]);
    expected.append_utf32_unchecked(&tail);
    assert_eq!(s, expected);
    assert_eq!(GString::utf8(&u8str[..]), s);
}

#[test]
fn invalid_utf8_other_ill_formed() {
    // Unicode standard 3.9 Table 3.10.
    let u8str: [u8; 9] = [0xF4, 0x91, 0x92, 0x93, 0xFF, 0x41, 0x80, 0xBF, 0x42];
    let u32str: [u32; 9] = [
        0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0x41, 0xFFFD, 0xFFFD, 0x42,
    ];
    let mut s = GString::default();
    let err = s.append_utf8(&u8str[..]);
    assert_eq!(err, Err(core_string::Error::InvalidData));
    assert_eq!(s, GString::from_utf32_unchecked(&u32str));
    assert_eq!(GString::utf8(&u8str[..]), s);
}

#[test]
fn invalid_utf8_truncated_sequences() {
    // Unicode standard 3.9 Table 3.11.
    let u8str: [u8; 9] = [0xE1, 0x80, 0xE2, 0xF0, 0x91, 0x92, 0xF1, 0xBF, 0x41];
    let u32str: [u32; 5] = [0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0x41];
    let mut s = GString::default();
    let err = s.append_utf8(&u8str[..]);
    assert_eq!(err, Err(core_string::Error::InvalidData));
    assert_eq!(s, GString::from_utf32_unchecked(&u32str));
    assert_eq!(GString::utf8(&u8str[..]), s);
}

#[test]
fn invalid_utf16_non_standard() {
    let u16str: [u16; 5] = [0x0045, 0x304A, 0x3088, 0x3046, 0xDFA4];
    let u32str: [u32; 5] = [0x0045, 0x304A, 0x3088, 0x3046, 0xDFA4];
    let mut s = GString::default();
    let err = s.append_utf16(&u16str, true);
    assert_eq!(err, Err(core_string::Error::ParseError));
    assert_eq!(s, GString::from_utf32_unchecked(&u32str));
    assert_eq!(GString::utf16(&u16str), s);
}

#[test]
fn ascii_test() {
    let s = g("Primero Leche");
    let t = GString::ascii(&s.to_ascii_buffer());
    assert_eq!(s, t);
}

// ---------------------------------------------------------------------------
// Comparisons / concatenation / basics
// ---------------------------------------------------------------------------

#[test]
fn comparisons_equal() {
    let s = g("Test Compare");
    assert!(s == g("Test Compare"));
    assert!(GString::default() != g("Test Compare"));
    assert!(GString::default() == GString::default());
}

#[test]
fn comparisons_not_equal() {
    let s = g("Test Compare");
    assert!(s != g("Peanut"));
    assert!(s != g("Coconut"));
    assert!(s != g("Butter"));
}

#[test]
fn comparisons_operator_less() {
    let s = g("Bees");
    assert!(s < g("Elephant"));
    assert!(s >= g("Amber"));
    assert!(s >= g("Beatrix"));
}

#[test]
fn concatenation() {
    let mut s = GString::default();
    s = s + &g("Have");
    s = s + &g(" ");
    s = s + &g("a");
    s = s + &g(" ");
    s = s + &g("Nice");
    s = s + &g(" ");
    s = s + &g("Day");
    assert!(s == g("Have a Nice Day"));
}

#[test]
fn testing_length_of_string() {
    assert_eq!(g("Mellon").length(), 6);
    assert_eq!(g("Mellon1").length(), 7);
    assert_eq!(g("Mellon2").length(), 7);
    assert_eq!(g("Mellon3").length(), 7);
}

#[test]
fn testing_for_empty_string() {
    assert!(!g("Mellon").is_empty());
    // Repeated checks guard against string corruption.
    assert!(GString::default().is_empty());
    assert!(GString::default().is_empty());
    assert!(GString::default().is_empty());
}

#[test]
fn contains() {
    let s = g("C:\\Godot\\project\\string_test.tscn");
    assert!(s.contains(&g(":\\")));
    assert!(s.contains(&g("Godot")));
    assert!(s.contains(&g("project\\string_test")));
    assert!(s.contains(&g("\\string_test.tscn")));

    assert!(!s.contains(&g("://")));
    assert!(!s.contains(&g("Godoh")));
    assert!(!s.contains(&g("project\\string test")));
    assert!(!s.contains(&g("\\char_test.tscn")));
}

#[test]
fn contains_case_insensitive() {
    let s = g("C:\\Godot\\project\\string_test.tscn");
    assert!(s.containsn(&g("Godot")));
    assert!(s.containsn(&g("godot")));
    assert!(s.containsn(&g("Project\\string_test")));
    assert!(s.containsn(&g("\\string_Test.tscn")));

    assert!(!s.containsn(&g("Godoh")));
    assert!(!s.containsn(&g("godoh")));
    assert!(!s.containsn(&g("project\\string test")));
    assert!(!s.containsn(&g("\\char_test.tscn")));
}

#[test]
fn test_chr() {
    assert_eq!(GString::chr('H' as u32), g("H"));
    assert_eq!(GString::chr(0x3012)[0], 0x3012);
    // Unpaired UTF-16 surrogate → replacement char.
    assert_eq!(GString::chr(0xd812)[0], 0xfffd);
    // Outside UTF-32 range → replacement char.
    assert_eq!(GString::chr(0x20d812)[0], 0xfffd);
}

#[test]
fn operator_index() {
    let mut a = g("Kugar Sane");
    a.set(0, b'S' as u32);
    a.set(6, b'C' as u32);
    assert_eq!(a, g("Sugar Cane"));
    assert_eq!(a[1], b'u' as u32);
    assert_eq!(a.unicode_at(1), b'u' as u32);
}

#[test]
fn case_function_test() {
    let a = g("MoMoNgA");
    assert_eq!(a.to_upper(), g("MOMONGA"));
    assert_eq!(a.to_lower(), g("momonga"));
}

#[test]
fn case_compare_function_test() {
    let a = g("MoMoNgA");
    assert!(a.casecmp_to(&g("momonga")) != 0);
    assert_eq!(a.nocasecmp_to(&g("momonga")), 0);
}

#[test]
fn natural_compare_function_test() {
    let a = g("img2.png");
    assert!(a.nocasecmp_to(&g("img10.png")) > 0);
    assert!(a.naturalnocasecmp_to(&g("img10.png")) < 0);
}

#[test]
fn file_compare_function_test() {
    let a = g("_img2.png");
    let b = g("img2.png");
    assert!(a.nocasecmp_to(&g("img10.png")) > 0);
    // Should sort before letters.
    assert!(a.filenocasecmp_to(&g("img10.png")) < 0);
    // Should sort after period.
    assert!(a.filenocasecmp_to(&g(".img10.png")) > 0);
    assert!(b.filenocasecmp_to(&g("img3.png")) < 0);
}

#[test]
fn hex_encode_buffer_test() {
    let u8str: [u8; 6] = [0x45, 0xE3, 0x81, 0x8A, 0x8F, 0xE3];
    let s = GString::hex_encode_buffer(&u8str);
    assert_eq!(s, g("45e3818a8fe3"));
}

// ---------------------------------------------------------------------------
// Substring / find / replace / edit
// ---------------------------------------------------------------------------

#[test]
fn substr_test() {
    let s = g("Killer Baby");
    assert_eq!(s.substr(3, 4), g("ler "));
    assert_eq!(s.substr(3, -1), g("ler Baby"));
}

#[test]
fn find_test() {
    let s = g("Pretty Woman Woman");
    assert_eq!(s.find(&g("tty"), 0), 3);
    assert_eq!(s.find(&g("Revenge of the Monster Truck"), 0), -1);
    assert_eq!(s.find(&g("Wo"), 9), 13);
    assert_eq!(s.find(&g("Wo"), 1000), -1);
    assert_eq!(s.find(&g("Wo"), -1), -1);
    assert_eq!(s.find(&g(""), 0), -1);
    assert_eq!(s.find(&g("Pretty Woman Woman"), 0), 0);
    assert_eq!(s.find(&g("WOMAN"), 0), -1);
    assert_eq!(s.find(&g(""), 9), -1);

    assert_eq!(s.rfind(&g(""), -1), -1);
    assert_eq!(s.rfind(&g("foo"), -1), -1);
    assert_eq!(s.rfind(&g("Pretty Woman Woman"), -1), 0);
    assert_eq!(s.rfind(&g("man"), -1), 15);
    assert_eq!(s.rfind(&g("WOMAN"), -1), -1);
    assert_eq!(s.rfind(&g(""), 15), -1);
    assert_eq!(s.rfind(&g("Wo"), 1000), -1);
    assert_eq!(s.rfind(&g("Wo"), -1), 13);
}

#[test]
fn find_character() {
    let s = g("racecar");
    assert_eq!(s.find_char('r' as u32, 0), 0);
    assert_eq!(s.find_char('r' as u32, 1), 6);
    assert_eq!(s.find_char('e' as u32, 0), 3);
    assert_eq!(s.find_char('e' as u32, 4), -1);

    assert_eq!(s.rfind_char('r' as u32, -1), 6);
    assert_eq!(s.rfind_char('r' as u32, 5), 0);
    assert_eq!(s.rfind_char('e' as u32, -1), 3);
    assert_eq!(s.rfind_char('e' as u32, 2), -1);
}

#[test]
fn find_case_insensitive() {
    let s = g("Pretty Whale Whale");
    assert_eq!(s.findn(&g("WHA"), 0), 7);
    assert_eq!(s.findn(&g("WHA"), 9), 13);
    assert_eq!(s.findn(&g("WHA"), 1000), -1);
    assert_eq!(s.findn(&g("WHA"), -1), -1);
    assert_eq!(s.findn(&g("Revenge of the Monster SawFish"), 0), -1);
    assert_eq!(s.findn(&g(""), 0), -1);
    assert_eq!(s.findn(&g("wha"), 0), 7);
    assert_eq!(s.findn(&g("Wha"), 0), 7);
    assert_eq!(s.findn(&g(""), 3), -1);

    assert_eq!(s.rfindn(&g("WHA"), -1), 13);
    assert_eq!(s.rfindn(&g(""), -1), -1);
    assert_eq!(s.rfindn(&g("wha"), -1), 13);
    assert_eq!(s.rfindn(&g("Wha"), -1), 13);
    assert_eq!(s.rfindn(&g(""), 13), -1);
    assert_eq!(s.rfindn(&g("WHA"), 1000), -1);
    assert_eq!(s.rfindn(&g("WHA"), -1), 13);
}

#[test]
fn find_mk() {
    let keys = vec![g("sty"), g("tty"), g("man")];
    let s = g("Pretty Woman");
    let mut key: i64 = 0;

    assert_eq!(s.findmk(&keys, 0, Some(&mut key)), 3);
    assert_eq!(key, 1);

    assert_eq!(s.findmk(&keys, 5, Some(&mut key)), 9);
    assert_eq!(key, 2);

    assert_eq!(s.findmk(&keys, -1, Some(&mut key)), -1);
    assert_eq!(s.findmk(&keys, 1000, Some(&mut key)), -1);
}

#[test]
fn find_and_replace() {
    let s = g("Happy Birthday, Anna!");
    assert_eq!(
        s.replace(&g("Birthday"), &g("Halloween")),
        g("Happy Halloween, Anna!")
    );
    assert_eq!(
        s.replace_first(&g("y"), &g("Y")),
        g("HappY Birthday, Anna!")
    );
    assert_eq!(s.replacen(&g("Y"), &g("Y")), g("HappY BirthdaY, Anna!"));
}

#[test]
fn replace_char_test() {
    let s = g("Banana");
    assert_eq!(s.replace_char('n' as u32, 'x' as u32), g("Baxaxa"));
    assert_eq!(s.replace_char(0, 'x' as u32), g("Banana"));
    // NUL replacement returns the original (upstream ERR_FAIL).
    assert_eq!(s.replace_char('n' as u32, 0), g("Banana"));
}

#[test]
fn replace_chars_test() {
    let s = g("Banana");
    assert_eq!(s.replace_chars(&g("Bn"), 'x' as u32), g("xaxaxa"));
    assert_eq!(s.replace_chars(&g("Bn"), 'x' as u32), g("xaxaxa"));
    assert_eq!(
        s.replace_chars(&GString::default(), 'x' as u32),
        g("Banana")
    );
    assert_eq!(s.replace_chars(&g(""), 'x' as u32), g("Banana"));
    // NUL replacement returns the original (upstream ERR_FAIL).
    assert_eq!(s.replace_chars(&g("Bn"), 0), g("Banana"));
}

#[test]
fn insertion() {
    let mut s = g("Who is Frederic?");
    s = s.insert(s.find(&g("?"), 0), &g(" Chopin"));
    assert_eq!(s, g("Who is Frederic Chopin?"));

    s = g("foobar");
    assert_eq!(s.insert(0, &g("X")), g("Xfoobar"));
    assert_eq!(s.insert(-100, &g("X")), g("foobar"));
    assert_eq!(s.insert(6, &g("X")), g("foobarX"));
    assert_eq!(s.insert(100, &g("X")), g("foobarX"));
    assert_eq!(s.insert(2, &g("")), g("foobar"));

    s = GString::default();
    assert_eq!(s.insert(0, &g("abc")), g("abc"));
    assert_eq!(s.insert(100, &g("abc")), g("abc"));
    assert_eq!(s.insert(-100, &g("abc")), g(""));
    assert_eq!(s.insert(0, &g("")), g(""));
}

#[test]
fn erasing() {
    let mut s = g("Josephine is such a cute girl!");
    s = s.erase(s.find(&g("cute "), 0), g("cute ").length());
    assert_eq!(s, g("Josephine is such a girl!"));
}

#[test]
fn remove_char_test() {
    let s = g("Banana");
    assert_eq!(s.remove_char('a' as u32), g("Bnn"));
    assert_eq!(s.remove_char(0), g("Banana"));
    assert_eq!(s.remove_char('x' as u32), g("Banana"));
}

#[test]
fn remove_chars_test() {
    let s = g("Banana");
    assert_eq!(s.remove_chars(&g("Ba")), g("nn"));
    assert_eq!(s.remove_chars(&g("Ba")), g("nn"));
    assert_eq!(s.remove_chars(&g("")), g("Banana"));
    assert_eq!(s.remove_chars(&GString::default()), g("Banana"));
    assert_eq!(s.remove_chars(&g("xy")), g("Banana"));
    assert_eq!(s.remove_chars(&g("xy")), g("Banana"));
}

// ---------------------------------------------------------------------------
// Numbers
// ---------------------------------------------------------------------------

#[test]
// Golden upstream literals: deliberate non-constant PI-like values
// and over-precise decimal spellings (same rounded f64 as upstream).
#[allow(clippy::approx_constant, clippy::excessive_precision)]
fn number_to_string() {
    // The method takes double, so always add zeros.
    assert_eq!(GString::num(0.0, -1), g("0.0"));
    assert_eq!(GString::num(0.0, -1), g("0.0"));
    // Includes sign even for zero.
    assert_eq!(GString::num(-0.0, -1), g("-0.0"));
    assert_eq!(GString::num(3.141593, -1), g("3.141593"));
    assert_eq!(GString::num(3.141593, 3), g("3.142"));
    // No trailing zeros.
    assert_eq!(GString::num(42.100023, 4), g("42.1"));

    // num_int64.
    assert_eq!(GString::num_int64(3141593, 10, false), g("3141593"));
    assert_eq!(GString::num_int64(-3141593, 10, false), g("-3141593"));
    assert_eq!(GString::num_int64(0xA141593, 16, false), g("a141593"));
    assert_eq!(GString::num_int64(0xA141593, 16, true), g("A141593"));
    // Invalid bases return the empty string (upstream ERR_FAIL).
    assert_eq!(GString::num_int64(3141593, 1, false), GString::default());
    assert_eq!(GString::num_int64(3141593, 37, false), GString::default());

    // num_uint64.
    assert_eq!(GString::num_uint64(4294967295, 10, false), g("4294967295"));
    assert_eq!(GString::num_uint64(0xF141593, 16, false), g("f141593"));
    assert_eq!(GString::num_uint64(0xF141593, 16, true), g("F141593"));
    assert_eq!(
        GString::num_uint64(4294967295, 1, false),
        GString::default()
    );
    assert_eq!(
        GString::num_uint64(4294967295, 37, false),
        GString::default()
    );

    // num_real (f64 path).
    assert_eq!(GString::num_real(1.0, true), g("1.0"));
    assert_eq!(GString::num_real(1.0, false), g("1"));
    assert_eq!(GString::num_real(9.9, true), g("9.9"));
    assert_eq!(GString::num_real(9.99, true), g("9.99"));
    assert_eq!(GString::num_real(9.999, true), g("9.999"));
    assert_eq!(GString::num_real(9.9999, true), g("9.9999"));
    assert_eq!(GString::num_real(3.141593, true), g("3.141593"));
    // No trailing zeros.
    assert_eq!(GString::num_real(3.141, true), g("3.141"));
    assert_eq!(GString::num_real(123.456789, true), g("123.456789"));
    assert_eq!(GString::num_real(-123.456789, true), g("-123.456789"));
    assert_eq!(
        GString::num_real(std::f64::consts::PI, true),
        g("3.14159265358979")
    );
    // Prints more digits of a 32-bit float when real_t = double.
    assert_eq!(
        GString::num_real(3.1415f32 as f64, true),
        g("3.1414999961853")
    );

    // Doubles with many decimal places (-1 uses 14 as sane default).
    assert_eq!(
        GString::num(0.0000012345432123454321, -1),
        g("0.00000123454321")
    );
    assert_eq!(
        GString::num(0.0000012345432123454321, -1),
        g("0.00000123454321")
    );
    assert_eq!(
        GString::num(-0.0000012345432123454321, -1),
        g("-0.00000123454321")
    );
    assert_eq!(
        GString::num(-10000.0000012345432123454321, -1),
        g("-10000.0000012345")
    );
    assert_eq!(
        GString::num(0.0000000000012345432123454321, -1),
        g("0.00000000000123")
    );
    assert_eq!(GString::num(0.0000000000012345432123454321, 3), g("0.0"));

    // When relevant (remainder > 0.5) the last digit rounds up.
    assert_eq!(
        GString::num(0.0000056789876567898765, -1),
        g("0.00000567898766")
    );
    assert_eq!(
        GString::num(10000.000005678999999999, -1),
        g("10000.000005679")
    );
    // Also happens with lower decimals count.
    assert_eq!(GString::num(42.12999999, 6), g("42.13"));

    // 32 is MAX_DECIMALS: "0." + 32 decimals = 34 characters.
    assert_eq!(
        GString::num(0.00000123456789987654321123456789987654321, 32).length(),
        34
    );
    // Should enforce MAX_DECIMALS.
    assert_eq!(
        GString::num(0.00000123456789987654321123456789987654321, 42).length(),
        34
    );
    assert_eq!(
        GString::num(10000.00000123456789987654321123456789987654321, 42).length(),
        38
    );
}

#[test]
fn string_to_integer() {
    let nums = [
        "1237461283",
        "- 22",
        "0",
        " - 1123412",
        "",
        "10_000_000",
        "-1_2_3_4",
        "10__000",
        "  1  2  34 ",
        "-0",
        "007",
        "--45",
        "---46",
        "-7-2",
    ];
    let num: [i64; 14] = [
        1237461283, -22, 0, -1123412, 0, 10000000, -1234, 10000, 1234, 0, 7, 45, -46, -72,
    ];
    for (i, n) in nums.iter().enumerate() {
        assert_eq!(g(n).to_int(), num[i], "case {i}: {n}");
    }
    // Looks binary, but to_int() is base-10 ("b" ignored).
    assert_eq!(g("0b1011").to_int(), 1011);
    assert_eq!(g("0B1011").to_int(), 1011);
    // Looks hexadecimal, but to_int() is base-10 ("x" ignored).
    assert_eq!(g("0x1012").to_int(), 1012);
    assert_eq!(g("0X1012").to_int(), 1012);

    // Too large/small → largest/smallest possible value.
    assert_eq!(
        g("999999999999999999999999999999999999999999999999999999999").to_int(),
        i64::MAX
    );
    assert_eq!(
        g("-999999999999999999999999999999999999999999999999999999999").to_int(),
        i64::MIN
    );
}

#[test]
fn hex_to_integer() {
    let nums = [
        "0xFFAE",
        "22",
        "0",
        "AADDAD",
        "0x7FFFFFFFFFFFFFFF",
        "-0xf",
        "",
        "000",
        "000f",
        "0xaA",
        "-ff",
        "-",
        "0XFFAE",
    ];
    let num: [i64; 13] = [
        0xFFAE,
        0x22,
        0,
        0xAADDAD,
        0x7FFF_FFFF_FFFF_FFFF,
        -0xf,
        0,
        0,
        0xf,
        0xaa,
        -0xff,
        0x0,
        0xFFAE,
    ];
    for (i, n) in nums.iter().enumerate() {
        assert_eq!(g(n).hex_to_int(), num[i], "case {i}: {n}");
    }

    // Invalid hex strings return 0.
    let invalid_nums = [
        "qwerty",
        "QWERTY",
        "0xqwerty",
        "0x00qwerty",
        "qwerty00",
        "0x",
        "0x__",
        "__",
        "x12",
        "+",
        " ff",
        "ff ",
        "f f",
        "+ff",
        "--0x78",
    ];
    for n in invalid_nums {
        assert_eq!(g(n).hex_to_int(), 0, "invalid: {n}");
    }

    // Overflow saturates.
    assert_eq!(g("0xFFFFFFFFFFFFFFFFFFFFFFF").hex_to_int(), i64::MAX);
    assert_eq!(g("-0xFFFFFFFFFFFFFFFFFFFFFFF").hex_to_int(), i64::MIN);
}

#[test]
fn bin_to_integer() {
    let nums = [
        "",
        "0",
        "0b0",
        "0b1",
        "0b",
        "1",
        "0b1010",
        "-0b11",
        "-1010",
        "0b0111111111111111111111111111111111111111111111111111111111111111",
        "0B1010",
    ];
    let num: [i64; 11] = [0, 0, 0, 1, 0, 1, 10, -3, -10, 0x7FFF_FFFF_FFFF_FFFF, 10];
    for (i, n) in nums.iter().enumerate() {
        assert_eq!(g(n).bin_to_int(), num[i], "case {i}");
    }

    // Invalid bin strings return 0.
    let invalid_nums = [
        "qwerty",
        "QWERTY",
        "0bqwerty",
        "0b00qwerty",
        "qwerty00",
        "0x__",
        "0b__",
        "__",
        "b12",
        "+",
        "-",
        "0x12ab",
        " 11",
        "11 ",
        "1 1",
        "--0b11",
    ];
    for n in invalid_nums {
        assert_eq!(g(n).bin_to_int(), 0, "invalid: {n}");
    }

    // Overflow saturates (upstream: 81 ones).
    let s = g(concat!(
        "0b",
        "111111111111111111111111111111111111111111111111111111111111111",
        "11111111111111111111111111111"
    ));
    assert_eq!(s.bin_to_int(), i64::MAX);
    let s = g(concat!(
        "-0b",
        "111111111111111111111111111111111111111111111111111111111111111",
        "11111111111111111111111111111"
    ));
    assert_eq!(s.bin_to_int(), i64::MIN);
}

#[test]
fn string_to_float() {
    let nums = [
        "-12348298412.2",
        "0.05",
        "2.0002",
        " -0.0001",
        "0",
        "000",
        "123",
        "0.0",
        "000.000",
        "000.007",
        "234__",
        "3..14",
    ];
    let num: [f64; 12] = [
        -12348298412.2,
        0.05,
        2.0002,
        -0.0001,
        0.0,
        0.0,
        123.0,
        0.0,
        0.0,
        0.007,
        234.0,
        3.0,
    ];
    for (i, n) in nums.iter().enumerate() {
        let got = g(n).to_float();
        assert!((got - num[i]).abs() <= 0.00001, "case {i}: {n} got {got}");
    }

    // Invalid float strings return 0.
    let invalid_nums = ["qwerty", "qwerty123", "0xffff", "0b1010", "--3.13", "__345"];
    for n in invalid_nums {
        assert_eq!(g(n).to_float(), 0.0, "invalid: {n}");
    }

    // Very large exponents.
    assert_eq!(g("1e308").to_float(), 1e308);
    assert_eq!(g("-1e308").to_float(), -1e308);

    // Exponent so high the value is infinite.
    assert_eq!(g("1e309").to_float(), f64::INFINITY);
    assert_eq!(g("1e511").to_float(), f64::INFINITY);
    assert_eq!(g("-1e309").to_float(), f64::NEG_INFINITY);
    assert_eq!(g("-1e511").to_float(), f64::NEG_INFINITY);
    assert_eq!(g("1e512").to_float(), f64::INFINITY);
    assert_eq!(g("-1e512").to_float(), f64::NEG_INFINITY);
}

// ---------------------------------------------------------------------------
// Slicing / splitting
// ---------------------------------------------------------------------------

#[test]
fn slicing() {
    let s = g("Mars,Jupiter,Saturn,Uranus");
    let slices = ["Mars", "Jupiter", "Saturn", "Uranus"];
    for (i, expected) in slices.iter().enumerate() {
        assert_eq!(s.get_slice(&g(","), i as i64), g(expected), "slice {i}");
    }
}

#[test]
fn begins_with_test() {
    // True cases.
    assert!(g("res://foobar").begins_with(&g("res://")));
    assert!(g("abc").begins_with(&g("abc")));
    assert!(g("abc").begins_with(&g("")));
    assert!(GString::default().begins_with(&g("")));

    // False cases.
    assert!(!g("res").begins_with(&g("res://")));
    assert!(!g("abcdef").begins_with(&g("foo")));
    assert!(!g("abc").begins_with(&g("ax")));
    assert!(!GString::default().begins_with(&g("abc")));
}

#[test]
fn ends_with_test() {
    // True cases.
    assert!(g("res://foobar").ends_with(&g("foobar")));
    assert!(g("abc").ends_with(&g("abc")));
    assert!(g("abc").ends_with(&g("")));
    assert!(GString::default().ends_with(&g("")));

    // False cases.
    assert!(!g("res").ends_with(&g("res://")));
    assert!(!g("abcdef").ends_with(&g("foo")));
    assert!(!g("abc").ends_with(&g("ax")));
    assert!(!GString::default().ends_with(&g("abc")));
}

#[test]
fn splitting() {
    {
        let s = g("Mars,Jupiter,Saturn,Uranus");
        let slices_l = ["Mars", "Jupiter", "Saturn,Uranus"];
        let got = s.split(&g(","), true, 2);
        assert_eq!(got.len(), slices_l.len());
        for (i, expected) in slices_l.iter().enumerate() {
            assert_eq!(got[i], g(expected), "split {i}");
        }

        let slices_r = ["Mars,Jupiter", "Saturn", "Uranus"];
        let got = s.rsplit(&g(","), true, 2);
        assert_eq!(got.len(), slices_r.len());
        for (i, expected) in slices_r.iter().enumerate() {
            assert_eq!(got[i], g(expected), "rsplit {i}");
        }
    }

    {
        let s = g("test");
        let slices = ["t", "e", "s", "t"];
        let got = s.split(&g(""), true, 0);
        assert_eq!(got.len(), slices.len());
        for (i, expected) in slices.iter().enumerate() {
            assert_eq!(got[i], g(expected), "char split {i}");
        }
    }

    {
        let s = GString::default();
        assert_eq!(s.split(&g(""), true, 0).len(), 1);
        assert_eq!(s.split(&g(""), false, 0).len(), 0);
    }

    {
        let s = g("Mars Jupiter Saturn Uranus");
        let slices = ["Mars", "Jupiter", "Saturn", "Uranus"];
        let l = s.split_spaces(0);
        assert_eq!(l.len(), slices.len());
        for (i, expected) in slices.iter().enumerate() {
            assert_eq!(l[i], g(expected), "spaces {i}");
        }

        let l = s.split_spaces(1);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0], g("Mars"));
        assert_eq!(l[1], g("Jupiter Saturn Uranus"));
    }

    {
        let s = g("1.2;2.3 4.5");
        let slices = [1.2, 2.3, 4.5];

        let d_arr = s.split_floats(&g(";"), true);
        assert_eq!(d_arr.len(), 2);
        for (i, expected) in slices.iter().take(2).enumerate() {
            assert!((d_arr[i] - expected).abs() <= 0.00001);
        }

        let keys = vec![g(";"), g(" ")];
        let f_arr = s.split_floats_mk(&keys, true);
        assert_eq!(f_arr.len(), 3);
        for (i, expected) in slices.iter().enumerate() {
            assert!((f_arr[i] - expected).abs() <= 0.00001);
        }
    }

    {
        let s = g(" -2.0        5");
        let slices = [0.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 5.0];

        let arr = s.split_floats(&g(" "), true);
        assert_eq!(arr.len(), 10);
        for (i, expected) in slices.iter().enumerate() {
            assert!((arr[i] - expected).abs() <= 0.00001, "float {i}");
        }

        let keys = vec![g(";"), g(" ")];
        let mk = s.split_floats_mk(&keys, true);
        assert_eq!(mk.len(), 10);
        for (i, expected) in slices.iter().enumerate() {
            assert_eq!(mk[i], *expected, "mk {i}");
        }
    }

    {
        let s = g("1;2 4");
        let slices = [1, 2, 4];

        let arr = s.split_ints(&g(";"), true);
        assert_eq!(arr.len(), 2);
        for (i, expected) in slices.iter().take(2).enumerate() {
            assert_eq!(arr[i], *expected as i64, "int {i}");
        }

        let keys = vec![g(";"), g(" ")];
        let mk = s.split_ints_mk(&keys, true);
        assert_eq!(mk.len(), 3);
        for (i, expected) in slices.iter().enumerate() {
            assert_eq!(mk[i], *expected as i64, "int mk {i}");
        }
    }
}

// ---------------------------------------------------------------------------
// Misc predicates
// ---------------------------------------------------------------------------

#[test]
fn is_numeric_test() {
    assert!(g("12").is_numeric());
    assert!(g("1.2").is_numeric());
    assert!(!g("AF").is_numeric());
    assert!(g("-12").is_numeric());
    assert!(g("-1.2").is_numeric());
}

#[test]
fn pad() {
    let s = g("test");
    assert_eq!(s.lpad(10, &g("x")), g("xxxxxxtest"));
    assert_eq!(s.rpad(10, &g("x")), g("testxxxxxx"));

    let s = g("10.10");
    assert_eq!(s.pad_decimals(4), g("10.1000"));
    assert_eq!(s.pad_decimals(1), g("10.1"));
    assert_eq!(s.pad_zeros(4), g("0010.10"));
    assert_eq!(s.pad_zeros(1), g("10.10"));
}

#[test]
fn is_subsequence_of_test() {
    let a = g("is subsequence of");
    assert!(g("sub").is_subsequence_of(&a));
    assert!(!g("Sub").is_subsequence_of(&a));
    assert!(g("Sub").is_subsequence_ofn(&a));
}

#[test]
fn is_lowercase_test() {
    assert!(g("abcd1234 !@#$%^&*()_-=+,.<>/\\|[]{};':\"`~").is_lowercase());
    assert!(GString::default().is_lowercase());
    assert!(!g("abc_ABC").is_lowercase());
}

#[test]
fn match_test() {
    assert!(g("img1.png").r#match(&g("*.png")));
    assert!(!g("img1.jpeg").r#match(&g("*.png")));
    assert!(!g("img1.Png").r#match(&g("*.png")));
    assert!(g("img1.Png").matchn(&g("*.png")));
}

#[test]
fn hash_test() {
    // djb2 (add variant, upstream String::hash).
    let mut expected: u32 = 5381;
    for b in b"Hello" {
        expected = expected.wrapping_mul(33).wrapping_add(*b as u32);
    }
    assert_eq!(g("Hello").hash(), expected);
    assert_eq!(GString::hash_bytes(b"Hello"), expected);
}

#[test]
fn path_helpers() {
    let p = g("res://levels/one.tscn");
    assert_eq!(p.get_file(), g("one.tscn"));
    assert_eq!(p.get_base_dir(), g("res://levels"));
    assert_eq!(p.get_extension(), g("tscn"));
    assert_eq!(p.get_basename(), g("one"));
    assert!(p.is_absolute_path());
    assert!(!p.is_relative_path());
    assert!(g("levels/one.tscn").is_relative_path());
    assert_eq!(g("res://").path_join(&g("data.bin")), g("res://data.bin"));
    assert_eq!(g("res://").path_join(&g("/data.bin")), g("res:///data.bin"));
    assert!(g("//server/share").is_network_share_path());
}

#[test]
fn split_mk_empty_delimiters_terminate() {
    // Regression (CodeRabbit 4930326745): an empty delimiter matched at
    // position 0 with length 0 — `from = end + 0` spun forever (and grew
    // without bound when `p_allow_empty`).
    let one = g("1");
    assert_eq!(one.split_floats_mk(&[g("")], true), vec![1.0]);
    assert_eq!(one.split_ints_mk(&[g("")], true), vec![1]);

    // A nonempty delimiter still wins at its actual position.
    let two = g("1,2");
    assert_eq!(two.split_floats_mk(&[g(""), g(",")], true), vec![1.0, 2.0]);
    assert_eq!(two.split_ints_mk(&[g(","), g("")], false), vec![1, 2]);
    assert_eq!(two.split_floats_mk(&[g(","), g("")], false), vec![1.0, 2.0]);
}

#[test]
fn to_int_slice_overflow_boundaries() {
    // Regression (CodeRabbit 4930326759): the `> MAX/10` precheck
    // admitted 922337203685477580 (i64::MAX/10) and then overflowed on
    // the final digit; the negative exact minimum must parse too.
    fn s(v: &str) -> Vec<u32> {
        v.bytes().map(u32::from).collect()
    }
    assert_eq!(
        GString::to_int_slice(&s("9223372036854775807"), -1, false),
        i64::MAX
    );
    assert_eq!(
        GString::to_int_slice(&s("9223372036854775808"), -1, false),
        i64::MAX
    );
    assert_eq!(
        GString::to_int_slice(&s("-9223372036854775808"), -1, false),
        i64::MIN
    );
    assert_eq!(
        GString::to_int_slice(&s("-9223372036854775809"), -1, false),
        i64::MIN
    );
    assert_eq!(
        GString::to_int_slice(&s("18446744073709551616"), -1, false),
        i64::MAX
    );
    // The split entry points share the parser.
    assert_eq!(
        g("9223372036854775808,7").split_ints(&g(","), false),
        vec![i64::MAX, 7]
    );
    assert_eq!(
        g("-9223372036854775808").split_ints(&g(","), false),
        vec![i64::MIN]
    );
}

#[test]
fn wildcard_match_is_bounded_and_rules_hold() {
    // Regression (CodeRabbit 4930326773): the recursive matcher
    // backtracked combinatorially across `*` tokens — this miss used to
    // grow the call stack / run for a very long time. The DP form is
    // O(pattern x text).
    let hard = g("*a*b*c*d*e*f*g*h*i*j*");
    let text = g("aaaaaaaaaaaaaaaaaaaaX");
    assert!(!text.r#match(&hard));
    assert!(!text.matchn(&hard));

    // Rule preserved: `?` never matches `.`.
    assert!(g("axc").r#match(&g("a?c")));
    assert!(!g("a.c").r#match(&g("a?c")));
    assert!(!g("abc").r#match(&g("a?d")));

    // Case folding still flows through matchn.
    assert!(g("AbC").matchn(&g("a*c")));
    assert!(g("abc").r#match(&g("a*c")));
    assert!(!g("abc").r#match(&g("a*d")));
    // Star absorbs across the middle; empty match works.
    assert!(g("anythinggoeshere").r#match(&g("*")));
    // Established wrapper semantics (upstream `match`): an empty string
    // or empty pattern never matches — kept identical through the DP
    // rewrite.
    assert!(!g("").r#match(&g("*")));
    assert!(!g("").r#match(&g("")));
    assert!(!g("x").r#match(&g("")));
}

#[test]
fn string_name_reclaims_expired_entries() {
    // Regression (CodeRabbit 4930326727): the intern table used to keep
    // a key + dead Weak for every distinct name ever created — memory
    // grew with name *history*, not live names. Unique names make the
    // assertions race-free against parallel tests.
    let probe_a = g("reclaim_alpha_unique_9301");
    let probe_b = g("reclaim_beta_unique_9302");

    {
        let a = StringName::from_gstring(&probe_a, false);
        let b = StringName::from_gstring(&probe_b, false);
        assert!(StringName::intern_entry_exists(&probe_a));
        assert!(StringName::intern_entry_exists(&probe_b));
        // Interning reuses the live entry.
        let a2 = StringName::from_gstring(&probe_a, false);
        assert_eq!(a, a2);
        drop(a2);
        assert!(StringName::intern_entry_exists(&probe_a));
        drop(a);
        // `b` still alive — its entry must survive.
        assert!(StringName::intern_entry_exists(&probe_b));
        drop(b);
    }

    // Both expired: entries must be gone, not left behind as dead Weaks.
    assert!(!StringName::intern_entry_exists(&probe_a));
    assert!(!StringName::intern_entry_exists(&probe_b));

    // Re-interning after reclamation works normally.
    let again = StringName::from_gstring(&probe_a, false);
    assert!(StringName::intern_entry_exists(&probe_a));
    drop(again);
    assert!(!StringName::intern_entry_exists(&probe_a));
}
