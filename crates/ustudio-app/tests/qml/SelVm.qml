import QtQuick 2.15
import "../../qml" as Designer

// Cena do menu do componente: SelectionLayer real sobre uma página falsa
// marcada (Column com um Rectangle dentro) e ponte falsa que registra.
Item {
    id: raiz
    width: 400
    height: 300

    QtObject {
        id: ponteFalsa
        property var chamadas: []
        property int versao: 0
        function arvore() { return "0|us:A.qml#1|form · Column\n1|us:A.qml#2|caixa · Rectangle\n1|us:A.qml#3|entrar · Button"; }
        function mover(obj, pai, indice) {
            chamadas = chamadas.concat(["mover " + obj + " " + pai + " " + indice]);
            return "ok|" + obj + "|entrar · Button";
        }
        function descrever(c) {
            return c === "us:A.qml#1" ? "form · Column · A.qml:10" : "caixa · Rectangle · A.qml:12";
        }
        function excluir(c) {
            chamadas = chamadas.concat(["excluir " + c]);
            return "ok";
        }
    }

    Item {
        id: pagina
        anchors.fill: parent
        Column {
            objectName: "us:A.qml#1"
            x: 20
            y: 20
            width: 200
            height: 200
            Rectangle {
                objectName: "us:A.qml#2"
                width: 120
                height: 60
                color: "gray"
            }
        }
    }

    // Árvore ao lado da página (x 240): o botão direito pede o mesmo menu.
    Designer.Arvore {
        id: arv
        objectName: "arvore"
        comTitulo: false
        x: 240
        y: 20
        width: 150
        ponte: ponteFalsa
        camada: camada
        onMenuPedido: raiz.menu = "arvore:" + camada.pais().map(function (p) { return p.nome; }).join(",")
    }

    Designer.SelectionLayer {
        id: camada
        width: 230
        height: parent.height
        alvo: pagina
        ponte: ponteFalsa
        onMenuPedido: raiz.menu = camada.pais().map(function (p) { return p.nome; }).join(",")
    }

    property string menu: ""
    function estado() { return camada.chaveSel + "|" + raiz.menu; }
    function visiveis() { return arv.ocultas.filter(function (o) { return !o; }).length; }
    function selecionarCaixa() { camada.chaveSel = ""; camada.selecionar("us:A.qml#2"); return visiveis(); }
    function chamadasJ() { return ponteFalsa.chamadas.join(","); }
    function excluir() {
        var ok = camada.excluirSelecionado();
        return ok + "|" + camada.chaveSel + "|" + ponteFalsa.chamadas.join(",") + "|" + camada.mensagem;
    }
}
