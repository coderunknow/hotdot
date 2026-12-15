# 07 — Architecture Decision Records (ADRs)

> Format: context → options → decision → consequences. Status: `proposed`,
> `decided`, `superseded`. **ADR-001 is blocking implementation.** Update this
> file in every PR that changes or relies on a decision.

---

## ADR-001 — Incremental integration strategy (BLOCKING — awaiting one decision)

- **Status:** `decided` (2026-12-13) — **Option A** selected by the user.
  (full statement in `02-feasibility.md` §4).
- **Context:** Migration requires Rust subsystems to interoperate with the
  C++ host while the C++ baseline stays buildable. The non-negotiable forbids
  direct C++ FFI/shims **in the final engine**; whether a *temporary* bridge
  during migration is permitted is ambiguous.
- **Options:**
  - **A — Temporary isolated bridge** (`crates/bridge/`, feature-gated, deleted
    at cutover; final engine zero FFI — non-negotiable applies to final state).
  - **B — Strict parallel, no FFI at any time** (integration only after each
    dependency chain is fully Rust; bigger integration events, slower feedback).
- **Recommendation:** **A** — enables per-slice validation against the real
  host, keeps C++ authoritative until cutover, and still satisfies the
  non-negotiable as written ("Final engine contains no...").
- **Consequences if A:** bridge is audited, isolated, CI-gated, and its
  deletion is an exit criterion (roadmap 11.5). Consequences if B: subsystem
  milestones that need the host (GDScript end-to-end, rendering) integrate
  later; roadmap Phase 4–7 ordering shifts toward full-chain vertical slices.
- **Decision (2026-12-13):** **A — temporary isolated bridge.** `crates/bridge/`
  is permitted during migration only: feature-gated, audited, CI-gated (the
  no-C++-FFI grep gate excepts only `crates/bridge/`), and its deletion is
  roadmap exit criterion 11.5. The final engine contains no C++ and no FFI.
  Implementation may begin (Phase 0).

---

## ADR-002 — GLES3/OpenGL backend scope (proposed)

- **Status:** `proposed` (decide at Phase 5.6 entry).
- **Context:** `drivers/gles3/` (~30k LOC) provides compatibility rendering
  (old GPUs, ANGLE on mac/web fallback). Pure-Rust over system GL is possible
  (glow-class crates) but costs a large milestone for a shrinking user base.
- **Options:** (a) full port; (b) scope to `template_release` minimal path only;
  (c) drop with documented incompatibility (violates "never fake compatibility"
  unless explicitly accepted as a *recorded trade-off*).
- **Recommendation:** (a) default in plan; re-evaluate with evidence at 5.6 —
  requires explicit user decision if (b)/(c).
- **Decision:** _pending_

## ADR-003 — GDScript bytecode compatibility (proposed)

- **Status:** `proposed` (decide at Phase 7.3 entry).
- **Context:** C++ GDScript compiles to a custom bytecode consumed by its VM.
  Goldens (`.out`) test *behavior*, not bytecode. **[UNKNOWN]** how coupled
  cached bytecode (`.gdc`) is to user projects.
- **Options:** (a) reimplement identical bytecode format (max compat incl.
  cached `.gdc`); (b) new bytecode, recompile from `.gd` on load (behavior
  parity preserved, cached-bytecode files invalidated once).
- **Recommendation:** (a) if format audit (small) shows stability; else (b)
  with a documented one-time recompile (observable: first-load recompile only).
- **Decision:** _pending_

## ADR-004 — Physics backend (proposed)

- **Status:** `proposed` (decide at Phase 8.1 entry).
- **Context:** `modules/godot_physics_2d/3d` (SAT/GJK-EPA/BVH) are Godot's
  default engines; `jolt_physics` is an optional C++ module (925k dir).
  Alternatives: `rapier`/`parry` (pure Rust, mature) but behavior differs
  (joints, contacts, determinism) → golden-replay failures.
