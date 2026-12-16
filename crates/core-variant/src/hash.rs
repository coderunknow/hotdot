//! `Variant::hash` / `recursive_hash` — the murmur3/djb2 hash
//! surface (`variant.cpp` @ `f2547cf` + `core/templates/
//! hashfuncs.h`/`hashfuncs.cpp`).
//!
//! Every payload follows its upstream chain: `hash_one_uint64`
//! (Thomas Wang) for integers/ids, `hash_murmur3_one_float`/
//! `_one_double` (with upstream's ±0.0 and NaN normalization so
//! equal floats hash equally) for reals, per-component murmur
//! chains + `hash_fmix32` for the math types, djb2 for strings
//! (via `core-string`'s ported `String::hash`), and
//! `hash_murmur3_buffer` for the byte-like packed arrays.
//!
//! Deviations, documented per upstream gaps in this port:
//! `Object` hashes its id (upstream hashes the pointer — the
//! Object phase owns identity), and `Callable`/`Signal` stubs
//! hash their opaque id (upstream hashes object+method/name pairs).
//! The `MAX_RECURSION_DEPTH` guard returns 0 (upstream prints an
//! error), which also makes self-referential containers safe.

use crate::array::Array;
use crate::dictionary::Dictionary;
use crate::variant::Variant;

/// Upstream `HASH_MURMUR3_SEED` (`0x7F07C65`).
pub const HASH_MURMUR3_SEED: u32 = 0x07F0_7C65;

/// Upstream `MAX_RECURSION_DEPTH` — recursion beyond this yields
/// 0 (upstream: `ERR_PRINT` + 0), which also terminates
/// self-referential containers instead of overflowing the stack.
const MAX_RECURSION_DEPTH: i32 = 1024;

/// Upstream `hash_one_uint64` (Thomas Wang's 64→32 mix).
#[must_use]
pub fn hash_one_uint64(p_in: u64) -> u32 {
    let mut v = p_in;
    v = (!v).wrapping_add(v << 18);
    v ^= v >> 31;
    v = v.wrapping_mul(21);
    v ^= v >> 11;
    v = v.wrapping_add(v << 6);
    v ^= v >> 22;
    v as u32
}

/// Upstream `hash_murmur3_one_32` with the default seed.
#[must_use]
pub fn hash_murmur3_one_32(p_in: u32, p_seed: u32) -> u32 {
    let mut p_in = p_in.wrapping_mul(0xcc9e_2d51);
    p_in = p_in.rotate_left(15);
    p_in = p_in.wrapping_mul(0x1b87_3593);
    let mut seed = p_seed ^ p_in;
    seed = seed.rotate_left(13);
    seed.wrapping_mul(5).wrapping_add(0xe654_6b64)
}

/// Upstream `hash_murmur3_one_64` (low half first, then high).
#[must_use]
pub fn hash_murmur3_one_64(p_in: u64, p_seed: u32) -> u32 {
    let seed = hash_murmur3_one_32(p_in as u32, p_seed);
    hash_murmur3_one_32((p_in >> 32) as u32, seed)
}

/// Upstream `hash_murmur3_one_float`: ±0.0 collapses to `+0.0`
/// and every NaN to the canonical quiet pattern before hashing the
/// bit pattern.
#[must_use]
pub fn hash_murmur3_one_float(p_in: f32, p_seed: u32) -> u32 {
    let bits = if p_in == 0.0 {
        0.0_f32.to_bits()
    } else if p_in.is_nan() {
        f32::NAN.to_bits()
    } else {
        p_in.to_bits()
    };
    hash_murmur3_one_32(bits, p_seed)
}

/// Upstream `hash_murmur3_one_double` (same normalization, 64-bit
/// mix).
#[must_use]
pub fn hash_murmur3_one_double(p_in: f64, p_seed: u32) -> u32 {
    let bits = if p_in == 0.0 {
        0.0_f64.to_bits()
    } else if p_in.is_nan() {
        f64::NAN.to_bits()
    } else {
        p_in.to_bits()
    };
    hash_murmur3_one_64(bits, p_seed)
}

