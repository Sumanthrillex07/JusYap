//! OS-native secure credential storage for BYOK provider API keys.
//!
//! - Windows: Windows Credential Manager
//! - macOS: macOS Keychain
//!
//! API keys are NEVER written to SQLite, config files, logs, or persisted
//! frontend state, and `has_api_key` only returns a boolean to React.

use keyring::Entry;

const SERVICE_NAME: &str = "dev.jusyap.desktop";

fn entry_for(provider_id: &str) -> Result<Entry, String> {
    if provider_id.trim().is_empty() {
        return Err("provider_id must not be empty".to_string());
    }
    Entry::new(SERVICE_NAME, &format!("api_key:{provider_id}"))
        .map_err(|e| format!("Failed to access OS credential store: {e}"))
}

pub fn set_api_key(provider_id: &str, api_key: &str) -> Result<(), String> {
    let trimmed = api_key.trim();
    if trimmed.is_empty() {
        return Err("API key must not be empty".to_string());
    }
    entry_for(provider_id)?
        .set_password(trimmed)
        .map_err(|e| format!("Failed to store API key securely: {e}"))
}

pub fn get_api_key(provider_id: &str) -> Option<String> {
    entry_for(provider_id).ok()?.get_password().ok()
}

pub fn has_api_key(provider_id: &str) -> bool {
    get_api_key(provider_id).map(|k| !k.trim().is_empty()).unwrap_or(false)
}

pub fn delete_api_key(provider_id: &str) -> Result<(), String> {
    let entry = entry_for(provider_id)?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(format!("Failed to delete API key: {err}")),
    }
}
