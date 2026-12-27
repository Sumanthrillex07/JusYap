"""Typed IPC message definitions mirroring shared/schemas/*.schema.json."""

from __future__ import annotations

import time
from enum import StrEnum
from typing import Any, Literal

from pydantic import BaseModel, ConfigDict, Field, model_validator

from jusyap_engine import PROTOCOL_VERSION


def now_ms() -> int:
    return int(time.time() * 1000)


class ErrorCode(StrEnum):
    PROTOCOL_ERROR = "PROTOCOL_ERROR"
    VERSION_MISMATCH = "VERSION_MISMATCH"
    INVALID_PARAMS = "INVALID_PARAMS"
    UNKNOWN_METHOD = "UNKNOWN_METHOD"
    NOT_INITIALIZED = "NOT_INITIALIZED"
    BUSY = "BUSY"
    TIMEOUT = "TIMEOUT"
    CANCELLED = "CANCELLED"
    AUDIO_DEVICE_ERROR = "AUDIO_DEVICE_ERROR"
    AUDIO_DEVICE_DISCONNECTED = "AUDIO_DEVICE_DISCONNECTED"
    RECORDING_LIMIT_REACHED = "RECORDING_LIMIT_REACHED"
    MODEL_NOT_INSTALLED = "MODEL_NOT_INSTALLED"
    MODEL_LOAD_FAILED = "MODEL_LOAD_FAILED"
    MODEL_DOWNLOAD_FAILED = "MODEL_DOWNLOAD_FAILED"
    TRANSCRIPTION_FAILED = "TRANSCRIPTION_FAILED"
    ENHANCEMENT_FAILED = "ENHANCEMENT_FAILED"
    PROVIDER_UNAVAILABLE = "PROVIDER_UNAVAILABLE"
    PROVIDER_AUTH_FAILED = "PROVIDER_AUTH_FAILED"
    NETWORK_ERROR = "NETWORK_ERROR"
    INSERTION_FAILED = "INSERTION_FAILED"
    INTERNAL_ERROR = "INTERNAL_ERROR"


class RequestMethod(StrEnum):
    ENGINE_INIT = "engine.init"
    ENGINE_HEALTH = "engine.health"
    ENGINE_SHUTDOWN = "engine.shutdown"
    AUDIO_LIST_DEVICES = "audio.list_devices"
    RECORDING_START = "recording.start"
    RECORDING_STOP = "recording.stop"
    OPERATION_CANCEL = "operation.cancel"
    TRANSCRIPTION_TRANSCRIBE = "transcription.transcribe"
    ENHANCEMENT_ENHANCE = "enhancement.enhance"
    TRANSFORM_RUN = "transform.run"
    MODEL_LIST = "model.list"
    MODEL_LOAD = "model.load"
    MODEL_UNLOAD = "model.unload"
    MODEL_DOWNLOAD = "model.download"
    MODEL_DOWNLOAD_CANCEL = "model.download.cancel"
    MODEL_DELETE = "model.delete"
    PROVIDER_TEST = "provider.test"


class EventName(StrEnum):
    ENGINE_READY = "engine.ready"
    RECORDING_STARTED = "recording.started"
    RECORDING_STOPPED = "recording.stopped"
    RECORDING_WARNING = "recording.warning"
    AUDIO_LEVEL = "audio.level"
    TRANSCRIPTION_PROGRESS = "transcription.progress"
    TRANSCRIPTION_COMPLETED = "transcription.completed"
    ENHANCEMENT_STARTED = "enhancement.started"
    ENHANCEMENT_COMPLETED = "enhancement.completed"
    INSERTION_REQUEST = "insertion.request"
    MODEL_DOWNLOAD_PROGRESS = "model.download.progress"
    MODEL_LOADED = "model.loaded"
    OPERATION_CANCELLED = "operation.cancelled"
    ENGINE_ERROR = "engine.error"


class IpcError(BaseModel):
    model_config = ConfigDict(extra="forbid")

    code: ErrorCode
    message: str = Field(min_length=1)
    recoverable: bool = True
    details: dict[str, Any] | None = None

    def to_payload(self) -> dict[str, Any]:
        return self.model_dump(exclude_none=True, mode="json")


class RequestEnvelope(BaseModel):
    model_config = ConfigDict(extra="forbid")

    protocol_version: str
    kind: Literal["request"] = "request"
    id: str = Field(min_length=1)
    method: str = Field(min_length=1)
    params: dict[str, Any] = Field(default_factory=dict)
    timeout_ms: int | None = Field(default=None, ge=100)
    timestamp_ms: int = Field(default_factory=now_ms, ge=0)


class ResponseEnvelope(BaseModel):
    model_config = ConfigDict(extra="forbid")

    protocol_version: str = PROTOCOL_VERSION
    kind: Literal["response"] = "response"
    id: str = Field(min_length=1)
    ok: bool
    result: dict[str, Any] | None = None
    error: IpcError | None = None
    timestamp_ms: int = Field(default_factory=now_ms, ge=0)

    @model_validator(mode="after")
    def validate_result_or_error(self) -> ResponseEnvelope:
        if self.ok and (self.result is None or self.error is not None):
            raise ValueError("ok=True requires result and forbids error")
        if not self.ok and (self.error is None or self.result is not None):
            raise ValueError("ok=False requires error and forbids result")
        return self

    def to_json_line(self) -> str:
        return self.model_dump_json(exclude_none=True)


class EventEnvelope(BaseModel):
    model_config = ConfigDict(extra="forbid")

    protocol_version: str = PROTOCOL_VERSION
    kind: Literal["event"] = "event"
    event: EventName
    operation_id: str | None = Field(default=None, min_length=1)
    payload: dict[str, Any] = Field(default_factory=dict)
    timestamp_ms: int = Field(default_factory=now_ms, ge=0)

    def to_json_line(self) -> str:
        return self.model_dump_json(exclude_none=True)


def ok_response(request_id: str, result: dict[str, Any]) -> ResponseEnvelope:
    return ResponseEnvelope(id=request_id, ok=True, result=result)


def error_response(
    request_id: str,
    code: ErrorCode,
    message: str,
    *,
    recoverable: bool = True,
    details: dict[str, Any] | None = None,
) -> ResponseEnvelope:
    return ResponseEnvelope(
        id=request_id,
        ok=False,
        error=IpcError(
            code=code,
            message=message,
            recoverable=recoverable,
            details=details,
        ),
    )
