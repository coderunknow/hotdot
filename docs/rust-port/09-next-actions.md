# 09 — Exact Next Actions (resume checklist)

> On resume: (1) read `README.md` status, (2) audit this file, (3) verify
> workspace with `git status` + `ls docs/rust-port/`, (4) continue from step
> below. **Do not depend on chat history.** Update this file every PR/phase.

## Now (items 1–4 done; executing Phase 0)

1. **[DONE]** Repo audit → `00-audit.md`.
2. **[DONE]** Baseline attempt + sandbox evidence → `01-baseline.md`,
   `evidence/sandbox-experiments.md`.
3. **[DONE]** Feasibility + conflict statement → `02-feasibility.md`.
4. **[DONE 2026-12-13]** ADR-001 decided: **A — temporary isolated bridge**
   (recorded in `07-decisions.md`). ADR-005 decided: **C# = explicit v1 scope
   limitation**. Remaining ADR-002/003/004/006/007 are phase-gated — record
   each when its phase approaches; never guess.
5. **[DONE 2026-12-13]** Plan docs committed (`69b969c`, `dd12707`) and merged
   to `master` via **PR #1** — roadmap/decisions/status recorded in-repo.
6. **[DONE 2026-12-13 — Phase 0.3 Rust gates]** On commit `e8b4cb8`/PR #2:
   `cargo fmt` ✅, `cargo clippy -D warnings` ✅, `cargo test` ✅ ubuntu +
   macos + windows, `prek` static checks ✅. Cargo workspace + rust CI
   validated. **Row 51 stays `in-progress` until the SCons matrix is green on
   master** (0.3 exit criteria: "SCons CI unchanged and green"). Commit
   `Cargo.lock` once cargo runs locally (generated in CI, not yet committed).
   Row 3 stays `in-progress` (differential goldens pending 0.2 numbers).
7. **[RESOLVED]** Actions on fork: pushing the new workflow file auto-enabled
   GitHub Actions (workflows 0 → 9, runs executing) — no user click needed.
   Note: job **logs are unreachable from the sandbox** (blob/results-receiver
   hosts blocked); Rust jobs emit failures as `::error::` annotations readable
   via `api.github.com` — keep this pattern for any new CI step that must be
   debugged from the sandbox.
8. **[DONE 2026-12-13 — Phase 0.2]** Baseline **measured and recorded** in
   `01-baseline.md` §4 with run/job citations: startup mean 0.484 s
   (stdev 0.049, n=5) + cross-run sample 0.426 s, max RSS ≈229,972 KiB,
   stripped sizes (editor 168,567,000 B / templates 102.5/98.8/52.0 MB),
   cold-cache build+test wall times for all 20 matrix jobs (run
   `49081984410` 20/20 ✅). Measurement steps live in `linux_builds.yml`
   (validated on PR #3, re-run on master). Remaining §4.3 benchmarks (FPS/
   physics/memory) need **0.5 bench harness** — next.
9. **[DONE — Phase 0.4]** Toolchain bootstrap resolved as **CI-authoritative**
   (sandbox cannot host Rust/crates.io — documented in `08-ci-and-resources.md`
   + `evidence/`; `cargo build/test` works in GitHub Actions on 3 OSes).
   No further action; revisit only if sandbox hosts ever change.
10. **[DONE 2026-12-13 — Phase 0.5]** Bench harness delivered (adapted from
    the `crates/bench/` sketch to idiomatic **colocated `crates/*/benches/`**:
    one workspace command `cargo bench`, same exit criteria): criterion
    **0.7.0** benches for Vector2 (10 functions), `cargo bench --no-run`
    compile gate on every Rust CI run, and a `rust-bench-run` job on master
    pushes that restores the cached criterion baseline, runs benches, and
    emits `time:`/`change:` lines as `::notice::` annotations (the per-crate
    variance report). **ADR-007 decided** (tolerance bands in `07-decisions.md`).
11. **[Phase 1.1 remainder — delivered, in this PR]** Full vector set ported:
    `Vector3`/`Vector3i`/`Vector4`/`Vector4i` (crate split into
    `vector2.rs`/`vector3.rs`/`vector4.rs` modules, ~60 tests total).
    Deferred pending source audit (listed in matrix row 3, not faked):
    `is_*_approx`, `Vector3::slerp`/`cubic_interpolate`/`outer`/octahedral,
    `project`/`refract`. Next per `03-roadmap.md`: **Phase 1.2** (math
    utilities: `Math::*` → `crates/core-math` free functions), then 1.3
    strings, 1.4 containers, Phase 2 (variant core)…
    **Workflow note (2026-12-13):** per user directive, ALL remaining
    roadmap work lands in this single PR (opened from
    `arena/8eeac7dd-hotdot`); it stays **open and unmerged** until every
    phase is complete — CI green validates each increment.
12. **[Phase 1.1 geometry — delivered, in this PR]** `Rect2`/`Rect2i`,
    `AABB`, `Plane` (`rect.rs`, `aabb.rs`, `plane.rs`): raw `intersects`
    (+ `AABB.intersects_inclusive`), Rect2 half-open vs AABB closed
    `has_point`, plane equation `n·x = d`, `CMP_EPSILON` segment/ray
    tests, value-semantics mirrors of Godot's mutating APIs (no
    `AABB::EMPTY`/`Rect2::ZERO` constants — verified absent upstream).
    Deferred pending differential validation: exact negative-size edge
    behavior, segment/plane boundary cases.
    Next: **Phase 1.1 transforms** (`Transform2D`/`Quaternion`/`Basis`/
    `Transform3D`/`Projection`/`Color`), then Phase 1.2 math utils.
13. **[Phase 1.1 transforms (part 1) + 1.2 start — delivered, in this
    PR]** `Transform2D` full source-faithful port (columns layout,
    rotation-only `inverse()` per upstream FIXME, affine inverse,
    scale/skew, xform incl. Rect2, composition, `interpolate_with`),
    `math.rs` Phase 1.2 core (`lerp`, `lerp_angle`, `angle_difference`
    with the exact upstream `fmod(2d,TAU)-d` formula, `inverse_lerp`,
    `remap`, `cubic_interpolate`, `smoothstep`, deg/rad, `snapped`,
    `wrapf`/`wrapi`, `posmod`, `is_equal_approx`/`is_same`/`is_finite`/
    `is_zero_approx`), vectors gained the source-audited `is_*` family,
    `angle`/`rotated`/`from_angle`, `slerp`, `cubic_interpolate`, and
    Godot's non-finite normalize guard. Fixed en route: `invert()`
    transpose component order (caught by round-trip test).
