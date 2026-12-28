//! Signed in-app auto-updater powered by `tauri-plugin-updater`.
//!
//! Security & safety invariants:
//! - Every downloaded update is cryptographically verified against the public key in
//!   `tauri.conf.json` before JusYap exits or runs the installer.
//! - Background startup checks never interrupt dictation and never auto-install.
//! - The Python AI engine sidecar is shut down cleanly only *after* download and signature
//!   verification succeed, so locked files never cause half-installed updates.

use crate::state::AppState;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::UpdaterExt;

pub const STABLE_ENDPOINT: &str =
    "https://github.com/Sumanthrillex07/JusYap/releases/latest/download/latest.json";
pub const BETA_ENDPOINT: &str =
    "https://github.com/Sumanthrillex07/JusYap/releases/download/beta/latest.json";

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub available: bool,
    pub current_version: String,
    pub version: Option<String>,
    pub body: Option<String>,
    pub date: Option<String>,
    pub channel: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
    pub percent: u8,
}

pub fn normalize_channel(raw: &str) -> &'static str {
    if raw.eq_ignore_ascii_case("beta") {
        "beta"
    } else {
        "stable"
    }
}

pub fn endpoint_for_channel(channel: &str) -> &'static str {
    if normalize_channel(channel) == "beta" {
        BETA_ENDPOINT
    } else {
        STABLE_ENDPOINT
    }
}

#[tauri::command]
pub async fn check_for_updates(
    app: AppHandle,
    channel: Option<String>,
) -> Result<UpdateInfo, String> {
    let ch = normalize_channel(channel.as_deref().unwrap_or("stable"));
    let endpoint = endpoint_for_channel(ch)
        .parse()
        .map_err(|e| format!("Invalid updater endpoint: {e}"))?;
    let current_version = app.package_info().version.to_string();

    let updater = app
        .updater_builder()
        .endpoints(vec![endpoint])
        .map_err(|e| format!("Could not configure updater endpoint: {e}"))?
        .build()
        .map_err(|e| format!("Could not initialize updater: {e}"))?;

    match updater.check().await {
        Ok(Some(update)) => {
            let info = UpdateInfo {
                available: true,
                current_version,
                version: Some(update.version.clone()),
                body: update.body.clone(),
                date: update.date.map(|d| d.to_string()),
                channel: ch.to_string(),
            };
            let _ = app.emit("updater://available", &info);
            Ok(info)
        }
        Ok(None) => Ok(UpdateInfo {
            available: false,
            current_version,
            version: None,
            body: None,
            date: None,
            channel: ch.to_string(),
        }),
        Err(err) => {
            let msg = err.to_string();
            // Friendly message when a release exists without signed `latest.json` yet.
            if msg.contains("404") || msg.to_lowercase().contains("not found") {
                return Err(format!(
                    "No signed update feed is published for the {ch} channel yet."
                ));
            }
            Err(format!("Update check failed: {msg}"))
        }
    }
}

#[tauri::command]
pub async fn install_update(app: AppHandle, channel: Option<String>) -> Result<(), String> {
    let ch = normalize_channel(channel.as_deref().unwrap_or("stable"));
    let endpoint = endpoint_for_channel(ch)
        .parse()
        .map_err(|e| format!("Invalid updater endpoint: {e}"))?;

    let updater = app
        .updater_builder()
        .endpoints(vec![endpoint])
        .map_err(|e| format!("Could not configure updater endpoint: {e}"))?
        .build()
        .map_err(|e| format!("Could not initialize updater: {e}"))?;

    let Some(update) = updater
        .check()
        .await
        .map_err(|e| format!("Update check failed: {e}"))?
    else {
        return Err("You are already on the latest version.".to_string());
    };

    let progress_app = app.clone();
    let mut downloaded_total: u64 = 0;

    // `download()` verifies the Ed25519 signature before returning the installer bytes.
    let bytes = update
        .download(
            move |chunk_len, content_len| {
                downloaded_total = downloaded_total.saturating_add(chunk_len as u64);
                let percent = content_len
                    .filter(|&t| t > 0)
                    .map(|total| ((downloaded_total.saturating_mul(100)) / total).min(100) as u8)
                    .unwrap_or(0);
                let _ = progress_app.emit(
                    "updater://progress",
                    UpdateProgress {
                        downloaded: downloaded_total,
                        total: content_len,
                        percent,
                    },
                );
            },
            || {},
        )
        .await
        .map_err(|e| format!("Update download/verification failed: {e}"))?;

    // Only stop the Python sidecar after the update has been downloaded and verified.
    if let Some(state) = app.try_state::<AppState>() {
        state.supervisor.shutdown();
    }

    update
        .install(bytes)
        .map_err(|e| format!("Could not install update: {e}"))?;

    Ok(())
}

/// Non-blocking silent check shortly after launch so Settings shows an update banner
/// whenever a newer signed release is available (never interrupts dictation).
pub fn spawn_startup_update_check(app: AppHandle) {
    let _ = std::thread::Builder::new()
        .name("jusyap-update-check".to_string())
        .spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(5));
            tauri::async_runtime::spawn(async move {
                let _ = check_for_updates(app, Some("stable".to_string())).await;
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_normalization_and_endpoints_are_exact() {
        assert_eq!(normalize_channel("stable"), "stable");
        assert_eq!(normalize_channel("BETA"), "beta");
        assert_eq!(normalize_channel("unknown"), "stable");
        assert_eq!(endpoint_for_channel("stable"), STABLE_ENDPOINT);
        assert_eq!(endpoint_for_channel("beta"), BETA_ENDPOINT);
        assert!(STABLE_ENDPOINT.starts_with("https://"));
        assert!(BETA_ENDPOINT.starts_with("https://"));
    }
}
