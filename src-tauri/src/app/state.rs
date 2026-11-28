//! Shared application state, managed by Tauri.

use std::sync::{Mutex, MutexGuard, RwLock};
use std::time::Instant;

use rusqlite::Connection;

use super::config::{EmulatorConfig, Settings};
use super::paths::{self, Paths};
use crate::database::schema;
use crate::error::{AppError, Result};

#[derive(Debug, Clone)]
pub struct RunningGame {
    pub game_id: String,
    pub pid: u32,
    pub started: Instant,
    pub session_id: i64,
}

pub struct AppState {
    pub paths: Paths,
    pub settings: RwLock<Settings>,
    pub emulator: RwLock<EmulatorConfig>,
    db: Mutex<Connection>,
    pub running: Mutex<Option<RunningGame>>,
    pub http: reqwest::Client,
    /// Serializes transfers, imports and restores (anything that rewrites saves or the vault).
    pub write_lock: Mutex<()>,
    pub scan_lock: Mutex<()>,
    pub first_run: bool,
    pub startup_notices: Mutex<Vec<String>>,
}

pub const USER_AGENT: &str = concat!("PokemonCenter/", env!("CARGO_PKG_VERSION"));

impl AppState {
    pub fn init() -> Result<Self> {
        Self::init_at(paths::resolve_root())
    }

    pub fn init_at(root: std::path::PathBuf) -> Result<Self> {
        let paths = Paths::new(root);
        let first_run = !paths.root.exists();
        paths.ensure_layout()?;
        let settings = Settings::load(&paths.settings_file)?;
        let emulator = EmulatorConfig::load(&paths.emulator_config_file)?;
        let db = schema::open(&paths.db)?;
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .map_err(|e| AppError::new("network", e.to_string()))?;
        Ok(Self {
            paths,
            settings: RwLock::new(settings),
            emulator: RwLock::new(emulator),
            db: Mutex::new(db),
            running: Mutex::new(None),
            http,
            write_lock: Mutex::new(()),
            scan_lock: Mutex::new(()),
            first_run,
            startup_notices: Mutex::new(Vec::new()),
        })
    }

    pub fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn settings(&self) -> Settings {
        self.settings
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub fn emulator_config(&self) -> EmulatorConfig {
        self.emulator
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub fn running_game(&self) -> Option<RunningGame> {
        self.running
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub fn notice(&self, msg: impl Into<String>) {
        self.startup_notices
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(msg.into());
    }
}
