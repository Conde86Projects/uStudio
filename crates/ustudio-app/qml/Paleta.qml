import QtQuick 2.15

// Paleta (T31): peças do catálogo; arrastar solta um fantasma que segue o
// mouse e insere no canvas (a casca roteia as coordenadas até a camada).
Column {
    id: paleta
    spacing: 4

    property var ponte: null
    property var janela: null

    Text {
        text: "Paleta"
        font.bold: true
        color: "white"
    }

    Repeater {
        model: ponte ? ponte.componentes().split("\n").filter(function(l) {
            return l !== "" && l.indexOf("erro: ") !== 0;
        }) : []
        delegate: Rectangle {
            width: paleta.width
            height: 34
            color: "#3a3a3a"
            border.color: "#555555"

            property string tipo: modelData.split("|")[0]

            Text {
                anchors {
                    left: parent.left
                    right: parent.right
                    verticalCenter: parent.verticalCenter
                    margins: 6
                }
                text: modelData.split("|")[1]
                color: "white"
                elide: Text.ElideRight
            }

            MouseArea {
                anchors.fill: parent
                property real x0: 0
                property real y0: 0
                onPressed: {
                    x0 = mouse.x;
                    y0 = mouse.y;
                    var p = mapToItem(janela.contentItem, mouse.x, mouse.y);
                    janela.iniciarArrasto(parent.tipo, p.x, p.y);
                }
                onPositionChanged: {
                    var p = mapToItem(janela.contentItem, mouse.x, mouse.y);
                    janela.moverArrasto(p.x, p.y);
                }
                onReleased: {
                    var andou = Math.abs(mouse.x - x0) + Math.abs(mouse.y - y0);
                    var p = mapToItem(janela.contentItem, mouse.x, mouse.y);
                    janela.terminarArrasto(parent.tipo, p.x, p.y, andou);
                }
            }
        }
    }
}
