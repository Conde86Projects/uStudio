import QtQuick 2.15

// Opção liga/desliga do uStudio: caixa de marcar e o texto ao lado; o
// clique em qualquer parte alterna e emite `alternado`.
Item {
    id: marcador
    // Tema Global: a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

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
        color: marcador.marcado ? estilo.acento : "transparent"
        border.color: marcador.marcado ? estilo.acento : (toque.containsMouse ? estilo.textoApagado : estilo.bordaCampo)
        Text {
            anchors.centerIn: parent
            visible: marcador.marcado
            text: "✓"
            color: estilo.textoForte
            font.pixelSize: estilo.tamanhoMiudo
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
        color: estilo.texto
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
