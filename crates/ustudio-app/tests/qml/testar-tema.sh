#!/bin/bash
# Painel de Tema (cores do app no claro e no escuro) no motor QML real.
# Uso: bash crates/ustudio-app/tests/qml/testar-tema.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-tema
mkdir -p "$SAIDA"
g++ -std=c++17 -fPIC "$AQUI/tema.cpp" -o "$SAIDA/tema" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/tema" "$AQUI/TemaVm.qml" 2>&1 | grep -E "^(PASS|FAIL)|rror"
exit "${PIPESTATUS[0]}"
