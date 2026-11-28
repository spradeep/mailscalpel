<!-- SPDX-License-Identifier: MPL-2.0 -->
# Testing P0.0

The local checks are listed in `CONTRIBUTING.md`. CI runs them on Ubuntu, Windows, and macOS from clean checkouts. The GUI is compiled in CI but not launched there. Run it manually on each target OS before claiming physical portability. The artifact workflow validates first, packages both binaries with documentation and metadata, and uploads unsigned ZIP files with SHA-256 checksums.

Current limitation: this environment cannot reach crates.io, and eframe is not cached. The lockfile and dependency-dependent checks remain pending. See `STATUS.md` for exact results.
