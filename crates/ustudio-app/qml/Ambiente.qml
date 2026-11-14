import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Verificação do ambiente (T0, #37): mostra o que falta no Linux para o
// uStudio funcionar. Não instala nada: mostra o comando (selecionável para
// copiar com Ctrl+C) e o usuário roda.
Dialogo {
    id: ambiente
    titulo: Idioma.tr("Preparando o uStudio")
    largura: 560
    onPedeFechar: fechar()

    property var ponte
    property var camada

    property var linhas: []
    property var projetos: []
    property string erro: ""
    property string resumo: ""

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    function simbolo(estado) {
        if (estado === "aviso") return "⚠";
        if (estado === "critico") return "✖";
        return "✔";
    }

    function cor(estado) {
        if (estado === "aviso") return estilo.estadoAviso;
        if (estado === "critico") return estilo.estadoCritico;
        return estilo.estadoOk;
    }

    function abrir() {
        erro = "";
        atualizar();
        visible = true;
    }

    function fechar() {
        visible = false;
    }

    // `"id|rotulo|estado|detalhe|comando"`, um por linha (vale para o
    // doctor e para a telemetria de projetos).
    function linhasDe(r) {
        var itens = [];
        var partes = r.split("\n");
        for (var i = 0; i < partes.length; i++) {
            if (partes[i] === "") continue;
            var c = partes[i].split("|");
            if (c.length < 5) continue;
            itens.push({ id: c[0], rotulo: c[1], estado: c[2], detalhe: c[3], comando: c[4] });
        }
        return itens;
    }

    // O doctor roda no fundo (docker, clickable): pede e recebe a cada 100 ms.
    function atualizar() {
        var r = ponte.verificar_pedir();
        if (r === "ocupado") {
            return;
        }
        if (r !== "ok") {
            aplicar(r);
            return;
        }
        receber();
    }

    function receber() {
        var r = ponte.verificar_resultado();
        sondaAmb.running = r === "";
        if (r !== "") {
            aplicar(r);
        }
    }

    Timer {
        id: sondaAmb
        interval: 100
        repeat: true
        onTriggered: receber()
    }

    function aplicar(r) {
        print("AMBIENTE: " + r.split("\n").length + " itens");
        if (r.indexOf("erro: ") === 0) {
            erro = r;
            linhas = [];
            resumo = "";
            return;
        }
        var itens = linhasDe(r);
        var pior = "";
        for (var i = 0; i < itens.length; i++) {
            if (itens[i].estado === "critico") pior = "critico";
            else if (itens[i].estado === "aviso") pior = pior === "critico" ? "critico" : "aviso";
            else if (pior === "") pior = "ok";
        }
        linhas = itens;
        resumo = pior;
        // Projetos abertos (M24.2): tabela por raiz; sem sessão, vazia.
        var rp = ponte.telemetria_projetos();
        if (rp.indexOf("erro: ") === 0 || rp === "") projetos = [];
        else projetos = linhasDe(rp);
    }

    // "Continuar mesmo assim": fecha; com crítico, avisa na faixa que o
    // emulador fica desabilitado (o Designer continua funcionando).
    function continuar() {
        fechar();
        if (camada && resumo === "critico") {
            camada.mensagem = Idioma.tr("Emulador desabilitado: falta item crítico (verifique o ambiente).");
        }
    }

    Text {
        objectName: "resumoAmb"
        visible: resumo !== ""
        text: resumo === "ok" ? Idioma.tr("Tudo pronto para usar.")
             : resumo === "aviso" ? Idioma.tr("Faltam itens opcionais. O uStudio funciona; alguns recursos ficam limitados.")
             : Idioma.tr("Faltam itens críticos. O Designer funciona; o que depende deles fica desabilitado.")
        color: estilo.textoSecundario
        wrapMode: Text.Wrap
        width: parent.width
    }

    Column {
        id: lista
        objectName: "linhasAmb"
        width: parent.width
        spacing: 10

        Repeater {
            model: linhas
            delegate: Row {
                width: lista.width
                spacing: 10

                Text {
                    width: 18
                    text: simbolo(modelData.estado)
                    color: cor(modelData.estado)
                    font.pixelSize: estilo.tamanhoGrande
                }
                Column {
                    width: lista.width - 28
                    spacing: 3
                    Text {
                        text: Idioma.msg(modelData.rotulo)
                        font.bold: true
                        color: estilo.texto
                        wrapMode: Text.Wrap
                        width: parent.width
                    }
                    Text {
                        text: Idioma.msg(modelData.detalhe)
                        color: estilo.textoSecundario
                        wrapMode: Text.Wrap
                        width: parent.width
                    }
                    // Comando que resolve: selecionável e com Copiar.
                    Rectangle {
                        visible: modelData.comando !== ""
                        width: parent.width
                        height: Math.max(30, comando.contentHeight + 12)
                        radius: estilo.raioPequeno
                        color: estilo.campo
                        border.color: estilo.linha
                        TextInput {
                            id: comando
                            anchors {
                                left: parent.left
                                leftMargin: 8
                                right: copiar.left
                                rightMargin: 6
                                verticalCenter: parent.verticalCenter
                            }
                            text: "$ " + modelData.comando
                            font.family: "monospace"
                            color: estilo.elo
                            readOnly: true
                            selectByMouse: true
                            wrapMode: TextInput.Wrap
                        }
                        BotaoPlano {
                            id: copiar
                            anchors {
                                right: parent.right
                                rightMargin: 2
                                verticalCenter: parent.verticalCenter
                            }
                            text: Idioma.tr("Copiar")
                            corTexto: estilo.textoSecundario
                            onClicked: {
                                Clipboard.push(modelData.comando);
                                if (camada) camada.mensagem = Idioma.tr("Comando copiado.");
                            }
                        }
                    }
                }
            }
        }
    }

    Text {
        objectName: "erroAmb"
        visible: erro !== ""
        text: Idioma.msg(erro)
        color: estilo.estadoCritico
        wrapMode: Text.Wrap
        width: parent.width
    }

    Text {
        visible: projetos.length > 0
        text: Idioma.tr("Projetos abertos")
        font.bold: true
        color: estilo.texto
        wrapMode: Text.Wrap
        width: parent.width
    }

    Column {
        id: listaProjetos
        visible: projetos.length > 0
        width: parent.width
        spacing: 10

        Repeater {
            model: projetos
            delegate: Row {
                width: listaProjetos.width
                spacing: 10

                Text {
                    width: 18
                    text: simbolo(modelData.estado)
                    color: cor(modelData.estado)
                    font.pixelSize: estilo.tamanhoGrande
                }
                Column {
                    width: listaProjetos.width - 28
                    spacing: 3
                    Text {
                        text: Idioma.msg(modelData.rotulo)
                        font.bold: true
                        color: estilo.texto
                        wrapMode: Text.Wrap
                        width: parent.width
                    }
                    Text {
                        text: Idioma.msg(modelData.detalhe)
                        color: estilo.textoSecundario
                        wrapMode: Text.Wrap
                        width: parent.width
                    }
                }
            }
        }
    }

    acoes: [
        BotaoPlano {
            text: Idioma.tr("Verificar de novo")
            onClicked: ambiente.atualizar()
        },
        BotaoPlano {
            text: Idioma.tr("Continuar mesmo assim")
            primario: true
            onClicked: ambiente.continuar()
        }
    ]
}
