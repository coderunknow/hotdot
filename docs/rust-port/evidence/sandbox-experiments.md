# Evidence — Sandbox Experiments (disposable, reproducible)

> Date: 2026-12-13. Host: Debian 12 (kernel 6.1.158 x86_64), user `uid=1001`.
> Purpose: verify critical assumptions for the plan (toolchain, build,
> network). All commands re-runnable.

## E1 — Environment inventory

```bash
nproc; free -h; df -h; uname -a; cat /etc/os-release
# → 2 CPUs; 3.8 GiB RAM (no swap); 19G free; Linux 6.1.158 x86_64; Debian 12
which cargo rustc scons python3 gcc g++ clang pkg-config
# → cargo: EMPTY; rustc: EMPTY; scons: EMPTY; python3/gcc present; clang/pkg-config: EMPTY
gcc --version | head -1   # → 12.2.0
python3 --version         # → 3.11.2
```

## E2 — SCons install (allowed host: pypi.org)

```bash
pip3 install --quiet scons
# → ERROR: externally-managed-environment (PEP 668)
pip3 install --break-system-packages --quiet scons
scons --version
# → SCons v4.11.1  ✓ installed
```

## E3 — C++ baseline blocked (critical assumption: sandbox cannot build)

```bash
scons platform=list
# → FileNotFoundError: [Errno 2] No such file or directory: 'pkg-config'
#   at SConstruct:100 → platform/linuxbsd/detect.py:22
pkg-config --exists x11 && echo ok; pkg-config --exists gl && echo ok
pkg-config --exists vulkan && echo ok; pkg-config --exists alsa && echo ok
pkg-config --exists freetype2 && echo ok
# → all fail (binary missing)
ls /usr/include/X11/Xlib.h /usr/include/GL/gl.h
# → No such file or directory (both)
```

**Conclusion:** C++ baseline cannot be built or tested in this sandbox.
Baseline must run in GitHub Actions (see `01-baseline.md` §3).

## E4 — Rust toolchain blocked (critical assumption)

```bash
which cargo rustc rustup   # → empty
ls ~/.cargo/bin 2>/dev/null # → empty
apt-cache policy cargo rustc  # → no output (lists unavailable)
timeout 20 apt-get update -qq
# → E: List directory /var/lib/apt/lists/partial is missing. Acquire (13): Permission denied
find / -name cargo -o -name rustc 2>/dev/null | head  # → nothing
```

**Conclusion:** no Rust toolchain installable via apt; cargo unavailable.

## E5 — Network reachability (allowed hosts per environment)

```bash
timeout 15 curl -sI https://github.com/ | head -1        # → HTTP/2 200 ✓
timeout 15 curl -sI https://registry.npmjs.org/ | head -1 # → HTTP/2 200 ✓
timeout 10 curl -s https://pypi.org/simple/scons/ | head -1 # → 200 ✓
timeout 15 curl -sI https://static.rust-lang.org/ | head -1 # → EMPTY (blocked)
timeout 10 curl -sI https://crates.io/ | head -1            # → EMPTY (blocked)
```

**Conclusion:** rustup distribution and crates.io blocked; github/pypi/npm
allowed. Rust builds in-sandbox impossible unless toolchain arrives via an
allowed channel (e.g., prebuilt binary from a github release) **and** crates
are vendored — untested; CI remains the authority (ADR-008).

## E6 — CI configuration (from repo source, not a run)

```bash
grep -E 'timeout-minutes|SCONS_FLAGS|runs-on' .github/workflows/linux_builds.yml
# → timeout-minutes: 120; SCONS_FLAGS: dev_mode=yes module_text_server_fb_enabled=yes;
#   runners: ubuntu-24.04 (editor), ubuntu-22.04 (mono templates)
ls .github/workflows/
# → android_builds, ios_builds, linux_builds, macos_builds, runner,
#   static_checks, visionos_builds, web_builds, windows_builds
```

**Conclusion:** authoritative build/test recipes exist in CI; none executed in
this session (no CI run triggered — no results claimed).

## E7 — Scale measurements (from repo source)

```bash
for d in core scene servers editor platform drivers main tests; do
  find $d -name '*.cpp' -o -name '*.h' | xargs cat | wc -l; done
# → core 171958; scene 330883; servers 183346; editor 320886;
#   platform 96980; drivers 90452; main 7269; tests 76802
ls doc/classes/*.xml | wc -l   # → 833
find modules -name '*.cpp' | wc -l  # → 452
ls thirdparty/ | wc -l         # → 70 entries
```

**Conclusion:** ~1.63 M LOC port scope confirmed (see `00-audit.md` §3).

## Assumptions verified

| Assumption | Result |
|---|---|
| Sandbox can build C++ baseline | **FALSE** (E3) — blocked by pkg-config/system deps |
| Sandbox can build Rust | **FALSE** (E4/E5) — no toolchain, crates.io blocked |
| SCons installable | **TRUE** (E2) — pip, but useless without E3 fix |
| CI has complete recipes | **TRUE** (E6) — not yet executed |
| Scope ~1.63M LOC, 833 classes | **TRUE** (E7) |
| Network allows github/pypi/npm only | **TRUE** (E5) |
