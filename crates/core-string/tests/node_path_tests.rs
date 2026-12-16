//! Golden tests ported from Godot `tests/core/string/test_node_path.cpp`
//! @ `f2547cf`, plus `StringName` behavior tests (upstream has no
//! dedicated StringName test file; these cover the ported surface).

use core_string::{etr, etrn, gname, pname, rtr, rtrn, tpl, ttrc, GString, NodePath, StringName};

fn g(s: &str) -> GString {
    GString::from_str(s)
}

// ---------------------------------------------------------------------------
// test_node_path.cpp — Relative path
// ---------------------------------------------------------------------------

#[test]
fn relative_path() {
    let np = NodePath::from_str("Path2D/PathFollow2D/Sprite2D:position:x");

    assert_eq!(
        np.get_as_property_path(),
        NodePath::from_str(":Path2D/PathFollow2D/Sprite2D:position:x"),
        "The returned property path should match the expected value."
    );
    assert_eq!(
        np.get_concatenated_subnames(),
        "position:x",
        "The returned concatenated subnames should match the expected value."
    );

    assert_eq!(
        np.get_name(0),
        StringName::from_str("Path2D"),
        "The returned name at index 0 should match the expected value."
    );
    assert_eq!(
        np.get_name(1),
        StringName::from_str("PathFollow2D"),
        "The returned name at index 1 should match the expected value."
    );
    assert_eq!(
        np.get_name(2),
        StringName::from_str("Sprite2D"),
        "The returned name at index 2 should match the expected value."
    );
    assert_eq!(
        np.get_name(3),
        StringName::EMPTY,
        "The returned name at invalid index 3 should be empty."
    );
    assert_eq!(
        np.get_name(-1),
        StringName::EMPTY,
        "The returned name at invalid index -1 should be empty."
    );

    assert_eq!(
        np.get_name_count(),
        3,
        "The returned number of names should match the expected value."
    );

    assert_eq!(
        np.get_subname(0),
        StringName::from_str("position"),
        "The returned subname at index 0 should match the expected value."
    );
    assert_eq!(
        np.get_subname(1),
        StringName::from_str("x"),
        "The returned subname at index 1 should match the expected value."
    );
    assert_eq!(
        np.get_subname(2),
        StringName::EMPTY,
        "The returned subname at invalid index 2 should be empty."
    );
    assert_eq!(
        np.get_subname(-1),
        StringName::EMPTY,
        "The returned subname at invalid index -1 should be empty."
    );
    assert_eq!(
        np.get_subname_count(),
        2,
        "The returned number of subnames should match the expected value."
    );

    assert!(
        !np.is_absolute(),
        "The node path should be considered relative."
    );
    assert!(
        !np.is_empty(),
        "The node path shouldn't be considered empty."
    );
}

// ---------------------------------------------------------------------------
// test_node_path.cpp — Absolute path
// ---------------------------------------------------------------------------

#[test]
fn absolute_path() {
    let np = NodePath::from_str("/root/Sprite2D");

    assert_eq!(
        np.get_as_property_path(),
        NodePath::from_str(":root/Sprite2D"),
        "The returned property path should match the expected value."
    );
    assert_eq!(
        np.get_concatenated_subnames(),
        "",
        "The returned concatenated subnames should be empty."
    );

    assert_eq!(np.get_name(0), StringName::from_str("root"));
    assert_eq!(np.get_name(1), StringName::from_str("Sprite2D"));
    assert_eq!(np.get_name(2), StringName::EMPTY);
    assert_eq!(np.get_name(-1), StringName::EMPTY);

    assert_eq!(np.get_name_count(), 2);
    assert_eq!(np.get_subname_count(), 0);
    assert!(np.is_absolute(), "The node path should be absolute.");
    assert!(!np.is_empty(), "The node path shouldn't be empty.");
}

// ---------------------------------------------------------------------------
// test_node_path.cpp — Empty path
// ---------------------------------------------------------------------------

#[test]
fn empty_path() {
    let np = NodePath::from_str("");

    assert_eq!(
        np.get_as_property_path(),
        NodePath::from_str(""),
        "The returned property path should match the expected value."
    );
    assert_eq!(
        np.get_concatenated_subnames(),
        "",
        "The returned concatenated subnames should be empty."
    );

    assert_eq!(np.get_name_count(), 0);
    assert_eq!(np.get_subname_count(), 0);
    assert!(!np.is_absolute(), "The node path shouldn't be absolute.");
    assert!(np.is_empty(), "The node path should be empty.");
}

// ---------------------------------------------------------------------------
// test_node_path.cpp — Slice
// ---------------------------------------------------------------------------

