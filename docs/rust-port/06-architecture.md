# 06 — Target Architecture & Integration Path

## 1. Cargo workspace layout (additive; SCons untouched until Phase 11)

```
hotdot/
├── SConstruct, methods.py, ...        # C++ baseline (kept buildable until cutover)
├── Cargo.toml                          # workspace root (Phase 0.3)
├── crates/
│   ├── core-math/ core-string/ core-templates/ core-variant/ core-object/
│   ├── core-os/ core-io/ core-resource/ core-image/ core-net/ core-crypto/
│   ├── core-config/ core-input/ core-debugger/
│   ├── render-server/ render-rd/ gfx-vulkan/ gfx-metal/ gfx-d3d12/ gfx-gles3/
│   ├── shader-compiler/
│   ├── physics-2d/ physics-3d/ audio-server/ audio-driver-*/ navigation/
│   ├── text-fb/ text-adv/
│   ├── display-headless/ display-x11/ display-wayland/ display-win32/
│   │   display-cocoa/ display-jni/ display-web/
│   ├── scene-core/ scene-2d/ scene-3d/ scene-gui/ scene-animation/
│   ├── gdscript/                       # tokenizer→VM→LSP
│   ├── gdext-host/                     # GDExtension ABI host (pure Rust impl)
│   ├── editor-core/ editor-import/ editor-export/ editor-plugins/ editor-pm/
│   ├── engine-main/                    # rust main / MainLoop
│   ├── engine-tests/                   # doctest-parity harness
│   ├── bench/                          # criterion harness (0.5)
│   └── bridge/                         # ONLY if ADR-001=A; deleted at cutover (11.5)
└── docs/rust-port/                     # this plan (in-repo source of truth)
```

- Each crate: `#![deny(unsafe_code)]` by default; crates in an `unsafe-ok`
  allowlist (FFI wrappers, SIMD kernels) document every unsafe block.
- Feature flags: `rust-engine` (selects Rust paths), per-subsystem features
  for incremental CI (`--features gdscript,scene-2d`).
- No crate may depend on Godot C++ headers or link Godot binaries — CI grep gate
  from Phase 0.3 (except `bridge/` under ADR-001=A, gated separately).

## 2. Integration path (per subsystem slice)

1. **Specify:** extract behavior contract from C++ source + `doc/classes/*.xml`
   + tests (evidence linked in the PR).
2. **Implement** in the target crate with real functionality.
3. **Prove parity:** differential/golden tests — same inputs run through C++
   baseline (CI job) and Rust; outputs compared (bytes, values, images with
   documented tolerance).
4. **Wire:** integrate into Rust engine path behind feature flag; headless
   smoke test in CI.
5. **Record:** update `04-port-matrix.md` status → `validated`; benchmarks via
   `crates/bench`; rollback note in PR.
6. Only after independent validation does the subsystem count toward cutover.

## 3. Compatibility strategy (observable behavior)

| Surface | Contract | Proof |
|---|---|---|
| GDScript syntax/semantics | 704 scripts / 511 goldens in-repo | Rust test runner passes same goldens (Phase 7) |
| Scenes/resources text | `.tscn/.tres` grammar + ordering | round-trip C++↔Rust byte goldens (Phase 3) |
| Scenes/resources binary | `.res/.scn` format incl. flags/UIDs | byte-level goldens + cross-load tests |
| Imports | `.import`, `.uid`, imported artifacts | artifact byte-compare (Phase 9.4) |
| ClassDB APIs | 833 classes, methods/props/signals/enums | generated API vs `extension_api.json` diff (Phase 2.5+) |
| GDExtension | `gdextension_interface` format_version 1, 1,125 fns | godot-cpp + Rust ext load tests, `extension_api_validation` chains (Phase 11.1) |
| Editor workflows | project manager, scene edit, inspector, debug, import/export | scripted headless workflow parity (Phase 9) |
| CLI / project settings | flags, `project.godot` semantics | startup parity tests (Phase 6.2) |
| Shaders | Godot shader language | compile differential vs glslang (Phase 5.1) |
| Rendering output | image output | image-diff with tolerance bands (Phases 5–8) |
| Physics | simulation results | deterministic replay vs C++ (Phase 8) |

**Never fake compatibility:** where a surface cannot be matched (e.g., possible
GLES3 scope reduction per ADR-002), it is an explicit recorded decision with
evidence, not silent divergence.

## 4. Threading & performance architecture

- **[FACT]** C++ servers use command-queue `wrap_mt` wrappers (render, physics,
  audio, navigation). Rust equivalent: message-passing (`crossbeam`-class channel)
  + dedicated threads; ownership enforced by types.
- Zero-cost: `Vec`-of-structs storage (SoA where C++ uses arrays), `#[inline]`
  on Variant ops, SIMD via `glam`/`std::simd` only where benches show benefit
  (task: exploit only when beneficial → every SIMD change needs a bench delta).
- Parallelism: rayon-class only for independent work (lightmapping, physics
  islands, import pipeline) — match C++ observable ordering where tests require.
- Performance gate: identical workloads, mean ± stdev + p50/p95, ≥ baseline −
  agreed tolerance (target: **no material regression**; tolerance defined in
  ADR-007 with baseline numbers once measured — currently **[UNKNOWN]**).

## 5. Unsafe policy

1. Default `deny(unsafe_code)`; allowlist crates: `gfx-*` (FFI to Vulkan/OS),
   `display-*`, `audio-driver-*`, `gdext-host` (ABI repr), SIMD kernels.
2. Every unsafe block: `// SAFETY:` rationale + Miri/ASan/TSan CI where applicable.
3. `cargo-geiger` report per release; unsafe LOC budget tracked in matrix —
   growth requires justification in `07-decisions.md`.
4. FFI to OS/graphics only through Tier-1/2 crates from `05-dependencies.md`.

## 6. Build, codegen, docs

- `build.rs` replaces `glsl_builders.py` (shader→SPIR-V at build), proc-macros
  replace `GDCLASS` bindings, `build.rs`/xtask replaces SCU and interface-header
  generation. Generated outputs diffed against C++ generated outputs in CI.
- Docs: `doc/classes/*.xml` remain the contract; Rust-side doc generation must
  cover the same 833 classes (exit criterion Phase 11.6).

## 7. Failure/rollback model

- Per-subsystem feature flags: Rust path can be disabled → C++ path used
  (during parallel phase only; final engine has no C++ path).
- CI matrix runs both engines until cutover; parity job compares outputs.
- Any parity failure → fix root cause or revert the slice PR; matrix status
  reverts to `in-progress`. Never mark `validated` without executed tests.
