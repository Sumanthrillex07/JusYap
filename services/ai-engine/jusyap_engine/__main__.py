"""Entry point for the JusYap stdio JSON-RPC sidecar."""

from __future__ import annotations

import logging
import sys

from jusyap_engine.ipc.server import EngineServer


def configure_stderr_logging(level: str = "INFO") -> None:
    """Route all engine logs strictly to stderr so stdout stays IPC-clean."""
    handler = logging.StreamHandler(sys.stderr)
    formatter = logging.Formatter(
        fmt="%(asctime)s %(levelname)s [%(name)s] %(message)s",
        datefmt="%Y-%m-%dT%H:%M:%S",
    )
    handler.setFormatter(formatter)
    root = logging.getLogger()
    root.handlers.clear()
    root.addHandler(handler)
    root.setLevel(getattr(logging, level.upper(), logging.INFO))


def main() -> int:
    configure_stderr_logging()
    server = EngineServer()
    return server.serve_forever()


if __name__ == "__main__":
    raise SystemExit(main())
