# 05 — Rust Dependency Strategy

> Criteria (task): maturity, maintenance, license, security, footprint, platform
> coverage. **Prefer pure Rust; justify every exception; OS/graphics APIs only
> via mature, audited Rust crates.** All crates below are **[ESTIMATE]**
> recommendations to be re-verified at adoption time (version, maintenance
> activity, advisories) — verification is a per-milestone exit criterion.
> License policy: MIT/Apache-2.0/BSD-3/zlib preferred; copyleft (GPL/AGPL) and
> unknown licenses **rejected**; OFL only for fonts (already vendored).

## 1. Tier policy

- **Tier 1 (adopt):** pure Rust, widely used, active maintenance, permissive,
  cross-platform. Direct dependency allowed.
- **Tier 2 (adopt with audit):** mature but needs security/license/footprint
  review at adoption (record in `audits/`).
- **Tier 3 (exception — justified):** C/C++ or OS-bound libraries wrapped in
  Rust. Each entry needs written justification + isolation (`unsafe` confined to
  the wrapper crate) + replacement plan. **Non-negotiable applies to the final
  engine: no Godot C++ code ever;** third-party C libs only if no credible Rust
  alternative exists (see §4).
- **Rejected:** anything unmaintained, GPL/AGPL, oversized, or with a pure-Rust
  alternative of comparable maturity.

## 2. Core crates (Tier 1/2) — by subsystem

| Area | Candidate crate(s) | Type | License | Why / notes |
|---|---|---|---|---|
| SIMD/math | `glam` (or `nalgebra`) | pure Rust | MIT/Apache-2.0 | SIMD vectors; must map to Godot semantics (Godot-specific ops stay in `core-math`) |
| Containers | `hashbrown`, `indexmap` | pure Rust | MIT/Apache-2.0 | HashMap/ordered map; **Dictionary order must match C++ [UNKNOWN]** → verify |
| Strings | `unicode-segmentation`, `smol_str` | pure Rust | MIT/Apache-2.0 | StringName interning impl in-repo |
| Threading | `std::thread` + `parking_lot` | pure Rust | MIT/Apache-2.0 | Mutex/Condvar; unsafe audited |
| Serialization | `serde`, `ron` (reference only) | pure Rust | MIT/Apache-2.0 | internal only; **file formats stay byte-exact in-repo** (not serde-driven) |
| Compression | `zstd`, `brotli`, `flate2`, `lz4` | pure Rust | BSD/MIT | replace zlib/brotli vendored C |
| Image codecs | `png`, `image`, `jpeg-decoder`, `webp` (Rust), `tga`, `exr`, `ktx`/`astc` (check) | pure Rust | MIT/Apache | parity corpus required; **ASTC/DDS encoders [UNKNOWN]** |
| Fonts | `fontdue` (raster), `ttf-parser`, `ab_glyph` | pure Rust | MIT/Apache | FreeType replacement; msdfgen port needed for MSDF |
| Shaping | `rustybuzz` (HarfBuzz port) | pure Rust | MIT | HarfBuzz parity risk → goldens |
| Unicode/ICU | `icu_*` (ICU4X) | pure Rust | Unicode/Apache-2.0 | full ICU C++ replacement; coverage **[UNKNOWN]** → goldens |
| TLS | `rustls` + `webpki` | pure Rust | MIT/Apache | no OpenSSL |
| HTTP client | `reqwest` (rustls) or `ureq` | pure Rust | MIT/Apache | footprint: prefer `ureq` |
| Sockets | `std::net` + `socket2` | pure Rust | MIT/Apache | UDP/TCP/UDS |
| JSON/XML | `serde_json`, `quick-xml` | pure Rust | MIT/Apache | Godot JSON semantics preserved in wrapper |
| ZIP/PCK | `zip` crate or in-repo (PCK is custom) | pure Rust | MIT | PCK format implemented in-repo (byte goldens) |
| Vulkan | `ash` | pure Rust (links libvulkan loader) | MIT | mature, thin, audited widely; loader is system-provided |
| Graphics (higher-level, optional) | `wgpu` | pure Rust | MIT/Apache-2.0 | **decision:** `ash` for parity (RD maps to Vulkan API); `wgpu` considered for portability — see ADR-006 |
| SPIR-V | `naga` (+ `glsl` front-end) | pure Rust | MIT/Apache-2.0 | glslang replacement; divergence risk → compile goldens |
| HLSL→SPIR-V | `naga` hlsl front-end | pure Rust | MIT/Apache-2.0 | DXC replacement (D3D12 path) |
| Metal | `metal-rs` / `objc2` + `metal2` | Rust bindings | MIT/Apache | Apple APIs via objc2 ecosystem (mature, audited) |
| Win32 | `windows-rs` (`windows` crate) | Rust bindings | MIT/Apache-2.0 | Microsoft-maintained |
| X11/Wayland | `x11rb`, `wayland-client`/`smithay-client-toolkit` | pure Rust | MIT | mature; dbus via `zbus` |
| JNI (Android) | `jni` crate | Rust bindings | MIT | standard |
| Emscripten/web | `wasm-bindgen`, `web-sys`, `js-sys` | pure Rust | MIT/Apache | standard |
| AccessKit | `accesskit` | pure Rust | MIT/Apache-2.0 | upstream already uses AccessKit C++ |
| Audio backends | `alsa`, `pulseaudio` (or `libpulse-binding`), `coreaudio-rs`, `wasapi`/`cpal` | bindings/mixed | MIT/Apache | per-platform; **[UNKNOWN]** maturity per backend → audit |
| Async/net extras | `tokio` only if needed (editor HTTP etc.) | pure Rust | MIT | footprint: prefer sync where Godot is sync |
| Proc-macros | `syn`, `quote`, `proc-macro2` | pure Rust | MIT/Apache | GodotClass derive |
| Testing/bench | `criterion` **0.7.0 adopted** (2026-12-13; latest tag verified via github.com/bheisler/criterion.rs/tags — 0.7.0, Jul 2025; MIT/Apache-2.0; active maintenance), `insta` (golden, later), `proptest` (later) | pure Rust | MIT/Apache | differential harness; benches colocated in `crates/*/benches/` + `cargo bench` workspace command |
| LSP server | `lsp-server`/`lsp-types` | pure Rust | MIT/Apache | GDScript LSP |
| glTF | `gltf` crate | pure Rust | MIT/Apache | plus in-repo extensions coverage |
| Physics (if ADR-004 changes) | `rapier`/`parry` | pure Rust | Apache-2.0 | default remains port of godot_physics for parity |
| Navigation | port Recast or `polyanya`-class | pure Rust | MIT/BSD | **[UNKNOWN]** coverage → goldens |
| Hashing | `xxhash-rust`, `sha*`, `crc`, `blake3` | pure Rust | MIT/Apache | match Godot hashing exactly (in-repo impls where format-critical) |
| Bigint/etc | `num-*` | pure Rust | MIT/Apache | Variant INT is 64-bit; rarely needed |

