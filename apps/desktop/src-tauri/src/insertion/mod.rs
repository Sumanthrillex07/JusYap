//! Text insertion abstraction (Phase 6).
//!
//! Strategy order:
//! 1. Native OS accessibility/text insertion API where supported.
//! 2. Clipboard-based paste fallback with clipboard preservation where feasible.

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertionBehavior {
    AutoInsert,
    PreviewBeforeInsert,
    ClipboardOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertionStrategy {
    NativeApi,
    ClipboardPaste,
    ClipboardOnly,
}

#[derive(Debug, Error)]
pub enum InsertionError {
    #[error("Accessibility permission is required to insert text")]
    PermissionDenied,
    #[error("Target window lost focus before insertion")]
    FocusLost,
    #[error("Failed to insert text into target application: {0}")]
    Failed(String),
}

pub trait TextInserter: Send + Sync {
    fn insert(&self, text: &str, behavior: InsertionBehavior)
        -> Result<InsertionStrategy, InsertionError>;
}
