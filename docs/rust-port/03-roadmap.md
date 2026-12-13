# 03 — Dependency-Ordered Executable Roadmap

> Labels: **[FACT]** / **[ESTIMATE]** (basis stated) / **[UNKNOWN]**.
> Effort: `S` <1 week-equivalent, `M` 1–3 wk, `L` 3–8 wk, `XL` 8+ wk
> (relative, AI-assisted, single-primary-dev; **[ESTIMATE]**, recalibrate every
> 5 PRs against actual velocity in `09-next-actions.md`).
> Every milestone = one focused PR on `arena/*` branch → PR to `master`.
> **No milestone starts before ADR-001 is decided** (Phase 0 PR-1 docs-only excepted).

**Standing rules for every milestone (task requirements):**
- Real functionality only — no stubs/TODOs; differential/golden/regression tests
  + docs in the same PR; formats and observable semantics preserved.
- C++ baseline stays buildable (SCons untouched until Phase 11 cutover).
- Run tests in sandbox **and** GitHub Actions; cross-platform CI added per phase.
- Compare identical workloads/configs; report variance; fix root causes.
- Update `04-port-matrix.md`, `07-decisions.md`, `09-next-actions.md` every PR.
- Never claim untested results; rollback = revert PR (each PR self-contained).

---

## Phase 0 — Foundation (prerequisite for everything)

**Scope:** toolchain + Cargo workspace + CI + baseline numbers + decision record.
Nothing product-facing yet; delivers reproducible infrastructure.

| PR | Milestone | Prereq | Effort | Exit criteria |
|---|---|---|---|---|
| 0.1 | Docs complete (this roadmap, matrix, decisions ADR-001 recorded) | — | S | All 10 docs + evidence in-repo; ADR-001 answered |
| 0.2 | **[BLOCKED by sandbox]** C++ baseline build + unit/GDScript tests run in **GitHub Actions**; numbers recorded in `01-baseline.md` §4 | 0.1, CI access | M | Baseline table filled with measured numbers (startup, tests, RSS, FPS); artifacts published |
| 0.3 | Cargo workspace added alongside SCons (`crates/` + root `Cargo.toml`, `.gitignore` entries, `cargo fmt/clippy/test` CI job added to `static_checks.yml`, does not touch SCons) | 0.1 | S | `cargo test` green in CI on linux/macos/windows; SCons CI unchanged and green |
| 0.4 | Toolchain bootstrap for dev sandbox (Rust via allowed channel or CI-only dev; documented in `08-ci-and-resources.md`) | 0.1 | S | Documented, reproducible; `cargo build` works somewhere authoritative |
| 0.5 | Bench harness crate (`crates/bench/`): criterion-based runners + scripts that execute the **identical** workloads as `01-baseline.md` §4 | 0.2, 0.3 | M | One command produces a variance report vs recorded baseline |

**Risks:** sandbox can never build (→ CI-only workflow, documented); CI minutes
burn (use minimal configs first). **Rollback:** delete `crates/`, revert CI job.
**Tests:** workspace compiles, CI green. **Bench:** harness exists (numbers after 0.2).

---

## Phase 1 — Core foundations: math, strings, containers

**Scope:** `core/math/*`, `core/string/*`, `core/templates/*` as pure Rust
(`crates/core-math`, `core-string`, `core-templates`). No Object/Variant yet.

| PR | Milestone | Prereq | Effort | Exit criteria |
|---|---|---|---|---|
| 1.1 | Vectors/geometry: Vector2/2i/3/3i/4/4i, Rect2/2i, Transform2D, Plane, Quaternion, AABB, Basis, Transform3D, Projection, Color + ops from `variant_op` semantics | 0.3 | L | Golden tests vs C++ outputs (bit-exact for float ops where C++ is deterministic; ULP tolerance documented otherwise); `#[deny(unsafe_code)]` |
| 1.2 | Math utils: MathFunc, noise, geometry2d (triangulate, offset, boolean via clipper2), geometry3d, AStar, BVH, ConvexHull, triangulate | 1.1 | M | Differential tests vs C++ unit tests (`tests/test_math*`) |
| 1.3 | Strings: String, StringName (interning), NodePath, UChar/Char, translation hooks | 1.1 | M | Golden tests vs C++ string tests; UTF-8/UTF-16 edge cases |
| 1.4 | Containers: Vector, Array (typed), Dictionary, HashMap, List, CowData, RID, ResourceID | 1.3 | M | Semantics tests (resize, sort stability, hash order caveats documented — **[UNKNOWN]**: Dictionary iteration order must match C++ exactly; verify in baseline) |