#[test]
fn slice() {
    let rel = NodePath::from_str("Parent/Child:prop:subprop");
    let abs = NodePath::from_str("/root/Parent/Child:prop");

    assert_eq!(
        rel.slice(0, 2),
        NodePath::from_str("Parent/Child"),
        "The slice lower bound should be inclusive and the slice upper bound should be exclusive."
    );
    assert_eq!(
        rel.slice(3, i64::MAX),
        NodePath::from_str(":subprop"),
        "Slicing on the last index (length - 1) should return the last entry."
    );
    assert_eq!(
        rel.slice(1, i64::MAX),
        NodePath::from_str("Child:prop:subprop"),
        "Slicing without upper bound should return remaining entries after index."
    );
    assert_eq!(
        rel.slice(1, 3),
        NodePath::from_str("Child:prop"),
        "Slicing should include names and subnames."
    );
    assert_eq!(
        rel.slice(-1, i64::MAX),
        NodePath::from_str(":subprop"),
        "Slicing on -1 should return the last entry."
    );
    assert_eq!(
        rel.slice(0, -1),
        NodePath::from_str("Parent/Child:prop"),
        "Slicing up to -1 should include the second-to-last entry."
    );
    assert_eq!(
        rel.slice(-2, -1),
        NodePath::from_str(":prop"),
        concat!(
            "Slicing from negative to negative should treat lower bound as ",
            "inclusive and upper bound as exclusive."
        )
    );
    assert_eq!(
        rel.slice(0, 10),
        NodePath::from_str("Parent/Child:prop:subprop"),
        "Slicing past the length of the path should work like slicing up to the last entry."
    );
    assert_eq!(
        rel.slice(-10, 2),
        NodePath::from_str("Parent/Child"),
        concat!(
            "Slicing negatively past the length of the path should work like ",
            "slicing from the first entry."
        )
    );
    assert_eq!(
        rel.slice(1, 1),
        NodePath::from_str(""),
        "Slicing with a lower bound equal to upper bound should return empty path."
    );

    assert_eq!(
        abs.slice(0, 2),
        NodePath::from_str("/root/Parent"),
        "Slice from beginning of an absolute path should be an absolute path."
    );
    assert_eq!(
        abs.slice(1, 4),
        NodePath::from_str("Parent/Child:prop"),
        "Slice of an absolute path that does not start at the beginning should be a relative path."
    );
    assert_eq!(
        abs.slice(3, 4),
        NodePath::from_str(":prop"),
        "Slice of an absolute path that does not start at the beginning should be a relative path."
    );

    assert_eq!(
        NodePath::from_str("").slice(0, 1),
        NodePath::from_str(""),
        "Slice of an empty path should be an empty path."
    );
    assert_eq!(
        NodePath::from_str("").slice(-1, 2),
        NodePath::from_str(""),
        "Slice of an empty path should be an empty path."
    );
    assert_eq!(
        NodePath::from_str("/").slice(-1, 2),
        NodePath::from_str("/"),
        "Slice of an empty absolute path should be an empty absolute path."
    );
}

// ---------------------------------------------------------------------------
// StringName behavior (upstream surface; no dedicated upstream test file)
// ---------------------------------------------------------------------------

#[test]
fn string_name_interning() {
    let a = StringName::from_str("sprite");
    let b = StringName::from_str("sprite");
    let c = StringName::from_str("sprite2");

    // Interned: equal text shares the entry (upstream pointer eq).
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_eq!(a.data_unique_pointer(), b.data_unique_pointer());
    assert_ne!(a.data_unique_pointer(), c.data_unique_pointer());

    // Content comparison against strings.
    assert!(a == g("sprite"));
    assert!(a == "sprite");
    assert!(a != g("other"));
    assert!(StringName::EMPTY == g(""));
    assert!(StringName::EMPTY != g("x"));
}

#[test]
fn string_name_basics() {
    let empty = StringName::EMPTY;
    assert!(empty.is_empty());
    assert_eq!(empty.length(), 0);
    assert_eq!(empty.get(0), 0);
    assert!(!empty.is_node_unique_name());
    assert_eq!(empty.hash(), GString::hash_bytes(b""));

    let sn = StringName::from_str("%unique");
    assert!(!sn.is_empty());
    assert_eq!(sn.length(), 7);
    assert_eq!(sn.get(0), b'%' as u32);
    assert!(sn.is_node_unique_name());
    assert_eq!(sn.hash(), g("%unique").hash());

    let plain = StringName::from_str("plain");
    assert!(!plain.is_node_unique_name());
    assert_eq!(plain.string(), &g("plain"));
    assert_eq!(plain.to_string(), "plain");
}

#[test]
fn string_name_ordering_and_compare() {
    // Ordering follows interned-entry identity (upstream
    // `_data` pointer compare); equality stays content-shared.
    let a = StringName::from_str("alpha");
    let b = StringName::from_str("beta");
    assert!(a == StringName::from_str("alpha"));
    // Alphabetic helper compares text.
    assert!(StringName::alph_compare(&a, &b));
    assert!(!StringName::alph_compare(&b, &a));
    assert!(!StringName::alph_compare(&a, &a));
}

