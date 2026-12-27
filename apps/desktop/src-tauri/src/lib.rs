//! JusYap native desktop core.
//!
//! Responsibilities:
//! - Application lifecycle, windows, and system tray
//! - Global keyboard shortcuts (Phase 2)
//! - Active application detection (`context` module, Phase 6)
//! - Native text insertion & clipboard fallback (`insertion` module, Phase 6)
//! - Python AI engine sidecar supervision & stdio IPC (`ipc` module, Phase 1)

pub mod context;
pub mod insertion;
pub mod ipc;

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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![get_app_info])
        .run(tauri::generate_context!())
        .expect("error while running JusYap desktop application");
}
