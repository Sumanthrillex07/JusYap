//! Voice-Powered Text Transformation session state & window controller.
//!
//! Privacy invariants:
//! - Selected text, spoken instructions, and transformed results live strictly in memory.
//! - Nothing is ever written to SQLite `history` or `recent_transcripts`.
//! - Original text is never replaced until the user explicitly clicks Replace.

use crate::insertion::clipboard::ClipboardTextInserter;
use crate::insertion::InsertionStrategy;
use crate::state::AppState;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TransformPhase {
    Idle,
    CapturingSelection,
    SelectionCaptured,
    RecordingInstruction,
    TranscribingInstruction,
    ProcessingTransformation,
    PreviewReady,
    ReplacingSelection,
    Success,
    Error,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransformSession {
    pub phase: TransformPhase,
    pub operation_id: Option<String>,
    pub target_hwnd: Option<isize>,
    pub target_app_name: Option<String>,
    pub selected_text: String,
    pub instruction: String,
    pub transformed_text: String,
    pub message: Option<String>,
    pub error: Option<String>,
    pub can_replace: bool,
    #[serde(default)]
    pub is_deletion: bool,
}

impl Default for TransformSession {
    fn default() -> Self {
        Self {
            phase: TransformPhase::Idle,
            operation_id: None,
            target_hwnd: None,
            target_app_name: None,
            selected_text: String::new(),
            instruction: String::new(),
            transformed_text: String::new(),
            message: None,
            error: None,
            can_replace: false,
            is_deletion: false,
        }
    }
}

pub fn emit_transform_state(app: &AppHandle, session: &TransformSession) {
    let _ = app.emit("transform://state", session);
}

fn update_session<F>(app: &AppHandle, mutate: F) -> TransformSession
where
    F: FnOnce(&mut TransformSession),
{
    let state = app.state::<AppState>();
    let snapshot = {
        let mut guard = state.transform_session.lock().expect("transform mutex poisoned");
        mutate(&mut guard);
        guard.clone()
    };
    emit_transform_state(app, &snapshot);
    snapshot
}

pub fn show_transform_window(app: &AppHandle, target_hwnd: Option<isize>, focus_window: bool) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(win) = handle.get_webview_window("transform") else {
            return;
        };

        #[cfg(target_os = "windows")]
        {
            use windows_sys::Win32::Graphics::Dwm::{
                DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
                DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
            };
            use windows_sys::Win32::Graphics::Gdi::{
                GetMonitorInfoW, MonitorFromWindow, UpdateWindow, MONITORINFO,
                MONITOR_DEFAULTTONEAREST,
            };
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                GetForegroundWindow, IsWindow, SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE,
                SWP_SHOWWINDOW,
            };

            let _ = win.set_shadow(false);
            if let Ok(hwnd_wrap) = win.hwnd() {
                let hwnd = hwnd_wrap.0 as windows_sys::Win32::Foundation::HWND;
                unsafe {
                    let no_round: u32 = DWMWCP_DONOTROUND as u32;
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                        (&no_round as *const u32).cast(),
                        std::mem::size_of::<u32>() as u32,
                    );
                    let no_border: u32 = DWMWA_COLOR_NONE;
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_BORDER_COLOR as u32,
                        (&no_border as *const u32).cast(),
                        std::mem::size_of::<u32>() as u32,
                    );

                    let scale = win.scale_factor().unwrap_or(1.0);
                    let pw = (460.0 * scale).round() as i32;
                    let ph = (440.0 * scale).round() as i32;

                    let mon_target = target_hwnd
                        .map(|h| h as windows_sys::Win32::Foundation::HWND)
                        .filter(|h| !h.is_null() && IsWindow(*h) != 0)
                        .unwrap_or_else(|| GetForegroundWindow());
                    let monitor = MonitorFromWindow(mon_target, MONITOR_DEFAULTTONEAREST);
                    let mut info = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        rcMonitor: std::mem::zeroed(),
                        rcWork: std::mem::zeroed(),
                        dwFlags: 0,
                    };
                    let (px, py) = if !monitor.is_null() && GetMonitorInfoW(monitor, &mut info) != 0 {
                        let lw = info.rcWork.right - info.rcWork.left;
                        let lh = info.rcWork.bottom - info.rcWork.top;
                        (info.rcWork.left + (lw - pw) / 2, info.rcWork.top + (lh - ph) / 2)
                    } else {
                        (300, 200)
                    };

                    let flags = if focus_window {
                        SWP_SHOWWINDOW
                    } else {
                        SWP_NOACTIVATE | SWP_SHOWWINDOW
                    };
                    SetWindowPos(hwnd, HWND_TOPMOST, px, py, pw, ph, flags);
                    UpdateWindow(hwnd);
                }
                if focus_window {
                    let _ = win.set_focus();
                }
                return;
            }
        }

        let _ = target_hwnd;
        let _ = win.show();
        if focus_window {
            let _ = win.set_focus();
        }
    });
}

