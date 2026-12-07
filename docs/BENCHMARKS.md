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

## P0.2 IMAP dependency and executable footprint

[Feature-branch validation](https://github.com/spradeep/mailscalpel/actions/runs/46232216216), commit `b408b6d`, Rust 1.100.1, measured the two existing profiles with the new read-only IMAP engine. These are exact CI file sizes, including `rpassword` and the TLS/async dependencies. `Cargo.lock` contains 369 packages versus 305 before P0.2, a growth of 64. The product ZIP also contains notices and metadata, so its change is not solely executable code. This is a build footprint comparison, not a runtime speed or memory comparison.

| Target | Profile | GUI bytes | CLI bytes | Product ZIP bytes |
| --- | --- | ---: | ---: | ---: |
| Linux x86_64 | Standard | 8,335,248 | 3,379,400 | 4,979,886 |
| Linux x86_64 | Compact | 6,376,288 | 2,048,368 | 3,711,118 |
| Windows x86_64 | Standard | 6,048,768 | 3,321,856 | 4,033,074 |
| Windows x86_64 | Compact | 5,160,960 | 2,085,888 | 3,120,629 |
| macOS ARM64 | Standard | 5,251,312 | 2,964,736 | 3,723,949 |
| macOS ARM64 | Compact | 2,951,216 | 1,553,744 | 2,552,271 |

The GUI changes little; the disconnected GUI does not call the new IMAP engine, so link-time removal of unused code is the likely explanation. The CLI now calls the protocol, TLS, async runtime and secure prompt path. On this Ubuntu runner, the reported maximum `GLIBC_` symbol versions remain 2.35 for GUI and 2.34 for CLI. CI generated machine-readable reports and job summaries for both profiles on each OS. RSS, PSS, private memory and runtime CPU were not measured by these jobs.

No default distribution profile has been selected. Compare the new exact byte counts and controlled runtime measurements before selecting one. A controlled follow-up should record OS, hardware, graphics stack, release commit, warm/cold launch method, repeated RSS/PSS/private memory samples (for example Linux `/proc/<pid>/smaps_rollup`), and task timing. Do not use UPX.

## P0.3 POP3 dependency and executable footprint

The P0.3 adapter reuses Tokio and Rustls, adding no package to `Cargo.lock`: 369 packages at both P0.2 and P0.3. The GUI still does not call the networking adapter. The CLI executable now links both IMAP and POP3 paths. The preliminary exact measurements below come from the [native feature-branch CI run](https://github.com/spradeep/mailscalpel/actions/runs/46240650888), commit `f7d855b`, Rust 1.100.1. That run failed its Windows large-transfer timing test; later POP3 transport changes need a fresh footprint report before these figures can be treated as final P0.3 sizes. Archive bytes describe the inner product ZIP. These are build sizes, not startup, CPU, RSS, PSS or private-memory measurements.

| Target | Profile | GUI bytes | CLI bytes | Product ZIP bytes |
| --- | --- | ---: | ---: | ---: |
| Linux x86_64 | Standard | 8,335,264 | 3,429,592 | 4,996,260 |
| Linux x86_64 | Compact | 6,376,304 | 2,152,440 | 3,760,881 |
| Windows x86_64 | Standard | pending | pending | pending |
| Windows x86_64 | Compact | pending | pending | pending |
| macOS ARM64 | Standard | 5,251,312 | 2,998,208 | 3,733,288 |
| macOS ARM64 | Compact | 2,951,216 | 1,653,328 | 2,596,234 |

Compared with P0.2 on Linux, the standard CLI is 50,192 bytes larger and the compact CLI is 104,072 bytes larger. On macOS the corresponding increases are 33,472 and 99,584 bytes. The Linux GUI changes by 16 bytes in both profiles, and the macOS GUI is unchanged in both profiles. The Linux `GLIBC_` symbol floors remain 2.35 for the GUI and 2.34 for the CLI. No controlled runtime memory or CPU comparison has been made; the 50 MiB-plus POP3 transfer test checks output bytes and failure handling, not peak process memory.
