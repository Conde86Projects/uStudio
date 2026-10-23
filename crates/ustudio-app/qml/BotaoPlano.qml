import QtQuick 2.15

// Botão plano do Designer: só o texto, com realce ao passar o mouse. Aceita
// as mesmas propriedades que os painéis usavam no Button do Lomiri (`text`,
// `font`, `color` = fundo, `onClicked`), para a troca ser direta.
Item {
    id: botao
    property alias text: rotulo.text
    property alias font: rotulo.font
    // Fundo (transparente = plano); `corTexto` é a cor da letra.
    property color color: "transparent"
    property color corTexto: "#e6e6e6"
    // Texto alinhado à esquerda (linhas de lista) em vez de centralizado.
    property bool aEsquerda: false
    signal clicked()

    implicitWidth: rotulo.implicitWidth + 16
    implicitHeight: 26
    opacity: enabled ? 1.0 : 0.4

    Rectangle {
        anchors.fill: parent
        radius: 4
        color: toque.pressed ? "#4a4a4a"
             : (toque.containsMouse ? "#3c3c3c" : botao.color)
    }

    Text {
        id: rotulo
        anchors.verticalCenter: parent.verticalCenter
        x: botao.aEsquerda ? 6 : (botao.width - width) / 2
        width: Math.min(implicitWidth, botao.width - 8)
        elide: Text.ElideRight
        color: botao.corTexto
    }

    MouseArea {
        id: toque
        anchors.fill: parent
        hoverEnabled: true
        enabled: botao.enabled
        cursorShape: Qt.PointingHandCursor
        onClicked: botao.clicked()
    }
}
