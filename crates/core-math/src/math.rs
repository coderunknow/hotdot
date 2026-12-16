//! Port of selected `core/math/math_funcs.h` helpers (Phases 1.1–1.2).
//!
//! Source-audited against Godot 4.9-dev `math_funcs.h` (commit `f2547cf`);
//! exact-equality-first semantics of `is_equal_approx` (handles infinities)
//! and `is_same` (NaN == NaN) match upstream. More `Math::*` functions are
//! added as Phase 1.2 proceeds.
use core::f32::consts::{PI, TAU};

/// Godot's float comparison epsilon (`CMP_EPSILON`, `math_defs.h`).
pub const CMP_EPSILON: f32 = 0.00001;

/// Point-on-plane comparison epsilon (`CMP_POINT_IN_PLANE_EPSILON`,
/// `math_defs.h`).
pub const CMP_POINT_IN_PLANE_EPSILON: f32 = 0.00001;

/// Unit-size tolerance (`UNIT_EPSILON`, `math_defs.h`; default build,
/// no `PRECISE_MATH_CHECKS`).
pub const UNIT_EPSILON: f32 = 0.001;

/// `1 / sqrt(2)` (Godot `Math::SQRT12`).
pub const SQRT12: f32 = core::f32::consts::FRAC_1_SQRT_2;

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

/// Positive modulo for floats — always adds `y` when the remainder is
/// negative (Godot `Math::fposmodp`, used by `AABB.quantize`; differs
/// from [`fposmod`] for negative divisors).
#[inline]
pub fn fposmodp(x: f32, y: f32) -> f32 {
    let mut r = x % y;
    if r < 0.0 {
        r += y;
    }
    // Upstream adds a signed zero to avoid returning `-0.0`.
    r + 0.0
}

/// Euler rotation orders (Godot `EulerOrder`, `math_defs.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EulerOrder {
    /// XYZ convention.
    XYZ,
    /// XZY convention.
    XZY,
    /// YXZ convention (Godot's default order).
    YXZ,
    /// YZX convention.
    YZX,
    /// ZXY convention.
    ZXY,
    /// ZYX convention.
    ZYX,
}

/// Godot `SIGN()` for floats: `-1`, `0`, or `+1`.
#[inline]
pub fn signf(v: f32) -> f32 {
    if v < 0.0 {
        -1.0
    } else if v > 0.0 {
        1.0
    } else {
        0.0
    }
}

/// Godot `Math::round` (`std::round`): half away from zero.
#[inline]
pub fn round(v: f32) -> f32 {
    v.round()
}

/// Godot `Math::floor` (`std::floor`).
#[inline]
pub fn floor(v: f32) -> f32 {
    v.floor()
}

/// Godot `Math::ceil` (`std::ceil`).
#[inline]
pub fn ceil(v: f32) -> f32 {
    v.ceil()
}

/// Godot `Math::fmod` (`std::fmod`): truncated remainder, sign of `x`.
#[inline]
pub fn fmod(x: f32, y: f32) -> f32 {
    x % y
}

/// Godot `Math::pow` (`std::pow`).
#[inline]
pub fn pow(x: f32, y: f32) -> f32 {
    x.powf(y)
}

/// Godot `Math::bezier_interpolate` (cubic Bezier, Wikipedia formula).
#[inline]
pub fn bezier_interpolate(start: f32, control_1: f32, control_2: f32, end: f32, t: f32) -> f32 {
    let omt = 1.0 - t;
    let omt2 = omt * omt;
    let omt3 = omt2 * omt;
    let t2 = t * t;
    let t3 = t2 * t;
    start * omt3 + control_1 * omt2 * t * 3.0 + control_2 * omt * t2 * 3.0 + end * t3
}

/// Godot `Math::bezier_derivative` (derivative of the cubic Bezier).
#[inline]
pub fn bezier_derivative(start: f32, control_1: f32, control_2: f32, end: f32, t: f32) -> f32 {
    let omt = 1.0 - t;
    let omt2 = omt * omt;
    let t2 = t * t;
    (control_1 - start) * 3.0 * omt2
        + (control_2 - control_1) * 6.0 * omt * t
        + (end - control_2) * 3.0 * t2
}

