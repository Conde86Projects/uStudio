#!/bin/bash
# Ficha da Paleta (passar o mouse numa peça) no motor QML real.
# Uso: bash crates/ustudio-app/tests/qml/testar-pal.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-pal
mkdir -p "$SAIDA"
g++ -std=c++17 -fPIC "$AQUI/pal.cpp" -o "$SAIDA/pal" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/pal" "$AQUI/PalVm.qml" 2>&1 | grep -E "^(PASS|FAIL)|rror"
exit "${PIPESTATUS[0]}"
