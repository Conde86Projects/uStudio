import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Verificação do ambiente (T0, #37): mostra o que falta no Linux para o
// uStudio funcionar. Não instala nada: mostra o comando (selecionável para
// copiar com Ctrl+C) e o usuário roda.
Item {
    id: ambiente
    visible: false
    z: 600

    property var ponte
    property var camada

    property var linhas: []
    property string erro: ""
    property string resumo: ""

    function simbolo(estado) {
        if (estado === "aviso") return "⚠";
        if (estado === "critico") return "✖";
        return "✔";
    }

    function cor(estado) {
        if (estado === "aviso") return "#e6b800";
        if (estado === "critico") return "red";
        return "green";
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

    Rectangle {
        anchors.fill: parent
        color: "black"
        opacity: 0.5
        MouseArea {
            anchors.fill: parent
            onClicked: ambiente.fechar()
        }
    }

    Column {
        anchors.centerIn: parent
        width: 460
        spacing: 8

        Rectangle {
            width: parent.width
            height: coluna.height + 24
            color: "#2c2c2c"
            border.color: "#E95420"
            border.width: 1

            Flickable {
                x: 12
                y: 12
                width: parent.width - 24
                height: Math.min(coluna.height, 560)
                contentWidth: width
                contentHeight: coluna.height
                clip: true

                Column {
                    id: coluna
                    width: parent.width
                    spacing: 6

                    Text {
                        text: "Preparando o uStudio"
                        font.bold: true
                        color: "white"
                    }

                    Text {
                        objectName: "resumoAmb"
                        visible: resumo !== ""
                        text: resumo === "ok" ? "Tudo pronto para usar."
                             : resumo === "aviso" ? "Faltam itens opcionais."
                             : "Faltam itens críticos."
                        color: "white"
                    }

                    Column {
                        id: lista
                        objectName: "linhasAmb"
                        width: parent.width
                        spacing: 6

                        Repeater {
                            model: linhas
                            delegate: Column {
                                width: lista.width
                                spacing: 2

                                Row {
                                    spacing: 8
                                    Text {
                                        text: simbolo(modelData.estado)
                                        color: cor(modelData.estado)
                                        font.pixelSize: 16
                                    }
                                    Column {
                                        width: lista.width - 30
                                        spacing: 1
                                        Text {
                                            text: modelData.rotulo
                                            font.bold: true
                                            color: "white"
                                            wrapMode: Text.Wrap
                                            width: parent.width
                                        }
                                        Text {
                                            text: modelData.detalhe
                                            color: "#bdbdbd"
                                            wrapMode: Text.Wrap
                                            width: parent.width
                                        }
                                    }
                                }

                                TextInput {
                                    visible: modelData.comando !== ""
                                    width: lista.width - 30
                                    x: 30
                                    text: "$ " + modelData.comando
                                    color: "#8ab4f8"
                                    readOnly: true
                                    selectByMouse: true
                                    wrapMode: TextInput.Wrap
                                }
                            }
                        }
                    }

                    Text {
                        objectName: "erroAmb"
                        visible: erro !== ""
                        text: erro
                        color: "red"
                        wrapMode: Text.Wrap
                        width: parent.width
                    }

                    Row {
                        spacing: 8
                        Button {
                            text: "Verificar de novo"
                            onClicked: ambiente.atualizar()
                        }
                        Button {
                            text: "Continuar mesmo assim"
                            onClicked: ambiente.continuar()
                        }
                    }
                }
            }
        }
    }
}
