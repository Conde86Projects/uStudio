import QtQuick 2.15

// Opção liga/desliga do uStudio: caixa de marcar e o texto ao lado; o
// clique em qualquer parte alterna e emite `alternado`.
Item {
    id: marcador
    property bool marcado: false
    property alias text: rotulo.text
    signal alternado()

    implicitWidth: caixa.width + 8 + rotulo.implicitWidth
    implicitHeight: 26

    Rectangle {
        id: caixa
        anchors.verticalCenter: parent.verticalCenter
        width: 16
        height: 16
        radius: 3
        color: marcador.marcado ? "#2f6db5" : "transparent"
        border.color: marcador.marcado ? "#2f6db5" : (toque.containsMouse ? "#888888" : "#5a5a5a")
        Text {
            anchors.centerIn: parent
            visible: marcador.marcado
            text: "✓"
            color: "#ffffff"
            font.pixelSize: 12
            font.bold: true
        }
    }

    Text {
        id: rotulo
        anchors {
            left: caixa.right
            leftMargin: 8
            verticalCenter: parent.verticalCenter
        }
        color: "#e6e6e6"
    }

    MouseArea {
        id: toque
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            marcador.marcado = !marcador.marcado;
            marcador.alternado();
        }
    }
}