14. **[Phase 1.1 transforms (part 2) — delivered, in this PR]**
    `Quaternion` (axis-angle, shortest-arc, YXZ euler, slerp/slerpni,
    log/exp, `get_nearest_log`, spherical cubic ± in-time, Hamilton
    product, Rodrigues xform), `Basis` (transposed row storage, all six
    Euler orders with upstream truncation epsilon, Gram-Schmidt, Jacobi
    `diagonalize`, quaternion conversion, scale decomposition,
    `rotate_sh`, `looking_at`, FLIP_*), `Transform3D` (affine vs
    transpose inverse, AABB/Plane xform incl. fast variants,
    `inverse_xform`, `interpolate_with`), plus `Vector3::
    get_any_perpendicular`/`is_normalized`/`inverse`, `AABB::expand_to`,
    `EulerOrder`, clamped `asin`/`acos`, `signf`,
    `cubic_interpolate_in_time`, `UNIT_EPSILON`/`CMP_EPSILON2`/`SQRT12`.
    Next: `Projection` + `Color`, then rest of 1.2 (`Math::*`
    trig/rounding), 1.3 strings.
15. **[Phase 1.1 complete + 1.2 chunk — delivered, in this PR]**
    `Projection` (full `projection.h/.cpp`: set/create perspective,
    HMD, orthogonal, frustum, depth correction, light bias/atlas,
    Mesa `util_invert_mat4x4`, frustum plane extraction + endpoints,
    jitter, fit-AABB, `Transform3D` conversion, stereo
    `create_combined_projection`), `Color` (full `color.h/.cpp`
    minus String-tied APIs: packed 32/64-bit, hex/hex64, RGBE9995,
    HSV, OK-HSL/OK-HSV via vendored `ok_color.h`, sRGB transfer,
    blend, luminance, 8-bit accessors), `Vector3::slerp`/`outer`
    (unblocked by `Basis`), `Plane::intersect_3`/`get_center`,
    `Math::{round, floor, ceil, fmod, pow}`.
    Next: rest of 1.2 (`Math::*` trig/rounding/`lerp` family),
    1.3 strings, then Phase 2.

## Never do (standing constraints)

- No product-code edits before ADR-001 decided (plan-first phase).
- No work on `master`; focused branches → PRs only.
- No stubs/TODOs in slices; no untested-result claims; no silent scope cuts.
- No C++ FFI in the final engine; no Godot C++ code in any Rust crate.
- Update `04-port-matrix.md` + `07-decisions.md` + this file every PR.

## State snapshot (2026-12-13, resume #3 — D3 green)

- Branch `arena/8eeac7dd-hotdot`; **D3 delivered**: `color.rs`, `ok_color.rs`,
  `projection.rs`, math `round/floor/ceil/fmod/pow`, `Plane::get_center`/
  `intersect_3`, `Vector3::slerp`/`outer`, `Vector4::IndexMut` — CI full green
  at `2182e11` (run `49115504955`: fmt/clippy/bench/test×3 all success, 134
  core-math tests). Root causes fixed with regression tests: get_z_far f32
  catastrophic cancellation (tolerance-based asserts, C++ real_t=f32 parity),
  far-plane normalize amplification (~0.2 at z_far=400), is_same-identity
  expectation, OK-HSV vs HSV value-space mixup, slerp insertion-anchor slip.
- PR #6 umbrella open (D1/D2/D3 in; **no merge without user go-ahead**).
- Next: Phase 1.2 remainder (MathFunc/noise/geometry2d/geometry3d/
  BVH/ConvexHull/triangulate) → 1.3 → … → 11; AStar landed.

## State snapshot (2026-12-13, resume #2)