#[test]
fn node_path_string_rendering() {
    assert_eq!(
        NodePath::from_str("/root/Child:prop").to_gstring(),
        g("/root/Child:prop")
    );
    assert_eq!(NodePath::from_str("a/b").to_gstring(), g("a/b"));
    assert_eq!(NodePath::from_str("").to_gstring(), g(""));
    assert_eq!(NodePath::from_str("a:b").to_gstring(), g("a:b"));
}

#[test]
fn node_path_equality_and_hash() {
    let a = NodePath::from_str("/root/Child");
    let b = NodePath::from_str("/root/Child");
    let c = NodePath::from_str("root/Child");
    let d = NodePath::from_str("/root/Other");

    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_ne!(a, d);
    assert_ne!(a, NodePath::from_str(""));

    // Hash is consistent for equal paths and differs in the
    // relative/absolute complement (upstream shape).
    assert_eq!(a.hash(), b.hash());
    assert_ne!(a.hash(), c.hash());
    assert_eq!(NodePath::from_str("").hash(), 0);

    // Subname-only path equality.
    assert_eq!(NodePath::from_str(":a:b"), NodePath::from_str(":a:b"));
    assert_ne!(NodePath::from_str(":a:b"), NodePath::from_str(":a:c"));
}

#[test]
fn node_path_simplify() {
    let np = NodePath::from_str("/root/a/../b/./c");
    let simplified = np.simplified();
    assert_eq!(simplified, NodePath::from_str("/root/b/c"));
    // Original unchanged (value semantics / CoW).
    assert_eq!(np, NodePath::from_str("/root/a/../b/./c"));

    // Collapsing everything yields ".".
    assert_eq!(
        NodePath::from_str("a/..").simplified(),
        NodePath::from_str(".")
    );
    // Leading ".." survives.
    assert_eq!(
        NodePath::from_str("../a").simplified(),
        NodePath::from_str("../a")
    );
}

#[test]
fn node_path_rel_path_to() {
    let from = NodePath::from_str("/root/a/b");
    let to = NodePath::from_str("/root/a/c/d");
    assert_eq!(from.rel_path_to(&to), NodePath::from_str("../c/d"));

    // Same path -> "."
    assert_eq!(from.rel_path_to(&from), NodePath::from_str("."));

    // Non-absolute inputs yield the empty path (upstream ERR_FAIL).
    assert_eq!(
        NodePath::from_str("a").rel_path_to(&to),
        NodePath::from_str("")
    );
    assert_eq!(
        from.rel_path_to(&NodePath::from_str("c")),
        NodePath::from_str("")
    );
}

#[test]
fn node_path_concatenated_and_property() {
    let np = NodePath::from_str("/root/Child:prop:sub");
    assert_eq!(
        np.get_concatenated_names(),
        StringName::from_str("root/Child")
    );
    assert_eq!(
        np.get_concatenated_subnames(),
        StringName::from_str("prop:sub")
    );
    assert_eq!(np.get_names().len(), 2);
    assert_eq!(np.get_subnames().len(), 2);
    assert_eq!(np.get_total_name_count(), 4);

    // Property path folds names into the first subname.
    let prop = np.get_as_property_path();
    assert!(!prop.is_absolute());
    assert_eq!(prop.get_name_count(), 0);
    assert_eq!(prop.get_subname_count(), 3);
    assert_eq!(prop.get_subname(0), StringName::from_str("root/Child"));
    assert_eq!(prop.get_subname(1), StringName::from_str("prop"));
    assert_eq!(prop.get_subname(2), StringName::from_str("sub"));
}

// ---------------------------------------------------------------------------
// Translation hooks (ustring.h macros; identity without a server)
// ---------------------------------------------------------------------------

#[test]
fn translation_hooks() {
    let text = g("Hello");
    let plural = g("Helloes");
    let ctx = g("ctx");

    // ETR is extraction-only: returns the input unchanged.
    assert_eq!(etr(&text, &ctx), text);
    assert_eq!(etr(&text, &GString::default()), text);

    // ETRN picks the plural by count.
    assert_eq!(etrn(&text, &plural, 1, &ctx), text);
    assert_eq!(etrn(&text, &plural, 0, &ctx), plural);
    assert_eq!(etrn(&text, &plural, 2, &ctx), plural);

    // RTR is identity without a TranslationServer.
    assert_eq!(rtr(&text, &ctx), text);

    // RTRN uses count-based selection (see module docs).
    assert_eq!(rtrn(&text, &plural, 1, &ctx), text);
    assert_eq!(rtrn(&text, &plural, 7, &ctx), plural);

    // Identity markers.
    assert_eq!(ttrc(&text), text);
    assert_eq!(pname(&text), text);
    assert_eq!(gname(&text, &ctx), text);

    // TPL plural selection.
    assert_eq!(tpl(1, &text, &plural), text);
    assert_eq!(tpl(2, &text, &plural), plural);
}
