#!/usr/bin/env bash
# Build the standalone Python AI engine sidecar binary on macOS Apple Silicon (ARM64).
set -euo pipefail

TARGET_TRIPLE="${1:-aarch64-apple-darwin}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ENGINE_DIR="${ROOT}/services/ai-engine"
BINARIES_DIR="${ROOT}/apps/desktop/src-tauri/binaries"
WORK_DIR="${TMPDIR:-/tmp}/jusyap-pyinstaller-build"
DIST_DIR="${TMPDIR:-/tmp}/jusyap-pyinstaller-dist"

mkdir -p "${BINARIES_DIR}"

echo "Building JusYap sidecar for target '${TARGET_TRIPLE}'..."
pyinstaller --noconfirm --clean \
  --workpath "${WORK_DIR}" \
  --distpath "${DIST_DIR}" \
  "${ENGINE_DIR}/jusyap_engine.spec"

cp -f "${DIST_DIR}/jusyap-engine" "${BINARIES_DIR}/jusyap-engine-${TARGET_TRIPLE}"
chmod +x "${BINARIES_DIR}/jusyap-engine-${TARGET_TRIPLE}"
echo "Sidecar ready: ${BINARIES_DIR}/jusyap-engine-${TARGET_TRIPLE}"
