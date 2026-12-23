//! What has to be decided before the first window on Linux.

/// The app is one of the X server, in a Wayland session too (through
/// XWayland): the preview is a window inside a window, and the controls over a
/// recording have a place on the screen, which Wayland does not give.
pub(crate) fn prepare() {
    gtk::gdk::set_allowed_backends("x11");
    // The web view shows nothing with this driver when it shares its pictures
    // the usual way (WebKit bug 262607).
    let nvidia = std::path::Path::new("/proc/driver/nvidia/version").exists();
    if nvidia && std::env::var_os(DMABUF).is_none() {
        // SAFETY: called first, when the app has no other thread.
        unsafe { std::env::set_var(DMABUF, "1") };
    }
}

const DMABUF: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
