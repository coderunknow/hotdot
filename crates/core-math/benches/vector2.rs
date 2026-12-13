//! Criterion micro-benchmarks for `core-math` (roadmap Phase 0.5).
//!
//! Run all workspace benches with `cargo bench`. CI compiles them on every
//! PR (`cargo bench --no-run`) and runs them on `master` pushes, emitting
//! `time:`/`change:` lines as `::notice::` annotations (job logs are blocked
//! from the sandbox — `docs/rust-port/01-baseline.md` §4.4). `change:`
//! lines compare against the cached criterion baseline saved by previous
//! master runs — that is the per-crate variance report.
use core_math::Vector2;
use criterion::{criterion_group, criterion_main, Criterion};
use std::hint::black_box;

fn bench_vector2(c: &mut Criterion) {
    let mut g = c.benchmark_group("vector2");
    let a = Vector2::new(1.5, -2.5);
    let b = Vector2::new(-0.75, 3.25);

    g.bench_function("add", |ben| {
        ben.iter(|| black_box(a) + black_box(b))
    });
    g.bench_function("sub", |ben| {
        ben.iter(|| black_box(a) - black_box(b))
    });
    g.bench_function("mul_scalar", |ben| {
        ben.iter(|| black_box(a) * black_box(0.5))
    });
    g.bench_function("dot", |ben| {
        ben.iter(|| black_box(a).dot(black_box(b)))
    });
    g.bench_function("cross", |ben| {
        ben.iter(|| black_box(a).cross(black_box(b)))
    });
    g.bench_function("length", |ben| ben.iter(|| black_box(a).length()));
    g.bench_function("normalized", |ben| {
        ben.iter(|| black_box(a).normalized())
    });
    g.bench_function("lerp", |ben| {
        ben.iter(|| black_box(a).lerp(black_box(b), 0.375))
    });
    g.bench_function("distance_to", |ben| {
        ben.iter(|| black_box(a).distance_to(black_box(b)))
    });
    g.finish();
}

criterion_group!(benches, bench_vector2);
criterion_main!(benches);
