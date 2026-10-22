import QtQuick 2.15
import Lomiri.Components 1.3

// Paleta da T10: uma peça "Botão". Arrastar solta um fantasma que segue o
// mouse; soltar sobre a página chama a casca com as coordenadas.
Column {
    id: paleta
    property var casca: null
    // A peça arrastável (o auto-teste do arrasto parte dela).
    property alias peca: peca
    spacing: units.gu(1)

    Label {
        text: "Paleta"
        font.bold: true
    }

    Rectangle {
        id: peca
        width: paleta.width
        height: units.gu(8)
        color: "#3a3a3a"
        border.color: "#555555"

        Row {
            anchors {
                left: parent.left
                right: parent.right
                verticalCenter: parent.verticalCenter
                margins: units.gu(1)
            }
            spacing: units.gu(1)

            Rectangle {
                width: units.gu(4)
                height: units.gu(4)
                anchors.verticalCenter: parent.verticalCenter
                color: "#E95420"
            }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                text: "Botão"
                color: "white"
            }
        }

        MouseArea {
            anchors.fill: parent
            // Quanto o mouse andou desde o clique (diagnóstico do arrasto).
            property real x0: 0
            property real y0: 0
            onPressed: {
                x0 = mouse.x;
                y0 = mouse.y;
                casca.iniciarArrasto(peca, mouse.x, mouse.y);
            }
            onPositionChanged: casca.moverArrasto(peca, mouse.x, mouse.y)
            onReleased: {
                var andou = Math.round(Math.abs(mouse.x - x0) + Math.abs(mouse.y - y0));
                print("ARRASTO: soltou após andar " + andou + " px");
                if (andou < units.gu(1)) {
                    casca.cancelarArrasto("Segure a peça e arraste até a página (só clicar não insere)");
                    return;
                }
                casca.terminarArrasto(peca, mouse.x, mouse.y);
            }
        }
    }
}
