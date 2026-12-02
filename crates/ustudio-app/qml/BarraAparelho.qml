import QtQuick 2.15
import QtQuick.Controls 2.15 as QQC
import com.ustudio.app 1.0

// Barras flutuantes do Canvas: em cima o aparelho (nome com menu e o botão de
// girar), embaixo a moldura, o teclado, o tema e a câmera. As duas ficam sobre
// a área do aparelho e só pegam o clique nos próprios botões.
Item {
    id: barra
    objectName: "barraAparelho"
    // `janela` (main.qml) guarda aparelhoCanvas, paisagem, mostrarMoldura e
    // tecladoVisivel; a barra só liga e desliga.
    property var janela
    property var perfil: null
    property string temaBase: ""
    signal temaPedido(string base)
    signal capturaPedida()
    signal temaTelaPedido()

    Estilo {
        id: estilo
    }

    // Em cima: aparelho + girar.
    Rectangle {
        id: topo
        anchors.horizontalCenter: parent.horizontalCenter
        y: 8
        height: 32
        width: linha.width + 12
        radius: height / 2
        color: estilo.cartao
        border.color: estilo.linha

        Row {
            id: linha
            anchors.verticalCenter: parent.verticalCenter
            x: 6
            spacing: 2

            BotaoPlano {
                id: botaoAparelho
                objectName: "botaoAparelho"
                text: "▯  " + (barra.perfil ? barra.perfil.nome : Idioma.tr("Livre")) + "  ▾"
                font.bold: true
                dica: barra.perfil ? Idioma.tr("Aparelho do canvas (tamanho estimado)") : Idioma.tr("Aparelho do canvas")
                dicaAbaixo: true
                onClicked: menuAparelho.open()

                QQC.Menu {
                    id: menuAparelho
                    y: botaoAparelho.height + 8
                    background: Rectangle {
                        implicitWidth: 220
                        color: estilo.cartao
                        border.color: estilo.linha
                        radius: 4
                    }
                    delegate: QQC.MenuItem {
                        id: itemAparelho
                        contentItem: Text {
                            text: itemAparelho.text
                            color: estilo.texto
                            leftPadding: 4
                        }
                        background: Rectangle {
                            color: itemAparelho.highlighted ? estilo.superficie : "transparent"
                        }
                    }
                    Instantiator {
                        model: barra.janela ? barra.janela.perfisCanvas() : []
                        delegate: ItemMenu {
                            text: Idioma.tr(modelData.nome)
                            marcado: barra.janela.aparelhoCanvas === modelData.id
                            onTriggered: barra.janela.aparelhoCanvas = modelData.id
                        }
                        onObjectAdded: menuAparelho.insertItem(index, object)
                        onObjectRemoved: menuAparelho.removeItem(object)
                    }
                    ItemMenu {
                        text: Idioma.tr("Livre (sem moldura)")
                        marcado: barra.janela && barra.janela.aparelhoCanvas === "livre"
                        onTriggered: barra.janela.aparelhoCanvas = "livre"
                    }
                }
            }
            Rectangle {
                width: 1
                height: 18
                anchors.verticalCenter: parent.verticalCenter
                color: estilo.linha
            }
            BotaoPlano {
                objectName: "botaoGirar"
                text: "↻"
                font.pixelSize: estilo.tamanhoGrande
                enabled: barra.perfil !== null
                dica: Idioma.tr("Girar o aparelho")
                dicaAbaixo: true
                color: barra.janela && barra.janela.paisagem ? estilo.selecao : "transparent"
                onClicked: barra.janela.paisagem = !barra.janela.paisagem
            }
        }
    }

    // Embaixo: moldura, teclado, tema, câmera.
    Rectangle {
        id: base
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 8
        height: 32
        width: linhaBase.width + 12
        radius: height / 2
        color: estilo.cartao
        border.color: estilo.linha

        Row {
            id: linhaBase
            anchors.verticalCenter: parent.verticalCenter
            x: 6
            spacing: 2

            BotaoPlano {
                objectName: "botaoMoldura"
                // Sempre o mesmo ícone (o "⬚" some em fontes sem o glifo e o botão sumia):
                // sem moldura, o fundo marcado e a letra apagada dizem que está desligada.
                text: "▯"
                corTexto: barra.janela && barra.janela.mostrarMoldura ? estilo.texto : estilo.textoApagado
                font.pixelSize: estilo.tamanhoGrande
                enabled: barra.perfil !== null
                dica: Idioma.tr("Mostrar ou tirar a moldura do aparelho")
                color: barra.janela && barra.janela.mostrarMoldura ? "transparent" : estilo.selecao
                onClicked: barra.janela.mostrarMoldura = !barra.janela.mostrarMoldura
            }
            BotaoPlano {
                objectName: "botaoTeclado"
                text: "⌨"
                font.pixelSize: estilo.tamanhoGrande
                enabled: barra.perfil !== null
                dica: Idioma.tr("Mostrar o teclado na tela")
                color: barra.janela && barra.janela.tecladoVisivel ? estilo.selecao : "transparent"
                onClicked: barra.janela.tecladoVisivel = !barra.janela.tecladoVisivel
            }
            Rectangle {
                width: 1
                height: 18
                anchors.verticalCenter: parent.verticalCenter
                color: estilo.linha
            }
            BotaoPlano {
                objectName: "botaoTemaClaroEscuro"
                text: barra.temaBase === "Ambiance" ? "☀" : "☾"
                font.pixelSize: estilo.tamanhoGrande
                dica: barra.temaBase === "Ambiance" ? Idioma.tr("Tema claro: trocar para escuro") : Idioma.tr("Tema escuro: trocar para claro")
                onClicked: barra.temaPedido(barra.temaBase === "Ambiance" ? "SuruDark" : "Ambiance")
            }
            Rectangle {
                width: 1
                height: 18
                anchors.verticalCenter: parent.verticalCenter
                color: estilo.linha
            }
            BotaoPlano {
                objectName: "botaoCamera"
                text: "◉"
                font.pixelSize: estilo.tamanhoGrande
                dica: Idioma.tr("Salvar uma imagem da tela")
                onClicked: barra.capturaPedida()
            }
        }
    }
}
