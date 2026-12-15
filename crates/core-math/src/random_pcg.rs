//! Godot `RandomPCG` (`core/math/random_pcg.{h,cpp}` + `thirdparty/misc/pcg.{h,cpp}`)
//! @ f2547cf — PCG32 generator, bit-exact with upstream, plus the
//! `Math::seed/randomize/rand/randd/randf/randfn/random/rand_from_seed`
//! family from `math_funcs.{h,cpp}` (file-static `default_rand` there).
//!
//! Upstream keeps one process-global RNG; this port uses a per-thread
//! instance (safe Rust — no shared mutable static), so sequences are
//! deterministic per (thread, seed) rather than process-wide.
//! Deferred: `rand_weighted` is ported as a `&[f32]` slice (the
//! upstream `Vector<float>` container API itself is not exposed).

use core::f32::consts::TAU;

use crate::math::CMP_EPSILON;

/// `pcg32_random_t` state (`thirdparty/misc/pcg.h`).
#[derive(Debug, Clone, Copy)]
struct Pcg32 {
    state: u64,
    inc: u64,
}

impl Pcg32 {
    /// Godot `pcg32_random_r` — advance + XSH RR output (bit-exact).
    fn random_r(&mut self) -> u32 {
        let oldstate = self.state;
        // Upstream unsigned arithmetic wraps.
        self.state = oldstate
            .wrapping_mul(6364136223846793005)
            .wrapping_add(self.inc | 1);
        let xorshifted = (((oldstate >> 18) ^ oldstate) >> 27) as u32;
        let rot = (oldstate >> 59) as u32;
        (xorshifted >> rot) | (xorshifted << (rot.wrapping_neg() & 31))
    }

    /// Godot `pcg32_srandom_r`.
    fn srandom_r(&mut self, initstate: u64, initseq: u64) {
        self.state = 0;
        // `<< 1` discards the top bit, as in C++ unsigned shift.
        self.inc = (initseq << 1) | 1;
        self.random_r();
        self.state = self.state.wrapping_add(initstate);
        self.random_r();
    }

    /// Godot `pcg32_boundedrand_r` — uniform in `[0, bound)`.
    /// Edge case: `bound == 0` panics on `% 0` (upstream is UB there).
    fn boundedrand_r(&mut self, bound: u32) -> u32 {
        // C++ `uint32_t threshold = -bound % bound` (wrapping negate).
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let r = self.random_r();
            if r >= threshold {
                return r % bound;
            }
        }
    }
}

/// Godot `RandomPCG` — seedable PCG32 with upstream's float sampling
/// tricks (`randd`/`randf`) and Box–Muller `randfn`.
#[derive(Debug, Clone)]
pub struct RandomPCG {
    pcg: Pcg32,
    current_seed: u64,
    current_inc: u64,
}

impl RandomPCG {
    /// Upstream `DEFAULT_SEED`.
    pub const DEFAULT_SEED: u64 = 12_047_754_176_567_800_795;
    /// Upstream `DEFAULT_INC` (`PCG_DEFAULT_INC_64`).
    pub const DEFAULT_INC: u64 = 1_442_695_040_888_963_407;

    /// Godot `RandomPCG(p_seed, p_inc)` — `initseq` is shifted/dereased
    /// internally, so any `inc` value works (upstream stores `(inc << 1) | 1`).
    pub fn new(seed: u64, inc: u64) -> Self {
        let mut rng = Self {
            pcg: Pcg32 { state: 0, inc: 0 },
            current_seed: 0,
            current_inc: inc,
        };
        rng.seed(seed);
        rng
    }

    /// Godot `RandomPCG()` default arguments.
    pub fn seed(&mut self, seed: u64) {
        self.current_seed = seed;
        self.pcg.srandom_r(self.current_seed, self.current_inc);
    }

    /// Upstream `get_seed` — the seed the current state started from.
    pub fn get_seed(&self) -> u64 {
        self.current_seed
    }

    /// Upstream `set_state` (raw PCG state injection).
    pub fn set_state(&mut self, state: u64) {
        self.pcg.state = state;
    }

    /// Upstream `get_state`.
    pub fn get_state(&self) -> u64 {
        self.pcg.state
    }

