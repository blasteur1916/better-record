//! What the app writes about itself: to the console in debug builds, to a
//! file in the installed app, which has no console.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tracing_subscriber::EnvFilter;

const NAME: &str = "better-record.log";
const PREVIOUS: &str = "better-record.old.log";
/// A larger file is set aside when the app starts.
const LARGEST: u64 = 2 * 1024 * 1024;

/// `%LOCALAPPDATA%\Better Record\logs`.
pub fn dir() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty())?;
    Some(Path::new(&local).join("Better Record").join("logs"))
}

/// Starts writing; panics are written too.
pub fn start() {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,wgpu_core=warn,wgpu_hal=warn,naga=warn".into());
    let file = if cfg!(debug_assertions) {
        None
    } else {
        // Without a file the app still works.
        dir().and_then(|d| open(&d).ok())
    };
    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    match file {
        Some(file) => builder.with_ansi(false).with_writer(Mutex::new(file)).init(),
        None => builder.init(),
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("panic: {info}\n{}", std::backtrace::Backtrace::force_capture());
        before(info);
    }));
}

fn open(dir: &Path) -> std::io::Result<File> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(NAME);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > LARGEST) {
        std::fs::rename(&path, dir.join(PREVIOUS))?;
    }
    OpenOptions::new().create(true).append(true).open(&path)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn a_large_log_is_set_aside() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("logs");
        open(&dir).unwrap().write_all(b"first\n").unwrap();
        open(&dir).unwrap().write_all(b"second\n").unwrap();
        assert_eq!(std::fs::read(dir.join(NAME)).unwrap(), b"first\nsecond\n");
        std::fs::write(dir.join(NAME), vec![b'x'; 2 * 1024 * 1024 + 1]).unwrap();
        drop(open(&dir).unwrap());
        assert_eq!(std::fs::metadata(dir.join(NAME)).unwrap().len(), 0);
        assert_eq!(std::fs::metadata(dir.join(PREVIOUS)).unwrap().len(), LARGEST + 1);
    }
}
