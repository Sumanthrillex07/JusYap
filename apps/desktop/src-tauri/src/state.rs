//! Application state shared across Tauri commands and the system tray.

use crate::ipc::supervisor::{EngineSupervisor, SupervisorStatus};
use serde::Serialize;
use std::sync::Mutex;

pub const WRITING_MODES: &[&str] = &["standard", "smart", "professional", "developer", "casual"];

#[derive(Debug, Clone, Serialize)]
pub struct SettingsSnapshot {
    pub default_writing_mode: String,
    pub minimize_to_tray: bool,
    pub engine: SupervisorStatus,
}

pub struct AppState {
    pub supervisor: EngineSupervisor,
    pub default_writing_mode: Mutex<String>,
    pub minimize_to_tray: Mutex<bool>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            supervisor: EngineSupervisor::new(),
            default_writing_mode: Mutex::new("smart".to_string()),
            minimize_to_tray: Mutex::new(true),
        }
    }

    pub fn snapshot(&self) -> SettingsSnapshot {
        SettingsSnapshot {
            default_writing_mode: self
                .default_writing_mode
                .lock()
                .map(|m| m.clone())
                .unwrap_or_else(|_| "smart".to_string()),
            minimize_to_tray: self.minimize_to_tray.lock().map(|v| *v).unwrap_or(true),
            engine: self.supervisor.status(),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

pub fn is_valid_writing_mode(mode: &str) -> bool {
    WRITING_MODES.contains(&mode)
}
