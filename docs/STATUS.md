<!-- SPDX-License-Identifier: MPL-2.0 -->
# Status — 2026-11-28

## P0.0

Source scaffold prepared: three-crate workspace, shared startup identity, clap CLI, disconnected eframe GUI, MPL-2.0 licence, contributor/security/architecture docs, native validation workflow, and manual unsigned artifact workflow. No network or mailbox operations are implemented.

P0.0 is **not complete**. This environment cannot resolve crates.io, and eframe is absent from the local registry cache. `Cargo.lock` therefore could not be generated. The directory has an empty, read-only `.git` mount, so Git metadata was initialized separately in `.git-local/.git`. Standard `git status` does not detect it; use `git --git-dir=.git-local/.git --work-tree=. status` until the mount is fixed. The initial local commit is `bbe755a`. GitHub repository `spradeep/mailscalpel` exists, but shell Git cannot resolve `github.com`. GitHub integration file and tree writes both returned HTTP 403 `Resource not accessible by integration`; no push occurred. Remote CI and artifacts have not run.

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
| Native CI and artifacts | NOT RUN | GitHub repository exists; push blocked by integration write access, and no lockfile or workflow run exists. |
| Licence/advisory review | NOT RUN | `cargo deny` unavailable and resolved dependency graph absent. `deny.toml` is provisional. |

## P0 gate status

G1–G9: **NOT RUN** as acceptance gates. The one direct core unit test and formatting check do not establish any gate. G1 needs locked builds/tests and downloadable artifacts on all three OSes. Other gates belong to later P0 milestones.

## Next task and blockers

Complete P0.0 before P0.1: restore GitHub Contents write access or shell network access, push the source, then from a network-enabled environment with rustup generate and commit `Cargo.lock`, run the listed locked commands, review `cargo deny` output and dependency licences, run CI, download and inspect each native artifact, and manually launch each GUI where possible. Fix resulting build/API issues and record run URLs and failures here. The `.git` mount prevents conventional local Git use; reconcile or re-clone the GitHub repository once normal filesystem/network access is available. Do not claim P0.0 or P0 complete before this evidence exists.

No benchmark measurements yet. Rust/egui, protocol libraries, OAuth, and persistent storage decisions remain open. Sources consulted: [Rust 1.100.1 announcement](https://blog.rust-lang.org/2026/11/27/Rust-1.100.1/), [eframe 0.37 API and features](https://docs.rs/eframe/0.37.0/eframe/fn.run_native.html), [clap 4.6.10 metadata](https://docs.rs/crate/clap/4.6.10), and [GitHub runner images](https://github.com/actions/runner-images).
