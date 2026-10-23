import QtQuick 2.15

// Painel de ações (T33): lista os sinais do tipo (catálogo) e cria o handler
// vazio no arquivo via `SetHandler` — o código o usuário escreve depois
// (editor de código chega no M3). Repetir é ok sem gravar (idempotente).
Column {
    id: acoes
    spacing: 4

    property var ponte: null
    property var camada: null
    // Painel Propriedades: o Desfazer grava o que estiver digitado antes.
    property var propriedades: null

    Text {
        text: "Ações"
        font.bold: true
        color: "white"
    }

    Rectangle {
        width: acoes.width
        height: 30
        color: "#3a3a3a"
        border.color: "#555555"
        Text {
            anchors.centerIn: parent
            text: "Desfazer"
            color: "white"
        }
        MouseArea {
            anchors.fill: parent
            onClicked: {
                // O que está digitado e não gravou entra antes de desfazer.
                if (propriedades) propriedades.gravarPendentes();
                var r = ponte.desfazer();
                print("DESFAZER: " + r);
                if (r.indexOf("ok|") !== 0) {
                    camada.mensagem = r;
                    return;
                }
                // Reseleciona após recarregar (o objeto pode ter sumido).
                camada.pendente = camada.chaveSel;
                camada.mensagem = "Desfeito em " + r.split("|")[1] + ".";
            }
        }
    }

    Text {
        width: acoes.width
        visible: !camada || camada.chaveSel === ""
        text: "Selecione um objeto no canvas ou na árvore."
        wrapMode: Text.WordWrap
        color: "white"
        opacity: 0.7
    }

    function linhas() {
        if (!ponte || !camada || camada.chaveSel === "") return [];
        var bruto = ponte.sinais(camada.chaveSel).split("\n");
        var saida = [];
        for (var i = 0; i < bruto.length; i++) {
            if (bruto[i] === "" || bruto[i].indexOf("erro: ") === 0) continue;
            saida.push(bruto[i]);
        }
        return saida;
    }

    Text {
        width: acoes.width
        visible: camada && camada.chaveSel !== "" && acoes.linhas().length === 0
        text: "Este tipo não tem sinais no catálogo."
        wrapMode: Text.WordWrap
        color: "white"
        opacity: 0.7
    }

    Repeater {
        model: acoes.linhas()
        delegate: Rectangle {
            width: acoes.width
            height: 30
            color: "#3a3a3a"
            border.color: "#555555"
            Text {
                anchors.centerIn: parent
                text: "Ao " + modelData + "…"
                color: "white"
            }
            MouseArea {
                anchors.fill: parent
                onClicked: {
                    var r = ponte.adicionar_acao(camada.chaveSel, modelData);
                    print("AÇÃO: " + r);
                    if (r.indexOf("ok|") !== 0) {
                        camada.mensagem = r;
                        return;
                    }
                    camada.pendente = r.split("|")[1];
                    camada.mensagem = "Ação " + modelData + " criada (complete o código).";
                }
            }
        }
    }

    Text {
        visible: acoes.temSinal()
        text: "Navegar"
        font.bold: true
        color: "white"
    }

    // Destinos: páginas do projeto + voltar (usa o primeiro sinal).
    Repeater {
        model: acoes.destinos()
        delegate: Rectangle {
            width: acoes.width
            height: 30
            color: "#3a3a3a"
            border.color: "#555555"
            Text {
                anchors.centerIn: parent
                text: modelData === "voltar" ? "↩ Voltar" : "→ " + modelData
                color: "white"
            }
            MouseArea {
                anchors.fill: parent
                onClicked: {
                    var r = ponte.adicionar_navegar(camada.chaveSel, acoes.linhas()[0], modelData);
                    print("NAVEGAR: " + r);
                    if (r.indexOf("ok|") !== 0) {
                        camada.mensagem = r;
                        return;
                    }
                    camada.pendente = r.split("|")[1];
                    camada.mensagem = modelData === "voltar"
                        ? "Volta criada no " + acoes.linhas()[0] + "."
                        : "Navega para " + modelData + ".";
                }
            }
        }
    }

    function temSinal() {
        return camada && camada.chaveSel !== "" && acoes.linhas().length > 0;
    }

    function destinos() {
        if (!acoes.temSinal() || !ponte) return [];
        var pags = ponte.paginas.split("\n").filter(function(nome) { return nome !== ""; });
        pags.push("voltar");
        return pags;
    }
}
