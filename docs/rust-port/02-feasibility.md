# 02 — Feasibility of Incremental Migration (Rust-only, no C++ FFI)

> Labels: **[FACT]** verified; **[ESTIMATE]** reasoned projection with basis;
> **[UNKNOWN]** must be measured/decided. This document contains the **conflict
> statement and the single pending decision** required by the task rules.

## 1. The requirement stack (as given)

1. Incremental migration: original C++ stays buildable while Rust develops in
   parallel; each slice delivers real Rust functionality; retire C++ only when
   Rust replacement is independently validated.
2. Rust-only **final** engine: no Godot C/C++ implementation, **no direct C++ FFI
   or shims** in the final engine.
3. Preserve full compatibility: GDScript syntax/semantics, scenes, resources,
   imports, APIs (ClassDB, 833 classes), editor workflows, GDExtension/plugins
   "where genuinely feasible; never fake compatibility".
4. Performance parity, cross-platform CI, audits, full "DONE" gate.

## 2. The integration problem (FACT — source evidence)

During the parallel phase the C++ and Rust halves must interoperate. The
task forbids **direct C++ FFI/shims as a property of the final engine**; it does
not explicitly forbid a *temporary* bridge during migration. Two readings exist:

- **Reading A (temporary bridge allowed):** the non-negotiable applies to the
  **final** engine ("Final engine contains no Godot C/C++ implementation or
  direct C++ FFI / shims"). A temporary, well-isolated bridge used *only during*
  migration — deleted before DONE — satisfies it. This makes incremental
  integration possible (Rust subsystem ↔ C++ host).
- **Reading B (no C++ FFI ever):** any FFI at any time violates the spirit of
  "Rust-only", so the Rust tree must be developed **strictly in parallel**, with
  integration only after the C++ subsystem is fully retired.

Evidence of what integration requires (FACT):
- Cross-subsystem calls are pervasive: `SceneTree` ↔ `RenderingServer` ↔
  `PhysicsServer2D/3D` ↔ `AudioServer` ↔ `TextServer` ↔ `DisplayServer`;
  `Variant`/`Object`/`ClassDB` sit under **all** of them (833 classes).
- A subsystem cannot be validated in isolation without its dependencies
  (e.g., GDScript VM needs Variant+ClassDB+SceneTree to run real scripts).
- godot-cpp/GDExtension itself is a C ABI consumed from C++ today; a Rust host
  of the same ABI is a **pure-Rust implementation of the interface**
  (`gdextension_interface.h` semantics re-expressed in Rust), not a shim over
  C++ — allowed under Reading A and B alike (the JSON interface is data, and
  the Rust side implements it, never links Godot C++).

## 3. Feasibility verdict

### 3.1 Full parity is feasible in principle (ESTIMATE)

- **[FACT]** License permits it (MIT). No legal blocker.
- **[FACT]** All behavior is specified in-repo: 833 class docs, GDScript test
  goldens (511), compatibility_test API diffs, resource format sources.
- **[ESTIMATE]** Size: ~1.63 M LOC C++ (00-audit §3) + build codegen + shaders.
  With strong test parity and AI-assisted development, a core vertical slice
  (Variant+ClassDB+resources+GDScript+headless SceneTree) is achievable over
  many focused PRs; full parity including editor + 5 renderers + 7 platforms is
  a **multi-year program** at human-team scale, and still a very large program
  even AI-assisted.

### 3.2 Full parity is NOT achievable in *this session/sandbox* (FACT)

- **[FACT]** Sandbox cannot build C++ (no pkg-config/system deps) or Rust
  (no toolchain; crates.io/rustup blocked) — `01-baseline.md` §2,
  `evidence/sandbox-experiments.md`.
- **[FACT]** Resources: 2 CPUs, 3.8 GiB RAM, no swap, 19 GiB disk. Full Godot
  editor build in CI uses 120 min/job on 4–8 core runners; a single session
  cannot execute a multi-year, PR-sized roadmap end-to-end.
- **[FACT]** No baseline numbers exist yet (nothing built/run) — parity cannot
  be *demonstrated* before CI baseline runs.
- **[FACT]** One blocking decision (bridge strategy) is unresolved and gates
  subsystem-integration milestones (per task: request it, do not guess).

### 3.3 Verdict

| Question | Verdict |
|---|---|
| Is the roadmap deliverable now? | **Yes** — this is a plan-first task; the roadmap, matrix, decisions and evidence are the deliverable. |
| Is implementation feasible under all non-negotiables as written? | **Yes under Reading A; structurally much harder under Reading B** — see ADR-001. |
| Is full parity demonstrable in this session/sandbox? | **No** — blocked by sandbox toolchain (FACT) and scale (ESTIMATE). Smallest trade-off: implement + validate in CI and future sessions, phase by phase; never label partial migration complete. |
| Do requirements conflict? | **Potential conflict:** "incremental integration with C++ kept buildable" vs "no direct C++ FFI" — only if Reading B applies during the *migration* phase. Requires one decision (ADR-001). |

## 4. THE ONE DECISION REQUESTED

> **RESOLVED 2026-12-13: Option A chosen** (temporary isolated bridge).
> Recorded in `07-decisions.md` ADR-001. The original request is retained
> below for audit history.

**ADR-001 — Incremental integration strategy (temporary FFI bridge vs strict parallel).**

- **Option A — Temporary bridge (recommended):** during migration only, a thin,
  isolated Rust↔C++ bridge (e.g., cxx/abi-stable layer in `crates/bridge/`,
  behind a Cargo feature, zero usage after final cutover) lets Rust subsystems
  link into the C++ host for integration testing. The **final** engine contains
  no C++ and no bridge — the non-negotiable applies to the final state, as
  written. Pros: enables true incremental integration, each slice independently
  validated against the C++ host, C++ baseline stays authoritative until cutover.
  Cons: temporary FFI exists for the migration period; bridge code must be
  audited and deleted at cutover (exit criterion in `03-roadmap.md`).
- **Option B — Strict parallel (no FFI ever):** Rust tree develops standalone;
  integration happens only after each dependency chain is fully Rust. Pros: zero
  FFI at any time, strongest reading of the non-negotiable. Cons: subsystems
  cannot run/test against the real C++ host; long "integration big-bang" risk
  at each cutover; slower feedback; harder to prove parity early.

**Request:** choose **A** or **B**. This decision changes how non-negotiable
#2 is interpreted *during migration*; nothing else in the roadmap changes.
Until decided, **no implementation begins** (`09-next-actions.md` step 4).

## 5. What stays true regardless of the decision (FACT)

- Final engine: no C++ implementation, no C++ FFI, pure-Rust deps with
  justified exceptions, audited OS/graphics crates, minimized unsafe.
- C++ baseline stays buildable until the Rust replacement of that subsystem
  passes independent validation.
- GDScript/resource/API compatibility is proven by differential/golden tests
  against the C++ baseline outputs, not by assertion.
- "DONE" gate in README applies; partial migration is never labeled complete.
