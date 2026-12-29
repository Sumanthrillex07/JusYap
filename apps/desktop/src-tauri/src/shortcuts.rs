//! Global keyboard shortcut registration supporting toggle-to-speak and hold-to-speak.

use crate::context::mapping::resolve_writing_mode;
use crate::context::native::NativeContextProvider;
use crate::context::ApplicationContextProvider;
use crate::state::{AppState, RecordingMode, ShortcutConfig};
use serde_json::Value;
use std::collections::BTreeMap;
use std::str::FromStr;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

pub fn start_recording_op(app: &AppHandle) -> Result<String, String> {
    let state = app.state::<AppState>();
    {
        let active = state
            .active_operation_id
            .lock()
            .map_err(|_| "state lock poisoned".to_string())?;
        if let Some(existing) = active.as_ref() {
            return Err(format!("Recording already active ({existing})."));
        }
    }

    let op_id = state.next_operation_id();
    let default_mode = state
        .default_writing_mode
        .lock()
        .map(|m| m.clone())
        .unwrap_or_else(|_| "smart".to_string());
    let mappings = state
        .app_mappings
        .lock()
        .map(|m| m.clone())
        .unwrap_or_default();
    let ctx = NativeContextProvider::new().current_context().ok();
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };
        let fg = unsafe { GetForegroundWindow() };
        if !fg.is_null() {
            let mut pid: u32 = 0;
            unsafe { GetWindowThreadProcessId(fg, &mut pid) };
            // Save only external app windows keyed by op_id so overlapping recordings never
            // clobber each other and JusYap itself is never treated as the paste target.
            if pid != 0 && pid != std::process::id() {
                if let Ok(mut targets) = state.target_window_handles.lock() {
                    targets.insert(op_id.clone(), fg as isize);
                }
            }
        }
    }
    let mode = resolve_writing_mode(ctx.as_ref(), &mappings, &default_mode);
    let rec_mode = state
        .shortcut
        .lock()
        .map(|c| match c.recording_mode {
            RecordingMode::Toggle => "toggle",
            RecordingMode::Hold => "hold",
        })
        .unwrap_or("toggle");
    let device_id = state.selected_device_id.lock().ok().and_then(|d| d.clone());
    let spoken_lang = state
        .spoken_language
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "auto".to_string());
    let output_lang = state
        .output_language
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "auto".to_string());
    let stt_provider = state
        .transcription_provider
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "groq_whisper".to_string());

    // Look up matching API key from OS keychain (reuse Groq/OpenAI keys seamlessly).
    let stt_api_key = match stt_provider.as_str() {
        "groq_whisper" => crate::credentials::get_api_key("groq_whisper")
            .or_else(|| crate::credentials::get_api_key("groq")),
        "openai_whisper" => crate::credentials::get_api_key("openai_whisper")
            .or_else(|| crate::credentials::get_api_key("openai")),
        _ => None,
    };

    // If user selected local faster_whisper but has a Groq/OpenAI key saved in keychain?
    // Respect explicit provider choice — we auto-select cloud when user saves a key in UI.
    let enh_enabled = state.enhancement_enabled.lock().map(|e| *e).unwrap_or(true);
    let enh_provider = state
        .primary_enhancement_provider
        .lock()
        .map(|p| p.clone())
        .unwrap_or_else(|_| "groq".to_string());
    let enh_api_key = crate::credentials::get_api_key(&enh_provider);
    let enh_fallback_provider = state
        .fallback_enhancement_provider
        .lock()
        .ok()
        .and_then(|f| f.clone())
        .filter(|s| !s.trim().is_empty());
    let enh_fallback_api_key = enh_fallback_provider
        .as_deref()
        .and_then(crate::credentials::get_api_key);

    let mut params = BTreeMap::new();
    params.insert("operation_id".to_string(), Value::String(op_id.clone()));
    params.insert("recording_mode".to_string(), Value::String(rec_mode.to_string()));
    params.insert("writing_mode".to_string(), Value::String(mode.clone()));
    params.insert("spoken_language".to_string(), Value::String(spoken_lang));
    params.insert("output_language".to_string(), Value::String(output_lang));
    params.insert("transcription_provider".to_string(), Value::String(stt_provider));
    if let Some(key) = stt_api_key {
        params.insert("transcription_api_key".to_string(), Value::String(key));
    }
    params.insert("enhancement_enabled".to_string(), Value::Bool(enh_enabled));
    params.insert("enhancement_provider".to_string(), Value::String(enh_provider));
    if let Some(key) = enh_api_key {
        params.insert("enhancement_api_key".to_string(), Value::String(key));
    }
    if let Some(fb) = enh_fallback_provider {
        params.insert("enhancement_fallback_provider".to_string(), Value::String(fb));
        if let Some(fb_key) = enh_fallback_api_key {
            params.insert("enhancement_fallback_api_key".to_string(), Value::String(fb_key));
        }
    }
    let enabled_dict = state
        .history_store
        .lock()
        .ok()
        .and_then(|g| {
            g.as_ref()
                .and_then(|store| store.list_dictionary_entries(None, None, true).ok())
        })
        .unwrap_or_default();
    if !enabled_dict.is_empty() {
        if let Ok(val) = serde_json::to_value(enabled_dict) {
            params.insert("dictionary_entries".to_string(), val);
        }
    }
    if let Some(app_ctx) = ctx {
        if let Ok(val) = serde_json::to_value(app_ctx) {
            params.insert("app_context".to_string(), val);
        }
    }
    if let Some(dev) = device_id {
        params.insert("device_id".to_string(), Value::String(dev));
    }

    if let Err(err) = state
        .supervisor
        .request("recording.start", params, Duration::from_secs(10))
    {
        if let Ok(mut targets) = state.target_window_handles.lock() {
            targets.remove(&op_id);
        }
        return Err(err.to_string());
    }

    if let Ok(mut active) = state.active_operation_id.lock() {
        *active = Some(op_id.clone());
    }
    let _ = app.emit("recording://state", serde_json::json!({ "recording": true, "operation_id": op_id }));
    Ok(op_id)
}

