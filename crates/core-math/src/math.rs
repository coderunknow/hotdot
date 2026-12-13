//! Port of selected `core/math/math_funcs.h` helpers (Phases 1.1–1.2).
//!
//! Source-audited against Godot 4.9-dev `math_funcs.h` (commit `f2547cf`);
//! exact-equality-first semantics of `is_equal_approx` (handles infinities)
//! and `is_same` (NaN == NaN) match upstream. More `Math::*` functions are
//! added as Phase 1.2 proceeds.
use core::f32::consts::{PI, TAU};

/// Godot's float comparison epsilon (`CMP_EPSILON`, `math_defs.h`).
pub const CMP_EPSILON: f32 = 0.00001;

/// Approximate float equality (Godot `Math::is_equal_approx(a, b)`):
/// exact equality first (handles infinities), otherwise
/// `|a - b| < max(CMP_EPSILON * |a|, CMP_EPSILON)`.
#[inline]
pub fn is_equal_approx(a: f32, b: f32) -> bool {
    if a == b {
        return true;
    }
    let mut tolerance = CMP_EPSILON * a.abs();
    if tolerance < CMP_EPSILON {
        tolerance = CMP_EPSILON;
    }
    (a - b).abs() < tolerance
}

/// Approximate float equality with explicit tolerance (Godot
/// `Math::is_equal_approx(a, b, tolerance)`).
#[inline]
pub fn is_equal_approx_with_tol(a: f32, b: f32, tolerance: f32) -> bool {
    if a == b {
        return true;
    }
    (a - b).abs() < tolerance
}

/// Exact float equality treating NaN as equal to NaN (Godot
/// `Math::is_same`).
#[inline]
pub fn is_same(a: f32, b: f32) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

/// Returns `true` when the value is neither NaN nor infinite (Godot
/// `Math::is_finite`).
#[inline]
pub fn is_finite(v: f32) -> bool {
    v.is_finite()
}

/// Returns `true` when the value is within `CMP_EPSILON` of zero (Godot
/// `Math::is_zero_approx`).
#[inline]
pub fn is_zero_approx(v: f32) -> bool {
    v.abs() < CMP_EPSILON
}

/// Linear interpolation (`from + (to - from) * weight`, Godot
/// `Math::lerp`).
#[inline]
pub fn lerp(from: f32, to: f32, weight: f32) -> f32 {
    from + (to - from) * weight
}

/// Signed angular difference from `from` to `to` (Godot
/// `Math::angle_difference`, exact upstream formula
/// `fmod(2 * d, TAU) - d` with `d = fmod(to - from, TAU)`).
#[inline]
pub fn angle_difference(from: f32, to: f32) -> f32 {
    let difference = (to - from) % TAU;
    (2.0 * difference) % TAU - difference
}

/// Interpolates between angles along the shortest path (Godot
/// `Math::lerp_angle`).
#[inline]
pub fn lerp_angle(from: f32, to: f32, weight: f32) -> f32 {
    from + angle_difference(from, to) * weight
}

/// Returns how far `value` lies between `from` and `to` (Godot
/// `Math::inverse_lerp`).
#[inline]
pub fn inverse_lerp(from: f32, to: f32, value: f32) -> f32 {
    (value - from) / (to - from)
}

/// Maps `value` from the `[istart, istop]` range onto `[ostart, ostop]`
/// (Godot `Math::remap`).
#[inline]
pub fn remap(value: f32, istart: f32, istop: f32, ostart: f32, ostop: f32) -> f32 {
    lerp(ostart, ostop, inverse_lerp(istart, istop, value))
}

/// Cubic interpolation between `from` and `to` with tangents `pre`/`post`
/// (Godot `Math::cubic_interpolate`; note the parameter order
/// `from, to, pre, post`).
#[inline]
pub fn cubic_interpolate(from: f32, to: f32, pre: f32, post: f32, weight: f32) -> f32 {
    0.5 * ((from * 2.0)
        + (-pre + to) * weight
        + (2.0 * pre - 5.0 * from + 4.0 * to - post) * (weight * weight)
        + (-pre + 3.0 * from - 3.0 * to + post) * (weight * weight * weight))
}