pub fn hide_transform_window(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(win) = handle.get_webview_window("transform") else {
            return;
        };
        #[cfg(target_os = "windows")]
        {
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                SetWindowPos, ShowWindow, HWND_NOTOPMOST, SWP_HIDEWINDOW, SWP_NOACTIVATE,
                SWP_NOMOVE, SWP_NOSIZE, SW_HIDE,
            };
            if let Ok(hwnd_wrap) = win.hwnd() {
                let hwnd = hwnd_wrap.0 as windows_sys::Win32::Foundation::HWND;
                unsafe {
                    SetWindowPos(
                        hwnd,
                        HWND_NOTOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_HIDEWINDOW,
                    );
                    ShowWindow(hwnd, SW_HIDE);
                }
            }
        }
        let _ = win.hide();
    });
}

pub fn start_transform_op(app: &AppHandle) -> Result<(), String> {
    use crate::context::native::NativeContextProvider;
    use crate::context::ApplicationContextProvider;

    let state = app.state::<AppState>();
    let already_recording = state
        .active_operation_id
        .lock()
        .map(|v| v.is_some())
        .unwrap_or(false);
    if already_recording {
        return Err("Another recording is already active.".to_string());
    }

    let mut target_hwnd: Option<isize> = None;
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };
        let fg = unsafe { GetForegroundWindow() };
        if !fg.is_null() {
            let mut pid: u32 = 0;
            unsafe { GetWindowThreadProcessId(fg, &mut pid) };
            if pid != 0 && pid != std::process::id() {
                target_hwnd = Some(fg as isize);
            }
        }
    }

    let app_name = NativeContextProvider::new()
        .current_context()
        .ok()
        .map(|c| c.app_name);

    update_session(app, |s| {
        *s = TransformSession {
            phase: TransformPhase::CapturingSelection,
            target_hwnd,
            target_app_name: app_name.clone(),
            ..TransformSession::default()
        };
    });

    match ClipboardTextInserter::capture_selection(target_hwnd) {
        Ok(Some(selected)) => {
            update_session(app, |s| {
                s.phase = TransformPhase::SelectionCaptured;
                s.selected_text = selected;
                s.can_replace = target_hwnd.is_some();
                s.error = None;
            });
            show_transform_window(app, target_hwnd, false);
            // Automatically begin recording the voice instruction right away.
            if let Err(err) = start_instruction_recording(app) {
                update_session(app, |s| {
                    s.phase = TransformPhase::SelectionCaptured;
                    s.error = Some(err);
                });
            }
            Ok(())
        }
        Ok(None) => {
            update_session(app, |s| {
                s.phase = TransformPhase::SelectionCaptured;
                s.selected_text.clear();
                s.can_replace = false;
                s.message = Some(
                    "No text selected. Paste or type the text below, then speak or type your instruction."
                        .to_string(),
                );
            });
            show_transform_window(app, target_hwnd, true);
            Ok(())
        }
        Err(err) => {
            update_session(app, |s| {
                s.phase = TransformPhase::SelectionCaptured;
                s.selected_text.clear();
                s.can_replace = false;
                s.error = Some(err.to_string());
                s.message = Some(
                    "Could not capture selection automatically. Paste or type text below."
                        .to_string(),
                );
            });
            show_transform_window(app, target_hwnd, true);
            Ok(())
        }
    }
}

