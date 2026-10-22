import QtQuick 2.12
import Lomiri.Components 1.3

// T8 — caixa cinza genérica do canvas para tipos de plugin que o
// loader NÃO conseguiu carregar (ex.: o AudioBridge nativo com
// --loader off). Mostra o nome do tipo; o Designer vai tornar a
// caixa selecionável e editável (posição/tamanho) na T9.
Rectangle {
    property string typeName: "?"
    property string note: ""

    width: units.gu(30)
    height: units.gu(12)
    color: "#808080"
    border.color: "#c0c0c0"
    border.width: units.dp(1)
    opacity: 0.92

    Column {
        anchors.centerIn: parent
        spacing: units.gu(1)

        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            text: typeName
            font.bold: true
            color: "white"
        }
        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            text: note
            visible: note !== ""
            fontSize: "small"
            color: "white"
        }
    }
}
