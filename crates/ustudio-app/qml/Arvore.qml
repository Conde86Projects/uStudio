import QtQuick 2.15
import Lomiri.Components 1.3

// Árvore da página (T30): pré-ordem com recuo; clicar seleciona no canvas.
// Atualiza a cada versão (a expressão cita `ponte.versao` de propósito).
Column {
    id: arvore
    width: 220
    spacing: 2

    // Dentro de uma Secao o cabeçalho dela faz as vezes do título.
    property bool comTitulo: true
    property var ponte: null
    property var camada: null
    // Botão direito num item: seleciona e pede o menu do componente
    // (o mesmo do canvas), no ponto (x, y) de `item`.
    signal menuPedido(var item, real x, real y)

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    Text {
        visible: comTitulo
        text: "Árvore"
        font.bold: true
        color: estilo.texto
    }

    function nos(v) {
        if (!ponte) return [];
        var linhas = ponte.arvore().split("\n");
        var saida = [];
        for (var i = 0; i < linhas.length; i++) {
            if (linhas[i] === "" || linhas[i].indexOf("erro: ") === 0) continue;
            var p = linhas[i].split("|");
            saida.push({ prof: parseInt(p[0], 10), chave: p[1],
                         texto: p.slice(2).join("|") });
        }
        return saida;
    }

    Repeater {
        model: camada ? nos(ponte.versao) : []
        // Linha `id · Tipo` (sem id: `Tipo (sem id)`), recuada pelo nível.
        delegate: Rectangle {
            property bool escolhido: camada && camada.chaveSel === modelData.chave
            property var partes: modelData.texto.split(" · ")
            width: arvore.width
            height: 24
            radius: estilo.raioPequeno
            color: escolhido ? estilo.selecao : (toque.containsMouse ? estilo.superficie : "transparent")

            Text {
                anchors {
                    left: parent.left
                    leftMargin: 6 + modelData.prof * 14
                    right: parent.right
                    verticalCenter: parent.verticalCenter
                }
                text: partes[0].indexOf("(sem id)") >= 0 || partes.length < 2
                      ? partes[0] : partes[0] + " · " + partes[1]
                color: estilo.texto
                elide: Text.ElideRight
            }

            MouseArea {
                id: toque
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                onClicked: {
                    if (camada && camada.selecionar(modelData.chave)) {
                        print("ÁRVORE: " + modelData.chave);
                        if (mouse.button === Qt.RightButton) arvore.menuPedido(toque, mouse.x, mouse.y);
                    }
                }
            }
        }
    }
}
