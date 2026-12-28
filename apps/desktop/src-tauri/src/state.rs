//! Application state shared across Tauri commands, global shortcuts, and the system tray.

use crate::context::mapping::{default_mappings, AppModeMapping};
use crate::insertion::InsertionBehavior;
use crate::ipc::supervisor::{EngineSupervisor, SupervisorStatus};
use crate::storage::{HistoryMode, HistoryStore};
use crate::transform::TransformSession;
use crate::widget::WidgetPreferences;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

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
    pub default_writing_mode: Mutex<String>,
    pub minimize_to_tray: Mutex<bool>,
    pub insertion_behavior: Mutex<InsertionBehavior>,
    pub selected_device_id: Mutex<Option<String>>,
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
            default_writing_mode: Mutex::new("smart".to_string()),
            minimize_to_tray: Mutex::new(true),
            insertion_behavior: Mutex::new(InsertionBehavior::AutoInsert),
            selected_device_id: Mutex::new(None),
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
