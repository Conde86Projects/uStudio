import QtQuick 2.15

// Camada de seleção da T8: cobre a página, intercepta o clique e resolve o
// item mais interno instrumentado (`objectName` "us:"). O clique é aceito
// aqui: o botão embaixo NUNCA recebe o onClicked (critério da T8).
MouseArea {
    id: selecao
    property var alvo: null
    property var ponte: null
    // Gravou no disco (a casca vigia a recarga).
    signal editou()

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

    onClicked: {
        if (!arrastando) cliqueEm(mouse.x, mouse.y);
    }

    // ---- T10: soltar da paleta -------------------------------------------
    property bool arrastando: false

    Rectangle {
        id: linhaIns
        visible: false
        height: 4
        color: "#E95420"
        z: 200
    }

    function tipoDe(item) {
        if (!temMarca(item)) return "";
        var rot = ponte.descrever(item.objectName);
        var partes = rot.split(" · ");
        return partes.length > 1 ? partes[1] : "";
    }

    function ehContem(tipo) {
        return tipo === "Column" || tipo === "ColumnLayout"
            || tipo === "Row" || tipo === "RowLayout";
    }

    // Contêiner sob o ponto: o marcado mais interno do tipo certo, senão o
    // ancestral marcado do tipo certo mais próximo (índice = fim).
    function posicaoSoltar(x, y) {
        var obj = escolher(alvo, x, y);
        var p = obj;
        while (p) {
            if (temMarca(p) && ehContem(tipoDe(p))) {
                return { pai: p, indice: indicePara(p, p.mapFromItem(selecao, x, y)) };
            }
            p = p.parent;
        }
        return null;
    }

    // Posição entre os irmãos marcados e visíveis (centro como fronteira).
    function indicePara(pai, q) {
        var filhos = [];
        for (var i = 0; i < pai.children.length; i++) {
            var f = pai.children[i];
            if (f.visible && temMarca(f) && f.width > 0 && f.height > 0) filhos.push(f);
        }
        var horizontal = tipoDe(pai).indexOf("Row") === 0;
        var n = 0;
        for (var k = 0; k < filhos.length; k++) {
            var c = horizontal ? filhos[k].x + filhos[k].width / 2
                               : filhos[k].y + filhos[k].height / 2;
            var ponto = horizontal ? q.x : q.y;
            if (ponto > c) n++;
        }
        return n;
    }

    function marcadosDe(pai) {
        var lista = [];
        for (var i = 0; i < pai.children.length; i++) {
            var f = pai.children[i];
            if (f.visible && temMarca(f) && f.width > 0 && f.height > 0) lista.push(f);
        }
        return lista;
    }

    // Ponto da fronteira do índice, em coordenadas da seleção.
    function pontoPara(pai, indice) {
        var marcados = marcadosDe(pai);
        var horizontal = tipoDe(pai).indexOf("Row") === 0;
        var lx, ly;
        if (marcados.length === 0) {
            lx = pai.width / 2;
            ly = 4;
        } else if (indice <= 0) {
            var p0 = marcados[0];
            lx = horizontal ? p0.x - 2 : p0.x + p0.width / 2;
            ly = horizontal ? p0.y + p0.height / 2 : p0.y - 2;
        } else if (indice >= marcados.length) {
            var u = marcados[marcados.length - 1];
            lx = horizontal ? u.x + u.width + 2 : u.x + u.width / 2;
            ly = horizontal ? u.y + u.height / 2 : u.y + u.height + 2;
        } else {
            var a = marcados[indice - 1];
            var b = marcados[indice];
            lx = horizontal ? (a.x + a.width + b.x) / 2 : (a.x + a.width / 2 + b.x + b.width / 2) / 2;
            ly = horizontal ? (a.y + a.height / 2 + b.y + b.height / 2) / 2 : (a.y + a.height + b.y) / 2;
        }
        return selecao.mapFromItem(pai, lx, ly);
    }

    function atualizarLinha(x, y) {
        var pos = posicaoSoltar(x, y);
        if (!pos) {
            linhaIns.visible = false;
            return null;
        }
        var horizontal = tipoDe(pos.pai).indexOf("Row") === 0;
        var gp = pontoPara(pos.pai, pos.indice);
        var top = selecao.mapFromItem(pos.pai, 0, 0);
        if (horizontal) {
            linhaIns.width = 4;
            linhaIns.height = pos.pai.height;
            linhaIns.x = gp.x;
            linhaIns.y = top.y;
        } else {
            linhaIns.width = pos.pai.width;
            linhaIns.height = 4;
            linhaIns.x = top.x;
            linhaIns.y = gp.y;
        }
        linhaIns.visible = true;
        return pos;
    }

    function esconderLinha() {
        linhaIns.visible = false;
    }

    function soltarEm(x, y) {
        var pos = atualizarLinha(x, y);
        linhaIns.visible = false;
        if (!pos) {
            var sob = escolher(alvo, x, y);
            var nome = sob ? ponte.descrever(sob.objectName) : "nada marcado";
            print("SOLTAR: sem contêiner em " + Math.round(x) + "," + Math.round(y) + " — sob o mouse: " + nome);
            ponte.rotulo = "Solte dentro de uma Column ou Row (sob o mouse: " + nome + ")";
            return false;
        }
        var r = ponte.inserir_botao(pos.pai.objectName, pos.indice);
        print("SOLTAR: " + r);
        if (r.indexOf("ok|") !== 0) return false;
        editou();
        var partes = r.split("|");
        ponte.chave = partes[1];
        ponte.rotulo = partes[2];
        return true;
    }
}
