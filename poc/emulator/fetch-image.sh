#!/bin/bash
# T11 — baixa a imagem PDK amd64 (noble/24.04) do CI da UBports.
# Uso: bash poc/emulator/fetch-image.sh [--canal noble|focal]
# A imagem (~4 GB) fica em poc/emulator/images/ (fora do git).
set -euo pipefail

CANAL=noble
while [ $# -gt 0 ]; do
    case "$1" in
        --canal) CANAL="$2"; shift 2 ;;
        *) echo "uso: $0 [--canal noble|focal]"; exit 1 ;;
    esac
done
case "$CANAL" in
    # O `main` parou de gerar a imagem PDK; o 20.04 saiu do CI.
    noble) RAMO='ubports%252F24.04-1.x' ;;
    focal) echo "a UBports não publica mais a imagem PDK do 20.04 no CI"; exit 1 ;;
    *) echo "canal: noble|focal"; exit 1 ;;
esac

REPO="$(cd "$(dirname "$0")/../.." && pwd)"
DEST="$REPO/poc/emulator/images"
mkdir -p "$DEST"
URL="https://ci.ubports.com/job/ubuntu-touch-rootfs/job/${RAMO}/lastSuccessfulBuild/artifact/ubuntu-touch-pdk-img-amd64.raw.xz"
ARQ="$DEST/ubuntu-touch-pdk-img-amd64-${CANAL}.raw.xz"

echo "canal=$CANAL"
echo "url=$URL"
if [ ! -f "$ARQ" ]; then
    wget --continue -O "$ARQ" "$URL"
fi
echo "bytes=$(stat -c%s "$ARQ")"
unxz -t "$ARQ" && echo "xz íntegro"
# Número do build para o relatório.
curl -s --max-time 20 "https://ci.ubports.com/job/ubuntu-touch-rootfs/job/${RAMO}/lastSuccessfulBuild/api/json" \
    | python3 -c 'import json,sys; d=json.load(sys.stdin); print("build=%s id=%s" % (d.get("number"), d.get("id")))'
