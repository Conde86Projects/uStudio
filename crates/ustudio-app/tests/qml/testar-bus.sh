#!/bin/bash
# Verificação da T38 no motor QML real (Busca de verdade, pontes falsas).
# Uso: bash crates/ustudio-app/tests/qml/testar-bus.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-bus
mkdir -p "$SAIDA"
g++ -std=c++17 -fPIC "$AQUI/bus.cpp" -o "$SAIDA/bus" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/bus" \
    "$AQUI/BusVm.qml" 2>&1 | grep -E "^(PASS|FAIL)|rror"
exit "${PIPESTATUS[0]}"
