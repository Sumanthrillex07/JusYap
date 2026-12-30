//! JusYap native desktop core.
//!
//! Responsibilities:
//! - Application lifecycle, windows, and system tray (Phase 1)
//! - Python AI engine sidecar supervision & stdio IPC (Phase 1)
//! - Global keyboard shortcuts for toggle & hold modes (Phase 2)
//! - Clipboard-paste text insertion with preservation fallback (Phase 2)
//! - Active application detection (`context` module, Phase 6)

pub mod context;
pub mod credentials;
pub mod insertion;
pub mod ipc;
pub mod logging;
pub mod shortcuts;
pub mod state;
pub mod storage;
pub mod tinyasr_engine;
pub mod transform;
pub mod tray;
pub mod updater;
pub mod widget;

use insertion::clipboard::ClipboardTextInserter;
use insertion::InsertionBehavior;
use ipc::supervisor::resolve_sidecar_launch;
use state::{is_valid_writing_mode, AppState, SettingsSnapshot, ShortcutConfig};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use tauri::{Emitter, Manager, RunEvent, State, WindowEvent};
use tray::TrayHandles;

#[tauri::command]
fn get_app_info() -> serde_json::Value {
    serde_json::json!({
        "name": "JusYap",
        "version": env!("CARGO_PKG_VERSION"),
        "ipc_protocol_version": ipc::IPC_PROTOCOL_VERSION,
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH
    })
}

#[tauri::command]
fn get_settings_snapshot(state: State<'_, AppState>) -> SettingsSnapshot {
    state.snapshot()
}

#[tauri::command]
async fn get_engine_health(app: tauri::AppHandle) -> Result<BTreeMap<String, serde_json::Value>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<AppState>()
            .supervisor
            .health()
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn restart_engine(app: tauri::AppHandle) -> Result<SettingsSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let res_dir = app.path().resource_dir().ok();
        let launch = resolve_sidecar_launch(res_dir.as_deref());
        state.supervisor.restart(launch).map_err(|e| e.to_string())?;
        let _ = app.emit("engine://state", state.supervisor.status());
        Ok(state.snapshot())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_audio_devices(app: tauri::AppHandle) -> Result<BTreeMap<String, serde_json::Value>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<AppState>()
            .supervisor
            .request("audio.list_devices", BTreeMap::new(), Duration::from_secs(5))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn set_selected_device(
    state: State<'_, AppState>,
    device_id: Option<String>,
    device_name: Option<String>,
) -> Option<String> {
    let clean_name = device_name.filter(|s| !s.trim().is_empty());
    if let Ok(mut guard) = state.selected_device_id.lock() {
        *guard = device_id.clone();
    }
    if let Ok(mut guard) = state.selected_device_name.lock() {
        *guard = clean_name.clone();
    }
    state.persist_setting("selected_device_id", &device_id);
    state.persist_setting("selected_device_name", &clean_name);
    device_id
}

