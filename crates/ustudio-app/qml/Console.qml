import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Console (T6): cauda do log com filtro; o clique em `Arq.qml:linha`
// resolve no objeto do canvas (fluxo 9). Abas Comandos/Shell chegam depois.
Column {
    id: consola

    property var ponte
    property var cons
    property var lista
    property var codigo
    property var camada

    property bool visivel: false
    property var linhas: []

    // Fonte do log: `local` (cauda do Rodar) ou `convidado` (SSH no
    // dispositivo aberto no Emulador); `convidado` é o nome do aparelho.
    property string fonte: "local"
    property string convidado: ""

    visible: visivel
    height: visivel ? 170 : 0
    clip: true
    spacing: 2

    function atualizar() {
        if (!visivel) return;
        var r;
        if (fonte === "convidado") {
            if (convidado === "") {
                linhas = ["abra um dispositivo no Emulador para ver o log do convidado"];
                return;
            }
            r = cons.ler_convidado("200", convidado);
        } else {
            r = cons.ler("200");
        }
        if (r.indexOf("erro: ") === 0) {
            linhas = [r];
            return;
        }
        print("CONSOLE: " + r.split("\n").length + " linhas");
        var todas = r === "" ? [] : r.split("\n");
        if (filtro.text === "") {
            linhas = todas;
        } else {
            linhas = todas.filter(function(l) { return l.indexOf(filtro.text) !== -1; });
        }
        Qt.callLater(rolarFim);
    }

    function rolarFim() {
        rolagem.contentY = Math.max(0, rolagem.contentHeight - rolagem.height);
    }

    function referencia(linha) {
        var m = linha.match(/([\w\-./]+\.qml):(\d+)/);
        return m ? { pagina: m[1].split("/").pop(), linha: m[2] } : null;
    }

    function irPara(pag, lin) {
        var r = cons.ir_para(pag, String(lin));
        print("CONSOLE: " + r);
        if (r.indexOf("ok|") !== 0) {
            camada.mensagem = r;
            return;
        }
        var rp = ponte.abrir_pagina(pag);
        if (rp !== "ok") {
            camada.mensagem = rp;
            return;
        }
        lista.atual = pag;
        if (codigo.lerPagina(pag)) {
            codigo.gotoLinha(parseInt(lin, 10));
        }
        camada.selecionar(r.slice(3));
    }

    Row {
        width: parent.width
        spacing: 6
        Text {
            text: "Console"
            font.bold: true
            color: "white"
        }
        BotaoPlano {
            text: "Local"
            corTexto: consola.fonte === "local" ? "#6cb2ff" : "#e6e6e6"
            onClicked: { consola.fonte = "local"; consola.atualizar(); }
        }
        BotaoPlano {
            text: "Convidado"
            corTexto: consola.fonte === "convidado" ? "#6cb2ff" : "#e6e6e6"
            onClicked: { consola.fonte = "convidado"; consola.atualizar(); }
        }
        TextInput {
            id: filtro
            width: 200
            color: "white"
            onTextChanged: consola.atualizar()
        }
    }

    Flickable {
        id: rolagem
        width: parent.width
        height: parent.height - 30
        contentWidth: width
        contentHeight: listaColuna.height
        clip: true

        Column {
            id: listaColuna
            width: parent.width
            Repeater {
                model: linhas
                Row {
                    property string texto: modelData
                    property var ref: referencia(modelData)
                    Text {
                        width: consola.width
                        text: texto
                        color: ref ? "#E95420" : "white"
                        font.family: "monospace"
                        font.pointSize: 9
                        wrapMode: Text.Wrap
                        elide: Text.ElideRight
                    }
                    MouseArea {
                        anchors.fill: parent
                        enabled: ref !== null
                        cursorShape: Qt.PointingHandCursor
                        onClicked: consola.irPara(ref.pagina, ref.linha)
                    }
                }
            }
        }
    }

    Timer {
        interval: 1000
        repeat: true
        running: consola.visivel
        onTriggered: consola.atualizar()
    }

    onVisivelChanged: atualizar()
}
