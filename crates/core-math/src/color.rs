//! `Color` — port of Godot `core/math/color.h` / `color.cpp`.
//!
//! Deferred (String-tied, per porting conventions; tracked in
//! `docs/rust-port/04-port-matrix.md`): `to_html`, `html`,
//! `html_is_valid`, `named*`, `from_string`, `operator String`,
//! `hash` (murmur over `core/templates/hashfuncs.h`), and the named
//! palette (`color_names.inc`). `ERROR`/`ERR_FAIL` prints are omitted;
//! value semantics otherwise match upstream bit-for-bit in operation
//! order.

use crate::math::{self, is_equal_approx, is_same, lerp};

/// RGBA color with `f32` channels (Godot `Color`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    /// Red channel (default `0`).
    pub r: f32,
    /// Green channel (default `0`).
    pub g: f32,
    /// Blue channel (default `0`).
    pub b: f32,
    /// Alpha channel (default `1`).
    pub a: f32,
}

impl Color {
    /// RGBA constructor (Godot `Color(r, g, b, a)`).
    #[inline]
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// RGB constructor with `a = 1` (Godot `Color(r, g, b)`).
    #[inline]
    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    /// Copy with a different alpha (Godot `Color(c, a)`).
    #[inline]
    pub const fn with_alpha(c: Color, a: f32) -> Self {
        Self {
            r: c.r,
            g: c.g,
            b: c.b,
            a,
        }
    }

    /// Packed RGBA8 (big-endian byte order: `r<<24 | g<<16 | b<<8 | a`)
    /// (Godot `to_rgba32`).
    #[inline]
    pub fn to_rgba32(self) -> u32 {
        let mut c = byte(self.r) as u32;
        c <<= 8;
        c |= byte(self.g) as u32;
        c <<= 8;
        c |= byte(self.b) as u32;
        c <<= 8;
        c |= byte(self.a) as u32;
        c
    }

    /// Packed ARGB8 (Godot `to_argb32`).
    #[inline]
    pub fn to_argb32(self) -> u32 {
        let mut c = byte(self.a) as u32;
        c <<= 8;
        c |= byte(self.r) as u32;
        c <<= 8;
        c |= byte(self.g) as u32;
        c <<= 8;
        c |= byte(self.b) as u32;
        c
    }

    /// Packed ABGR8 (Godot `to_abgr32`).
    #[inline]
    pub fn to_abgr32(self) -> u32 {
        let mut c = byte(self.a) as u32;
        c <<= 8;
        c |= byte(self.b) as u32;
        c <<= 8;
        c |= byte(self.g) as u32;
        c <<= 8;
        c |= byte(self.r) as u32;
        c
    }

    /// Packed RGBA16 (Godot `to_rgba64`).
    #[inline]
    pub fn to_rgba64(self) -> u64 {
        let mut c = short(self.r) as u64;
        c <<= 16;
        c |= short(self.g) as u64;
        c <<= 16;
        c |= short(self.b) as u64;
        c <<= 16;
        c |= short(self.a) as u64;
        c
    }

    /// Packed ARGB16 (Godot `to_argb64`).
    #[inline]
    pub fn to_argb64(self) -> u64 {
        let mut c = short(self.a) as u64;
        c <<= 16;
        c |= short(self.r) as u64;
        c <<= 16;
        c |= short(self.g) as u64;
        c <<= 16;
        c |= short(self.b) as u64;
        c
    }

    /// Packed ABGR16 (Godot `to_abgr64`).
    #[inline]
    pub fn to_abgr64(self) -> u64 {
        let mut c = short(self.a) as u64;
        c <<= 16;
        c |= short(self.b) as u64;
        c <<= 16;
        c |= short(self.g) as u64;
        c <<= 16;
        c |= short(self.r) as u64;
        c
    }

    /// HSV hue in `[0, 1)` (Godot `get_h`).
    pub fn get_h(self) -> f32 {
        let min = self.r.min(self.g).min(self.b);
        let max = self.r.max(self.g).max(self.b);
        let delta = max - min;
        if delta == 0.0 {
            return 0.0;
        }
        let h = if self.r == max {
            (self.g - self.b) / delta
        } else if self.g == max {
            2.0 + (self.b - self.r) / delta
        } else {
            4.0 + (self.r - self.g) / delta
        } / 6.0;
        if h < 0.0 {
            h + 1.0
        } else {
            h
        }
    }