pub fn start_instruction_recording(app: &AppHandle) -> Result<String, String> {
    let state = app.state::<AppState>();
    let op_id = state.next_operation_id();

    let stt_provider = state
        .transcription_provider
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "groq_whisper".to_string());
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
    let device_id = state.selected_device_id.lock().ok().and_then(|d| d.clone());
    let stt_api_key = match stt_provider.as_str() {
        "groq_whisper" => crate::credentials::get_api_key("groq_whisper")
            .or_else(|| crate::credentials::get_api_key("groq")),
        "openai_whisper" => crate::credentials::get_api_key("openai_whisper")
            .or_else(|| crate::credentials::get_api_key("openai")),
        _ => None,
    };

    let enabled_dict = state
        .history_store
        .lock()
        .ok()
        .and_then(|g| {
            g.as_ref()
                .and_then(|store| store.list_dictionary_entries(None, None, true).ok())
        })
        .unwrap_or_default();

    // Record op_id BEFORE starting capture so the `recording.started` event
    // is immediately recognized as a transform op (never triggering the bottom dictation pill).
    update_session(app, |s| {
        s.phase = TransformPhase::RecordingInstruction;
        s.operation_id = Some(op_id.clone());
        s.error = None;
        s.message = None;
    });

    if stt_provider == "tinyasr" {
        let device_name_hint = state
            .selected_device_name
            .lock()
            .ok()
            .and_then(|d| d.clone());
        if let Err(err) = crate::shortcuts::start_tinyasr_session(
            app,
            crate::tinyasr_engine::engine::TinyAsrSessionConfig {
                operation_id: op_id.clone(),
                spoken_language: spoken_lang,
                writing_mode: "standard".to_string(),
                device_name_hint,
                dictionary_entries: enabled_dict,
            },
            output_lang,
            false,
            "groq".to_string(),
            None,
            None,
            true,
        ) {
            update_session(app, |s| {
                s.phase = TransformPhase::SelectionCaptured;
                s.operation_id = None;
                s.error = Some(err.clone());
            });
            return Err(err);
        }
        if let Ok(mut active) = state.active_operation_id.lock() {
            *active = Some(op_id.clone());
        }
        return Ok(op_id);
    }

    let mut params = BTreeMap::new();
    params.insert("operation_id".to_string(), Value::String(op_id.clone()));
    params.insert("recording_mode".to_string(), Value::String("toggle".to_string()));
    params.insert("writing_mode".to_string(), Value::String("standard".to_string()));
    params.insert("purpose".to_string(), Value::String("transform_instruction".to_string()));
    params.insert("spoken_language".to_string(), Value::String(spoken_lang));
    params.insert("output_language".to_string(), Value::String(output_lang));
    params.insert("transcription_provider".to_string(), Value::String(stt_provider));
    params.insert("enhancement_enabled".to_string(), Value::Bool(false));
    if let Some(key) = stt_api_key {
        params.insert("transcription_api_key".to_string(), Value::String(key));
    }
    if let Some(dev) = device_id {
        params.insert("device_id".to_string(), Value::String(dev));
    }
    if !enabled_dict.is_empty() {
        if let Ok(val) = serde_json::to_value(enabled_dict) {
            params.insert("dictionary_entries".to_string(), val);
        }
    }

    if let Err(err) = state
        .supervisor
        .request("recording.start", params, Duration::from_secs(10))
    {
        update_session(app, |s| {
            s.phase = TransformPhase::SelectionCaptured;
            s.operation_id = None;
            s.error = Some(err.to_string());
        });
        return Err(err.to_string());
    }

    if let Ok(mut active) = state.active_operation_id.lock() {
        *active = Some(op_id.clone());
    }

    Ok(op_id)
}

pub fn stop_instruction_recording(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let op_id = state
        .transform_session
        .lock()
        .ok()
        .and_then(|s| s.operation_id.clone())
        .ok_or_else(|| "No active transformation instruction recording.".to_string())?;

    if let Ok(mut active) = state.active_operation_id.lock() {
        if active.as_deref() == Some(op_id.as_str()) {
            *active = None;
        }
    }

    if state.tinyasr.stop_recording(&op_id) {
        update_session(app, |s| {
            s.phase = TransformPhase::TranscribingInstruction;
        });
        return Ok(());
    }

    let mut params = BTreeMap::new();
    params.insert("operation_id".to_string(), Value::String(op_id));
    state
        .supervisor
        .request("recording.stop", params, Duration::from_secs(5))
        .map_err(|e| e.to_string())?;

    update_session(app, |s| {
        s.phase = TransformPhase::TranscribingInstruction;
    });
    Ok(())
}