pub fn stop_recording_op(app: &AppHandle) -> Result<String, String> {
    let state = app.state::<AppState>();
    let op_id = {
        let mut active = state
            .active_operation_id
            .lock()
            .map_err(|_| "state lock poisoned".to_string())?;
        active.take().ok_or_else(|| "No active recording.".to_string())?
    };

    let mut params = BTreeMap::new();
    params.insert("operation_id".to_string(), Value::String(op_id.clone()));
    state
        .supervisor
        .request("recording.stop", params, Duration::from_secs(5))
        .map_err(|e| e.to_string())?;

    let _ = app.emit("recording://state", serde_json::json!({ "recording": false, "operation_id": op_id }));
    Ok(op_id)
}

pub fn paste_last_transcript_op(app: &AppHandle) -> Result<String, String> {
    let state = app.state::<AppState>();
    let cached = state
        .last_transcript
        .lock()
        .ok()
        .and_then(|v| v.clone())
        .filter(|s| !s.trim().is_empty());

    let text = match cached {
        Some(t) => Some(t),
        None => state
            .history_store
            .lock()
            .ok()
            .and_then(|g| g.as_ref().and_then(|store| store.latest_recent().ok().flatten()))
            .map(|r| r.final_text),
    };

    let Some(final_text) = text else {
        let msg = "No recent transcript yet.".to_string();
        let _ = app.emit("recent://notice", &msg);
        return Err(msg);
    };

    let inserter = crate::insertion::clipboard::ClipboardTextInserter::new();
    match inserter.insert_into(&final_text, crate::insertion::InsertionBehavior::AutoInsert, None) {
        Ok(outcome) => {
            let notice = outcome
                .message
                .clone()
                .unwrap_or_else(|| "Pasted latest transcript.".to_string());
            let _ = app.emit("recent://notice", &notice);
            let _ = app.emit(
                "insertion://result",
                serde_json::json!({
                    "ok": true,
                    "operation_id": "paste-last",
                    "strategy": outcome.strategy,
                    "message": outcome.message,
                    "text": final_text
                }),
            );
            Ok(notice)
        }
        Err(err) => {
            let msg = err.to_string();
            let _ = app.emit("recent://notice", &msg);
            Err(msg)
        }
    }
}

