import QtQuick 2.15

// Seção de uma coluna do Designer: cabeçalho que dobra (▾ aberta, ▸
// dobrada), selo opcional à direita (ex.: número de avisos) e o painel
// dentro. Dobrada, ocupa só o cabeçalho.
Column {
    id: secao
    property string titulo: ""
    property string selo: ""
    property bool aberto: true
    default property alias conteudo: corpo.data

    Rectangle {
        width: secao.width
        height: 30
        color: toque.containsMouse ? "#333333" : "transparent"

        // Linha fina separando uma seção da outra.
        Rectangle {
            anchors {
                left: parent.left
                right: parent.right
                top: parent.top
            }
            height: 1
            color: "#3d3d3d"
        }

        Text {
            anchors {
                left: parent.left
                leftMargin: 8
                verticalCenter: parent.verticalCenter
            }
            text: (secao.aberto ? "▾  " : "▸  ") + secao.titulo
            color: "#f0f0f0"
            font.bold: true
        }

        Text {
            anchors {
                right: parent.right
                rightMargin: 8
                verticalCenter: parent.verticalCenter
            }
            visible: secao.selo !== ""
            text: secao.selo
            color: "#f0a020"
            font.bold: true
        }

        MouseArea {
            id: toque
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: secao.aberto = !secao.aberto
        }
    }

    // Respiro lateral e embaixo do conteúdo; some quando dobrada.
    Item {
        width: secao.width
        height: secao.aberto ? corpo.height + 12 : 0
        visible: secao.aberto

        Column {
            id: corpo
            x: 8
            y: 6
            width: secao.width - 16
            spacing: 4
        }
    }
}
