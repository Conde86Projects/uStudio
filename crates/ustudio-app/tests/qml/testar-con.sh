#!/bin/bash
# Verificação da M7.5 no motor QML real (Console de verdade, pontes falsas).
# Uso: bash crates/ustudio-app/tests/qml/testar-con.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-con
mkdir -p "$SAIDA"
g++ -std=c++17 -fPIC "$AQUI/con.cpp" -o "$SAIDA/con" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/con" \
    "$AQUI/ConVm.qml" 2>&1 | grep -E "^(PASS|FAIL)|rror"
exit "${PIPESTATUS[0]}"
