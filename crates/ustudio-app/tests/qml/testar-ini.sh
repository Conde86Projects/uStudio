#!/bin/bash
# Verificação da M7.2 no motor QML real (Inicio de verdade, pontes falsas).
# Uso: bash crates/ustudio-app/tests/qml/testar-ini.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-ini
mkdir -p "$SAIDA"
g++ -std=c++17 -fPIC "$AQUI/ini.cpp" -o "$SAIDA/ini" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/ini" \
    "$AQUI/IniVm.qml" 2>&1 | grep -E "^(PASS|FAIL)|rror"
exit "${PIPESTATUS[0]}"
