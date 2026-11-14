import QtQuick 2.15
// Miniatura fiel de mentira: prova que o Loader do nó monta de verdade.
Rectangle {
    color: "#123456"
    Text {
        anchors.centerIn: parent
        text: "fiel"
        color: "white"
    }
    // Peça clicável marcada (como a cópia instrumentada): ganha a alça no mapa.
    Item {
        objectName: "us:A.qml#2"
        x: 20
        y: 40
        width: 60
        height: 20
    }
}
