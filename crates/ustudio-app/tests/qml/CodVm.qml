import QtQuick 2.15
import "../../qml" as Designer

// Cena do painel Código (T3.8): arquivos do projeto, salvar, diff e
// página que abre no canvas, com ponte falsa que registra.
Item {
    id: raiz
    width: 520
    height: 560
    Designer.Estilo { id: estilo }
    Rectangle { anchors.fill: parent; color: estilo.fundo }

    QtObject {
        id: ponteFalsa
        property string pagina: "file:///tmp/estagio/Host.qml"
        property string pagina_atual: "LoginPage.qml"
        property string paginas: "LoginPage.qml\nSobre.qml"
        property var chamadas: []
        function registrar(c) { chamadas = chamadas.concat([c]); }
        function codigo_ler() { return "Page {}\n"; }
        function codigo_linha(chave) { return chave === "us:LoginPage.qml#1" ? 2 : -1; }
        function codigo_salvar(texto) { return "ok"; }
        function codigo_ler_pagina(n) { return "Item {}\n"; }
        function raiz_aberta() { return "/tmp/MeuApp"; }
        function abrir_pagina(n) { registrar("abrir " + n); return "ok"; }
        function codigo_arquivo(acao, rel, texto) {
            if (acao === "listar") return "ok|clickable.yaml\nmanifest.json\nqml/Main.qml\nqml/pages/LoginPage.qml\nqml/pages/Sobre.qml";
            if (acao === "ler") return "ok|builder: pure-qml-cmake\n";
            registrar(acao + " " + rel + " " + texto.replace(/\n/g, "⏎"));
            return acao === "diff" ? "ok|+# nota" : "ok|";
        }
    }
    QtObject {
        id: camadaFalsa
        property string chaveSel: ""
        property string mensagem: ""
        property string pendente: ""
    }
    Designer.Codigo {
        id: codigo
        anchors.fill: parent
        ponte: ponteFalsa
        camada: camadaFalsa
    }
    function chamadas() { return ponteFalsa.chamadas.join(","); }
    function estado() {
        return codigo.relAtual() + "|" + (codigo.vendoDiff ? "diff:" + codigo.diff : "texto");
    }
    function achar(item, nome) {
        for (var i = 0; i < item.children.length; i++) {
            var f = item.children[i];
            if (f.visible && (f.objectName === nome || f.text === nome)) return f;
            var r = achar(f, nome);
            if (r) return r;
        }
        return null;
    }
    function centro(nome) {
        var f = achar(codigo, nome);
        if (!f) return "-1,-1";
        var p = f.mapToItem(raiz, f.width / 2, f.height / 2);
        return Math.round(p.x) + "," + Math.round(p.y);
    }
    function procurar(item, nome) {
        for (var i = 0; i < item.children.length; i++) {
            var f = item.children[i];
            if (f.objectName === nome) return f;
            var r = procurar(f, nome);
            if (r) return r;
        }
        return null;
    }
    // Mostra outra página (lerPagina) ou volta à aberta (ler).
    function lerOutra(n) { return codigo.lerPagina(n) ? "ok" : "erro"; }
    function voltar() { return codigo.ler() ? "ok" : "erro"; }
    function trocarSel(c) { camadaFalsa.chaveSel = c; return "ok"; }
    function linhaSel() { return codigo.linhaSel; }
    function linhaPiscada() { return codigo.linhaPiscada; }
    function destaque() {
        var f = procurar(codigo, "destaqueLinha");
        return f ? (f.visible ? "visivel" : "oculto") : "ausente";
    }
}
