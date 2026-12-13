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
8. **[IN PROGRESS — Phase 0.2]** Master baseline matrix run `49081984410`
   (post-PR#2 merge) building. **Measurement harness authored**: additive
   steps in `.github/workflows/linux_builds.yml` — `Baseline measurements
   (startup, RSS, size)` (gated `baseline-measure: true` on Editor w/ Mono:
   5× `--headless --quit` under GNU time → mean/min/max/stdev + max RSS as
   `::notice::` annotations) and `Baseline artifact sizes (stripped)` (all
   `artifact: true` entries). Build/test step durations come from the Actions
   job API. Numbers land in `01-baseline.md` §4 once a run with these steps
   completes (PR #3). Then 0.4 toolchain bootstrap, 0.5 bench harness.
9. Then Phase 1 milestones per `03-roadmap.md` (1.1 remainder: Vector3/4,
   transforms, Rect2…).

## Never do (standing constraints)

- No product-code edits before ADR-001 decided (plan-first phase).
- No work on `master`; focused branches → PRs only.
- No stubs/TODOs in slices; no untested-result claims; no silent scope cuts.
- No C++ FFI in the final engine; no Godot C++ code in any Rust crate.
- Update `04-port-matrix.md` + `07-decisions.md` + this file every PR.

## State snapshot (2026-12-13, resume #1)

- Branch `arena/4f9b8a3c-hotdot` (fresh from master `fdc5422` = PR #2 merge);
  previous branch `arena/eaf7944b-hotdot` fully merged (PR #1 plan, PR #2
  Phase 0.3) and retired. Note: commit `a41b79d` on the old branch (early
  snapshot update) was pushed post-merge and is NOT in master — its content
  was re-applied here.
- Master: `🦀 Rust Builds` ✅ success; baseline SCons matrix run `49081984410`
  in flight (static checks ✅; Linux/macOS/Windows/Android/Web builds running).
- Docs: full set on `master` (`docs/rust-port/`, from `69b969c`/`dd12707`,
  updated through `1856c7c`).
- Decisions: ADR-001 = A (bridge), ADR-005 = C# v1 limitation; ADR-008/009
  decided; ADR-002/003/004/006/007 phase-gated.
- Matrix: 50 `not-started`, 2 `in-progress` (rows 3, 51), 0 `validated`.
- Sandbox: cannot build C++ or Rust (see evidence). GitHub Actions: **enabled**
  (auto-enabled by workflow-file push); CI job logs blocked from sandbox —
  annotations are the debug channel (step 7 above).
- Rust CI: green on PR #2 (fmt/clippy/test ×3 OS/static checks). SCons matrix
  running; baseline numbers pending (step 8).