/// Godot `Math::asin` — always clamps to `[-π/2, π/2]`.
#[inline]
pub fn asin(x: f32) -> f32 {
    if x < -1.0 {
        -core::f32::consts::FRAC_PI_2
    } else if x > 1.0 {
        core::f32::consts::FRAC_PI_2
    } else {
        x.asin()
    }
}

/// Godot `Math::acos` — always clamps to `[0, π]`.
#[inline]
pub fn acos(x: f32) -> f32 {
    if x < -1.0 {
        core::f32::consts::PI
    } else if x > 1.0 {
        0.0
    } else {
        x.acos()
    }
}

/// `CMP_EPSILON * CMP_EPSILON` (Godot `CMP_EPSILON2`).
pub const CMP_EPSILON2: f32 = CMP_EPSILON * CMP_EPSILON;

/// Godot `Math::cubic_interpolate_in_time` (Barry-Goldman method).
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn cubic_interpolate_in_time(
    from: f32,
    to: f32,
    pre: f32,
    post: f32,
    weight: f32,
    to_t: f32,
    pre_t: f32,
    post_t: f32,
) -> f32 {
    let t = lerp(0.0, to_t, weight);
    let w_a1 = if pre_t == 0.0 {
        0.0
    } else {
        (t - pre_t) / -pre_t
    };
    let a1 = lerp(pre, from, w_a1);
    let w_a2 = if to_t == 0.0 { 0.5 } else { t / to_t };
    let a2 = lerp(from, to, w_a2);
    let w_a3 = if post_t - to_t == 0.0 {
        1.0
    } else {
        (t - to_t) / (post_t - to_t)
    };
    let a3 = lerp(to, post, w_a3);
    let w_b1 = if to_t - pre_t == 0.0 {
        0.0
    } else {
        (t - pre_t) / (to_t - pre_t)
    };
    let b1 = lerp(a1, a2, w_b1);
    let w_b2 = if post_t == 0.0 { 1.0 } else { t / post_t };
    let b2 = lerp(a2, a3, w_b2);
    let w_final = if to_t == 0.0 { 0.5 } else { t / to_t };
    lerp(b1, b2, w_final)
}

/// Godot `Math::fract` — fractional part (`value - floor(value)`).
#[inline]
pub fn fract(value: f32) -> f32 {
    value - floor(value)
}

/// Godot `Math::cubic_interpolate_angle` — folds pre/to/post through the
/// shortest path around the circle before the cubic blend.
#[inline]
pub fn cubic_interpolate_angle(from: f32, to: f32, pre: f32, post: f32, weight: f32) -> f32 {
    let from_rot = from % TAU;
    let pre_diff = (pre - from_rot) % TAU;
    let pre_rot = from_rot + (2.0 * pre_diff) % TAU - pre_diff;
    let to_diff = (to - from_rot) % TAU;
    let to_rot = from_rot + (2.0 * to_diff) % TAU - to_diff;
    let post_diff = (post - to_rot) % TAU;
    let post_rot = to_rot + (2.0 * post_diff) % TAU - post_diff;
    cubic_interpolate(from_rot, to_rot, pre_rot, post_rot, weight)
}

/// Godot `Math::cubic_interpolate_angle_in_time` — angle-unfolded
/// `cubic_interpolate_in_time`.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn cubic_interpolate_angle_in_time(
    from: f32,
    to: f32,
    pre: f32,
    post: f32,
    weight: f32,
    to_t: f32,
    pre_t: f32,
    post_t: f32,
) -> f32 {
    let from_rot = from % TAU;
    let pre_diff = (pre - from_rot) % TAU;
    let pre_rot = from_rot + (2.0 * pre_diff) % TAU - pre_diff;
    let to_diff = (to - from_rot) % TAU;
    let to_rot = from_rot + (2.0 * to_diff) % TAU - to_diff;
    let post_diff = (post - to_rot) % TAU;
    let post_rot = to_rot + (2.0 * post_diff) % TAU - post_diff;
    cubic_interpolate_in_time(
        from_rot, to_rot, pre_rot, post_rot, weight, to_t, pre_t, post_t,
    )
}

