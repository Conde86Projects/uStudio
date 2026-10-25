import QtQuick 2.15
import "../../qml" as Designer

// Cena da M8.2: Storyboard de verdade, pontes falsas. Prova a fila
// padrão (golden antes), o arrasto (golden depois, setas sobrevivem),
// a miniatura fiel contra a caixa e o clique que abre a página.
Item {
    id: raiz
    width: 640
    height: 480

    QtObject {
        id: ponteFalsa
        signal paginaChanged
        function storyboard() {
            return "pag|A.qml|1|3|0\npag|B.qml|0|1|1\nseta|A.qml|B.qml|ir · onClicked|us:A.qml#1\nseta|B.qml|Fantasma.qml|x|us:B.qml#2\nalerta|destino-quebrado|B.qml → Fantasma.qml";
        }
        function miniatura(n) {
            return n === "A.qml" ? Qt.resolvedUrl("MiniFiel.qml") : "";
        }
        function abrir_pagina(p) { return "ok"; }
    }
    QtObject {
        id: camadaFalsa
        property string mensagem: ""
        property string sel: ""
        function selecionar(c) { sel = c; }
    }
    QtObject {
        id: listaFalsa
        property string atual: ""
    }
    QtObject {
        id: janelaFalsa
        property string modo: "mapa"
    }
    Designer.Storyboard {
        id: roteiro
        anchors.fill: parent
        ponte: ponteFalsa
        camada: camadaFalsa
        lista: listaFalsa
        janela: janelaFalsa
    }
    function contar() {
        return roteiro.nos.length + "|" + roteiro.setas.length + "|" + roteiro.alertas.length;
    }
    function posAntes() {
        return roteiro.noX("A.qml", 0) + "," + roteiro.noY("A.qml", 0);
    }
    function moverDepois() {
        roteiro.moverPara("A.qml", 120, 80);
        return roteiro.noX("A.qml", 0) + "," + roteiro.noY("A.qml", 0) + "|" + roteiro.setas.length;
    }
    function abrir() {
        roteiro.abrirPagina("A.qml");
        return listaFalsa.atual + "|" + janelaFalsa.modo;
    }
    function miniaturas() {
        return (roteiro.nos[0].mini !== "") + "|" + (roteiro.nos[1].mini === "");
    }
}