fn handle_shortcut_event(app: &AppHandle, shortcut: &Shortcut, event_state: ShortcutState) {
    let state = app.state::<AppState>();
    let paste_accel = state
        .paste_last_shortcut
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| crate::state::DEFAULT_PASTE_LAST_SHORTCUT.to_string());

    if let Ok(paste_sc) = Shortcut::from_str(&paste_accel) {
        if shortcut.id() == paste_sc.id() {
            if event_state == ShortcutState::Pressed {
                let app_clone = app.clone();
                std::thread::spawn(move || {
                    let _ = paste_last_transcript_op(&app_clone);
                });
            }
            return;
        }
    }

    let transform_accel = state
        .transform_shortcut
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| crate::state::DEFAULT_TRANSFORM_SHORTCUT.to_string());

    if let Ok(transform_sc) = Shortcut::from_str(&transform_accel) {
        if shortcut.id() == transform_sc.id() {
            if event_state == ShortcutState::Pressed {
                let app_clone = app.clone();
                std::thread::spawn(move || {
                    let phase = app_clone
                        .state::<AppState>()
                        .transform_session
                        .lock()
                        .map(|s| s.phase)
                        .unwrap_or(crate::transform::TransformPhase::Idle);
                    if phase == crate::transform::TransformPhase::RecordingInstruction {
                        let _ = crate::transform::stop_instruction_recording(&app_clone);
                    } else if let Err(err) = crate::transform::start_transform_op(&app_clone) {
                        let _ = app_clone.emit("recording://error", err);
                    }
                });
            }
            return;
        }
    }

    let recording_mode = state
        .shortcut
        .lock()
        .map(|c| c.recording_mode)
        .unwrap_or(RecordingMode::Toggle);

    let app_clone = app.clone();
    std::thread::spawn(move || match recording_mode {
        RecordingMode::Toggle => {
            if event_state == ShortcutState::Pressed {
                let is_active = app_clone
                    .state::<AppState>()
                    .active_operation_id
                    .lock()
                    .map(|v| v.is_some())
                    .unwrap_or(false);
                let result = if is_active {
                    stop_recording_op(&app_clone)
                } else {
                    start_recording_op(&app_clone)
                };
                if let Err(err) = result {
                    let _ = app_clone.emit("recording://error", err);
                }
            }
        }
        RecordingMode::Hold => {
            let result = match event_state {
                ShortcutState::Pressed => start_recording_op(&app_clone),
                ShortcutState::Released => stop_recording_op(&app_clone),
            };
            if let Err(err) = result {
                let _ = app_clone.emit("recording://error", err);
            }
        }
    });
}

pub fn init_global_shortcuts(app: &AppHandle) -> tauri::Result<()> {
    let default_accel = app
        .state::<AppState>()
        .shortcut
        .lock()
        .map(|c| c.accelerator.clone())
        .unwrap_or_else(|_| crate::state::DEFAULT_SHORTCUT.to_string());
    let default_paste_accel = app
        .state::<AppState>()
        .paste_last_shortcut
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| crate::state::DEFAULT_PASTE_LAST_SHORTCUT.to_string());
    let default_transform_accel = app
        .state::<AppState>()
        .transform_shortcut
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| crate::state::DEFAULT_TRANSFORM_SHORTCUT.to_string());

    app.plugin(
        tauri_plugin_global_shortcut::Builder::new()
            .with_handler(|app, shortcut, event| {
                handle_shortcut_event(app, shortcut, event.state());
            })
            .build(),
    )?;

    if let Ok(parsed) = Shortcut::from_str(&default_accel) {
        if let Err(err) = app.global_shortcut().register(parsed) {
            eprintln!("[shortcuts] Could not register default shortcut '{default_accel}': {err}");
        }
    }
    if let Ok(parsed_paste) = Shortcut::from_str(&default_paste_accel) {
        if let Err(err) = app.global_shortcut().register(parsed_paste) {
            eprintln!(
                "[shortcuts] Could not register paste-last shortcut '{default_paste_accel}': {err}"
            );
        }
    }
    if let Ok(parsed_transform) = Shortcut::from_str(&default_transform_accel) {
        if let Err(err) = app.global_shortcut().register(parsed_transform) {
            eprintln!(
                "[shortcuts] Could not register transform shortcut '{default_transform_accel}': {err}"
            );
        }
    }
    Ok(())
}