    /// Godot `RandomPCG::randomize` — reseeds from wall-clock time.
    /// Upstream mixes OS unix time + tick microseconds; we use
    /// `SystemTime` (seconds + subsecond microseconds since the epoch)
    /// in the same `(time * state + DEFAULT_INC)` formula.
    pub fn randomize(&mut self) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let time = now.as_secs().wrapping_add(now.subsec_micros() as u64);
        let mixed = time
            .wrapping_mul(self.pcg.state)
            .wrapping_add(Self::DEFAULT_INC);
        self.seed(mixed);
    }

    /// Upstream `rand` — next raw PCG32 output.
    pub fn rand(&mut self) -> u32 {
        self.pcg.random_r()
    }

    /// Upstream `rand(p_bounds)` — uniform in `[0, bounds)`.
    pub fn rand_bound(&mut self, bounds: u32) -> u32 {
        self.pcg.boundedrand_r(bounds)
    }

    /// Upstream `randd` — uniform `[0, 1)` f64: MSB/LSB significand trick
    /// with a CLZ-counted exponent (see upstream comment block).
    pub fn randd(&mut self) -> f64 {
        let proto_exp_offset = self.rand();
        if proto_exp_offset == 0 {
            return 0.0;
        }
        let significand =
            (u64::from(self.rand()) << 32) | u64::from(self.rand()) | 0x8000000000000001;
        let clz = proto_exp_offset.leading_zeros();
        (significand as f64) * (2.0f64).powi(-64 - clz as i32)
    }

    /// Upstream `randf` — uniform `[0, 1)` f32 (same trick, 32-bit).
    pub fn randf(&mut self) -> f32 {
        let proto_exp_offset = self.rand();
        if proto_exp_offset == 0 {
            return 0.0;
        }
        let clz = proto_exp_offset.leading_zeros();
        (self.rand() | 0x80000001) as f32 * (2.0f32).powi(-32 - clz as i32)
    }

    /// Upstream `randfn(float, float)` — Box–Muller transform; the
    /// `CMP_EPSILON` bump guards `log(0) → INF → NaN`.
    pub fn randfn(&mut self, mean: f32, deviation: f32) -> f32 {
        let mut temp = self.randf();
        if temp < CMP_EPSILON {
            temp += CMP_EPSILON;
        }
        mean + deviation * (TAU * self.randf()).cos() * (-2.0 * temp.ln()).sqrt()
    }

    /// Upstream `randfn(double, double)` — f64 Box–Muller variant.
    pub fn randfn_f64(&mut self, mean: f64, deviation: f64) -> f64 {
        let mut temp = self.randd();
        if temp < f64::from(CMP_EPSILON) {
            temp += f64::from(CMP_EPSILON);
        }
        mean + deviation * (core::f64::consts::TAU * self.randd()).cos() * (-2.0 * temp.ln()).sqrt()
    }

    /// Godot `RandomPCG::rand_weighted` — index picked with probability
    /// proportional to `weights[i]`. Silent-error convention: empty
    /// weights or any negative weight → `-1` (upstream `ERR_FAIL`).
    pub fn rand_weighted(&mut self, weights: &[f32]) -> i64 {
        if weights.is_empty() {
            return -1;
        }
        let mut weights_sum = 0.0f32;
        for &w in weights {
            if w < 0.0 {
                return -1;
            }
            weights_sum += w;
        }
        let mut remaining_distance = self.randf() * weights_sum;
        for (i, &w) in weights.iter().enumerate() {
            remaining_distance -= w;
            if remaining_distance < 0.0 {
                return i as i64;
            }
        }
        // Fallback: last index with positive weight (upstream loop).
        for (i, &w) in weights.iter().enumerate().rev() {
            if w > 0.0 {
                return i as i64;
            }
        }
        -1
    }

    /// Upstream `random(double, double)`.
    pub fn random_f64(&mut self, from: f64, to: f64) -> f64 {
        self.randd() * (to - from) + from
    }

    /// Upstream `random(float, float)`.
    pub fn random(&mut self, from: f32, to: f32) -> f32 {
        self.randf() * (to - from) + from
    }

    /// Upstream `random(int, int)` — inclusive range; `diff == u32::MAX`
    /// takes the unbounded path (upstream comment: cannot add 1).
    pub fn random_i32(&mut self, from: i32, to: i32) -> i32 {
        if from == to {
            return from;
        }
        let min = i64::from(from).min(i64::from(to));
        let max = i64::from(from).max(i64::from(to));
        let diff = (max - min) as u32;
        if diff == u32::MAX {
            // Full i32 span: rand() + min already covers [min, max].
            return (i64::from(self.rand()) + min) as i32;
        }
        (i64::from(self.rand_bound(diff + 1)) + min) as i32
    }
}

