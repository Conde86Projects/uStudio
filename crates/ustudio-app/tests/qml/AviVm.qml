import QtQuick 2.15
import "../../qml" as Designer

// Cena da Central de Alertas: Avisos de verdade, ponte falsa e um alvo
// atrás (conta os cliques que vazam da gaveta para o canvas).
Item {
    id: raiz
    width: 1000
    height: 700
    property int cliquesAtras: 0
    property alias gaveta: central.gaveta

    QtObject {
        id: ponteFalsa
        property var lista: []
        property int versao: 0
        function avisos() { return lista.join("\n"); }
        function dispensar_aviso(id) {
            lista = lista.filter(function (l) { return l.split("|")[0] !== id; });
            return "ok";
        }
    }
    MouseArea {
        anchors.fill: parent
        onClicked: raiz.cliquesAtras++
    }
    Designer.Avisos {
        id: central
        anchors.fill: parent
        margemTopo: 40
        ponte: ponteFalsa
    }

    function publicar(id, nivel, texto) {
        var l = ponteFalsa.lista.slice();
        l.push(id + "|" + nivel + "|Origem|" + texto);
        ponteFalsa.lista = l;
    }
    // Chegada pelo signal da ponte.
    function chegar(id, nivel, texto) {
        publicar(id, nivel, texto);
        central.mostrar(id + "|" + nivel + "|Origem|" + texto);
    }
    // Publicado pelo Rust: só aparece ao atualizar (a cada versão).
    function atualizar() { central.atualizar(); }
    function dispensarTudo() { central.limpar(); }

    function achar(item, nome, saida) {
        for (var i = 0; i < item.children.length; i++) {
            var f = item.children[i];
            if (f.visible && f.objectName === nome) saida.push(f);
            achar(f, nome, saida);
        }
        return saida;
    }
    // "n|altura mínima|sem sobrepor|largura máxima|topo mínimo".
    function medir(nome) {
        var itens = achar(raiz, nome, []);
        var alt = 99999, larg = 0, topo = 99999, separados = true;
        var caixas = [];
        for (var i = 0; i < itens.length; i++) {
            var p = itens[i].mapToItem(raiz, 0, 0);
            alt = Math.min(alt, itens[i].height);
            larg = Math.max(larg, itens[i].width);
            topo = Math.min(topo, p.y);
            caixas.push({ y: p.y, h: itens[i].height });
        }
        for (var k = 1; k < caixas.length; k++)
            if (caixas[k].y < caixas[k - 1].y + caixas[k - 1].h) separados = false;
        return itens.length + "|" + (alt >= 30 ? "altura-ok" : "sem-altura")
            + "|" + (separados ? "separados" : "sobrepostos")
            + "|" + (larg <= 460 ? "largura-ok" : "larga-demais")
            + "|" + (topo >= 40 ? "abaixo-da-barra" : "sobre-a-barra");
    }
    function contar(nome) { return achar(raiz, nome, []).length; }
    function rolavel() {
        var r = achar(raiz, "rolagemAvisos", []);
        return r.length === 1 && r[0].contentHeight > r[0].height ? "rola" : "nao-rola";
    }
}