- Branch `arena/be955f51-hotdot`; base `fd810ca` (master = PRs #1–#4 merged).
  Plan docs, Phase 0.3 workspace+Rust CI, Phase 0.2 measurement steps, and
  measured baseline numbers are all on master.
- **Phases 0.1–0.5 complete** (0.5 delivered this turn: criterion benches +
  CI gates + ADR-007 decided). **Phase 1 next** (1.1 remainder → 1.2 → 1.3 →
  1.4 → Phase 2…), one PR per milestone, CI-validated.
- Master CI: full matrix green run `49081984410` (20/20 ✅); measurement run
  `49089364212` (19/20 — Android Editor flake, tracked).
- Matrix: 50 `not-started`, 2 `in-progress` (rows 3, 51), 0 `validated`.
- Decisions: ADR-001=A (bridge), ADR-005=C# v1 limitation, ADR-007=tolerance
  bands (decided), ADR-008/009 decided; ADR-002/003/004/006 phase-gated.
- Sandbox: cannot build C++ or Rust; CI is the authority; job logs blocked —
  annotations + job-API timings are the data/debug channel (01-baseline §4.4).

## State snapshot (2026-12-13, resume #3 — Phase 1.2 AStar)

- Branch `arena/8eeac7dd-hotdot` (PR #6 umbrella open, no-merge rule
  stands); D4b fully green on run `49137312915` (fmt/clippy/tests×3/bench
  gate all ✅ at `13870a4`).
- **AStar3D/AStar2D delivered** (`76f5582`): full port of
  `core/math/a_star.h/.cpp` @ `f2547cf` — exact `SortArray` heap
  semantics, segment direction merge incl. upstream quirks (unidi
  disconnect keeps reverse direction; `are_points_connected(_, _, true)`
  = any-direction), partial-path fallback, `Geometry3D` segment
  projection inlined, 10 regression tests (guards, direction upgrades,
  remove cleanup, weighted detour, disabled/partial paths, closest
  point/segment, capacity/clear, 2D delegation). GDVIRTUAL/_bind_methods
  deferred with bindings (module docs); fixed-seed hasher for
  deterministic iteration — equal-cost tie order may differ from C++
  AHashMap (flagged for differential validation).
- Local branch had been reset to base by an external process; recovered
  by re-basing the AStar commit onto remote tip `13870a4` (worktree
  diff verified = only `a_star.rs` + 2 `lib.rs` lines).
- Next: AStar CI verdict → Phase 1.2 remainder → basis body
  verification (get_euler/set_euler, get_quaternion, rotate_sh,
  diagonalize, rotref, get_axis_angle/set_*) → 1.3 → … → 11.

## State snapshot (2026-12-14, resume #4 — AStar + Geometry3D green)

- AStar full CI green at `4c8721a` (run `49218538522`: fmt, clippy,
  tests×3, bench gate all ✅) after iterating E0599 push_back, E0502
  borrow, rustfmt chain/signature joins, clippy ptr-arg/for-kv-map/
  excessive-precision.
- **Geometry3D delivered** (`5013e7f`): closest-points Eberly pair,
  ray/segment vs triangle/sphere/cylinder/convex, capped/uncapped
  closest point, point_in_projected_triangle, barycentrics,
  triangle-sphere contacts, clip_polygon; `CMP_POINT_IN_PLANE_EPSILON`
  single-sourced in math.rs; a_star deduped onto the shared helper.
- Basis audit COMPLETE: get_euler/set_euler (all 6 orders),
  get_quaternion, rotate_sh (const precision now mirrors upstream C++
  evaluation exactly), diagonalize, rotref, get_axis_angle/set_*,
  rotate_to_align, get_rotation_axis_angle(_local), lerp/slerp,
  from_* ctors — all verified line-by-line vs `basis.cpp`/`basis.h`
  @f2547cf.
- Upstream sources downloaded for reuse: /tmp local copies of
  basis.{h,cpp}, geometry_3d.{h,cpp}, math_funcs.h (re-fetchable via
  `gh api .../contents/<path>?ref=f2547cf --jq .content | base64 -d`).
- Remaining Phase 1.2: MathFunc remainder, noise (modules/noise),
  geometry2d (triangulate/offset/boolean — clipper2 blocked: no
  crates.io access), BVH, ConvexHull/quick_hull, delaunay, Face3.

## MathFuncs gap closure (2026-12-14, a841574, CI green)

Ported from `math_funcs.h` @f2547cf: cubic_interpolate_angle(_in_time),
move_toward, rotate_toward, pingpong, fract, db_to_linear/linear_to_db
(f32-shortest constants — note `8.685889`, not the f64 digits),
division/modulo_no_overflow, division_round_up (i64), snap_scalar(_separation),
fast_ftoi (round-half-even), sin/cos/tan/atan/exp/log/sqrt/abs + hyperbolics,
ease/step_decimals/range_step_decimals/larger_prime (from .cpp), modf
(out-param), half-float (halfbits_to_floatbits/half_to_float/make_half_float),
i32/u32/u64 integer overloads (incl. division_round_up u32/u64 via
overflow-safe `div_ceil`), sinc/sincn/atan2/log1p/log2/is_nan/is_inf, and the
RNG family (seed/randomize/rand/randd/randf/randfn/rand_from_seed via
RandomPCG). Still deferred: `halfptr_to_float` pointer variant (subsumed by
the by-value form) and String-formatting APIs.

## Round R2 snapshot (2026-12-14 ~09:20 UTC, d2b06cf pending macos)

- RandomPCG + Math::rand family + ease/step_decimals/larger_prime
  landed (Python-reference pcg32 vectors: seed42 first5 =
  [492690617, 1919685028, 3561993920, 683038915, 1183706632]).
- Face3 (7 tests) + RandomNumberGenerator (2 tests) + ClockDirection.
- Test count now 193 (192 passed + RNG reseed fix in d2b06cf).
- Deferred: modf (out-param), half-float conversions, i32/u32/u64
  integer overloads, Face3 operator String + intersects_aabb2
  fast-path, GDCLASS/bindings everywhere.
- Known trap re-confirmed: local branch was externally reset mid-session
  (recovered via fetch + reset --hard origin + file restore).

## Round R3 snapshot (2026-12-14 ~11:00 UTC)

- modf + half-float + integer overloads + trig gaps (sinc/sincn/atan2/
  log1p/log2/is_nan/is_inf) landed; 194 tests green on `49256218645`
  (fmt/clippy/bench/ubuntu/windows success, macOS capacity-cancelled).
- **Geometry2D** ported clipper-independent set (16 fns, 8 tests):
  closest-point/distance segment variants, point-in-triangle, line/segment
  intersection, circle/rect intersect, polygon winding + ray-cast
  containment, segment-vs-polygon, vec2_cross, convex_hull (closing-point
  contract), bresenham_line. Clipper2 ops deferred (no crate on this
  network); `triangulate_polygon`/`triangulate_delaunay` await
  `Triangulate`/`Delaunay2D` sources.
- **TransformInterpolator** ported (Method enum, find_method,
  interpolate transform_2d/3d/basis ± via_method, checksum; 6 tests).
- **Delaunay2D + Triangulate** ported (Bowyer–Watson with super-triangle,
  ear-clipping with relaxed retry) and wired into `Geometry2D::
  triangulate_polygon` / `triangulate_delaunay` — the triangulation
  deferral from the R2 matrix is cleared; snip counter is signed i32
  (upstream int semantics; usize underflow + absurd_extreme_comparisons
  caught in CI).
- GHA static-check root causes identified and fixed: codespell hits on
  changed `.rs` files (neighbors/behavior/rasterization) and a trailing
  blank line at EOF in this file (caught by `file_format.py`); same-SHA
  pass/failure pairs also show runner-side flakiness in prek setup.
- Round-3 test count: **218** (verified by `git grep` at every step:
  194 @ `24e9c6f` → +3 math gaps → +8 geometry2d → +6 interpolator →
  +7 delaunay/triangulate; the epsilon regression *extended* an
  existing geometry2d test rather than adding a fn — an earlier "219"
  note here mis-derived it). CI-verified through run `49281734120` @
  `d37a74b`: fmt, clippy, tests ×3 OS, bench gate all success; 🔗 GHA
  static checks success since `26c98b1`.
- Round-4 (geometry3d build_*): test count **220** @ `b4c1ef3`
  (`build_planes_families` + `compute_convex_mesh_points_box`),
  run `49291097410` all jobs success (fmt, clippy, tests ×3 OS, bench
  gate). Two CI fix cycles en route: clippy `needless_range_loop` in
  the rejection loop (enumerate) and `identity-op` on `2 * 1` in test
  literals, plus a wrong capsule-plane literal (8 → 12) caught by the
  ubuntu/windows test jobs.

## Round R5-R7 snapshot (2026-12-14, ~14:30-17:15 UTC)

- **R5 — QuickHull + MeshData**: `MeshData`/`MeshFace`/`MeshEdge`,
  `optimize_vertices` (compact first-seen remap), `build_convex_mesh`
  (half-space clipping; audit fix: edge `face_a`/`face_b` carry real
  face ids — the C++ stores local vertex-slot indices), and
  `QuickHull::build` (full incremental hull; `Vec` partition replaces
  `List` semantics, `BTreeMap` for deterministic edge order, `Error`
  → `Option`). 226 tests, run `49313536978` @ `f01164f` all jobs
  success.
- **R6 — Delaunay3D**: `Delaunay3D::tetrahedralize`
  (Bowyer–Watson + 16³ acceleration grid; R128 → `f64` documented —
  16-bit input quantization + 1e-10 slack sit far inside f64) and
  `Geometry3D::tetrahedralize_delaunay` (flat index quadruples).
  229 tests, run `49319482046` @ `20edde1` all jobs success.
- **R7 — wrap_geometry + SDF/EDF**: `wrap_geometry` (`_plot_face`
  octree, `_mark_outside` breadcrumb flood with packed step/prev
  bits, `_build_faces`), `generate_edf` (Felzenszwalb 1D `edt`,
  signed site difference — usize underflow caught by the test),
  `generate_sdf8`. geometry_3d.h now fully ported except deprecated
  pointer overloads. 232 tests; run `49341618671` @ `7300193`:
  fmt/clippy/tests ubuntu+windows/bench success, macOS
  capacity-cancelled (rerun API unavailable — next push retriggers).
- Root causes fixed this session: rustfmt brace/use ordering
  (`build_convex_mesh` placement, lowercase-before-`CMP_*`),
  `is_zero_approx` free-fn for f32, dead-code cascade from a missing
  `wrap_geometry` re-export, `too_many_arguments`/`needless_late_init`
  in the wrap helpers, `identity-op`/`unnecessary_cast` in tests.

## Round R9 snapshot (2026-12-15, ~05:25-06:20 UTC)

- **CodeRabbit review triage (14 majors)** against godot@f2547cf —
  13 fixed with regression tests, 1 rejected, 1 doc-corrected
  (full table in PR comment `#issuecomment-7725033675`):
  - a_star free-id cache advance; AABB::quantize `+unit`/`-position`
    semantics; Basis::scale row-scalar; delaunay_2d super-triangle
    scale ladder (16/1024/65536); face3 on-plane split guard;
    build_convex_mesh seed-quad growth + proven-redundancy clip filter
    + weld 1e-5; Projection::get_fovy atan; quick_hull NaN-safe span
    checks + simple-ring splice validation; Math::randf/randd globals
    one-draw/UINT32_MAX.
  - Rejected: basis Jacobi denominator (already `rows[j][j]-rows[i][i]`,
    basis.cpp:194). Doc-corrected: `find_method` second-wins matches
    upstream `_test_basis` order.
- CI fallout fixed over 3 pushes (get_fovy missing tan, test
  expectations, clippy neg-cmp + excessive-precision, fmt joins).
- **`92c337d` run `49476791278`: ALL GREEN — fmt, clippy, tests
  ubuntu+windows+macOS (252), bench gate.** Test count 240 → 252.
- Deferred (documented, heavy): BVH port (1.2 remainder), clipper2
  (no crate on network), MathFunc String APIs (standing String-defer
  convention).

## Round R10 snapshot (2026-12-15, ~06:48-08:40 UTC — BVH green)

- **BVH delivered and CI-green** (`3e930e6` root fix, `8374880` final;
  run `49517216628` fmt/clippy/tests×3/bench-gate all ✅, GHA
  `49517216176` success): ~3200-line `bvh.rs` — BvhAbb/BvhTree/
  BvhManager (NUM_TREES/MAX_ITEMS/PAIRS const-generics), cull (aabb/
  point/segment/convex), pairing callbacks, splits, refit/balance,
  integrity checks + **17 tests**. Test count 252 → **269**.
- Root causes fixed en route (annotation-line diagnostics technique:
  TEMP panic! at distinct lines encodes info CI annotations carry):
  (1) 35 port fixes pre-push; (2) `node_add_item` dropped upstream
  `ref.item_id = leaf.request_item()` — stale/sentinel slot ids made
  removes cull the wrong entry (6-test failure); (3) `many_moves` test
  bugs: cull box too small for x-span0..89, spot-check expected raw
  position but `item_move` stores pairing-expanded bounds
  (BVH_EXPAND_LEAF_AABBS — position minus 0.1 with 0 pairs).
- fmt/clippy rounds: dead `node_add_child`, needless-bool/range-loop,
  type-complexity alias, ptr-arg slices, while-let pairs loop,
  `BvhHandle::INVALID` → `invalid()`, dummy reserve slot0 assert.
- clipper2: crates.io still unreachable (re-verified this round) —
  remains blocked with evidence; MathFunc String APIs stay deferred
  per standing String-defer convention.
- Next: Phase 1.3 strings → 1.4 containers → Phase 2 … → 11.

## Round R8 snapshot (2026-12-14, ~20:30 UTC)

- **R8 — FastNoiseLite F5 (3.41/3.64)**: `crates/core-math/src/
  fastnoise_lite.rs` (4843 lines) — `FastNoiseLiteEngine` (all noise/
  fractal/cellular/domain-warp paths, i32 wrapping, FastFloor, exact
  enum discriminants), `FastNoiseLite` wrapper (two engines, offset
  Vector3, faithful upstream 1d double-offset quirk), `trait Noise`
  with upstream `noise.h` signatures, `Noise` re-export (10 names).
- 1628 float literals shortened to f32-shortest round-trip (clippy
  `excessive-precision`), 4 tables re-verified f32-identical after the
  rewrite. 8 tests — 2 ported structural upstream cases with their
  setups (cellular freq-1.0 + TYPE_SIMPLEX warp).
- CI: **240 tests green on ubuntu/windows/macos @ `3a6590e`; clippy +
  fmt + bench SUCCESS @ `9d94810`**. Five annotation-driven fmt rounds:
  GRADIENTS_3D indent-based fill, break-after-`=` vec bindings,
  fn_call_width 60 (lx0x/lx1x), chain width 60 (samples_2d),
  assert! single-arg vs assert_eq! multi-arg shapes. Temporary
  fmt-dump workflow added (posted full diff to PR — annotations were
  empty) and removed after green.
- Deferred, documented in-file: Image texture APIs, GDVIRTUAL/bindings,
  f64 mode.

## Round R11 snapshot (2026-12-15, ~13:10-14:00 UTC — Phase 1.3 done, 1.4 started)

- **Phase 1.3 strings COMPLETE, CI green ×2** (`83bf8cf` run
  `49543173602` successors + `356afac` Rust Builds/GHA success):
  - `core-string` GString + 55-test golden suite (`d32bb88`,
    `38bc51d`, `83bf8cf` incl. CI clippy `needless_range_loop`
    fix at `string_ops.rs:1222` — CI annotations remain the
    clippy oracle vs local 1.99).
  - **StringName** (`string_name.rs`): global-intern Arc entries,
    pointer-equality semantics, djb2 hash, `%` unique-name,
    AlphCompare.
  - **NodePath** (`node_path.rs`): full parse/concat/slice/
    simplify/rel_path_to/get_as_property_path/hash surface,
    OnceLock caches (clippy `arc_with_non_send_sync` fix),
    golden port of `test_node_path.cpp` (4 cases, incl. 18-row
    slice table).
  - **translation.rs**: ETR/ETRN/RTR/RTRN/TTRC/TPL/PNAME/GNAME
    identity hooks (no TranslationServer; documented).
  - New tests: 13 node-path/StringName + 1 translation = 69
    core-string tests; workspace 269+69 green locally.
  - `pub fn match` → `r#match` keyword fixes (`38bc51d`).
- **CodeRabbit re-review requested** on PR #6
  (comment `7736429042`) covering the string crate.
- **Phase 1.4 containers STARTED** (`42ba388`):
  - New workspace member `crates/core-templates`.
  - **RID** — golden `test_rid.cpp` (5 cases; RID_Owner thread
    case deferred with the allocator).
  - **Vector\<T\>** — Vec-backed port of `vector.h` (i64 index
    surface, silent set/remove, crash-on-OOB get, exact
    find/rfind/slice/bisect arithmetic); golden
    `test_vector.cpp` 21 cases (byte-array cases deferred —
    needs byte-view trait; Cyclic Reference N/A without CoW;
    sort_custom uses ASCII no-case comparator — upstream
    NaturalNoCaseComparator deferred with string extras).
  - Decisions recorded in crate docs: CowData → `Vec` value
    semantics; **Array/Dictionary move to Phase 2** (Variant-
    backed — `Vector<Variant>`/ordered Variant map; not faked);
    `sort` is stable (upstream quicksort unstable — stronger
    guarantee, documented); ResourceUID singleton/cache-I/O
    deferred (pure id text encoding to follow this phase).
- Next: Phase 1.4 List (`list.h` + `test_list.cpp` golden) →
  HashMap (`hash_map.h` + `test_hash_map.cpp`) → ResourceUID
  text encoding → matrix row 5 update → Phase 2.

## Round R12 snapshot (2026-12-15, ~14:15-15:45 UTC — CodeRabbit batch, CI incident)

- **All 14 CodeRabbit majors from PR #6 review resolved** (replies
  posted on every thread), in 4 commits:
  - `72632e0` bvh child-id `u32` (regression inserts 33k items with
    MAX_ITEMS=1 → ids past 65535), tree_id read for non-pairing
    managers, pair-discovery full-tree cull + bidirectional
    `are_item_trees_compatible` gate, move-in-place pairing +
    conservative neighbor probe; fastnoise `a9` mask (pinned-header
    golden: masked 0.086518243 vs buggy 0.0836393461, g++-verified,
    test fails when reverted); sdf8 i64-widening.
  - `99cfb5b` stereo near = positive camera-frame distance
    (`z_near.max(0.01)` — fixes an upstream-Godot bug, documented);
    apex-relative frustum bounds (second upstream bug; review's
    origin.x=-100 → NDC -2.17 scenario is the regression).
  - `3d0c959` StringName entry reclamation on last-drop (ptr-checked),
    empty-delimiter `split_*_mk` filter, `to_int_slice` u64 magnitude
    bound (exact MIN/MAX edges), wildcard match two-row DP (kills the
    combinatorial recursion).
  - `197c0e3` delaunay dedup last-occurrence index map (O(n²) → O(n),
    `==` semantics preserved incl. -0.0/NaN); convex-mesh corner snap
    to exact 3-plane intersection (rotated box: **24 → 8 vertices**,
    12 edges, two faces per edge — weld threshold untouched).
