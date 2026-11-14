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
        property var prontos: ({})
        function pedir(tipo, a, b) {
            if (tipo === "convidado")
                prontos[tipo] = b === "morto" ? "erro: ssh: convidado fora do ar (ligue o dispositivo)"
                    : "ok|LoginPage.qml:15: ReferenceError: x\nok convidado";
            else if (tipo === "reexecutar") prontos[tipo] = "ok|0|oi";
            else if (tipo === "shell")
                prontos[tipo] = b === "morto" ? "erro: ssh: convidado fora do ar (ligue o dispositivo)"
                    : "ok|saida de " + a;
            return "ok";
        }
        function resultado(tipo) {
            var r = prontos[tipo] || "";
            delete prontos[tipo];
            return r;
        }
        function ir_para(p, l) { return "ok|us:" + p + "#1"; }
        function processos_listar(n) {
            return "abc|clickable desktop|/proj|3 s|rodando|\nxyz|false|/tmp|1 s|falhou (1)|quebrou";
        }
        function processos_abrir_pasta(p) { return "ok|aberta: " + p; }
        function shell_historico() { return "ls /\nuname -a"; }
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
    function abaComandos() {
        consola.visivel = true;
        consola.mostrarAba("comandos");
        return consola.processos.length + "|" + consola.aba;
    }
    function rodarDnv() {
        camadaFalsa.mensagem = "";
        consola.rodarDeNovo("echo oi", "/tmp");
        return camadaFalsa.mensagem;
    }
    function abrirPasta() {
        camadaFalsa.mensagem = "";
        consola.abrirPasta("/tmp");
        return camadaFalsa.mensagem;
    }
    function abaShell() {
        consola.mostrarAba("shell");
        return consola.historico.length + "|" + consola.aba + "|" + consola.historico[0];
    }
    function enviarOk() {
        consola.convidado = "fp5";
        consola.digitarShell("ls /");
        var s = consola.saidaShell;
        return s.length + "|" + s[s.length - 1];
    }
    function enviarErro() {
        consola.convidado = "morto";
        consola.digitarShell("ls /");
        var s = consola.saidaShell;
        return s[s.length - 1];
    }
    function shellSemDisp() {
        consola.convidado = "";
        consola.digitarShell("ls /");
        var s = consola.saidaShell;
        return s[s.length - 1];
    }
}
