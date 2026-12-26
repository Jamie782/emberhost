//! Shared application state. Everything the backend does hangs off `Core`,
//! which knows nothing about windows and can be created in tests.

use crate::{
    database::Db,
    error::Result,
    events::EventSink,
    preferences::{self, Preferences},
    servers::runtime::Runtime,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, RwLock},
};
use tokio_util::sync::CancellationToken;

pub const USER_AGENT: &str = concat!("EmberHost/", env!("CARGO_PKG_VERSION"));

pub struct Core {
    pub db: Db,
    pub data_dir: PathBuf,
    pub http: reqwest::Client,
    pub events: Arc<dyn EventSink>,
    pub prefs: RwLock<Preferences>,
    pub runtimes: Mutex<HashMap<String, Arc<Runtime>>>,
    pub jobs: Mutex<HashMap<String, CancellationToken>>,
    pub java_cache: Mutex<HashMap<PathBuf, crate::java::JavaRuntime>>,
    pub tunnels: crate::networking::tunnel::Tunnels,
}

impl Core {
    pub fn new(data_dir: &Path, events: Arc<dyn EventSink>) -> Result<Arc<Self>> {
        std::fs::create_dir_all(data_dir)?;
        let db = Db::open(&data_dir.join("emberhost.db"))?;
        let prefs = preferences::load(&db);
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(std::time::Duration::from_secs(15))
            .read_timeout(std::time::Duration::from_secs(45))
            .build()?;
        let core = Arc::new(Self {
            db,
            data_dir: data_dir.to_path_buf(),
            http,
            events,
            prefs: RwLock::new(prefs),
            runtimes: Default::default(),
            jobs: Default::default(),
            java_cache: Default::default(),
            tunnels: Default::default(),
        });
        crate::servers::registry::restore_runtimes(&core)?;
        Ok(core)
    }

    pub fn prefs(&self) -> Preferences {
        self.prefs.read().unwrap_or_else(|p| p.into_inner()).clone()
    }

    pub fn emit<T: serde::Serialize>(&self, name: &str, payload: &T) {
        crate::events::emit(self.events.as_ref(), name, payload);
    }

    pub fn notify(&self, title: &str, body: &str) {
        if self.prefs().notifications {
            self.events.notify(title, body);
        }
    }

    /// Default home for new servers. Deliberately not Documents: OneDrive
    /// syncs that folder on Windows and corrupts worlds that are being written.
    pub fn server_dir(&self) -> PathBuf {
        self.prefs().server_dir.map(PathBuf::from).unwrap_or_else(|| self.home().join("servers"))
    }

    pub fn backup_dir(&self) -> PathBuf {
        self.prefs().backup_dir.map(PathBuf::from).unwrap_or_else(|| self.home().join("backups"))
    }

    pub fn java_dir(&self) -> PathBuf {
        self.data_dir.join("java")
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.data_dir.join("cache")
    }

    fn home(&self) -> PathBuf {
        if std::env::var_os("EMBERHOST_DATA_DIR").is_some() || cfg!(test) {
            return self.data_dir.clone();
        }
        dirs::home_dir().map(|h| h.join("EmberHost")).unwrap_or_else(|| self.data_dir.clone())
    }

    /// Register a cancellable job, replacing nothing: one job per key.
    pub fn begin_job(&self, key: &str) -> Result<CancellationToken> {
        let mut jobs = self.jobs.lock().unwrap();
        if jobs.contains_key(key) {
            return Err(crate::error::AppError::new("busy", "Something is already in progress. Wait for it to finish."));
        }
        let t = CancellationToken::new();
        jobs.insert(key.into(), t.clone());
        Ok(t)
    }

    pub fn end_job(&self, key: &str) {
        self.jobs.lock().unwrap().remove(key);
    }

    pub fn cancel_job(&self, key: &str) {
        if let Some(t) = self.jobs.lock().unwrap().get(key) {
            t.cancel();
        }
    }

    pub fn job_running(&self, key: &str) -> bool {
        self.jobs.lock().unwrap().contains_key(key)
    }
}

/// Named after the app identifier: the Windows installer puts the program itself
/// in `%LOCALAPPDATA%\EmberHost`, and data must not live among its files.
pub fn default_data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("EMBERHOST_DATA_DIR") {
        return d.into();
    }
    dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("app.emberhost.desktop")
}