- **CI incident + fix (`c62286d`)**: the local-only criterion strip
  (Cargo.toml) leaked into `72632e0` — it removed the criterion
  dev-deps and both `[[bench]]` targets, silently gutting the benches
  job (nothing to `cargo bench --no-run`, so benchcmp vs the frozen
  `7ca3711` baseline compared nothing) and leaving a trailing blank
  line that failed the `file-format` prek hook on every push.
  Restored byte-identical to `7ca3711`.
- **New local CI oracle**: `PYTHONPATH=/tmp/prekpkg python3 -m
  prek run --from-ref <ref>` reproduces the runner's static checks
  exactly (same hooks, pyproject codespell config, changed-file
  lists) — used it to root-cause the failure when job logs were
  unreachable.
- Tests: workspace **378 green** (core-math 280, core-string 72,
  core-templates 26); core-string/templates clippy `-D warnings` 0;
  core-math keeps only the 13 pre-existing local-only lints (CI is
  the clippy oracle per R6 convention).
- Next: Phase 1.4 **List** (`list.h` + `test_list.cpp` golden) →
  **HashMap** (`hash_map.h` + `test_hash_map.cpp`) → CI/CD upgrade
  pass → ResourceUID text encoding → Phase 2.

## Round R13 snapshot (2026-12-15, ~16:00-17:15 UTC — Phase 1.4 containers + CI upgrades)

