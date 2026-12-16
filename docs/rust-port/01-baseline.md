# 01 — Reproducible C++ Baseline

> **Rule:** Never claim untested results. Where the sandbox cannot build/run,
> this file says so and defines the CI procedure instead. No numbers are invented.

## 1. Baseline definition (FACT)

- **Commit:** `f2547cf` (Godot 4.9-dev, 2026-12-11).
- **Targets:** `editor`, `template_release`, `template_debug`.
- **Platforms:** linuxbsd (primary), macos, windows, android, ios, visionos, web.
- **Configs:** default, `dev_build=yes`, `precision=double`, sanitizers
  (ASan/UBSan/TSan), `scu_build=yes`, `tests=yes`, `module_mono_enabled=yes`,
  minimal template.

## 2. Sandbox attempt (FACT — evidence in `evidence/sandbox-experiments.md`)

| Check | Result |
|---|---|
| CPUs / RAM / disk | 2 CPUs, 3.8 GiB RAM, 19 GiB free |
| `scons` | **Missing** initially; installed via `pip3 install --break-system-packages scons` → SCons 4.11.1 (allowed host `pypi.org`) |
| `scons platform=list` | **FAILED**: `FileNotFoundError: 'pkg-config'` from `platform/linuxbsd/detect.py:22` |
| `pkg-config` | **Missing** (`which pkg-config` empty) |
| System headers | **Missing**: `/usr/include/X11/Xlib.h`, `/usr/include/GL/gl.h` absent; `pkg-config --exists x11/gl/vulkan/alsa/freetype2` all fail |
| Rust toolchain | **Missing**: `which cargo rustc` empty; no `~/.cargo`; `apt-cache` unavailable (permission denied); `rustup`/`crates.io` **blocked** (only `github.com`, `pypi.org`, `npm` allowed) |
| `apt-get update` | **Failed**: permission denied (`/var/lib/apt/lists/partial` missing) |
| Network | `github.com` ✓, `registry.npmjs.org` ✓, `pypi.org` ✓, `static.rust-lang.org` / `crates.io` ✗ (blocked) |

**Conclusion (FACT):** The sandbox **cannot build the C++ baseline** (missing
`pkg-config` + system deps) and **cannot build Rust** (no toolchain, crates.io
blocked). No baseline build/test/benchmark numbers can be produced in-sandbox.
This is a **blocker** for local validation; CI must be the baseline authority.
See `08-ci-and-resources.md` for resource limits and `09-next-actions.md` for unblock steps.

## 3. CI baseline procedure (to run on GitHub Actions, not sandbox)

> These commands are the **reproducible baseline**. They have since been
> executed on GitHub Actions (full matrix green, run `49081984410`); results
> are recorded in §4 with run/job citations. The local commands below remain
> the procedure for reproducing outside CI.

```bash
# Linux editor (primary baseline) — mirrors .github/workflows/linux_builds.yml
# Runner: ubuntu-24.04, timeout 120 min. Requires: pkg-config, X11/GL/Vulkan/ALSA/freetype, mold/lld.
scons platform=linuxbsd target=editor arch=x86_64 dev_build=yes tests=yes -j$(nproc)

# Unit tests (doctest)
./bin/godot.linuxbsd.editor.dev.x86_64 --test --test-case="*"

# GDScript tests (704 scripts, 511 golden outputs)
./bin/godot.linuxbsd.editor.dev.x86_64 --gdscript-test-only  # exact flag per tests/ + modules/gdscript/tests/

# Headless smoke (startup + runtime)
./bin/godot.linuxbsd.editor.dev.x86_64 --headless --quit  # startup time + exit code
./bin/godot.linuxbsd.editor.dev.x86_64 --headless --path <demo-project> --quit-after 60  # 60-frame run

# Memory (Linux): /usr/bin/time -v + valgrind --tool=massif (optional, CI sanitizers preferred)
# Sanitizer baselines (CI matrix):
scons platform=linuxbsd target=editor dev_build=yes scu_build=yes precision=double use_asan=yes use_ubsan=yes linker=mold
scons platform=linuxbsd target=editor dev_build=yes use_asan=yes use_ubsan=yes use_llvm=yes linker=lld
scons platform=linuxbsd target=editor dev_build=yes use_tsan=yes use_llvm=yes linker=lld

# Minimal template baseline
scons platform=linuxbsd target=template_release modules_enabled_by_default=no module_text_server_fb_enabled=no disable_3d=yes disable_advanced_gui=yes disable_physics_2d=yes disable_physics_3d=yes deprecated=no minizip=no brotli=no
```

## 4. Baseline numbers (MEASURED — every number cites a run/job)

