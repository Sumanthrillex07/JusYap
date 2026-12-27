//! Active application context detection abstraction & mapping engine (Phase 6).

pub mod mapping;
pub mod native;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApplicationContext {
    pub app_name: String,
    pub app_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_title: Option<String>,
    pub is_browser: bool,
}

#[derive(Debug, Error)]
pub enum ContextError {
    #[error("Active application detection is not implemented for this platform yet")]
    Unsupported,
    #[error("OS accessibility or window query failed: {0}")]
    PlatformFailure(String),
}

/// Platform-agnostic interface for detecting the currently focused application.
pub trait ApplicationContextProvider: Send + Sync {
    fn current_context(&self) -> Result<ApplicationContext, ContextError>;
}
