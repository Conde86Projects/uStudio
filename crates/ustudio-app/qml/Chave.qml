import QtQuick 2.15

// Interruptor do uStudio.
Rectangle {

    // Tema Global: a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }
    property bool ligado: false
    signal alternado()
    width: 34
    height: 18
    radius: 9
    color: ligado ? estilo.acento : estilo.superficie
    Rectangle {
        width: 14
        height: 14
        radius: 7
        y: 2
        x: parent.ligado ? parent.width - width - 2 : 2
        color: estilo.textoForte
        Behavior on x { NumberAnimation { duration: estilo.duracaoRapida } }
    }
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: parent.alternado()
    }
}
