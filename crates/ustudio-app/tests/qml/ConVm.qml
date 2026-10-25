import QtQuick 2.15
import "../../qml" as Designer

// Cena da M7.5: Console real, pontes falsas. Prova a troca de fonte
// local/convidado, o erro do SSH e o clique `arquivo:linha` (fluxo 9).
Item {
    id: raiz
    width: 640
    height: 200

    QtObject {
        id: consFalsa
        function ler(n) { return "Main.qml:3: algo\ntudo ok"; }
        function ler_convidado(n, d) {
            if (d === "morto") return "erro: ssh: convidado fora do ar (ligue o dispositivo)";
            return "LoginPage.qml:15: ReferenceError: x\nok convidado";
        }
        function ir_para(p, l) { return "ok|us:" + p + "#1"; }
    }
    QtObject {
        id: ponteFalsa
        function abrir_pagina(p) { return "ok"; }
    }
    QtObject {
        id: listaFalsa
        property string atual: ""
    }
    QtObject {
        id: codigoFalso
        function lerPagina(p) { return true; }
        function gotoLinha(l) { return true; }
    }
    QtObject {
        id: camadaFalsa
        property string mensagem: ""
        property string sel: ""
        function selecionar(c) { sel = c; }
    }
    Designer.Console {
        id: consola
        anchors.fill: parent
        ponte: ponteFalsa
        cons: consFalsa
        lista: listaFalsa
        codigo: codigoFalso
        camada: camadaFalsa
    }
    function abrirLocal() {
        consola.visivel = true;
        consola.fonte = "local";
        consola.atualizar();
        return consola.linhas.length;
    }
    function fonteConv() {
        consola.convidado = "fp5";
        consola.fonte = "convidado";
        consola.atualizar();
        return consola.linhas.length + "|" + consola.linhas[0];
    }
    function convSemDisp() {
        consola.convidado = "";
        consola.fonte = "convidado";
        consola.atualizar();
        return consola.linhas.length + "|" + consola.linhas[0];
    }
    function convErro() {
        consola.convidado = "morto";
        consola.fonte = "convidado";
        consola.atualizar();
        return consola.linhas.length + "|" + consola.linhas[0];
    }
    function cliqueRef() {
        consola.convidado = "fp5";
        consola.fonte = "convidado";
        consola.atualizar();
        consola.irPara("LoginPage.qml", "15");
        return camadaFalsa.mensagem + "|" + listaFalsa.atual + "|" + camadaFalsa.sel;
    }
}