- **`List<T>` landed (`64136da`)** — full `list.h` port: element
  handles are `(list-id, slot)` over a tombstoned arena (upstream
  pointer-stability), foreign-list checks preserved (insert panics =
  CRASH_COND, erase/swap/move fail soft = ERR_FAIL), dead-handle
  access panics instead of UB, reverse swaps values (upstream
  semantics), stable sort. Golden `test_list.cpp` → **30 tests**
  (Variant/Color case uses `&str` values — Variant is Phase 2;
  `transfer_to_back` deferred with the allocator).
- **`HashMap<K, V>` landed (`dca0c65`)** — full `hash_map.h` port:
  insertion-order iteration (Vec entries + HashMap lookup), overwrite
  keeps position, erase preserves relative order, sort/sort_by
  reorders iteration, element handles are key identities.
  `K: Clone` mirrors C++ copy semantics and keeps `Borrow<Q>` lookups
  (`&str` into `String` keys). `operator[]` = `Index` (panic on
  missing) + `IndexMut` (default-insert). Golden `test_hash_map.cpp`
  → **12 tests**. Deviations documented: erase O(n) order-preserving
  shift vs upstream O(1); custom Hasher/Comparator deferred.
  core-templates now **68 tests** (was 26).
- **CI/CD upgrades (`90a1356`)**:
  1. `cargo doc --workspace` job with `RUSTDOCFLAGS=-D warnings`
     (rustdoc catches what fmt/clippy/test cannot: broken intra-doc
     links — it immediately found 3 real ones: `Index`/`IndexMut`
     links in hash_map.rs, private `BVH_INVALID` link in bvh.rs).
  2. Failure-log artifacts: fmt/clippy/test jobs tee full output to
     `failure-*.log` and upload via `actions/upload-artifact` on
     failure — the first machine-fetchable copy of CI failures (job
     logs live on blob storage this sandbox cannot reach; annotations
     stay the quick-look channel).
- Workspace: **420 tests green** locally (core-math 280,
  core-string 72, core-templates 68); local prek oracle
  (`prek run --from-ref`) passes; fmt + clippy (CI oracle) clean.
- Next: ResourceUID text encoding → matrix row 5 update → Phase 2
  (Variant) → further audit rounds until the goal time.

## Round R14 snapshot (2026-12-16 — Phase 2 Variant: slices 1–2)

- **Slice 1 (`8fe4e71`, `da387eb`)**: `core-variant` crate — 39-payload
  `Variant` with `Type` ids mirroring `variant.h`, constructors /
  `get_type` / type names, semantic `==` per `hash_compare` (NaN==NaN,
  type-checked — deliberately *not* evaluate-equality), `is_zero`
  (per-type default), Rc-shared `Array`/`Dictionary` containers, and
  `List::get` Godot-shaped `i64` + `CRASH_BAD_INDEX` parity; 7 tests.
  (Matrix rows 1 and 4 were stale at `da387eb` — corrected here.)
