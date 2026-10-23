import QtQuick 2.15

// Storyboard (T43): mapa somente leitura das navegações (`push`/`pop`
// lidos dos handlers). Clicar na caixa abre a página; clicar no rótulo
// da seta seleciona o botão no canvas.
Item {
    id: mapa

    property var ponte: null
    property var camada: null
    property var lista: null
    property var janela: null
    property var nos: []
    property var setas: []
    property var alertas: []
    property string erro: ""

    // Caixas em fila: 170 de largura, passo 200, altura 64.
    function caixaX(i) { return 10 + i * 200; }

    function recarregar() {
        if (!ponte) return;
        var bruto = ponte.storyboard();
        if (bruto.indexOf("erro: ") === 0) {
            erro = bruto;
            nos = [];
            setas = [];
            alertas = [];
            return;
        }
        erro = "";
        var ns = [];
        var ss = [];
        var als = [];
        var linhas = bruto.split("\n");
        for (var i = 0; i < linhas.length; i++) {
            if (linhas[i] === "") continue;
            var p = linhas[i].split("|");
            if (p[0] === "pag") {
                ns.push({ nome: p[1], inicial: p[2] === "1", itens: p[3], voltar: p[4] === "1" });
            } else if (p[0] === "seta") {
                ss.push({ de: p[1], para: p[2], rotulo: p[3], chave: p[4] });
            } else if (p[0] === "alerta") {
                als.push({ tipo: p[1], texto: p[2] });
            }
        }
        // Só desenha seta entre caixas existentes (quebrada fica no alerta).
        var idx = {};
        for (var a = 0; a < ns.length; a++) idx[ns[a].nome] = a;
        var desenhadas = [];
        for (var b = 0; b < ss.length; b++) {
            if (ss[b].de in idx && ss[b].para in idx) desenhadas.push(ss[b]);
        }
        nos = ns;
        setas = desenhadas;
        alertas = als;
    }

    Component.onCompleted: recarregar()

    Connections {
        target: ponte
        function onPaginaChanged() { mapa.recarregar(); }
    }

    Rectangle {
        anchors.fill: parent
        color: "#2C001E"
    }

    Flickable {
        anchors.fill: parent
        clip: true
        contentWidth: conteudo.width
        contentHeight: conteudo.height

        Item {
            id: conteudo
            width: Math.max(mapa.width, 10 + mapa.nos.length * 200)
            height: 100 + mapa.setas.length * 16 + mapa.alertas.length * 24 + 60

        // Caixas das páginas.
        Repeater {
            model: mapa.nos
            delegate: Rectangle {
                x: mapa.caixaX(index)
                y: 10
                width: 170
                height: 64
                color: "#3a3a3a"
                border.color: modelData.inicial ? "#FFD54F" : "#555555"
                border.width: modelData.inicial ? 3 : 1
                Text {
                    x: 8
                    y: 6
                    width: parent.width - 16
                    text: (modelData.inicial ? "⌂ " : "") + modelData.nome
                    font.bold: true
                    color: "white"
                    elide: Text.ElideRight
                }
                Text {
                    x: 8
                    y: 36
                    width: parent.width - 16
                    text: modelData.itens + " itens" + (modelData.voltar ? " · ↩" : "")
                    color: "white"
                    opacity: 0.7
                    elide: Text.ElideRight
                }
                MouseArea {
                    anchors.fill: parent
                    onClicked: {
                        var r = ponte.abrir_pagina(modelData.nome);
                        print("MAPA: " + r);
                        if (r !== "ok") {
                            camada.mensagem = r;
                            return;
                        }
                        if (lista) lista.atual = modelData.nome;
                        if (janela) janela.modo = "canvas";
                    }
                }
            }
        }

        // Setas em faixas: linha horizontal + pernas até as caixas.
        Repeater {
            model: mapa.setas
            delegate: Item {
                property int faixaY: 100 + index * 16
                property real x1: mapa.caixaX(mapa.indiceDe(modelData.de)) + 85
                property real x2: mapa.caixaX(mapa.indiceDe(modelData.para)) + 85
                Rectangle {
                    x: Math.min(parent.x1, parent.x2)
                    y: parent.faixaY
                    width: Math.max(Math.abs(parent.x2 - parent.x1), 20)
                    height: 2
                    color: "#FFD54F"
                }
                Rectangle {
                    x: parent.x1 - 1
                    y: 74
                    width: 2
                    height: parent.faixaY - 74
                    color: "#FFD54F"
                }
                Rectangle {
                    x: parent.x2 - 1
                    y: 74
                    width: 2
                    height: parent.faixaY - 74
                    color: "#FFD54F"
                }
                Text {
                    x: (parent.x1 < parent.x2 ? parent.x2 - 10 : parent.x2 + 2)
                    y: parent.faixaY - 9
                    text: parent.x1 < parent.x2 ? "▶" : "◀"
                    color: "#FFD54F"
                    font.bold: true
                }
                Text {
                    x: (parent.x1 + parent.x2) / 2 - 80
                    y: parent.faixaY - 17
                    width: 160
                    text: modelData.rotulo
                    color: "white"
                    opacity: 0.85
                    elide: Text.ElideRight
                    horizontalAlignment: Text.AlignHCenter
                    MouseArea {
                        anchors.fill: parent
                        onClicked: {
                            print("MAPA: seleciona " + modelData.chave);
                            if (janela) janela.modo = "canvas";
                            camada.selecionar(modelData.chave);
                        }
                    }
                }
            }
        }

        // Alertas.
        Repeater {
            model: mapa.alertas
            delegate: Text {
                x: 10
                y: 100 + mapa.setas.length * 16 + index * 24
                width: parent.width - 20
                text: mapa.textoAlerta(modelData)
                color: modelData.tipo === "destino-quebrado" ? "#EF5350" : "#FFB74D"
                wrapMode: Text.WordWrap
            }
        }

        Text {
            visible: mapa.erro !== ""
            x: 10
            y: 100
            width: parent.width - 20
            text: mapa.erro
            color: "#EF5350"
            wrapMode: Text.WordWrap
        }
        }
    }

    function indiceDe(nome) {
        for (var i = 0; i < nos.length; i++) {
            if (nos[i].nome === nome) return i;
        }
        return 0;
    }

    function textoAlerta(a) {
        if (a.tipo === "destino-quebrado") return "⚠ destino quebrado: " + a.texto;
        if (a.tipo === "inalcancavel") return "⚠ inalcançável da inicial: " + a.texto;
        return "⚠ sem saída: " + a.texto;
    }
}
