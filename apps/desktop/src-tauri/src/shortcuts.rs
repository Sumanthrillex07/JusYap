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

    if stt_provider == "tinyasr" {
        let enabled_dict = state
            .history_store
            .lock()
            .ok()
            .and_then(|g| {
                g.as_ref()
                    .and_then(|store| store.list_dictionary_entries(None, None, true).ok())
            })
            .unwrap_or_default();
        let enh_enabled = state.enhancement_enabled.lock().map(|e| *e).unwrap_or(true);
        let enh_provider = state
            .primary_enhancement_provider
            .lock()
            .map(|p| p.clone())
            .unwrap_or_else(|_| "groq".to_string());
        let enh_fallback_provider = state
            .fallback_enhancement_provider
            .lock()
            .ok()
            .and_then(|f| f.clone())
            .filter(|s| !s.trim().is_empty());
        let app_name = ctx.as_ref().map(|c| c.app_name.clone());

        let device_name_hint = state
            .selected_device_name
            .lock()
            .ok()
            .and_then(|d| d.clone());

        if let Err(err) = start_tinyasr_session(
            app,
            crate::tinyasr_engine::engine::TinyAsrSessionConfig {
                operation_id: op_id.clone(),
                spoken_language: spoken_lang,
                writing_mode: mode.clone(),
                device_name_hint,
                dictionary_entries: enabled_dict,
            },
            output_lang,
            enh_enabled,
            enh_provider,
            enh_fallback_provider,
            app_name,
            false,
        ) {
            if let Ok(mut targets) = state.target_window_handles.lock() {
                targets.remove(&op_id);
            }
            return Err(err);
        }

        if let Ok(mut active) = state.active_operation_id.lock() {
            *active = Some(op_id.clone());
        }
        let _ = app.emit("recording://state", serde_json::json!({ "recording": true, "operation_id": op_id }));
        return Ok(op_id);
    }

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