    /// HSV saturation (Godot `get_s`).
    pub fn get_s(self) -> f32 {
        let min = self.r.min(self.g).min(self.b);
        let max = self.r.max(self.g).max(self.b);
        let delta = max - min;
        if max != 0.0 {
            delta / max
        } else {
            0.0
        }
    }

    /// HSV value (Godot `get_v`).
    #[inline]
    pub fn get_v(self) -> f32 {
        self.r.max(self.g).max(self.b)
    }

    /// Sets HSV in place (Godot `set_hsv`).
    pub fn set_hsv(&mut self, h: f32, s: f32, v: f32, alpha: f32) {
        self.a = alpha;
        if s == 0.0 {
            // Achromatic (gray).
            self.r = v;
            self.g = v;
            self.b = v;
            return;
        }
        let h = math::fmod(h * 6.0, 6.0);
        let i = math::floor(h);
        let f = h - i;
        let p = v * (1.0 - s);
        let q = v * (1.0 - s * f);
        let t = v * (1.0 - s * (1.0 - f));
        match i as i32 {
            0 => {
                self.r = v;
                self.g = t;
                self.b = p;
            }
            1 => {
                self.r = q;
                self.g = v;
                self.b = p;
            }
            2 => {
                self.r = p;
                self.g = v;
                self.b = t;
            }
            3 => {
                self.r = p;
                self.g = q;
                self.b = v;
            }
            4 => {
                self.r = t;
                self.g = p;
                self.b = v;
            }
            _ => {
                // (5) Red is the dominant color.
                self.r = v;
                self.g = p;
                self.b = q;
            }
        }
    }

    /// OK-HSL hue getter (Godot `get_ok_hsl_h`).
    pub fn get_ok_hsl_h(self) -> f32 {
        let ok = crate::ok_color::srgb_to_okhsl(self.into_ok());
        if ok.h.is_nan() {
            return 0.0;
        }
        ok.h.clamp(0.0, 1.0)
    }

    /// OK-HSL saturation getter (Godot `get_ok_hsl_s`).
    pub fn get_ok_hsl_s(self) -> f32 {
        let ok = crate::ok_color::srgb_to_okhsl(self.into_ok());
        if ok.s.is_nan() {
            return 0.0;
        }
        ok.s.clamp(0.0, 1.0)
    }

    /// OK-HSL lightness getter (Godot `get_ok_hsl_l`).
    pub fn get_ok_hsl_l(self) -> f32 {
        let ok = crate::ok_color::srgb_to_okhsl(self.into_ok());
        if ok.l.is_nan() {
            return 0.0;
        }
        ok.l.clamp(0.0, 1.0)
    }

    /// Sets OK-HSL in place, clamping the result to `[0, 1]` per channel
    /// (Godot `set_ok_hsl`).
    pub fn set_ok_hsl(&mut self, h: f32, s: f32, l: f32, alpha: f32) {
        let rgb = crate::ok_color::okhsl_to_srgb(crate::ok_color::Hsl { h, s, l });
        let c = Color::new(rgb.r, rgb.g, rgb.b, alpha).clamp();
        *self = c;
    }

    /// Sets OK-HSV in place, clamping the result (Godot `set_ok_hsv`).
    pub fn set_ok_hsv(&mut self, h: f32, s: f32, v: f32, alpha: f32) {
        let rgb = crate::ok_color::okhsv_to_srgb(crate::ok_color::Hsv { h, s, v });
        let c = Color::new(rgb.r, rgb.g, rgb.b, alpha).clamp();
        *self = c;
    }

    /// Componentwise approximate equality (Godot `is_equal_approx`).
    #[inline]
    pub fn is_equal_approx(self, other: Color) -> bool {
        is_equal_approx(self.r, other.r)
            && is_equal_approx(self.g, other.g)
            && is_equal_approx(self.b, other.b)
            && is_equal_approx(self.a, other.a)
    }

    /// Componentwise bit-same comparison (Godot `is_same`).
    #[inline]
    pub fn is_same(self, other: Color) -> bool {
        is_same(self.r, other.r)
            && is_same(self.g, other.g)
            && is_same(self.b, other.b)
            && is_same(self.a, other.a)
    }