/// Upstream `hash_fmix32` finalizer.
#[must_use]
pub fn hash_fmix32(p_h: u32) -> u32 {
    let mut h = p_h;
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    h
}

/// Upstream `hash_murmur3_buffer` — murmur3 over little-endian
/// bytes (upstream `memcpy`s on a little-endian target), with the
/// classic tail handling and length mix.
#[must_use]
pub fn hash_murmur3_buffer(p_key: &[u8], p_seed: u32) -> u32 {
    const C1: u32 = 0xcc9e_2d51;
    const C2: u32 = 0x1b87_3593;
    let mut h1 = p_seed;
    let nblocks = p_key.len() / 4;
    for i in 0..nblocks {
        let mut k1 = u32::from_le_bytes([
            p_key[i * 4],
            p_key[i * 4 + 1],
            p_key[i * 4 + 2],
            p_key[i * 4 + 3],
        ]);
        k1 = k1.wrapping_mul(C1);
        k1 = k1.rotate_left(15);
        k1 = k1.wrapping_mul(C2);
        h1 ^= k1;
        h1 = h1.rotate_left(13);
        h1 = h1.wrapping_mul(5).wrapping_add(0xe654_6b64);
    }
    let tail = &p_key[nblocks * 4..];
    let mut k1: u32 = 0;
    if tail.len() >= 3 {
        k1 ^= u32::from(tail[2]) << 16;
    }
    if tail.len() >= 2 {
        k1 ^= u32::from(tail[1]) << 8;
    }
    if !tail.is_empty() {
        k1 ^= u32::from(tail[0]);
        k1 = k1.wrapping_mul(C1);
        k1 = k1.rotate_left(15);
        k1 = k1.wrapping_mul(C2);
        h1 ^= k1;
    }
    h1 ^= p_key.len() as u32;
    hash_fmix32(h1)
}

impl Variant {
    /// Upstream `Variant::hash()` — `recursive_hash(0)`.
    #[must_use]
    pub fn hash(&self) -> u32 {
        self.recursive_hash(0)
    }