- **Slice 2 (this PR)**: `evaluate` operator table ported from
  `variant_op.cpp` / `variant_op.h` @ `f2547cf` — all 25 operators
  with the upstream **validity domain**: unregistered operand pairs
  return `(Nil, valid=false)` exactly like a null evaluator slot
  (e.g. `"a" == Vector2()` is invalid, not `false`; `OP_EQUAL` ≠
  `PartialEq`: `1 == 1.0` is true through the registered int/float
  evaluator). Upstream failure messages pinned by tests
  (`Division by zero error`, `Modulo by zero error`, shift DEBUG
  guard message), `division_no_overflow` / `modulo_no_overflow`
  (incl. `MIN / -1` wrapping), lexicographic vector/array ordering
  (nested Array elements use type-id-first `Variant::operator<`),
  truthiness logic set `{nil,bool,int,float,object}` with `(nil,nil)`
  registered for `OP_OR` only, String/StringName cross-equality and
  find-based `in`, packed/array/dict `in` with the exact upstream
  operand pairs. Documented deviations: shift guard applied
  unconditionally (upstream is DEBUG-only), pow float→int saturating
  cast where C++ is UB, int64 payload narrowing to 0 reported as
  division-by-zero (UB upstream). Deferred, not faked: `OP_MODULE`
  string sprintf, transform XForm products, `in Object` property
  checks. 13 new tests (one caught a real bug: `Array::clone`
  shares the `Rc`, so `+` must build a fresh buffer).
- Gates: workspace **450 tests green**; clippy `-D warnings` 0 for
  all crates except core-math's 13 pre-existing local-only lints
  (CI remains the clippy oracle per R6); `cargo fmt --check` +
  rustdoc `-D warnings` + file-format + codespell + 100-col clean.
- **Sandbox toolchain note**: `static.rust-lang.org` /
  `rustup` / Debian mirrors are unreachable from this sandbox —
  rustc/cargo/rustfmt/clippy **1.99.0** (single commit, official
  dist components) installed from the npm `@toolchain-bin/*`
  mirror at `/home/user/rust-1.99.0`; CI stable (1.100.x) stays
  the lint oracle.
- Next: Array/Dictionary method surface (`array.cpp` /
  `dictionary.cpp`) → conversions (`can_convert`/`VariantCaster`)
  → `hash()` → parser → further audit rounds until goal time.

## Round R15 snapshot (2026-12-16 — Phase 2 Variant: slice 3, Array/Dictionary method surface)

- **Array** (`array.cpp`/`vector.h`/`cowdata.h` @ `f2547cf`):
  `recursive_equal`, `PartialOrd` (`operator<`: elementwise
  type-id-first, then length; never `None` so upstream's NaN
  `<=`/`>=` both-hold behavior reproduces), `assign`/`append_array`
  (source snapshotted — self-append doubles like `CowData::append`),
  `resize`/`reserve`/`insert` (negative-from-end positions,
  `Error::InvalidParameter` leaves state untouched)/`fill`/`erase`
  (first plain-`==` match — `Vector::find` semantics, deliberately
  *not* string-like)/`remove_at`, string-like `find`/`rfind`/
  `count`/`has` (`StringLikeVariantComparator`, String↔StringName
  value interop), `front`/`back`/`pop_back`/`pop_front`/`pop_at`
  (negative positions, `Nil` on empty/OOB), `min`/`max`
  (registered `OP_LESS`/`OP_GREATER`, invalid pair → `Nil`),
  `sort`/`bsearch` (`_ArrayVariantSort` = registered-less, invalid →
  "not before"), `reverse`, `duplicate` (fresh buffer; deep rebuilds
  nested containers), `slice` (clamped bounds + step, error paths →
  empty), `shuffle`/`pick_random` (global `Math::rand`).
- **Dictionary** (`dictionary.cpp`): key lookups switched to
  string-like equality (upstream keys its hash map with
  `StringLikeVariantComparator` — String and StringName keys are
  interchangeable; this also fixes `OP_IN`-on-dictionary parity),
  `get_valid`/`get(key, default)`/`get_or_add`, `has_all`,
  `find_key`, `sort` (registered-`OP_LESS` on keys), `merge`/
  `merged`, `keys`/`values`/`get_key_at_index`/
  `get_value_at_index` (insertion order), `duplicate`/`assign`,
  `reserve`; `PartialEq` now matches keys string-like (upstream
  `recursive_equal`).
