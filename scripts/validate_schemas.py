"""Validate JusYap JSON schemas and sample IPC messages."""

from __future__ import annotations

import json
import sys
from pathlib import Path

from jsonschema import Draft202012Validator
from referencing import Registry, Resource

ROOT = Path(__file__).resolve().parent.parent
SCHEMAS_DIR = ROOT / "shared" / "schemas"


def load_registry() -> tuple[Registry, dict[str, dict]]:
    schemas: dict[str, dict] = {}
    registry = Registry()
    for path in sorted(SCHEMAS_DIR.glob("*.schema.json")):
        data = json.loads(path.read_text(encoding="utf-8"))
        Draft202012Validator.check_schema(data)
        schemas[path.name] = data
        if "$id" in data:
            registry = registry.with_resource(data["$id"], Resource.from_contents(data))
    return registry, schemas


def validate_samples(registry: Registry, schemas: dict[str, dict]) -> None:
    envelope_validator = Draft202012Validator(
        schemas["ipc-envelope.schema.json"], registry=registry
    )
    samples = [
        {
            "protocol_version": "1.0.0",
            "kind": "request",
            "id": "req-1",
            "method": "engine.health",
            "params": {},
            "timestamp_ms": 1700000000000,
        },
        {
            "protocol_version": "1.0.0",
            "kind": "response",
            "id": "req-1",
            "ok": True,
            "result": {"status": "ready"},
            "timestamp_ms": 1700000000005,
        },
        {
            "protocol_version": "1.0.0",
            "kind": "response",
            "id": "req-2",
            "ok": False,
            "error": {
                "code": "CANCELLED",
                "message": "Cancelled by user",
                "recoverable": True,
            },
            "timestamp_ms": 1700000000010,
        },
        {
            "protocol_version": "1.0.0",
            "kind": "event",
            "event": "audio.level",
            "operation_id": "op-1",
            "payload": {
                "operation_id": "op-1",
                "rms": 0.25,
                "peak": 0.5,
                "elapsed_ms": 1200,
                "is_speech": True,
            },
            "timestamp_ms": 1700000000015,
        },
        {
            "protocol_version": "1.0.0",
            "kind": "request",
            "id": "req-3",
            "method": "transform.run",
            "params": {
                "operation_id": "op-2",
                "selected_text": "send me the report",
                "instruction": "make it polite",
                "provider_id": "groq",
            },
            "timestamp_ms": 1700000000020,
        },
    ]
    for idx, sample in enumerate(samples):
        envelope_validator.validate(sample)
        print(f"OK sample[{idx}] ({sample['kind']})")

    # Validate key payload definitions directly against ipc-messages.schema.json.
    msgs = schemas["ipc-messages.schema.json"]
    msg_defs = [
        (
            "RecordingStartParams",
            {
                "operation_id": "op-2",
                "recording_mode": "toggle",
                "writing_mode": "standard",
                "purpose": "transform_instruction",
            },
        ),
        (
            "TransformRunParams",
            {
                "operation_id": "op-2",
                "selected_text": "send me the report",
                "instruction": "make it polite",
                "provider_id": "groq",
                "writing_mode": "professional",
            },
        ),
        (
            "ModelDownloadProgressPayload",
            {
                "model_id": "tiny",
                "downloaded_bytes": 0,
                "total_bytes": 77691713,
                "percent": 0.0,
                "status": "installing_runtime",
            },
        ),
        (
            "ModelDownloadProgressPayload",
            {
                "model_id": "tiny",
                "downloaded_bytes": 0,
                "total_bytes": 77691713,
                "percent": 0.0,
                "status": "failed",
                "error": "Network timeout",
            },
        ),
    ]
    for def_name, payload in msg_defs:
        validator = Draft202012Validator(
            {"$ref": f"#/$defs/{def_name}", "$defs": msgs["$defs"]},
            registry=registry,
        )
        validator.validate(payload)
        print(f"OK payload {def_name}")


def main() -> int:
    registry, schemas = load_registry()
    for name in schemas:
        print(f"OK schema {name}")
    validate_samples(registry, schemas)
    return 0


if __name__ == "__main__":
    sys.exit(main())
