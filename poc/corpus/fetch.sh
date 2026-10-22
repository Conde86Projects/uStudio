#!/bin/bash
# T5 — baixa o corpus de apps QML reais (só leitura; fica fora do git).
# Uso: bash poc/corpus/fetch.sh   (rode na raiz do uStudio)
set -euo pipefail

AQUI=$(cd "$(dirname "$0")" && pwd)
DEST="$AQUI/apps"
mkdir -p "$DEST"

# Nº 1: uDecibel, copiado do projeto local no estado do HEAD (sem build).
if [ ! -d "$DEST/udecibel" ]; then
  mkdir -p "$DEST/udecibel"
  git -C /home/conde/Projetos/uDecibel archive HEAD | tar -x -C "$DEST/udecibel"
fi
echo "udecibel: $(git -C /home/conde/Projetos/uDecibel rev-parse --short HEAD)"

# Nº 2–6: apps.txt (<pasta> <url>), clone raso.
while read -r nome url resto; do
  case "$nome" in ''|'#'*) continue ;; esac
  if [ ! -d "$DEST/$nome" ]; then
    git clone --depth 1 "$url" "$DEST/$nome" 2>&1 | tail -n 1
  else
    echo "$nome: já existe, pulando"
  fi
done < "$AQUI/apps.txt"

echo "Corpus em $DEST:"
du -sh "$DEST"/* | sort
