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
8. **[IN PROGRESS — Phase 0.2]** Full `runner.yml` matrix: static checks pass
   → builds run (Linux/macOS/Windows/Android/iOS/Web). After PR #2 merges, the
   master push matrix is the **authoritative baseline**. **Numbers still
   missing** — logs unreachable; next action is a measurement step that emits
   timings as annotations (or job summaries the user can view in browser) to
   fill `01-baseline.md` §4. Then 0.4 toolchain bootstrap, 0.5 bench harness.
9. Then Phase 1 milestones per `03-roadmap.md` (1.1 remainder: Vector3/4,
   transforms, Rect2…).

## Never do (standing constraints)

- No product-code edits before ADR-001 decided (plan-first phase).
- No work on `master`; focused branches → PRs only.
- No stubs/TODOs in slices; no untested-result claims; no silent scope cuts.
- No C++ FFI in the final engine; no Godot C++ code in any Rust crate.
- Update `04-port-matrix.md` + `07-decisions.md` + this file every PR.

## State snapshot (2026-12-13, 07:29 UTC)

- Branch `arena/eaf7944b-hotdot`; base `f2547cf`; **PR #1 (plan) and PR #2
  (Phase 0.3) both MERGED** to master. Master push queued: full `runner.yml`
  SCons matrix (**Phase 0.2 baseline, in flight**) + `🦀 Rust Builds`.
- Next verification on resume: `gh run list` → master runs green? Then fill
  `01-baseline.md` §4 (via annotation/summary measurement — logs blocked).
- Docs: full set on `master` (`docs/rust-port/`, from `69b969c`/`dd12707`,
  updated through this commit).
- Decisions: ADR-001 = A (bridge), ADR-005 = C# v1 limitation; ADR-008/009
  decided; ADR-002/003/004/006/007 phase-gated.
- Matrix: 50 `not-started`, 2 `in-progress` (rows 3, 51), 0 `validated`.
- Sandbox: cannot build C++ or Rust (see evidence). GitHub Actions: **enabled**
  (auto-enabled by workflow-file push); CI job logs blocked from sandbox —
  annotations are the debug channel (step 7 above).
- Rust CI: green on PR #2 (fmt/clippy/test ×3 OS/static checks). SCons matrix
  running; baseline numbers pending (step 8).
