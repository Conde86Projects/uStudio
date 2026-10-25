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
        function recentes() {
            return "/casa/MeuApp|MeuApp|1\n/casa/Velho|Velho|0";
        }
        function podar() { return "ok|1 removidos"; }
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
        aoDispositivos: function() { ponteFalsa.chamadas = ponteFalsa.chamadas.concat(["disp"]); }
        aoAjustes: function() { ponteFalsa.chamadas = ponteFalsa.chamadas.concat(["ajustes"]); }
        aoAmbiente: function() { ponteFalsa.chamadas = ponteFalsa.chamadas.concat(["amb"]); }
    }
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
        ini.aoDispositivos();
        ini.aoAjustes();
        ini.aoAmbiente();
        return ponteFalsa.chamadas.join(",");
    }
    function podarConta() { return inicioFalso.podar(); }
}