    /// Clamps every channel into the default `[0, 1]` box
    /// (Godot `clamp()` with default arguments).
    #[inline]
    pub fn clamp(self) -> Self {
        self.clamp_between(
            Color::new(0.0, 0.0, 0.0, 0.0),
            Color::new(1.0, 1.0, 1.0, 1.0),
        )
    }

    /// Clamps every channel into `[min, max]` (Godot `clamp(min, max)`).
    #[inline]
    pub fn clamp_between(self, min: Color, max: Color) -> Self {
        Color::new(
            self.r.clamp(min.r, max.r),
            self.g.clamp(min.g, max.g),
            self.b.clamp(min.b, max.b),
            self.a.clamp(min.a, max.a),
        )
    }

    /// Inverts RGB in place, alpha untouched (Godot `invert`).
    #[inline]
    pub fn invert(&mut self) {
        self.r = 1.0 - self.r;
        self.g = 1.0 - self.g;
        self.b = 1.0 - self.b;
    }

    /// Returns the RGB-inverted copy (Godot `inverted`).
    #[inline]
    pub fn inverted(self) -> Self {
        let mut c = self;
        c.invert();
        c
    }

    /// Rec.709 luminance (Godot `get_luminance`).
    #[inline]
    pub fn get_luminance(self) -> f32 {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b
    }

    /// Linear interpolation of all four channels (Godot `lerp`).
    #[inline]
    pub fn lerp(self, to: Color, weight: f32) -> Color {
        Color::new(
            lerp(self.r, to.r, weight),
            lerp(self.g, to.g, weight),
            lerp(self.b, to.b, weight),
            lerp(self.a, to.a, weight),
        )
    }

    /// Darkens RGB by `amount` (Godot `darkened`).
    #[inline]
    pub fn darkened(self, amount: f32) -> Self {
        Color::new(
            self.r * (1.0 - amount),
            self.g * (1.0 - amount),
            self.b * (1.0 - amount),
            self.a,
        )
    }

    /// Lightens RGB toward 1 by `amount` (Godot `lightened`).
    #[inline]
    pub fn lightened(self, amount: f32) -> Self {
        Color::new(
            self.r + (1.0 - self.r) * amount,
            self.g + (1.0 - self.g) * amount,
            self.b + (1.0 - self.b) * amount,
            self.a,
        )
    }

    /// Packed RGBE9995 (Godot `to_rgbe9995`, MiniEngine algorithm).
    pub fn to_rgbe9995(self) -> u32 {
        const K_MAX_VAL: f32 = (0x1FF_u32 << 7) as f32;
        const K_MIN_VAL: f32 = 1.0 / (1_u32 << 16) as f32;

        let r = self.r.clamp(0.0, K_MAX_VAL);
        let g = self.g.clamp(0.0, K_MAX_VAL);
        let b = self.b.clamp(0.0, K_MAX_VAL);

        // Maximum channel, no less than 1.0 * 2^-15.
        let max_channel = r.max(g).max(b).max(K_MIN_VAL);

        // Bias the exponent (+15) and mantissa (round to 9 bits).
        let mut e = max_channel.to_bits();
        e = e.wrapping_add(0x0780_4000);
        e &= 0x7F80_0000;

        let rr = (r + f32::from_bits(e)).to_bits();
        let gg = (g + f32::from_bits(e)).to_bits();
        let bb = (b + f32::from_bits(e)).to_bits();

        // Convert the bias to the exponent field (upper 5 bits).
        let mut e = e << 4;
        e = e.wrapping_add(0x1000_0000);

        // Only red needs its upper 9 bits masked off.
        e | (bb << 18) | (gg << 9) | (rr & 511)
    }

    /// Alpha-over blend of `over` onto `self` (Godot `blend`).
    pub fn blend(self, over: Color) -> Color {
        let sa = 1.0 - over.a;
        let a = self.a * sa + over.a;
        if a == 0.0 {
            return Color::new(0.0, 0.0, 0.0, 0.0);
        }
        Color::new(
            (self.r * self.a * sa + over.r * over.a) / a,
            (self.g * self.a * sa + over.g * over.a) / a,
            (self.b * self.a * sa + over.b * over.a) / a,
            a,
        )
    }

