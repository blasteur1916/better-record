<p align="center">
  <img src="apps/desktop/src-tauri/icons/128x128@2x.png" width="96" alt="">
</p>

<h1 align="center">Better Record</h1>

<p align="center">
  A free, open-source screen recorder that makes polished videos:<br>
  smooth zooms, a clean cursor, backgrounds, webcam and subtitles.
</p>

You record your screen or a window. Better Record remembers where you clicked
and typed, and turns the raw recording into a video that is pleasant to watch.
Everything can then be changed, and nothing leaves your computer unless you
send it yourself.

> **Early version**, made and tested mostly on Windows 11: expect rough edges. See [what works where](#what-works-where).

## What it does

**Records**

- A whole screen or one window, up to 60 images per second, encoded by the
  graphics card (NVIDIA, AMD, Intel) with a software encoder as a fallback
- What the computer plays and your microphone, on separate tracks
- Your webcam, in its own file
- A countdown, a small bar with pause and stop, and a keyboard shortcut
- If the app or the computer crashes, the recording is kept up to its last second

**Edits, without ever changing the recording**

- Automatic zooms on clicks and on what you type, a zoom in a circle, 3D tilt
- A smoothed cursor in several styles and sizes, with click effects
- Backgrounds, rounded corners, shadows, motion blur
- Horizontal, square or vertical video that follows the cursor
- Cuts, speed, blurred areas, shortcuts shown on screen
- Noise removal, clearer voice, music lowered while you speak
- Subtitles in about thirty languages, made on your computer, word by word
- A webcam that moves by itself: full screen when you only speak, beside the
  screen when you point at it, in its corner when you use it

**Exports**

- MP4 in 1080p or 4K, at 30 or 60 images per second
- To your own Dropbox, with a link to share, or by hand to your Google Drive. There is no
  Better Record server and no Better Record account

The app speaks English, French, Spanish, German, Portuguese and Italian.

## What works where

| | Windows 10 and 11 | Linux | macOS 12.3+ |
|---|---|---|---|
| Recording the screen and sound | Yes | Yes (Wayland and X11) | Yes |
| Editing and exporting | Yes | Yes | Being finished |
| Webcam | Yes | Yes | Yes |
| Zoom on what you type | Yes | On X11 | With a permission |

The Linux version has only run on virtual desktops (X11, and GNOME under
Wayland) so far. On macOS, recording is tested with the command line, `br`, and
the app itself is being ported.

Under Wayland, your desktop asks what to record each time, and does not tell
apps about clicks. To get the clicks, and the automatic zooms on them, let your
user read the mouse: `sudo usermod -aG input $USER`, then log in again. This
lets every program you run read your mouse and keyboard, so it is your choice.
Better Record never opens the keyboard.

The zoom on what you type needs apps to say where their text cursor is. On
Linux, GTK apps do; browsers and Qt apps do when accessibility is on in your
desktop's settings. On macOS, allow Better Record in System Settings > Privacy
& Security > Accessibility.

The webcam on Linux and macOS has not been tried with a real camera yet.

Recording has not been tried on a computer with an AMD
card yet: [tell us](https://github.com/blasteur1916/better-record/issues) how
it goes.

## Installing

Installers are on the
[releases page](https://github.com/blasteur1916/better-record/releases) when a
version is published. They are not signed by Microsoft or Apple, which costs
money every year, so your system warns you the first time. The app then
updates itself; its updates are signed with the project's own key.

## Privacy

- Recordings are folders on your disk (`.brec`), in your videos folder.
- **What you type is not recorded.** Only shortcuts (Ctrl+S), special keys and
  the place of the text cursor are, to make the zooms.
- No statistics, no account. The app uses the network for three things: looking
  for a new version (can be turned off), downloading the speech model the first
  time you make subtitles, and sending a video when you ask for it.

## Building it

You need:

- [Rust](https://rustup.rs) (the right version installs itself)
- [Node](https://nodejs.org) 25 and [pnpm](https://pnpm.io)
- CMake and LLVM (libclang), for speech recognition. On Windows, Visual
  Studio's C++ tools include CMake
- On Linux, also `libwebkit2gtk-4.1-dev`, `librsvg2-dev`,
  `libpipewire-0.3-dev` and the Vulkan driver
  of your graphics card

```sh
pnpm --dir apps/desktop install
pnpm --dir apps/desktop tauri dev     # run the app
pnpm --dir apps/desktop run package   # make the Windows installer
```

Before sending a change:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check                      # cargo install cargo-deny --locked
pnpm --dir apps/desktop check         # types, lint, unit tests
```

Sharing with a link needs a free identifier from Dropbox:
[docs/sharing.md](docs/sharing.md). Without one from Google, the Google Drive
button opens Drive beside the video, to be dropped in by hand.

## How it is made

Rust does the work: capture, encoding, rendering (wgpu), sound. The interface
is React in [Tauri](https://tauri.app), and never touches a video frame: the
preview is a native surface drawn by the same renderer as the export, which is
why they look the same. The reasons behind each choice are in
[docs/adr](docs/adr).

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
| `crates/br-audio` | Sound: system and microphone recording, mix, playback |
| `crates/br-speech` | Subtitles: speech recognition on the computer (Whisper) |
| `crates/br-share` | Sends a video to the user's Google Drive or Dropbox |
| `crates/br-gpu` | Shared wgpu device, interop, device-loss recovery |
| `crates/br-render` | WGSL compositor shared by preview and export |
| `crates/br-engine` | Recording, playback and export orchestration |
| `crates/br-cli` | `br`, a headless CLI used by integration tests |
| `apps/desktop` | Desktop app: Tauri shell (`src-tauri`) and React UI (`src`) |
| `assets/windows` | Application manifest shared by Windows executables (DPI, long paths) |
| `site` | The [website](https://better-record.blasteur1916.workers.dev): `node site/build.mjs`, `node site/serve.mjs` to look at it, `npx wrangler deploy` in `site` to publish |
| `tools/wallpapers` | Generator of the built-in wallpapers |
| `docs/adr` | Architecture decision records |
| `spikes` | Throwaway experiments, outside the workspace |

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT), at your option. Unless you explicitly state
otherwise, any contribution you intentionally submit for inclusion in this work,
as defined in the Apache-2.0 license, is dual licensed as above, without any
additional terms or conditions.
