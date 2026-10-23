import QtQuick 2.15
import Lomiri.Components 1.3

// PROTÓTIPO DESCARTÁVEL (#10): página de consulta. A ponte (`ponte`,
// pato como as dos painéis do Designer) devolve "ok|nome|original|
// julgamento|yin,yang,…" (linhas da base ao topo) ou "erro: …".
// Pronta para `pageStack.push(Qt.resolvedUrl("Consulta.qml"))`.
// Nada daqui vira produto sem ticket próprio.
Page {
    id: consulta
    title: "Consulta"

    property var ponte: null
    property int numero: 0
    property string nome: ""
    property string original: ""
    property string julgamento: ""
    property var linhas: []
    property string erro: ""

    function mostrar(n) {
        if (!ponte || !ponte.consultar) {
            erro = "sem ponte de consulta";
            return;
        }
        var p = String(ponte.consultar(n)).split("|");
        if (p[0] !== "ok" || p.length < 5) {
            erro = String(ponte.consultar(n));
            return;
        }
        erro = "";
        numero = n;
        nome = p[1];
        original = p[2];
        julgamento = p[3];
        linhas = p[4] === "" ? [] : p[4].split(",");
    }

    Column {
        anchors.fill: parent
        anchors.margins: 16
        spacing: 8

        Row {
            width: parent.width
            spacing: 8
            TextField {
                id: campo
                width: 80
                text: "1"
                inputMethodHints: Qt.ImhDigitsOnly
                validator: IntValidator { bottom: 1; top: 64 }
            }
            Button {
                text: "Consultar"
                onClicked: consulta.mostrar(parseInt(campo.text, 10))
            }
            Button {
                text: "Sortear"
                onClicked: consulta.mostrar(1 + Math.floor(Math.random() * 64))
            }
        }

        Text {
            visible: consulta.erro !== ""
            width: parent.width
            text: consulta.erro
            color: "red"
            wrapMode: Text.WordWrap
        }

        Text {
            text: consulta.nome !== "" ? (consulta.numero + " · " + consulta.nome) : "Escolha um hexagrama (1–64)."
            font.bold: true
            color: "white"
            wrapMode: Text.WordWrap
            width: parent.width
        }

        Text {
            visible: consulta.original !== ""
            text: consulta.original
            color: "white"
            opacity: 0.7
        }

        Text {
            visible: consulta.julgamento !== ""
            width: parent.width
            text: consulta.julgamento
            color: "white"
            wrapMode: Text.WordWrap
        }

        // As 6 linhas, da base ao topo: cheia (yang) ou partida (yin).
        Repeater {
            model: consulta.linhas
            delegate: Item {
                width: consulta.width - 32
                height: 14
                Rectangle {
                    anchors.fill: parent
                    visible: modelData === "yang"
                    color: "white"
                }
                Row {
                    anchors.fill: parent
                    spacing: parent.width * 0.2
                    visible: modelData === "yin"
                    Rectangle { width: parent.width * 0.4; height: parent.height; color: "white" }
                    Rectangle { width: parent.width * 0.4; height: parent.height; color: "white" }
                }
            }
        }
    }
}
