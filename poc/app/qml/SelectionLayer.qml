import QtQuick 2.15

// Camada de seleção da T8: cobre a página, intercepta o clique e resolve o
// item mais interno instrumentado (`objectName` "us:"). O clique é aceito
// aqui: o botão embaixo NUNCA recebe o onClicked (critério da T8).
MouseArea {
    id: selecao
    property var alvo: null
    property var ponte: null

    function temMarca(item) {
        return item && item.objectName && item.objectName.indexOf("us:") === 0;
    }

    // Item instrumentado mais interno que contém o ponto (pré-ordem reversa:
    // último filho = topo). Limite anotado: itens sobrepostos resolvem pelo
    // primeiro filho que contém o ponto, sem garantia de `z`.
    function escolher(item, x, y) {
        for (var i = item.children.length - 1; i >= 0; i--) {
            var f = item.children[i];
            if (!f || !f.visible) continue;
            var p = item.mapToItem(f, x, y);
            if (p.x >= 0 && p.y >= 0 && p.x <= f.width && p.y <= f.height) {
                var r = escolher(f, p.x, p.y);
                if (r) return r;
            }
        }
        return temMarca(item) ? item : null;
    }

    function cliqueEm(x, y) {
        if (!alvo || !ponte) return;
        var obj = escolher(alvo, x, y);
        if (obj) {
            // A chave guia o painel de cor e sobrevive ao recarregar.
            ponte.chave = obj.objectName;
            ponte.rotulo = ponte.descrever(obj.objectName);
            print("CLIQUE: " + ponte.rotulo);
        } else {
            print("CLIQUE: (vazio)");
        }
    }

    onClicked: cliqueEm(mouse.x, mouse.y)
}
