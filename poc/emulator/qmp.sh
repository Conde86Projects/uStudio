#!/bin/bash
# T11 — atalho do QMP. Uso: bash poc/emulator/qmp.sh query-status
#   bash poc/emulator/qmp.sh screendump '{"filename": "/tmp/t11.ppm"}'
set -euo pipefail
REPO="$(cd "$(dirname "$0")/../.." && pwd)"
RUNTIME="${XDG_RUNTIME_DIR:-/tmp}"
export USTUDIO_QMP="$RUNTIME/ustudio-t11.qmp"
exec python3 "$REPO/poc/emulator/qmp.py" "$@"