/// Godot `Math::move_toward`.
#[inline]
pub fn move_toward(from: f32, to: f32, delta: f32) -> f32 {
    if (to - from).abs() <= delta {
        to
    } else {
        from + signf(to - from) * delta
    }
}

/// Godot `Math::rotate_toward` — signed shortest-path step; a negative
/// `delta` never moves further than π away from `to` (upstream clamp).
#[inline]
pub fn rotate_toward(from: f32, to: f32, delta: f32) -> f32 {
    let difference = angle_difference(from, to);
    let abs_difference = difference.abs();
    let sign = if difference >= 0.0 { 1.0 } else { -1.0 };
    from + delta.clamp(abs_difference - PI, abs_difference) * sign
}

/// Godot `Math::pingpong` — triangle wave in `[0, length]`.
#[inline]
pub fn pingpong(value: f32, length: f32) -> f32 {
    if length != 0.0 {
        (fract((value - length) / (length * 2.0)) * length * 2.0 - length).abs()
    } else {
        0.0
    }
}

/// Godot `Math::db_to_linear` (upstream `ln(10)/20` constant, f32-rounded).
#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    exp(db * 0.115129255)
}

/// Godot `Math::linear_to_db` (upstream `20/ln(10)` constant, f32-rounded).
#[inline]
pub fn linear_to_db(linear: f32) -> f32 {
    log(linear) * 8.685889
}

/// Godot `Math::division_no_overflow` (i64): `den == -1` wraps instead of
/// panicking on `i64::MIN / -1` (upstream casts through `uint64_t`).
#[inline]
pub fn division_no_overflow(num: i64, den: i64) -> i64 {
    if den == -1 {
        num.wrapping_neg()
    } else {
        num / den
    }
}

/// Godot `Math::modulo_no_overflow` (i64): `den == -1` yields `0`.
#[inline]
pub fn modulo_no_overflow(num: i64, den: i64) -> i64 {
    if den == -1 {
        0
    } else {
        num % den
    }
}

/// Godot `Math::division_round_up` (i64 overload; upstream uses an `i32`
/// offset here — the value is `-1`/`1`, so the width does not matter).
#[inline]
pub fn division_round_up(num: i64, den: i64) -> i64 {
    let offset = if num < 0 && den < 0 { 1 } else { -1 };
    (num + den + offset) / den
}

/// Godot `Math::snap_scalar`.
#[inline]
pub fn snap_scalar(offset: f32, step: f32, target: f32) -> f32 {
    if step != 0.0 {
        snapped(target - offset, step) + offset
    } else {
        target
    }
}

/// Godot `Math::snap_scalar_separation` — snap to `step + separation`
/// grid, then pick the candidate closer to `target`.
#[inline]
pub fn snap_scalar_separation(offset: f32, step: f32, target: f32, separation: f32) -> f32 {
    if step != 0.0 {
        let a = snapped(target - offset, step + separation) + offset;
        let mut b = a;
        if target >= 0.0 {
            b -= separation;
        } else {
            b += step;
        }
        if (target - a).abs() < (target - b).abs() {
            a
        } else {
            b
        }
    } else {
        target
    }
}

/// Godot `Math::fast_ftoi` — `std::rint` semantics (round half to even).
#[inline]
pub fn fast_ftoi(value: f32) -> i32 {
    value.round_ties_even() as i32
}
/// Godot `ClockDirection` (`math_defs.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockDirection {
    /// Upstream `CLOCKWISE` (the `get_plane`/`Plane` default).
    Clockwise,
    /// Upstream `COUNTERCLOCKWISE`.
    CounterClockwise,
}