Collection channels: see §4.1. Config for all Linux editor numbers:
`ubuntu-24.04`, `SCONS_FLAGS=dev_mode=yes module_text_server_fb_enabled=yes`
+ `module_mono_enabled=yes compiledb=yes` (binary
`godot.linuxbsd.editor.x86_64.mono`, stripped for size measurements).

### 4.1 Startup / RSS / sizes — `::notice::` annotations

| Metric | Value | Run / job |
|---|---|---|
| Startup wall (`--headless --quit`, warmup + n=5) | **mean 0.484 s**, min 0.430, max 0.520, **stdev 0.049** | run `49089364212` / job `151002237878` (master) |
| Startup wall (same workload, second sample) | mean 0.426 s, min 0.420, max 0.430, stdev 0.005, n=5 | run `49083273684` / job `150984293233` (PR #3) |
| **Cross-run startup variance** | mean delta **13.6 %** (0.426→0.484) under different runner concurrency — calibration input for ADR-007 tolerance | both runs above |
| Max RSS (5 startup runs) | **229,972 KiB** (≈224.6 MiB) | run `49089364212` / job `151002237878` |
| Max RSS (second sample) | 229,960 KiB (Δ12 KiB = 0.005 % — highly stable) | run `49083273684` / job `150984293233` |
| Editor mono binary (stripped) | **168,567,000 B** (identical both runs — deterministic) | both runs above |
| Template release mono (stripped) | **102,476,952 B** | run `49089364212` (artifact-size step) |
| Template debug mono (stripped) | **98,770,072 B** | run `49089364212` |
| Minimal template release (stripped) | **52,040,216 B** | run `49089364212` |
| Unstripped sizes | **NOT CAPTURED** (strip runs before measurement) — add if needed later | — |

### 4.2 Build wall + test wall — job API step timings

Cold-cache full matrix, **run `49081984410` — 20/20 jobs ✅ success** (the
authoritative "SCons CI green" evidence for milestone 0.3):

| Job | Compilation step | Unit tests step | Job total |
|---|---|---|---|
| Linux Editor w/ Mono | 2231 s (37 m 11 s) | **16 s ✅** | 2995 s |
| Linux doubles + GCC sanitizers | 2424 s | 108 s ✅ | 2830 s |
| Linux clang sanitizers | 1201 s | 111 s ✅ | 1468 s |
| Linux ThreadSanitizer | 932 s | 175 s ✅ | 1238 s |
| Linux Template mono release | 1614 s | 11 s ✅ | 1674 s |
| Linux Template mono debug | 980 s | 10 s ✅ | 1028 s |
| Linux Minimal template | 653 s | 9 s ✅ | 708 s |
| Windows Editor | 2193 s | 18 s ✅ | 2255 s |
| Windows Editor clang-cl | 1949 s | 23 s ✅ | 2027 s |
| Windows Template (MSVC) | 1422 s | 12 s ✅ | 1476 s |
| Windows Template GCC | 3227 s | 15 s ✅ | 3290 s |
| macOS Editor | (step named differently) | 20 s ✅ | 3096 s |
| macOS Template | — | 13 s ✅ | 2209 s |
| Android Editor / arm32 / arm64 | 875 / 991 / 680 s | (no test step) ✅ | 1087 / 1140 / 815 s |
| Web Template threads / no-threads | 684 / 756 s | (no test step) ✅ | 719 / 797 s |
| iOS Template | — | — | 854 s ✅ |
| Static checks | — | — | 29 s ✅ |

Warm-cache rerun (run `49089364212`, nothing C++ changed): Linux Editor w/ Mono
compile **43 s**, unit tests **13 s** — cache-effect evidence, not a parity
metric.

- **Unit tests:** pass = step success (exit 0) on every job above; includes the
  **GDScript suite** (`modules/gdscript/tests/test_gdscript.cpp` compiled in
  via `dev_mode → tests=yes`, runs inside `--test`). Per-script pass counts are
  **not extractable without logs** (blocked) — treat step exit as the gate;
  full per-script breakdown is a Rust-parity deliverable from the harness (0.5).
- Run `49089364212`: 19/20 ✅ — **Android Editor flaked** at "Generate Godot
  editor" (Perfetto warning; `android_builds.yml` untouched by rust-port work;
  same jobs pass in other runs — tracked flake, not a baseline regression).

### 4.3 Still NOT RUN (needs demo projects + bench harness, roadmap 0.5)

| Benchmark | Workload | Metric | Status |
|---|---|---|---|
| 2D scene | demo 2D project, 60 frames headless | FPS, frame time p50/p95, RSS | **NOT RUN** |
| 3D scene | demo 3D project (Vulkan), 60 frames | FPS, frame time, GPU time | **NOT RUN** |
| Physics stress | 2D/3D N bodies, 60 frames | step time, FPS | **NOT RUN** |
| Memory (steady state) | editor + 3D scene | peak RSS, allocations | **NOT RUN** |

