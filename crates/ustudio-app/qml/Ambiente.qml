import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Verificação do ambiente (T0, #37): mostra o que falta no Linux para o
// uStudio funcionar. Não instala nada: mostra o comando (selecionável para
// copiar com Ctrl+C) e o usuário roda.
Dialogo {
    id: ambiente
    titulo: "Preparando o uStudio"
    largura: 560
    onPedeFechar: fechar()

    property var ponte
    property var camada

    property var linhas: []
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

    function atualizar() {
        var r = ponte.verificar();
        print("AMBIENTE: " + r.split("\n").length + " itens");
        if (r.indexOf("erro: ") === 0) {
            erro = r;
            linhas = [];
            resumo = "";
            return;
        }
        var itens = [];
        var pior = "";
        var partes = r.split("\n");
        for (var i = 0; i < partes.length; i++) {
            if (partes[i] === "") continue;
            var c = partes[i].split("|");
            if (c.length < 5) continue;
            itens.push({ id: c[0], rotulo: c[1], estado: c[2], detalhe: c[3], comando: c[4] });
            if (c[2] === "critico") pior = "critico";
            else if (c[2] === "aviso") pior = pior === "critico" ? "critico" : "aviso";
            else if (pior === "") pior = "ok";
        }
        linhas = itens;
        resumo = pior;
    }

    // "Continuar mesmo assim": fecha; com crítico, avisa na faixa que o
    // emulador fica desabilitado (o Designer continua funcionando).
    function continuar() {
        fechar();
        if (camada && resumo === "critico") {
            camada.mensagem = "Emulador desabilitado: falta item crítico (verifique o ambiente).";
        }
    }

    Text {
        objectName: "resumoAmb"
        visible: resumo !== ""
        text: resumo === "ok" ? "Tudo pronto para usar."
             : resumo === "aviso" ? "Faltam itens opcionais. O uStudio funciona; alguns recursos ficam limitados."
             : "Faltam itens críticos. O Designer funciona; o que depende deles fica desabilitado."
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
                        text: modelData.rotulo
                        font.bold: true
                        color: estilo.texto
                        wrapMode: Text.Wrap
                        width: parent.width
                    }
                    Text {
                        text: modelData.detalhe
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
                        color: estilo.fundo
                        border.color: estilo.superficie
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
                            text: "Copiar"
                            corTexto: estilo.textoSecundario
                            onClicked: {
                                Clipboard.push(modelData.comando);
                                if (camada) camada.mensagem = "Comando copiado.";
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
        text: erro
        color: estilo.estadoCritico
        wrapMode: Text.Wrap
        width: parent.width
    }

    acoes: [
        BotaoPlano {
            text: "Verificar de novo"
            onClicked: ambiente.atualizar()
        },
        BotaoPlano {
            text: "Continuar mesmo assim"
            primario: true
            onClicked: ambiente.continuar()
        }
    ]
}