/// Godot `Math::ease` — easing curve for `x` in `[0, 1]` (inputs are
/// clamped): `c > 1` power-out, `0 < c < 1` power-in, `c < 0` inout
/// (half-and-half), `c == 0` returns `0.0` — upstream's
/// `// no ease (raw)` branch, quirk preserved verbatim.
#[inline]
pub fn ease(x: f32, c: f32) -> f32 {
    let x = x.clamp(0.0, 1.0); // Upstream if-chain; NaN passes through both.
    if c > 0.0 {
        if c < 1.0 {
            1.0 - pow(1.0 - x, 1.0 / c)
        } else {
            pow(x, c)
        }
    } else if c < 0.0 {
        // Inout ease.
        if x < 0.5 {
            pow(x * 2.0, -c) * 0.5
        } else {
            (1.0 - pow(1.0 - (x - 0.5) * 2.0, -c)) * 0.5 + 0.5
        }
    } else {
        0.0 // Upstream: `return 0; // no ease (raw)`.
    }
}

/// Godot `Math::step_decimals` — decimal places needed to represent the
/// fractional part of `step` (editor step precision; f32 per ADR-010).
#[inline]
pub fn step_decimals(step: f32) -> i32 {
    // Somehow compensate for floating point error (upstream table).
    const SD: [f32; 10] = [
        0.9999,
        0.09999,
        0.009999,
        0.0009999,
        0.00009999,
        0.000009999,
        0.0000009999,
        0.00000009999,
        0.000000009999,
        0.0000000009999,
    ];
    let abs = step.abs();
    let decs = abs - abs.trunc(); // Strip away integer part.
    for (i, &sd) in SD.iter().enumerate() {
        if decs >= sd {
            return i as i32;
        }
    }
    0
}

/// Godot `Math::range_step_decimals` — editor float ranges; a step of 0
/// means no decimal limit (`16` = `String::num` max).
#[inline]
pub fn range_step_decimals(step: f32) -> i32 {
    if step < 0.0000000000001 {
        16
    } else {
        step_decimals(step)
    }
}

/// Godot `Math::modf` — splits `x` into `(fractional, integral)`,
/// matching upstream `Math::modf(x, &intpart)` (return value first,
/// out-param second); both parts keep the sign of `x` (C `std::modf`).
#[inline]
pub fn modf(x: f32) -> (f32, f32) {
    (x.fract(), x.trunc())
}

/// Godot `Math::larger_prime` — smallest table prime strictly greater
/// than `val`; `0` when the table is exhausted (upstream `ERR_FAIL`,
/// silent per convention).
#[inline]
pub fn larger_prime(val: u32) -> u32 {
    const PRIMES: [u32; 30] = [
        5, 13, 23, 47, 97, 193, 389, 769, 1543, 3079, 6151, 12289, 24593, 49157, 98317, 196613,
        393241, 786433, 1572869, 3145739, 6291469, 12582917, 25165843, 50331653, 100663319,
        201326611, 402653189, 805306457, 1610612741, 0, // Sentinel (upstream ERR_FAIL).
    ];
    for &p in PRIMES.iter() {
        if p == 0 {
            return 0;
        }
        if p > val {
            return p;
        }
    }
    0
}

/// Godot `Math::sin`.
#[inline]
pub fn sin(x: f32) -> f32 {
    x.sin()
}

/// Godot `Math::cos`.
#[inline]
pub fn cos(x: f32) -> f32 {
    x.cos()
}

/// Godot `Math::tan`.
#[inline]
pub fn tan(x: f32) -> f32 {
    x.tan()
}

/// Godot `Math::atan`.
#[inline]
pub fn atan(x: f32) -> f32 {
    x.atan()
}

/// Godot `Math::exp`.
#[inline]
pub fn exp(x: f32) -> f32 {
    x.exp()
}

/// Godot `Math::log` (natural logarithm).
#[inline]
pub fn log(x: f32) -> f32 {
    x.ln()
}

/// Godot `Math::sqrt`.
#[inline]
pub fn sqrt(x: f32) -> f32 {
    x.sqrt()
}

