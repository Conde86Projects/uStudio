import QtQuick 2.15

// Editor de código (T37): texto da página aberta, salva no disco (o
// observador recarrega), pula para a linha do objeto e seleciona o objeto
// da linha do cursor. Autosave após 1,5 s parado; conflito com edição
// externa pede escolha explícita.
Column {
    id: codigo
    spacing: 4

    property var ponte: null
    property var camada: null
    property string base: ""
    property bool sujo: false
    property bool conflito: false
    // Página mostrada (o Rodar pode mostrar outra sem trocar a aberta).
    property string pagina: ""

    Text {
        text: "Código"
        font.bold: true
        color: "white"
    }

    Row {
        width: parent.width
        spacing: 8
        Text {
            text: sujo ? "● editado" : "salvo"
            color: "white"
            opacity: 0.7
        }
        Text {
            text: "Salvar"
            color: "white"
            font.bold: true
            MouseArea {
                anchors.fill: parent
                onClicked: codigo.salvar()
            }
        }
        Text {
            text: "◉ Selecionar"
            color: "white"
            MouseArea {
                anchors.fill: parent
                onClicked: codigo.selecionarDoCodigo()
            }
        }
    }

    Item {
        width: parent.width
        height: parent.height - 80
        Rectangle {
            anchors.fill: parent
            color: "#2C001E"
        }
        Flickable {
            id: vista
            anchors.fill: parent
            clip: true
        contentWidth: texto.paintedWidth
        contentHeight: texto.paintedHeight
        flickableDirection: Flickable.VerticalFlick
        TextEdit {
            id: texto
            width: vista.width
            wrapMode: TextEdit.NoWrap
            font.family: "monospace"
            color: "white"
            selectByMouse: true
            onTextChanged: {
                codigo.sujo = (text !== codigo.base);
                autoSalvar.restart();
            }
        }
        }
    }

    Text {
        width: parent.width
        visible: codigo.conflito
        text: "Mudou fora do Designer."
        wrapMode: Text.WordWrap
        color: "white"
    }

    Row {
        width: parent.width
        spacing: 8
        visible: codigo.conflito
        Text {
            text: "Salvar por cima"
            color: "white"
            font.bold: true
            MouseArea {
                anchors.fill: parent
                onClicked: {
                    codigo.conflito = false;
                    codigo.salvar();
                }
            }
        }
        Text {
            text: "Recarregar"
            color: "white"
            MouseArea {
                anchors.fill: parent
                onClicked: {
                    codigo.conflito = false;
                    codigo.ler();
                }
            }
        }
    }

    Timer {
        id: autoSalvar
        interval: 1500
        onTriggered: {
            if (codigo.sujo) codigo.salvar();
        }
    }

    Connections {
        target: ponte
        function onPaginaChanged() {
            if (codigo.sujo) {
                codigo.conflito = true;
                return;
            }
            codigo.conflito = false;
            codigo.ler();
        }
    }

    // Nome do arquivo no fim da URL (`…/qml/pages/Nome.qml`).
    function baseDaUrl(url) {
        var u = String(url);
        return u.slice(u.lastIndexOf("/") + 1);
    }

    function ler() {
        if (!ponte) return false;
        var r = ponte.codigo_ler();
        if (r.indexOf("erro: ") === 0) {
            camada.mensagem = r;
            return false;
        }
        pagina = baseDaUrl(ponte.pagina);
        base = r;
        texto.text = r;
        sujo = false;
        autoSalvar.stop();
        return true;
    }

    // Mostra outra página sem trocar a aberta (o salvar trava até voltar).
    function lerPagina(nome) {
        if (!ponte) return false;
        var r = ponte.codigo_ler_pagina(nome);
        if (r.indexOf("erro: ") === 0) {
            camada.mensagem = r;
            return false;
        }
        pagina = nome;
        base = r;
        texto.text = r;
        sujo = false;
        autoSalvar.stop();
        return true;
    }

    function salvar() {
        if (!ponte || !sujo) return true;
        if (pagina !== "" && pagina !== baseDaUrl(ponte.pagina)) {
            camada.mensagem = "Mostrando " + pagina + ": corrija no disco e abra a página.";
            return false;
        }
        var r = ponte.codigo_salvar(texto.text);
        print("CÓDIGO: " + r);
        if (r !== "ok") {
            camada.mensagem = r;
            var m = r.match(/linha (\d+)/);
            if (m) gotoLinha(parseInt(m[1], 10));
            return false;
        }
        base = texto.text;
        sujo = false;
        camada.pendente = camada.chaveSel;
        camada.mensagem = "Salvo.";
        return true;
    }

    function gotoLinha(n) {
        var t = texto.text;
        var p = 0;
        for (var i = 1; i < n && p >= 0; i++) {
            p = t.indexOf("\n", p);
            if (p >= 0) p++;
        }
        if (p < 0) p = t.length;
        texto.cursorPosition = p;
        texto.forceActiveFocus();
        var r = texto.positionToRectangle(p);
        vista.contentY = Math.max(0, r.y - 40);
    }

    // `</>`: abre a página (sempre a aberta) na linha do objeto.
    function ir_para(chave) {
        if (!ponte) return;
        if (!ler()) return;
        var linha = ponte.codigo_linha(chave);
        print("CÓDIGO: ir para " + chave + " linha " + linha);
        if (linha < 0) {
            camada.mensagem = "Fora da página atual.";
            return;
        }
        gotoLinha(linha);
    }

    // Código → clique: objeto da linha do cursor seleciona no canvas.
    function selecionarDoCodigo() {
        if (!ponte) return;
        var antes = texto.text.slice(0, texto.cursorPosition);
        var linha = antes.split("\n").length;
        var chave = ponte.codigo_objeto(linha);
        print("CÓDIGO: objeto " + chave + " na linha " + linha);
        if (chave === "") {
            camada.mensagem = "Nenhum objeto nessa linha.";
            return;
        }
        camada.selecionar(chave);
    }

    Component.onCompleted: {
        ler();
    }
}
