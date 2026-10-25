import QtQuick 2.15
import QtQuick.Controls 2.15 as QQC

// Diálogo padrão do uStudio (T0, T2, Busca, Configurações…): escurece a
// janela e mostra um cartão com título e ×, o conteúdo com rolagem quando
// não cabe e os botões de ação embaixo, à direita. A tela que o usa
// controla `visible` (abrir/fechar) e trata `pedeFechar` (× ou clique fora).
Item {
    id: dialogo
    // Tema Global: a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    visible: false
    z: 600

    property string titulo: ""
    property real largura: 440
    default property alias conteudo: corpo.data
    property alias acoes: linhaAcoes.data
    signal pedeFechar()

    Rectangle {
        anchors.fill: parent
        color: estilo.sombra
        opacity: 0.55
        MouseArea {
            anchors.fill: parent
            onClicked: dialogo.pedeFechar()
        }
    }

    Rectangle {
        id: cartao
        anchors.centerIn: parent
        width: Math.min(dialogo.largura, dialogo.width - 48)
        height: Math.min(topo.height + rolagem.contentHeight + 24 + base.height,
                         dialogo.height - 48)
        radius: 8
        color: estilo.cartao
        border.color: estilo.linha

        // O clique dentro do cartão não fecha.
        MouseArea {
            anchors.fill: parent
        }

        Item {
            id: topo
            anchors {
                left: parent.left
                right: parent.right
                top: parent.top
            }
            height: 44

            Text {
                anchors {
                    left: parent.left
                    leftMargin: 16
                    verticalCenter: parent.verticalCenter
                }
                text: dialogo.titulo
                color: estilo.textoForte
                font.bold: true
                font.pixelSize: estilo.tamanhoGrande
            }
            BotaoPlano {
                anchors {
                    right: parent.right
                    rightMargin: 8
                    verticalCenter: parent.verticalCenter
                }
                text: "×"
                corTexto: estilo.textoSecundario
                onClicked: dialogo.pedeFechar()
            }
            Rectangle {
                anchors {
                    left: parent.left
                    right: parent.right
                    bottom: parent.bottom
                }
                height: 1
                color: estilo.linha
            }
        }

        QQC.ScrollView {
            id: rolagem
            anchors {
                left: parent.left
                right: parent.right
                top: topo.bottom
                bottom: base.top
                topMargin: 12
                bottomMargin: 12
            }
            clip: true
            contentWidth: availableWidth

            Column {
                id: corpo
                x: 16
                width: rolagem.availableWidth - 32
                spacing: 10
            }
        }

        Item {
            id: base
            anchors {
                left: parent.left
                right: parent.right
                bottom: parent.bottom
            }
            height: linhaAcoes.children.length > 0 ? 52 : 0
            visible: height > 0

            Rectangle {
                anchors {
                    left: parent.left
                    right: parent.right
                    top: parent.top
                }
                height: 1
                color: estilo.linha
            }
            Row {
                id: linhaAcoes
                anchors {
                    right: parent.right
                    rightMargin: 12
                    verticalCenter: parent.verticalCenter
                }
                spacing: 8
            }
        }
    }
}
