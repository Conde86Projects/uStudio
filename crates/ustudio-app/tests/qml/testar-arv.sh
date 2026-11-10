#!/bin/bash
# Árvore (recolher/expandir, recolhidos que voltam do disco) no motor QML real.
# Uso: bash crates/ustudio-app/tests/qml/testar-arv.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-arv
mkdir -p "$SAIDA"
g++ -std=c++17 -fPIC "$AQUI/arv.cpp" -o "$SAIDA/arv" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/arv" "$AQUI/ArvVm.qml" 2>&1 | grep -E "^(PASS|FAIL)|rror"
exit "${PIPESTATUS[0]}"
