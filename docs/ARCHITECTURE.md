<!-- SPDX-License-Identifier: MPL-2.0 -->
# P0.0 architecture

`mailscalpel-core` owns the shared product identity and startup status. Both frontends depend on it. The CLI parses only help and version through clap. The egui GUI renders a static disconnected message through eframe. There is no protocol, persistence, secret, or async layer yet. These arrive only in their scheduled P0 milestones.

In Rust, a crate is a compiled package unit. The core is a library crate; each frontend is a binary crate with `main`. Dependencies point inward to the core. The GUI's `App` implementation owns its UI state; eframe repeatedly lends (`&mut`) that state to `ui`, so it can update without making a copy. `eframe::Result` lets `main` return a window setup error to the runtime without `unwrap` or a panic. There are no explicit lifetimes, channels, or async cancellation in this milestone. Features in `Cargo.toml` select eframe's rendering and window backends at compile time.