impl Default for RandomPCG {
    /// Upstream default ctor: `RandomPCG(DEFAULT_SEED, DEFAULT_INC)`.
    fn default() -> Self {
        Self::new(Self::DEFAULT_SEED, Self::DEFAULT_INC)
    }
}

std::thread_local! {
    /// Upstream file-static `default_rand` (`math_funcs.cpp`), per thread.
    static DEFAULT_RAND: std::cell::RefCell<RandomPCG> =
        std::cell::RefCell::new(RandomPCG::default());
}

/// Godot `Math::seed`.
pub fn seed(value: u64) {
    DEFAULT_RAND.with(|r| r.borrow_mut().seed(value));
}

/// Godot `Math::randomize`.
pub fn randomize() {
    DEFAULT_RAND.with(|r| r.borrow_mut().randomize());
}

/// Godot `Math::rand`.
pub fn rand() -> u32 {
    DEFAULT_RAND.with(|r| r.borrow_mut().rand())
}

/// Godot `Math::randd` (double overload of the global family) — one raw
/// draw divided by `UINT32_MAX` (math_funcs.h:709-714), NOT the instance
/// 3-draw trick sampler.
pub fn randd() -> f64 {
    f64::from(DEFAULT_RAND.with(|r| r.borrow_mut().rand())) / f64::from(u32::MAX)
}

/// Godot `Math::randf` — one raw draw divided by `UINT32_MAX`
/// (math_funcs.h:712-714).
pub fn randf() -> f32 {
    f32::from(DEFAULT_RAND.with(|r| r.borrow_mut().rand())) / f32::from(u32::MAX)
}

/// Godot `Math::randfn` (f32 primary — crate convention, upstream's
/// default global overload is the double one).
pub fn randfn(mean: f32, deviation: f32) -> f32 {
    DEFAULT_RAND.with(|r| r.borrow_mut().randfn(mean, deviation))
}

/// Godot `Math::random(float, float)`.
pub fn random(from: f32, to: f32) -> f32 {
    DEFAULT_RAND.with(|r| r.borrow_mut().random(from, to))
}

/// Godot `Math::random(double, double)`.
pub fn random_f64(from: f64, to: f64) -> f64 {
    DEFAULT_RAND.with(|r| r.borrow_mut().random_f64(from, to))
}

/// Godot `Math::random(int, int)`.
pub fn random_i32(from: i32, to: i32) -> i32 {
    DEFAULT_RAND.with(|r| r.borrow_mut().random_i32(from, to))
}