/// Godot `Math::abs`.
#[inline]
pub fn abs(x: f32) -> f32 {
    x.abs()
}

/// Godot `Math::sinh`.
#[inline]
pub fn sinh(x: f32) -> f32 {
    x.sinh()
}

/// Godot `Math::cosh`.
#[inline]
pub fn cosh(x: f32) -> f32 {
    x.cosh()
}

/// Godot `Math::tanh`.
#[inline]
pub fn tanh(x: f32) -> f32 {
    x.tanh()
}

/// Godot `Math::asinh`.
#[inline]
pub fn asinh(x: f32) -> f32 {
    x.asinh()
}

/// Godot `Math::acosh`.
#[inline]
pub fn acosh(x: f32) -> f32 {
    x.acosh()
}

/// Godot `Math::atanh`.
#[inline]
pub fn atanh(x: f32) -> f32 {
    x.atanh()
}

/// Godot `Math::sinc` — normalized sinc (`sin(x)/x`, 1 at 0).
#[inline]
pub fn sinc(x: f32) -> f32 {
    if x == 0.0 {
        1.0
    } else {
        sin(x) / x
    }
}

/// Godot `Math::sincn` — sinc in cycles (`sinc(PI * x)`).
#[inline]
pub fn sincn(x: f32) -> f32 {
    sinc(PI * x)
}

/// Godot `Math::atan2`.
#[inline]
pub fn atan2(y: f32, x: f32) -> f32 {
    y.atan2(x)
}

/// Godot `Math::log1p` — `ln(1 + x)` accurate for small `x`.
#[inline]
pub fn log1p(x: f32) -> f32 {
    x.ln_1p()
}

/// Godot `Math::log2`.
#[inline]
pub fn log2(x: f32) -> f32 {
    x.log2()
}

/// Godot `Math::is_nan` (upstream `p_val != p_val`).
#[inline]
pub fn is_nan(v: f32) -> bool {
    v.is_nan()
}

/// Godot `Math::is_inf` — `|v| == INF` (sign-agnostic; NaN → false).
#[inline]
pub fn is_inf(v: f32) -> bool {
    v.is_infinite()
}

/// Godot `Math::halfbits_to_floatbits` — IEEE binary16 → binary32 bit
/// pattern (subnormals normalized, NaN/Inf payloads preserved).
#[inline]
pub fn halfbits_to_floatbits(half: u16) -> u32 {
    let h_exp = half & 0x7c00;
    let f_sgn = (u32::from(half) & 0x8000) << 16;
    match h_exp {
        0x0000 => {
            // 0 or subnormal.
            let mut h_sig = half & 0x03ff;
            if h_sig == 0 {
                return f_sgn; // Signed zero.
            }
            // Normalize the subnormal significand (upstream loop).
            let mut exp_shift = 0u16;
            h_sig <<= 1;
            while (h_sig & 0x0400) == 0 {
                h_sig <<= 1;
                exp_shift += 1;
            }
            let f_exp = ((127 - 15 - i32::from(exp_shift)) as u32) << 23;
            let f_sig = (u32::from(h_sig & 0x03ff)) << 13;
            f_sgn + f_exp + f_sig
        }
        0x7c00 => {
            // Inf or NaN: all-ones exponent + copied significand.
            f_sgn + 0x7f80_0000 + (u32::from(half & 0x03ff) << 13)
        }
        _ => {
            // Normalized: adjust the exponent and shift.
            f_sgn + ((u32::from(half & 0x7fff) + 0x1c000) << 13)
        }
    }
}

/// Godot `Math::half_to_float` (the `halfptr_to_float` pointer overload
/// is subsumed by this value form).
#[inline]
pub fn half_to_float(half: u16) -> f32 {
    f32::from_bits(halfbits_to_floatbits(half))
}