**Rule for Rust parity:** identical workloads/configs, report variance (mean ± stdev,
p50/p95), no material regression (see exit criteria in `03-roadmap.md`).
**Do not compare across different configs** (e.g., dev vs release, single vs double).

### 4.3.1 Criterion Rust baseline (FROZEN for this session, 2026-12-13)

- **Run/job:** `49092867932` / `151013139021` (`cargo bench (master push, vs
  cached baseline)` — success) — the latest verified criterion run.
- **Commit:** `b9482d995fd258426332ab99d92a723e1da83504` (master head, branch
  base for `arena/8eeac7dd-hotdot`).
- **Config:** `ubuntu-24.04`, `cargo bench --workspace` (criterion 0.7,
  `crates/core-math/benches/vector2.rs`, `harness = false`), baseline dir
  restored from `actions/cache` key `criterion-baseline-<sha>` /
  restore-prefix `criterion-baseline-`. Lower is better (time) for all
  metrics — minima of the point estimates:
 `vector2/distance_to` 1.1382 ns, `vector2/lerp` 402.55 ps,
  `vector2/normalized` 1.7943 ns, `vector2/length` 1.0941 ns,
  `vector2/cross` 414.63 ps, `vector2/dot` 394.40 ps,
  `vector2/mul_scalar` 393.98 ps, `vector2/sub` 368.73 ps,
  `vector2/add` 485.43 ps (CI `[low point high]` bands in run annotations).
- **A/B rule (REVISED 2026-12-13 after measured evidence):** the frozen
  cache above is the *master trend* reference (master-push job only).
  PR A/B runs **merge-base and head back-to-back on the same runner
  instance** (rust-bench job worktree dance) — that is the comparable,
  minimum-noise pair. **Cross-instance numbers are NOT comparable:**
  run `49121426890` (PR, instance B) vs `49092867932` (master, instance A)
  measured **+23 % … +121 % on semantically-identical vector2 benches**
  (module-move-only refactor; every sub-ns bench floored at ~820 ps on
  instance B) — environment, not code. ADR-007 criterion band ±10 %
  applies only to same-instance pairs; beyond-band changes surface as
  `::warning::` annotations (negative signals are never dropped).

### 4.4 Measurement collection channels (FACT, 2026-12-13)

Job **logs are unreachable from the sandbox** (blocked hosts — see
`08-ci-and-resources.md`), so baseline numbers are collected via:

1. **`::notice::` annotations** — emitted by the additive
   `Baseline measurements (startup, RSS, size)` and `Baseline artifact sizes
   (stripped)` steps in `.github/workflows/linux_builds.yml` (gated:
   `baseline-measure: true` on *Editor w/ Mono*; sizes on all `artifact: true`
   entries). Read via
   `GET /repos/.../check-runs/{id}/annotations`. Contents: 5× `--headless
   --quit` wall time (mean/min/max/stdev, warmup excluded), max RSS, binary
   and stripped-artifact sizes.
2. **Actions job API step timings** — `GET /repos/.../actions/jobs/{id}`
   returns per-step `started_at`/`completed_at` (build wall time, unit-test
   step duration incl. doctest + GDScript suite — `dev_mode` implies
   `tests=yes`, and `modules/gdscript/tests/test_gdscript.cpp` runs inside
   `--test`).
3. **Job/step conclusions** — pass/fail evidence with run IDs.

Each recorded number in §4 cites its run/job ID. No number without a run.

## 5. What "baseline buildable" means during Rust development

- **[FACT]** C++ baseline must remain buildable in CI throughout Rust development.
  Rust work must not break SCons (Cargo workspace added alongside, see roadmap).
- **[FACT]** Retire C++/SCons **only** when Rust replacement is independently
  validated (same tests/benchmarks pass in Rust CI). Until then, both build in CI.
- **[FACT]** Startup/RSS/size/build/test baselines **measured** (§4, runs
  `49081984410`, `49089364212`, `49083273684`). Still to measure: FPS /
  frame-time / physics-stress benchmarks (§4.3 — require demo projects and
  bench harness, roadmap 0.5). Do not estimate; measure.

## 6. Rollback

- If Rust work breaks C++ build: revert Rust-only files (Cargo workspace is
  additive; SCons untouched). C++ baseline rollback = `git revert` Rust commits.
- If Rust subsystem fails parity: keep C++ subsystem as authority, Rust subsystem
  stays behind feature flag / separate crate, do not switch. See per-milestone
  rollback in `03-roadmap.md`.
