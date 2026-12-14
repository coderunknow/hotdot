# 04 — Subsystem Port Matrix

> **Status legend:** `not-started` → `in-progress` → `validated` (Rust passes
> parity tests vs C++ baseline) → `cutover` (Rust default in CI) → `retired`
> (C++ removed). Updated every PR. Current status: **50 `not-started`,
> 2 `in-progress`** (rows 3, 51 — Phase 0.3/1.1 started after ADR-001 decision;
> both pending CI validation, see `09-next-actions.md`).
>
> LOC = measured C++ lines (`00-audit.md` §3). Effort/Phase from `03-roadmap.md`.

| # | Subsystem | Source | LOC (est.) | Target crate(s) | Phase/Milestone | Status | Parity tests | Key risks / notes |
|---|---|---|---|---|---|---|---|---|
| 1 | Variant (38 types, ops, parser) | `core/variant/` | ~45k | `core-variant` | 2.1–2.2 | not-started | golden ops/serialize vs C++ | 24/40B layout; text fmt exactness |
| 2 | Object/ClassDB/RefCounted/Callable/Signal | `core/object/` | ~40k | `core-object` | 2.3–2.4 | not-started | `tests/test_object*` + API JSON diff | proc-macro binding coverage; 833 classes |
| 3 | Math (vectors, transforms, geometry, AStar, BVH) | `core/math/` | ~35k | `core-math` | 1.1–1.2 | **in-progress** (vectors Vector2/i+3/i+4/i incl. `is_*_approx`/`slerp`/`cubic_interpolate` (source-audited), geometry `Rect2`/`Rect2i`/`AABB`/`Plane`, `Transform2D` (full source-faithful port: invert/affine/rotation/scale/skew/xform), `Quaternion` (axis-angle/shortest-arc/euler/slerp/slerpni/log-exp/spherical-cubic), `Basis` (row-transposed storage, all 6 Euler orders, Jacobi diagonalize, quaternion conversion, looking_at, scale decomposition), `Transform3D` (xform incl. AABB/Plane, affine inverse, interpolate_with), `Projection` (perspective/ortho/frustum/HMD, Mesa invert, plane extraction, endpoints, Transform3D conversion), `Color` (packed 32/64-bit, HSV/OK-HSL/OK-HSV, sRGB transfer, blend, RGBE9995; String-tied APIs deferred), `Vector3::slerp`/`outer`, `Plane::intersect_3`/`get_center`, `Math::round`/`floor`/`ceil`/`fmod`/`pow`, `Math::*` core set in `math.rs` (lerp/lerp_angle/approx/wrap/snapped/cubic/asin-acos clamp/EulerOrder), `AStar3D`/`AStar2D` (exact SortArray heap, segment direction bookkeeping, partial paths, +9 tests; GDVIRTUAL/bindings deferred), `Geometry3D` complete except deprecated pointer overloads: segment/ray queries + closest points + clip_polygon, `MeshData`/`build_convex_mesh`/`optimize_vertices` (audit fix: edge face ids), `build_*_planes`/`compute_convex_mesh_points`, `wrap_geometry` (voxel wrap), `tetrahedralize_delaunay`, `generate_edf`/`generate_sdf8` (+15 tests), `MathFuncs` gap closure — angle cubics, move/rotate_toward, pingpong/fract, db conversion, integer overflow helpers, snap grid, fast_ftoi, full trig surface, ease/step_decimals/range_step_decimals/larger_prime, modf, half-float (halfbits/half_to_float/make_half_float), i32/u32/u64 integer overloads, sinc/sincn/atan2/log1p/log2/is_nan/is_inf (+9 tests; `halfptr_to_float` pointer variant deferred), `RandomPCG` (bit-exact PCG32 + randd/randf/randfn/rand_weighted + global Math::rand family; Python reference vectors), `RandomNumberGenerator` wrapper, `Face3` (split_by_plane/projection/SAT intersects_aabb; operator String + intersects_aabb2 deferred) + `ClockDirection`, `Geometry2D` (clipper-independent set: closest-point/distance segment variants, point-in-triangle, line/segment intersection, circle/rect intersect, polygon winding + ray-cast containment, segment-vs-polygon, convex_hull, bresenham, `triangulate_polygon`/`triangulate_delaunay` wired to `Triangulate`/`Delaunay2D`; +9 tests; clipper2 ops deferred (no crate on this network)), `QuickHull` (`build` → `MeshData`: snap-dedup simplex seed, horizon growth, coplanar merge; BTreeMap edge order deterministic; +4 tests), `Delaunay3D` (`tetrahedralize` Bowyer-Watson + 16³ grid, f64 for upstream R128 documented; +2 tests), `TransformInterpolator` (find_method lerp/slerp/scaled-slerp classification, interpolate transform_2d/3d/basis ± via_method, checksum; +6 tests), `FastNoiseLite` F5 (3.41/3.64: `trait Noise` {1d,2d,2dv,3d,3dv} + `FastNoiseLiteEngine` f32 kernels with exact enum discriminants + Godot wrapper — two engines, offset Vector3, faithful 1d double-offset quirk; f32-shortest literals ×1628, 4 tables bit-identical; cellular/warp test setups ported with assertions; 8 tests → **240 green all 3 OS, clippy+fmt+bench SUCCESS @ `9d94810`**; Image texture APIs/GDVIRTUAL/f64 deferred and documented in-file) — PR #2 + this PR, tests green in CI on ubuntu/macos/windows (run `49115504955`); deferred pending dependent types/differential, not faked: exact negative-size rect/AABB edges, `Vector`-container xforms, `Projection`/`Color` String APIs + `Color::hash`/named palette + `Color` OK-color `gamut_clip_*` | differential vs `test_math*` (pending) | float determinism (ULP policy) |
| 4 | Strings/StringName/NodePath | `core/string/` | ~20k | `core-string` | 1.3 | not-started | `test_string*` goldens | interning semantics |
| 5 | Containers (Vector/Array/Dictionary/HashMap/List/CowData) | `core/templates/` | ~25k | `core-templates` | 1.4 | not-started | semantic tests | Dictionary iteration order **[UNKNOWN]** |
| 6 | OS primitives (Thread/Mutex/Time/Memory) | `core/os/` | ~15k | `core-os` | 3.1 | not-started | `tests/core/threads*` | unsafe audit |
| 7 | IO: File/Dir/JSON/XML/Marshalls/Compression/PCK/ZIP | `core/io/` | ~35k | `core-io` | 3.2, 3.4 | not-started | byte goldens | format byte-compat |
| 8 | Resource system + text/binary formats + UID | `core/io/resource*`, `scene/resources/` | ~30k | `core-resource` | 3.3–3.4 | not-started | round-trip C++↔Rust | `.res/.scn` 2,472-line format |
| 9 | Image + codecs | `core/io/image*`, modules (png/webp/…) | ~25k | `core-image` + codec crates | 3.5 | not-started | pixel-identical corpus | EXR/ASTC edge cases **[UNKNOWN]** |
| 10 | HTTP/TCP/UDP/TLS + crypto | `core/io/http*`, `core/crypto/` | ~15k | `core-net`, `core-crypto` | 3.6 | not-started | `tests/core/crypto*` | rustls-class dep justification |
| 11 | ProjectSettings/Engine/ConfigFile | `core/config/` | ~8k | `core-config` | 2.5 | not-started | settings round-trip | — |
| 12 | Input/InputMap/events | `core/input/` | ~12k | `core-input` | 4.2 | not-started | event goldens | — |
| 13 | Debugger/profiler core | `core/debugger/`, `core/profiling/` | ~10k | `core-debugger` | 9.6 | not-started | protocol parity **[UNKNOWN]** | remote debug protocol audit |
| 14 | GDExtension host | `core/extension/` (8,172 LOC) | ~8k | `gdext-host` | 11.1 | not-started | `extension_api_validation` chains + godot-cpp CI | ABI JSON 9,327 lines, 1,125 fns |
| 15 | Scene: Node/SceneTree/MainLoop | `scene/main/` | ~40k | `scene-core` | 6.1–6.2 | not-started | lifecycle scenario diffs | process/physics/notification order |
| 16 | Viewport/Window/camera | `scene/main/viewport.cpp` (5,952), `window.cpp` (4,463) | ~15k | `scene-core` | 6.3 | not-started | input-flow goldens | — |
| 17 | 2D nodes + PackedScene | `scene/2d/`, `scene/resources/packed_scene*` | ~60k | `scene-2d` | 6.4 | not-started | scene instantiate identical | local-to-scene remap semantics |
| 18 | GUI controls | `scene/gui/` | ~90k | `scene-gui` | 9.1 | not-started | widget goldens | Theme/focus/scale |
| 19 | 3D nodes | `scene/3d/` | ~90k | `scene-3d` | 8.3 | not-started | 3D demo parity | skeleton/IK complexity |
| 20 | Animation | `scene/animation/` | ~40k | `scene-animation` | 6.5 | not-started | playback goldens | blend tree determinism |
| 21 | Resources: mesh/material/shader/texture/font/curve/env | `scene/resources/` | ~70k | `core-resource` ext | 5–8 | not-started | format round-trips | shader resource linkage |
| 22 | RenderingServer + RenderingDevice | `servers/rendering/` (RenderingServer 8,040; RenderingDevice 20,872) | ~80k | `render-server` | 4.1, 5.2 | not-started | device-level validation | command queue threading |
| 23 | RendererRD (Forward+/Mobile/canvas) | `servers/rendering/renderer_rd/` | ~60k | `render-rd` | 5.3–5.5 | not-started | image-diff goldens | GPU vendor variance |
| 24 | Shader language + SPIR-V/HLSL/Metal paths | `servers/rendering/shader_*`, `glsl_builders.py` | ~25k | `shader-compiler` | 5.1 | not-started | compile differential vs glslang | glslang divergence **[UNKNOWN]** |
| 25 | Vulkan driver | `drivers/vulkan/` | ~20k | `gfx-vulkan` (ash-class) | 5.2 | not-started | validation-layer clean | mature-crate requirement |
| 26 | GLES3/ANGLE driver | `drivers/gles3/` (578-line builder + rasterizers) | ~30k | `gfx-gles3` | 5.6 | not-started | demo parity or ADR scope | may be scoped down (ADR-002) |
| 27 | Metal driver | `drivers/metal/` | ~15k | `gfx-metal` (objc2-class) | 5.7 | not-started | CI screenshots | — |
| 28 | D3D12 driver | `drivers/d3d12/` | ~25k | `gfx-d3d12` (windows-rs) | 5.7 | not-started | CI screenshots | — |
| 29 | PhysicsServer2D + godot_physics_2d | `servers/physics_2d/`, `modules/godot_physics_2d/` | ~40k | `physics-2d` | 8.1 | not-started | replay vs C++ | determinism; ADR-004 (vs rapier) |
| 30 | PhysicsServer3D + godot_physics_3d | `servers/physics_3d/`, `modules/godot_physics_3d/` | ~45k | `physics-3d` | 8.2 | not-started | replay vs C++ | ADR-004 |
| 31 | Jolt module (optional backend) | `modules/jolt_physics/` (925K dir) | — | `physics-jolt` (bindgen-free Rust binding?) | deferred | not-started | — | Jolt is C++ — pure-Rust dep problem; **[UNKNOWN]** feasibility → likely `not-in-scope` unless ADR |
| 32 | Navigation2D/3D + Recast | `servers/navigation*`, `modules/navigation*` | ~35k | `navigation` | 8.4 | not-started | path goldens | Recast C++ → port or crate |
| 33 | AudioServer + effects + resampler | `servers/audio/` | ~25k | `audio-server` | 4.3 | not-started | resampler differential | — |
| 34 | Audio drivers (ALSA/Pulse/CoreAudio/WASAPI/XAudio2/Web) | `drivers/alsa/ pulseaudio/ coreaudio/ wasapi/ xaudio2/ web/` | ~20k | `audio-driver-*` | 8.6 | not-started | CI smoke | per-platform crates |
| 35 | TextServer fb (fallback) | `modules/text_server_fb/` | ~15k | `text-fb` | 4.4 | not-started | layout goldens | — |
| 36 | TextServer adv (HarfBuzz/ICU) | `modules/text_server_adv/` | ~20k | `text-adv` (hb/ICU crates) | 8.5 | not-started | complex-script goldens | ICU crate maturity |
| 37 | DisplayServer (headless first) | `servers/display/`, `platform/*/display_server*` | ~40k | `display-*` per platform | 4.2, 10.x | not-started | mock tests | X11/Wayland/Win32/Cocoa/JNI/Emscripten |
| 38 | XR server | `servers/xr/` | ~10k | `xr-server` | deferred | not-started | — | OpenXR module C++ (**[UNKNOWN]** scope) |
| 39 | GDScript (tokenizer/parser/analyzer/compiler/VM/LSP) | `modules/gdscript/` (41,750 LOC) | ~42k | `gdscript` | 7.1–7.6 | not-started | 704 `.gd` / 511 `.out` goldens | bytecode policy ADR-003 |
| 40 | Editor core (EditorNode, docks, inspector) | `editor/` (314 .cpp, editor_node 9,983) | ~120k | `editor-core` | 9.3 | not-started | headless workflow scripts | largest single surface |
| 41 | Editor importers | `editor/import/` | ~25k | `editor-import` | 9.4 | not-started | artifact byte-compare | — |
| 42 | Editor exporters + templates | `editor/export/`, `platform/*/export/` | ~30k | `editor-export` | 9.5, 10.7 | not-started | exported project runs | — |
| 43 | Editor debugger/plugins/assetlib/VCS | `editor/plugins/`, `editor/debugger/` | ~40k | `editor-plugins` | 9.6–9.7 | not-started | plugin API parity | remote protocol **[UNKNOWN]** |
| 44 | Project manager | `editor/` project_manager* | ~8k | `editor-pm` | 9.3 | not-started | workflow parity | — |
| 45 | Main bootstrap | `main/main.cpp` (5,458) | ~7k | `engine-main` | 6.2 | not-started | startup/CLI parity | init order critical |
| 46 | Modules: gltf/fbx import | `modules/gltf/`, `modules/fbx/` | ~30k | `import-3d` | 9.4 | not-started | import goldens | FBX SDK-free but complex |
| 47 | Modules: multiplayer/webrtc/websocket/enet | `modules/multiplayer*`, `webrtc`, `websocket`, `enet` | ~30k | `net-*` | post-9 | not-started | protocol tests | ENet crate exists; WebRTC Rust mature? **[UNKNOWN]** |
| 48 | Modules: visual_shader, noise, csg, gridmap, tilemap, lightmapper | `modules/*` | ~60k | various | post-8 | not-started | feature tests | — |
| 49 | C# / mono | `modules/mono/` (4.1 MB) | — | out-of-scope initially | deferred | not-started | — | ADR-005: C# support strategy (**[UNKNOWN]**: .NET hosting in Rust) |
| 50 | Tests harness (doctest → Rust) + benches | `tests/` (76,802 LOC) | — | `engine-tests` + colocated `crates/*/benches/` | 0.3+ | **in-progress** (Phase 0.5 bench harness delivered: criterion 0.7 Vector2 benches, `cargo bench --no-run` CI gate, master-push run vs cached baseline with `::notice::` time/change annotations; doctest port still not-started) | port incrementally per phase; criterion change bands per ADR-007 | parity = same assertions |
| 51 | Build system (SCons → Cargo) | `SConstruct`+builders (4,789 py LOC) | — | Cargo workspace + `build.rs` | 0.3, ongoing | **in-progress** — **Phase 0.3 exit MET**: Rust CI green (fmt/clippy/test ×3 OS + prek) **and** SCons full matrix green on master (run `49081984410`, 20/20 ✅); Cargo workspace + measurement steps merged (PRs #2–#3) | CI dual-build | retire SCons at 11.4 |
| 52 | Codegen (GLSL/SCU/interface headers) | `glsl_builders.py`, `scu_builders.py`, `make_interface_header.py` | ~1.6k py | `build.rs`/proc-macros | with 5.1, 0.3 | not-started | generated-output diffs | — |

**Totals:** 52 rows; 0 `validated`; 2 `in-progress` (rows 3, 51); 50
`not-started`. Update this table in every milestone PR (status, parity tests
executed, actual vs estimated effort).
