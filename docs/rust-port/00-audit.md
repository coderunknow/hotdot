# 00 — Repository Audit

> All claims grounded in source/build/test evidence at commit `f2547cf`.
> Labels: **[FACT]** = verified in source/sandbox; **[ESTIMATE]** = reasoned projection;
> **[UNKNOWN]** = not verified, needs experiment.

## 1. Identity & version

- **[FACT]** Godot Engine 4.9-dev (`version.py`: major=4, minor=9, patch=0, status=dev).
- **[FACT]** Commit `f2547cfeeaad81e43a4537c58ee5b27f2eaa19d7` (2026-12-11),
  grafted shallow clone (`git rev-parse --is-shallow-repository` = true),
  `origin = https://github.com/coderunknow/hotdot.git`, branch `arena/eaf7944b-hotdot`.
- **[FACT]** Upstream divergence: this checkout is a direct mirror of
  `godotengine/godot` at the above commit (PR #126350 merge). No local divergence
  beyond the Arena branch. Upstream is actively developed (4.9-dev); any Rust port
  must track upstream API/format changes or freeze a baseline. See `07-decisions.md` ADR-001.

## 2. License

- **[FACT]** Engine license: MIT (`LICENSE.txt`, 2014–present Godot contributors,
  2007–2014 Juan Linietsky / Ariel Manzur). Permissive; Rust port may be MIT (or
  MIT/Apache-2.0 dual) without copyleft obligations.
- **[FACT]** Thirdparty (70 vendored libs, 136 MB): predominantly MIT (26),
  Apache-2.0 (14), BSD-3-Clause (11), OFL-1.1 (fonts, 14), zlib, libpng/zlib.
  Full inventory in `thirdparty/README.md`. No GPL found in the top-level license
  counts. **Action:** per-lib license audit required before replacing/wrapping
  (see `05-dependencies.md`); OFL fonts and Apache-2.0 (patent grant) need care.
- **[FACT]** `COPYRIGHT.txt` (100 KB) + `AUTHORS.md` / `DONORS.md` present.
  Rust port must preserve attribution.

## 3. Scale (FACT — measured in sandbox)

| Area | `.cpp` files | LOC (`.cpp`+`.h`) | Notes |
|---|---|---|---|
| `core/` | 178 | 171,958 | Variant, Object/ClassDB, OS, IO, math, string, templates |
| `scene/` | 344 | 330,883 | 2D/3D/GUI/animation/resources/main (SceneTree, Viewport, Window) |
| `servers/` | 171 | 183,346 | Rendering, physics, audio, text, display, navigation, XR |
| `editor/` | 314 | 320,886 | EditorNode (9,983-line `.cpp`), import/export, plugins, debugger |
| `modules/` | 452 | 352,790 | 61 modules incl. gdscript (41,750 LOC), mono (4.1 MB), openxr, gltf |
| `platform/` | 99 | 96,980 | 7 platforms (android, ios, linuxbsd, macos, visionos, web, windows) |
| `drivers/` | 68 | 90,452 | Vulkan, GLES3, D3D12, Metal, EGL, audio (ALSA/Pulse/CoreAudio/WASAPI/XAudio2) |
| `main/` | 4 | 7,269 | `main.cpp` (5,458 lines) — bootstrap, MainLoop, Performance |
| `tests/` | — | 76,802 | doctest-based unit tests + GDScript test runner |
| **Total (core+scene+servers+editor+modules+platform+drivers+main+tests)** | **~1,630 files** | **~1.63 M LOC** | Plus 4,344 `.h`, 948 `.c`, 719 `.gd`, 833 `doc/classes/*.xml` |

- **[FACT]** 833 documented classes (`doc/classes/*.xml`), 61 modules (`modules/`),
  7 platforms (`platform/*/detect.py`), 5 rendering backends (Vulkan, GLES3, D3D12,
  Metal, EGL/ANGLE), 12 editor plugin files, 70 thirdparty libs.
- **[ESTIMATE]** This is comparable to rewriting a AAA engine. At Godot's own
  velocity (10+ years, hundreds of contributors), a full Rust rewrite is a
  **multi-year, multi-person program**, not a single-session task. See `02-feasibility.md`.

## 4. Architecture (FACT — from source layout)

```
main/main.cpp          Bootstrap, MainLoop, Performance, splash, Steam tracker
core/                  Variant, Object/ClassDB, OS abstraction, IO/Resources,
                       math, string, templates, crypto, input, debugger, extension (GDExtension host)
scene/                 Node hierarchy (Node/Node2D/Node3D/Control), SceneTree, Viewport,
                       Window, CanvasItem, resources (PackedScene, Mesh, Material, Animation...),
                       theme, GUI, 2D/3D, physics bodies, navigation
servers/               RenderingServer, PhysicsServer2D/3D, AudioServer, TextServer,
                       DisplayServer, NavigationServer2D/3D, XRServer, CameraServer
                       + RenderingDevice (Vulkan/Metal/D3D12 abstraction), shader compiler
drivers/               Concrete backends: vulkan, gles3, d3d12, metal, egl, audio, png, sdl...
platform/              Per-OS: OS impl, DisplayServer, audio, input, export, JNI/Cocoa/Win32/Emscripten
modules/               Optional features: gdscript, mono (C#), gltf, fbx, openxr, jolt_physics,
                       godot_physics_2d/3d, text_server_adv/fb, multiplayer, webrtc, websocket...
editor/                EditorNode, importers, exporters, inspector, debugger, plugins,
                       project manager, version control, asset library
tests/                 doctest unit tests (core/scene/servers) + GDScript runner + compatibility_test
```

- **[FACT]** Central abstractions: `Variant` (38 types, `core/variant/variant.h`),
  `Object` + `ClassDB` (reflection, method/property/signal binding, `core/object/`),
  `Ref<T>` / `RefCounted` (reference counting), `RID` (resource handles),
  `ResourceLoader/Saver` + `ResourceFormatLoader/Saver` (`.tres/.res/.tscn/.scn/.gd/.import`),
  `RenderingServer` / `RenderingDevice` (rendering), `PhysicsServer2D/3D`,
  `AudioServer`, `TextServer`, `DisplayServer`, `SceneTree` / `Viewport` / `Window`.
- **[FACT]** `Variant` is 24 bytes (float) / 40 bytes (double), tagged union with
  heap-allocated Array/Dictionary/PackedArrays. `Variant::Type` enum has 38 values
  (NIL..VARIANT_MAX). `variant_op.cpp` implements operators; `variant_parser.h`
  parses text format. This is the foundation for GDScript, resources, and GDExtension.
- **[FACT]** `ClassDB` (`core/object/class_db.cpp`, 2,145 lines) + `Object`
  (2,651 lines) provide reflection: `bind_method`, `add_property`, `add_signal`,
  `GDCLASS` macro, `MethodBind`. 833 classes registered. Rust equivalent must
  reproduce reflection semantics exactly (property lists, method binding, signals,
  inheritance, `ObjectID`).
- **[FACT]** `main.cpp` (5,458 lines) bootstraps everything: OS, servers, SceneTree,
  editor vs template, export, debugger. Rust `main` must reproduce startup order,
  command-line args, project settings, and error handling.

## 5. Build system (SCons)

- **[FACT]** SCons 4.4+ / Python 3.10+ (`SConstruct` header). 1,281-line `SConstruct`,
  1,703-line `methods.py`, 502-line `platform_methods.py`, 449-line `scu_builders.py`,
  276-line `glsl_builders.py`, 578-line `gles3_builders.py`. Total ~4,789 lines of
  Python build logic.
- **[FACT]** Targets: `editor`, `template_release`, `template_debug`. Platforms:
  `linuxbsd`, `macos`, `windows`, `android`, `ios`, `visionos`, `web`. Arch: `x86_64`,
  `x86_32`, `arm64`, `arm32`, `wasm32` (via Emscripten). Options include `dev_build`,
  `threads`, `vulkan`, `opengl3`, `d3d12`, `metal`, `accesskit`, `angle`, `sdl`,
  `tests`, `scu_build`, `precision=single|double`, `disable_2d/3d/physics/navigation/xr`,
  `module_*_enabled`, `custom_modules`, `build_profile`.
- **[FACT]** Code generation: `core_builders.py`, `editor_builders.py`,
  `template_builders.py`, `main_builders.py`, `modules_builders.py`, `test_builders.py`,
  `platform_builders.py`, plus `glsl_builders.py` / `gles3_builders.py` (shader → C++),
  `scu_builders.py` (single compilation units), `make_interface_header.py` /
  `make_wrappers.py` (GDExtension). Rust port must replace all codegen with
  `build.rs` / proc-macros / `include!` equivalents. See `06-architecture.md`.
- **[FACT]** No `Cargo.toml` / `Cargo.lock` / `rust-toolchain*` exists. `.gitignore`
  has no Rust entries. Cargo workspace must be added without breaking SCons
  (see `03-roadmap.md` Phase 0).

## 6. CI (FACT — `.github/workflows/`)

- **[FACT]** 8 workflows: `linux_builds.yml`, `macos_builds.yml`, `windows_builds.yml`,
  `android_builds.yml`, `ios_builds.yml`, `visionos_builds.yml`, `web_builds.yml`,
  `static_checks.yml`, plus `runner.yml` aggregator.
- **[FACT]** Linux matrix: Editor w/ Mono, Editor w/ doubles + GCC sanitizers
  (ASan/UBSan, mold), Editor w/ clang sanitizers (ASan/UBSan, lld), Editor w/ TSan,
  Template w/ Mono (release/debug), Minimal template (everything disabled).
  Timeout 120 min/job, 14 GB runner disk limit noted in workflow comments.
- **[FACT]** Other platforms: macOS (x86_64 + arm64, Vulkan SDK, ANGLE, AccessKit),
  Windows (MSVC + clang-cl + MinGW, D3D12 SDK, ANGLE), Android (arm32/arm64, Java 17,
  AccessKit, Swappy, Perfetto), iOS/visionOS (arm64, Xcode), Web (Emscripten,
  threads/no-threads).
- **[FACT]** Static checks: `prek` (formatting), `.gitignore` checks, `clangd-tidy`,
  doc checks. Unit tests run on macOS/Windows/Linux editor builds.
  `GODOT_CPP_BRANCH=4.5` validated on one Linux editor build (godot-cpp compat).
- **[FACT]** Sandbox cannot replicate CI (see `01-baseline.md`): 2 CPUs, 3.8 GiB RAM,
  no `pkg-config`, no X11/GL/Vulkan/ALSA headers, no Rust toolchain.

## 7. Platforms (FACT)

| Platform | Display / OS impl | Rendering | Audio | Notes |
|---|---|---|---|---|
| linuxbsd | X11 + Wayland (`platform/linuxbsd/x11/`, `wayland/`) | Vulkan, GLES3 (EGL), ANGLE | ALSA, PulseAudio | Primary dev platform; CI ubuntu-24.04 |
| macos | Cocoa/AppKit (`.mm`, `display_server_macos*`) | Metal, Vulkan (MoltenVK), GLES3 (ANGLE) | CoreAudio | arm64 + x86_64; Xcode, Vulkan SDK |
| windows | Win32 (`display_server_windows.cpp`) | D3D12, Vulkan, GLES3 (ANGLE) | WASAPI, XAudio2 | MSVC/clang-cl/MinGW; D3D12 SDK |
| android | JNI (`java_godot_*`, `jni_singleton`) | Vulkan, GLES3 | OpenSL | arm32/arm64; Gradle, Java 17 |
| ios | UIKit (`.mm`, `display_server_ios`) | Metal, Vulkan | CoreAudio | arm64; Xcode |
| visionos | UIKit + RealityKit (`.mm`) | Metal | CoreAudio | arm64 |
| web | Emscripten (`display_server_web.cpp`, `godot_js.h`) | WebGL2/GLES3, WebGPU (future) | WebAudio | wasm32; threads/no-threads; Emscripten |

- **[FACT]** Platform code is inherently C/C++ OS APIs (Win32, Cocoa, JNI, Emscripten).
  Rust port must access these via mature audited crates (`windows-rs`, `objc2`,
  `jni`, `wasm-bindgen`, `ash`, `wgpu`, etc.). See `05-dependencies.md`.
- **[FACT]** Each platform has `detect.py`, `export/` (export templates), `api/`
  (platform API for plugins), `doc_classes/`. Rust port must reproduce export
  template generation per platform.

## 8. Subsystems (FACT — inventory for port matrix)

Full per-subsystem matrix in `04-port-matrix.md`. Summary:

- **Core:** Variant, Object/ClassDB, RefCounted, String/StringName/NodePath, math
  (Vector2/3/4, Basis, Transform, AABB, Quaternion, Projection, Geometry2D/3D,
  AStar, BVH, ConvexHull, Triangulate), templates (Vector, Array, Dictionary,
  HashMap, List), OS (Thread, Mutex, Semaphore, Time, Memory), IO (FileAccess,
  DirAccess, JSON, XMLParser, Marshalls, Compression, PCK, ZIP, HTTP, TCP/UDP/UDS,
  TLS/DTLS, Image, Resource/ResourceLoader/Saver/Importer/UID), crypto (AES,
  Hashing, Crypto), input (InputMap, InputEvent), config (ProjectSettings, Engine),
  debugger (RemoteDebugger), profiling, extension (GDExtension host).
- **Scene:** Node/Node2D/Node3D/Control, SceneTree, Viewport, Window, CanvasItem,
  GUI (Button, Label, TextEdit, CodeEdit, Tree, ItemList, containers...), 2D
  (Sprite2D, Polygon2D, Line2D, Particles2D, Camera2D, Light2D...), 3D (MeshInstance3D,
  Camera3D, Light3D, Skeleton3D, IK modifiers, Particles3D, Decal, FogVolume,
  VoxelGI, LightmapGI...), animation (AnimationPlayer, AnimationTree, BlendTree,
  SkeletonIK), audio (AudioStreamPlayer2D/3D), resources (PackedScene, Mesh,
  Material, Shader, Texture, Font, Curve, Gradient, Environment, Sky...),
  theme (ThemeDB, StyleBox), debugger.
- **Servers:** Rendering (RenderingServer, RenderingDevice, shader compiler,
  storage, renderer_rd Forward+/Mobile, dummy), Physics2D/3D (server + dummy +
  manager + wrap_mt), Audio (AudioServer, drivers, effects, resampler),
  Text (TextServer + dummy + extension), Display (DisplayServer + headless +
  accessibility), Navigation2D/3D, XR, Camera, MovieWriter, Debugger.
- **Drivers:** Vulkan, GLES3, D3D12, Metal, EGL/ANGLE, ALSA, PulseAudio, CoreAudio,
  WASAPI, XAudio2, PNG, SDL, AccessKit, backtrace, unix, windows, apple.
- **Modules (61):** gdscript (parser/analyzer/compiler/VM/LSP, 41,750 LOC),
  mono (C#, 4.1 MB), gltf, fbx, openxr, jolt_physics, godot_physics_2d/3d,
  text_server_adv (HarfBuzz/ICU) / text_server_fb (fallback), multiplayer,
  webrtc, websocket, enet, mbedtls, basis_universal, astcenc, etc., plus
  image/codec modules (bmp, dds, hdr, jpg, ktx, mp3, ogg, svg, tga, theora,
  tinyexr, vorbis, webp, zip), navigation, noise, csg, gridmap, tilemap,
  visual_shader, lightmapper_rd, etc.
- **Editor:** EditorNode, importers (texture, audio, font, shader, SVG, FBX...),
  exporters (PC, Android, iOS, macOS, Web, visionOS...), inspector, debugger,
  plugins, project manager, version control, asset library, themes, translations.
- **Main:** bootstrap, MainLoop, Performance, splash, Steam tracker.
- **Tests:** doctest unit tests (core/scene/servers), GDScript test runner
  (704 `.gd` + 511 `.out` golden files), compatibility_test (GDExtension API compat).

## 9. Dependencies (FACT)

- **[FACT]** 70 vendored thirdparty libs (136 MB). Key: SDL, Vulkan headers/volk,
  ANGLE, FreeType, HarfBuzz, ICU, Jolt Physics, RecastNavigation, ENet, mbedTLS,
  Basis Universal, ASTC encoder, MSDFGen, ThorVG, glslang, spirv-cross/reflect,
  meshoptimizer, xatlas, vhacd, manifold, clipper2, brotli, zstd, minizip, etc.
  Full list in `thirdparty/README.md`. Rust replacements/wrappers in `05-dependencies.md`.
- **[FACT]** System deps (Linux): `pkg-config`, X11, GL, Vulkan, ALSA, freetype,
  fontconfig, etc. (checked via `platform/linuxbsd/detect.py`). Sandbox lacks all.
- **[FACT]** Build deps: SCons 4.4+, Python 3.10+, GCC/Clang, mold/lld (optional),
  Emscripten (web), Xcode (Apple), Android SDK/NDK + Java 17, .NET SDK (mono).
  Rust port will need Rust stable (MSRV TBD), Cargo, plus platform SDKs.

## 10. APIs & behavior (FACT)

- **[FACT]** 833 classes, each with `doc/classes/*.xml` (doc + API). ClassDB
  reflection is the API surface: methods, properties, signals, enums, constants.
  GDScript, GDExtension, and C# all bind through ClassDB / MethodBind / Variant.
- **[FACT]** Resource formats: text (`.tres/.tscn/.gd/.shader/.cfg/.import/.uid`),
  binary (`.res/.scn` via `resource_format_binary.cpp`, 2,472 lines), JSON,
  compressed textures, PCK (`.pck`), ZIP. `ResourceUID` (`.uid` files) for stable
  IDs. Rust port must preserve byte-level formats (see `06-architecture.md`).
- **[FACT]** GDScript: tokenizer, parser, analyzer, compiler (bytecode), VM,
  disassembler, linter, LSP (language server), cache. 704 test scripts + 511
  golden outputs. Rust port must preserve syntax/semantics exactly (see roadmap).
- **[FACT]** GDExtension: C ABI (`gdextension_interface.json`, 9,327 lines,
  1,125 functions, `format_version=1`), host in `core/extension/` (8,172 LOC),
  `extension_api_validation/` (4.0–4.8 compat diffs), `godot-cpp` compat validated
  in CI. Rust host must implement identical ABI (see `02-feasibility.md`).
- **[FACT]** Shaders: Godot shader language (`shader_language.cpp`), GLSL
  (GLES3), HLSL (D3D12), Metal, SPIR-V (Vulkan via glslang/spirv-cross).
  `glsl_builders.py` / `gles3_builders.py` generate C++ from `.glsl`.
  Rust port must preserve shader language + cross-compile to SPIR-V/Metal/D3D12.
- **[FACT]** Editor workflows: project manager, scene editor, inspector, debugger,
  import/export, asset library, version control. Rust port must preserve
  observable workflows (see `06-architecture.md`).