**Compat strategy:** these are internal primitives; parity proven by differential
tests against C++ behavior (same inputs → same outputs). **Risks:** float
determinism across platforms (**[UNKNOWN]** — document ULP policy); Dictionary
order (**[UNKNOWN]**). **Rollback:** crate unused by later phases until validated.
**Bench:** micro-benches (vector ops, string intern, dictionary lookup) vs
C++ equivalents measured via 0.5 harness.

---

## Phase 2 — Variant, Object, ClassDB (the reflection core)

**Scope:** `core/variant/*` (24/40-byte tagged union, 38 types, parser, ops,
constructors), `core/object/*` (Object, ClassDB, RefCounted, Signal, Callable,
method binding, property lists), `core/config/*` (ProjectSettings, Engine).

| PR | Milestone | Prereq | Effort | Exit criteria |
|---|---|---|---|---|
| 2.1 | Variant value types + memory layout + encode/decode | 1.4 | L | 38 types; golden tests for constructors/operators; serialization matches `.res` field encoding |
| 2.2 | Variant text/binary parse+save (`variant_parser`, `resource_format_binary` core flags) | 2.1 | M | Round-trip tests vs C++ outputs on generated fixtures |
| 2.3 | Object + ClassDB + bind macros (proc-macro `#[derive(GodotClass)]` equivalent of `GDCLASS`) | 2.1 | XL | 833-class registration feasible; method/property/signal binding parity tests |
| 2.4 | RefCounted/RefCounted semantics, Callable, Signal, ObjectID, `Object::call`/`emit_signal` | 2.3 | L | Differential tests vs `tests/test_object*`, leak checks (ASan/LSan in CI) |
| 2.5 | ProjectSettings, Engine, ConfigFile, global enums/constants from `extension_api` | 2.3 | M | Settings load/save identical; API JSON generation from Rust ClassDB matches `extension_api.json` shape |