pub fn update_shortcut(app: &AppHandle, config: ShortcutConfig) -> Result<ShortcutConfig, String> {
    let new_shortcut = Shortcut::from_str(&config.accelerator)
        .map_err(|e| format!("Invalid shortcut '{}': {e}", config.accelerator))?;

    let state = app.state::<AppState>();
    let paste_accel = state
        .paste_last_shortcut
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();
    if let Ok(paste_sc) = Shortcut::from_str(&paste_accel) {
        if new_shortcut.id() == paste_sc.id() {
            return Err(format!(
                "Shortcut '{}' is already used for Paste Last Transcript.",
                config.accelerator
            ));
        }
    }
    let prev_accel = state
        .shortcut
        .lock()
        .map(|c| c.accelerator.clone())
        .unwrap_or_default();

    let gs = app.global_shortcut();
    if prev_accel != config.accelerator {
        if gs.is_registered(new_shortcut) {
            return Err(format!("Shortcut '{}' is already registered.", config.accelerator));
        }
        if let Ok(old) = Shortcut::from_str(&prev_accel) {
            let _ = gs.unregister(old);
        }
        if let Err(err) = gs.register(new_shortcut) {
            // Best-effort restore of previous shortcut on conflict/failure.
            if let Ok(old) = Shortcut::from_str(&prev_accel) {
                let _ = gs.register(old);
            }
            return Err(format!("Failed to register '{}': {err}", config.accelerator));
        }
    }

    if let Ok(mut guard) = state.shortcut.lock() {
        *guard = config.clone();
    }
    state.persist_setting("shortcut", &config);
    Ok(config)
}

pub fn update_paste_last_shortcut(app: &AppHandle, accelerator: String) -> Result<String, String> {
    let trimmed = accelerator.trim().to_string();
    let new_shortcut = Shortcut::from_str(&trimmed)
        .map_err(|e| format!("Invalid shortcut '{trimmed}': {e}"))?;

    let state = app.state::<AppState>();
    let rec_accel = state
        .shortcut
        .lock()
        .map(|c| c.accelerator.clone())
        .unwrap_or_default();
    if let Ok(rec_sc) = Shortcut::from_str(&rec_accel) {
        if new_shortcut.id() == rec_sc.id() {
            return Err(format!(
                "Shortcut '{trimmed}' is already used for dictation."
            ));
        }
    }

    let prev_accel = state
        .paste_last_shortcut
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();

    let gs = app.global_shortcut();
    if prev_accel != trimmed {
        if gs.is_registered(new_shortcut) {
            return Err(format!("Shortcut '{trimmed}' is already registered."));
        }
        if let Ok(old) = Shortcut::from_str(&prev_accel) {
            let _ = gs.unregister(old);
        }
        if let Err(err) = gs.register(new_shortcut) {
            if let Ok(old) = Shortcut::from_str(&prev_accel) {
                let _ = gs.register(old);
            }
            return Err(format!("Failed to register '{trimmed}': {err}"));
        }
    }

    if let Ok(mut guard) = state.paste_last_shortcut.lock() {
        *guard = trimmed.clone();
    }
    state.persist_setting("paste_last_shortcut", &trimmed);
    Ok(trimmed)
}

pub fn update_transform_shortcut(app: &AppHandle, accelerator: String) -> Result<String, String> {
    let trimmed = accelerator.trim().to_string();
    let new_shortcut = Shortcut::from_str(&trimmed)
        .map_err(|e| format!("Invalid shortcut '{trimmed}': {e}"))?;

    let state = app.state::<AppState>();
    let rec_accel = state
        .shortcut
        .lock()
        .map(|c| c.accelerator.clone())
        .unwrap_or_default();
    if let Ok(rec_sc) = Shortcut::from_str(&rec_accel) {
        if new_shortcut.id() == rec_sc.id() {
            return Err(format!("Shortcut '{trimmed}' is already used for dictation."));
        }
    }
    let paste_accel = state
        .paste_last_shortcut
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();
    if let Ok(paste_sc) = Shortcut::from_str(&paste_accel) {
        if new_shortcut.id() == paste_sc.id() {
            return Err(format!(
                "Shortcut '{trimmed}' is already used for Paste Last Transcript."
            ));
        }
    }

    let prev_accel = state
        .transform_shortcut
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();

    let gs = app.global_shortcut();
    if prev_accel != trimmed {
        if gs.is_registered(new_shortcut) {
            return Err(format!("Shortcut '{trimmed}' is already registered."));
        }
        if let Ok(old) = Shortcut::from_str(&prev_accel) {
            let _ = gs.unregister(old);
        }
        if let Err(err) = gs.register(new_shortcut) {
            if let Ok(old) = Shortcut::from_str(&prev_accel) {
                let _ = gs.register(old);
            }
            return Err(format!("Failed to register '{trimmed}': {err}"));
        }
    }

    if let Ok(mut guard) = state.transform_shortcut.lock() {
        *guard = trimmed.clone();
    }
    state.persist_setting("transform_shortcut", &trimmed);
    Ok(trimmed)
}
