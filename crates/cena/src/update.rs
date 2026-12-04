//! Installer hooks and automatic updates: new versions come from this repository's GitHub
//! Releases (Velopack packages), download in the background and install on restart.
//!
//! Only an installed copy updates; a development build or a loose `.exe` never does.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use eframe::egui;
use velopack::sources::{FileSource, GithubSource, HttpSource, NoneSource, UpdateSource};
use velopack::{UpdateCheck, UpdateInfo, UpdateManager, VelopackApp};

/// Where releases are published (`scripts/release.ps1`). Public, so the app needs no token.
pub const RELEASES_REPO: &str = "https://github.com/romulogdonadoni/cena";
/// Overrides the update source with a folder or an `http(s)` URL holding a Velopack feed.
/// For testing an update without publishing it.
pub const SOURCE_VAR: &str = "CENA_UPDATE_SOURCE";

/// First check after start.
const FIRST_CHECK_DELAY: Duration = Duration::from_secs(10);
/// Checks while the app stays open (GitHub allows 60 anonymous API calls an hour per IP).
const CHECK_INTERVAL: Duration = Duration::from_secs(4 * 60 * 60);
/// After a failed check (offline, rate limit), try again sooner.
const RETRY_INTERVAL: Duration = Duration::from_secs(30 * 60);

/// Handles the installer's hooks; must be the first thing `main` does. When the installer
/// starts the app for a hook (`--veloapp-install` and friends), this runs it and exits.
pub fn handle_installer_hooks() {
    VelopackApp::build()
        // A pending update is applied by `main` (`apply_downloaded`), with the same arguments.
        .set_auto_apply_on_startup(false)
        .run();
}

/// Whether this copy runs from the installer's folder.
pub fn is_installed() -> bool {
    static INSTALLED: OnceLock<bool> = OnceLock::new();
    *INSTALLED.get_or_init(|| UpdateManager::new(NoneSource {}, None, None).is_ok())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Not an installed copy: no updates.
    Unavailable,
    /// Waiting for the first check.
    Idle,
    Checking,
    UpToDate,
    Downloading {
        version: String,
        percent: u8,
    },
    /// Downloaded: installs when the app restarts.
    Ready {
        version: String,
    },
    /// The last check or download failed; it is tried again later.
    Failed,
}

struct Shared {
    status: Status,
    /// The downloaded update, applied on restart.
    ready: Option<UpdateInfo>,
}

pub struct Updater {
    shared: Arc<Mutex<Shared>>,
    /// Wakes the worker for a check now.
    wake: Option<Sender<()>>,
}

impl Updater {
    /// Starts checking in the background when this is an installed copy.
    pub fn start(ctx: &egui::Context) -> Self {
        let shared = Arc::new(Mutex::new(Shared {
            status: Status::Unavailable,
            ready: None,
        }));
        let Some(manager) = manager() else {
            return Self { shared, wake: None };
        };
        lock(&shared).status = Status::Idle;
        let (wake, woken) = mpsc::channel();
        let worker = Worker {
            manager,
            shared: shared.clone(),
            ctx: ctx.clone(),
        };
        let spawned = std::thread::Builder::new()
            .name("updater".into())
            .spawn(move || worker.run(woken));
        if let Err(err) = spawned {
            log::warn!("updates disabled: worker not started: {err}");
            lock(&shared).status = Status::Unavailable;
            return Self { shared, wake: None };
        }
        Self {
            shared,
            wake: Some(wake),
        }
    }

    /// No updates (capture mode).
    pub fn disabled() -> Self {
        Self {
            shared: Arc::new(Mutex::new(Shared {
                status: Status::Unavailable,
                ready: None,
            })),
            wake: None,
        }
    }

    pub fn status(&self) -> Status {
        lock(&self.shared).status.clone()
    }

    /// Checks right away (the "check for updates" button).
    pub fn check_now(&self) {
        if let Some(wake) = &self.wake {
            let _ = wake.send(());
        }
    }

    /// Marks the downloaded update to install once the window has closed; `main` then hands
    /// it to the installer, which restarts the app. Returns false when nothing is downloaded.
    pub fn install_on_exit(&self) -> bool {
        let Some(update) = lock(&self.shared).ready.clone() else {
            return false;
        };
        *lock_pending() = Some(update);
        true
    }
}

