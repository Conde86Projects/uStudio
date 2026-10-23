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

    Text {
        visible: comTitulo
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
                         texto: p.slice(2).join("|") });
        }
        return saida;
    }

    Repeater {
        model: camada ? nos(ponte.versao) : []
        delegate: Button {
            x: (modelData.prof * 14) + 4
            width: arvore.width - x
            height: 24
            text: modelData.texto.split(" · ")[0]
            font.bold: camada && camada.chaveSel === modelData.chave
            onClicked: {
                if (camada && camada.selecionar(modelData.chave)) {
                    print("ÁRVORE: " + modelData.chave);
                }
            }
        }
    }
}
