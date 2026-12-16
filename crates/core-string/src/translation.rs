//! Translation hooks from `core/string/ustring.h` @ `f2547cf`.
//!
//! Upstream these macros/functions route through
//! `TranslationServer`; the port has no translation infrastructure
//! (deferred with the Variant/Resource phases), so they are
//! identity passthroughs with the exact pure semantics that
//! upstream guarantees *without* a server:
//!
//! - `ETR` is documented upstream as "string extraction only, and
//!   will just return the string it was given".
//! - `ETRN` picks the plural form by count, server or not.
//! - `RTR`/`RTRN` would call `TranslationServer` at runtime; with
//!   no server registered upstream they return the input unchanged
//!   (`RTR`) — `RTRN` uses the same count-based selection as
//!   `ETRN` (no plural rules without translations loaded).
//! - `TTRC`/`PNAME`/`GNAME` are identity markers upstream.
//!
//! Editor-only `TTR`/`DTR` variants are out of scope.

use crate::string::GString;

/// "Extractable TRanslate" (upstream `ETR`): returns `p_text`
/// unchanged; context is accepted for API fidelity.
pub fn etr(p_text: &GString, _p_context: &GString) -> GString {
    p_text.clone()
}

/// "Extractable TRanslate for N items" (upstream `ETRN`): returns
/// the singular for `p_n == 1`, otherwise the plural form.
pub fn etrn(p_text: &GString, p_text_plural: &GString, p_n: i64, _p_context: &GString) -> GString {
    if p_n == 1 {
        p_text.clone()
    } else {
        p_text_plural.clone()
    }
}

/// Runtime translate (upstream `RTR`): identity while the port has
/// no `TranslationServer`.
pub fn rtr(p_text: &GString, _p_context: &GString) -> GString {
    p_text.clone()
}

/// Runtime translate for N items (upstream `RTRN`): count-based
/// selection matching `ETRN`; a real server would apply plural
/// rules (deferred, see module docs).
pub fn rtrn(p_text: &GString, p_text_plural: &GString, p_n: i64, _p_context: &GString) -> GString {
    if p_n == 1 {
        p_text.clone()
    } else {
        p_text_plural.clone()
    }
}

/// Const marker for translatable C strings (upstream `TTRC`):
/// identity, extraction-tooling only.
pub fn ttrc(p_value: &GString) -> GString {
    p_value.clone()
}

/// Simple plural message (upstream `TPL`): singular when
/// `p_count == 1`, plural otherwise.
pub fn tpl(p_count: i64, p_singular: &GString, p_plural: &GString) -> GString {
    if p_count == 1 {
        p_singular.clone()
    } else {
        p_plural.clone()
    }
}

/// Editor property-name marker (upstream `PNAME`): identity.
pub fn pname(p_value: &GString) -> GString {
    p_value.clone()
}

/// Editor property-group marker (upstream `GNAME`): identity;
/// `p_prefix` is extraction-only.
pub fn gname(p_value: &GString, _p_prefix: &GString) -> GString {
    p_value.clone()
}
