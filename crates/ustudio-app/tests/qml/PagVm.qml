import QtQuick 2.15
import "../../qml" as Designer

// Cena do painel Páginas: Paginas real, ponte falsa que anota as chamadas.
Item {
    id: raiz
    width: 260
    height: 400
    QtObject {
        id: ponteFalsa
        property string paginas: "LoginPage.qml\nSobre.qml\n"
        property string pagina_atual: "LoginPage.qml"
        property string pagina_inicial: "LoginPage.qml"
        function marcar_inicial(n) { anotar("inicial " + n); pagina_inicial = n; return "ok"; }
        property var chamadas: []
        function anotar(c) { chamadas = chamadas.concat([c]); }
        function abrir_pagina(n) { anotar("abrir_pagina " + n); return "ok"; }
        function duplicar_pagina(n) { anotar("duplicar " + n); return "ok|LoginPageCopia.qml"; }
        function quem_abre(n) { return n === "Sobre.qml" ? "LoginPage.qml" : ""; }
        function apagar_pagina(n) { anotar("apagar " + n); return "ok|LoginPage.qml"; }
        function renomear_componente(n, novo) { anotar("renomear " + n + " " + novo); return "ok|" + novo + ".qml"; }
        function componentes_projeto() { return "Cartao.qml\nRodape.qml"; }
        function componente(acao, n) {
            if (acao === "quem_usa") return n === "Cartao.qml" ? "LoginPage.qml" : "";
            anotar(acao + " " + n);
            if (acao === "duplicar") return "ok|" + n.replace(".qml", "Copia.qml");
            return acao === "apagar" ? "ok|LoginPage.qml" : (acao === "criar" ? "ok|" + n + ".qml" : "ok|" + n);
        }
    }
    Designer.Estilo { id: estilo }
    Designer.Paginas {
        id: painel
        width: 240
        ponte: ponteFalsa
    }
    function estado() {
        var c = ponteFalsa.chamadas;
        ponteFalsa.chamadas = [];
        return c.join(",") + "|" + painel.atual + "|" + painel.erro;
    }
    // Quais ⌂ estão na cor de destaque (a página inicial).
    function iniciais() {
        var saida = [];
        function andar(item) {
            for (var i = 0; i < item.children.length; i++) {
                var f = item.children[i];
                if (String(f.objectName).indexOf("inicial:") === 0 && f.corTexto === estilo.acento)
                    saida.push(f.objectName.slice(8));
                andar(f);
            }
        }
        andar(painel);
        return saida.join(",");
    }
}