    /// sRGB → linear light (Godot `srgb_to_linear`).
    pub fn srgb_to_linear(self) -> Self {
        fn conv(v: f32) -> f32 {
            if v < 0.04045 {
                v * (1.0 / 12.92)
            } else {
                math::pow((v + 0.055) * (1.0 / 1.055), 2.4)
            }
        }
        Color::new(conv(self.r), conv(self.g), conv(self.b), self.a)
    }

    /// Linear light → sRGB (Godot `linear_to_srgb`).
    pub fn linear_to_srgb(self) -> Self {
        fn conv(v: f32) -> f32 {
            if v < 0.0031308 {
                12.92 * v
            } else {
                (1.0 + 0.055) * math::pow(v, 1.0 / 2.4) - 0.055
            }
        }
        Color::new(conv(self.r), conv(self.g), conv(self.b), self.a)
    }

    /// Decodes `0xRRGGBBAA` (Godot `Color.hex`).
    pub fn hex(hex: u32) -> Color {
        let mut hex = hex;
        let a = (hex & 0xFF) as f32 / 255.0;
        hex >>= 8;
        let b = (hex & 0xFF) as f32 / 255.0;
        hex >>= 8;
        let g = (hex & 0xFF) as f32 / 255.0;
        hex >>= 8;
        let r = (hex & 0xFF) as f32 / 255.0;
        Color::new(r, g, b, a)
    }

    /// Decodes `0xRRGGBBAAAA` 16-bit channels (Godot `Color.hex64`).
    pub fn hex64(hex: u64) -> Color {
        let mut hex = hex;
        let a = (hex & 0xFFFF) as f32 / 65535.0;
        hex >>= 16;
        let b = (hex & 0xFFFF) as f32 / 65535.0;
        hex >>= 16;
        let g = (hex & 0xFFFF) as f32 / 65535.0;
        hex >>= 16;
        let r = (hex & 0xFFFF) as f32 / 65535.0;
        Color::new(r, g, b, a)
    }

    /// Builds from HSV (Godot `Color.from_hsv`).
    pub fn from_hsv(h: f32, s: f32, v: f32, alpha: f32) -> Color {
        let mut c = Color::new(0.0, 0.0, 0.0, 1.0);
        c.set_hsv(h, s, v, alpha);
        c
    }

    /// Builds from OK-HSL (Godot `Color.from_ok_hsl`).
    pub fn from_ok_hsl(h: f32, s: f32, l: f32, alpha: f32) -> Color {
        let mut c = Color::new(0.0, 0.0, 0.0, 1.0);
        c.set_ok_hsl(h, s, l, alpha);
        c
    }

    /// Builds from OK-HSV (Godot `Color.from_ok_hsv`).
    pub fn from_ok_hsv(h: f32, s: f32, v: f32, alpha: f32) -> Color {
        let mut c = Color::new(0.0, 0.0, 0.0, 1.0);
        c.set_ok_hsv(h, s, v, alpha);
        c
    }

    /// Decodes packed RGBE9995 (Godot `Color.from_rgbe9995`).
    pub fn from_rgbe9995(rgbe: u32) -> Color {
        let r = (rgbe & 0x1FF) as f32;
        let g = ((rgbe >> 9) & 0x1FF) as f32;
        let b = ((rgbe >> 18) & 0x1FF) as f32;
        let e = ((rgbe >> 27) & 0x1F) as f32;
        let m = math::pow(2.0, e - 15.0 - 9.0);
        Color::new(r * m, g * m, b * m, 1.0)
    }

    /// Builds from 8-bit channels (Godot `Color.from_rgba8`).
    pub fn from_rgba8(r8: i64, g8: i64, b8: i64, a8: i64) -> Color {
        Color::new(
            r8 as f32 / 255.0,
            g8 as f32 / 255.0,
            b8 as f32 / 255.0,
            a8 as f32 / 255.0,
        )
    }

    /// Setter for the red 8-bit channel (Godot `set_r8`).
    #[inline]
    pub fn set_r8(&mut self, r8: i32) {
        self.r = (r8.clamp(0, 255) as f32) / 255.0;
    }

