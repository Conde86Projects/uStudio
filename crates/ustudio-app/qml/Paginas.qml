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
        }
    }

    Component.onCompleted: {
        atual = ponte.pagina_atual;
    }
}
