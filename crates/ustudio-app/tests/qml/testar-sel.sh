#!/bin/bash
# Menu do componente (botão direito no canvas) no motor QML real.
# Uso: bash crates/ustudio-app/tests/qml/testar-sel.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-sel
mkdir -p "$SAIDA"
g++ -std=c++17 -fPIC "$AQUI/sel.cpp" -o "$SAIDA/sel" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/sel" "$AQUI/SelVm.qml" 2>&1 | grep -E "^(PASS|FAIL)|rror"
exit "${PIPESTATUS[0]}"
