#!/bin/bash
# Verificação da bloco Dados do painel no motor QML real (ponte falsa).
# Uso: bash crates/ustudio-app/tests/qml/testar-dados.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-dados
mkdir -p "$SAIDA"
g++ -std=c++17 -fPIC "$AQUI/dados.cpp" -o "$SAIDA/dados" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/dados" \
    "$AQUI/DadosVm.qml" 2>&1 | grep -E "^(PASS|FAIL)|rror"
exit "${PIPESTATUS[0]}"