pub fn run_transform_ai(app: &AppHandle, instruction: String) -> Result<String, String> {
    let trimmed_inst = instruction.trim().to_string();
    if trimmed_inst.is_empty() {
        let msg = "Instruction was empty. Speak or type how you want to transform the text."
            .to_string();
        update_session(app, |s| {
            s.phase = TransformPhase::SelectionCaptured;
            s.error = Some(msg.clone());
        });
        return Err(msg);
    }

    let state = app.state::<AppState>();
    let selected_text = state
        .transform_session
        .lock()
        .map(|s| s.selected_text.clone())
        .unwrap_or_default();
    if selected_text.trim().is_empty() {
        let msg = "No source text provided.".to_string();
        update_session(app, |s| {
            s.phase = TransformPhase::SelectionCaptured;
            s.error = Some(msg.clone());
        });
        return Err(msg);
    }

    let op_id = state.next_operation_id();
    let writing_mode = state
        .default_writing_mode
        .lock()
        .map(|m| m.clone())
        .unwrap_or_else(|_| "smart".to_string());
    let output_lang = state
        .output_language
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "auto".to_string());
    let provider_id = state
        .primary_enhancement_provider
        .lock()
        .map(|p| p.clone())
        .unwrap_or_else(|_| "groq".to_string());
    let api_key = crate::credentials::get_api_key(&provider_id);
    let fallback_provider = state
        .fallback_enhancement_provider
        .lock()
        .ok()
        .and_then(|f| f.clone())
        .filter(|s| !s.trim().is_empty());
    let fallback_api_key = fallback_provider
        .as_deref()
        .and_then(crate::credentials::get_api_key);
    let enabled_dict = state
        .history_store
        .lock()
        .ok()
        .and_then(|g| {
            g.as_ref()
                .and_then(|store| store.list_dictionary_entries(None, None, true).ok())
        })
        .unwrap_or_default();

    update_session(app, |s| {
        s.phase = TransformPhase::ProcessingTransformation;
        s.operation_id = Some(op_id.clone());
        s.instruction = trimmed_inst.clone();
        s.is_deletion = false;
        s.error = None;
        s.message = None;
    });

    let mut params = BTreeMap::new();
    params.insert("operation_id".to_string(), Value::String(op_id));
    params.insert("selected_text".to_string(), Value::String(selected_text));
    params.insert("instruction".to_string(), Value::String(trimmed_inst));
    params.insert("provider_id".to_string(), Value::String(provider_id));
    params.insert("writing_mode".to_string(), Value::String(writing_mode));
    params.insert("output_language".to_string(), Value::String(output_lang));
    if let Some(key) = api_key {
        params.insert("api_key".to_string(), Value::String(key));
    }
    if let Some(fb) = fallback_provider {
        params.insert("fallback_provider_id".to_string(), Value::String(fb));
        if let Some(fb_key) = fallback_api_key {
            params.insert("fallback_api_key".to_string(), Value::String(fb_key));
        }
    }
    if !enabled_dict.is_empty() {
        if let Ok(val) = serde_json::to_value(enabled_dict) {
            params.insert("dictionary_entries".to_string(), val);
        }
    }

    match state
        .supervisor
        .request("transform.run", params, Duration::from_secs(35))
    {
        Ok(res) => {
            let is_deletion = res
                .get("is_deletion")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let transformed = res
                .get("transformed_text")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if !is_deletion && transformed.trim().is_empty() {
                let err = "AI returned an empty transformation.".to_string();
                update_session(app, |s| {
                    s.phase = TransformPhase::Error;
                    s.is_deletion = false;
                    s.error = Some(err.clone());
                });
                return Err(err);
            }
            update_session(app, |s| {
                s.phase = TransformPhase::PreviewReady;
                s.transformed_text = if is_deletion {
                    String::new()
                } else {
                    transformed.clone()
                };
                s.is_deletion = is_deletion;
                s.error = None;
                s.message = None;
            });
            show_transform_window(app, None, true);
            Ok(transformed)
        }
        Err(err) => {
            let msg = err.to_string();
            update_session(app, |s| {
                s.phase = TransformPhase::Error;
                s.is_deletion = false;
                s.error = Some(msg.clone());
            });
            Err(msg)
        }
    }
}

