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

> These commands are the **reproducible baseline**. They have **not been run**
> in this session (no CI run triggered). Do not claim results until run.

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

## 4. Benchmarks to establish (NOT YET RUN — no numbers claimed)

| Benchmark | Workload | Metric | Config | Status |
|---|---|---|---|---|
| Startup | `--headless --quit` on empty project | wall time, RSS | editor + template, linuxbsd x86_64 | **NOT RUN** |
| Unit tests | `--test` full suite | pass/fail, wall time | dev_build, tests=yes | **NOT RUN** |
| GDScript | 704 scripts via test runner | pass/fail vs 511 `.out` | editor | **NOT RUN** |
| 2D scene | demo 2D project, 60 frames headless | FPS, frame time p50/p95, RSS | template_release | **NOT RUN** |
| 3D scene | demo 3D project (Vulkan), 60 frames | FPS, frame time, GPU time | template_release, vulkan=yes | **NOT RUN** |
| Physics | 2D/3D stress (N bodies, 60 frames) | step time, FPS | template_release | **NOT RUN** |
| Memory | editor + 3D scene | peak RSS, allocations | dev_build | **NOT RUN** |
| Binary size | editor + template | bytes, stripped/unstripped | release | **NOT RUN** |

**Rule for Rust parity:** identical workloads/configs, report variance (mean ± stdev,
p50/p95), no material regression (see exit criteria in `03-roadmap.md`).
**Do not compare across different configs** (e.g., dev vs release, single vs double).

### 3.1 Measurement collection channels (FACT, 2026-12-13)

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

Each recorded number in §4 must cite its run/job ID. No number without a run.

## 5. What "baseline buildable" means during Rust development

- **[FACT]** C++ baseline must remain buildable in CI throughout Rust development.
  Rust work must not break SCons (Cargo workspace added alongside, see roadmap).
- **[FACT]** Retire C++/SCons **only** when Rust replacement is independently
  validated (same tests/benchmarks pass in Rust CI). Until then, both build in CI.
- **[UNKNOWN]** Exact CI baseline numbers (startup time, FPS, RSS) — must be
  measured on first CI run. Do not estimate; measure.

## 6. Rollback

- If Rust work breaks C++ build: revert Rust-only files (Cargo workspace is
  additive; SCons untouched). C++ baseline rollback = `git revert` Rust commits.
- If Rust subsystem fails parity: keep C++ subsystem as authority, Rust subsystem
  stays behind feature flag / separate crate, do not switch. See per-milestone
  rollback in `03-roadmap.md`.
