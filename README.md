# Better Record

Open-source desktop screen recorder that turns a raw capture into a polished,
motion-designed video: automatic zoom on clicks, a smoothed vector cursor,
backgrounds and frames, and a 9:16 mode that follows the cursor. Everything is
rendered on the GPU, and the same compositor drives both the live preview and
the export.

Status: early development (Phase 1, Windows first). Nothing is usable yet.

## Repository layout

| Path | Role |
|---|---|
| `crates/br-core` | Platform-independent types: time, geometry, ids, error codes |
| `crates/br-platform` | Clock, DPI, display/window enumeration, OS permissions |
| `crates/br-project` | `.brec` bundle: `project.json` schema, `input.bin` event log |
| `crates/br-capture` | Screen capture (WGC, ScreenCaptureKit, PipeWire, X11) |
| `crates/br-input` | Pointer and shortcut tracking, cursor shapes |
| `crates/br-codec` | Hardware encode and decode (Media Foundation, VideoToolbox, Vulkan Video) |
| `crates/br-mux` | Fragmented MP4 writer and reader |
| `crates/br-audio` | System and microphone audio capture |
| `crates/br-gpu` | Shared wgpu device, interop, device-loss recovery |
| `crates/br-render` | WGSL compositor shared by preview and export |
| `crates/br-engine` | Recording, playback and export orchestration |
| `crates/br-cli` | `br`, a headless CLI used by integration tests |
| `assets/windows` | Application manifest shared by Windows executables (DPI, long paths) |
| `docs/adr` | Architecture decision records |
| `spikes` | Throwaway experiments, outside the workspace |

## Building

Requirements: the Rust toolchain pinned in `rust-toolchain.toml` (rustup
installs it automatically).

```sh
cargo build --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check          # cargo install cargo-deny --locked
```

Every third-party version is pinned in the root `Cargo.toml`
(`[workspace.dependencies]`). The reasons are in
[docs/adr/0001-dependency-baseline.md](docs/adr/0001-dependency-baseline.md).

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT), at your option. Unless you explicitly state
otherwise, any contribution you intentionally submit for inclusion in this work,
as defined in the Apache-2.0 license, is dual licensed as above, without any
additional terms or conditions.
