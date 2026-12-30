//! Application state shared across Tauri commands, global shortcuts, and the system tray.

use crate::context::mapping::{default_mappings, AppModeMapping};
use crate::insertion::InsertionBehavior;
use crate::ipc::supervisor::{EngineSupervisor, SupervisorStatus};
use crate::storage::{HistoryMode, HistoryStore};
use crate::tinyasr_engine::engine::TinyAsrEngine;
use crate::tinyasr_engine::manager::TinyAsrManager;
use crate::transform::TransformSession;
use crate::widget::WidgetPreferences;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub const WRITING_MODES: &[&str] = &["standard", "smart", "professional", "developer", "casual"];

#[cfg(target_os = "macos")]
pub const DEFAULT_SHORTCUT: &str = "CommandOrControl+Shift+Space";
#[cfg(not(target_os = "macos"))]
pub const DEFAULT_SHORTCUT: &str = "Control+Shift+Space";

#[cfg(target_os = "macos")]
pub const DEFAULT_PASTE_LAST_SHORTCUT: &str = "CommandOrControl+Alt+V";
#[cfg(not(target_os = "macos"))]
pub const DEFAULT_PASTE_LAST_SHORTCUT: &str = "Control+Alt+V";

#[cfg(target_os = "macos")]
pub const DEFAULT_TRANSFORM_SHORTCUT: &str = "CommandOrControl+Alt+T";
#[cfg(not(target_os = "macos"))]
pub const DEFAULT_TRANSFORM_SHORTCUT: &str = "Control+Alt+T";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RecordingMode {
    Toggle,
    Hold,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutConfig {
    pub accelerator: String,
    pub recording_mode: RecordingMode,
}

#[derive(Debug, Clone, Serialize)]
pub struct SettingsSnapshot {
    pub default_writing_mode: String,
    pub minimize_to_tray: bool,
    pub insertion_behavior: InsertionBehavior,
    pub selected_device_id: Option<String>,
    pub spoken_language: String,
    pub output_language: String,
    pub transcription_provider: String,
    pub enhancement_enabled: bool,
    pub primary_enhancement_provider: String,
    pub fallback_enhancement_provider: Option<String>,
    pub shortcut: ShortcutConfig,
    pub paste_last_shortcut: String,
    pub transform_shortcut: String,
    pub widget: WidgetPreferences,
    pub app_mappings: Vec<AppModeMapping>,
    pub history_mode: HistoryMode,
    pub history_retention_days: u32,
    pub analytics_opt_in: bool,
    pub diagnostic_logging: bool,
    pub active_operation_id: Option<String>,
    pub engine: SupervisorStatus,
}

pub struct AppState {
    pub supervisor: EngineSupervisor,
    pub tinyasr: Arc<TinyAsrEngine>,
    pub default_writing_mode: Mutex<String>,
    pub minimize_to_tray: Mutex<bool>,
    pub insertion_behavior: Mutex<InsertionBehavior>,
    pub selected_device_id: Mutex<Option<String>>,
    pub selected_device_name: Mutex<Option<String>>,
    pub spoken_language: Mutex<String>,
    pub output_language: Mutex<String>,
    pub transcription_provider: Mutex<String>,
    pub enhancement_enabled: Mutex<bool>,
    pub primary_enhancement_provider: Mutex<String>,
    pub fallback_enhancement_provider: Mutex<Option<String>>,
    pub shortcut: Mutex<ShortcutConfig>,
    pub paste_last_shortcut: Mutex<String>,
    pub transform_shortcut: Mutex<String>,
    pub transform_session: Mutex<TransformSession>,
    pub last_transcript: Mutex<Option<String>>,
    pub widget: Mutex<WidgetPreferences>,
    pub app_mappings: Mutex<Vec<AppModeMapping>>,
    pub history_mode: Mutex<HistoryMode>,
    pub history_retention_days: Mutex<u32>,
    pub analytics_opt_in: Mutex<bool>,
    pub diagnostic_logging: Mutex<bool>,
    pub history_store: Mutex<Option<HistoryStore>>,
    pub active_operation_id: Mutex<Option<String>>,
    /// Saved external foreground window handles (`HWND as isize`) keyed by `operation_id`
    /// so concurrent/overlapping dictations always restore focus to the exact window where
    /// each recording started.
    pub target_window_handles: Mutex<HashMap<String, isize>>,
    next_op_id: AtomicU64,
    /// Monotonic counter incremented every time the floating widget is shown so stale
    /// safety-hide timers can never dismiss a newer recording or notification.
    widget_seq: AtomicU64,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            supervisor: EngineSupervisor::new(),
            tinyasr: Arc::new(TinyAsrEngine::new(Arc::new(TinyAsrManager::default_manager()))),
            default_writing_mode: Mutex::new("smart".to_string()),
            minimize_to_tray: Mutex::new(true),
            insertion_behavior: Mutex::new(InsertionBehavior::AutoInsert),
            selected_device_id: Mutex::new(None),
            selected_device_name: Mutex::new(None),
            spoken_language: Mutex::new("auto".to_string()),
            output_language: Mutex::new("auto".to_string()),
            transcription_provider: Mutex::new(
                if !crate::credentials::has_api_key("groq_whisper")
                    && !crate::credentials::has_api_key("groq")
                    && (crate::credentials::has_api_key("openai_whisper")
                        || crate::credentials::has_api_key("openai"))
                {
                    "openai_whisper".to_string()
                } else {
                    "groq_whisper".to_string()
                },
            ),
            enhancement_enabled: Mutex::new(true),
            primary_enhancement_provider: Mutex::new("groq".to_string()),
            fallback_enhancement_provider: Mutex::new(None),
            shortcut: Mutex::new(ShortcutConfig {
                accelerator: DEFAULT_SHORTCUT.to_string(),
                recording_mode: RecordingMode::Toggle,
            }),
            paste_last_shortcut: Mutex::new(DEFAULT_PASTE_LAST_SHORTCUT.to_string()),
            transform_shortcut: Mutex::new(DEFAULT_TRANSFORM_SHORTCUT.to_string()),
            transform_session: Mutex::new(TransformSession::default()),
            last_transcript: Mutex::new(None),
            widget: Mutex::new(WidgetPreferences::default()),
            app_mappings: Mutex::new(default_mappings()),
            history_mode: Mutex::new(HistoryMode::Off),
            history_retention_days: Mutex::new(30),
            analytics_opt_in: Mutex::new(false),
            diagnostic_logging: Mutex::new(true),
            history_store: Mutex::new(None),
            active_operation_id: Mutex::new(None),
            target_window_handles: Mutex::new(HashMap::new()),
            next_op_id: AtomicU64::new(1),
            widget_seq: AtomicU64::new(0),
        }
    }

    pub fn next_operation_id(&self) -> String {
        format!("op-{}", self.next_op_id.fetch_add(1, Ordering::Relaxed))
    }

    pub fn bump_widget_seq(&self) -> u64 {
        self.widget_seq.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn current_widget_seq(&self) -> u64 {
        self.widget_seq.load(Ordering::SeqCst)
    }

    /// Persist a single non-secret preference into SQLite if the store is attached.
    /// Never pass API keys or secrets to this helper.
    pub fn persist_setting<T: Serialize>(&self, key: &str, value: &T) {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        if let Ok(guard) = self.history_store.lock() {
            if let Some(store) = guard.as_ref() {
                if let Err(err) = store.set_setting(key, value, now_ms) {
                    eprintln!("[storage] Failed to persist setting '{key}': {err}");
                }
            }
        }
    }

    /// Load previously saved non-secret preferences from SQLite, ignoring missing or
    /// malformed keys so startup always succeeds with safe defaults.
    pub fn hydrate_from_store(&self, store: &HistoryStore) {
        fn load<T: for<'de> Deserialize<'de>>(store: &HistoryStore, key: &str) -> Option<T> {
            match store.get_setting::<T>(key) {
                Ok(val) => val,
                Err(err) => {
                    eprintln!("[storage] Ignoring invalid saved setting '{key}': {err}");
                    None
                }
            }
        }

        if let Some(mode) = load::<String>(store, "default_writing_mode") {
            if is_valid_writing_mode(&mode) {
                if let Ok(mut g) = self.default_writing_mode.lock() {
                    *g = mode;
                }
            }
        }
        if let Some(v) = load::<bool>(store, "minimize_to_tray") {
            if let Ok(mut g) = self.minimize_to_tray.lock() {
                *g = v;
            }
        }
        if let Some(v) = load::<InsertionBehavior>(store, "insertion_behavior") {
            if let Ok(mut g) = self.insertion_behavior.lock() {
                *g = v;
            }
        }
        if let Some(v) = load::<Option<String>>(store, "selected_device_id") {
            if let Ok(mut g) = self.selected_device_id.lock() {
                *g = v.filter(|s| !s.trim().is_empty());
            }
        }
        if let Some(v) = load::<Option<String>>(store, "selected_device_name") {
            if let Ok(mut g) = self.selected_device_name.lock() {
                *g = v.filter(|s| !s.trim().is_empty());
            }
        }
        if let Some(v) = load::<String>(store, "spoken_language") {
            if !v.trim().is_empty() {
                if let Ok(mut g) = self.spoken_language.lock() {
                    *g = v;
                }
            }
        }
        if let Some(v) = load::<String>(store, "output_language") {
            if !v.trim().is_empty() {
                if let Ok(mut g) = self.output_language.lock() {
                    *g = v;
                }
            }
        }
        if let Some(v) = load::<String>(store, "transcription_provider") {
            if !v.trim().is_empty() {
                if let Ok(mut g) = self.transcription_provider.lock() {
                    *g = v;
                }
            }
        }
        if let Some(v) = load::<bool>(store, "enhancement_enabled") {
            if let Ok(mut g) = self.enhancement_enabled.lock() {
                *g = v;
            }
        }
        if let Some(v) = load::<String>(store, "primary_enhancement_provider") {
            if !v.trim().is_empty() {
                if let Ok(mut g) = self.primary_enhancement_provider.lock() {
                    *g = v;
                }
            }
        }
        if let Some(v) = load::<Option<String>>(store, "fallback_enhancement_provider") {
            if let Ok(mut g) = self.fallback_enhancement_provider.lock() {
                *g = v.filter(|s| !s.trim().is_empty());
            }
        }
        if let Some(v) = load::<ShortcutConfig>(store, "shortcut") {
            if !v.accelerator.trim().is_empty() {
                if let Ok(mut g) = self.shortcut.lock() {
                    *g = v;
                }
            }
        }
        if let Some(v) = load::<String>(store, "paste_last_shortcut") {
            if !v.trim().is_empty() {
                if let Ok(mut g) = self.paste_last_shortcut.lock() {
                    *g = v;
                }
            }
        }
        if let Some(v) = load::<String>(store, "transform_shortcut") {
            if !v.trim().is_empty() {
                if let Ok(mut g) = self.transform_shortcut.lock() {
                    *g = v;
                }
            }
        }
        if let Some(v) = load::<WidgetPreferences>(store, "widget") {
            if let Ok(mut g) = self.widget.lock() {
                *g = v;
            }
        }
        if let Some(v) = load::<Vec<AppModeMapping>>(store, "app_mappings") {
            if let Ok(mut g) = self.app_mappings.lock() {
                *g = v;
            }
        }
        if let Some(v) = load::<HistoryMode>(store, "history_mode") {
            if let Ok(mut g) = self.history_mode.lock() {
                *g = v;
            }
        }
        if let Some(v) = load::<u32>(store, "history_retention_days") {
            if let Ok(mut g) = self.history_retention_days.lock() {
                *g = v.max(1);
            }
        }
        if let Some(v) = load::<bool>(store, "analytics_opt_in") {
            if let Ok(mut g) = self.analytics_opt_in.lock() {
                *g = v;
            }
        }
        if let Some(v) = load::<bool>(store, "diagnostic_logging") {
            if let Ok(mut g) = self.diagnostic_logging.lock() {
                *g = v;
            }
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
            insertion_behavior: self
                .insertion_behavior
                .lock()
                .map(|v| *v)
                .unwrap_or(InsertionBehavior::AutoInsert),
            selected_device_id: self.selected_device_id.lock().ok().and_then(|v| v.clone()),
            spoken_language: self
                .spoken_language
                .lock()
                .map(|v| v.clone())
                .unwrap_or_else(|_| "auto".to_string()),
            output_language: self
                .output_language
                .lock()
                .map(|v| v.clone())
                .unwrap_or_else(|_| "auto".to_string()),
            transcription_provider: self
                .transcription_provider
                .lock()
                .map(|v| v.clone())
                .unwrap_or_else(|_| "groq_whisper".to_string()),
            enhancement_enabled: self.enhancement_enabled.lock().map(|v| *v).unwrap_or(true),
            primary_enhancement_provider: self
                .primary_enhancement_provider
                .lock()
                .map(|v| v.clone())
                .unwrap_or_else(|_| "groq".to_string()),
            fallback_enhancement_provider: self
                .fallback_enhancement_provider
                .lock()
                .ok()
                .and_then(|v| v.clone()),
            shortcut: self
                .shortcut
                .lock()
                .map(|c| c.clone())
                .unwrap_or(ShortcutConfig {
                    accelerator: DEFAULT_SHORTCUT.to_string(),
                    recording_mode: RecordingMode::Toggle,
                }),
            paste_last_shortcut: self
                .paste_last_shortcut
                .lock()
                .map(|s| s.clone())
                .unwrap_or_else(|_| DEFAULT_PASTE_LAST_SHORTCUT.to_string()),
            transform_shortcut: self
                .transform_shortcut
                .lock()
                .map(|s| s.clone())
                .unwrap_or_else(|_| DEFAULT_TRANSFORM_SHORTCUT.to_string()),
            widget: self.widget.lock().map(|w| w.clone()).unwrap_or_default(),
            app_mappings: self
                .app_mappings
                .lock()
                .map(|m| m.clone())
                .unwrap_or_else(|_| default_mappings()),
            history_mode: self.history_mode.lock().map(|m| *m).unwrap_or(HistoryMode::Off),
            history_retention_days: self.history_retention_days.lock().map(|d| *d).unwrap_or(30),
            analytics_opt_in: self.analytics_opt_in.lock().map(|a| *a).unwrap_or(false),
            diagnostic_logging: self.diagnostic_logging.lock().map(|d| *d).unwrap_or(true),
            active_operation_id: self.active_operation_id.lock().ok().and_then(|v| v.clone()),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widget::{AnimationLevel, WidgetPosition, WidgetSize};

    #[test]
    fn settings_persist_hydrate_and_tolerate_invalid_values() {
        let store = HistoryStore::open_in_memory().expect("in-memory sqlite");
        let first = AppState::new();
        {
            let mut g = first.history_store.lock().unwrap();
            *g = Some(HistoryStore::open_in_memory().expect("attached store"));
        }

        // Write directly into `store` simulating a previous session.
        let custom_shortcut = ShortcutConfig {
            accelerator: "Control+Alt+Space".to_string(),
            recording_mode: RecordingMode::Hold,
        };
        let custom_widget = WidgetPreferences {
            position: WidgetPosition::TopRight,
            size: WidgetSize::Compact,
            transparency: 0.85,
            animation_level: AnimationLevel::Subtle,
            reduced_motion: true,
            waveform_style: "dots".to_string(),
        };
        store.set_setting("default_writing_mode", &"developer", 1000).unwrap();
        store.set_setting("minimize_to_tray", &false, 1000).unwrap();
        store.set_setting("insertion_behavior", &InsertionBehavior::ClipboardOnly, 1000).unwrap();
        store.set_setting("selected_device_id", &Some("2".to_string()), 1000).unwrap();
        store.set_setting("selected_device_name", &Some("USB Studio Mic".to_string()), 1000).unwrap();
        store.set_setting("spoken_language", &"hi", 1000).unwrap();
        store.set_setting("output_language", &"en", 1000).unwrap();
        store.set_setting("transcription_provider", &"whisper_cpp", 1000).unwrap();
        store.set_setting("enhancement_enabled", &false, 1000).unwrap();
        store.set_setting("primary_enhancement_provider", &"ollama", 1000).unwrap();
        store.set_setting("fallback_enhancement_provider", &Some("groq".to_string()), 1000).unwrap();
        store.set_setting("shortcut", &custom_shortcut, 1000).unwrap();
        store.set_setting("paste_last_shortcut", &"Control+Alt+P", 1000).unwrap();
        store.set_setting("transform_shortcut", &"Control+Alt+R", 1000).unwrap();
        store.set_setting("widget", &custom_widget, 1000).unwrap();
        store.set_setting("history_mode", &HistoryMode::Advanced, 1000).unwrap();
        store.set_setting("history_retention_days", &7u32, 1000).unwrap();
        store.set_setting("analytics_opt_in", &false, 1000).unwrap();
        store.set_setting("diagnostic_logging", &false, 1000).unwrap();

        let second = AppState::new();
        second.hydrate_from_store(&store);
        let snap = second.snapshot();
        assert_eq!(snap.default_writing_mode, "developer");
        assert!(!snap.minimize_to_tray);
        assert_eq!(snap.insertion_behavior, InsertionBehavior::ClipboardOnly);
        assert_eq!(snap.selected_device_id.as_deref(), Some("2"));
        assert_eq!(
            second.selected_device_name.lock().unwrap().as_deref(),
            Some("USB Studio Mic")
        );
        assert_eq!(snap.spoken_language, "hi");
        assert_eq!(snap.output_language, "en");
        assert_eq!(snap.transcription_provider, "whisper_cpp");
        assert!(!snap.enhancement_enabled);
        assert_eq!(snap.primary_enhancement_provider, "ollama");
        assert_eq!(snap.fallback_enhancement_provider.as_deref(), Some("groq"));
        assert_eq!(snap.shortcut.accelerator, "Control+Alt+Space");
        assert_eq!(snap.shortcut.recording_mode, RecordingMode::Hold);
        assert_eq!(snap.paste_last_shortcut, "Control+Alt+P");
        assert_eq!(snap.transform_shortcut, "Control+Alt+R");
        assert_eq!(snap.widget.position, WidgetPosition::TopRight);
        assert_eq!(snap.widget.size, WidgetSize::Compact);
        assert!(snap.widget.reduced_motion);
        assert_eq!(snap.history_mode, HistoryMode::Advanced);
        assert_eq!(snap.history_retention_days, 7);
        assert!(!snap.diagnostic_logging);

        // Invalid/corrupted values must fall back safely without panicking or overwriting good state.
        store.set_setting("default_writing_mode", &"not_a_mode", 2000).unwrap();
        store.set_setting("history_retention_days", &"bad_type", 2000).unwrap();
        let third = AppState::new();
        third.hydrate_from_store(&store);
        assert_eq!(third.snapshot().default_writing_mode, "smart");
        assert_eq!(third.snapshot().history_retention_days, 30);

        // Test persist_setting helper directly via AppState.
        let path = std::env::temp_dir().join(format!("jusyap-settings-test-{}.sqlite3", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let disk_store = HistoryStore::open_path(&path).expect("open disk sqlite");
        {
            let mut g = third.history_store.lock().unwrap();
            *g = Some(disk_store);
        }
        third.persist_setting("default_writing_mode", &"casual");
        let reopened = HistoryStore::open_path(&path).expect("reopen disk sqlite");
        assert_eq!(reopened.get_setting::<String>("default_writing_mode").unwrap().as_deref(), Some("casual"));
        let _ = std::fs::remove_file(&path);
    }
}
