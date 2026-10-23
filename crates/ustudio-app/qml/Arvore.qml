import QtQuick 2.15

// Árvore da página (T30): pré-ordem com recuo; clicar seleciona no canvas.
// Atualiza a cada versão (a expressão cita `ponte.versao` de propósito).
Column {
    id: arvore
    width: 220
    spacing: 2

    property var ponte: null
    property var camada: null

    Text {
        text: "Árvore"
        font.bold: true
        color: "white"
    }

    function nos(v) {
        if (!ponte) return [];
        var linhas = ponte.arvore().split("\n");
        var saida = [];
        for (var i = 0; i < linhas.length; i++) {
            if (linhas[i] === "" || linhas[i].indexOf("erro: ") === 0) continue;
            var p = linhas[i].split("|");
            saida.push({ prof: parseInt(p[0], 10), chave: p[1],
                         rotulo: p.slice(2).join("|") });
        }
        return saida;
    }

    Repeater {
        model: camada ? nos(ponte.versao) : []
        delegate: Item {
            width: arvore.width
            height: 22
            Text {
                anchors.verticalCenter: parent.verticalCenter
                x: (modelData.prof * 14) + 4
                width: parent.width - x
                text: modelData.rotulo.split(" · ")[0]
                elide: Text.ElideRight
                color: "white"
                font.bold: camada && camada.chaveSel === modelData.chave
            }
            MouseArea {
                anchors.fill: parent
                onClicked: {
                    if (camada && camada.selecionar(modelData.chave)) {
                        print("ÁRVORE: " + modelData.chave);
                    }
                }
            }
        }
    }
}
