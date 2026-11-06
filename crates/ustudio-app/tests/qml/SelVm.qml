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

    Designer.SelectionLayer {
        id: camada
        anchors.fill: parent
        alvo: pagina
        ponte: ponteFalsa
        onMenuPedido: raiz.menu = camada.pais().map(function (p) { return p.nome; }).join(",")
    }

    property string menu: ""
    function estado() { return camada.chaveSel + "|" + raiz.menu; }
    function excluir() {
        var ok = camada.excluirSelecionado();
        return ok + "|" + camada.chaveSel + "|" + ponteFalsa.chamadas.join(",") + "|" + camada.mensagem;
    }
}