- **Options:** (a) port `godot_physics_*` to Rust (exact parity); (b) adopt
  rapier (maintenance win, parity divergence — needs tolerance policy);
  (c) Jolt: only via full C++→Rust port (never link C++).
- **Recommendation:** (a) for parity; revisit (b) if velocity fails at Phase 8.
- **Decision:** _pending_

## ADR-005 — C# / mono support (decided)

- **Status:** `decided` (2026-12-13) — **explicit v1 scope limitation**.
- **Context:** `modules/mono/` (4.1 MB) hosts C# via .NET; disabled by default
  (`module_mono_enabled=yes`). Rust would need .NET hosting API bindings.
- **Options:** (a) out of scope for v1 (GDScript + GDExtension first) — recorded
  as explicit scope limitation; (b) .NET hosting via mature bindings later.
- **Recommendation:** (a) initially; parity gate applies to GDScript-first scope
  until decided otherwise. **Must be explicit — never silently dropped.**
- **Decision (2026-12-13):** **(a) — C#/Mono is an explicit v1 scope
  limitation.** The parity gate covers GDScript + GDExtension + editor
  workflows; C# is reported as a known limitation in every status report until
  a re-decision before Phase 9. No .NET CI matrix for v1.

## ADR-006 — RenderingDevice backend approach (proposed)

- **Status:** `proposed` (decide at Phase 5.2 entry).
- **Context:** `ash` (thin Vulkan, closest to C++ `drivers/vulkan/`) vs `wgpu`
  (portable: Vulkan/Metal/D3D12/WebGPU, higher-level, less control).
- **Recommendation:** `ash` for parity (RenderingDevice API maps 1:1 to Vulkan
  concepts); `wgpu` revisit for web/WebGPU later.
- **Decision:** _pending_

## ADR-007 — Performance parity tolerance (decided)

- **Status:** `decided` (2026-12-13, informed by measured baseline
  `01-baseline.md` §4; **recalibrate once before the Phase 11 cutover gate**
  using engine-level Rust measurements).
- **Context:** "no material regression" must be quantified. Measured facts:
  cross-run startup variance on the same config reached **13.6 %** (0.426 s →
  0.484 s) under differing runner concurrency, while RSS was stable to
  **0.005 %** and binary size was **byte-identical**. Tolerances must sit
  above measurement noise but tight enough to catch real regressions.
- **Decision — provisional bands (same runner, same config, ≥5 samples):**
  - Startup / frame-time means and p95: within **±15 %** of C++ baseline
    (band > observed 13.6 % cross-run noise; tighten to ±10 % once benches
    run on a dedicated/idle runner).
  - Peak RSS: within **±10 %** (observed noise 0.005 % — band is generous to
    allow allocator/layout differences, still catches leaks).
  - Stripped binary size: within **±10 %** per target.
  - Criterion micro-benches: `change:` within **±10 %**; any `change:` outside
    the band (or CI-red benches) blocks merge until root-caused.
  - Any breach → investigate root cause before merge; never silently accept,
    never silently widen the band.
- **Consequences:** bands encoded in review checklists and, where automatable,
  in bench-report gates. Recalibration is an explicit pre-cutover task.

## ADR-008 — Sandbox vs CI authority (decided)

- **Status:** `decided` (2026-12-13, by evidence).
- **Context:** Sandbox lacks pkg-config/system deps/Rust toolchain; crates.io
  blocked (`01-baseline.md` §2, `evidence/sandbox-experiments.md`).
- **Decision:** GitHub Actions is the **authority** for builds, tests, and
  benchmarks. Sandbox used for: docs, code authorship, static analysis of
  source, small experiments within allowed hosts (pypi/github/npm).
- **Consequences:** no untested-result claims; every "validated" status requires
  a CI run reference.

## ADR-009 — Upstream tracking policy (decided)

- **Status:** `decided` (2026-12-13).
- **Decision:** freeze parity target at baseline commit `f2547cf` (4.9-dev)
  until Phase 6 headless engine runs; thereafter, upstream sync is a scheduled
  activity (diff review per subsystem, matrix impact recorded). Format/API
  changes upstream must be re-validated against goldens.
