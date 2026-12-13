//! Criterion micro-benchmarks for `Vector3` (extends the Phase 0.5
//! `vector2` group). PR runs A/B these against the merge-base on the same
//! runner; master runs feed the cached criterion baseline
//! (`docs/rust-port/01-baseline.md` §4.3.1).
use core_math::Vector3;
use criterion::{criterion_group, criterion_main, Criterion};
use std::hint::black_box;

fn bench_vector3(c: &mut Criterion) {
    let mut g = c.benchmark_group("vector3");
    let a = Vector3::new(1.5, -2.5, 0.75);
    let b = Vector3::new(-0.75, 3.25, -1.25);

    g.bench_function("add", |ben| ben.iter(|| black_box(a) + black_box(b)));
    g.bench_function("sub", |ben| ben.iter(|| black_box(a) - black_box(b)));
    g.bench_function("mul_scalar", |ben| {
        ben.iter(|| black_box(a) * black_box(0.5))
    });
    g.bench_function("dot", |ben| ben.iter(|| black_box(a).dot(black_box(b))));
    g.bench_function("cross", |ben| ben.iter(|| black_box(a).cross(black_box(b))));
    g.bench_function("length", |ben| ben.iter(|| black_box(a).length()));
    g.bench_function("normalized", |ben| ben.iter(|| black_box(a).normalized()));
    g.bench_function("lerp", |ben| {
        ben.iter(|| black_box(a).lerp(black_box(b), 0.375))
    });
    g.bench_function("distance_to", |ben| {
        ben.iter(|| black_box(a).distance_to(black_box(b)))
    });
    g.bench_function("project", |ben| {
        ben.iter(|| black_box(a).project(black_box(b)))
    });
    g.finish();
}

criterion_group!(benches, bench_vector3);
criterion_main!(benches);
