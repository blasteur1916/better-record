//! Sends the last exported video to the user's Google Drive or Dropbox, one
//! at a time, on its own thread. The accounts' tokens are kept by the system
//! (Windows Credential Manager, macOS Keychain, Linux Secret Service).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use br_core::ErrorCode;
use br_share::{AppId, Client, Control, Service, ShareError};
use tauri::AppHandle;
use tauri_specta::Event;

use crate::dto::{ShareFinished, ShareProgress, ShareService, SharingAccount};
use crate::error::AppError;

const PROGRESS_PERIOD: Duration = Duration::from_millis(200);
/// Tokens the system could not keep (a Linux desktop without a Secret
/// Service): they last until the app closes.
static UNKEPT: Mutex<BTreeMap<&str, String>> = Mutex::new(BTreeMap::new());
/// Under which the system keeps the tokens.
const KEPT_AS: &str = "Better Record";

impl ShareService {
    const ALL: [Self; 2] = [Self::GoogleDrive, Self::Dropbox];

    /// `None` when the app was built without it.
    fn client(self) -> Option<Client> {
        let (service, id, secret) = match self {
            Self::GoogleDrive => (
                Service::GoogleDrive,
                option_env!("BR_GOOGLE_CLIENT_ID"),
                option_env!("BR_GOOGLE_CLIENT_SECRET"),
            ),
            Self::Dropbox => (Service::Dropbox, option_env!("BR_DROPBOX_APP_KEY"), None),
        };
        let app = AppId {
            id: id?.to_owned(),
            secret: secret.map(str::to_owned),
        };
        Some(Client::new(service, app))
    }

    fn name(self) -> &'static str {
        match self {
            Self::GoogleDrive => "google-drive",
            Self::Dropbox => "dropbox",
        }
    }

    fn entry(self) -> keyring::Result<keyring::Entry> {
        keyring::Entry::new(KEPT_AS, self.name())
    }

    /// An unreadable store counts as no account: signing in still works.
    fn token(self) -> Option<String> {
        if let Some(token) = unkept().get(self.name()) {
            return Some(token.clone());
        }
        match self.entry().and_then(|e| e.get_password()) {
            Ok(token) => Some(token),
            Err(keyring::Error::NoEntry) => None,
            Err(e) => {
                tracing::warn!("the system's password store: {e}");
                None
            }
        }
    }

    fn keep(self, token: &str) {
        match self.entry().and_then(|e| e.set_password(token)) {
            Ok(()) => {
                unkept().remove(self.name());
            }
            Err(e) => {
                tracing::warn!("the account is kept until the app closes only: {e}");
                unkept().insert(self.name(), token.to_owned());
            }
        }
    }

    fn forget(self) -> Result<(), AppError> {
        let was_unkept = unkept().remove(self.name()).is_some();
        match self.entry().and_then(|e| e.delete_credential()) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) if was_unkept => Ok(()),
            Err(e) => Err(AppError::internal(format!("the system's password store: {e}"))),
        }
    }
}

