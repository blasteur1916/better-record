//! The native preview: a child window of the Tauri window, presenting a
//! DirectComposition swapchain drawn by `br-render` (ADR 0002, ADR 0010).
//!
//! Layout contract: the web UI describes the preview as distances (CSS px)
//! from the edges of the window's client area. They do not change when the
//! window is resized or moved between monitors, so the native side follows
//! those synchronously in `WM_SIZE` / `WM_DPICHANGED`, without IPC. The UI
//! only sends a new layout when its own layout changes.
//!
//! The web UI never draws over the preview: the child window is above the
//! WebView, and is hidden when there is nothing to show.

mod host;
mod renderer;

pub use host::Viewport;
pub use renderer::Shared;
