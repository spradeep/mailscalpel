<!-- SPDX-License-Identifier: MPL-2.0 -->
# ADR 0001: P0.0 workspace and frontend choices

Status: provisional, 2026-11-28.

Use three crates in one Cargo workspace. A library core prevents the frontends from diverging. Use clap 4.6.10 for CLI parsing and eframe 0.37.0 with egui/Glow for the initial GUI. These APIs and direct licences were checked against upstream docs; the transitive graph is now resolved in `Cargo.lock`, while native build and full licence review still need CI evidence. The exact stable Rust release is 1.100.1, announced on 2026-11-27. The local system compiler is 1.100.0 and has no rustup, so the exact pin cannot be exercised here.

Glow was chosen as eframe's documented smaller renderer path. The default wgpu backend is deferred pending actual size and platform measurements. Protocol, TLS, MIME, storage, and async library choices are explicitly deferred; their APIs and buffering behavior need focused P0.2+ tests. CI runner labels are Ubuntu 24.04 x64, Windows 2025 x64, and macOS 15 arm64, per the GitHub runner-images list at implementation time. Actions use major version tags initially; their mutable tag risk should be replaced with reviewed commit SHAs before public readiness.
