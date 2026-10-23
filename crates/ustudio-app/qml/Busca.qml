import QtQuick 2.15

// Busca global (T38): Ctrl+K abre, filtra por id, tipo, texto visível,
// cor, página ou ação; escolher abre a página e seleciona o objeto.
Rectangle {
    id: busca
    anchors.fill: parent
    visible: false
    color: "#80000000"
    z: 600

    property var ponte: null
    property var camada: null
    property var lista: null

    function abrir() {
        campo.text = "";
        visible = true;
        campo.forceActiveFocus();
    }

    // "Onde é usada": abre já filtrando (o Tema chama, T39).
    function buscarPor(q) {
        campo.text = q;
        visible = true;
        campo.forceActiveFocus();
    }

    function fechar() {
        visible = false;
    }

    function resultados(q) {
        if (!ponte || q === "") return [];
        var linhas = ponte.busca(q).split("\n");
        var saida = [];
        for (var i = 0; i < linhas.length; i++) {
            if (linhas[i] === "" || linhas[i].indexOf("erro: ") === 0) continue;
            var p = linhas[i].split("|");
            if (p.length < 4) continue;
            saida.push({ pagina: p[0], chave: p[1],
                         rotulo: p.slice(2, p.length - 1).join("|"),
                         motivo: p[p.length - 1] });
        }
        return saida;
    }

    // Escolher abre a página (quando muda) e seleciona na volta do `Loader`.
    function escolher(pagina, chave) {
        var r = ponte.abrir_pagina(pagina);
        print("BUSCA: " + pagina + " " + chave + " -> " + r);
        if (r !== "ok") {
            camada.mensagem = r;
            return;
        }
        lista.atual = pagina;
        fechar();
        if (chave !== "") {
            camada.pendente = chave;
        }
    }

    MouseArea {
        anchors.fill: parent
        onClicked: busca.fechar()
    }

    Rectangle {
        width: 420
        height: 320
        anchors.centerIn: parent
        color: "#2b2b2b"
        border.color: "white"
        border.width: 2

        Column {
            anchors.fill: parent
            anchors.margins: 8
            spacing: 6

            Row {
                width: parent.width
                spacing: 8
                TextInput {
                    id: campo
                    width: parent.width - 60
                    color: "white"
                    focus: true
                    onAccepted: {
                        var r = busca.resultados(text);
                        if (r.length > 0) busca.escolher(r[0].pagina, r[0].chave);
                    }
                }
                Text {
                    text: "× fechar"
                    color: "white"
                    MouseArea {
                        anchors.fill: parent
                        onClicked: busca.fechar()
                    }
                }
            }

            Text {
                visible: campo.text !== "" && busca.resultados(campo.text).length === 0
                text: "Nada achado."
                color: "white"
                opacity: 0.7
            }

            Repeater {
                model: busca.resultados(campo.text).slice(0, 12)
                delegate: Item {
                    width: parent.width
                    height: 26
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width
                        text: (modelData.motivo + " · " + modelData.rotulo).slice(0, 60)
                        elide: Text.ElideRight
                        color: "white"
                    }
                    MouseArea {
                        anchors.fill: parent
                        onClicked: busca.escolher(modelData.pagina, modelData.chave)
                    }
                }
            }
        }
    }
}