pub fn start_tinyasr_session(
    app: &AppHandle,
    cfg: crate::tinyasr_engine::engine::TinyAsrSessionConfig,
    output_lang: String,
    enh_enabled: bool,
    enh_provider: String,
    enh_fallback_provider: Option<String>,
    app_name: Option<String>,
    is_transform_op: bool,
) -> Result<(), String> {
    use crate::tinyasr_engine::apply_dictionary_rust;
    use crate::tinyasr_engine::engine::{to_ipc_event_json, TinyAsrEvent};

    let state = app.state::<AppState>();
    let tinyasr = std::sync::Arc::clone(&state.tinyasr);
    let handle = app.clone();
    let dict_entries = cfg.dictionary_entries.clone();
    let writing_mode = cfg.writing_mode.clone();

    tinyasr.start_recording(cfg, move |ev| {
        let emit_ev = |name: &str, op_id: &str, payload: Value| {
            let msg = to_ipc_event_json(name, op_id, payload);
            if is_transform_op {
                let _ = handle.emit_to("transform", "ipc://event", msg);
            } else {
                let _ = handle.emit("ipc://event", msg);
            }
        };

        match ev {
            TinyAsrEvent::RecordingStarted { op_id, writing_mode: wm } => {
                if !is_transform_op {
                    let (prefs, target_hwnd) = handle
                        .try_state::<AppState>()
                        .map(|s| {
                            let p = s.widget.lock().ok().map(|w| w.clone()).unwrap_or_default();
                            let h = s.target_window_handles.lock().ok().and_then(|m| m.get(&op_id).copied());
                            (p, h)
                        })
                        .unwrap_or_default();
                    let w_handle = handle.clone();
                    let _ = handle.run_on_main_thread(move || {
                        crate::widget::show_and_position_widget_for(&w_handle, &prefs, target_hwnd);
                    });
                }
                emit_ev(
                    "recording.started",
                    &op_id,
                    serde_json::json!({
                        "operation_id": op_id,
                        "sample_rate_hz": 16000,
                        "writing_mode": wm
                    }),
                );
            }
            TinyAsrEvent::AudioLevel { op_id, rms, peak, elapsed_ms, is_speech } => {
                emit_ev(
                    "audio.level",
                    &op_id,
                    serde_json::json!({
                        "operation_id": op_id,
                        "rms": rms,
                        "peak": peak,
                        "elapsed_ms": elapsed_ms,
                        "is_speech": is_speech
                    }),
                );
            }
            TinyAsrEvent::LivePartial { op_id, partial_text } => {
                emit_ev(
                    "transcription.progress",
                    &op_id,
                    serde_json::json!({
                        "operation_id": op_id,
                        "chunk_index": 0,
                        "total_chunks": 1,
                        "percent": 50.0,
                        "partial_text": partial_text,
                        "is_live": true
                    }),
                );
            }
            TinyAsrEvent::RecordingWarning { op_id, code, message } => {
                emit_ev(
                    "recording.warning",
                    &op_id,
                    serde_json::json!({
                        "operation_id": op_id,
                        "code": code,
                        "message": message
                    }),
                );
            }
            TinyAsrEvent::RecordingStopped { op_id, bytes_captured } => {
                if let Some(s) = handle.try_state::<AppState>() {
                    if let Ok(mut active) = s.active_operation_id.lock() {
                        if active.as_deref() == Some(op_id.as_str()) {
                            *active = None;
                        }
                    }
                }
                emit_ev(
                    "recording.stopped",
                    &op_id,
                    serde_json::json!({
                        "operation_id": op_id,
                        "bytes_captured": bytes_captured
                    }),
                );
            }
            TinyAsrEvent::Cancelled { op_id } => {
                if let Some(s) = handle.try_state::<AppState>() {
                    if let Ok(mut active) = s.active_operation_id.lock() {
                        if active.as_deref() == Some(op_id.as_str()) {
                            *active = None;
                        }
                    }
                    if let Ok(mut targets) = s.target_window_handles.lock() {
                        targets.remove(&op_id);
                    }
                }
                emit_ev(
                    "operation.cancelled",
                    &op_id,
                    serde_json::json!({
                        "operation_id": op_id,
                        "was_active": true,
                        "reason": "user_cancelled"
                    }),
                );
                if !is_transform_op {
                    crate::widget::schedule_hide_widget(handle.clone(), 1050);
                }
            }
            TinyAsrEvent::Error { op_id, code, message } => {
                if let Some(s) = handle.try_state::<AppState>() {
                    if let Ok(mut active) = s.active_operation_id.lock() {
                        if active.as_deref() == Some(op_id.as_str()) {
                            *active = None;
                        }
                    }
                    if let Ok(mut targets) = s.target_window_handles.lock() {
                        targets.remove(&op_id);
                    }
                }
                if is_transform_op {
                    if let Some(s) = handle.try_state::<AppState>() {
                        if let Ok(mut guard) = s.transform_session.lock() {
                            guard.phase = crate::transform::TransformPhase::Error;
                            guard.error = Some(message.clone());
                            crate::transform::emit_transform_state(&handle, &guard);
                        }
                    }
                }
                emit_ev(
                    "engine.error",
                    &op_id,
                    serde_json::json!({
                        "code": code,
                        "message": message,
                        "recoverable": true
                    }),
                );
                if !is_transform_op {
                    crate::widget::schedule_hide_widget(handle.clone(), 3700);
                }
            }
            TinyAsrEvent::Completed {
                op_id,
                transcript,
                detected_language,
                duration_ms,
                model_id,
            } => {
                // Always clear active slot even if Phase 1 stopped before RecordingStopped fired.
                if let Some(s) = handle.try_state::<AppState>() {
                    if let Ok(mut active) = s.active_operation_id.lock() {
                        if active.as_deref() == Some(op_id.as_str()) {
                            *active = None;
                        }
                    }
                }
                // Stage 2 (Post-STT): pure Rust boundary-safe dictionary pass (works fully offline).
                let cleaned = apply_dictionary_rust(&transcript, &dict_entries, &writing_mode);
                emit_ev(
                    "transcription.completed",
                    &op_id,
                    serde_json::json!({
                        "operation_id": op_id,
                        "transcript": cleaned,
                        "detected_language": detected_language,
                        "provider_id": "tinyasr",
                        "model_id": model_id,
                        "duration_ms": duration_ms
                    }),
                );
                let trimmed = cleaned.trim().to_string();
                if trimmed.is_empty() {
                    if is_transform_op {
                        let t_handle = handle.clone();
                        std::thread::spawn(move || {
                            let _ = crate::transform::run_transform_ai(&t_handle, String::new());
                        });
                    } else if let Some(s) = handle.try_state::<AppState>() {
                        if let Ok(mut targets) = s.target_window_handles.lock() {
                            targets.remove(&op_id);
                        }
                    }
                    return;
                }
                if is_transform_op {
                    let t_handle = handle.clone();
                    std::thread::spawn(move || {
                        let _ = crate::transform::run_transform_ai(&t_handle, trimmed);
                    });
                    return;
                }

                // Stage 3 (Optional LLM enhancement via existing Python sidecar; never silent fallback).
                let ins_handle = handle.clone();
                let dict_for_enh = dict_entries.clone();
                let wm_for_enh = writing_mode.clone();
                let out_lang = output_lang.clone();
                let enh_prov = enh_provider.clone();
                let enh_fb = enh_fallback_provider.clone();
                let app_n = app_name.clone();
                std::thread::spawn(move || {
                    let mut final_text = trimmed.clone();
                    let enh_key = crate::credentials::get_api_key(&enh_prov);
                    if enh_enabled && (enh_prov == "ollama" || enh_key.is_some()) {
                        let mut params = BTreeMap::new();
                        params.insert("operation_id".to_string(), Value::String(op_id.clone()));
                        params.insert("transcript".to_string(), Value::String(trimmed.clone()));
                        params.insert("provider_id".to_string(), Value::String(enh_prov.clone()));
                        params.insert("writing_mode".to_string(), Value::String(wm_for_enh.clone()));
                        params.insert("output_language".to_string(), Value::String(out_lang));
                        if let Some(k) = enh_key {
                            params.insert("api_key".to_string(), Value::String(k));
                        }
                        if let Some(fb) = enh_fb {
                            params.insert("fallback_provider_id".to_string(), Value::String(fb.clone()));
                            if let Some(fb_k) = crate::credentials::get_api_key(&fb) {
                                params.insert("fallback_api_key".to_string(), Value::String(fb_k));
                            }
                        }
                        if let Some(an) = app_n {
                            params.insert("app_name".to_string(), Value::String(an));
                        }
                        if !dict_for_enh.is_empty() {
                            if let Ok(val) = serde_json::to_value(&dict_for_enh) {
                                params.insert("dictionary_entries".to_string(), val);
                            }
                        }
                        let _ = ins_handle.emit(
                            "ipc://event",
                            to_ipc_event_json(
                                "enhancement.started",
                                &op_id,
                                serde_json::json!({
                                    "operation_id": op_id,
                                    "provider_id": enh_prov,
                                    "model_id": "recommended",
                                    "writing_mode": wm_for_enh
                                }),
                            ),
                        );
                        if let Some(s) = ins_handle.try_state::<AppState>() {
                            if let Ok(res) = s.supervisor.request(
                                "enhancement.enhance",
                                params,
                                Duration::from_secs(30),
                            ) {
                                if let Some(enhanced) = res.get("enhanced_text").and_then(|v| v.as_str()) {
                                    if !enhanced.trim().is_empty() {
                                        final_text = apply_dictionary_rust(
                                            enhanced,
                                            &dict_for_enh,
                                            &wm_for_enh,
                                        );
                                    }
                                }
                            }
                        }
                    }

                    let _ = ins_handle.emit(
                        "ipc://event",
                        to_ipc_event_json(
                            "insertion.request",
                            &op_id,
                            serde_json::json!({
                                "operation_id": op_id,
                                "text": final_text,
                                "original_text": trimmed,
                                "writing_mode": wm_for_enh,
                                "preserve_original": true
                            }),
                        ),
                    );
                    crate::handle_final_dictation_insertion(
                        ins_handle,
                        Some(op_id),
                        final_text,
                        Some(trimmed),
                        Some(wm_for_enh),
                    );
                });
            }
        }
    })
}

pub fn stop_recording_op(app: &AppHandle) -> Result<String, String> {
    let state = app.state::<AppState>();
    let op_id = {
        let mut active = state
            .active_operation_id
            .lock()
            .map_err(|_| "state lock poisoned".to_string())?;
        active.take()
    };

    let Some(op_id) = op_id else {
        if state.tinyasr.stop_active() {
            let _ = app.emit("recording://state", serde_json::json!({ "recording": false }));
            return Ok("tinyasr-active".to_string());
        }
        return Err("No active recording.".to_string());
    };

    if state.tinyasr.stop_recording(&op_id) || state.tinyasr.stop_active() {
        let _ = app.emit("recording://state", serde_json::json!({ "recording": false, "operation_id": op_id }));
        return Ok(op_id);
    }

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