    /// Getter for the red 8-bit channel (Godot `get_r8`).
    #[inline]
    pub fn get_r8(self) -> i32 {
        math::round(self.r * 255.0).clamp(0.0, 255.0) as i32
    }

    /// Setter for the green 8-bit channel (Godot `set_g8`).
    #[inline]
    pub fn set_g8(&mut self, g8: i32) {
        self.g = (g8.clamp(0, 255) as f32) / 255.0;
    }

    /// Getter for the green 8-bit channel (Godot `get_g8`).
    #[inline]
    pub fn get_g8(self) -> i32 {
        math::round(self.g * 255.0).clamp(0.0, 255.0) as i32
    }

    /// Setter for the blue 8-bit channel (Godot `set_b8`).
    #[inline]
    pub fn set_b8(&mut self, b8: i32) {
        self.b = (b8.clamp(0, 255) as f32) / 255.0;
    }

    /// Getter for the blue 8-bit channel (Godot `get_b8`).
    #[inline]
    pub fn get_b8(self) -> i32 {
        math::round(self.b * 255.0).clamp(0.0, 255.0) as i32
    }

    /// Setter for the alpha 8-bit channel (Godot `set_a8`).
    #[inline]
    pub fn set_a8(&mut self, a8: i32) {
        self.a = (a8.clamp(0, 255) as f32) / 255.0;
    }

    /// Getter for the alpha 8-bit channel (Godot `get_a8`).
    #[inline]
    pub fn get_a8(self) -> i32 {
        math::round(self.a * 255.0).clamp(0.0, 255.0) as i32
    }

    /// Sets hue keeping S/V/alpha (Godot `set_h`).
    #[inline]
    pub fn set_h(&mut self, h: f32) {
        let (s, v, a) = (self.get_s(), self.get_v(), self.a);
        self.set_hsv(h, s, v, a);
    }

    /// Sets saturation keeping H/V/alpha (Godot `set_s`).
    #[inline]
    pub fn set_s(&mut self, s: f32) {
        let (h, v, a) = (self.get_h(), self.get_v(), self.a);
        self.set_hsv(h, s, v, a);
    }

    /// Sets value keeping H/S/alpha (Godot `set_v`).
    #[inline]
    pub fn set_v(&mut self, v: f32) {
        let (h, s, a) = (self.get_h(), self.get_s(), self.a);
        self.set_hsv(h, s, v, a);
    }

    /// Sets OK-HSL hue keeping S/L/alpha (Godot `set_ok_hsl_h`).
    #[inline]
    pub fn set_ok_hsl_h(&mut self, h: f32) {
        let (s, l, a) = (self.get_ok_hsl_s(), self.get_ok_hsl_l(), self.a);
        self.set_ok_hsl(h, s, l, a);
    }

    /// Sets OK-HSL saturation keeping H/L/alpha (Godot `set_ok_hsl_s`).
    #[inline]
    pub fn set_ok_hsl_s(&mut self, s: f32) {
        let (h, l, a) = (self.get_ok_hsl_h(), self.get_ok_hsl_l(), self.a);
        self.set_ok_hsl(h, s, l, a);
    }

    /// Sets OK-HSL lightness keeping H/S/alpha (Godot `set_ok_hsl_l`).
    #[inline]
    pub fn set_ok_hsl_l(&mut self, l: f32) {
        let (h, s, a) = (self.get_ok_hsl_h(), self.get_ok_hsl_s(), self.a);
        self.set_ok_hsl(h, s, l, a);
    }

    #[inline]
    fn into_ok(self) -> crate::ok_color::Rgb {
        crate::ok_color::Rgb {
            r: self.r,
            g: self.g,
            b: self.b,
        }
    }
}

/// `round(v * 255)` with C++ float→u8 truncation semantics (wraps mod 256
/// for out-of-range, matching typical `(uint8_t)` codegen; in-range color
/// values are unaffected).
#[inline]
fn byte(v: f32) -> u8 {
    (math::round(v * 255.0) as i32) as u8
}

/// `round(v * 65535)` as `u16` (same wrap semantics as `byte`).
#[inline]
fn short(v: f32) -> u16 {
    (math::round(v * 65535.0) as i32) as u16
}