pub fn replace_selection(app: &AppHandle) -> Result<String, String> {
    let state = app.state::<AppState>();
    let (target_hwnd, transformed, is_deletion) = {
        let guard = state.transform_session.lock().expect("transform mutex poisoned");
        (
            guard.target_hwnd,
            guard.transformed_text.clone(),
            guard.is_deletion,
        )
    };
    if !is_deletion && transformed.trim().is_empty() {
        return Err("No transformed text available to replace.".to_string());
    }

    update_session(app, |s| {
        s.phase = TransformPhase::ReplacingSelection;
    });

    if is_deletion {
        let Some(hwnd) = target_hwnd else {
            let msg = "No original target window — delete the selection manually.".to_string();
            update_session(app, |s| {
                s.phase = TransformPhase::PreviewReady;
                s.message = Some(msg.clone());
            });
            return Err(msg);
        };

        hide_transform_window(app);
        return match ClipboardTextInserter::delete_selection_in(hwnd) {
            Ok(outcome) => {
                let not_sent = outcome.strategy == InsertionStrategy::ClipboardOnly;
                let msg = outcome
                    .message
                    .unwrap_or_else(|| "Deleted selection.".to_string());
                if not_sent {
                    update_session(app, |s| {
                        s.phase = TransformPhase::PreviewReady;
                        s.message = Some(msg.clone());
                    });
                    show_transform_window(app, Some(hwnd), true);
                } else {
                    update_session(app, |s| {
                        *s = TransformSession::default();
                    });
                }
                Ok(msg)
            }
            Err(err) => {
                let msg = err.to_string();
                update_session(app, |s| {
                    s.phase = TransformPhase::PreviewReady;
                    s.error = Some(msg.clone());
                });
                show_transform_window(app, Some(hwnd), true);
                Err(msg)
            }
        };
    }

    let Some(hwnd) = target_hwnd else {
        let mut cb = arboard::Clipboard::new().map_err(|e| format!("clipboard open: {e}"))?;
        cb.set_text(transformed.clone())
            .map_err(|e| format!("clipboard write: {e}"))?;
        let msg = "No original target window — copied result, press Ctrl+V.".to_string();
        update_session(app, |s| {
            s.phase = TransformPhase::Success;
            s.message = Some(msg.clone());
        });
        return Ok(msg);
    };

    hide_transform_window(app);
    match ClipboardTextInserter::replace_selection_in(hwnd, &transformed) {
        Ok(outcome) => {
            let is_copy_only = outcome.strategy == InsertionStrategy::ClipboardOnly;
            let msg = outcome
                .message
                .unwrap_or_else(|| "Replaced selection.".to_string());
            if is_copy_only {
                update_session(app, |s| {
                    s.phase = TransformPhase::PreviewReady;
                    s.message = Some(msg.clone());
                });
                show_transform_window(app, Some(hwnd), true);
            } else {
                update_session(app, |s| {
                    *s = TransformSession::default();
                });
            }
            Ok(msg)
        }
        Err(err) => {
            let msg = err.to_string();
            update_session(app, |s| {
                s.phase = TransformPhase::PreviewReady;
                s.error = Some(msg.clone());
            });
            show_transform_window(app, Some(hwnd), true);
            Err(msg)
        }
    }
}

pub fn cancel_transform(app: &AppHandle) {
    let state = app.state::<AppState>();
    let op_id = state
        .transform_session
        .lock()
        .ok()
        .and_then(|s| s.operation_id.clone());
    if let Some(id) = op_id {
        if !state.tinyasr.cancel_recording(&id) {
            let _ = state.supervisor.cancel_operation(&id);
        }
        if let Ok(mut active) = state.active_operation_id.lock() {
            if active.as_deref() == Some(id.as_str()) {
                *active = None;
            }
        }
    }
    update_session(app, |s| {
        *s = TransformSession::default();
    });
    hide_transform_window(app);
}