## 3. Replacement map for vendored `thirdparty/` (70 libs)

| Thirdparty (vendored) | License | Strategy |
|---|---|---|
| zlib, brotli, zstd, lz4, minizip | MIT/BSD | Rust crates (Tier 1) |
| libpng, libjpeg-turbo, libwebp, tinyexr, sam2p(?) | MIT/BSD/Apache | Rust codec crates; pixel goldens |
| freetype, harfbuzz, msdfgen | FTL/MIT | `ttf-parser`/`fontdue`/`rustybuzz` + msdfgen port |
| icu4c | Unicode | ICU4X (coverage audit) |
| vulkan headers/volK | Apache-2.0/MIT | `ash` + system loader |
| angle, egl | BSD | GLES3 path may use system GL (ADR-002) |
| sdl | zlib | display/input via native crates (sdl not needed unless ADR) |
| enet | MIT | `enet` Rust port exists? **[UNKNOWN]** → else port (small) |
| mbedtls | Apache-2.0 | `rustls` (no mbedtls) |
| basis_universal, astcenc | Apache-2.0/MIT | Rust codecs or `basis-universal` crate **[UNKNOWN]** |
| glslang, spirv-cross, spirv-reflect | Apache-2.0 | `naga` |
| meshoptimizer, xatlas, vhacd, manifold, clipper2 | MIT/Apache | Rust ports/crates (meshoptimizer has Rust port) |
| jolt | MIT | **ADR-004:** port vs crate vs out-of-scope |
| recastnavigation | MIT | port or `polyanya`-class |
| theora, vorbis, mp3 (minimp3), ogg | BSD | `lewton`, `symphonia`, `mp3*` crates (symphonia covers vorbis/mp3/flac) |
| thorvg | LGPL? — verify | **[UNKNOWN]** license; Rust alternative (tiny-skia) for vector scenes |
| godot (steam tracker etc.) | — | in-repo port |
| accesskit | MIT/Apache | `accesskit` crate |
| certs/misc | — | rustls/webpki |

**Rule:** every Tier-3 (C-linking) exception gets an entry in
`audits/dependencies.md` with: why no pure-Rust alternative, isolation boundary,
license, upstream maintenance status, removal plan.

## 4. Known hard exceptions to evaluate (candidates for Tier 3)

1. **ICU (if ICU4X coverage insufficient)** — large; must prove coverage first.
2. **Audio: ALSA/Pulse C APIs** — Rust bindings (`alsa` crate) link system libs;
   unavoidable OS interface, mature bindings, isolated in `audio-driver-*`.
3. **Vulkan loader** — system-provided; `ash` is pure Rust over the C ABI of the
   loader (standard practice; not Godot code).
4. **Jolt/Recast C++** — only if ADR-004/8.4 picks porting upstream C++ into
   Rust by hand (a *port*, not a link — allowed: ports contain no C++ at end).

## 5. Verification checklist per adopted dependency (exit criterion)

- [ ] Latest release ≥6 months active or clearly stable; ≥2 maintainers OR
      corporate backing (record date checked).
- [ ] License compatible (record exact SPDX).
- [ ] `cargo-audit`/`cargo-deny` clean (advisories + licenses + bans).
- [ ] Footprint noted (compile time, binary size delta measured in CI).
- [ ] Platform coverage matches roadmap phases (linux/mac/win/android/ios/web).
- [ ] `unsafe` usage inventory (`cargo-geiger`) — wrapper crates documented.
