#!/bin/bash
# Verificação da M5.1 no motor QML real (Emulador.qml de verdade, cliques de
# verdade, capturas nas duas orientações). Uso: bash crates/ustudio-app/tests/qml/testar-giro.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-giro
mkdir -p "$SAIDA"
python3 - "$SAIDA" <<'PY'
import sys
saida = sys.argv[1]
LARG, ALT = 122, 270
px = bytearray()
for y in range(ALT):
    for x in range(LARG):
        if x < LARG // 2 and y < ALT // 2:
            px += bytes((255, 0, 0))
        elif x >= LARG // 2 and y < ALT // 2:
            px += bytes((0, 255, 0))
        elif x < LARG // 2:
            px += bytes((0, 0, 255))
        else:
            px += bytes((255, 255, 0))
with open(f"{saida}/retrato.ppm", "wb") as f:
    f.write(f"P6\n{LARG} {ALT}\n255\n".encode() + bytes(px))
# Paisagem = giro horário, a mesma conta do `girar_ppm` (dx,dy)->(dy,ALT-1-dx).
fora = bytearray()
for dy in range(LARG):
    for dx in range(ALT):
        i = ((ALT - 1 - dx) * LARG + dy) * 3
        fora += px[i:i + 3]
with open(f"{saida}/paisagem.ppm", "wb") as f:
    f.write(f"P6\n{ALT} {LARG}\n255\n".encode() + bytes(fora))
print("ppms ok")
PY
g++ -std=c++17 -fPIC "$AQUI/giro.cpp" -o "$SAIDA/giro" \
    $(pkg-config --cflags --libs Qt5Quick Qt5Test Qt5Qml Qt5Gui)
QML2_IMPORT_PATH="$AQUI/stubs" QT_QPA_PLATFORM=offscreen "$SAIDA/giro" \
    "$AQUI/Giro.qml" "$SAIDA/retrato.ppm" "$SAIDA/paisagem.ppm" "$SAIDA" 2>&1 | grep -E "^(PASS|FAIL|INFO)|rror"
exit "${PIPESTATUS[0]}"
