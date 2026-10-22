#!/bin/bash
# T8 — instrumenta uma CÓPIA do uDecibel real com o AudioBridge como caixa cinza.
# Uso: bash poc/canvas/run-instrumented.sh [--loader on|off] [--tema ambiance|surudark] [--gu N] [pagina]
#
#   --loader on  (padrão): o stub QML de poc/canvas/bridge entra via -I e a página
#                          abre ligada nele, com o Timer de 50 ms do Main.qml real.
#   --loader off: sem o stub; a página abre com bridge nulo (fallbacks, como na T6)
#                 e o harness mostra a caixa cinza genérica com o nome do tipo.
#
# O original em $UDECIBEL_DIR nunca é alterado: tudo acontece na cópia em /tmp.
set -euo pipefail

LOADER=on
PAGINA="pages/MeterPage.qml"
TEMA=SuruDark
GU=""
while [ $# -gt 0 ]; do
    case "$1" in
        --loader) LOADER="$2"; shift 2 ;;
        --tema) TEMA="$2"; shift 2 ;;
        --gu) GU="$2"; shift 2 ;;
        *) PAGINA="$1"; shift ;;
    esac
done
case "$LOADER" in
    on|off) ;;
    *) echo "loader: on|off"; exit 1 ;;
esac
case "$TEMA" in
    ambiance|Ambiance) TEMA=Ambiance ;;
    surudark|SuruDark) TEMA=SuruDark ;;
    *) echo "tema: ambiance|surudark"; exit 1 ;;
esac

REPO="$(cd "$(dirname "$0")/../.." && pwd)"
UDECIBEL_DIR="${UDECIBEL_DIR:-/home/conde/Projetos/uDecibel}"
DEST=/tmp/ustudio-instrumented
rm -rf "$DEST"
mkdir -p "$DEST"
cp -r "$UDECIBEL_DIR/qml" "$DEST/"
cp "$REPO/poc/canvas/placeholder/Placeholder.qml" "$DEST/qml/InstrumentedPlaceholder.qml"

if [ "$LOADER" = on ]; then
cat > "$DEST/qml/Host.qml" <<EOF
import QtQuick 2.12
import Lomiri.Components 1.3
import AudioBridge 1.0

MainView {
    id: root
    applicationName: "ustudio.instrumented"
    width: units.gu(47)
    height: units.gu(104)
    theme.name: "Lomiri.Components.Themes.$TEMA"

    // Fiação replicada do Main.qml real: o objeto nativo + o Timer de 50 ms.
    AudioBridge {
        id: audioBridge
    }

    Timer {
        interval: 50
        running: audioBridge.is_running
        repeat: true
        onTriggered: audioBridge.tick()
    }

    PageStack {
        id: pageStack
        anchors.fill: parent
        Component.onCompleted: pageStack.push(Qt.resolvedUrl("$PAGINA"),
                                              { bridge: audioBridge, stack: pageStack })
    }
}
EOF
else
cat > "$DEST/qml/Host.qml" <<EOF
import QtQuick 2.12
import Lomiri.Components 1.3

MainView {
    id: root
    applicationName: "ustudio.instrumented"
    width: units.gu(47)
    height: units.gu(104)
    theme.name: "Lomiri.Components.Themes.$TEMA"

    PageStack {
        id: pageStack
        anchors.fill: parent
        Component.onCompleted: pageStack.push(Qt.resolvedUrl("$PAGINA"),
                                              { bridge: null, stack: pageStack })
    }

    // Loader desligado: o tipo AudioBridge aparece como caixa cinza.
    InstrumentedPlaceholder {
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.topMargin: units.gu(1)
        anchors.leftMargin: units.gu(1)
        z: 100
        typeName: "AudioBridge"
        note: "plugin nativo ausente (loader off)"
    }
}
EOF
fi
if [ -n "$GU" ]; then
    export GRID_UNIT_PX="$GU"
fi
echo "loader=$LOADER pagina=$PAGINA tema=$TEMA GRID_UNIT_PX=${GRID_UNIT_PX:-padrão}"
if [ "$LOADER" = on ]; then
    exec qmlscene --resize-to-root -I "$REPO/poc/canvas/bridge" "$DEST/qml/Host.qml"
else
    exec qmlscene --resize-to-root "$DEST/qml/Host.qml"
fi