    /// Upstream `Variant::recursive_hash(p_recursion_count)`: the
    /// per-type hash chains; containers delegate to their own
    /// recursive hash with the depth counter (which enforces
    /// `MAX_RECURSION_DEPTH`).
    #[must_use]
    pub fn recursive_hash(&self, recursion_count: i32) -> u32 {
        use crate::hash::{
            hash_fmix32, hash_murmur3_one_32, hash_murmur3_one_double, hash_murmur3_one_float,
            hash_one_uint64, HASH_MURMUR3_SEED,
        };
        match self {
            Variant::Nil => 0,
            Variant::Bool(b) => u32::from(*b),
            Variant::Int(i) => hash_one_uint64(*i as u64),
            Variant::Float(f) => hash_murmur3_one_double(*f, HASH_MURMUR3_SEED),
            Variant::String(s) => s.hash(),
            Variant::Vector2(v) => {
                let mut h = hash_murmur3_one_float(v.x, HASH_MURMUR3_SEED);
                h = hash_murmur3_one_float(v.y, h);
                hash_fmix32(h)
            }
            Variant::Vector2i(v) => {
                let mut h = hash_murmur3_one_32(v.x as u32, HASH_MURMUR3_SEED);
                h = hash_murmur3_one_32(v.y as u32, h);
                hash_fmix32(h)
            }
            Variant::Rect2(r) => {
                let mut h = hash_murmur3_one_float(r.position.x, HASH_MURMUR3_SEED);
                h = hash_murmur3_one_float(r.position.y, h);
                h = hash_murmur3_one_float(r.size.x, h);
                h = hash_murmur3_one_float(r.size.y, h);
                hash_fmix32(h)
            }
            Variant::Rect2i(r) => {
                let mut h = hash_murmur3_one_32(r.position.x as u32, HASH_MURMUR3_SEED);
                h = hash_murmur3_one_32(r.position.y as u32, h);
                h = hash_murmur3_one_32(r.size.x as u32, h);
                h = hash_murmur3_one_32(r.size.y as u32, h);
                hash_fmix32(h)
            }
            Variant::Transform2D(t) => {
                let mut h = HASH_MURMUR3_SEED;
                for col in &t.columns {
                    h = hash_murmur3_one_float(col.x, h);
                    h = hash_murmur3_one_float(col.y, h);
                }
                hash_fmix32(h)
            }
            Variant::Vector3(v) => {
                let mut h = hash_murmur3_one_float(v.x, HASH_MURMUR3_SEED);
                h = hash_murmur3_one_float(v.y, h);
                h = hash_murmur3_one_float(v.z, h);
                hash_fmix32(h)
            }
            Variant::Vector3i(v) => {
                let mut h = hash_murmur3_one_32(v.x as u32, HASH_MURMUR3_SEED);
                h = hash_murmur3_one_32(v.y as u32, h);
                h = hash_murmur3_one_32(v.z as u32, h);
                hash_fmix32(h)
            }
            Variant::Vector4(v) => {
                let mut h = hash_murmur3_one_float(v.x, HASH_MURMUR3_SEED);
                h = hash_murmur3_one_float(v.y, h);
                h = hash_murmur3_one_float(v.z, h);
                h = hash_murmur3_one_float(v.w, h);
                hash_fmix32(h)
            }
            Variant::Vector4i(v) => {
                let mut h = hash_murmur3_one_32(v.x as u32, HASH_MURMUR3_SEED);
                h = hash_murmur3_one_32(v.y as u32, h);
                h = hash_murmur3_one_32(v.z as u32, h);
                h = hash_murmur3_one_32(v.w as u32, h);
                hash_fmix32(h)
            }
            Variant::Plane(p) => {
                let mut h = hash_murmur3_one_float(p.normal.x, HASH_MURMUR3_SEED);
                h = hash_murmur3_one_float(p.normal.y, h);
                h = hash_murmur3_one_float(p.normal.z, h);
                h = hash_murmur3_one_float(p.d, h);
                hash_fmix32(h)
            }
            Variant::Quaternion(q) => {
                let mut h = hash_murmur3_one_float(q.x, HASH_MURMUR3_SEED);
                h = hash_murmur3_one_float(q.y, h);
                h = hash_murmur3_one_float(q.z, h);
                h = hash_murmur3_one_float(q.w, h);
                hash_fmix32(h)
            }
            Variant::Aabb(a) => {
                let mut h = hash_murmur3_one_float(a.position.x, HASH_MURMUR3_SEED);
                h = hash_murmur3_one_float(a.position.y, h);
                h = hash_murmur3_one_float(a.position.z, h);
                h = hash_murmur3_one_float(a.size.x, h);
                h = hash_murmur3_one_float(a.size.y, h);
                h = hash_murmur3_one_float(a.size.z, h);
                hash_fmix32(h)
            }
            Variant::Basis(b) => {
                let mut h = HASH_MURMUR3_SEED;
                for row in &b.rows {
                    h = hash_murmur3_one_float(row.x, h);
                    h = hash_murmur3_one_float(row.y, h);
                    h = hash_murmur3_one_float(row.z, h);
                }
                hash_fmix32(h)
            }
            Variant::Transform3D(t) => {
                let mut h = HASH_MURMUR3_SEED;
                for row in &t.basis.rows {
                    h = hash_murmur3_one_float(row.x, h);
                    h = hash_murmur3_one_float(row.y, h);
                    h = hash_murmur3_one_float(row.z, h);
                }
                h = hash_murmur3_one_float(t.origin.x, h);
                h = hash_murmur3_one_float(t.origin.y, h);
                h = hash_murmur3_one_float(t.origin.z, h);
                hash_fmix32(h)
            }
            Variant::Projection(p) => {
                let mut h = HASH_MURMUR3_SEED;
                for col in &p.columns {
                    h = hash_murmur3_one_float(col.x, h);
                    h = hash_murmur3_one_float(col.y, h);
                    h = hash_murmur3_one_float(col.z, h);
                    h = hash_murmur3_one_float(col.w, h);
                }
                hash_fmix32(h)
            }
            Variant::Color(c) => {
                let mut h = hash_murmur3_one_float(c.r, HASH_MURMUR3_SEED);
                h = hash_murmur3_one_float(c.g, h);
                h = hash_murmur3_one_float(c.b, h);
                h = hash_murmur3_one_float(c.a, h);
                hash_fmix32(h)
            }
            Variant::Rid(r) => hash_one_uint64(r.get_id()),
            // Upstream hashes the object pointer; the port hashes
            // the id until the Object phase (documented).
            Variant::Object(id) => hash_one_uint64(*id),
            Variant::StringName(s) => s.hash(),
            Variant::NodePath(p) => p.hash(),
            Variant::Dictionary(d) => d.recursive_hash(recursion_count),
            // Upstream Callable hashes object+method ids and Signal
            // hashes name + object id; the stubs only carry an id
            // until those phases (documented).
            Variant::Callable(c) => hash_one_uint64(c.id),
            Variant::Signal(s) => hash_one_uint64(s.id),
            Variant::Array(a) => a.recursive_hash(recursion_count),
            Variant::PackedByteArray(crate::variant::PackedByteArray(v)) => {
                if v.is_empty() {
                    hash_murmur3_one_64(0, HASH_MURMUR3_SEED)
                } else {
                    hash_murmur3_buffer(v, HASH_MURMUR3_SEED)
                }
            }
            Variant::PackedInt32Array(crate::variant::PackedInt32Array(v)) => {
                if v.is_empty() {
                    hash_murmur3_one_64(0, HASH_MURMUR3_SEED)
                } else {
                    let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
                    hash_murmur3_buffer(&bytes, HASH_MURMUR3_SEED)
                }
            }
            Variant::PackedInt64Array(crate::variant::PackedInt64Array(v)) => {
                if v.is_empty() {
                    hash_murmur3_one_64(0, HASH_MURMUR3_SEED)
                } else {
                    let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
                    hash_murmur3_buffer(&bytes, HASH_MURMUR3_SEED)
                }
            }
            Variant::PackedFloat32Array(crate::variant::PackedFloat32Array(v)) => {
                if v.is_empty() {
                    return hash_murmur3_one_float(0.0, HASH_MURMUR3_SEED);
                }
                let mut h = HASH_MURMUR3_SEED;
                for x in v {
                    h = hash_murmur3_one_float(*x, h);
                }
                hash_fmix32(h)
            }
            Variant::PackedFloat64Array(crate::variant::PackedFloat64Array(v)) => {
                if v.is_empty() {
                    return hash_murmur3_one_double(0.0, HASH_MURMUR3_SEED);
                }
                let mut h = HASH_MURMUR3_SEED;
                for x in v {
                    h = hash_murmur3_one_double(*x, h);
                }
                hash_fmix32(h)
            }
            // Empty string/vector/color packs return the raw seed
            // (upstream skips the fmix when there is nothing to
            // chain).
            Variant::PackedStringArray(crate::variant::PackedStringArray(v)) => {
                if v.is_empty() {
                    return HASH_MURMUR3_SEED;
                }
                let mut h = HASH_MURMUR3_SEED;
                for s in v {
                    h = hash_murmur3_one_32(s.hash(), h);
                }
                hash_fmix32(h)
            }
            Variant::PackedVector2Array(crate::variant::PackedVector2Array(v)) => {
                if v.is_empty() {
                    return HASH_MURMUR3_SEED;
                }
                let mut h = HASH_MURMUR3_SEED;
                for x in v {
                    h = hash_murmur3_one_float(x.x, h);
                    h = hash_murmur3_one_float(x.y, h);
                }
                hash_fmix32(h)
            }
            Variant::PackedVector3Array(crate::variant::PackedVector3Array(v)) => {
                if v.is_empty() {
                    return HASH_MURMUR3_SEED;
                }
                let mut h = HASH_MURMUR3_SEED;
                for x in v {
                    h = hash_murmur3_one_float(x.x, h);
                    h = hash_murmur3_one_float(x.y, h);
                    h = hash_murmur3_one_float(x.z, h);
                }
                hash_fmix32(h)
            }
            Variant::PackedColorArray(crate::variant::PackedColorArray(v)) => {
                if v.is_empty() {
                    return HASH_MURMUR3_SEED;
                }
                let mut h = HASH_MURMUR3_SEED;
                for x in v {
                    h = hash_murmur3_one_float(x.r, h);
                    h = hash_murmur3_one_float(x.g, h);
                    h = hash_murmur3_one_float(x.b, h);
                    h = hash_murmur3_one_float(x.a, h);
                }
                hash_fmix32(h)
            }
            Variant::PackedVector4Array(crate::variant::PackedVector4Array(v)) => {
                if v.is_empty() {
                    return HASH_MURMUR3_SEED;
                }
                let mut h = HASH_MURMUR3_SEED;
                for x in v {
                    h = hash_murmur3_one_float(x.x, h);
                    h = hash_murmur3_one_float(x.y, h);
                    h = hash_murmur3_one_float(x.z, h);
                    h = hash_murmur3_one_float(x.w, h);
                }
                hash_fmix32(h)
            }
        }
    }
}

