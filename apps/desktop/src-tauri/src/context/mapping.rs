//! Default and user-editable application-context to writing-mode mappings.

use super::ApplicationContext;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppModeMapping {
    pub pattern: String,
    pub mode: String,
}

pub fn default_mappings() -> Vec<AppModeMapping> {
    vec![
        AppModeMapping { pattern: "WhatsApp".to_string(), mode: "casual".to_string() },
        AppModeMapping { pattern: "Gmail".to_string(), mode: "professional".to_string() },
        AppModeMapping { pattern: "VS Code".to_string(), mode: "developer".to_string() },
        AppModeMapping { pattern: "Slack".to_string(), mode: "casual".to_string() },
        AppModeMapping { pattern: "Notion".to_string(), mode: "smart".to_string() },
        AppModeMapping { pattern: "Notepad".to_string(), mode: "standard".to_string() },
    ]
}

pub fn is_browser_identity(app_name: &str, app_id: &str) -> bool {
    let haystack = format!("{} {}", app_name.to_lowercase(), app_id.to_lowercase());
    [
        "chrome",
        "msedge",
        "edge",
        "firefox",
        "brave",
        "safari",
        "arc",
        "opera",
        "vivaldi",
    ]
    .iter()
    .any(|b| haystack.contains(b))
}

/// Resolve the effective writing mode for `context`.
/// Checks window title first for browser apps (e.g., "Gmail - Google Chrome"),
/// then app name and executable/bundle identifier, falling back to `default_mode`.
pub fn resolve_writing_mode(
    context: Option<&ApplicationContext>,
    mappings: &[AppModeMapping],
    default_mode: &str,
) -> String {
    let Some(ctx) = context else {
        return default_mode.to_string();
    };

    let title_lc = ctx.window_title.as_deref().unwrap_or("").to_lowercase();
    let app_lc = ctx.app_name.to_lowercase();
    let id_lc = ctx.app_id.to_lowercase();

    // Normalized aliases for VS Code executable names (`Code.exe`, `com.microsoft.VSCode`).
    let matches = |pattern: &str, hay: &str| -> bool {
        let p = pattern.trim().to_lowercase();
        if p.is_empty() {
            return false;
        }
        if p == "vs code" && (hay.contains("code.exe") || hay.contains("vscode") || hay.contains("visual studio code")) {
            return true;
        }
        hay.contains(&p)
    };

    if ctx.is_browser && !title_lc.is_empty() {
        for m in mappings {
            if matches(&m.pattern, &title_lc) {
                return m.mode.clone();
            }
        }
    }

    for m in mappings {
        if matches(&m.pattern, &app_lc) || matches(&m.pattern, &id_lc) || matches(&m.pattern, &title_lc) {
            return m.mode.clone();
        }
    }

    default_mode.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_default_apps_and_browser_titles() {
        let defaults = default_mappings();

        let vscode = ApplicationContext {
            app_name: "Code".to_string(),
            app_id: "Code.exe".to_string(),
            window_title: Some("lib.rs - JusYap - Visual Studio Code".to_string()),
            is_browser: false,
        };
        assert_eq!(resolve_writing_mode(Some(&vscode), &defaults, "smart"), "developer");

        let gmail_in_chrome = ApplicationContext {
            app_name: "chrome".to_string(),
            app_id: "chrome.exe".to_string(),
            window_title: Some("Inbox (3) - Gmail - Google Chrome".to_string()),
            is_browser: true,
        };
        assert_eq!(
            resolve_writing_mode(Some(&gmail_in_chrome), &defaults, "smart"),
            "professional"
        );

        let unknown = ApplicationContext {
            app_name: "Calculator".to_string(),
            app_id: "calc.exe".to_string(),
            window_title: Some("Calculator".to_string()),
            is_browser: false,
        };
        assert_eq!(resolve_writing_mode(Some(&unknown), &defaults, "standard"), "standard");
    }

    #[test]
    fn detects_common_browsers() {
        assert!(is_browser_identity("Google Chrome", "chrome.exe"));
        assert!(is_browser_identity("Safari", "com.apple.Safari"));
        assert!(!is_browser_identity("Notepad", "notepad.exe"));
    }
}
