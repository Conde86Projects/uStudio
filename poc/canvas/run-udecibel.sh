#!/bin/bash
# T6 — abre uma página do uDecibel (cópia) no qmlscene do host.
# Uso: bash poc/canvas/run-udecibel.sh [pages/MeterPage.qml] [--tema ambiance|surudark] [--gu N]
# O AudioBridge não existe no qmlscene: a página recebe bridge nulo e mostra
# os fallbacks (o Designer vai representar isso como caixa cinza na T8).
set -euo pipefail

PAGINA="pages/MeterPage.qml"
TEMA=SuruDark
GU=""
while [ $# -gt 0 ]; do
    case "$1" in
        --tema) TEMA="$2"; shift 2 ;;
        --gu) GU="$2"; shift 2 ;;
        *) PAGINA="$1"; shift ;;
    esac
done
case "$TEMA" in
    ambiance|Ambiance) TEMA=Ambiance ;;
    surudark|SuruDark) TEMA=SuruDark ;;
    *) echo "tema: ambiance|surudark"; exit 1 ;;
esac

UDECIBEL_DIR="${UDECIBEL_DIR:-/home/conde/Projetos/uDecibel}"
DEST=/tmp/ustudio-udecibel
rm -rf "$DEST"
mkdir -p "$DEST"
cp -r "$UDECIBEL_DIR/qml" "$DEST/"
cat > "$DEST/qml/Host.qml" <<EOF
import QtQuick 2.15
import Lomiri.Components 1.3

MainView {
    id: root
    applicationName: "ustudio.host"
    width: units.gu(47)
    height: units.gu(104)
    theme.name: "Lomiri.Components.Themes.$TEMA"

    PageStack {
        id: pageStack
        anchors.fill: parent
        Component.onCompleted: pageStack.push(Qt.resolvedUrl("$PAGINA"),
                                              { bridge: null, stack: pageStack })
    }
}
EOF
if [ -n "$GU" ]; then
    export GRID_UNIT_PX="$GU"
fi
echo "pagina=$PAGINA tema=$TEMA GRID_UNIT_PX=${GRID_UNIT_PX:-padrão}"
exec qmlscene --resize-to-root "$DEST/qml/Host.qml"
