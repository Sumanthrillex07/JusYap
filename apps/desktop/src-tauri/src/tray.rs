//! Functional system tray for JusYap.

use crate::ipc::supervisor::{resolve_sidecar_launch, EngineLifecycleState};
use crate::state::AppState;
use crate::storage::RecentTranscript;
use std::sync::Mutex;
use tauri::menu::{
    CheckMenuItemBuilder, MenuBuilder, MenuItem, MenuItemBuilder, Submenu, SubmenuBuilder,
};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

pub struct TrayHandles {
    status_item: Mutex<MenuItem<Wry>>,
    mode_items: Mutex<Vec<(String, tauri::menu::CheckMenuItem<Wry>)>>,
    recent_submenu: Mutex<Submenu<Wry>>,
    recent_entries: Mutex<Vec<RecentTranscript>>,
}

fn truncate_label(text: &str, max_chars: usize) -> String {
    let single_line = text.replace(['\r', '\n'], " ");
    let trimmed = single_line.trim();
    if trimmed.chars().count() <= max_chars {
        trimmed.to_string()
    } else {
        let mut out: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

impl TrayHandles {
    pub fn update_engine_state(&self, state: EngineLifecycleState) {
        let label = match state {
            EngineLifecycleState::Stopped => "Engine: Stopped",
            EngineLifecycleState::Starting => "Engine: Starting…",
            EngineLifecycleState::Ready => "Engine: Ready",
            EngineLifecycleState::Crashed => "Engine: Crashed (Restart to recover)",
            EngineLifecycleState::ShuttingDown => "Engine: Shutting down…",
        };
        if let Ok(item) = self.status_item.lock() {
            let _ = item.set_text(label);
        }
    }

    pub fn update_writing_mode(&self, active_mode: &str) {
        if let Ok(items) = self.mode_items.lock() {
            for (mode, item) in items.iter() {
                let _ = item.set_checked(mode == active_mode);
            }
        }
    }

    pub fn update_recent_transcripts(&self, app: &AppHandle, entries: &[RecentTranscript]) {
        if let Ok(mut cache) = self.recent_entries.lock() {
            *cache = entries.to_vec();
        }
        let Ok(submenu) = self.recent_submenu.lock() else {
            return;
        };
        if let Ok(existing) = submenu.items() {
            for item in existing {
                let _ = submenu.remove(&item);
            }
        }
        if entries.is_empty() {
            if let Ok(empty) = MenuItemBuilder::with_id("recent_empty", "No recent transcripts yet")
                .enabled(false)
                .build(app)
            {
                let _ = submenu.append(&empty);
            }
            return;
        }
        for entry in entries.iter().take(5) {
            let label = truncate_label(&entry.final_text, 44);
            if let Ok(item) =
                MenuItemBuilder::with_id(format!("recent_copy:{}", entry.id), label).build(app)
            {
                let _ = submenu.append(&item);
            }
        }
    }
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        #[cfg(target_os = "windows")]
        if let Ok(hwnd_wrap) = window.hwnd() {
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
            };
            let hwnd = hwnd_wrap.0 as windows_sys::Win32::Foundation::HWND;
            unsafe {
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                } else {
                    ShowWindow(hwnd, SW_SHOW);
                }
                SetForegroundWindow(hwnd);
            }
        }
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<TrayHandles> {
    let status_item = MenuItemBuilder::with_id("status", "Engine: Starting…")
        .enabled(false)
        .build(app)?;

    let open_item = MenuItemBuilder::with_id("open_settings", "Open Settings").build(app)?;
    let start_rec_item = MenuItemBuilder::with_id("start_recording", "Start Recording").build(app)?;
    let stop_rec_item = MenuItemBuilder::with_id("stop_recording", "Stop Recording").build(app)?;
    let paste_last_item =
        MenuItemBuilder::with_id("paste_last", "Paste Last Transcript (Ctrl+Alt+V)").build(app)?;
    let restart_item = MenuItemBuilder::with_id("restart_engine", "Restart Engine").build(app)?;
    let quit_item = MenuItemBuilder::with_id("quit", "Quit JusYap").build(app)?;

    let empty_recent = MenuItemBuilder::with_id("recent_empty", "No recent transcripts yet")
        .enabled(false)
        .build(app)?;
    let recent_submenu = SubmenuBuilder::new(app, "Recent Transcripts")
        .item(&empty_recent)
        .build()?;

    let mode_defs = [
        ("standard", "Standard"),
        ("smart", "Smart"),
        ("professional", "Professional"),
        ("developer", "Developer"),
        ("casual", "Casual"),
    ];

    let active_mode = app
        .try_state::<AppState>()
        .and_then(|s| s.default_writing_mode.lock().ok().map(|m| m.clone()))
        .unwrap_or_else(|| "smart".to_string());
    let mut mode_submenu_builder = SubmenuBuilder::new(app, "Writing Mode");
    let mut mode_items = Vec::new();
    for (id, label) in mode_defs {
        let item = CheckMenuItemBuilder::with_id(format!("mode:{id}"), label)
            .checked(id == active_mode)
            .build(app)?;
        mode_submenu_builder = mode_submenu_builder.item(&item);
        mode_items.push((id.to_string(), item));
    }
    let mode_submenu = mode_submenu_builder.build()?;

    let menu = MenuBuilder::new(app)
        .item(&status_item)
        .separator()
        .item(&open_item)
        .item(&start_rec_item)
        .item(&stop_rec_item)
        .item(&paste_last_item)
        .item(&recent_submenu)
        .item(&mode_submenu)
        .separator()
        .item(&restart_item)
        .item(&quit_item)
        .build()?;

    let mut builder = TrayIconBuilder::with_id("jusyap-tray")
        .tooltip("JusYap — Speak naturally. Write effortlessly.")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            if id == "open_settings" {
                show_main_window(app);
            } else if id == "start_recording" {
                let app_clone = app.clone();
                std::thread::spawn(move || {
                    if let Err(err) = crate::shortcuts::start_recording_op(&app_clone) {
                        let _ = app_clone.emit("recording://error", err);
                    }
                });
            } else if id == "stop_recording" {
                let app_clone = app.clone();
                std::thread::spawn(move || {
                    if let Err(err) = crate::shortcuts::stop_recording_op(&app_clone) {
                        let _ = app_clone.emit("recording://error", err);
                    }
                });
            } else if id == "paste_last" {
                let app_clone = app.clone();
                std::thread::spawn(move || {
                    let _ = crate::shortcuts::paste_last_transcript_op(&app_clone);
                });
            } else if let Some(id_str) = id.strip_prefix("recent_copy:") {
                if let Ok(entry_id) = id_str.parse::<i64>() {
                    let text_opt = app.try_state::<TrayHandles>().and_then(|handles| {
                        handles.recent_entries.lock().ok().and_then(|list| {
                            list.iter()
                                .find(|e| e.id == entry_id)
                                .map(|e| e.final_text.clone())
                        })
                    });
                    if let Some(text) = text_opt {
                        std::thread::spawn(move || {
                            if let Ok(mut cb) = arboard::Clipboard::new() {
                                let _ = cb.set_text(text);
                            }
                        });
                    }
                }
            } else if id == "restart_engine" {
                let app_clone = app.clone();
                std::thread::spawn(move || {
                    let state = app_clone.state::<AppState>();
                    let res_dir = app_clone.path().resource_dir().ok();
                    let launch = resolve_sidecar_launch(res_dir.as_deref());
                    let _ = state.supervisor.restart(launch);
                    let _ = app_clone.emit("engine://state", state.supervisor.status());
                });
            } else if id == "quit" {
                let log_enabled = app
                    .try_state::<AppState>()
                    .and_then(|s| s.diagnostic_logging.lock().ok().map(|v| *v))
                    .unwrap_or(true);
                crate::logging::write_log(log_enabled, "app", "Quit requested from system tray");
                if let Some(win) = app.get_webview_window("main") {
                    #[cfg(target_os = "windows")]
                    if let Ok(hwnd_wrap) = win.hwnd() {
                        use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
                        unsafe {
                            ShowWindow(hwnd_wrap.0 as windows_sys::Win32::Foundation::HWND, SW_HIDE);
                        }
                    }
                    let _ = win.hide();
                }
                let exit_app = app.clone();
                std::thread::spawn(move || {
                    exit_app.exit(0);
                });
            } else if let Some(mode) = id.strip_prefix("mode:") {
                let state = app.state::<AppState>();
                if crate::state::is_valid_writing_mode(mode) {
                    if let Ok(mut guard) = state.default_writing_mode.lock() {
                        *guard = mode.to_string();
                    }
                    state.persist_setting("default_writing_mode", &mode);
                    if let Some(handles) = app.try_state::<TrayHandles>() {
                        handles.update_writing_mode(mode);
                    }
                    let _ = app.emit("settings://writing-mode", mode);
                }
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;

    Ok(TrayHandles {
        status_item: Mutex::new(status_item),
        mode_items: Mutex::new(mode_items),
        recent_submenu: Mutex::new(recent_submenu),
        recent_entries: Mutex::new(Vec::new()),
    })
}
