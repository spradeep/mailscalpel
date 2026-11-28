<!-- SPDX-License-Identifier: MPL-2.0 -->
# Status — 2026-11-28

## P0.0

Source scaffold prepared: three-crate workspace, shared startup identity, clap CLI, disconnected eframe GUI, MPL-2.0 licence, contributor/security/architecture docs, native validation workflow, and manual unsigned artifact workflow. No network or mailbox operations are implemented.

P0.0 is **not complete**. GitHub Actions generated `Cargo.lock` at remote commit `2568270`, and its 305 resolved packages are present locally with the same Git blob hash (`471da14`). This environment still cannot resolve crates.io, and eframe is absent from the local registry cache. The directory has an empty, read-only `.git` mount, so Git metadata was initialized separately in `.git-local/.git`. Standard `git status` does not detect it; use `git -C .git-local status` until the mount is fixed. Shell Git cannot consistently resolve `github.com`; the GitHub integration uploads changes. The local and remote commit histories differ, so re-clone or reconcile once normal Git access is available.

| Check | Result | Evidence |
| --- | --- | --- |
| Stable version verification | PASS | Rust upstream announced 1.100.1 on 2026-11-27; `rust-toolchain.toml` pins it. |
| Local compiler | PARTIAL | `rustc` and `cargo` report 1.100.0; `rustup` is absent. Exact pin untested locally. |
| Formatting | PASS | `cargo fmt --all -- --check` exit 0 after formatting. |
| Workspace manifest | PASS | `cargo metadata --format-version 1 --no-deps --offline` finds all three crates. |
| Core unit test | PASS | `rustc --edition 2024 --test crates/mailbox-core/src/lib.rs -o /tmp/mailbox-core-p00-tests` and executable: 1 passed. |
| Workspace tests / all features | NOT RUN | `cargo test --workspace --locked --offline` stops resolving uncached clap 4.6.10; eframe is also uncached. |
| Clippy / release build | NOT RUN | Both commands attempted with `--locked --offline`; both stop at dependency resolution before analysis or compilation. |
| CLI smoke / GUI launch | NOT RUN | Dependency resolution and lockfile unavailable; no desktop launch attempted. |
| Workflow YAML and packaging syntax | PASS | Both workflows parse as YAML; `scripts/package.py` parses with Python AST. Runtime packaging untested. |
| Native CI and artifacts | NOT RUN | [First CI run](https://github.com/spradeep/mailscalpel/actions/runs/46171399936) failed on a malformed `rustup` command. [Second run](https://github.com/spradeep/mailscalpel/actions/runs/46171910796) reached Clippy but lacked `Cargo.lock` at checkout; a new run with the lockfile is pending. No artifact yet. |
| Licence/advisory review | NOT RUN | Initial CI rejected bundled egui font licences OFL-1.1 and Ubuntu-font-1.0; policy amended. Full review awaits a new run. |

## P0 gate status

G1–G9: **NOT RUN** as acceptance gates. The one direct core unit test and formatting check do not establish any gate. G1 needs locked builds/tests and downloadable artifacts on all three OSes. Other gates belong to later P0 milestones.

## Next task and blockers

Complete P0.0 before P0.1: run the locked commands in CI, review `cargo deny` output and dependency licences, build and inspect each native artifact, and manually launch each GUI where possible. Fix resulting build/API issues and record run URLs and failures here. The `.git` mount prevents conventional local Git use; reconcile or re-clone the GitHub repository once normal filesystem/network access is available. Do not claim P0.0 or P0 complete before this evidence exists.

No benchmark measurements yet. Rust/egui, protocol libraries, OAuth, and persistent storage decisions remain open. Sources consulted: [Rust 1.100.1 announcement](https://blog.rust-lang.org/2026/11/27/Rust-1.100.1/), [eframe 0.37 API and features](https://docs.rs/eframe/0.37.0/eframe/fn.run_native.html), [clap 4.6.10 metadata](https://docs.rs/crate/clap/4.6.10), and [GitHub runner images](https://github.com/actions/runner-images).
