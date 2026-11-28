<!-- SPDX-License-Identifier: MPL-2.0 -->
# P0.0 Linux footprint baseline

Maintainer-observed results on an Arch-based Linux desktop. The CPU, RSS and size figures below were reported as observations, not collected by the new CI footprint script. CPU model, RAM, kernel, graphics driver versions, display server, measurement command, sample duration, exact compiler revision and exact byte counts were not recorded. The reported MB unit was not defined as decimal MB or MiB.

| Observation | Original GUI release build | Earlier compact GUI build |
| --- | ---: | ---: |
| Executable size | approximately 11 MB unstripped; approximately 8.0 MB after stripping | not recorded |
| RSS | 83,744 KiB | 81,528 KiB |
| CPU sample | 0.7% | 0.4% |
| GUI launch | succeeded outside source repository | succeeded |

These are two point observations under unspecified conditions. RSS includes resident pages mapped into the process, including shared libraries; it is **not** exclusively application-owned memory. PSS and private memory were not measured. The compact build's exact optimization settings at the time of these observations were not recorded, so the numbers are a baseline rather than a controlled comparison of the profiles now specified in `Cargo.toml`.

The maintainer observed direct dependencies on `libgcc_s`, `libm`, and `libc`, with the system loader and vDSO also present in the process. Runtime graphics libraries included Mesa, Gallium, LLVM, EGL, Wayland, X11, DRM, and xkbcommon. No embedded browser runtime was observed. The loader and vDSO are not ELF `DT_NEEDED` entries; the graphics libraries may be loaded indirectly or at runtime. CI reports direct dependencies separately from this process-level observation.

An `xkbcommon` warning mentioning the `en_IN` locale was observed. This may reflect host locale or keyboard configuration; the prototype does not override the user's locale. Reproduce it with full host details before treating it as an application defect.

## Profiles and next measurements

- **Standard** (`cargo build --release --locked`): opt-level 3, stripped symbols, thin LTO. Performance-oriented.
- **Compact** (`cargo build --profile compact --locked`): opt-level `z`, stripped symbols, fat LTO, one codegen unit. Size-oriented.

Both profiles are packaged in CI. Each artifact includes a JSON footprint report with exact GUI, CLI and archive byte counts, target triple, architecture, compiler, profile, commit SHA, direct dynamic dependencies where inspection tools are available, and Linux maximum required `GLIBC_` symbol version. CI does not measure RSS, PSS, private memory, startup time or CPU; those fields are null or absent, rather than zero. The maximum `GLIBC_` symbol version estimates a runtime glibc floor for the executable; other system library requirements also matter.

No default distribution profile has been selected. Compare the new exact byte counts and controlled runtime measurements before selecting one. A controlled follow-up should record OS, hardware, graphics stack, release commit, warm/cold launch method, repeated RSS/PSS/private memory samples (for example Linux `/proc/<pid>/smaps_rollup`), and task timing. Do not use UPX.
