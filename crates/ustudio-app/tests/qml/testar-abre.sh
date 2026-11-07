#!/bin/bash
# O app abre de verdade: compila o binário, carrega o main.qml real (sem
# janela) em cada tela e captura. Falha se o QML não carregar ou reclamar.
# Uso: bash crates/ustudio-app/tests/qml/testar-abre.sh
set -uo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
RAIZ=$(cd "$AQUI/../../../.." && pwd)
SAIDA=$(mktemp -d "${TMPDIR:-/tmp}/ustudio-teste-abre.XXXXXX")
trap 'rm -rf "$SAIDA"' EXIT
cd "$RAIZ"
cargo build -q -p ustudio-app 2>/dev/null || { echo "FAIL build"; exit 1; }
reprovado=0
for tela in designer inicio ambiente novo busca dispositivos emulador ajustes console mapa padroes cores; do
    arg="--tela=$tela"
    [ "$tela" = designer ] && arg=""
    log="$SAIDA/$tela.log"
    USTUDIO_STAGING="$SAIDA/stg" QT_QPA_PLATFORM=offscreen timeout 60 \
        ./target/debug/ustudio-app $arg --tamanho=1200x800 \
        --captura="$SAIDA/$tela.png" poc/canvas/sample >"$log" 2>&1
    queixas=$(grep -E "qrc:.*\.qml:[0-9]+|is not a type|TypeError|ReferenceError" "$log" | sort -u | head -3)
    if [ -s "$SAIDA/$tela.png" ] && [ -z "$queixas" ]; then
        echo "PASS $tela"
    else
        echo "FAIL $tela: ${queixas:-sem captura}"
        reprovado=1
    fi
done
exit "$reprovado"