#[tauri::command]
async fn start_recording(app: tauri::AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || shortcuts::start_recording_op(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn stop_recording(app: tauri::AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || shortcuts::stop_recording_op(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cancel_operation(app: tauri::AppHandle, operation_id: String) -> Result<BTreeMap<String, serde_json::Value>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        if let Ok(mut active) = state.active_operation_id.lock() {
            if active.as_deref() == Some(operation_id.as_str()) {
                *active = None;
            }
        }
        if state.tinyasr.cancel_recording(&operation_id) {
            return Ok(BTreeMap::new());
        }
        state
            .supervisor
            .cancel_operation(&operation_id)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn set_shortcut_config(app: tauri::AppHandle, config: ShortcutConfig) -> Result<ShortcutConfig, String> {
    shortcuts::update_shortcut(&app, config)
}

#[tauri::command]
fn set_paste_last_shortcut(app: tauri::AppHandle, accelerator: String) -> Result<String, String> {
    shortcuts::update_paste_last_shortcut(&app, accelerator)
}

#[tauri::command]
fn set_transform_shortcut(app: tauri::AppHandle, accelerator: String) -> Result<String, String> {
    shortcuts::update_transform_shortcut(&app, accelerator)
}

#[tauri::command]
fn transform_get_state(state: State<'_, AppState>) -> transform::TransformSession {
    state
        .transform_session
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default()
}

#[tauri::command]
fn transform_set_selected_text(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    text: String,
) -> transform::TransformSession {
    let snapshot = {
        let mut guard = state.transform_session.lock().expect("transform mutex poisoned");
        guard.selected_text = text;
        guard.error = None;
        guard.clone()
    };
    transform::emit_transform_state(&app, &snapshot);
    snapshot
}

#[tauri::command]
async fn transform_start_recording(app: tauri::AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || transform::start_instruction_recording(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn transform_stop_recording(app: tauri::AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || transform::stop_instruction_recording(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn transform_submit_instruction(
    app: tauri::AppHandle,
    instruction: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || transform::run_transform_ai(&app, instruction))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn transform_replace(app: tauri::AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || transform::replace_selection(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn transform_cancel(app: tauri::AppHandle) {
    transform::cancel_transform(&app);
}

#[tauri::command]
async fn paste_last_transcript(app: tauri::AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || shortcuts::paste_last_transcript_op(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn set_insertion_behavior(state: State<'_, AppState>, behavior: InsertionBehavior) -> InsertionBehavior {
    if let Ok(mut guard) = state.insertion_behavior.lock() {
        *guard = behavior;
    }
    state.persist_setting("insertion_behavior", &behavior);
    behavior
}

#[tauri::command]
fn set_default_writing_mode(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    mode: String,
) -> Result<String, String> {
    if !is_valid_writing_mode(&mode) {
        return Err(format!("Unsupported writing mode: {mode}"));
    }
    if let Ok(mut guard) = state.default_writing_mode.lock() {
        *guard = mode.clone();
    }
    state.persist_setting("default_writing_mode", &mode);
    if let Some(handles) = app.try_state::<TrayHandles>() {
        handles.update_writing_mode(&mode);
    }
    let _ = app.emit("settings://writing-mode", &mode);
    Ok(mode)
}

#[tauri::command]
fn set_minimize_to_tray(state: State<'_, AppState>, enabled: bool) -> bool {
    if let Ok(mut guard) = state.minimize_to_tray.lock() {
        *guard = enabled;
    }
    state.persist_setting("minimize_to_tray", &enabled);
    enabled
}

#[tauri::command]
fn set_transcription_preferences(
    state: State<'_, AppState>,
    provider_id: String,
    spoken_language: String,
    output_language: String,
) -> Result<(), String> {
    if provider_id != "tinyasr" {
        // Free ~120 MiB RAM immediately when user switches away from TinyASR.
        state.tinyasr.unload();
    }
    if let Ok(mut p) = state.transcription_provider.lock() {
        *p = provider_id.clone();
    }
    if let Ok(mut s) = state.spoken_language.lock() {
        *s = spoken_language.clone();
    }
    if let Ok(mut o) = state.output_language.lock() {
        *o = output_language.clone();
    }
    state.persist_setting("transcription_provider", &provider_id);
    state.persist_setting("spoken_language", &spoken_language);
    state.persist_setting("output_language", &output_language);
    Ok(())
}

#[tauri::command]
fn tinyasr_status(state: State<'_, AppState>) -> tinyasr_engine::catalog::TinyAsrStatus {
    state.tinyasr.manager.status(state.tinyasr.active_pack_id())
}

#[tauri::command]
async fn tinyasr_download_pack(
    app: tauri::AppHandle,
    pack_id: String,
    user_consent: bool,
) -> Result<(), String> {
    let manager = Arc::clone(&app.state::<AppState>().tinyasr.manager);
    manager.download_pack(&app, &pack_id, user_consent).await
}

#[tauri::command]
fn tinyasr_cancel_download(state: State<'_, AppState>, pack_id: String) -> bool {
    state.tinyasr.manager.cancel_download(&pack_id)
}

#[tauri::command]
fn tinyasr_delete_pack(state: State<'_, AppState>, pack_id: String) -> Result<bool, String> {
    if state.tinyasr.active_pack_id().as_deref() == Some(pack_id.as_str()) {
        state.tinyasr.unload();
    }
    state.tinyasr.manager.delete_pack(&pack_id)
}

#[tauri::command]
fn tinyasr_unload(state: State<'_, AppState>) {
    state.tinyasr.unload();
}

#[tauri::command]
async fn list_models(
    app: tauri::AppHandle,
    models_dir: Option<String>,
) -> Result<BTreeMap<String, serde_json::Value>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut params = BTreeMap::new();
        if let Some(dir) = models_dir {
            params.insert("models_dir".to_string(), serde_json::Value::String(dir));
        }
        app.state::<AppState>()
            .supervisor
            .request("model.list", params, Duration::from_secs(10))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn download_model(
    app: tauri::AppHandle,
    model_id: String,
    user_consent: bool,
) -> Result<BTreeMap<String, serde_json::Value>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut params = BTreeMap::new();
        params.insert("model_id".to_string(), serde_json::Value::String(model_id));
        params.insert("user_consent".to_string(), serde_json::Value::Bool(user_consent));
        app.state::<AppState>()
            .supervisor
            .request("model.download", params, Duration::from_secs(10))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cancel_model_download(
    app: tauri::AppHandle,
    model_id: String,
) -> Result<BTreeMap<String, serde_json::Value>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut params = BTreeMap::new();
        params.insert("model_id".to_string(), serde_json::Value::String(model_id));
        app.state::<AppState>()
            .supervisor
            .request("model.download.cancel", params, Duration::from_secs(5))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn delete_model(
    app: tauri::AppHandle,
    model_id: String,
) -> Result<BTreeMap<String, serde_json::Value>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut params = BTreeMap::new();
        params.insert("model_id".to_string(), serde_json::Value::String(model_id));
        app.state::<AppState>()
            .supervisor
            .request("model.delete", params, Duration::from_secs(10))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn load_model(
    app: tauri::AppHandle,
    model_id: String,
) -> Result<BTreeMap<String, serde_json::Value>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut params = BTreeMap::new();
        params.insert("model_id".to_string(), serde_json::Value::String(model_id));
        params.insert("allow_download".to_string(), serde_json::Value::Bool(false));
        app.state::<AppState>()
            .supervisor
            .request("model.load", params, Duration::from_secs(30))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn test_transcription_provider(
    app: tauri::AppHandle,
    provider_id: String,
) -> Result<BTreeMap<String, serde_json::Value>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut params = BTreeMap::new();
        params.insert("provider_id".to_string(), serde_json::Value::String(provider_id.clone()));
        let key = credentials::get_api_key(&provider_id).or_else(|| match provider_id.as_str() {
            "groq_whisper" => credentials::get_api_key("groq"),
            "openai_whisper" => credentials::get_api_key("openai"),
            _ => None,
        });
        if let Some(k) = key {
            params.insert("api_key".to_string(), serde_json::Value::String(k));
        }
        app.state::<AppState>()
            .supervisor
            .request("provider.test", params, Duration::from_secs(15))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn set_provider_api_key(
    app: tauri::AppHandle,
    provider_id: String,
    api_key: String,
) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        credentials::set_api_key(&provider_id, &api_key)?;
        let state = app.state::<AppState>();
        // When the user saves a Groq or OpenAI key, default transcription to that cloud
        // Whisper provider immediately so voice-to-text works with zero extra clicks.
        if provider_id == "groq" || provider_id == "groq_whisper" {
            if let Ok(mut p) = state.transcription_provider.lock() {
                *p = "groq_whisper".to_string();
            }
            state.persist_setting("transcription_provider", &"groq_whisper");
        } else if provider_id == "openai" || provider_id == "openai_whisper" {
            if let Ok(mut p) = state.transcription_provider.lock() {
                *p = "openai_whisper".to_string();
            }
            state.persist_setting("transcription_provider", &"openai_whisper");
        }
        Ok(true)
    })
    .await
    .map_err(|e| format!("Credential task failed: {e}"))?
}

#[tauri::command]
fn has_provider_api_key(provider_id: String) -> bool {
    credentials::has_api_key(&provider_id)
}

#[tauri::command]
fn delete_provider_api_key(provider_id: String) -> Result<bool, String> {
    credentials::delete_api_key(&provider_id)?;
    Ok(true)
}

#[tauri::command]
fn set_widget_preferences(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    prefs: widget::WidgetPreferences,
) -> widget::WidgetPreferences {
    if let Ok(mut guard) = state.widget.lock() {
        *guard = prefs.clone();
    }
    state.persist_setting("widget", &prefs);
    let _ = app.emit("settings://widget-prefs", &prefs);
    prefs
}

#[tauri::command]
fn get_widget_init_state(state: State<'_, AppState>) -> serde_json::Value {
    let writing_mode = state
        .default_writing_mode
        .lock()
        .map(|m| m.clone())
        .unwrap_or_else(|_| "smart".to_string());
    let prefs = state.widget.lock().map(|w| w.clone()).unwrap_or_default();
    serde_json::json!({
        "writing_mode": writing_mode,
        "prefs": prefs,
    })
}

#[tauri::command]
fn show_widget(app: tauri::AppHandle, state: State<'_, AppState>) {
    let prefs = state.widget.lock().map(|w| w.clone()).unwrap_or_default();
    let w_handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        widget::show_and_position_widget(&w_handle, &prefs);
    });
}

#[tauri::command]
fn hide_widget(app: tauri::AppHandle) {
    let w_handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        widget::hide_widget(&w_handle);
    });
}

#[tauri::command]
fn set_widget_expanded(app: tauri::AppHandle, state: State<'_, AppState>, expanded: bool) {
    let prefs = state.widget.lock().map(|w| w.clone()).unwrap_or_default();
    let active_op = state.active_operation_id.lock().ok().and_then(|v| v.clone());
    let preferred_hwnd = active_op.and_then(|op| {
        state
            .target_window_handles
            .lock()
            .ok()
            .and_then(|m| m.get(&op).copied())
    });
    let w_handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        widget::set_widget_expanded(&w_handle, &prefs, preferred_hwnd, expanded);
    });
}

#[tauri::command]
fn get_active_app_context() -> Result<context::ApplicationContext, String> {
    use context::ApplicationContextProvider;
    context::native::NativeContextProvider::new()
        .current_context()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_app_mappings(
    state: State<'_, AppState>,
    mappings: Vec<context::mapping::AppModeMapping>,
) -> Vec<context::mapping::AppModeMapping> {
    if let Ok(mut guard) = state.app_mappings.lock() {
        *guard = mappings.clone();
    }
    state.persist_setting("app_mappings", &mappings);
    mappings
}

#[tauri::command]
fn set_privacy_preferences(
    state: State<'_, AppState>,
    history_mode: storage::HistoryMode,
    retention_days: u32,
    analytics_opt_in: bool,
    diagnostic_logging: bool,
) -> Result<(), String> {
    let clamped_days = retention_days.max(1);
    if let Ok(mut m) = state.history_mode.lock() {
        *m = history_mode;
    }
    if let Ok(mut r) = state.history_retention_days.lock() {
        *r = clamped_days;
    }
    if let Ok(mut a) = state.analytics_opt_in.lock() {
        *a = analytics_opt_in;
    }
    if let Ok(mut d) = state.diagnostic_logging.lock() {
        *d = diagnostic_logging;
    }
    state.persist_setting("history_mode", &history_mode);
    state.persist_setting("history_retention_days", &clamped_days);
    state.persist_setting("analytics_opt_in", &analytics_opt_in);
    state.persist_setting("diagnostic_logging", &diagnostic_logging);
    Ok(())
}

#[tauri::command]
fn list_history(
    state: State<'_, AppState>,
    search: Option<String>,
    app_filter: Option<String>,
) -> Result<Vec<storage::HistoryEntry>, String> {
    let guard = state.history_store.lock().map_err(|_| "history lock poisoned".to_string())?;
    let Some(store) = guard.as_ref() else {
        return Ok(Vec::new());
    };
    store.list(search.as_deref(), app_filter.as_deref(), 200)
}

#[tauri::command]
fn delete_history_entry(state: State<'_, AppState>, id: i64) -> Result<bool, String> {
    let guard = state.history_store.lock().map_err(|_| "history lock poisoned".to_string())?;
    let Some(store) = guard.as_ref() else {
        return Ok(false);
    };
    store.delete(id)
}

#[tauri::command]
fn clear_history(state: State<'_, AppState>) -> Result<(), String> {
    let guard = state.history_store.lock().map_err(|_| "history lock poisoned".to_string())?;
    let Some(store) = guard.as_ref() else {
        return Ok(());
    };
    store.clear_all()
}

pub(crate) fn handle_final_dictation_insertion(
    ins_handle: tauri::AppHandle,
    op_id: Option<String>,
    text_owned: String,
    original_owned: Option<String>,
    mode_owned: Option<String>,
) {
    let mut recent_snapshot: Option<Vec<storage::RecentTranscript>> = None;
    if let Some(s) = ins_handle.try_state::<AppState>() {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        let h_mode = s.history_mode.lock().map(|m| *m).unwrap_or(storage::HistoryMode::Off);
        if let Ok(guard) = s.history_store.lock() {
            if let Some(store) = guard.as_ref() {
                if let Err(err) = store.record_recent(
                    &text_owned,
                    mode_owned.as_deref(),
                    None,
                    now_ms,
                ) {
                    eprintln!("[storage] Failed to record recent transcript: {err}");
                    let _ = ins_handle.emit(
                        "recent://notice",
                        format!("Could not save recent transcript: {err}"),
                    );
                }
                match store.list_recent() {
                    Ok(list) => recent_snapshot = Some(list),
                    Err(err) => {
                        eprintln!("[storage] Failed to list recent transcripts: {err}");
                    }
                }
                if h_mode != storage::HistoryMode::Off {
                    if let Err(err) = store.record(
                        h_mode,
                        &text_owned,
                        original_owned.as_deref(),
                        mode_owned.as_deref(),
                        None,
                        None,
                        now_ms,
                    ) {
                        eprintln!("[storage] Failed to record history entry: {err}");
                    }
                }
            }
        }
    }
    if let Some(list) = recent_snapshot {
        sync_recent_to_tray_and_ui(&ins_handle, list);
    } else if let Some(s) = ins_handle.try_state::<AppState>() {
        if let Ok(mut last) = s.last_transcript.lock() {
            *last = Some(text_owned.clone());
        }
    }
    let behavior = ins_handle
        .state::<AppState>()
        .insertion_behavior
        .lock()
        .map(|b| *b)
        .unwrap_or(InsertionBehavior::AutoInsert);

    if behavior == InsertionBehavior::PreviewBeforeInsert {
        if let Some(s) = ins_handle.try_state::<AppState>() {
            if let Ok(mut active) = s.active_operation_id.lock() {
                if op_id.is_some() && *active == op_id {
                    *active = None;
                }
            }
        }
        let _ = ins_handle.emit(
            "insertion://preview",
            serde_json::json!({ "operation_id": op_id, "text": text_owned }),
        );
        widget::schedule_hide_widget(ins_handle.clone(), 12_500);
        return;
    }

    let target_hwnd = ins_handle.try_state::<AppState>().and_then(|s| {
        op_id.as_deref().and_then(|id| {
            s.target_window_handles.lock().ok().and_then(|mut m| m.remove(id))
        })
    });

    let inserter = ClipboardTextInserter::new();
    let clear_active = |handle: &tauri::AppHandle| {
        if let Some(s) = handle.try_state::<AppState>() {
            if let Ok(mut active) = s.active_operation_id.lock() {
                if op_id.is_some() && *active == op_id {
                    *active = None;
                }
            }
        }
    };
    match inserter.insert_into(&text_owned, behavior, target_hwnd) {
        Ok(outcome) => {
            clear_active(&ins_handle);
            let is_clipboard_only =
                outcome.strategy == insertion::InsertionStrategy::ClipboardOnly;
            let _ = ins_handle.emit(
                "insertion://result",
                serde_json::json!({
                    "ok": true,
                    "operation_id": op_id,
                    "strategy": outcome.strategy,
                    "message": outcome.message,
                    "text": text_owned
                }),
            );
            widget::schedule_hide_widget(
                ins_handle.clone(),
                if is_clipboard_only { 2800 } else { 1650 },
            );
        }
        Err(err) => {
            clear_active(&ins_handle);
            let _ = ins_handle.emit(
                "insertion://result",
                serde_json::json!({
                    "ok": false,
                    "operation_id": op_id,
                    "error": err.to_string(),
                    "text": text_owned
                }),
            );
            widget::schedule_hide_widget(ins_handle.clone(), 12_500);
        }
    }
}

fn sync_recent_to_tray_and_ui(app: &tauri::AppHandle, entries: Vec<storage::RecentTranscript>) {
    let latest = entries.first().map(|e| e.final_text.clone());
    if let Some(s) = app.try_state::<AppState>() {
        if let Ok(mut guard) = s.last_transcript.lock() {
            *guard = latest;
        }
    }
    let tray_app = app.clone();
    let tray_entries = entries.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(tray) = tray_app.try_state::<TrayHandles>() {
            tray.update_recent_transcripts(&tray_app, &tray_entries);
        }
    });
    let _ = app.emit("recent://updated", &entries);
}

#[tauri::command]
fn list_recent_transcripts(state: State<'_, AppState>) -> Result<Vec<storage::RecentTranscript>, String> {
    let guard = state.history_store.lock().map_err(|_| "history lock poisoned".to_string())?;
    let Some(store) = guard.as_ref() else {
        return Ok(Vec::new());
    };
    store.list_recent()
}

#[tauri::command]
fn delete_recent_transcript(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> Result<bool, String> {
    let (deleted, updated) = {
        let guard = state.history_store.lock().map_err(|_| "history lock poisoned".to_string())?;
        let Some(store) = guard.as_ref() else {
            return Ok(false);
        };
        let del = store.delete_recent(id)?;
        let list = store.list_recent().unwrap_or_default();
        (del, list)
    };
    sync_recent_to_tray_and_ui(&app, updated);
    Ok(deleted)
}

#[tauri::command]
fn clear_recent_transcripts(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    {
        let guard = state.history_store.lock().map_err(|_| "history lock poisoned".to_string())?;
        if let Some(store) = guard.as_ref() {
            store.clear_recent()?;
        }
    }
    sync_recent_to_tray_and_ui(&app, Vec::new());
    Ok(())
}

#[tauri::command]
fn copy_recent_transcript(text: String) -> Result<(), String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| format!("clipboard open: {e}"))?;
    cb.set_text(text).map_err(|e| format!("clipboard write: {e}"))
}

#[tauri::command]
async fn paste_recent_transcript(text: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let inserter = ClipboardTextInserter::new();
        match inserter.insert_into(&text, InsertionBehavior::AutoInsert, None) {
            Ok(outcome) => Ok(outcome
                .message
                .unwrap_or_else(|| "Pasted transcript.".to_string())),
            Err(err) => Err(err.to_string()),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

fn current_epoch_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[tauri::command]
fn list_dictionary_entries(
    state: State<'_, AppState>,
    search: Option<String>,
    category: Option<String>,
) -> Result<Vec<storage::DictionaryEntry>, String> {
    let guard = state.history_store.lock().map_err(|_| "dictionary lock poisoned".to_string())?;
    let Some(store) = guard.as_ref() else {
        return Ok(Vec::new());
    };
    store.list_dictionary_entries(search.as_deref(), category.as_deref(), false)
}

#[tauri::command]
fn add_dictionary_entry(
    state: State<'_, AppState>,
    entry: storage::DictionaryEntryInput,
) -> Result<storage::DictionaryEntry, String> {
    let guard = state.history_store.lock().map_err(|_| "dictionary lock poisoned".to_string())?;
    let store = guard.as_ref().ok_or_else(|| "Local database is not available.".to_string())?;
    store.add_dictionary_entry(&entry, current_epoch_ms())
}

#[tauri::command]
fn update_dictionary_entry(
    state: State<'_, AppState>,
    id: i64,
    entry: storage::DictionaryEntryInput,
) -> Result<storage::DictionaryEntry, String> {
    let guard = state.history_store.lock().map_err(|_| "dictionary lock poisoned".to_string())?;
    let store = guard.as_ref().ok_or_else(|| "Local database is not available.".to_string())?;
    store.update_dictionary_entry(id, &entry, current_epoch_ms())
}

#[tauri::command]
fn set_dictionary_entry_enabled(
    state: State<'_, AppState>,
    id: i64,
    enabled: bool,
) -> Result<bool, String> {
    let guard = state.history_store.lock().map_err(|_| "dictionary lock poisoned".to_string())?;
    let Some(store) = guard.as_ref() else {
        return Ok(false);
    };
    store.set_dictionary_entry_enabled(id, enabled, current_epoch_ms())
}

#[tauri::command]
fn delete_dictionary_entry(state: State<'_, AppState>, id: i64) -> Result<bool, String> {
    let guard = state.history_store.lock().map_err(|_| "dictionary lock poisoned".to_string())?;
    let Some(store) = guard.as_ref() else {
        return Ok(false);
    };
    store.delete_dictionary_entry(id)
}

#[tauri::command]
fn import_dictionary_entries(
    state: State<'_, AppState>,
    entries: Vec<storage::DictionaryEntryInput>,
) -> Result<storage::DictionaryImportResult, String> {
    let guard = state.history_store.lock().map_err(|_| "dictionary lock poisoned".to_string())?;
    let store = guard.as_ref().ok_or_else(|| "Local database is not available.".to_string())?;
    Ok(store.import_dictionary_entries(&entries, current_epoch_ms()))
}

#[tauri::command]
fn export_dictionary_entries(state: State<'_, AppState>) -> Result<String, String> {
    let guard = state.history_store.lock().map_err(|_| "dictionary lock poisoned".to_string())?;
    let entries = match guard.as_ref() {
        Some(store) => store.list_dictionary_entries(None, None, false)?,
        None => Vec::new(),
    };
    let export_items: Vec<storage::DictionaryEntryInput> = entries
        .into_iter()
        .map(|e| storage::DictionaryEntryInput {
            preferred_term: e.preferred_term,
            spoken_variations: e.spoken_variations,
            category: e.category,
            notes: e.notes,
            enabled: e.enabled,
        })
        .collect();
    serde_json::to_string_pretty(&export_items).map_err(|e| format!("export failed: {e}"))
}

#[tauri::command]
fn open_logs_folder(app: tauri::AppHandle) -> Result<String, String> {
    let dir = match logging::log_dir() {
        Some(d) => d.to_path_buf(),
        None => {
            let app_data = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("Could not resolve app data directory: {e}"))?;
            logging::init_log_dir(&app_data)
        }
    };
    logging::open_folder(&dir)
}

#[tauri::command]
fn set_enhancement_preferences(
    state: State<'_, AppState>,
    enabled: bool,
    primary_provider: String,
    fallback_provider: Option<String>,
) -> Result<(), String> {
    let clean_fallback = fallback_provider.filter(|s| !s.trim().is_empty());
    if let Ok(mut e) = state.enhancement_enabled.lock() {
        *e = enabled;
    }
    if let Ok(mut p) = state.primary_enhancement_provider.lock() {
        *p = primary_provider.clone();
    }
    if let Ok(mut f) = state.fallback_enhancement_provider.lock() {
        *f = clean_fallback.clone();
    }
    state.persist_setting("enhancement_enabled", &enabled);
    state.persist_setting("primary_enhancement_provider", &primary_provider);
    state.persist_setting("fallback_enhancement_provider", &clean_fallback);
    Ok(())
}

#[cfg(target_os = "windows")]
fn ensure_single_instance_or_focus() -> Option<windows_sys::Win32::Foundation::HANDLE> {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let name = to_wide("Local\\JusYapDesktopSingleInstance");
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() {
        return None;
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // Another JusYap instance is already running (usually minimized to the tray).
        // Focus its main window instead of launching a second competing process.
        let title = to_wide("JusYap");
        let existing = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
        if !existing.is_null() {
            unsafe {
                if IsIconic(existing) != 0 {
                    ShowWindow(existing, SW_RESTORE);
                } else {
                    ShowWindow(existing, SW_SHOW);
                }
                SetForegroundWindow(existing);
            }
        }
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(handle);
        }
        std::process::exit(0);
    }
    Some(handle)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "windows")]
    let _single_instance_guard = ensure_single_instance_or_focus();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState::new())
        .setup(|app| {
            let handle = app.handle().clone();
            let state = app.state::<AppState>();

            // Open local SQLite database FIRST so saved non-secret preferences hydrate
            // before tray menus, global shortcuts, diagnostic logging, and history pruning.
            // Never silently leave `history_store` as `None`: fall back to an in-memory store
            // and notify the UI if disk SQLite cannot be opened on this machine.
            let open_res: Result<storage::HistoryStore, String> = handle
                .path()
                .app_data_dir()
                .map_err(|e| format!("Could not resolve app data directory: {e}"))
                .and_then(|app_data| {
                    let db_path = app_data.join("jusyap.sqlite3");
                    storage::HistoryStore::open_path(&db_path)
                        .map_err(|e| format!("Could not open {}: {e}", db_path.display()))
                });

            let mut storage_notice: Option<String> = None;
            let mut initial_recent: Vec<storage::RecentTranscript> = Vec::new();
            match open_res {
                Ok(store) => {
                    state.hydrate_from_store(&store);
                    let retention_days =
                        state.history_retention_days.lock().map(|d| *d).unwrap_or(30);
                    let now_ms = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis() as i64;
                    let cutoff = now_ms - (retention_days as i64) * 86_400_000;
                    if let Err(err) = store.prune_older_than(cutoff) {
                        eprintln!("[storage] History prune failed: {err}");
                    }
                    initial_recent = match store.list_recent() {
                        Ok(list) => list,
                        Err(err) => {
                            eprintln!("[storage] Initial recent load failed: {err}");
                            Vec::new()
                        }
                    };
                    if let Ok(mut guard) = state.history_store.lock() {
                        *guard = Some(store);
                    }
                }
                Err(err) => {
                    eprintln!("[storage] {err} — falling back to in-memory session store");
                    if let Ok(mem_store) = storage::HistoryStore::open_in_memory() {
                        if let Ok(mut guard) = state.history_store.lock() {
                            *guard = Some(mem_store);
                        }
                    }
                    storage_notice = Some(format!(
                        "Storage degraded (in-memory only this session): {err}"
                    ));
                }
            }

            let handles = tray::setup_tray(&handle)?;
            app.manage(handles);

            #[cfg(desktop)]
            shortcuts::init_global_shortcuts(&handle)?;

            // Initialize rotating local diagnostic log (`<app_data_dir>/logs/jusyap.log`).
            if let Ok(app_data) = handle.path().app_data_dir() {
                logging::init_log_dir(&app_data);
                let enabled = state.diagnostic_logging.lock().map(|d| *d).unwrap_or(true);
                logging::write_log(
                    enabled,
                    "app",
                    &format!(
                        "Started JusYap v{} ({}/{})",
                        env!("CARGO_PKG_VERSION"),
                        std::env::consts::OS,
                        std::env::consts::ARCH
                    ),
                );
            }

            let log_handle = handle.clone();
            state.supervisor.set_log_callback(Arc::new(move |line| {
                let enabled = log_handle
                    .try_state::<AppState>()
                    .and_then(|s| s.diagnostic_logging.lock().ok().map(|d| *d))
                    .unwrap_or(true);
                logging::write_log(enabled, "engine", line);
            }));

            sync_recent_to_tray_and_ui(&handle, initial_recent);
            if let Some(notice) = storage_notice {
                let _ = handle.emit("recent://notice", notice);
            }

            // Forward engine IPC events to frontend webviews and handle insertion requests.
            let emit_handle = handle.clone();
            state.supervisor.set_event_callback(Arc::new(move |ev| {
                let is_transform_op = ev.operation_id.as_deref().is_some_and(|op_id| {
                    emit_handle
                        .try_state::<AppState>()
                        .and_then(|s| {
                            s.transform_session
                                .lock()
                                .ok()
                                .map(|t| t.operation_id.as_deref() == Some(op_id))
                        })
                        .unwrap_or(false)
                });

                if ev.event == "recording.started" && !is_transform_op {
                    let (prefs, target_hwnd) = emit_handle
                        .try_state::<AppState>()
                        .map(|s| {
                            let p = s.widget.lock().ok().map(|w| w.clone()).unwrap_or_default();
                            let h = ev.operation_id.as_deref().and_then(|id| {
                                s.target_window_handles.lock().ok().and_then(|m| m.get(id).copied())
                            });
                            (p, h)
                        })
                        .unwrap_or_default();
                    let w_handle = emit_handle.clone();
                    // Never block the stdout IPC reader thread on Win32 window calls.
                    let _ = emit_handle.run_on_main_thread(move || {
                        widget::show_and_position_widget_for(&w_handle, &prefs, target_hwnd);
                    });
                }
                if ev.event == "transcription.completed" && is_transform_op {
                    let transcript = ev
                        .payload
                        .get("transcript")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let t_handle = emit_handle.clone();
                    std::thread::spawn(move || {
                        let _ = transform::run_transform_ai(&t_handle, transcript);
                    });
                    // Route transform events strictly to the transform window so the bottom
                    // dictation pill never pops up or gets stuck on "Refining…".
                    let _ = emit_handle.emit_to("transform", "ipc://event", ev);
                    return;
                }
                if ev.event == "engine.error" && is_transform_op {
                    let err_msg = ev
                        .payload
                        .get("message")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Transformation instruction failed")
                        .to_string();
                    if let Some(s) = emit_handle.try_state::<AppState>() {
                        if let Ok(mut guard) = s.transform_session.lock() {
                            guard.phase = transform::TransformPhase::Error;
                            guard.error = Some(err_msg);
                            transform::emit_transform_state(&emit_handle, &guard);
                        }
                    }
                    let _ = emit_handle.emit_to("transform", "ipc://event", ev);
                    return;
                }
                if matches!(
                    ev.event.as_str(),
                    "recording.stopped" | "operation.cancelled" | "engine.error"
                ) {
                    if let Some(s) = emit_handle.try_state::<AppState>() {
                        if let Ok(mut active) = s.active_operation_id.lock() {
                            if ev.operation_id.is_some() && *active == ev.operation_id {
                                *active = None;
                            }
                        }
                        if matches!(ev.event.as_str(), "operation.cancelled" | "engine.error") {
                            if let Some(op_id) = ev.operation_id.as_deref() {
                                if let Ok(mut targets) = s.target_window_handles.lock() {
                                    targets.remove(op_id);
                                }
                            }
                            if !is_transform_op {
                                let hide_delay = if ev.event == "operation.cancelled" {
                                    1050
                                } else {
                                    3700
                                };
                                widget::schedule_hide_widget(emit_handle.clone(), hide_delay);
                            }
                        }
                    }
                }
                if ev.event == "insertion.request" {
                    if let Some(text) = ev.payload.get("text").and_then(|v| v.as_str()) {
                        let text_owned = text.to_string();
                        let original_owned = ev
                            .payload
                            .get("original_text")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                        let mode_owned = ev
                            .payload
                            .get("writing_mode")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                        let op_id = ev.operation_id.clone();
                        let ins_handle = emit_handle.clone();
                        std::thread::spawn(move || {
                            handle_final_dictation_insertion(
                                ins_handle,
                                op_id,
                                text_owned,
                                original_owned,
                                mode_owned,
                            );
                        });
                    }
                }
                if is_transform_op {
                    let _ = emit_handle.emit_to("transform", "ipc://event", ev);
                } else {
                    let _ = emit_handle.emit("ipc://event", ev);
                }
            }));

            // Sync engine lifecycle state changes to both tray and frontend.
            let state_handle = handle.clone();
            state.supervisor.set_state_callback(Arc::new(move |lifecycle| {
                let tray_handle = state_handle.clone();
                let _ = state_handle.run_on_main_thread(move || {
                    if let Some(tray) = tray_handle.try_state::<TrayHandles>() {
                        tray.update_engine_state(lifecycle);
                    }
                });
                let s = state_handle.state::<AppState>();
                let status = s.supervisor.status();
                let log_enabled = s.diagnostic_logging.lock().map(|d| *d).unwrap_or(true);
                logging::write_log(
                    log_enabled,
                    "lifecycle",
                    &format!(
                        "state={:?} mode={} err={}",
                        status.state,
                        status.launch_mode,
                        status.last_error.as_deref().unwrap_or("none")
                    ),
                );
                let _ = state_handle.emit("engine://state", status);
            }));

            // Spawn Python AI engine sidecar off the UI thread so startup stays fast.
            let boot_handle = handle.clone();
            std::thread::Builder::new()
                .name("jusyap-engine-boot".to_string())
                .spawn(move || {
                    let s = boot_handle.state::<AppState>();
                    let res_dir = boot_handle.path().resource_dir().ok();
                    let launch = resolve_sidecar_launch(res_dir.as_deref());
                    if let Err(err) = s.supervisor.start(launch) {
                        eprintln!("[engine] Startup failed: {err}");
                    }
                })
                .ok();

            // Non-blocking silent check for signed updates on startup (never auto-installs).
            updater::spawn_startup_update_check(handle.clone());

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    let app = window.app_handle().clone();
                    let (minimize, log_enabled) = app
                        .try_state::<AppState>()
                        .map(|s| {
                            let min = s.minimize_to_tray.lock().ok().map(|v| *v).unwrap_or(true);
                            let log = s.diagnostic_logging.lock().ok().map(|v| *v).unwrap_or(true);
                            (min, log)
                        })
                        .unwrap_or((true, true));

                    // Always prevent raw re-entrant WM_CLOSE destruction and handle hide/exit
                    // cleanly on the next event-loop turn so WebView2 never stalls mid-handler.
                    api.prevent_close();

                    #[cfg(target_os = "windows")]
                    if let Ok(hwnd_wrap) = window.hwnd() {
                        use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
                        unsafe {
                            ShowWindow(hwnd_wrap.0 as windows_sys::Win32::Foundation::HWND, SW_HIDE);
                        }
                    }

                    logging::write_log(
                        log_enabled,
                        "window",
                        &format!("CloseRequested label=main minimize_to_tray={minimize}"),
                    );

                    if minimize {
                        let win_clone = window.clone();
                        let _ = app.run_on_main_thread(move || {
                            if let Err(err) = win_clone.hide() {
                                eprintln!("[window] hide() failed on close: {err}");
                            }
                        });
                    } else {
                        // Hidden `widget`/`transform` windows would otherwise keep the app alive.
                        let exit_app = app.clone();
                        std::thread::spawn(move || {
                            exit_app.exit(0);
                        });
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            get_settings_snapshot,
            get_engine_health,
            restart_engine,
            list_audio_devices,
            set_selected_device,
            start_recording,
            stop_recording,
            cancel_operation,
            set_shortcut_config,
            set_paste_last_shortcut,
            set_transform_shortcut,
            transform_get_state,
            transform_set_selected_text,
            transform_start_recording,
            transform_stop_recording,
            transform_submit_instruction,
            transform_replace,
            transform_cancel,
            paste_last_transcript,
            set_insertion_behavior,
            set_default_writing_mode,
            set_minimize_to_tray,
            set_transcription_preferences,
            tinyasr_status,
            tinyasr_download_pack,
            tinyasr_cancel_download,
            tinyasr_delete_pack,
            tinyasr_unload,
            list_models,
            download_model,
            cancel_model_download,
            delete_model,
            load_model,
            test_transcription_provider,
            set_provider_api_key,
            has_provider_api_key,
            delete_provider_api_key,
            set_enhancement_preferences,
            set_widget_preferences,
            get_widget_init_state,
            show_widget,
            hide_widget,
            set_widget_expanded,
            get_active_app_context,
            set_app_mappings,
            set_privacy_preferences,
            list_history,
            delete_history_entry,
            clear_history,
            list_recent_transcripts,
            delete_recent_transcript,
            clear_recent_transcripts,
            copy_recent_transcript,
            paste_recent_transcript,
            list_dictionary_entries,
            add_dictionary_entry,
            update_dictionary_entry,
            set_dictionary_entry_enabled,
            delete_dictionary_entry,
            import_dictionary_entries,
            export_dictionary_entries,
            open_logs_folder,
            updater::check_for_updates,
            updater::install_update
        ])
        .build(tauri::generate_context!())
        .expect("error while building JusYap desktop application");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            if let Some(state) = app_handle.try_state::<AppState>() {
                state.tinyasr.cancel_active();
                state.tinyasr.unload();
                state.supervisor.shutdown();
            }
        }
    });
}