/// Godot `Math::rand_from_seed` — upstream takes `uint64_t *p_seed`
/// (out-param); this returns `(value, updated_seed)` instead.
pub fn rand_from_seed(seed: u64) -> (u32, u64) {
    let mut rng = RandomPCG::new(seed, RandomPCG::DEFAULT_INC);
    let value = rng.rand();
    (value, rng.get_seed())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcg_reference_vectors() {
        // Expected values from an independent Python implementation of
        // pcg32 @ f2547cf (same spec, separate codebase).
        let expect = [
            492_690_617,
            1_919_685_028,
            3_561_993_920,
            683_038_915,
            1_183_706_632,
        ];
        let mut a = RandomPCG::new(42, RandomPCG::DEFAULT_INC);
        for &e in &expect {
            assert_eq!(a.rand(), e);
        }
        // Reseeding reproduces the sequence exactly.
        let mut b = RandomPCG::new(42, RandomPCG::DEFAULT_INC);
        for &e in &expect {
            assert_eq!(b.rand(), e);
        }
        let mut z = RandomPCG::new(0, RandomPCG::DEFAULT_INC);
        assert_eq!(z.rand(), 881_477_183);
        assert_eq!(z.rand(), 1_327_520_283);
        assert_eq!(z.rand(), 692_503_688);
    }

    #[test]
    fn bounded_draws_and_float_ranges() {
        let mut g = RandomPCG::new(42, RandomPCG::DEFAULT_INC);
        // Independent reference: bounded(10) × 5.
        for &e in &[7u32, 8, 0, 5, 2] {
            assert_eq!(g.rand_bound(10), e);
        }
        for _ in 0..1000 {
            assert!(g.rand_bound(7) < 7);
        }
        for _ in 0..200 {
            // 0.0 is possible (proto_exp_offset == 0 path); 1.0 is not.
            let d = g.randd();
            assert!((0.0..1.0).contains(&d) || d == 0.0);
            let f = g.randf();
            assert!((0.0..1.0).contains(&f) || f == 0.0);
        }
    }

    #[test]
    fn randd_reference_values() {
        // Independent Python reference for randd @ seed 42.
        let mut g = RandomPCG::new(42, RandomPCG::DEFAULT_INC);
        assert_eq!(g.randd(), 0.1183701876093791);
        assert_eq!(g.randd(), 0.19390079426208823);
        assert_eq!(g.randd(), 0.037596708743801915);
    }

    #[test]
    fn random_i32_inclusive_and_full_span() {
        let mut g = RandomPCG::new(7, RandomPCG::DEFAULT_INC);
        assert_eq!(g.random_i32(5, 5), 5);
        for _ in 0..500 {
            assert!((-3..=4).contains(&g.random_i32(-3, 4)));
        }
        // Full span takes the diff == u32::MAX path — must stay in range.
        for _ in 0..50 {
            let v = g.random_i32(i32::MIN, i32::MAX);
            let _ = v; // any i32 is valid; mainly asserts no panic/wrap bug
        }
        let mut g2 = RandomPCG::new(7, RandomPCG::DEFAULT_INC);
        assert!(g2.random(10.0, 20.0) >= 10.0);
        assert!((0.0..1.0).contains(&g2.random_f64(0.0, 1.0)));
    }

    #[test]
    fn rand_weighted_selection() {
        let mut g = RandomPCG::new(42, RandomPCG::DEFAULT_INC);
        // Silent-error convention: empty / negative / all-zero → -1.
        assert_eq!(g.rand_weighted(&[]), -1);
        assert_eq!(g.rand_weighted(&[1.0, -2.0, 3.0]), -1);
        assert_eq!(g.rand_weighted(&[0.0, 0.0]), -1);
        for _ in 0..300 {
            assert!((0..=2).contains(&g.rand_weighted(&[1.0, 1.0, 1.0])));
        }
        // Deterministic per seed.
        let mut a = RandomPCG::new(9, RandomPCG::DEFAULT_INC);
        let mut b = RandomPCG::new(9, RandomPCG::DEFAULT_INC);
        for _ in 0..50 {
            assert_eq!(
                a.rand_weighted(&[1.0, 2.0, 3.0]),
                b.rand_weighted(&[1.0, 2.0, 3.0])
            );
        }
    }

    #[test]
    fn randfn_finite_and_seed_helpers() {
        let mut g = RandomPCG::new(42, RandomPCG::DEFAULT_INC);
        let f = g.randfn(0.0, 1.0);
        assert!(f.is_finite());
        let d = g.randfn_f64(10.0, 2.0);
        assert!(d.is_finite());
        // rand_from_seed: deterministic per seed. Upstream assigns
        // get_seed() back through the out-param, which for a fresh RNG
        // equals the input seed (draw is a pure function of the seed).
        let (v1, s1) = rand_from_seed(123);
        let (v2, s2) = rand_from_seed(123);
        assert_eq!(v1, v2);
        assert_eq!(s1, 123);
        assert_eq!(s2, 123);
    }

    #[test]
    fn global_family_deterministic() {
        seed(42);
        let x = rand();
        seed(42);
        assert_eq!(rand(), x);
        let gd = randd();
        assert!((0.0..1.0).contains(&gd) || gd == 0.0);
        let gf = randf();
        assert!((0.0..1.0).contains(&gf) || gf == 0.0);
        assert!(randfn(0.0, 1.0).is_finite());
        assert!((10.0..20.0).contains(&random(10.0, 20.0)));
        assert!((0.0..1.0).contains(&random_f64(0.0, 1.0)));
        assert!((1..=6).contains(&random_i32(1, 6)));
        randomize(); // must not panic; reseeds from wall clock
    }

    #[test]
    fn global_randf_consumes_one_draw() {
        // regression (CodeRabbit #4915157476): upstream Math::randf is
        // one raw draw / UINT32_MAX (math_funcs.h:712-714), so the next
        // rand() must be the SECOND stream value after the seed.
        crate::random_pcg::seed(42);
        let f = crate::random_pcg::randf();
        assert!((0.0..1.0).contains(&f));
        assert_eq!(crate::random_pcg::rand(), 1919685028);
        crate::random_pcg::seed(42);
        let d = crate::random_pcg::randd();
        assert!((0.0..1.0).contains(&d));
        assert_eq!(crate::random_pcg::rand(), 1919685028);
    }
}
