#!/bin/bash
# Verificação da M8.2 no motor QML real (Storyboard de verdade, pontes falsas).
# Uso: bash crates/ustudio-app/tests/qml/testar-story.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-story
mkdir -p "$SAIDA"
g++ -std=c++17 -fPIC "$AQUI/story.cpp" -o "$SAIDA/story" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/story" \
    "$AQUI/StoryVm.qml" 2>&1 | grep -E "^(PASS|FAIL)|rror"
exit "${PIPESTATUS[0]}"