/// Hermite-style smooth interpolation (Godot `Math::smoothstep`).
#[inline]
pub fn smoothstep(from: f32, to: f32, s: f32) -> f32 {
    let t = ((s - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Degrees to radians (Godot `Math::deg_to_rad`).
#[inline]
pub const fn deg_to_rad(degrees: f32) -> f32 {
    degrees * (PI / 180.0)
}

/// Radians to degrees (Godot `Math::rad_to_deg`).
#[inline]
pub const fn rad_to_deg(radians: f32) -> f32 {
    radians * (180.0 / PI)
}

/// Snaps `value` to the nearest multiple of `step`; unchanged when
/// `step == 0` (Godot `Math::snapped`).
#[inline]
pub fn snapped(value: f32, step: f32) -> f32 {
    if step != 0.0 {
        (value / step + 0.5).floor() * step
    } else {
        value
    }
}

/// Wraps `value` into `[min, max)` (Godot `Math::wrapf`; returns `min`
/// when the range is zero).
#[inline]
pub fn wrapf(value: f32, min: f32, max: f32) -> f32 {
    let range = max - min;
    if is_zero_approx(range) {
        return min;
    }
    let mut result = min + (value - min) % range;
    if result < min {
        result += range;
    }
    result
}

/// Wraps an integer into `[min, max)` (Godot `Math::wrapi`).
#[inline]
pub fn wrapi(value: i64, min: i64, max: i64) -> i64 {
    let range = max - min;
    if range == 0 {
        return min;
    }
    min + posmod_i64(value - min, range)
}

/// Positive modulo: result always in `[0, y)` for `y > 0` (Godot
/// `Math::posmod` for integers).
#[inline]
pub fn posmod_i64(x: i64, y: i64) -> i64 {
    let mut r = x % y;
    if (r < 0 && y > 0) || (r > 0 && y < 0) {
        r += y;
    }
    r
}

/// Positive modulo for floats (Godot `Math::fposmod`).
#[inline]
pub fn fposmod(x: f32, y: f32) -> f32 {
    let mut r = x % y;
    if (r < 0.0 && y > 0.0) || (r > 0.0 && y < 0.0) {
        r += y;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f32 = 1e-6;

    #[test]
    fn approx_helpers() {
        assert!(is_equal_approx(1.0, 1.0));
        assert!(is_equal_approx(f32::INFINITY, f32::INFINITY));
        assert!(!is_equal_approx(f32::INFINITY, f32::NEG_INFINITY));
        assert!(is_equal_approx(1.0, 1.0 + CMP_EPSILON / 2.0));
        assert!(!is_equal_approx(1.0, 1.1));
        assert!(is_equal_approx_with_tol(1.0, 1.05, 0.1));
        assert!(!is_equal_approx_with_tol(1.0, 1.2, 0.1));
        assert!(is_same(f32::NAN, f32::NAN));
        assert!(!is_equal_approx(f32::NAN, f32::NAN)); // NaN != NaN for approx
        assert!(is_finite(1.0));
        assert!(!is_finite(f32::NAN));
        assert!(!is_finite(f32::INFINITY));
        assert!(is_zero_approx(CMP_EPSILON / 2.0));
        assert!(!is_zero_approx(0.1));
    }

    #[test]
    fn lerp_family() {
        assert!((lerp(0.0, 10.0, 0.25) - 2.5).abs() <= EPS);
        assert!((inverse_lerp(0.0, 10.0, 2.5) - 0.25).abs() <= EPS);
        assert!((remap(5.0, 0.0, 10.0, 100.0, 200.0) - 150.0).abs() <= EPS);
        assert!((smoothstep(0.0, 1.0, -1.0)).abs() <= EPS);
        assert!((smoothstep(0.0, 1.0, 0.5) - 0.5).abs() <= EPS);
        assert!((smoothstep(0.0, 1.0, 2.0) - 1.0).abs() <= EPS);
    }

    #[test]
    fn angles() {
        // Shortest path: from 350° to 10° is +20°, not -340°.
        let from = deg_to_rad(350.0);
        let to = deg_to_rad(10.0);
        let mid = lerp_angle(from, to, 0.5);
        assert!((rad_to_deg(mid) - 0.0).abs() < 0.001 || (rad_to_deg(mid) - 360.0).abs() < 0.001);
        // Exact boundary: upstream fmod formula yields -PI for a half turn.
        assert!((angle_difference(0.0, PI) + PI).abs() <= EPS);
        assert!((angle_difference(0.0, -PI / 2.0) + PI / 2.0).abs() <= EPS);
    }

    #[test]
    fn rounding_and_wrap() {
        assert!((deg_to_rad(180.0) - PI).abs() <= EPS);
        assert!((rad_to_deg(PI) - 180.0).abs() <= EPS);
        assert!((snapped(1.4, 1.0) - 1.0).abs() <= EPS);
        assert!((snapped(1.4, 0.0) - 1.4).abs() <= EPS);
        assert!((wrapf(11.0, 0.0, 10.0) - 1.0).abs() <= EPS);
        assert!((wrapf(-1.0, 0.0, 10.0) - 9.0).abs() <= EPS);
        assert!((wrapf(5.0, 3.0, 3.0) - 3.0).abs() <= EPS); // zero range -> min
        assert_eq!(wrapi(11, 0, 10), 1);
        assert_eq!(wrapi(-1, 0, 10), 9);
        assert_eq!(wrapi(5, 3, 3), 3);
        assert_eq!(posmod_i64(-3, 7), 4);
        assert!((fposmod(-1.5, 4.0) - 2.5).abs() <= EPS);
    }

    #[test]
    fn cubic_interpolate_formula() {
        // At weight 0 -> from, at 1 -> to (cubic Hermite with tangents).
        assert!((cubic_interpolate(0.0, 10.0, -10.0, 20.0, 0.0) - 0.0).abs() <= EPS);
        assert!((cubic_interpolate(0.0, 10.0, -10.0, 20.0, 1.0) - 10.0).abs() <= EPS);
        // Midpoint with these tangents equals the plain midpoint:
        // 0.5*(0 + 10*0.5 + (40-20)*0.25 + (10-30+20)*0.125) = 5.0
        let mid = cubic_interpolate(0.0, 10.0, -10.0, 20.0, 0.5);
        assert!((mid - 5.0).abs() <= EPS);
    }
}
