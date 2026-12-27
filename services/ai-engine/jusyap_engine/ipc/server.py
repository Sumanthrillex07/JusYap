"""Line-delimited JSON-RPC stdio server for JusYap.

Guarantees:
- Reads requests line-by-line from stdin.
- Writes protocol responses and events exclusively to stdout.
- Routes all diagnostic logging exclusively to stderr.
- Rejects protocol version mismatches explicitly.
- Handles graceful shutdown and explicit cancellation.
"""

from __future__ import annotations

import json
import logging
import sys
import threading
import time
from typing import TextIO

from pydantic import ValidationError

from jusyap_engine import PROTOCOL_VERSION, __version__
from jusyap_engine.ipc.protocol import (
    ErrorCode,
    EventEnvelope,
    EventName,
    RequestEnvelope,
    RequestMethod,
    ResponseEnvelope,
    error_response,
    ok_response,
)

logger = logging.getLogger(__name__)


class EngineServer:
    """Minimal Phase 0 IPC server implementing lifecycle, health, cancel, and shutdown."""

    def __init__(
        self,
        stdin: TextIO | None = None,
        stdout: TextIO | None = None,
    ) -> None:
        self._stdin = stdin if stdin is not None else sys.stdin
        self._stdout = stdout if stdout is not None else sys.stdout
        self._write_lock = threading.Lock()
        self._started_at = time.monotonic()
        self._initialized = False
        self._shutting_down = False
        self._active_operation_id: str | None = None
        self._cancelled_operations: set[str] = set()
        self._client_info: dict[str, object] = {}

    def _emit(self, message: ResponseEnvelope | EventEnvelope) -> None:
        line = message.to_json_line()
        with self._write_lock:
            self._stdout.write(line + "\n")
            self._stdout.flush()

    def emit_event(
        self,
        event: EventName,
        payload: dict[str, object],
        operation_id: str | None = None,
    ) -> None:
        self._emit(EventEnvelope(event=event, payload=payload, operation_id=operation_id))

    def _uptime_ms(self) -> int:
        return int((time.monotonic() - self._started_at) * 1000)

    def handle_line(self, raw_line: str) -> ResponseEnvelope | None:
        stripped = raw_line.strip()
        if not stripped:
            return None

        try:
            data = json.loads(stripped)
        except json.JSONDecodeError as exc:
            return error_response(
                "unknown",
                ErrorCode.PROTOCOL_ERROR,
                f"Invalid JSON input: {exc.msg}",
                recoverable=True,
            )

        if not isinstance(data, dict):
            return error_response(
                "unknown",
                ErrorCode.PROTOCOL_ERROR,
                "IPC message must be a JSON object",
                recoverable=True,
            )

        raw_id = data.get("id")
        request_id = raw_id if isinstance(raw_id, str) and raw_id else "unknown"

        try:
            req = RequestEnvelope.model_validate(data)
        except ValidationError as exc:
            return error_response(
                request_id,
                ErrorCode.PROTOCOL_ERROR,
                "Invalid IPC request envelope",
                recoverable=True,
                details={"errors": exc.errors()},
            )

        if req.protocol_version != PROTOCOL_VERSION:
            return error_response(
                req.id,
                ErrorCode.VERSION_MISMATCH,
                (
                    f"Unsupported protocol version '{req.protocol_version}'. "
                    f"Expected '{PROTOCOL_VERSION}'."
                ),
                recoverable=False,
            )

        return self.dispatch(req)

    def dispatch(self, req: RequestEnvelope) -> ResponseEnvelope:
        try:
            method = RequestMethod(req.method)
        except ValueError:
            return error_response(
                req.id,
                ErrorCode.UNKNOWN_METHOD,
                f"Unknown IPC method: {req.method}",
                recoverable=True,
            )

        if method == RequestMethod.ENGINE_INIT:
            return self._handle_init(req)
        if method == RequestMethod.ENGINE_HEALTH:
            return self._handle_health(req)
        if method == RequestMethod.ENGINE_SHUTDOWN:
            return self._handle_shutdown(req)
        if method == RequestMethod.OPERATION_CANCEL:
            return self._handle_cancel(req)

        if not self._initialized:
            return error_response(
                req.id,
                ErrorCode.NOT_INITIALIZED,
                "Engine must be initialized with engine.init before calling this method.",
                recoverable=True,
            )

        # Phase 0 deliberately refuses unimplemented media/AI methods instead of faking output.
        return error_response(
            req.id,
            ErrorCode.PROVIDER_UNAVAILABLE,
            f"Method '{method.value}' is not yet implemented in Phase 0.",
            recoverable=False,
        )

    def _handle_init(self, req: RequestEnvelope) -> ResponseEnvelope:
        client_version = req.params.get("client_version")
        platform = req.params.get("platform")
        arch = req.params.get("arch")
        if not all(isinstance(v, str) and v for v in (client_version, platform, arch)):
            return error_response(
                req.id,
                ErrorCode.INVALID_PARAMS,
                "engine.init requires non-empty string fields: client_version, platform, arch",
                recoverable=True,
            )

        self._client_info = {
            "client_version": client_version,
            "platform": platform,
            "arch": arch,
        }
        self._initialized = True
        logger.info("Initialized JusYap engine v%s for %s/%s", __version__, platform, arch)

        self.emit_event(
            EventName.ENGINE_READY,
            {
                "engine_version": __version__,
                "protocol_version": PROTOCOL_VERSION,
            },
        )

        return ok_response(
            req.id,
            {
                "engine_version": __version__,
                "protocol_version": PROTOCOL_VERSION,
                "status": "ready",
            },
        )

    def _handle_health(self, req: RequestEnvelope) -> ResponseEnvelope:
        status = (
            "shutting_down"
            if self._shutting_down
            else ("busy" if self._active_operation_id else "ready")
        )
        return ok_response(
            req.id,
            {
                "status": status,
                "engine_version": __version__,
                "protocol_version": PROTOCOL_VERSION,
                "uptime_ms": self._uptime_ms(),
                "active_operation_id": self._active_operation_id,
                "loaded_model_id": None,
                "audio_backend": "none",
            },
        )

    def _handle_cancel(self, req: RequestEnvelope) -> ResponseEnvelope:
        op_id = req.params.get("operation_id")
        if not isinstance(op_id, str) or not op_id:
            return error_response(
                req.id,
                ErrorCode.INVALID_PARAMS,
                "operation.cancel requires non-empty string 'operation_id'",
                recoverable=True,
            )

        self._cancelled_operations.add(op_id)
        was_active = self._active_operation_id == op_id
        if was_active:
            self._active_operation_id = None

        self.emit_event(
            EventName.OPERATION_CANCELLED,
            {
                "operation_id": op_id,
                "was_active": was_active,
                "reason": req.params.get("reason", "user_cancelled"),
            },
            operation_id=op_id,
        )
        return ok_response(req.id, {"operation_id": op_id, "cancelled": True})

    def _handle_shutdown(self, req: RequestEnvelope) -> ResponseEnvelope:
        self._shutting_down = True
        self._active_operation_id = None
        logger.info("Shutting down JusYap engine gracefully")
        return ok_response(req.id, {"shutting_down": True})

    def serve_forever(self) -> int:
        logger.info("JusYap engine v%s listening on stdio (IPC v%s)", __version__, PROTOCOL_VERSION)
        for line in self._stdin:
            response = self.handle_line(line)
            if response is not None:
                self._emit(response)
            if self._shutting_down:
                break
        return 0