- **Consequences:** port follows upstream bugfixes only when they change
  goldens; no silent format drift.

## ADR-010 — f32 cancellation tolerance policy in parity tests (decided)

- **Status:** `decided` (2026-12-13, by root-cause evidence from D3 CI).
- **Context:** upstream `real_t` = f32, so C++ and the port compute identical
  values even when those values are imprecise: `Projection::get_z_far`
  divides by `c23 - c22` ≈ 2.5e-4 (catastrophic cancellation → 400.07898
  for 75°/1.5/0.05/400), and `get_projection_plane(Far)` normalizes by the
  same tiny `z_raw`, amplifying the error to ~0.2 at z_far=400. Asserting
  these with a generic 1e-4 EPS fails although the port is bit-faithful.
- **Decision:** tests assert **semantics + documented absolute bounds** for
  cancellation-prone outputs (z_far ±0.5, far-plane has_point 0.5), EPS
  elsewhere; expected values that are f32-accumulation-sensitive use
  formula-derived expectations with explicit tolerance (fov ±0.05).
  Never loosen a tolerance without recording the amplification mechanism.
- **Consequences:** parity failures beyond the documented bounds remain
  loud; no false-green from over-tight EPS on ill-conditioned formulas.

---

**Decision log:** `09-next-actions.md` step 4 tracks the ADR-001 request;
record the answer here before any implementation PR.

## ADR-011 — Phase 1.4 container port semantics (decided)

- **Status:** `decided` (2026-12-15, Phase 1.4 delivery: RID,
  `Vector<T>`, `List<T>`, `HashMap<K,V>`, ResourceUID text codec).
- **Context:** the upstream containers are pointer-based (`Element *`,
  `Iterator`) with C++ copy semantics, `Error`-as-bool returns, and
  file-backed singletons; Rust needs ownership-safe handles and the
  crates deny `unsafe_code`.
- **Decision:**
  - **Handles:** `List` elements are `(list-id, slot)` over a
    tombstoned arena — live handles stay valid across push/pop/swap/
    move (upstream pointer-stability), foreign lists reproduce
    `CRASH_COND` (insert panics) vs `ERR_FAIL` (erase/swap/move fail
    soft), dead-handle access **panics** instead of use-after-free UB.
    `HashMap` handles are key identities (keys are unique and never
    mutated), so `remove(handle)` survives other erases.
  - **HashMap storage:** ordered `Vec` entries + `HashMap` lookup;
    `K: Clone` mirrors C++ copy semantics (one extra key copy buys
    `Borrow<Q>` lookups, e.g. `&str` into `String` keys — an `Rc`
    wrapper would lose them). `erase` is O(n) order-preserving shift
    vs upstream O(1) — accepted for now, revisit with the allocator.
  - **Status polarity:** `Vector::push_back` returns `false` on
    success (upstream `Error`, `OK == 0`), pinned by test — counter-
    intuitive but upstream-faithful.
  - **Sorts:** stable merges; `sort` takes `PartialOrd` with NaN →
    `Equal` (C++ `operator<` comparison surface includes floats).
    `List::reverse` swaps *values* between mirrored positions
    (upstream `SWAP(F->value, B->value)`), so handles keep slots.
  - **ResourceUID:** pure `uid://` codec + in-memory id registry now;
    `create_id` (crypto RNG), `uid_cache.bin` I/O, singleton, reverse
    cache, and `uid_to_path`/`path_to_uid` deferred (need Object/
    FileAccess/crypto infrastructure). Upstream decode quirks pinned
    by tests (`z` collides with `0`, `9 == base`).
  - **Array / Dictionary** stay Phase 2 (Variant-backed upstream —
    not faked); golden `test_list` Variant case uses `&str` values
    until Variant lands.
- **Consequences:** container behavior matches goldens (76
  core-templates tests) while ownership is safe and lint-clean; the
  documented deviations (O(n) erase, panic-on-dead-handle) are the
  price of `deny(unsafe_code)` and are recorded per-module.
