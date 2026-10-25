import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Tela de Início (T1, #38): tela inteira ao lado da barra lateral, com os
// projetos recentes em cartões e as ações. Abrir um recente cai no canvas.
Rectangle {
    id: tela
    visible: false
    z: 500
    color: "#2c2c2c"

    property var ponte
    property var inicio
    property var camada

    property var aoNovo
    property var aoDispositivos
    property var aoAjustes
    property var aoAmbiente

    property var linhas: []
    property string erro: ""

    // Seletor do Abrir…: pasta atual e subpastas vindas da ponte.
    property string pastaAtual: ""
    property var subpastas: []
    property bool escolhendo: false

    function abrir() {
        erro = "";
        escolhendo = false;
        atualizar();
        visible = true;
    }

    function fechar() {
        escolhendo = false;
        visible = false;
    }

    function abrirSeletor() {
        erro = "";
        escolhendo = true;
        pastaAtual = "";
        listarPastas();
    }

    function listarPastas() {
        var r = ponte.pastas(pastaAtual);
        print("INICIO pastas: " + r);
        if (r.indexOf("erro: ") === 0) {
            erro = r;
            return;
        }
        var p = r.slice(3).split("|");
        pastaAtual = p[0];
        subpastas = p.slice(1);
    }

    function entrar(sub) {
        pastaAtual = pastaAtual + "/" + sub;
        listarPastas();
    }

    function subir() {
        var i = pastaAtual.lastIndexOf("/");
        pastaAtual = i <= 0 ? "/" : pastaAtual.slice(0, i);
        listarPastas();
    }

    function confirmarPasta() {
        var r = ponte.abrir_projeto(pastaAtual);
        print("INICIO abrir pasta: " + r);
        if (r.indexOf("ok|") === 0) {
            fechar();
        } else {
            erro = r;
        }
    }

    function atualizar() {
        var r = inicio.recentes();
        print("INICIO: " + r.split("\n").length + " recentes");
        var itens = [];
        var partes = r.split("\n");
        for (var i = 0; i < partes.length; i++) {
            if (partes[i] === "") continue;
            var c = partes[i].split("|");
            if (c.length < 3) continue;
            itens.push({ caminho: c[0], nome: c[1], existe: c[2] === "1" });
        }
        linhas = itens;
        erro = "";
    }

    function abrirRecente(caminho, existe) {
        if (!existe) {
            erro = "pasta não encontrada: " + caminho + " (apagada ou movida)";
            return;
        }
        var r = ponte.abrir_projeto(caminho);
        print("INICIO abrir: " + r);
        if (r.indexOf("ok|") === 0) {
            fechar();
        } else {
            erro = r;
        }
    }

    // Clique no fundo não passa para o Designer embaixo.
    MouseArea {
        anchors.fill: parent
    }

    Flickable {
        anchors.fill: parent
        contentWidth: width
        contentHeight: conteudo.height + 64
        clip: true

        Column {
            id: conteudo
            x: 40
            y: 32
            width: Math.min(parent.width - 80, 960)
            spacing: 14

            // Título e ações principais.
            Item {
                width: parent.width
                height: 40
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "uStudio"
                    color: "#f0f0f0"
                    font.pixelSize: 24
                    font.bold: true
                }
                Row {
                    anchors {
                        right: parent.right
                        verticalCenter: parent.verticalCenter
                    }
                    spacing: 8
                    BotaoPlano {
                        text: "Abrir…"
                        onClicked: tela.abrirSeletor()
                    }
                    BotaoPlano {
                        text: "+ Novo projeto"
                        primario: true
                        onClicked: { if (aoNovo) aoNovo(); }
                    }
                }
            }

            // Seletor de pasta do Abrir…
            Rectangle {
                visible: escolhendo
                width: parent.width
                height: seletor.height + 24
                radius: 8
                color: "#2a2a2a"
                border.color: "#3d3d3d"

                Column {
                    id: seletor
                    x: 12
                    y: 12
                    width: parent.width - 24
                    spacing: 6
                    Text {
                        width: parent.width
                        text: "Abrir pasta: " + pastaAtual
                        color: "#e6e6e6"
                        elide: Text.ElideMiddle
                    }
                    Row {
                        spacing: 8
                        BotaoPlano {
                            text: "↑ Subir"
                            onClicked: tela.subir()
                        }
                        BotaoPlano {
                            text: "Abrir esta pasta"
                            primario: true
                            onClicked: tela.confirmarPasta()
                        }
                        BotaoPlano {
                            text: "Cancelar"
                            onClicked: { escolhendo = false; }
                        }
                    }
                    Repeater {
                        model: subpastas
                        delegate: BotaoPlano {
                            width: seletor.width
                            aEsquerda: true
                            text: "▸ " + modelData
                            onClicked: tela.entrar(modelData)
                        }
                    }
                }
            }

            Text {
                text: "Recentes"
                color: "#f0f0f0"
                font.bold: true
                font.pixelSize: 15
            }

            Text {
                visible: linhas.length === 0
                width: parent.width
                text: "Nenhum projeto recente. Crie um projeto novo ou abra a pasta de um que já existe."
                color: "#9a9a9a"
                wrapMode: Text.Wrap
            }

            // Recentes em cartões.
            Flow {
                id: lista
                objectName: "linhasInicio"
                width: parent.width
                spacing: 12

                Repeater {
                    model: linhas
                    delegate: Rectangle {
                        width: 220
                        height: 92
                        radius: 8
                        color: toqueCartao.containsMouse ? "#333333" : "#2a2a2a"
                        border.color: toqueCartao.containsMouse && modelData.existe ? "#6cb2ff" : "#3d3d3d"

                        Column {
                            x: 14
                            y: 14
                            width: parent.width - 28
                            spacing: 4
                            Text {
                                width: parent.width
                                text: modelData.nome
                                color: modelData.existe ? "#f0f0f0" : "#7a7a7a"
                                font.bold: true
                                elide: Text.ElideRight
                            }
                            Text {
                                width: parent.width
                                text: modelData.caminho
                                color: "#9a9a9a"
                                font.pixelSize: 12
                                elide: Text.ElideMiddle
                            }
                            Text {
                                visible: !modelData.existe
                                text: "pasta não encontrada"
                                color: "#ff6b6b"
                                font.pixelSize: 12
                            }
                        }
                        MouseArea {
                            id: toqueCartao
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: tela.abrirRecente(modelData.caminho, modelData.existe)
                        }
                    }
                }
            }

            Text {
                objectName: "erroInicio"
                visible: erro !== ""
                width: parent.width
                text: erro
                color: "#ff6b6b"
                wrapMode: Text.Wrap
            }

            Rectangle {
                width: parent.width
                height: 1
                color: "#3d3d3d"
            }

            // Atalhos.
            Row {
                spacing: 8
                BotaoPlano {
                    text: "▣ Dispositivos"
                    onClicked: { if (aoDispositivos) aoDispositivos(); }
                }
                BotaoPlano {
                    text: "✔ Verificar ambiente"
                    onClicked: { if (aoAmbiente) aoAmbiente(); }
                }
                BotaoPlano {
                    text: "⚙ Configurações"
                    onClicked: { if (aoAjustes) aoAjustes(); }
                }
            }
        }
    }
}
