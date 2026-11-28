<!-- SPDX-License-Identifier: MPL-2.0 -->
# ADR 0002: Keep standard and compact distribution profiles

Status: provisional, 2026-11-29.

Keep Rust + egui for P0. Standard release uses opt-level 3, symbol stripping and thin LTO to favor runtime performance. Compact inherits release settings, changes opt-level to `z`, uses fat LTO and one codegen unit to favor size. Do not use UPX. Build and report both profiles on Linux, Windows and macOS, and package both as clearly named unsigned artifacts.

The first exact CI footprint comparison shows smaller compact executables and product ZIPs on all three targets; see `docs/BENCHMARKS.md`. The maintainer's Arch-based Linux RSS and CPU observations lack repeated samples, PSS/private memory, hardware and exact build flags. Size alone cannot justify a distribution default. Defer that choice until controlled runtime and compatibility measurements. Continue egui while P0 validates its fit.