impl Default for Color {
    #[inline]
    fn default() -> Self {
        // C++ default member initializers: (0, 0, 0, 1).
        Color::new(0.0, 0.0, 0.0, 1.0)
    }
}

impl core::ops::Index<usize> for Color {
    type Output = f32;

    #[inline]
    fn index(&self, idx: usize) -> &f32 {
        match idx {
            0 => &self.r,
            1 => &self.g,
            2 => &self.b,
            3 => &self.a,
            _ => panic!("Color index out of bounds: {idx}"),
        }
    }
}

impl core::ops::IndexMut<usize> for Color {
    #[inline]
    fn index_mut(&mut self, idx: usize) -> &mut f32 {
        match idx {
            0 => &mut self.r,
            1 => &mut self.g,
            2 => &mut self.b,
            3 => &mut self.a,
            _ => panic!("Color index out of bounds: {idx}"),
        }
    }
}

impl core::ops::Add for Color {
    type Output = Color;

    #[inline]
    fn add(self, rhs: Color) -> Color {
        Color::new(
            self.r + rhs.r,
            self.g + rhs.g,
            self.b + rhs.b,
            self.a + rhs.a,
        )
    }
}

impl core::ops::AddAssign for Color {
    #[inline]
    fn add_assign(&mut self, rhs: Color) {
        *self = *self + rhs;
    }
}

impl core::ops::Sub for Color {
    type Output = Color;

    #[inline]
    fn sub(self, rhs: Color) -> Color {
        Color::new(
            self.r - rhs.r,
            self.g - rhs.g,
            self.b - rhs.b,
            self.a - rhs.a,
        )
    }
}

impl core::ops::SubAssign for Color {
    #[inline]
    fn sub_assign(&mut self, rhs: Color) {
        *self = *self - rhs;
    }
}

impl core::ops::Mul for Color {
    type Output = Color;

    #[inline]
    fn mul(self, rhs: Color) -> Color {
        Color::new(
            self.r * rhs.r,
            self.g * rhs.g,
            self.b * rhs.b,
            self.a * rhs.a,
        )
    }
}

impl core::ops::MulAssign for Color {
    #[inline]
    fn mul_assign(&mut self, rhs: Color) {
        *self = *self * rhs;
    }
}

impl core::ops::Mul<f32> for Color {
    type Output = Color;

    #[inline]
    fn mul(self, rhs: f32) -> Color {
        Color::new(self.r * rhs, self.g * rhs, self.b * rhs, self.a * rhs)
    }
}

impl core::ops::Mul<Color> for f32 {
    type Output = Color;

    #[inline]
    fn mul(self, rhs: Color) -> Color {
        rhs * self
    }
}

impl core::ops::MulAssign<f32> for Color {
    #[inline]
    fn mul_assign(&mut self, rhs: f32) {
        *self = *self * rhs;
    }
}

impl core::ops::Div for Color {
    type Output = Color;

    #[inline]
    fn div(self, rhs: Color) -> Color {
        Color::new(
            self.r / rhs.r,
            self.g / rhs.g,
            self.b / rhs.b,
            self.a / rhs.a,
        )
    }
}

impl core::ops::Div<f32> for Color {
    type Output = Color;

    #[inline]
    fn div(self, rhs: f32) -> Color {
        Color::new(self.r / rhs, self.g / rhs, self.b / rhs, self.a / rhs)
    }
}

impl core::ops::DivAssign for Color {
    #[inline]
    fn div_assign(&mut self, rhs: Color) {
        *self = *self / rhs;
    }
}

impl core::ops::DivAssign<f32> for Color {
    #[inline]
    fn div_assign(&mut self, rhs: f32) {
        *self = *self / rhs;
    }
}

/// Channelwise inversion `1 - x` — NOT arithmetic negation
/// (Godot `Color::operator-()`).
impl core::ops::Neg for Color {
    type Output = Color;

    #[inline]
    fn neg(self) -> Color {
        Color::new(1.0 - self.r, 1.0 - self.g, 1.0 - self.b, 1.0 - self.a)
    }
}

