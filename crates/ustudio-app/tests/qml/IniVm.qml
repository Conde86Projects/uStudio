import QtQuick 2.15
import "../../qml" as Designer

// Cena da M7.2: Inicio real, pontes falsas. Prova que a tela lista os
// recentes, abre o válido, recusa o apagado sem travar e chama os atalhos.
Item {
    id: raiz
    width: 640
    height: 560

    QtObject {
        id: inicioFalso
        property var lixo: []
        function lixeira(c) {
            lixo = lixo.concat([c]);
            return c === "/casa/MeuApp" ? "ok" : "erro: o projeto está aberto no Designer: abra outro antes";
        }
        function recentes() {
            return "/casa/MeuApp|MeuApp|1\n/casa/Velho|Velho|0";
        }
    }
    QtObject {
        id: ponteFalsa
        property var chamadas: []
        function abrir_projeto(caminho) {
            var l = chamadas.slice();
            l.push(caminho);
            chamadas = l;
            if (caminho === "/casa/MeuApp") return "ok|Inicial.qml";
            return "erro: pasta sem clickable.yaml: abra a raiz do app";
        }
        function pastas(c) {
            if (c === "" || c === "/casa") return "ok|/casa|MeuApp|Velho";
            if (c === "/casa/MeuApp") return "ok|/casa/MeuApp|qml";
            return "erro: pasta não encontrada: " + c;
        }
    }
    QtObject {
        id: camadaFalsa
        property string mensagem: ""
    }
    Designer.Inicio {
        id: ini
        anchors.fill: parent
        ponte: ponteFalsa
        inicio: inicioFalso
        camada: camadaFalsa
        aoNovo: function() { ponteFalsa.chamadas = ponteFalsa.chamadas.concat(["novo"]); }
        aoAmbiente: function() { ponteFalsa.chamadas = ponteFalsa.chamadas.concat(["amb"]); }
    }
    // Lixeira: confirma, chama a ponte e fecha o diálogo; erro aparece.
    function lixeiraFluxo() {
        ini.abrir();
        ini.paraLixeira = "/casa/MeuApp";
        var aberto = ini.paraLixeira !== "";
        ini.confirmarLixeira();
        ini.paraLixeira = "/casa/Aberto";
        ini.confirmarLixeira();
        return aberto + "|" + inicioFalso.lixo.join(",") + "|" + (ini.paraLixeira === "") + "|" + ini.erro;
    }
    function urlComCerquilha() { return ini.urlDe("/casa/App#2/100%"); }
    function abrirIni() {
        ini.abrir();
        return ini.visible + "|" + ini.linhas.length;
    }
    function abrirOk() {
        ini.abrir();
        ini.abrirRecente("/casa/MeuApp", true);
        return ini.visible + "|" + ponteFalsa.chamadas.join(",");
    }
    function abrirMorto() {
        ini.abrir();
        ini.abrirRecente("/casa/Velho", false);
        return ini.visible + "|" + ini.erro;
    }
    function abrirSemYaml() {
        ini.abrir();
        ini.abrirRecente("/casa/Quebrado", true);
        return ini.visible + "|" + ini.erro;
    }
    function atalhos() {
        ponteFalsa.chamadas = [];
        ini.abrir();
        ini.aoNovo();
        ini.aoAmbiente();
        return ponteFalsa.chamadas.join(",");
    }
    // Chamadas acumuladas (o Tab+Enter da T1 cai aqui).
    function chamadasFeitas() {
        return ponteFalsa.chamadas.join(",");
    }
    function seletorAbre() {
        ini.abrir();
        ini.abrirSeletor();
        return ini.pastaAtual + "|" + ini.subpastas.length;
    }
    function seletorEntra() {
        ini.abrir();
        ini.abrirSeletor();
        ini.entrar("MeuApp");
        return ini.pastaAtual + "|" + ini.subpastas.length + "|" + ini.subpastas[0];
    }
    function seletorSobe() {
        ini.abrir();
        ini.abrirSeletor();
        ini.entrar("MeuApp");
        ini.subir();
        return ini.pastaAtual;
    }
    function seletorOk() {
        ini.abrir();
        ini.abrirSeletor();
        ini.entrar("MeuApp");
        ini.confirmarPasta();
        return ini.visible;
    }
    function seletorErro() {
        ini.abrir();
        ini.pastaAtual = "/nada";
        ini.confirmarPasta();
        return ini.visible + "|" + ini.erro;
    }
}
