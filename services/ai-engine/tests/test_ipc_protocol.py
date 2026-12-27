"""Unit and schema-conformance tests for JusYap IPC v1.0.0."""

from __future__ import annotations

import io
import json
import subprocess
import sys
from pathlib import Path

from jsonschema import Draft202012Validator
from referencing import Registry, Resource

from jusyap_engine import PROTOCOL_VERSION
from jusyap_engine.ipc.protocol import ErrorCode
from jusyap_engine.ipc.server import EngineServer

ROOT = Path(__file__).resolve().parents[3]
ENVELOPE_SCHEMA_PATH = ROOT / "shared" / "schemas" / "ipc-envelope.schema.json"
MESSAGES_SCHEMA_PATH = ROOT / "shared" / "schemas" / "ipc-messages.schema.json"


def _build_validator() -> Draft202012Validator:
    envelope = json.loads(ENVELOPE_SCHEMA_PATH.read_text(encoding="utf-8"))
    messages = json.loads(MESSAGES_SCHEMA_PATH.read_text(encoding="utf-8"))
    registry = Registry().with_resource(envelope["$id"], Resource.from_contents(envelope))
    registry = registry.with_resource(messages["$id"], Resource.from_contents(messages))
    return Draft202012Validator(envelope, registry=registry)


def _req(req_id: str, method: str, params: dict | None = None, version: str = PROTOCOL_VERSION) -> str:
    return json.dumps(
        {
            "protocol_version": version,
            "kind": "request",
            "id": req_id,
            "method": method,
            "params": params or {},
            "timestamp_ms": 1700000000000,
        }
    )


def test_init_health_cancel_shutdown_roundtrip() -> None:
    validator = _build_validator()
    stdout = io.StringIO()
    stdin = io.StringIO(
        "\n".join(
            [
                _req(
                    "1",
                    "engine.init",
                    {"client_version": "0.1.0", "platform": "windows", "arch": "x86_64"},
                ),
                _req("2", "engine.health"),
                _req("3", "operation.cancel", {"operation_id": "op-42"}),
                _req("4", "engine.shutdown"),
            ]
        )
        + "\n"
    )

    server = EngineServer(stdin=stdin, stdout=stdout)
    assert server.serve_forever() == 0

    lines = [json.loads(line) for line in stdout.getvalue().splitlines() if line.strip()]
    for msg in lines:
        validator.validate(msg)

    events = [m for m in lines if m["kind"] == "event"]
    responses = {m["id"]: m for m in lines if m["kind"] == "response"}

    assert any(e["event"] == "engine.ready" for e in events)
    assert any(e["event"] == "operation.cancelled" and e["operation_id"] == "op-42" for e in events)

    assert responses["1"]["ok"] is True
    assert responses["1"]["result"]["protocol_version"] == PROTOCOL_VERSION
    assert responses["2"]["ok"] is True
    assert responses["2"]["result"]["status"] == "ready"
    assert responses["3"]["ok"] is True
    assert responses["3"]["result"]["cancelled"] is True
    assert responses["4"]["ok"] is True
    assert responses["4"]["result"]["shutting_down"] is True


def test_version_mismatch_is_rejected() -> None:
    server = EngineServer(stdin=io.StringIO(), stdout=io.StringIO())
    resp = server.handle_line(_req("9", "engine.health", version="9.9.9"))
    assert resp is not None
    assert resp.ok is False
    assert resp.error is not None
    assert resp.error.code == ErrorCode.VERSION_MISMATCH


def test_invalid_enhancement_and_unknown_method_fail_explicitly() -> None:
    server = EngineServer(stdin=io.StringIO(), stdout=io.StringIO())
    init_resp = server.handle_line(
        _req("1", "engine.init", {"client_version": "0.1.0", "platform": "windows", "arch": "x86_64"})
    )
    assert init_resp is not None and init_resp.ok is True

    resp = server.handle_line(_req("2", "enhancement.enhance", {"operation_id": "op-1"}))
    assert resp is not None
    assert resp.ok is False
    assert resp.error is not None
    assert resp.error.code == ErrorCode.INVALID_PARAMS

    unknown = server.handle_line(_req("3", "does.not.exist", {}))
    assert unknown is not None
    assert unknown.ok is False
    assert unknown.error is not None
    assert unknown.error.code == ErrorCode.UNKNOWN_METHOD


def test_malformed_json_returns_protocol_error() -> None:
    server = EngineServer(stdin=io.StringIO(), stdout=io.StringIO())
    resp = server.handle_line("{not valid json")
    assert resp is not None
    assert resp.ok is False
    assert resp.error is not None
    assert resp.error.code == ErrorCode.PROTOCOL_ERROR


def test_subprocess_stdout_contains_only_ipc_json() -> None:
    validator = _build_validator()
    payload = (
        _req("1", "engine.init", {"client_version": "0.1.0", "platform": "windows", "arch": "x86_64"})
        + "\n"
        + _req("2", "engine.shutdown")
        + "\n"
    )
    proc = subprocess.run(
        [sys.executable, "-m", "jusyap_engine"],
        input=payload,
        text=True,
        capture_output=True,
        cwd=str(ROOT / "services" / "ai-engine"),
        timeout=10,
        check=True,
    )
    stdout_lines = [line for line in proc.stdout.splitlines() if line.strip()]
    assert len(stdout_lines) >= 3  # engine.ready + 2 responses
    for line in stdout_lines:
        validator.validate(json.loads(line))
    assert "listening on stdio" in proc.stderr
