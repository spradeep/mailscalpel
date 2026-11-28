<!-- SPDX-License-Identifier: MPL-2.0 -->
# P0.0 Linux footprint baseline

Historical measurements below predate the final MailScalpel package and executable names. Their values and linked CI run are preserved as originally observed; use fresh named artifacts for release decisions.

Maintainer-observed results on an Arch-based Linux desktop. The CPU, RSS and size figures below were reported as observations, not collected by the new CI footprint script. CPU model, RAM, kernel, graphics driver versions, display server, measurement command, sample duration, exact compiler revision and exact byte counts were not recorded. The reported MB unit was not defined as decimal MB or MiB.

| Observation | Original GUI release build | Earlier compact GUI build |
| --- | ---: | ---: |
| Executable size | approximately 11 MB unstripped; approximately 8.0 MB after stripping | not recorded |
| RSS | 83,744 KiB | 81,528 KiB |
| CPU sample | 0.7% | 0.4% |
| GUI launch | succeeded outside source repository | succeeded |

These are two point observations under unspecified conditions. RSS includes resident pages mapped into the process, including shared libraries; it is **not** exclusively application-owned memory. PSS and private memory were not measured. The compact build's exact optimization settings at the time of these observations were not recorded, so the numbers are a baseline rather than a controlled comparison of the profiles now specified in `Cargo.toml`.

The maintainer observed direct dependencies on `libgcc_s`, `libm`, and `libc`, with the system loader and vDSO also present in the process. Runtime graphics libraries included Mesa, Gallium, LLVM, EGL, Wayland, X11, DRM, and xkbcommon. No embedded browser runtime was observed. The vDSO is not an ELF `DT_NEEDED` entry; the loader may appear as one depending on the build, and graphics libraries may be loaded indirectly or at runtime. CI reports direct dependencies separately from this process-level observation.

An `xkbcommon` warning mentioning the `en_IN` locale was observed. This may reflect host locale or keyboard configuration; the prototype does not override the user's locale. Reproduce it with full host details before treating it as an application defect.

## Profiles and next measurements

- **Standard** (`cargo build --release --locked`): opt-level 3, stripped symbols, thin LTO. Performance-oriented.
- **Compact** (`cargo build --profile compact --locked`): opt-level `z`, stripped symbols, fat LTO, one codegen unit. Size-oriented.

Both profiles are packaged in CI. Each artifact includes a JSON footprint report with exact GUI, CLI and archive byte counts, target triple, architecture, compiler, profile, commit SHA, direct dynamic dependencies where inspection tools are available, and Linux maximum required `GLIBC_` symbol version. CI does not measure RSS, PSS, private memory, startup time or CPU; those fields are null or absent, rather than zero. The maximum `GLIBC_` symbol version estimates a runtime glibc floor for the executable; other system library requirements also matter.

## CI build footprint

[Artifact run](https://github.com/spradeep/mailscalpel/actions/runs/46176585209), commit `27e184e`, Rust `1.100.1`, native runners. Exact bytes are from each uploaded JSON report; archive bytes refer to the inner product ZIP, not GitHub's outer artifact ZIP. The compact build is smaller in every row, but these measurements do not establish its startup or runtime performance.

| Target | Profile | GUI bytes | CLI bytes | Product ZIP bytes |
| --- | --- | ---: | ---: | ---: |
| Linux x86_64 | Standard | 8,401,648 | 738,968 | 3,754,881 |
| Linux x86_64 | Compact | 6,375,904 | 507,888 | 2,885,720 |
| Windows x86_64 | Standard | 6,096,384 | 613,888 | 2,833,491 |
| Windows x86_64 | Compact | 5,162,496 | 396,288 | 2,291,120 |
| macOS ARM64 | Standard | 5,284,752 | 693,408 | 2,611,211 |
| macOS ARM64 | Compact | 2,951,232 | 452,912 | 1,820,391 |

On the Ubuntu 24.04 runner, both GUI builds require at most `GLIBC_2.35` and both CLI builds require at most `GLIBC_2.34` by `readelf --version-info`. Direct Linux GUI `DT_NEEDED` entries are `libgcc_s.so.1`, `libm.so.6`, and `libc.so.6`; standard also lists `ld-linux-x86-64.so.2`. The macOS GUI directly links system libraries and frameworks including AppKit, OpenGL, Foundation and CoreGraphics; the JSON reports contain the full `otool -L` lists. Windows `dumpbin` was not on the runner PATH, so direct DLL imports are recorded as unavailable rather than inferred.

No default distribution profile has been selected. Compare the new exact byte counts and controlled runtime measurements before selecting one. A controlled follow-up should record OS, hardware, graphics stack, release commit, warm/cold launch method, repeated RSS/PSS/private memory samples (for example Linux `/proc/<pid>/smaps_rollup`), and task timing. Do not use UPX.
