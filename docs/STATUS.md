<!-- SPDX-License-Identifier: MPL-2.0 -->
# Status — 2026-11-29

## Completed milestone: P0.0 distribution baseline

The three-crate workspace, shared core startup identity, clap CLI, disconnected egui GUI, MPL-2.0 licence, pinned Rust 1.100.1 toolchain, `Cargo.lock`, native CI, two stripped release profiles, and unsigned artifact workflow are in place. No mail networking, persistence, or remote mutation exists. No public release was published.

The maintainer launched the original and earlier compact GUIs on an Arch-based Linux desktop, including standalone execution outside the source repository. The original unstripped GUI was approximately 11 MB; stripping reduced it to approximately 8.0 MB. Original RSS was 83,744 KiB versus 81,528 KiB for compact; CPU observations were 0.7% versus 0.4%. Direct libraries observed were `libgcc_s`, `libm`, and `libc`, with the system loader and vDSO present. Runtime graphics libraries included Mesa, Gallium, LLVM, EGL, Wayland, X11, DRM, and xkbcommon. No embedded browser runtime was observed. The `xkbcommon` `en_IN` warning may reflect the host environment; no locale override was added. RSS includes shared mappings and is not solely application-owned memory. PSS and private memory were not measured. Hardware, measurement method, exact original build flags, sample duration and exact MB unit were not recorded. See [BENCHMARKS.md](BENCHMARKS.md).

| Check | Result | Evidence |
| --- | --- | --- |
| Local formatting, metadata, footprint tests | PASS | `cargo fmt --all -- --check`; `cargo metadata --locked --offline --format-version 1 --no-deps`; `python -m unittest discover -s scripts -p 'test_*.py'` (2 passed); workflow YAML and Python syntax parsed. |
| Local dependency builds | NOT RUN | Local Rust is 1.100.0 without rustup; crates.io DNS fails and eframe is not cached. Earlier locked workspace tests, Clippy and release build stopped at dependency resolution. |
| Native validation and security | PASS | [Validation run](https://github.com/spradeep/mailscalpel/actions/runs/46176585249): Ubuntu 24.04 x64, Windows 2025 x64, macOS 15 arm64 passed formatting, Clippy, workspace and all-feature tests, both profile builds, CLI smoke check, footprint parser tests, and `cargo deny` advisory/licence/source checks. |
| Profile artifacts and reports | PASS | [Artifact run](https://github.com/spradeep/mailscalpel/actions/runs/46176585209): six jobs passed for two profiles × three OSes. Each uploaded artifact includes a product ZIP, SHA-256 checksum and JSON footprint report; package script checked members and ZIP CRC. Artifacts expire after 14 days. |
| CI footprint | PASS | Exact GUI, CLI and product ZIP bytes are in [BENCHMARKS.md](BENCHMARKS.md), JSON reports and job summaries. Target architecture, toolchain, profile and commit are recorded; Linux reports direct `DT_NEEDED` libraries and maximum required `GLIBC_` symbol version. macOS reports `otool -L` dependencies. Windows `dumpbin` was unavailable on PATH, recorded as unknown. |
| Physical desktop launches | PARTIAL | Arch-based Linux confirmed by maintainer; Windows and macOS launches not yet observed. |
| Controlled runtime benchmark | NOT RUN | CI did not measure CPU, startup time, RSS, PSS or private memory. No standard-versus-compact runtime comparison or default distribution profile selection has been made. |

Standard release is performance-oriented with opt-level 3, stripped symbols and thin LTO. Compact is size-oriented with opt-level `z`, stripped symbols, fat LTO and one codegen unit. Both were benchmarked for binary and archive size; no UPX was used. The earlier maintainer observations predate these exact profiles, so they are not a controlled comparison of the new builds.

## P0 gates

| Gate | Status | Evidence or next step |
| --- | --- | --- |
| G1 Build | PASS | Locked native CI, six downloadable profile artifacts and Linux physical GUI launch. Windows/macOS physical launches remain manual checks. |
| G2 IMAP | NOT RUN | P0.2. |
| G3 POP3 | NOT RUN | P0.3. |
| G4 Gmail | NOT RUN | P0.4. |
| G5 GUI workload | NOT RUN | P0.5. |
| G6 Streaming | NOT RUN | P0.2 and P0.7. |
| G7 Privacy | NOT RUN | P0.6. |
| G8 Safety | NOT RUN | P0.1 and protocol transcript tests. |
| G9 Evidence | NOT RUN | Controlled benchmarks and broader portability report in P0.7. |

## Next task and outstanding decisions

P0.1 is next: models, errors, read-only policy, session/path model and mock fixtures, with no real connection. Continue the Rust + egui architecture. Choose a default distribution profile only after controlled runtime measurements, including PSS and private memory when available. Protocol adapters, OAuth and persistent storage remain unselected. Prepare complete third-party redistribution notices before a public release.

The current workspace has an empty read-only `.git` mount. Git metadata lives in `.git-local/.git`; `git -C .git-local status` works, while plain `git status` does not. Shell Git cannot consistently resolve `github.com`, so GitHub integration commits have different history from the local workaround. Re-clone into a normal directory for conventional Git use. No real mailbox or credentials were used.