/// Version of the running app.
pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Installs an update downloaded by an earlier run, restarting with the same arguments.
pub fn apply_downloaded(args: &[String]) {
    let Some(manager) = manager() else {
        return;
    };
    if let Some(asset) = manager.get_update_pending_restart() {
        log::info!("installing the downloaded version {}", asset.Version);
        // Exits the process on success.
        if let Err(err) = manager.apply_updates_and_restart_with_args(&asset, args) {
            log::warn!("downloaded update not installed: {err}");
        }
    }
}

/// After the window closed: installs the update marked by [`Updater::install_on_exit`]
/// and starts the new version.
pub fn finish() {
    let Some(update) = lock_pending().take() else {
        return;
    };
    let Some(manager) = manager() else {
        return;
    };
    // Exits the process on success.
    if let Err(err) = manager.apply_updates_and_restart(&update) {
        log::warn!("update not installed: {err}");
    }
}

/// The update manager, or `None` outside an installed copy.
fn manager() -> Option<UpdateManager> {
    if !is_installed() {
        return None;
    }
    let source: Box<dyn UpdateSource> = match std::env::var(SOURCE_VAR) {
        Ok(url) if url.starts_with("http://") || url.starts_with("https://") => {
            Box::new(HttpSource::new(url))
        }
        Ok(folder) if !folder.is_empty() => Box::new(FileSource::new(folder)),
        _ => Box::new(GithubSource::new(RELEASES_REPO, None, false)),
    };
    match UpdateManager::new_boxed(source, None, None) {
        Ok(manager) => Some(manager),
        Err(err) => {
            log::warn!("updates disabled: {err}");
            None
        }
    }
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

/// The update to install after the window closes.
fn lock_pending() -> MutexGuard<'static, Option<UpdateInfo>> {
    static PENDING: OnceLock<Mutex<Option<UpdateInfo>>> = OnceLock::new();
    PENDING
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

struct Worker {
    manager: UpdateManager,
    shared: Arc<Mutex<Shared>>,
    ctx: egui::Context,
}

impl Worker {
    fn run(self, woken: mpsc::Receiver<()>) {
        let mut next = Instant::now() + FIRST_CHECK_DELAY;
        loop {
            match woken.recv_timeout(next.saturating_duration_since(Instant::now())) {
                Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let ok = self.check();
            next = Instant::now() + if ok { CHECK_INTERVAL } else { RETRY_INTERVAL };
        }
    }

    /// One check, downloading a newer version when there is one. Returns false on failure.
    fn check(&self) -> bool {
        let ready = lock(&self.shared)
            .ready
            .as_ref()
            .map(|u| u.TargetFullRelease.Version.clone());
        if ready.is_none() {
            self.set(Status::Checking);
        }
        let update = match self.manager.check_for_updates() {
            Ok(UpdateCheck::UpdateAvailable(update)) => *update,
            Ok(UpdateCheck::NoUpdateAvailable | UpdateCheck::RemoteIsEmpty) => {
                if ready.is_none() {
                    self.set(Status::UpToDate);
                }
                return true;
            }
            Err(err) => {
                log::warn!("update check failed: {err}");
                if ready.is_none() {
                    self.set(Status::Failed);
                }
                return false;
            }
        };
        let version = update.TargetFullRelease.Version.clone();
        if ready.as_deref() == Some(version.as_str()) {
            return true;
        }
        self.set(Status::Downloading {
            version: version.clone(),
            percent: 0,
        });

        let (progress, percents) = mpsc::channel::<i16>();
        let reporter = {
            let shared = self.shared.clone();
            let ctx = self.ctx.clone();
            let version = version.clone();
            std::thread::spawn(move || {
                for percent in percents {
                    lock(&shared).status = Status::Downloading {
                        version: version.clone(),
                        percent: percent.clamp(0, 100) as u8,
                    };
                    ctx.request_repaint();
                }
            })
        };
        let result = self.manager.download_updates(&update, Some(progress));
        let _ = reporter.join();
        match result {
            Ok(()) => {
                log::info!("version {version} downloaded");
                let mut shared = lock(&self.shared);
                shared.status = Status::Ready { version };
                shared.ready = Some(update);
                drop(shared);
                self.ctx.request_repaint();
                true
            }
            Err(err) => {
                log::warn!("update download failed: {err}");
                // An older download stays ready to install.
                match ready {
                    Some(version) => self.set(Status::Ready { version }),
                    None => self.set(Status::Failed),
                }
                false
            }
        }
    }

    fn set(&self, status: Status) {
        lock(&self.shared).status = status;
        self.ctx.request_repaint();
    }
}