fn unkept() -> std::sync::MutexGuard<'static, BTreeMap<&'static str, String>> {
    UNKEPT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The services this app can send to, and whether an account is connected.
pub fn accounts() -> Vec<SharingAccount> {
    ShareService::ALL
        .into_iter()
        .filter(|s| s.client().is_some())
        .map(|service| SharingAccount {
            service,
            connected: service.token().is_some(),
        })
        .collect()
}

/// Forgets the account, and has the service forget the app.
pub fn disconnect(service: ShareService) -> Result<(), AppError> {
    let token = service.token();
    service.forget()?;
    if let (Some(token), Some(client)) = (token, service.client())
        && let Err(e) = client.sign_out(&token)
    {
        // The app cannot use the account any more either way.
        tracing::warn!("signing out: {e}");
    }
    Ok(())
}

#[derive(Debug)]
struct Running {
    control: Arc<Control>,
    thread: JoinHandle<()>,
}

#[derive(Debug, Default)]
pub struct Sharer {
    running: Mutex<Option<Running>>,
}

impl Sharer {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Running>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `done` is what the browser says once the account is connected.
    pub fn start(&self, app: &AppHandle, service: ShareService, video: PathBuf, done: String) -> Result<(), AppError> {
        let client = service
            .client()
            .ok_or_else(|| AppError::new(ErrorCode::Unsupported, "this app was built without sharing"))?;
        let mut running = self.lock();
        if running.as_ref().is_some_and(|r| !r.thread.is_finished()) {
            return Err(AppError::new(ErrorCode::Internal, "a video is already being sent"));
        }
        let control = Arc::new(Control::default());
        let thread = std::thread::Builder::new()
            .name("share".into())
            .spawn({
                let (control, app) = (Arc::clone(&control), app.clone());
                move || run(&app, service, &client, &video, &done, &control)
            })
            .map_err(|e| AppError::internal(format!("cannot start sending: {e}")))?;
        *running = Some(Running { control, thread });
        Ok(())
    }

    pub fn is_sending(&self) -> bool {
        self.lock().as_ref().is_some_and(|r| !r.thread.is_finished())
    }

    /// The end is still reported, as cancelled.
    pub fn cancel(&self) {
        if let Some(r) = self.lock().as_ref() {
            r.control.cancel();
        }
    }
}

fn run(app: &AppHandle, service: ShareService, client: &Client, video: &Path, done: &str, control: &Control) {
    let start = Instant::now();
    let _awake = br_platform::KeepAwake::new("Better Record is sending a video", false)
        .inspect_err(|e| tracing::warn!("the computer may go to sleep: {e}"));
    let signing_in = AtomicBool::new(false);
    let outcome = std::thread::scope(|scope| {
        let work = scope.spawn(|| share(service, client, video, done, control, &signing_in));
        while !work.is_finished() {
            let (sent, total) = control.progress();
            let progress = ShareProgress {
                percent: u32::try_from(sent.min(total) * 100 / total.max(1)).unwrap_or(100),
                signing_in: signing_in.load(Ordering::Relaxed),
            };
            if let Err(e) = progress.emit(app) {
                tracing::warn!("could not send the progress: {e}");
            }
            std::thread::sleep(PROGRESS_PERIOD);
        }
        work.join()
    });
    let (link, error) = match outcome {
        Ok(Ok(link)) => (link, None),
        Ok(Err(e)) => (None, Some(e)),
        Err(_) => (None, Some(AppError::internal("sending stopped unexpectedly"))),
    };
    // Whoever has the link can watch: it stays out of the log.
    match &error {
        Some(e) => tracing::error!("sharing: {e}"),
        None => tracing::info!("shared: {} in {:.1?}", link.is_some(), start.elapsed()),
    }
    let finished = ShareFinished { service, link, error };
    if let Err(e) = finished.emit(app) {
        tracing::warn!("could not send the end of the sharing: {e}");
    }
}

/// `None` when cancelled.
fn share(
    service: ShareService,
    client: &Client,
    video: &Path,
    done: &str,
    control: &Control,
    signing_in: &AtomicBool,
) -> Result<Option<String>, AppError> {
    let name = video.file_name().unwrap_or_default().to_string_lossy();
    if let Some(token) = service.token() {
        match client.send(&token, video, &name, control) {
            // Taken back at the service: asked again, and replaced.
            Err(ShareError::SignedOut) => {}
            sent => return Ok(sent?),
        }
    }
    signing_in.store(true, Ordering::Relaxed);
    let Some(token) = client.sign_in(|address| open::that_detached(address), done, control)? else {
        return Ok(None);
    };
    signing_in.store(false, Ordering::Relaxed);
    service.keep(&token);
    Ok(client.send(&token, video, &name, control)?)
}