- `Variant::duplicate(deep)` added for nested-container copies.
- 28 new tests (18 array + 10 dictionary) → core-variant = **48
  green**, workspace **478 green**; clippy/fmt/rustdoc gates clean
  (core-math's 13 local-only lints still excluded per R6).
- **CI note**: `🦀 Rust Builds` (fmt/clippy/test ×3 OS) = green for
  `ce02fd0` (run `49731522565`) on CI's stable 1.100.1; the
  `🔗 GHA` SCons matrix shows macOS/Android flakes on the same
  Rust-only diff (exit 255/capacity notice; Perfetto install
  warning) — infra, not code; rerun on next push.
- Deferred (documented in module docs): Callable methods
  (`find_custom`/`filter`/`map`/`reduce`/`any`/`all`/
  `sort_custom`/`bsearch_custom`), typed containers + `assign`
  conversions, read-only containers, `hash`/`recursive_hash`,
  Resource-backed deep duplication, `variant_call.cpp` surface.
- Next: conversions (`can_convert`/`VariantCaster`) → `hash()` →
  parser → continue audit rounds until goal time.

## Round R16 snapshot (2026-12-16 — Phase 2 Variant: slice 4, type conversions)

- **`can_convert` / `can_convert_strict`** (`variant.cpp` @
  `f2547cf`): identity → anything→`Nil` → `Nil`→`Object`, then the
  per-target whitelists — `String` is the lone blacklist
  (everything except `Object`); strict drops `String` parsing from
  `Bool`/`Int`/`Float` and makes `String` a
  `{NodePath, StringName}` whitelist. Plane/Dictionary/Callable/
  Signal have no conversion entries (pinned by test).
- **`Variant::convert(to)`** performs the gated cast with the
  upstream operator semantics: `_to_int`/`_to_float`
  (`String::to_int`/`to_float` parsing, float→int truncation —
  Rust `as` saturates where C++ is UB, same documented deviation
  as `pow`), `operator bool` = `!is_zero()` (NaN truthy, non-empty
  strings truthy), String↔StringName/NodePath, `Color::hex` for
  `Int`→`Color`, vector int↔float families with upstream
  truncation/padding helpers, Rect2 pairs, the transform cluster
  (`Transform3D`↔`Transform2D` column mapping, Basis↔Quaternion,
  `Transform3D`↔`Projection`), and elementwise `Array`↔packed
  conversions (packed→Array wraps natural `Variant` types;
  Array→packed runs each element through the operator). Unmappable
  pairs → `None` (upstream's silent default + `ERR_FAIL` print).
- Documented deferrals (matrix truthful, value path `None`):
  `String` targets need `stringify`/Display, `PackedStringArray`
  ←`Array` stringifies per element, `Rid`←`Object` needs the
  Object system, `Color`←`String` needs `Color::from_string`.
- 13 new tests → workspace **491 green**; clippy/fmt/rustdoc clean.
- **CI**: `🦀 Rust Builds` green for `ce02fd0` (`49731522565`) and
  `6ab1a7c` (`49735715412`) on CI stable 1.100.1. The `🔗 GHA`
  SCons matrix keeps flaking on macOS runners (exit 255 +
  capacity notice; Android passed on the latest run) for diffs
  that never touch C++ — `gh run rerun` is refused ("workflow
  file may be broken"), so fresh pushes are the only retrigger;
  tracked as an infra blocker for the merge gate.
- Next: `hash()`/`recursive_hash` (murmur3 port) → `stringify`/
  Display → parser → further audit rounds until goal time.

## Round R17 snapshot (2026-12-16 — Phase 2 Variant: slice 5, hash)

- **`hash.rs`** ports the full hash surface from `variant.cpp` +
  `core/templates/hashfuncs.h`/`hashfuncs.cpp` @ `f2547cf`:
  `hash_one_uint64` (Thomas Wang), `hash_murmur3_one_32/_64`,
  `hash_murmur3_one_float/_double` (with upstream's ±0.0 and NaN
  normalization so equal floats hash equally), `hash_fmix32`,
  `hash_murmur3_buffer` (little-endian blocks + tail + length
  mix), and seed `0x7F07C65`.
- **`Variant::hash`/`recursive_hash`** follows each upstream
  chain: scalars, djb2 strings (via `core-string`'s ported
  `String::hash`), per-component murmur chains for the math types
  (vectors/rects/plane/quaternion/basis/transforms/projection/
  color), id mixes for RID/Object, delegated hashes for
  StringName/NodePath, type-id-seeded content chains for
  Array/Dictionary (`recursive_hash`), and the packed-array
  shapes (byte/int → buffer, float → per-element chains, string/
  vector/color packs → seed with no fmix when empty — the
  upstream quirk).
- `MAX_RECURSION_DEPTH` (1024) returns 0 instead of printing, so
  self-referential containers terminate (test pins a cyclic
  array).
- Documented deviations: `Object` hashes its id (upstream: the
  pointer), `Callable`/`Signal` stubs hash their opaque id
  (upstream: object+method / name+object pairs) — both land with
  their phases.
- 7 new tests with golden vectors computed from the upstream
  algorithms → workspace **498 green**; clippy/fmt/rustdoc clean.
- **CI**: `🦀 Rust Builds` green for `ce02fd0`, `6ab1a7c`, and
  `c139c44` (runs `49731522565`/`49735715412`/`49739016605`); the
  `🔗 GHA` SCons matrix keeps flaking on the macOS runner only.
  CodeRabbit review requested for slices 3–4 (no findings yet).
- Next: `stringify`/Display (`operator String`) → parser →
  further audit rounds until goal time.
- **R18** — `Variant::stringify` + `Display` + the String-target convert arms landed (slice 6 of the Variant port): every upstream `operator String` body ported (`f2547cf`); `String::num`/`num_real` carries the documented `log10` risk at exact powers of ten (integral inputs take the `itos` path first); `clean` quoting for string-likes; depth guard 1024 for Array/Dictionary (packed arrays don't bump — upstream); Object/Callable/Signal keep documented id stubs; `Type::String`/`PackedStringArray` convert arms unblocked (`Color`←String / `Rid`←Object remain). Remaining text work: the parser slice.
- **R19** — cyclic-structure `PartialEq` guard (upstream `MAX_RECURSION` = 1024, cap compares equal) to match `hash`'s guard and stop stack overflows on self-referential containers; deep stringify/hash walks may need stack headroom (Rust frames > C++'s; tests spawn 64 MiB threads).
- **R20** — `Variant::parse` (slice 7a) landed: a documented SUBSET of upstream `variant_parser` (scalars/strings/arrays/dicts, Vector/Color/StringName/NodePath constructors, parse↔stringify round-trip pinning the display-vs-grammar asymmetries). Slice 7b remains: the rest of the constructor set, attribute/expression grammar, and cross-checking against `variant_parser.cpp`'s error messages/line-column reporting. Note: benches remain BLOCKED this session (crates.io unreachable → criterion cannot resolve; baseline `7ca3711` config unchanged and ready when the registry is).
- **R21** — CI/CD upgrade: new `🧹 Repo Gates` workflow (`.github/workflows/repo_gates.yml`) runs the three gates that previously existed only in the sandbox pre-commit battery — `misc/scripts/file_format.py` + `git diff` drift check (the script rewrites in place and exits 0, so the diff is the real gate), `codespell==2.4.3` pinned to the sandbox version with the same scope (`*.rs/*.py/*.toml/*.yml` + `docs/rust-port/*.md`, `thirdparty/**` excluded after it proved it would auto-rewrite vendored files), and the 100-column Rust line cap (currently 0 violations repo-wide). Own workflow with path filters so docs/script changes don't spin the Rust matrix; concurrency cancel-in-progress matches `rust_builds.yml`.
- **R26** — Repo Gates grew from three to five gates: `misc/scripts/gitignore_check.sh` (fails when ignored paths exist in the tree — in a fresh CI checkout that means a *tracked* file matching an ignore pattern, which would silently vanish from future clones; negated `!` rules filtered; verified 0 tracked-but-ignored locally) and `misc/scripts/validate_codeowners.py` (keeps `.github/CODEOWNERS` entries valid). Both verified green before wiring; path filters now include `.gitignore`/`**/.gitignore`/`.github/CODEOWNERS` so those edits trigger the gates. Plus `rust-toolchain.toml` pinning CI to rustc 1.99.0 (the release the sandbox battery is verified on — tag `1.99.0` exists upstream), ending local/CI lint drift (the needless_range_loop incident).
- **R27** — Section-header grammar landed in `parse.rs`: `parse_tag` (upstream `_parse_tag`, full mode) parses `[gd_scene load_steps=2 format=3]`-style headers — name with `.part`/`:part` extension while `parsing_tag`, then `id = value` fields whose values reuse the `parse` value grammar (strings, negatives, booleans, constructors) — returning `(Tag, bytes_consumed)` for stream callers; `parse_simple_tag` covers `p_simple_tag` (raw text to first unescaped `]`, backslashes kept verbatim — upstream appends every char, the escape flag only delays termination — then edge-stripped). Upstream error strings carried verbatim (`Unexpected EOF while parsing tag '…'`, `Expected identifier (tag name)`, `Expected '=' after identifier`, `Unexpected EOF while parsing simple tag`) with line/column; 7 tests in `tag_tests.rs`. Remaining deferrals: `attr=` attribute grammar and `ExtResource`/`SubResource` field values (need `ResourceParser`) — pinned by `resource_ref_field_values_remain_deferred`.
- **R28** — `variant_parser.cpp` surface audit (12:52): every construct that does not need the engine or the typed-container runtime is now ported. Checklist vs upstream @`f2547cf`: tokenizer (numbers incl. leading `-`/hex/scientific, strings, `TK_STRING_NAME` `&"…"`, `TK_COLOR` `#hex`, identifiers, all bracket/paren/comma/period/equal tokens) ✓; scalars/arrays/untyped dictionaries + full constructor set (7a/7b) ✓; string escapes incl. UTF-16 surrogate pairing ✓; `_parse_tag` full + `p_simple_tag` (R27) ✓; stream `parse` (whole-input) ✓; `VariantWriter::write`/`to_literal` (slice 8, writer audit 12:12 byte-parity) ✓. Remaining, by cause: **ResourceParser branches** (`Resource(...)`/`ExtResource(...)`/`SubResource(...)` callbacks + no-parser fallback with `uid://`/`ResourceLoader::load` — needs engine, pinned by `resource_ref_field_values_remain_deferred`); **typed `Array[T]`/`Dictionary[K,V]`** (parse exists upstream but the runtime is untyped — R16); **`attr=` grammar** (lives in `resource_format_text.cpp`, not `variant_parser.cpp`); **expression operators** (no upstream counterpart in this file — conservative note).
- **R29** — Error-message parity audit vs `variant_parser.cpp` (13:05): every parse error string was diffed against upstream's `r_err_str` assignments (59 strings). Aligned to verbatim upstream: `Expected 'x'` from the generic delimiter check (tag `[`, dict `:`), `Expected '(' / ')' in constructor` at all six ctor open/three single-arg close sites, `Expected ','` (array separator), `Expected '}' or ','` + `Expected ':'` (dictionary), `Unexpected EOF while parsing array` / `dictionary` (loop-top EOF checks, matching upstream's `is_eof`-before-token order), `Expected value, got '<tk_name>'` for lexable-but-valueless tokens (`]`/`}`/`)`/`,`/`.`/`=`/`:` + `EOF`), `Unexpected character` for unlexable input (upstream `get_token` default — detail-dropping deliberate), `Unexpected identifier '-x'` (quotes not backticks), `Unterminated string`, `Expected number in constructor`, `Expected base64 string, or list of numbers in constructor`. Order-sensitive cases pinned as upstream orders them (missing colon reports the colon before any EOF; separator-after-value reports the separator). Structural/extension messages kept (`unexpected end of input` for top-level `""` — upstream `ERR_FILE_EOF` carries no text; depth guard; UTF-8 strictness). ~15 new exact-message assertions in `parse_tests.rs`. Battery 555/555.
- **R30** — Review-thread audit (13:20): GraphQL `reviewThreads` showed **14 unresolved threads** — 9 with replies/fixes already on record, **5 from Dec-15 with no reply at all**. Fixed three in `891d4df0` (battery 556/556): (a) bvh high-ID regression used `new_manager()`'s `MAX_ITEMS = 32`, which never crosses `u16::MAX` at N=33k — now `BvhManager<u32, 1, 1>` + explicit boundary assert + sorted cull hits `== 0..N`; (b) delaunay duplicate test now pins index 5 kept / index 0 dropped (geometry alone cannot distinguish identical coordinates); (c) projection `z_near.max(0.01)` raised every positive combined near — only nonpositive results are floored now, + `combined_projection_keeps_small_positive_near` regression (CR 4930326694). Replied on the other two: `core-templates` lib docs finding is **stale** (List/HashMap landed `64136da`/`dca0c65`; links resolve under `-D warnings` rustdoc), and the **geometry3d `snap_corner` Major is confirmed open**: the three nearest planes need not be the planes that formed the corner; a proper fix needs the clipper to track active planes per vertex (plus hull validation with a tolerance that separates wrong-snap violations at thin-hull scale from f32 solve noise at 1024 scale — an absolute 2.5e-4 band cannot). **Declared blocking for merge** in the thread reply; not shipping an unvalidated hull patch.
- **R25** — `ParseError` line/column upgrade (slice 7b follow-up): every error now carries 1-based `line` + `column` (character-counted, so UTF-8 text reports editor-visible columns) computed from the byte offset at construction; `Display` renders upstream's `message (line L, column C)` shape; the three direct `ParseError` constructions were routed through `err()` so no site can forget the fields. Tests: `parse_errors_carry_line_and_column` (multi-line, trailing-garbage, UTF-8 column vs byte divergence, Display). Battery 547/547.
- **R24** — CodeRabbit review `6365854114` (06:19 UTC) resolved in `e8cf06ac`: all 7 inline findings fixed with regression tests (list stale-handle generations + payload-drop-on-erase, HashMap entry identity for `remove`, ResourceUid duplicate-id guard + reverse-entry ownership, BVH callback operand order) and the cyclic-equality finding verified as already fixed by R19 (`ad23694b`); 6 architecture findings answered (Dictionary shared-key semantics = upstream parity, bench A/B now measures and reports the actual merge-base/head SHAs, the rest mirror the inline fixes). Replies posted inline + summary comment `7769833917`. Follow-up: watch for CR's re-review of `e8cf06ac` and resolve any new findings before merge.
- **R23** — `Variant::to_literal` (slice 8, `a00d2566`) landed: upstream `VariantWriter::write` port with the `parse∘to_literal` round-trip property pinned across 46 payloads. Writer deferrals tracked here: `p_compat` `inf_neg` spelling, `p_pretty_print` object-property formatting, typed-container literal forms (shares R16), resource `EncodeResourceFunc` (`Resource("uid", "path")`), and upstream-vs-Rust float formatting parity at extreme exponents (grisu2 vs Rust Display — value round-trip holds either way). Audit fixes shipped with it: padded-base64 decode, `Dictionary::sort` total-order comparator, `rtos_fix` NaN spelling. Local clippy now covers all workspace crates (earlier local runs were `-p core-variant` scoped, which is how core-math `needless_range_loop` lints surfaced late); documented allows on upstream-parity numeric loops (`cd786c8a`).
- **R22** — `Variant::parse` slice 7b landed: full numeric constructor set + compat aliases, extended literals (nil/inf/-inf/nan), StringName prefixes, #hex color literals, RID/Signal()/Callable(), all Packed*Array forms (incl. base64 PackedByteArray), upstream fixed-width unicode escapes. Audit fixes vs upstream: Color arity is strict-4 (3-arg was my earlier divergence), unknown escapes keep the raw char (upstream default), int-arg constructors truncate (C++ cast). Still deferred: `attr=` attribute grammar, resource-ref field values (`ExtResource`/`SubResource`), expression operators (landed later: `ParseError.line`/`.column` 1-based with character-counted columns, and UTF-16 surrogate pairing/validation with upstream messages — `parse_errors_carry_line_and_column`, `parses_utf16_surrogate_pairs_and_rejects_unpaired`).
