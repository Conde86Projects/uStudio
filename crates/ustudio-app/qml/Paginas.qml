import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Lista de páginas (T3.1): abre no canvas, ⌂ marca a inicial.
Column {
    id: paginas
    width: 220
    spacing: 4

    // Dentro de uma Secao o cabeçalho dela faz as vezes do título.
    property bool comTitulo: true
    property var ponte
    property string atual: ""
    property string erro: ""

    Text {
        visible: comTitulo
        text: "Páginas"
        font.bold: true
        color: "white"
    }

    // Nova página: campo visível (com exemplo) e o `+`.
    Row {
        width: parent.width
        spacing: 4
        Rectangle {
            width: parent.width - 34
            height: 26
            radius: 4
            color: "#242424"
            border.color: novaNome.activeFocus ? "#6cb2ff" : "#444444"
            TextInput {
                id: novaNome
                anchors {
                    fill: parent
                    leftMargin: 8
                    rightMargin: 8
                }
                verticalAlignment: TextInput.AlignVCenter
                color: "#e6e6e6"
                clip: true
                selectByMouse: true
                onAccepted: criar()
            }
            Text {
                anchors {
                    left: parent.left
                    leftMargin: 8
                    verticalCenter: parent.verticalCenter
                }
                visible: novaNome.text === "" && !novaNome.activeFocus
                text: "nova página"
                color: "#8a8a8a"
            }
        }
        BotaoPlano {
            width: 30
            height: 26
            text: "+"
            font.bold: true
            onClicked: criar()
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
        // Linha da página: o nome (a aberta em azul) e as ações ⌂ e ×.
        delegate: Row {
            spacing: 2
            property string nome: modelData
            BotaoPlano {
                width: paginas.width - 60
                height: 26
                text: nome.replace(/\.qml$/, "")
                aEsquerda: true
                corTexto: nome === paginas.atual ? "#6cb2ff" : "#e6e6e6"
                font.bold: nome === paginas.atual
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
            BotaoPlano {
                width: 28
                height: 26
                text: "⌂"
                corTexto: "#9a9a9a"
                onClicked: {
                    var r = ponte.marcar_inicial(nome);
                    paginas.erro = (r === "ok") ? "" : r;
                }
            }
            BotaoPlano {
                width: 28
                height: 26
                text: "×"
                corTexto: "#9a9a9a"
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

    Component.onCompleted: {
        atual = ponte.pagina_atual;
    }
}
