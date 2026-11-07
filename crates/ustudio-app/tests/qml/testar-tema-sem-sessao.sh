#!/bin/bash
# Sem sessão de edição, nenhum nome de tema pode vazar string de erro
# (o Início registrava `Theme not found: "...erro: sessão de edição
# ausente"`). Roda o app de verdade sem janela e cobra silêncio.
# Uso: bash crates/ustudio-app/tests/qml/testar-tema-sem-sessao.sh
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd)
RAIZ=$(cd "$AQUI/../../../.." && pwd)
SAIDA=${TMPDIR:-/tmp}/ustudio-teste-tema-sem-sessao
rm -rf "$SAIDA"
mkdir -p "$SAIDA/casa"
echo "compilando o app"
cargo build -q -p ustudio-app
BIN="$RAIZ/target/debug/ustudio-app"
echo "rodando sem sessão"
if ! HOME="$SAIDA/casa" QT_QPA_PLATFORM=offscreen timeout 120 "$BIN" \
    --captura="$SAIDA/t1.png" > "$SAIDA/saida.log" 2>&1; then
    echo "FAIL sem-sessao: o app não terminou (código $?)"
    tail -n 5 "$SAIDA/saida.log"
    exit 1
fi
if grep -q "Theme not found" "$SAIDA/saida.log"; then
    echo "FAIL sem-sessao: vazou nome de tema com erro:"
    grep "Theme not found" "$SAIDA/saida.log" | head -3
    exit 1
fi
if [ ! -s "$SAIDA/t1.png" ]; then
    echo "FAIL sem-sessao: sem captura do Início"
    exit 1
fi
echo "PASS sem-sessao: Início sem sessão não registra Theme not found"
