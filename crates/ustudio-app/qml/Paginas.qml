import QtQuick 2.15
import com.ustudio.app 1.0

// Lista de páginas (T3.1): abre no canvas, ⌂ marca a inicial.
Column {
    id: paginas
    width: 220
    spacing: 4

    property var ponte
    property string atual: ""
    property string erro: ""

    Text {
        text: "Páginas"
        font.bold: true
        color: "white"
    }

    Row {
        width: parent.width
        spacing: 6
        TextInput {
            id: novaNome
            width: parent.width - 40
            color: "white"
            onAccepted: criar()
        }
        Text {
            text: "＋"
            color: "white"
            font.bold: true
            MouseArea {
                anchors.fill: parent
                onClicked: criar()
            }
        }
    }

    function criar() {
        if (novaNome.text === "") {
            paginas.erro = "Dê um nome (só letras e números).";
            return;
        }
        var r = ponte.criar_pagina(novaNome.text);
        print("PÁGINA: " + r);
        if (r.indexOf("ok|") !== 0) {
            paginas.erro = r;
            return;
        }
        paginas.erro = "";
        novaNome.text = "";
        paginas.atual = r.split("|")[1];
    }

    Text {
        visible: erro !== ""
        text: erro
        color: "red"
        wrapMode: Text.Wrap
        width: parent.width
    }

    Repeater {
        model: ponte.paginas.split("\n").filter(function(nome) { return nome !== ""; })
        delegate: Row {
            spacing: 6
            property string nome: modelData
            Text {
                text: (nome === paginas.atual ? "⌂ " : "") + nome
                font.bold: nome === paginas.atual
                color: "white"
                MouseArea {
                    anchors.fill: parent
                    onClicked: {
                        var r = ponte.abrir_pagina(nome);
                        if (r === "ok") {
                            paginas.atual = nome;
                            paginas.erro = "";
                        } else {
                            paginas.erro = r;
                        }
                    }
                }
            }
            Text {
                text: "⌂"
                opacity: 0.5
                color: "white"
                MouseArea {
                    anchors.fill: parent
                    onClicked: {
                        var r = ponte.marcar_inicial(nome);
                        paginas.erro = (r === "ok") ? "" : r;
                    }
                }
            }
            Text {
                text: "×"
                opacity: 0.5
                color: "white"
                MouseArea {
                    anchors.fill: parent
                    onClicked: {
                        var r = ponte.apagar_pagina(nome);
                        print("PÁGINA: " + r);
                        if (r.indexOf("ok|") !== 0) {
                            paginas.erro = r;
                            return;
                        }
                        paginas.erro = "";
                        paginas.atual = r.split("|")[1];
                    }
                }
            }
        }
    }

    Component.onCompleted: {
        atual = ponte.pagina_atual;
    }
}
