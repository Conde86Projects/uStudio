import QtQuick 2.15
import Lomiri.Components 1.3

// Botão plano do Designer: só o texto, com realce ao passar o mouse. Aceita
// as mesmas propriedades que os painéis usavam no Button do Lomiri (`text`,
// `font`, `color` = fundo, `onClicked`), para a troca ser direta.
Item {
    id: botao
    property alias text: rotulo.text
    property alias font: rotulo.font
    // Fundo (transparente = plano); `corTexto` é a cor da letra.
    property color color: "transparent"
    property color corTexto: estilo.texto
    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }
    // Texto alinhado à esquerda (linhas de lista) em vez de centralizado.
    property bool aEsquerda: false
    // Ação principal da tela (Criar, Ligar…): fundo laranja e letra clara.
    property bool primario: false
    signal clicked()
    signal pressAndHold()
    // Dica ao passar o mouse (botões só com ícone).
    property string dica: ""
    property bool dicaAbaixo: false
    // Botão na borda direita de um painel: a dica abre à esquerda (à
    // direita sairia do painel e ficaria cortada).
    property bool dicaEsquerda: false
    // Teclado (M38): o Tab alcança e o Enter/Espaço ativam como o clique.
    activeFocusOnTab: true
    Keys.onReturnPressed: { if (botao.enabled) botao.clicked(); }
    Keys.onSpacePressed: { if (botao.enabled) botao.clicked(); }

    implicitWidth: rotulo.implicitWidth + 16
    implicitHeight: 26
    opacity: enabled ? 1.0 : 0.4

    Rectangle {
        anchors.fill: parent
        radius: estilo.raioPequeno
        color: botao.primario
               ? (toque.pressed ? estilo.escuro(estilo.acento, 1.3) : (toque.containsMouse ? estilo.claro(estilo.acento, 1.15) : estilo.acento))
               : (toque.pressed ? estilo.claro(estilo.superficie, 1.25) : (toque.containsMouse ? estilo.superficie : botao.color))
        // Anel do teclado: mesma borda acento dos campos focados.
        border.color: botao.activeFocus ? estilo.acento : "transparent"
        border.width: botao.activeFocus ? 2 : 0
        // Transição unificada (M9.3, §6): hover/pressionado deslizam.
        Behavior on color {
            ColorAnimation {
                duration: estilo.duracaoRapida
                easing: LomiriAnimation.StandardEasing
            }
        }
    }

    Text {
        id: rotulo
        anchors.verticalCenter: parent.verticalCenter
        x: botao.aEsquerda ? 6 : (botao.width - width) / 2
        width: Math.min(implicitWidth, botao.width - 8)
        elide: Text.ElideRight
        color: botao.primario ? estilo.texto : botao.corTexto
        font.bold: botao.primario
        Behavior on color {
            ColorAnimation {
                duration: estilo.duracaoRapida
                easing: LomiriAnimation.StandardEasing
            }
        }
    }

    MouseArea {
        id: toque
        anchors.fill: parent
        hoverEnabled: true
        enabled: botao.enabled
        cursorShape: Qt.PointingHandCursor
        onClicked: botao.clicked()
        onPressAndHold: botao.pressAndHold()
    }

    Rectangle {
        visible: botao.dica !== "" && toque.containsMouse
        z: 50
        // Na barra de cima a dica desce, alinhada à direita do botão (ao
        // lado cobriria o vizinho); no trilho, abre ao lado.
        x: botao.dicaAbaixo ? botao.width - width : (botao.dicaEsquerda ? -width - 6 : botao.width + 6)
        y: botao.dicaAbaixo ? botao.height + 4 : (botao.height - height) / 2
        width: textoDica.implicitWidth + 12
        height: 24
        radius: estilo.raioPequeno
        color: estilo.cartao
        border.color: estilo.linha
        Text {
            id: textoDica
            anchors.centerIn: parent
            text: botao.dica
            color: estilo.texto
            font.pixelSize: estilo.tamanhoMiudo
        }
    }
}
