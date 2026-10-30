#!/bin/bash
# Teste de interface da Central de Alertas (motor QML real, sem janela).
# Uso: bash crates/ustudio-app/tests/qml/testar-avi.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-qml
mkdir -p "$SAIDA"
g++ -std=c++17 -fPIC "$AQUI/avi.cpp" -o "$SAIDA/avi" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/avi" \
    "$AQUI/AviVm.qml" 2>&1 | grep -E "^(PASS|FAIL)|rror"
exit "${PIPESTATUS[0]}"
