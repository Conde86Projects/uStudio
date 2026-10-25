#!/bin/bash
# Verificação da M7.1 no motor QML real (Ambiente de verdade, ponte e camada
# falsas). Uso: bash crates/ustudio-app/tests/qml/testar-amb.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-amb
mkdir -p "$SAIDA"
g++ -std=c++17 -fPIC "$AQUI/amb.cpp" -o "$SAIDA/amb" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/amb" \
    "$AQUI/AmbVm.qml" 2>&1 | grep -E "^(PASS|FAIL)|rror"
exit "${PIPESTATUS[0]}"
