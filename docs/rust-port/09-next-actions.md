# 09 — Exact Next Actions (resume checklist)

> On resume: (1) read `README.md` status, (2) audit this file, (3) verify
> workspace with `git status` + `ls docs/rust-port/`, (4) continue from step
> below. **Do not depend on chat history.** Update this file every PR/phase.

## Now (plan phase complete except items 1–4)

1. **[DONE]** Repo audit → `00-audit.md`.
2. **[DONE]** Baseline attempt + sandbox evidence → `01-baseline.md`,
   `evidence/sandbox-experiments.md`.
3. **[DONE]** Feasibility + conflict statement → `02-feasibility.md`.
4. **[NEXT — BLOCKING]** Record ADR-001 answer (user decision: **A** temporary
   bridge vs **B** strict parallel) in `07-decisions.md`. Also collect answers
   to ADR-002…007 when their phases approach; ADR-005 (C# scope) needed before
   Phase 9.
5. **[NEXT]** Commit the docs set (single docs PR to `master` from this
   branch) — plan recorded in-repo as required.
6. **[AFTER DECISION]** Phase 0 milestones in order (`03-roadmap.md`):
   - 0.2 C++ baseline via GitHub Actions → fill `01-baseline.md` §4 numbers.
   - 0.3 Cargo workspace + Rust CI jobs (additive; SCons untouched).
   - 0.4 toolchain bootstrap (document what works under host restrictions).
   - 0.5 bench harness.
7. Then Phase 1 (math/string/containers) — first real Rust functionality PRs.

## Never do (standing constraints)

- No product-code edits before ADR-001 decided (plan-first phase).
- No work on `master`; focused branches → PRs only.
- No stubs/TODOs in slices; no untested-result claims; no silent scope cuts.
- No C++ FFI in the final engine; no Godot C++ code in any Rust crate.
- Update `04-port-matrix.md` + `07-decisions.md` + this file every PR.

## State snapshot (2026-12-13)

- Branch `arena/eaf7944b-hotdot`, HEAD `f2547cf`, tree clean except
  `docs/rust-port/` (uncommitted).
- Docs written: README, 00, 01, 02, 03, 04, 05, 06, 07, 08, 09, evidence.
- All 52 matrix rows: `not-started`. Blocking: ADR-001.
- Sandbox: cannot build C++ or Rust (see evidence). CI baseline not yet run.
