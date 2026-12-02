#!/bin/bash
# Barra do aparelho do Canvas no motor QML real.
# Uso: bash crates/ustudio-app/tests/qml/testar-bar.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-bar
mkdir -p "$SAIDA"
g++ -std=c++17 -fPIC "$AQUI/bar.cpp" -o "$SAIDA/bar" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/bar" "$AQUI/BarVm.qml" 2>&1 | grep -E "^(PASS|FAIL)|rror"
exit "${PIPESTATUS[0]}"