impl Array {
    /// Upstream `Array::hash()` — `recursive_hash(0)`.
    #[must_use]
    pub fn hash(&self) -> u32 {
        self.recursive_hash(0)
    }

    /// Upstream `Array::recursive_hash`: murmur-chains the
    /// `ARRAY` type id, then each element's recursive hash, and
    /// finalizes with `hash_fmix32`. Past `MAX_RECURSION_DEPTH`
    /// this returns 0 (upstream prints an error) — which also
    /// makes self-referential arrays terminate.
    #[must_use]
    pub fn recursive_hash(&self, recursion_count: i32) -> u32 {
        use crate::hash::{hash_fmix32, hash_murmur3_one_32, HASH_MURMUR3_SEED};
        if recursion_count > MAX_RECURSION_DEPTH {
            return 0;
        }
        let mut h = hash_murmur3_one_32(crate::variant::Type::Array as u32, HASH_MURMUR3_SEED);
        let next = recursion_count + 1;
        for i in 0..self.size() {
            let element = self.get(i).unwrap_or(Variant::Nil);
            h = hash_murmur3_one_32(element.recursive_hash(next), h);
        }
        hash_fmix32(h)
    }
}

impl Dictionary {
    /// Upstream `Dictionary::hash()` — `recursive_hash(0)`.
    #[must_use]
    pub fn hash(&self) -> u32 {
        self.recursive_hash(0)
    }

    /// Upstream `Dictionary::recursive_hash`: murmur-chains the
    /// `DICTIONARY` type id, then each key's and value's recursive
    /// hash, and finalizes with `hash_fmix32`. Past
    /// `MAX_RECURSION_DEPTH` this returns 0 (upstream prints an
    /// error).
    #[must_use]
    pub fn recursive_hash(&self, recursion_count: i32) -> u32 {
        use crate::hash::{hash_fmix32, hash_murmur3_one_32, HASH_MURMUR3_SEED};
        if recursion_count > MAX_RECURSION_DEPTH {
            return 0;
        }
        let mut h = hash_murmur3_one_32(crate::variant::Type::Dictionary as u32, HASH_MURMUR3_SEED);
        let next = recursion_count + 1;
        for (k, v) in self.iter() {
            h = hash_murmur3_one_32(k.recursive_hash(next), h);
            h = hash_murmur3_one_32(v.recursive_hash(next), h);
        }
        hash_fmix32(h)
    }
}