impl PartialOrd for Color {
    /// Lexicographic `(r, g, b, a)` ordering (Godot `operator<`, used by
    /// sorted containers). NaN channels compare unordered as usual.
    #[inline]
    fn partial_cmp(&self, other: &Color) -> Option<core::cmp::Ordering> {
        use core::cmp::Ordering;
        if self.r != other.r {
            return self.r.partial_cmp(&other.r);
        }
        if self.g != other.g {
            return self.g.partial_cmp(&other.g);
        }
        if self.b != other.b {
            return self.b.partial_cmp(&other.b);
        }
        self.a.partial_cmp(&other.a).or(Some(Ordering::Equal))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f32 = 1e-5;

    fn assert_approx(a: f32, b: f32) {
        assert!((a - b).abs() <= EPS, "expected {b}, got {a}");
    }

    #[test]
    fn defaults_and_constructors() {
        let d = Color::default();
        assert_eq!((d.r, d.g, d.b, d.a), (0.0, 0.0, 0.0, 1.0));
        let c = Color::rgb(0.1, 0.2, 0.3);
        assert_eq!(c.a, 1.0);
        let wa = Color::with_alpha(c, 0.5);
        assert_eq!(wa.a, 0.5);
        assert_eq!(wa.r, 0.1);
    }

    #[test]
    fn packed_roundtrips() {
        let c = Color::new(1.0, 0.5, 0.0, 1.0);
        assert_eq!(c.to_rgba32(), 0xFF80_00FF);
        assert_eq!(c.to_argb32(), 0xFFFF_8000);
        assert_eq!(c.to_abgr32(), 0xFF00_80FF);
        let back = Color::hex(c.to_rgba32());
        // 0.5 quantizes to byte 128 on pack.
        assert_approx(back.g, 128.0 / 255.0);
        assert_approx(back.r, 1.0);
        assert_eq!(back.a, 1.0);

        let r8 = c.to_rgba32();
        let c8 = Color::from_rgba8(255, 128, 0, 255);
        assert_eq!(c8.to_rgba32(), r8);
        assert_eq!(c8.get_r8(), 255);
        assert_eq!(c8.get_g8(), 128);
        assert_eq!(c8.get_b8(), 0);
        assert_eq!(c8.get_a8(), 255);

        let h64 = c.to_rgba64();
        let back64 = Color::hex64(h64);
        assert!((back64.g - 0.5).abs() <= 1.0 / 65535.0);
    }

    #[test]
    fn rgbe9995_roundtrip() {
        let c = Color::new(0.5, 0.25, 0.125, 1.0);
        let packed = c.to_rgbe9995();
        let back = Color::from_rgbe9995(packed);
        // 9-bit mantissa: relative error up to 2^-9.
        for (a, b) in [(back.r, c.r), (back.g, c.g), (back.b, c.b)] {
            assert!((a - b).abs() / b <= 0.01, "expected {b}, got {a}");
        }
        assert_eq!(back.a, 1.0);
    }

    #[test]
    fn hsv_roundtrip() {
        let c = Color::from_hsv(0.35, 0.7, 0.9, 1.0);
        assert_approx(c.get_h(), 0.35);
        assert_approx(c.get_s(), 0.7);
        assert_approx(c.get_v(), 0.9);
        // Achromatic hue collapses to 0 (upstream `delta == 0`).
        assert_eq!(Color::rgb(0.4, 0.4, 0.4).get_h(), 0.0);
        assert_eq!(Color::rgb(0.0, 0.0, 0.0).get_s(), 0.0);
    }

    #[test]
    fn ok_color_roundtrip() {
        let c = Color::from_ok_hsl(0.25, 0.6, 0.55, 1.0);
        assert_approx(c.get_ok_hsl_h(), 0.25);
        assert_approx(c.get_ok_hsl_s(), 0.6);
        assert_approx(c.get_ok_hsl_l(), 0.55);
        // OK-HSV v is a different space than HSV v — only channel range
        // is guaranteed after the sRGB transfer + clamp.
        let v = Color::from_ok_hsv(0.7, 0.5, 0.8, 1.0);
        for c in [v.r, v.g, v.b] {
            assert!((0.0..=1.0).contains(&c), "channel {c}");
        }
        // Black/white degenerate cases (upstream NaN guards).
        assert_eq!(Color::rgb(0.0, 0.0, 0.0).get_ok_hsl_h(), 0.0);
        assert_eq!(Color::rgb(1.0, 1.0, 1.0).get_ok_hsl_l().round(), 1.0);
    }

    #[test]
    fn srgb_roundtrip() {
        let c = Color::new(0.2, 0.6, 0.9, 0.5);
        let back = c.srgb_to_linear().linear_to_srgb();
        assert!(c.is_equal_approx(back), "got {back:?}");
        // Known sRGB knee points.
        assert_approx(Color::rgb(0.0, 0.0, 0.0).srgb_to_linear().r, 0.0);
        assert_approx(Color::rgb(1.0, 1.0, 1.0).srgb_to_linear().r, 1.0);
    }

    #[test]
    fn blend_alpha_over() {
        let under = Color::new(1.0, 0.0, 0.0, 1.0);
        let over = Color::new(0.0, 0.0, 1.0, 0.5);
        let out = under.blend(over);
        assert_approx(out.a, 1.0);
        assert_approx(out.r, 0.5);
        assert_approx(out.b, 0.5);
        // Fully transparent over → transparent result (a == 0 branch).
        let zero = under.blend(Color::new(1.0, 1.0, 1.0, 0.0));
        assert_eq!(zero.a, 1.0 * 1.0 + 0.0); // sa = 1, a = under.a * 1
        let nothing = Color::new(0.5, 0.5, 0.5, 0.0).blend(Color::new(1.0, 0.0, 0.0, 0.0));
        assert_eq!(nothing, Color::new(0.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn luminance_and_levels() {
        assert_approx(Color::rgb(1.0, 1.0, 1.0).get_luminance(), 1.0);
        assert_approx(Color::rgb(1.0, 0.0, 0.0).get_luminance(), 0.2126);
        let c = Color::rgb(0.4, 0.6, 0.8);
        assert_approx(c.darkened(0.5).r, 0.2);
        assert_approx(c.lightened(0.5).r, 0.7);
        assert_approx(c.darkened(1.0).g, 0.0);
        assert_approx(c.lightened(1.0).b, 1.0);
    }

    #[test]
    fn arithmetic_and_negation() {
        let a = Color::new(0.1, 0.2, 0.3, 0.4);
        let b = Color::new(0.5, 0.5, 0.5, 0.5);
        let s = a + b;
        assert_approx(s.r, 0.6);
        let d = b - a;
        assert_approx(d.g, 0.3);
        let m = a * b;
        assert_approx(m.b, 0.15);
        let q = b / a;
        assert_approx(q.r, 5.0);
        // Unary minus inverts channels (NOT arithmetic negation).
        let n = -a;
        assert_approx(n.r, 0.9);
        assert_approx(n.a, 0.6);
        // Scalar multiply from both sides.
        assert_approx((a * 2.0).r, 0.2);
        assert_approx((2.0 * a).r, 0.2);
    }

    #[test]
    fn clamp_lerp_and_ordering() {
        let c = Color::new(-0.5, 0.5, 1.5, 2.0);
        let cl = c.clamp();
        assert_eq!(cl, Color::new(0.0, 0.5, 1.0, 1.0));
        let mid = Color::rgb(0.0, 0.0, 0.0).lerp(Color::rgb(1.0, 0.5, 0.25), 0.5);
        assert_eq!(mid, Color::rgb(0.5, 0.25, 0.125));
        let lo = Color::rgb(0.1, 0.2, 0.3);
        let hi = Color::rgb(0.1, 0.2, 0.4);
        assert!(lo < hi);
        assert!(hi > lo);
        // Not-less-than-itself without a negated cmp on partial ord.
        assert!(lo >= lo);
    }

    #[test]
    fn invert_and_index() {
        let mut c = Color::rgb(0.25, 0.5, 0.75);
        let inv = c.inverted();
        assert_approx(inv.r, 0.75);
        assert_approx(inv.g, 0.5);
        assert_eq!(inv.a, 1.0);
        c.invert();
        assert_eq!(c, inv);
        let mut m = Color::rgb(0.0, 0.0, 0.0);
        m[3] = 0.5;
        assert_eq!(m.a, 0.5);
        assert_eq!(m[0], 0.0);
        assert_eq!(m[2], 0.0);
    }
}
