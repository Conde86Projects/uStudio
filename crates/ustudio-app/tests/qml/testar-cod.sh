#!/bin/bash
# Painel Código (arquivos, salvar, diff, copiar) no motor QML real.
# Uso: bash crates/ustudio-app/tests/qml/testar-cod.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-cod
mkdir -p "$SAIDA"
g++ -std=c++17 -fPIC "$AQUI/cod.cpp" -o "$SAIDA/cod" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/cod" "$AQUI/CodVm.qml" 2>&1 | grep -E "^(PASS|FAIL)|rror"
exit "${PIPESTATUS[0]}"
