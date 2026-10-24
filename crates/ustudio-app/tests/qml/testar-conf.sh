#!/bin/bash
# Verificação da M6.3 no motor QML real (Dispositivos/Configuracoes de verdade,
# conf falsa com valor() por campo). Uso: bash crates/ustudio-app/tests/qml/testar-conf.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-conf
mkdir -p "$SAIDA"
g++ -std=c++17 -fPIC "$AQUI/conf.cpp" -o "$SAIDA/conf" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/conf" \
    "$AQUI/ConfVm.qml" 2>&1 | grep -E "^(PASS|FAIL)|rror"
exit "${PIPESTATUS[0]}"
