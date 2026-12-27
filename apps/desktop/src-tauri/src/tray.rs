//! Functional system tray for JusYap (Phase 1).

use crate::ipc::supervisor::{resolve_sidecar_launch, EngineLifecycleState};
use crate::state::AppState;
use std::sync::Mutex;
use tauri::menu::{CheckMenuItemBuilder, MenuBuilder, MenuItem, MenuItemBuilder, SubmenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

pub struct TrayHandles {
    status_item: Mutex<MenuItem<Wry>>,
    mode_items: Mutex<Vec<(String, tauri::menu::CheckMenuItem<Wry>)>>,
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
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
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
    let restart_item = MenuItemBuilder::with_id("restart_engine", "Restart Engine").build(app)?;
    let quit_item = MenuItemBuilder::with_id("quit", "Quit JusYap").build(app)?;

    let mode_defs = [
        ("standard", "Standard"),
        ("smart", "Smart"),
        ("professional", "Professional"),
        ("developer", "Developer"),
        ("casual", "Casual"),
    ];

    let mut mode_submenu_builder = SubmenuBuilder::new(app, "Writing Mode");
    let mut mode_items = Vec::new();
    for (id, label) in mode_defs {
        let item = CheckMenuItemBuilder::with_id(format!("mode:{id}"), label)
            .checked(id == "smart")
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
                let state = app.state::<AppState>();
                state.supervisor.shutdown();
                app.exit(0);
            } else if let Some(mode) = id.strip_prefix("mode:") {
                let state = app.state::<AppState>();
                if crate::state::is_valid_writing_mode(mode) {
                    if let Ok(mut guard) = state.default_writing_mode.lock() {
                        *guard = mode.to_string();
                    }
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
    })
}
