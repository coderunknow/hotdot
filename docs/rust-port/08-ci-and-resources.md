# 08 — CI & Sandbox Resource Limits

## 1. Current CI (FACT — `.github/workflows/`)

- 8 build workflows + `runner.yml` aggregator + `static_checks.yml`
  (prek formatting, clangd-tidy, gitignore checks, doc checks).
- Linux matrix: editor+mono, editor doubles+ASan/UBSan (mold), editor
  clang ASan/UBSan (lld), editor TSan, template mono release/debug, minimal
  template. Timeout **120 min/job**; runner disk ~14 GB noted in workflow.
- macOS: x86_64 + arm64 (Vulkan SDK, ANGLE, AccessKit). Windows: MSVC + clang-cl
  + MinGW (D3D12 SDK, ANGLE). Android: arm32/arm64, Java 17, NDK, Swappy,
  Perfetto. iOS/visionOS: arm64, Xcode. Web: Emscripten threads/no-threads.
- godot-cpp compat validated on one Linux editor build (`GODOT_CPP_BRANCH=4.5`).

## 2. Rust CI additions (Phase 0.3 — to be added to `static_checks.yml` or new `rust_builds.yml`)

| Job | Runner | Command | Purpose |
|---|---|---|---|
| rust-fmt-clippy | ubuntu-24.04 | `cargo fmt --check`, `cargo clippy -D warnings` | style/lint |

- **[FACT] Toolchain pin** (`rust-toolchain.toml`, 2026-12-16): CI runs rustc
  1.99.0 with `rustfmt` + `clippy` components — the exact release the sandbox
  battery is verified on. Without the pin, runner-stable clippy/lint sets drift
  from local results (observed: 1.99.0 flagged `needless_range_loop` sites the
  runner did not). rustup auto-installs the pinned toolchain; the sandbox's raw
  cargo binary ignores the file (it is already 1.99.0).
| rust-test | ubuntu + macos + windows | `cargo test --workspace` | unit/golden |
| rust-parity | ubuntu | run C++ baseline binary + Rust binary on fixture set, diff outputs | differential gate (from Phase 2) |
| rust-bench | ubuntu (fixed perf) | `cargo bench` vs recorded baseline | variance report |
| rust-unsafe-audit | ubuntu | `cargo-geiger`, `cargo-deny` | unsafe/license gates |
| no-cpp-ffi-grep | ubuntu | assert no `godot` C++ includes/links outside `crates/bridge/` | non-negotiable enforcement |
| dual-build | ubuntu | SCons C++ build stays green alongside Rust | baseline kept buildable |
| **repo-gates** ✅ **LANDED** (`repo_gates.yml`, 2026-12-16) | ubuntu-24.04 | `file_format.py` + `git diff` drift check, `codespell==2.4.3` (code + `docs/rust-port`, vendored/translation files excluded), 100-column cap on `*.rs`, `gitignore_check.sh` (ignored-path drift; green on clean trees), `validate_codeowners.py` | sandbox-only pre-commit battery promoted to CI; five gates |

- **[FACT]** Cross-platform: rust-test and dual-build run on all 3 desktop OSes;
  android/ios/web jobs added when their platform crates land (Phase 10).
- **[FACT] Job-log access from the sandbox is blocked** (2026-12-13):
  `results-receiver.actions.githubusercontent.com` and
  `productionresultssa*.blob.core.windows.net` are outside the allowed-host
  list, so `gh run view --log` fails with EOF. **Debug channel that works:**
  check-run **annotations** via `api.github.com`
  (`/repos/.../check-runs/{id}/annotations`). New CI steps that must be
  debugged from the sandbox must emit failures as `::error::` annotations
  (pattern used in `.github/workflows/rust_builds.yml`). Also:
  `gh workflow run` returns 403 (integration token lacks dispatch) — trigger
  baselines via master `push` (merge) instead.
- **[FACT]** CI budget: GitHub free-tier minutes are a real constraint
  **[UNKNOWN: account specifics]** — mitigate with path-filtered workflows,
  minimal configs first, and caching (`~/.cargo`, scons cache).

## 3. Sandbox limits (FACT — measured)

| Resource | Value | Consequence |
|---|---|---|
| CPUs | 2 | builds serialized/slow |
| RAM | 3.8 GiB, no swap | full editor link (multi-GB) may OOM |
| Disk | 19 GiB free | one build tree max; no multi-config caching |
| `pkg-config` + X11/GL/Vulkan/ALSA headers | absent | **C++ build impossible in sandbox** |
| Rust toolchain | rebuilt 1.99.0 from npm `@toolchain-bin` (rustup/crates.io still blocked) | full cargo battery runs in sandbox; CI pinned to the same 1.99.0 via `rust-toolchain.toml` |
| Allowed hosts | github.com, codeload, api.github.com, registry.npmjs.org, pypi.org, files.pythonhosted.org | rustup/crates downloads blocked; pip/npm/github OK |
| apt | permission denied | cannot install system packages |

- **[FACT]** Consequence (ADR-008): sandbox = authorship + static analysis +
  docs; CI = build/test/bench authority. Any local "experiment" must fit allowed
  hosts (e.g., pip packages, GitHub releases) and be recorded in
  `evidence/sandbox-experiments.md`.

## 4. Resource-driven schedule limits (ESTIMATE)

- PR-sized milestones assume CI runners (4–8 cores, 16 GB); sandbox-only work
  is docs/analysis. Heavy milestones (5.x rendering, 9.x editor) need GPU
  runners for image diffs — **[UNKNOWN]** availability → fallback: CPU
  rasterization comparisons + headless software path, or self-hosted runner
  (decision if needed).
- CI minute burn: run parity/bench jobs on label or nightly; fmt/clippy on push.

## 5. Exit criteria for CI phase (0.2/0.3)

- [ ] Baseline numbers recorded in `01-baseline.md` §4 from a real CI run.
- [ ] Rust workspace jobs green on 3 desktop OSes.
- [ ] Dual-build job green (SCons untouched + Cargo additive).
- [ ] Path-filtered triggers verified (docs-only changes skip heavy jobs).
