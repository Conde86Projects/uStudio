import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Console (T6+M8.1): Logs com filtro e fluxo 9; Comandos lista o
// registro de processos (copiar, rodar de novo, abrir pasta); Shell
// executa comandos pontuais no convidado com histórico local.
Column {
    id: consola

    property var ponte
    property var cons
    property var lista
    property var codigo
    property var camada

    property bool visivel: false
    property var linhas: []

    // Aba ativa: `logs`, `comandos` ou `shell`.
    property string aba: "logs"
    property var processos: []
    property var saidaShell: []
    property var historico: []

    // Fonte do log: `local` (cauda do Rodar) ou `convidado` (SSH no
    // dispositivo aberto no Emulador); `convidado` é o nome do aparelho.
    property string fonte: "local"
    property string convidado: ""

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    visible: visivel
    height: visivel ? 170 : 0
    clip: true
    spacing: 2

    function atualizar() {
        if (!visivel) return;
        if (aba === "comandos") { atualizarProcessos(); return; }
        if (aba === "shell") { return; }
        var r;
        if (fonte === "convidado") {
            if (convidado === "") {
                linhas = [Idioma.tr("abra um dispositivo no Emulador para ver o log do convidado")];
                return;
            }
            // SSH lento não pode prender a janela: pede e mostra quando chegar.
            pedir("convidado", "200", convidado, function(resposta) {
                mostrarLog(resposta.indexOf("ok|") === 0 ? resposta.slice(3) : resposta);
            });
            return;
        } else if (fonte === "empacotar") {
            r = cons.ler_empacotar("200");
        } else {
            r = cons.ler("200");
        }
        mostrarLog(r);
    }

    function mostrarLog(r) {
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

    function atualizarProcessos() {
        var r = cons.processos_listar("200");
        if (r.indexOf("erro: ") === 0) {
            camada.mensagem = r;
            return;
        }
        processos = r === "" ? [] : r.split("\n");
    }

    function atualizarHistorico() {
        var r = cons.shell_historico();
        historico = r === "" ? [] : r.split("\n");
    }

    function mostrarAba(nome) {
        aba = nome;
        if (nome === "comandos") { atualizarProcessos(); }
        if (nome === "shell") { atualizarHistorico(); }
        if (nome === "logs") { atualizar(); }
    }

    function rodarDeNovo(comando, pasta) {
        camada.mensagem = Idioma.tr("rodando de novo…");
        pedir("reexecutar", comando, pasta, function(r) {
            camada.mensagem = r;
            if (r.indexOf("ok|") === 0) {
                atualizarProcessos();
            }
        });
    }

    function abrirPasta(pasta) {
        var r = cons.processos_abrir_pasta(pasta);
        camada.mensagem = r;
    }

    // Atalho de automação/teste: digita e envia de uma vez.
    function digitarShell(comando) {
        entradaShell.text = comando;
        enviarShell();
    }

    function enviarShell() {
        if (convidado === "") {
            saidaShell = saidaShell.concat([Idioma.tr("abra um dispositivo no Emulador para usar o Shell")]);
            return;
        }
        if (entradaShell.text.trim() === "") {
            return;
        }
        var comando = entradaShell.text;
        pedir("shell", comando, convidado, function(r) {
            if (r.indexOf("ok|") === 0) {
                saidaShell = saidaShell.concat(["$ " + comando, r.slice(3)]);
                if (entradaShell.text === comando) {
                    entradaShell.text = "";
                }
            } else {
                saidaShell = saidaShell.concat([r]);
            }
            atualizarHistorico();
            Qt.callLater(rolarShellFim);
        });
    }

    // Trabalhos lentos (SSH, reexecutar): `tipo` → função que recebe a resposta.
    property var esperando: ({})

    function pedir(tipo, a, b, aoReceber) {
        var r = cons.pedir(tipo, a, b);
        if (r === "ocupado") {
            return;
        }
        if (r !== "ok") {
            aoReceber(r);
            return;
        }
        esperando[tipo] = aoReceber;
        receber();
    }

    function receber() {
        for (var tipo in esperando) {
            var r = cons.resultado(tipo);
            if (r !== "") {
                var f = esperando[tipo];
                delete esperando[tipo];
                f(r);
            }
        }
        sonda.running = Object.keys(esperando).length > 0;
    }

    function rolarFim() {
        rolagem.contentY = Math.max(0, rolagem.contentHeight - rolagem.height);
    }

    function rolarShellFim() {
        rolagemShell.contentY = Math.max(0, rolagemShell.contentHeight - rolagemShell.height);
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

    Rectangle {
        width: parent.width
        height: 1
        color: estilo.linha
    }

    Row {
        width: parent.width
        height: 32
        spacing: 6
        leftPadding: 10
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: Idioma.tr("Console")
            font.bold: true
            color: estilo.texto
        }
        BotaoPlano {
            anchors.verticalCenter: parent.verticalCenter
            text: Idioma.tr("Logs")
            corTexto: consola.aba === "logs" ? estilo.elo : estilo.texto
            onClicked: consola.mostrarAba("logs")
        }
        BotaoPlano {
            anchors.verticalCenter: parent.verticalCenter
            text: Idioma.tr("Comandos")
            corTexto: consola.aba === "comandos" ? estilo.elo : estilo.texto
            onClicked: consola.mostrarAba("comandos")
        }
        BotaoPlano {
            anchors.verticalCenter: parent.verticalCenter
            text: Idioma.tr("Shell")
            corTexto: consola.aba === "shell" ? estilo.elo : estilo.texto
            onClicked: consola.mostrarAba("shell")
        }
        CampoTexto {
            id: filtro
            anchors.verticalCenter: parent.verticalCenter
            width: 200
            height: 26
            exemplo: Idioma.tr("filtrar")
            visible: consola.aba === "logs"
            onTextChanged: consola.atualizar()
        }
    }

    Row {
        width: parent.width
        spacing: 6
        visible: consola.aba === "logs"
        BotaoPlano {
            text: Idioma.tr("Local")
            corTexto: consola.fonte === "local" ? estilo.elo : estilo.texto
            onClicked: { consola.fonte = "local"; consola.atualizar(); }
        }
        BotaoPlano {
            text: Idioma.tr("Convidado")
            corTexto: consola.fonte === "convidado" ? estilo.elo : estilo.texto
            onClicked: { consola.fonte = "convidado"; consola.atualizar(); }
        }
        BotaoPlano {
            text: Idioma.tr("Empacotar")
            corTexto: consola.fonte === "empacotar" ? estilo.elo : estilo.texto
            onClicked: { consola.fonte = "empacotar"; consola.atualizar(); }
        }
    }

    Flickable {
        id: rolagem
        width: parent.width
        height: parent.height - 60
        contentWidth: width
        contentHeight: listaColuna.height
        clip: true
        visible: consola.aba === "logs"

        Column {
            id: listaColuna
            width: parent.width
            Repeater {
                model: linhas
                // Item (não Row): a área de clique cobre a linha; dentro de
                // uma Row o anchors.fill era ignorado e o clique não ia.
                Item {
                    property string texto: modelData
                    property var ref: referencia(modelData)
                    width: consola.width
                    height: linhaLog.height
                    Text {
                        id: linhaLog
                        x: 10
                        width: parent.width - 20
                        text: texto
                        color: ref ? estilo.elo : estilo.texto
                        font.underline: ref !== null
                        font.family: "monospace"
                        font.pointSize: estilo.tamanhoMiudo
                        wrapMode: Text.Wrap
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

    Flickable {
        id: rolagemProc
        width: parent.width
        height: parent.height - 30
        contentWidth: width
        contentHeight: colunaProc.height
        clip: true
        visible: consola.aba === "comandos"

        Column {
            id: colunaProc
            width: parent.width
            spacing: 2
            Text {
                width: parent.width
                text: processos.length === 0 ? Idioma.tr("nenhum processo registrado ainda (rode ou rode de novo)") : ""
                color: estilo.texto
                font.pointSize: estilo.tamanhoMiudo
                visible: text !== ""
            }
            Repeater {
                model: processos
                Row {
                    width: consola.width
                    spacing: 6
                    property var partes: modelData.split("|")
                    property string estadoProc: partes.length > 4 ? partes[4] : ""
                    property string comandoProc: partes.length > 1 ? partes[1] : ""
                    property string pastaProc: partes.length > 2 ? partes[2] : ""
                    Text {
                        text: estadoProc + " · " + (partes.length > 3 ? partes[3] : "")
                        color: estadoProc === "rodando" ? estilo.elo : (estadoProc.indexOf("falhou") === 0 ? estilo.estadoCritico : estilo.texto)
                        font.family: "monospace"
                        font.pointSize: estilo.tamanhoMiudo
                    }
                    TextInput {
                        id: campoComando
                        width: 220
                        text: comandoProc
                        color: estilo.texto
                        readOnly: true
                        font.family: "monospace"
                        font.pointSize: estilo.tamanhoMiudo
                    }
                    BotaoPlano {
                        text: Idioma.tr("Copiar")
                        onClicked: { campoComando.selectAll(); campoComando.copy(); }
                    }
                    BotaoPlano {
                        text: Idioma.tr("Rodar de novo")
                        onClicked: consola.rodarDeNovo(comandoProc, pastaProc)
                    }
                    BotaoPlano {
                        text: Idioma.tr("Abrir pasta")
                        onClicked: consola.abrirPasta(pastaProc)
                    }
                }
            }
        }
    }

    Column {
        width: parent.width
        height: parent.height - 30
        spacing: 2
        visible: consola.aba === "shell"
        Flickable {
            id: rolagemShell
            width: parent.width
            height: parent.height - 60
            contentWidth: width
            contentHeight: colunaShell.height
            clip: true
            Column {
                id: colunaShell
                width: parent.width
                Repeater {
                    model: saidaShell
                    Text {
                        width: consola.width
                        text: modelData
                        color: modelData.indexOf("erro: ") === 0 ? estilo.estadoCritico : estilo.texto
                        font.family: "monospace"
                        font.pointSize: estilo.tamanhoMiudo
                        wrapMode: Text.Wrap
                    }
                }
                Repeater {
                    model: historico
                    // Item com a área de clique por cima (reusa o comando).
                    Item {
                        width: consola.width
                        height: linhaHist.height
                        Row {
                            id: linhaHist
                            x: 10
                            spacing: 6
                            Text {
                                text: "↑"
                                color: estilo.elo
                                font.pointSize: estilo.tamanhoMiudo
                            }
                            Text {
                                text: modelData
                                color: estilo.textoSecundario
                                font.family: "monospace"
                                font.pointSize: estilo.tamanhoMiudo
                            }
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: { entradaShell.text = modelData; entradaShell.focus = true; }
                        }
                    }
                }
            }
        }
        Row {
            width: parent.width
            spacing: 6
            Rectangle {
                width: parent.width - 100
                height: 28
                radius: 4
                color: estilo.campo
                border.color: entradaShell.activeFocus ? estilo.elo : estilo.bordaCampo
                TextInput {
                    id: entradaShell
                    anchors {
                        fill: parent
                        leftMargin: 8
                        rightMargin: 8
                    }
                    verticalAlignment: TextInput.AlignVCenter
                    color: estilo.texto
                    clip: true
                    selectByMouse: true
                    font.family: "monospace"
                    font.pointSize: estilo.tamanhoMiudo
                    onAccepted: consola.enviarShell()
                }
                Text {
                    anchors {
                        left: parent.left
                        leftMargin: 8
                        verticalCenter: parent.verticalCenter
                    }
                    visible: entradaShell.text === ""
                    text: Idioma.tr("comando no dispositivo (como phablet)")
                    color: estilo.textoSecundario
                    font.pointSize: estilo.tamanhoMiudo
                }
            }
            BotaoPlano {
                text: Idioma.tr("Enviar")
                onClicked: consola.enviarShell()
            }
        }
    }

    Timer {
        id: sonda
        interval: 100
        repeat: true
        onTriggered: consola.receber()
    }

    Timer {
        interval: 1000
        repeat: true
        running: consola.visivel
        onTriggered: consola.atualizar()
    }

    onVisivelChanged: atualizar()
}
