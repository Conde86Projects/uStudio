#!/bin/bash
# Verificação da painel Páginas no motor QML real (ponte falsa).
# Uso: bash crates/ustudio-app/tests/qml/testar-pag.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-pag
mkdir -p "$SAIDA"
g++ -std=c++17 -fPIC "$AQUI/pag.cpp" -o "$SAIDA/pag" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/pag" \
    "$AQUI/PagVm.qml" 2>&1 | grep -E "^(PASS|FAIL)|rror"
exit "${PIPESTATUS[0]}"
