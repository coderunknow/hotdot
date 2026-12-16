//! Godot `RandomNumberGenerator` (`core/math/random_number_generator.{h,cpp}`)
//! @f2547cf — RefCounted wrapper around [`RandomPCG`]. Deferred:
//! `_bind_methods`/`GDCLASS` bindings (per port convention).

use crate::random_pcg::RandomPCG;

/// Godot `RandomNumberGenerator`.
#[derive(Debug, Clone)]
pub struct RandomNumberGenerator {
    randbase: RandomPCG,
}

impl RandomNumberGenerator {
    /// Godot default constructor — randomizes from wall-clock time.
    pub fn new() -> Self {
        let mut rng = Self {
            randbase: RandomPCG::default(),
        };
        rng.randomize();
        rng
    }

    /// Upstream `set_seed`.
    #[inline]
    pub fn set_seed(&mut self, seed: u64) {
        self.randbase.seed(seed);
    }

    /// Upstream `get_seed`.
    #[inline]
    pub fn get_seed(&self) -> u64 {
        self.randbase.get_seed()
    }

    /// Upstream `set_state`.
    #[inline]
    pub fn set_state(&mut self, state: u64) {
        self.randbase.set_state(state);
    }

    /// Upstream `get_state`.
    #[inline]
    pub fn get_state(&self) -> u64 {
        self.randbase.get_state()
    }

    /// Upstream `randomize`.
    #[inline]
    pub fn randomize(&mut self) {
        self.randbase.randomize();
    }

    /// Upstream `randi` — raw 32-bit draw.
    #[inline]
    pub fn randi(&mut self) -> u32 {
        self.randbase.rand()
    }

    /// Upstream `randf` — uniform `[0, 1)`.
    #[inline]
    pub fn randf(&mut self) -> f32 {
        self.randbase.randf()
    }

    /// Upstream `randf_range(from, to)`.
    #[inline]
    pub fn randf_range(&mut self, from: f32, to: f32) -> f32 {
        self.randbase.random(from, to)
    }

    /// Upstream `randfn(mean = 0.0, deviation = 1.0)` — Rust has no
    /// default arguments; pass the upstream defaults explicitly.
    #[inline]
    pub fn randfn(&mut self, mean: f32, deviation: f32) -> f32 {
        self.randbase.randfn(mean, deviation)
    }

    /// Upstream `randi_range(from, to)` — inclusive.
    #[inline]
    pub fn randi_range(&mut self, from: i32, to: i32) -> i32 {
        self.randbase.random_i32(from, to)
    }

    /// Upstream `rand_weighted(weights)` — see
    /// [`RandomPCG::rand_weighted`](RandomPCG::rand_weighted).
    #[inline]
    pub fn rand_weighted(&mut self, weights: &[f32]) -> i64 {
        self.randbase.rand_weighted(weights)
    }
}

impl Default for RandomNumberGenerator {
    /// Same as [`RandomNumberGenerator::new`] (upstream default ctor
    /// randomizes).
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeded_sequence_is_deterministic() {
        let mut a = RandomNumberGenerator::new();
        let mut b = RandomNumberGenerator::new();
        a.set_seed(42);
        b.set_seed(42);
        assert_eq!(a.get_seed(), 42);
        for _ in 0..32 {
            assert_eq!(a.randi(), b.randi());
        }
        // Re-seeding both restarts the identical sequence.
        a.set_seed(42);
        b.set_seed(42);
        assert_eq!(a.randi(), b.randi());
    }

    #[test]
    fn ranges_and_state() {
        let mut rng = RandomNumberGenerator::new();
        rng.set_seed(7);
        for _ in 0..500 {
            let f = rng.randf_range(-2.0, 3.0);
            assert!((-2.0..=3.0).contains(&f));
            let i = rng.randi_range(-5, 5);
            assert!((-5..=5).contains(&i));
            let f = rng.randf();
            assert!((0.0..1.0).contains(&f) || f == 0.0);
        }
        // State round-trip (raw PCG injection).
        let s = rng.get_state();
        let x = rng.randi();
        rng.set_state(s);
        assert_eq!(rng.randi(), x);
        assert!(rng.randfn(0.0, 1.0).is_finite());
        assert_eq!(rng.rand_weighted(&[]), -1);
    }
}
