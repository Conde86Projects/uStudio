#!/bin/bash
# T6 — abre a página de exemplo no qmlscene com o Lomiri do host.
# Uso: bash poc/canvas/run-sample.sh [--tema ambiance|surudark] [--gu N]
# Copia para /tmp (o repo fica intacto); a janela usa a tela e a GPU direto.
set -euo pipefail

TEMA=SuruDark
GU=""
while [ $# -gt 0 ]; do
    case "$1" in
        --tema) TEMA="$2"; shift 2 ;;
        --gu) GU="$2"; shift 2 ;;
        *) echo "uso: run-sample.sh [--tema ambiance|surudark] [--gu N]"; exit 1 ;;
    esac
done
case "$TEMA" in
    ambiance|Ambiance) TEMA=Ambiance ;;
    surudark|SuruDark) TEMA=SuruDark ;;
    *) echo "tema: ambiance|surudark"; exit 1 ;;
esac

AQUI=$(cd "$(dirname "$0")" && pwd)
DEST=/tmp/ustudio-sample
rm -rf "$DEST"
mkdir -p "$DEST"
cp -r "$AQUI/sample/qml" "$DEST/"
sed -i "s/Lomiri.Components.Themes.SuruDark/Lomiri.Components.Themes.$TEMA/" "$DEST/qml/Main.qml"
if [ -n "$GU" ]; then
    export GRID_UNIT_PX="$GU"
fi
echo "tema=$TEMA GRID_UNIT_PX=${GRID_UNIT_PX:-padrão} ($DEST/qml/Main.qml)"
exec qmlscene --resize-to-root "$DEST/qml/Main.qml"