/// Godot `Math::make_half_float` — IEEE binary32 → binary16 with
/// upstream's denormal policy: inputs below `2^-15` become `0`
/// (`// denormals do not work for 3D, convert to zero`).
#[inline]
pub fn make_half_float(value: f32) -> u16 {
    let x = value.to_bits();
    let sign = (x >> 31) as u16;
    let mantissa = x & ((1 << 23) - 1);
    let exponent = x & (0xff << 23);
    if exponent >= 0x4780_0000 {
        // Overflow → Inf; NaN keeps an all-ones significand.
        let mantissa = if mantissa != 0 && exponent == (0xff << 23) {
            (1 << 23) - 1
        } else {
            0
        };
        (sign << 15) | (0x1f << 10) | ((mantissa >> 13) as u16)
    } else if exponent <= 0x3800_0000 {
        0 // Denormals/zero → 0 (upstream quirk above).
    } else {
        (sign << 15) | (((exponent - 0x3800_0000) >> 13) as u16) | ((mantissa >> 13) as u16)
    }
}

/// Godot `Math::division_no_overflow` (i32 overload; `den == -1` wraps
/// instead of panicking on `i32::MIN / -1`).
#[inline]
pub fn division_no_overflow_i32(num: i32, den: i32) -> i32 {
    if den == -1 {
        num.wrapping_neg()
    } else {
        num / den
    }
}

/// Godot `Math::modulo_no_overflow` (i32 overload).
#[inline]
pub fn modulo_no_overflow_i32(num: i32, den: i32) -> i32 {
    if den == -1 {
        0
    } else {
        num % den
    }
}

/// Godot `Math::division_round_up` (i32 overload).
#[inline]
pub fn division_round_up_i32(num: i32, den: i32) -> i32 {
    let offset = if num < 0 && den < 0 { 1 } else { -1 };
    (num + den + offset) / den
}

/// Godot `Math::division_round_up` (u32 overload). Upstream computes
/// `(num + den - 1) / den` and assumes `num + den` does not overflow;
/// `div_ceil` is the overflow-safe equivalent for unsigned values.
#[inline]
pub fn division_round_up_u32(num: u32, den: u32) -> u32 {
    num.div_ceil(den)
}

