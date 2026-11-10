#!/bin/bash
# Padrões › Loja: gerar os manifestos do projeto no motor QML real.
# Uso: bash crates/ustudio-app/tests/qml/testar-pad.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-pad
mkdir -p "$SAIDA"
g++ -std=c++17 -fPIC "$AQUI/pad.cpp" -o "$SAIDA/pad" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/pad" "$AQUI/PadVm.qml" 2>&1 | grep -E "^(PASS|FAIL)|rror"
exit "${PIPESTATUS[0]}"