**Compat strategy:** ClassDB + Variant **are** the public API surface (GDScript,
GDExtension, C# bind through them). Exit gate: generated API description matches
upstream `extension_api.json` for the registered subset (differential, not eyeballed).
**Risks:** binding macro expressiveness (**[ESTIMATE]**: proc-macros can cover
`bind_method`/`add_property`/`add_signal` patterns; **[UNKNOWN]**: exotic
`bind_methodfi` default-arg cases — inventory them in PR-2.3). **Rollback:** crate
not yet wired to host. **Bench:** Variant ops, method dispatch, property lookup.

---

## Phase 3 — OS, IO, resource formats

**Scope:** `core/os/*` (Thread/Mutex/Semaphore/Time/Memory/dynamic_library),
`core/io/*` (FileAccess/DirAccess/JSON/XML/Marshalls/Compression/PCK/ZIP/HTTP/
TCP/UDP/TLS/Image/Resource+Loader/Saver/Importer/UID), `core/crypto/*`.

| PR | Milestone | Prereq | Effort | Exit criteria |
|---|---|---|---|---|
| 3.1 | Threading primitives + Time + Memory (pure Rust: `std::thread`, `parking_lot`-class crates justified in `05-dependencies.md`) | 1.4 | M | Semantics tests (priority, defer, once); unsafe audited |
| 3.2 | FileAccess/DirAccess/JSON/XML/Marshalls/Compression (zstd/brotli via crates) | 2.1 | M | Byte-identical encode/decode goldens |
| 3.3 | Resource system: Resource, Loader/Saver registry, text `.tres/.tscn` | 2.4 | L | Round-trip C++↔Rust fixtures; UID files preserved |
| 3.4 | Binary `.res/.scn` (2,472-line format), PCK, ZIP | 3.3 | L | Byte-level golden tests; compatibility_test-style diffs |
| 3.5 | Image + codecs (png/webp/jpeg/tga/bmp/hdr/exr/ktx/dds/astc — via pure-Rust crates where possible) | 3.2 | M | Pixel-identical decode vs C++ on corpus |
| 3.6 | HTTP/TCP/UDP/TLS (rustls-class), crypto (AES/Hashing) | 3.1 | M | Differential vs `tests/core/`; license/security audit recorded |

**Compat strategy:** file formats are observable behavior — byte-level goldens
required. **Risks:** codec parity (**[UNKNOWN]**: EXR/ASTC edge cases),
floating-point text formatting (`%.17g`-style — must match exactly).
**Rollback:** per-PR revert; format writers keep C++ as authority until 3.4 exit.

---

## Phase 4 — Servers skeleton (headless-capable)

**Scope:** `servers/*` interfaces + headless/dummy implementations:
DisplayServer (headless), AudioServer (+dummy driver), TextServer (fb/fallback
subset), PhysicsServer2D/3D (dummy + manager), NavigationServer, XRServer,
CameraServer, RenderingServer (dummy), MovieWriter, debugger server side.

| PR | Milestone | Prereq | Effort | Exit criteria |
|---|---|---|---|---|
| 4.1 | Server trait abstractions matching C++ virtual interfaces (RID-based) | 2.4 | L | Interface parity doc + compile-time coverage vs C++ headers |
| 4.2 | DisplayServer headless + input/event queue + windowing API surface | 4.1 | M | Event semantics golden tests (mock display_server tests ported) |
| 4.3 | AudioServer + dummy driver + AudioStream resampler/effects API | 4.1 | M | API parity; resampler differential tests |
| 4.4 | TextServer fb (fallback): shaping-free layout subset first; adv (HarfBuzz/ICU) later in Phase 8 | 4.1 | L | Text layout goldens vs C++ on corpus |
| 4.5 | Physics dummy + manager + wrap semantics (threaded wrapper protocol) | 4.1 | M | Server lifecycle/state sync tests |

**Risks:** threaded-server command-queue semantics are subtle (**[FACT]**
`wrap_mt` patterns exist for every server; **[UNKNOWN]**: exact ordering
guarantees — extract from source during PR-4.1). **Rollback:** servers unused
until Phase 6 wiring. **Bench:** server call overhead (null device).

---

## Phase 5 — Rendering (RenderingDevice + RendererRD + drivers)

**Scope:** `servers/rendering/*`, `drivers/vulkan/*`, `drivers/gles3/*`,
`drivers/metal/*`, `drivers/d3d12/*`, `drivers/egl/*`, shader compiler
(`shader_language.cpp` → Rust), GLSL/SPIR-V/HLSL/Metal paths, `glsl_builders`.

| PR | Milestone | Prereq | Effort | Exit criteria |
|---|---|---|---|---|
| 5.1 | Godot shader language → SPIR-V (via `naga`/`glsl` crate — justified in 05) | 2.4 | XL | Shader compile differential tests vs glslang output on shader corpus |
| 5.2 | RenderingDevice abstraction + Vulkan backend (`ash`-class crate) | 4.1, 5.1 | XL | GPU validation-layer clean; golden screenshots vs C++ baseline (tolerance policy documented) |
| 5.3 | RendererRD storage + forward_mobile | 5.2 | XL | 2D demo renders; image-diff harness |
| 5.4 | Forward_clustered (3D) | 5.3 | XL | 3D demo renders; FPS within variance band of baseline |
| 5.5 | Canvas render path (2D batching) | 5.3 | L | 2D demo parity + FPS |
| 5.6 | GLES3/ANGLE path (optional tier — see 07-decisions ADR-002) | 5.3 | XL | OpenGL demo parity or documented scope decision |
| 5.7 | Metal / D3D12 backends | 5.4 | XL | Per-platform CI screenshots |
| 5.8 | Effects: sky, particles, fog, decals, GI (VoxelGI/LightmapGI), MSAA/FXAA/TAA/SMAA, HDR, tonemap | 5.4 | L | Image-diff goldens |

**Risks:** GPU determinism across vendors (**[FACT]** — upstream tolerates
image diffs; use upstream's own tolerance approach); SPIR-V divergence from
glslang (**[UNKNOWN]** — golden corpus will reveal). **Rollback:** C++ renderer
remains default until 5.3+ exit; Rust renderer behind feature flag.
**Bench:** frame time p50/p95, draw calls, GPU time on identical scenes.

---

## Phase 6 — Scene tree, Viewport, 2D

**Scope:** `scene/main/*` (Node, NodePath wiring, SceneTree, Viewport, Window,
MainLoop, EngineLoop), `scene/2d/*`, `scene/gui` minimal (Control basics),
`scene/resources` for 2D, `main/main.cpp` bootstrap (Rust `main`).

| PR | Milestone | Prereq | Effort | Exit criteria |
|---|---|---|---|---|
| 6.1 | Node/SceneTree lifecycle, process/physics/notifications, groups, signals | 4.x, 2.4 | XL | Lifecycle differential tests vs C++ on scripted scenarios |
| 6.2 | Rust `main` bootstrap (args, ProjectSettings, servers init order, MainLoop) | 6.1 | L | Headless `--quit` startup parity (within variance); identical CLI behavior |
| 6.3 | Viewport/Window/camera + input routing | 6.2 | L | Event-flow golden tests |
| 6.4 | 2D nodes (sprites, polygons, particles2D, camera2D, lights2D, tilemap...) + PackedScene instantiate | 5.5, 6.3 | XL | Scene load/instantiate identical to C++; 2D demo runs |
| 6.5 | Animation system (AnimationPlayer/Tree, Tween) | 6.4 | L | Deterministic playback goldens |

**Exit gate (major):** headless Rust engine runs the C++ test scenes with
matching observable output. **Rollback:** feature flag `engine=rust|cpp` in CI
comparison job only (not shipped).

---

## Phase 7 — GDScript

**Scope:** `modules/gdscript/*` — tokenizer, parser, analyzer, compiler (bytecode
format!), VM, disassembler, linter, LSP, test runner. 704 `.gd` / 511 `.out` goldens.

| PR | Milestone | Prereq | Effort | Exit criteria |
|---|---|---|---|---|
| 7.1 | Tokenizer + parser (error messages, positions) | 2.5, 6.1 | L | Parse goldens on 704 scripts |
| 7.2 | Analyzer (types, inference, static errors) | 7.1 | L | Analyzer outputs match goldens |
| 7.3 | Compiler + VM (bytecode compatibility policy — ADR-003: match upstream bytecode or recompile-only; **[UNKNOWN]** until bytecode format audited) | 7.2 | XL | All 511 golden outputs pass |
| 7.4 | Builtin functions/operators parity (`@GDScript`, math, string, array/dict APIs) | 7.3 | L | API parity vs docs |
| 7.5 | LSP + editor integration surface | 7.4 | M | LSP protocol tests |
| 7.6 | Test runner wired into Rust CI (same goldens) | 7.3 | S | CI job runs all 704 |

**Compat strategy:** goldens are the contract; upstream `.out` files untouched.
**Rollback:** GDScript crate isolated; C++ module remains authority until 7.3+.
**Bench:** script throughput (fib, loops) vs C++ VM — identical workloads.

---

## Phase 8 — 3D, physics, navigation, text-adv, audio-real

**Scope:** `scene/3d/*`, `modules/godot_physics_2d/3d` (or Jolt — ADR-004),
`modules/navigation*`, `modules/text_server_adv` (HarfBuzz/ICU via crates),
audio drivers (ALSA/Pulse/CoreAudio/WASAPI/XAudio2/web).

| PR | Milestone | Prereq | Effort | Exit criteria |
|---|---|---|---|---|
| 8.1 | Physics2D port (BVH, SAT, joints) | 6.4, 4.5 | XL | Deterministic replay tests vs C++ (`tests/` physics cases); step-time bench |
| 8.2 | Physics3D port (GJK/EPA, BVH) | 8.1 | XL | Same as 8.1 |
| 8.3 | 3D nodes (mesh, skeleton, IK, lights, cameras, GI, particles3d, decal, fog, voxel, lightmap) | 5.4 | XL | 3D demo parity |
| 8.4 | Navigation2D/3D + Recast/Detour (crate or port) | 8.2 | L | Path goldens |
| 8.5 | TextServer adv: HarfBuzz/ICU via mature crates | 4.4 | L | Complex-script layout goldens |
| 8.6 | Real audio drivers per platform | 4.3 | M | Device smoke tests in CI where available |

**ADR-004 (pending in 07):** physics engine choice — port `godot_physics_*`
(exact behavior parity) vs adopt `rapier`/`parry` crates (maintenance win,
behavior divergence risk). Default recommendation: **port godot_physics** for
parity; revisit if velocity insufficient.

---

## Phase 9 — GUI + editor

**Scope:** `scene/gui/*` (full Control set, CodeEdit, ThemeDB), `editor/*`
(314 .cpp: EditorNode, inspector, importers, exporters, debugger, plugins,
project manager, asset library, version control).

| PR | Milestone | Prereq | Effort | Exit criteria |
|---|---|---|---|---|
| 9.1 | Full GUI control set + Theme + focus/tooltip/scale | 6.4 | XL | Widget golden tests (render + input) |
| 9.2 | CodeEdit/TextEdit + syntax highlight | 7.5 | L | Editor scripting parity |
| 9.3 | Editor core: EditorNode, scene dock, inspector, node dock | 9.1 | XL | Workflow scripts (headless editor actions) match C++ |
| 9.4 | Importers (texture, audio, font, SVG, glTF, FBX...) | 3.5 | L | Imported artifacts byte-comparable |
| 9.5 | Exporters + templates per platform | 10.x | XL | Exported projects run |
| 9.6 | Debugger, profiler, performance monitors | 6.1 | L | Remote-debug protocol parity (**[UNKNOWN]**: protocol compatibility — audit in PR) |
| 9.7 | Plugins/AssetLibrary/VersionControl surfaces | 9.3 | M | Plugin API parity tests |

**Rollback:** editor stays C++ until 9.3 exit criteria met; side-by-side CI.

---

## Phase 10 — Platforms & export templates

**Scope:** `platform/*` (7), `drivers/*` platform backends, export templates.

| PR | Milestone | Prereq | Effort | Exit criteria |
|---|---|---|---|---|
| 10.1 | linuxbsd (X11+Wayland) full | 6.x, 5.x | XL | Desktop parity; CI green |
| 10.2 | windows (Win32 via `windows-rs`) | 10.1 | XL | CI green, D3D12 optional |
| 10.3 | macos (Cocoa via `objc2`) | 10.1 | XL | CI green, Metal |
| 10.4 | android (JNI via `jni` crate) | 10.2 | XL | CI green, APK export |
| 10.5 | ios/visionos | 10.3 | L | CI green |
| 10.6 | web (wasm via `wasm-bindgen`) | 10.1 | XL | CI green, threads/no-threads |
| 10.7 | Export templates + PCK pipeline | 9.5 | M | Templates build in CI |

---

## Phase 11 — GDExtension host, plugins, cutover

| PR | Milestone | Prereq | Effort | Exit criteria |
|---|---|---|---|---|
| 11.1 | Rust GDExtension host implementing `gdextension_interface` (JSON-driven) | 2.4 | XL | `extension_api_validation` chains pass; godot-cpp-built ext loads (**[FACT]** CI validates godot-cpp 4.5 today) |
| 11.2 | GDScript-as-extension? No — plugins via editor API parity | 9.x | M | Sample plugins run unmodified |
| 11.3 | **Cutover:** Rust engine default in CI; C++ build optional | all phases | L | All parity gates green; benchmark no-material-regression gate green |
| 11.4 | **Retire C++/SCons:** remove `core/scene/servers/...` C++ sources? — **not in one PR**; retire subsystem-by-subsystem after 11.3; final removal PR when zero references | 11.3 | XL | Final engine contains no C++ (grep-verified); SCons removed; license/attribution preserved |
| 11.5 | Bridge deletion (if ADR-001=A): `crates/bridge/` removed, CI asserts absence | 11.3 | S | `grep` gate in CI |
| 11.6 | Security/memory/license audits documented; unsafe inventory (`cargo-geiger`-class) | 11.4 | M | Audit docs in-repo; unsafe lines all justified in `docs/rust-port/audits/` |
| 11.7 | Final benchmarks + artifacts published | 11.4 | M | Variance report vs Phase-0 baseline; no material regression |

---

## Dependency graph (summary)

```
0.1 → 0.2 (CI baseline) ─┐
0.1 → 0.3 (workspace) ───┼→ 1.x → 2.x → 3.x → 4.x → 5.x ─┐
                       └→ 0.5 (bench harness)             ├→ 6.x → 7.x (GDScript)
                       ADR-001 decision gates impl start   ├→ 8.x (3D/physics/text)
                                                           ├→ 9.x (GUI/editor) → 10.x (platforms)
                                                           └→ 11.x (GDExtension, cutover, retirement)
```

Parallelization allowed only across independent crates (e.g., 1.x math while
0.2 runs; 5.x rendering research while 7.x GDScript proceeds) — reconcile via
Phase-2 integration PRs. **[FACT]** Rule from task: parallelize only independent
work; reconcile results.

## Global risks (with mitigations)

| Risk | Basis | Mitigation |
|---|---|---|
| Scale exceeds session/time budget | 1.63 M LOC **[FACT]**, multi-year **[ESTIMATE]** | Phased PRs; never label partial complete; resume checklist in README |
| Float/text formatting divergence breaks resource formats | C++ uses specific printf formats **[FACT]** | Golden byte tests from Phase 3 on |
| Dictionary/HashSet iteration order | **[UNKNOWN]** | Extract order behavior in baseline; match or document |
| GPU image variance | multi-vendor **[FACT]** | tolerance bands, upstream-style image diffs |
| Sandbox cannot build/test Rust or C++ | **[FACT]** `evidence/` | CI authority; sandbox for docs/small experiments only |
| GDScript bytecode format unknown coupling | **[UNKNOWN]** | ADR-003 after bytecode audit; goldens don't require bytecode match |
| Single blocking decision stalls integration | **[FACT]** | ADR-001 requested now; plan proceeds on docs |
