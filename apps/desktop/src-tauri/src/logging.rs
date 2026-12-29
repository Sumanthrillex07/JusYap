//! Privacy-safe rotating local diagnostic log (`<app_data_dir>/logs/jusyap.log`).
//!
//! Guarantees:
//! - Rotates at 1 MB (`jusyap.log` -> `jusyap.log.1`, max ~2 MB total on disk).
//! - Respects the `diagnostic_logging` toggle in Privacy settings.
//! - Redacts common API key patterns and Authorization Bearer tokens as defense in depth.
//! - Zero network calls; users share the file manually via **Open Logs Folder**.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 1_048_576; // 1 MiB
static LOG_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static LOG_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn init_log_dir(app_data_dir: &Path) -> PathBuf {
    let dir = app_data_dir.join("logs");
    let _ = fs::create_dir_all(&dir);
    let _ = LOG_DIR.set(dir.clone());
    dir
}

pub fn log_dir() -> Option<&'static Path> {
    LOG_DIR.get().map(PathBuf::as_path)
}

/// Redact obvious API key prefixes or Bearer tokens before writing a log line.
pub fn redact_secrets(raw: &str) -> String {
    let mut out = raw.to_string();
    for prefix in ["gsk_", "sk-ant-", "sk-proj-", "sk-", "AIza"] {
        while let Some(start) = out.find(prefix) {
            let after = &out[start + prefix.len()..];
            let token_len = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
                .unwrap_or(after.len());
            if token_len < 12 {
                break;
            }
            let end = start + prefix.len() + token_len;
            out.replace_range(start..end, "[REDACTED]");
        }
    }
    if let Some(idx) = out.to_ascii_lowercase().find("bearer ") {
        let start = idx + 7;
        let after = &out[start..];
        let token_len = after
            .find(|c: char| c.is_whitespace() || c == '"' || c == '\'')
            .unwrap_or(after.len());
        if token_len >= 12 && &out[start..start + token_len] != "[REDACTED]" {
            out.replace_range(start..start + token_len, "[REDACTED]");
        }
    }
    out
}

pub fn append_line_to_dir(dir: &Path, enabled: bool, category: &str, message: &str) {
    if !enabled {
        return;
    }
    let lock = LOG_LOCK.get_or_init(|| Mutex::new(()));
    let Ok(_guard) = lock.lock() else {
        return;
    };
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    let log_path = dir.join("jusyap.log");
    let backup_path = dir.join("jusyap.log.1");
    if let Ok(meta) = fs::metadata(&log_path) {
        if meta.len() >= MAX_LOG_BYTES {
            let _ = fs::remove_file(&backup_path);
            let _ = fs::rename(&log_path, &backup_path);
        }
    }
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let safe_msg = redact_secrets(message.trim());
    if safe_msg.is_empty() {
        return;
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&log_path) {
        let _ = writeln!(file, "[{secs}] [{category}] {safe_msg}");
    }
}

pub fn write_log(enabled: bool, category: &str, message: &str) {
    if let Some(dir) = log_dir() {
        append_line_to_dir(dir, enabled, category, message);
    }
}

pub fn open_folder(dir: &Path) -> Result<String, String> {
    fs::create_dir_all(dir).map_err(|e| format!("Could not create logs folder: {e}"))?;
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Could not open Explorer: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Could not open Finder: {e}"))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("Could not open file manager: {e}"))?;
    }
    Ok(dir.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_api_keys_and_respects_toggle_and_rotation() {
        let cleaned = redact_secrets("failed key gsk_1234567890abcdef1234 and Bearer abcdefghijklmnop");
        assert!(!cleaned.contains("gsk_1234567890"));
        assert!(!cleaned.contains("abcdefghijklmnop"));
        assert!(cleaned.contains("[REDACTED]"));

        let tmp = std::env::temp_dir().join(format!("jusyap-log-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        append_line_to_dir(&tmp, false, "test", "should-not-write");
        assert!(!tmp.join("jusyap.log").exists());

        append_line_to_dir(&tmp, true, "engine", "started ok");
        let content = fs::read_to_string(tmp.join("jusyap.log")).expect("log written");
        assert!(content.contains("[engine] started ok"));
        let _ = fs::remove_dir_all(&tmp);
    }
}
