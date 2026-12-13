# Rust Port — Plan, Decisions & Status (in-repo source of truth)

> **This directory is the persistent record for the Rust port.** On resume, audit
> this directory first — do not depend on chat history. Update it every phase/PR.
>
> **Branch:** `arena/eaf7944b-hotdot` (branched from `f2547cf` on `master`)
> **Upstream:** Godot 4.9-dev, commit `f2547cfeeaad81e43a4537c58ee5b27f2eaa19d7`
> (2026-12-11, grafted shallow clone, `origin = coderunknow/hotdot`)
> **Status:** PLAN ONLY — no product code edited. See `09-next-actions.md`.

## Non-negotiables (from task)

1. Final engine contains **no Godot C/C++ implementation** and **no direct C++ FFI/shims**.
2. Prefer **pure-Rust dependencies**; justify every exception.
3. Access OS/graphics APIs **only through mature, audited Rust crates**.
4. **Minimize `unsafe`**; isolate / document / audit unavoidable `unsafe`.
5. Exploit ownership, zero-cost abstractions, SIMD/parallelism **only when beneficial**.
6. Recommend dependencies by **maturity, maintenance, license, security, footprint, platform coverage**.
7. **Target performance parity; no material regression.**
8. Preserve **GDScript syntax/semantics, scenes, resources, imports, APIs, editor workflows**.
9. Support **GDExtension / plugins where genuinely feasible; never fake compatibility**.

## How to read this directory

| File | Purpose |
|---|---|
| `00-audit.md` | Repository audit: version, license, architecture, SCons/build, CI, platforms, subsystems, dependencies, APIs, behavior. Facts grounded in source. |
| `01-baseline.md` | Reproducible C++ baseline procedure, sandbox attempt evidence, CI procedure, benchmarks to run. **No numbers claimed where untested.** |
| `02-feasibility.md` | Feasibility under Rust-only / no-C++-FFI. Incremental vs parallel, GDExtension, Mono, thirdparty, OS APIs, scale. Facts / estimates / unknowns separated. |
| `03-roadmap.md` | Dependency-ordered, executable roadmap: phases, PR-sized milestones, prerequisites, effort, risks, compat strategy, tests, benchmarks, rollback, exit criteria. |
| `04-port-matrix.md` | Every subsystem: scope, Rust path, status, effort, risks. The completed/incomplete matrix. |
| `05-dependencies.md` | Dependency recommendations with justification. Pure-Rust preference, exceptions justified. |
| `06-architecture.md` | Target Rust architecture: workspace, Variant/Object/ClassDB, threading, rendering, physics, GDScript, editor. |
| `07-decisions.md` | Architecture Decision Records (ADRs). One blocking decision pending (see below). |
| `08-ci-and-resources.md` | CI/sandbox resource limits, cross-platform CI plan, toolchain validation. |
| `09-next-actions.md` | Exact next actions, blockers, resume checklist. |
| `evidence/sandbox-experiments.md` | Disposable sandbox experiment logs (build attempts, toolchain checks). |

## Current status (2026-12-13)

- **Audit:** complete (source-grounded, see `00-audit.md`).
- **Baseline:** **MEASURED** — startup mean 0.484 s (stdev 0.049, n=5) with a
  cross-run sample 0.426 s, max RSS ≈229,972 KiB, stripped binary sizes, and
  cold-cache build/test wall times for all 20 CI jobs; full matrix 20/20 green
  (run `49081984410`). Every number cites a run/job in `01-baseline.md` §4.
  FPS/physics/memory benchmarks still pending bench harness (roadmap 0.5).
- **Phases 0.1–0.5 of the roadmap are complete** (plan, baseline, workspace,
  toolchain resolution, bench harness + ADR-007 tolerance bands). **Phase 1
  (math: vectors remainder → transforms → geometry utils → strings →
  containers) is next** — see `09-next-actions.md`.
- **Feasibility:** full parity is **technically feasible as a multi-phase program**
  but **not realistically achievable in a single session/sandbox** (1.63 M LOC,
  833 classes, 7 platforms, 5 renderers, editor). Evidence in `02-feasibility.md`.
- **Roadmap:** dependency-ordered, PR-sized, with exit criteria. See `03-roadmap.md`.
- **Product code:** PRs **#1–#3 merged** — plan docs; additive Cargo workspace
  (`crates/core-math` Vector2/Vector2i, 23 tests, Rust CI green on 3 OSes);
  Phase 0.2 measurement steps in `linux_builds.yml` (validated in CI, numbers
  recorded above). SCons/C++ untouched and green (20/20 matrix).
- **Blocking decision:** **RESOLVED 2026-12-13 — ADR-001 = Option A**
  (temporary isolated bridge, feature-gated, deleted at cutover; final engine
  has zero C++/FFI). ADR-005 = C# explicit v1 scope limitation. Both recorded
  in `07-decisions.md`. **Implementation may begin (Phase 0, `03-roadmap.md`).**

## Resume checklist

1. Read this README + `09-next-actions.md` + `07-decisions.md`.
2. `git status`, `git log --oneline -5`, confirm branch `arena/eaf7944b-hotdot`.
3. Check whether the blocking decision has been recorded in `07-decisions.md`.
4. Decisions recorded (ADR-001=A, ADR-005=v1-out) — proceed to Phase 0;
   ask again only for a new decision that changes a non-negotiable requirement.
5. If decided, follow `03-roadmap.md` Phase 0 milestones in order; update
   `04-port-matrix.md`, `07-decisions.md`, `09-next-actions.md` every PR.