/// Godot `Math::division_round_up` (u64 overload; overflow-safe `div_ceil`
/// equivalent of the upstream `+ den - 1` formula).
#[inline]
pub fn division_round_up_u64(num: u64, den: u64) -> u64 {
    num.div_ceil(den)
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
        // Bezier endpoints and derivative (Wikipedia cubic formula).
        assert!((bezier_interpolate(0.0, 1.0, 2.0, 3.0, 0.0) - 0.0).abs() <= EPS);
        assert!((bezier_interpolate(0.0, 1.0, 2.0, 3.0, 1.0) - 3.0).abs() <= EPS);
        assert!((bezier_derivative(0.0, 1.0, 2.0, 3.0, 0.0) - 3.0).abs() <= EPS);
        assert!((bezier_interpolate(0.0, 0.0, 1.0, 1.0, 0.5) - 0.5).abs() <= EPS);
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

    #[test]
    fn angle_cubic_and_move_toward() {
        // Small angles: the unfold leaves the plain cubic unchanged.
        let a = cubic_interpolate_angle(0.0, 0.5, 0.0, 1.0, 0.5);
        let b = cubic_interpolate(0.0, 0.5, 0.0, 1.0, 0.5);
        assert!((a - b).abs() <= EPS);
        // Finite across a wrap (350° → 10° neighborhood).
        let v = cubic_interpolate_angle(6.1, 0.17, 6.0, 0.3, 0.5);
        assert!(v.is_finite());
        // move_toward steps by delta, clamps at target, honors sign.
        assert!((move_toward(0.0, 10.0, 3.0) - 3.0).abs() <= EPS);
        assert!((move_toward(0.0, 10.0, 30.0) - 10.0).abs() <= EPS);
        assert!((move_toward(0.0, -10.0, 3.0) + 3.0).abs() <= EPS);
    }

    #[test]
    fn rotate_toward_paths() {
        let from = deg_to_rad(350.0);
        let to = deg_to_rad(10.0);
        // Partial step moves along the shortest (+) path.
        let r = rotate_toward(from, to, 0.1);
        assert!((r - (from + 0.1)).abs() <= EPS);
        // delta larger than the gap lands exactly on `to`.
        let r2 = rotate_toward(from, to, 1.0);
        assert!(angle_difference(r2, to).abs() <= EPS);
        // Negative delta steps the other way (shortest path sign).
        let r3 = rotate_toward(from, to, -0.1);
        assert!((r3 - (from - 0.1)).abs() <= EPS);
    }

    #[test]
    fn pingpong_fract_and_db() {
        assert!((fract(3.25) - 0.25).abs() <= EPS);
        assert!((fract(-3.25) - 0.75).abs() <= EPS); // floor(-3.25) = -4
        assert!((pingpong(3.0, 2.0) - 1.0).abs() <= EPS);
        assert!((pingpong(-1.0, 2.0) - 1.0).abs() <= EPS);
        assert_eq!(pingpong(5.0, 0.0), 0.0);
        assert!((db_to_linear(0.0) - 1.0).abs() <= EPS);
        assert!(linear_to_db(1.0).abs() <= EPS);
        assert!((linear_to_db(db_to_linear(6.0)) - 6.0).abs() <= 0.001);
    }

    #[test]
    fn integer_and_snap_helpers() {
        // den == -1 must not panic (i64::MIN / -1 would overflow).
        assert_eq!(division_no_overflow(i64::MIN, -1), i64::MIN);
        assert_eq!(division_no_overflow(7, -2), -3);
        assert_eq!(modulo_no_overflow(7, -1), 0);
        assert_eq!(modulo_no_overflow(7, -2), 1);
        assert_eq!(division_round_up(7, 2), 4);
        assert_eq!(division_round_up(-7, 2), -3);
        assert_eq!(division_round_up(-7, -2), 4);
        assert_eq!(division_round_up(0, 5), 0);
        // Round half to even (std::rint).
        assert_eq!(fast_ftoi(2.5), 2);
        assert_eq!(fast_ftoi(3.5), 4);
        assert!((snap_scalar(0.0, 0.5, 1.3) - 1.5).abs() <= EPS);
        assert!((snap_scalar(1.0, 0.0, 7.0) - 7.0).abs() <= EPS);
        let s = snap_scalar_separation(0.0, 1.0, 3.0, 0.25);
        assert!((s - 2.5).abs() <= EPS);
    }

    #[test]
    fn ease_curves_and_clamp() {
        // Power-out (c > 1): 0.5^2 = 0.25.
        assert!((ease(0.5, 2.0) - 0.25).abs() <= EPS);
        // Power-in (0 < c < 1): 1 - (1-0.5)^2 = 0.75.
        assert!((ease(0.5, 0.5) - 0.75).abs() <= EPS);
        // Inout (c < 0): symmetric around the midpoint.
        assert!((ease(0.25, -1.0) - 0.25).abs() <= EPS);
        assert!((ease(0.75, -1.0) - 0.75).abs() <= EPS);
        // Upstream quirk: c == 0 → 0 (`// no ease (raw)`).
        assert_eq!(ease(0.5, 0.0), 0.0);
        // Inputs clamp to [0, 1].
        assert_eq!(ease(-1.0, 1.0), 0.0);
        assert_eq!(ease(2.0, 1.0), 1.0);
    }

    #[test]
    fn modf_splits_with_sign() {
        assert_eq!(modf(3.75), (0.75, 3.0));
        assert_eq!(modf(-3.75), (-0.75, -3.0));
        assert_eq!(modf(0.5), (0.5, 0.0));
        assert_eq!(modf(-0.5), (-0.5, 0.0)); // integral -0.0 == 0.0 in ==
        assert_eq!(modf(0.0), (0.0, 0.0));
    }

    #[test]
    fn decimal_steps_and_primes() {
        assert_eq!(step_decimals(1.0), 0);
        assert_eq!(step_decimals(2.5), 1);
        assert_eq!(step_decimals(0.05), 2);
        assert_eq!(step_decimals(0.001), 3);
        assert_eq!(range_step_decimals(0.0), 16);
        assert_eq!(range_step_decimals(1e-14), 16);
        assert_eq!(range_step_decimals(0.001), 3);
        assert_eq!(larger_prime(4), 5);
        assert_eq!(larger_prime(5), 13);
        assert_eq!(larger_prime(1610612740), 1610612741);
        assert_eq!(larger_prime(1610612741), 0); // Table exhausted.
    }

    #[test]
    fn trig_gaps_and_sinc() {
        assert!((atan2(1.0, 1.0) - PI / 4.0).abs() <= EPS);
        assert!((atan2(0.0, -1.0) - PI).abs() <= EPS);
        assert_eq!(sinc(0.0), 1.0);
        assert!(sinc(PI).abs() <= EPS);
        assert!((sincn(0.0) - 1.0).abs() <= EPS);
        assert!((sincn(1.0)).abs() <= EPS); // sinc(PI) ≈ 0
        assert!((log1p(0.0)).abs() <= EPS);
        assert!((log2(8.0) - 3.0).abs() <= EPS);
        assert!(is_nan(f32::NAN));
        assert!(!is_nan(1.0));
        assert!(is_inf(f32::INFINITY));
        assert!(is_inf(f32::NEG_INFINITY));
        assert!(!is_inf(f32::NAN));
    }

    #[test]
    fn half_float_conversions() {
        // Exact binary16 encodings.
        assert_eq!(half_to_float(0x3c00), 1.0);
        assert_eq!(half_to_float(0x0000), 0.0);
        assert_eq!(half_to_float(0x8000).to_bits(), (-0.0f32).to_bits());
        assert!(half_to_float(0x7c00).is_infinite());
        assert!(!half_to_float(0x7c00).is_sign_negative());
        assert!(half_to_float(0xfc00).is_infinite());
        assert!(half_to_float(0xfc00).is_sign_negative());
        assert!(half_to_float(0x7e00).is_nan()); // NaN payload kept.
        let sub = half_to_float(0x0001); // Subnormal 2^-24 normalizes in f32.
        assert!(sub > 0.0 && sub < 1e-6);
        // make_half_float: exact encodings + specials.
        assert_eq!(make_half_float(1.0), 0x3c00);
        assert_eq!(make_half_float(0.0), 0x0000);
        assert_eq!(make_half_float(2.0), 0x4000);
        assert_eq!(make_half_float(-2.0), 0xc000);
        assert_eq!(make_half_float(f32::INFINITY), 0x7c00);
        assert_eq!(make_half_float(f32::NEG_INFINITY), 0xfc00);
        assert_eq!(make_half_float(f32::NAN) & 0x7c00, 0x7c00);
        // Upstream denormal policy: below 2^-15 → 0.
        assert_eq!(make_half_float(1e-8), 0);
        // Round-trips of exactly representable values.
        for &v in &[0.5f32, -0.25, 61440.0, -0.1] {
            let back = half_to_float(make_half_float(v));
            assert!((back - v).abs() <= v.abs() * 0.001 + 1e-6, "{v} -> {back}");
        }
    }

    #[test]
    fn integer_overloads() {
        assert_eq!(division_no_overflow_i32(i32::MIN, -1), i32::MIN);
        assert_eq!(division_no_overflow_i32(7, -2), -3);
        assert_eq!(modulo_no_overflow_i32(7, -1), 0);
        assert_eq!(modulo_no_overflow_i32(-7, 2), -1); // Truncating %.
        assert_eq!(division_round_up_i32(7, 2), 4);
        assert_eq!(division_round_up_i32(-7, 2), -3);
        assert_eq!(division_round_up_u32(7, 2), 4);
        assert_eq!(division_round_up_u32(0, 5), 0);
        assert_eq!(division_round_up_u64(7, 2), 4);
        assert_eq!(division_round_up_u64(6, 3), 2);
        assert_eq!(division_round_up_u64(0, 5), 0);
    }
}
