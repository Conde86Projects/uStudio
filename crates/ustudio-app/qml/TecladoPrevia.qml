import QtQuick 2.15

// Teclado de tela só para ver como a página fica com ele aberto (o Canvas não
// digita nele). Fica sobre o pé da página; o clique não passa para a página.
Rectangle {
    id: teclado
    objectName: "tecladoPrevia"
    property bool escuro: true
    // Letras e comandos de cada fileira (⇧ e ⌫ ocupam uma tecla e meia).
    readonly property var fileiras: [
        ["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"],
        ["a", "s", "d", "f", "g", "h", "j", "k", "l"],
        ["⇧", "z", "x", "c", "v", "b", "n", "m", "⌫"],
        ["123", " ", ".", "↵"]
    ]
    color: escuro ? "#2A2A2A" : "#D2D4DA"

    MouseArea {
        anchors.fill: parent
    }

    Column {
        anchors.fill: parent
        anchors.margins: 4
        spacing: 4
        Repeater {
            model: teclado.fileiras
            delegate: Row {
                id: fileira
                width: parent.width
                height: (teclado.height - 8 - 12) / 4
                spacing: 4
                anchors.horizontalCenter: parent.horizontalCenter
                // Largura de cada tecla: o que sobra dividido pelos pesos.
                readonly property var pesos: modelData.map(function (t) {
                    return t === "⇧" || t === "⌫" || t === "123" || t === "↵" ? 1.5 : (t === " " ? 5 : 1);
                })
                readonly property real soma: pesos.reduce(function (a, b) { return a + b; }, 0)
                readonly property real unidade: (width - (modelData.length - 1) * 4) / Math.max(soma, 9.5)
                // As fileiras curtas ficam centradas.
                leftPadding: (width - (soma * unidade + (modelData.length - 1) * 4)) / 2
                Repeater {
                    model: modelData
                    delegate: Rectangle {
                        width: fileira.pesos[index] * fileira.unidade
                        height: fileira.height
                        radius: 5
                        color: modelData === "↵" ? "#E95420"
                             : (teclado.escuro ? (modelData.length === 1 && modelData !== " " && modelData !== "." ? "#4A4A4A" : "#3A3A3A")
                                               : (modelData.length === 1 && modelData !== " " && modelData !== "." ? "#FFFFFF" : "#BFC2C9"))
                        Text {
                            anchors.centerIn: parent
                            text: modelData === " " ? "" : modelData
                            color: modelData === "↵" ? "#FFFFFF" : (teclado.escuro ? "#EDEDED" : "#222222")
                            font.pixelSize: Math.max(10, Math.min(parent.height * 0.5, 20))
                        }
                    }
                }
            }
        }
    }
}
