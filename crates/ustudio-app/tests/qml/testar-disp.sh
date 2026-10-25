#!/bin/bash
# Verificação da M8.3 no motor QML real (Dispositivos de verdade, pontes falsas).
# Uso: bash crates/ustudio-app/tests/qml/testar-disp.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-disp
mkdir -p "$SAIDA"
g++ -std=c++17 -fPIC "$AQUI/disp.cpp" -o "$SAIDA/disp" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/disp" \
    "$AQUI/DispVm.qml" 2>&1 | grep -E "^(PASS|FAIL)|rror"
exit "${PIPESTATUS[0]}"
