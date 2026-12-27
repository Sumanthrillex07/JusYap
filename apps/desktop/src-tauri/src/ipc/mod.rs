//! Rust-side typed IPC envelopes mirroring `shared/schemas/ipc-envelope.schema.json`.

pub mod supervisor;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const IPC_PROTOCOL_VERSION: &str = "1.0.0";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IpcErrorCode {
    ProtocolError,
    VersionMismatch,
    InvalidParams,
    UnknownMethod,
    NotInitialized,
    Busy,
    Timeout,
    Cancelled,
    AudioDeviceError,
    AudioDeviceDisconnected,
    RecordingLimitReached,
    ModelNotInstalled,
    ModelLoadFailed,
    ModelDownloadFailed,
    TranscriptionFailed,
    EnhancementFailed,
    ProviderUnavailable,
    ProviderAuthFailed,
    NetworkError,
    InsertionFailed,
    InternalError,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcError {
    pub code: IpcErrorCode,
    pub message: String,
    pub recoverable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<BTreeMap<String, Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestEnvelope {
    pub protocol_version: String,
    pub kind: String,
    pub id: String,
    pub method: String,
    pub params: BTreeMap<String, Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponseEnvelope {
    pub protocol_version: String,
    pub kind: String,
    pub id: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<BTreeMap<String, Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<IpcError>,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventEnvelope {
    pub protocol_version: String,
    pub kind: String,
    pub event: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operation_id: Option<String>,
    pub payload: BTreeMap<String, Value>,
    pub timestamp_ms: u64,
}
