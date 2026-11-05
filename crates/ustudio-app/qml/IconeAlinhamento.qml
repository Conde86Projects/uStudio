import QtQuick 2.15

// Ícone de alinhamento desenhado em traços (sem depender de fonte).
Item {

    // Tema Global: a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }
    property string qual: ""
    property color cor: estilo.textoSecundario
    readonly property bool vertical: qual.indexOf("Top") >= 0 || qual.indexOf("VCenter") >= 0
                                     || qual.indexOf("Bottom") >= 0
    width: 14
    height: 12
    Repeater {
        model: parent.vertical ? 1 : 3
        delegate: Rectangle {
            readonly property var pai: parent
            height: 2
            radius: 1
            color: pai.cor
            y: pai.vertical ? (pai.qual.indexOf("Top") >= 0 ? 0
                               : (pai.qual.indexOf("Bottom") >= 0 ? pai.height - 2 : pai.height / 2 - 1))
                            : index * 5
            width: (pai.vertical || pai.qual.indexOf("Justify") >= 0 || index === 1)
                   ? pai.width : pai.width * 0.6
            x: pai.qual.indexOf("Right") >= 0 ? pai.width - width
               : (pai.qual.indexOf("HCenter") >= 0 ? (pai.width - width) / 2 : 0)
        }
    }
    Rectangle {
        visible: parent.vertical
        anchors.fill: parent
        color: "transparent"
        border.color: parent.cor
        opacity: 0.4
    }
}
