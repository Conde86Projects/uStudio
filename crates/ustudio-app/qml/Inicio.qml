import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Tela de Início (T1, #38): boas-vindas, projetos recentes e ações rápidas.
// Abrir um recente cai no canvas; fechar volta para o Designer.
Item {
    id: tela
    visible: false
    z: 600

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

    Rectangle {
        anchors.fill: parent
        color: "black"
        opacity: 0.5
        MouseArea {
            anchors.fill: parent
            onClicked: tela.fechar()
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
                        text: "uStudio"
                        font.bold: true
                        color: "white"
                    }

                    Text {
                        text: "Recentes"
                        font.bold: true
                        color: "white"
                    }

                    Text {
                        visible: linhas.length === 0
                        text: "Nenhum projeto recente. Crie um novo projeto ou abra um recente."
                        color: "#bdbdbd"
                        wrapMode: Text.Wrap
                        width: parent.width
                    }

                    Column {
                        id: lista
                        objectName: "linhasInicio"
                        width: parent.width
                        spacing: 4

                        Repeater {
                            model: linhas
                            delegate: Column {
                                width: lista.width
                                spacing: 1

                                Text {
                                    text: (modelData.existe ? "▸ " : "✖ ") + modelData.nome
                                    font.bold: true
                                    color: modelData.existe ? "white" : "#8a8a8a"
                                    wrapMode: Text.Wrap
                                    width: parent.width
                                }
                                Text {
                                    text: modelData.existe ? modelData.caminho
                                         : modelData.caminho + " (pasta não encontrada)"
                                    color: "#bdbdbd"
                                    wrapMode: Text.Wrap
                                    width: parent.width
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: tela.abrirRecente(modelData.caminho, modelData.existe)
                                }
                            }
                        }
                    }

                    Text {
                        objectName: "erroInicio"
                        visible: erro !== ""
                        text: erro
                        color: "red"
                        wrapMode: Text.Wrap
                        width: parent.width
                    }

                    Text {
                        text: "Ações rápidas"
                        font.bold: true
                        color: "white"
                    }

                    Row {
                        spacing: 8
                        Button {
                            text: "+ Novo projeto"
                            onClicked: { if (aoNovo) aoNovo(); }
                        }
                        Button {
                            text: "Abrir…"
                            onClicked: tela.abrirSeletor()
                        }
                        Button {
                            text: "Dispositivos"
                            onClicked: { if (aoDispositivos) aoDispositivos(); }
                        }
                    }
                    Column {
                        visible: escolhendo
                        width: parent.width
                        spacing: 4
                        Text {
                            text: "Pasta: " + pastaAtual
                            color: "white"
                            wrapMode: Text.Wrap
                            width: parent.width
                        }
                        Row {
                            spacing: 8
                            Button {
                                text: "Subir"
                                onClicked: tela.subir()
                            }
                            Button {
                                text: "Abrir esta pasta"
                                onClicked: tela.confirmarPasta()
                            }
                            Button {
                                text: "Cancelar"
                                onClicked: { escolhendo = false; }
                            }
                        }
                        Repeater {
                            model: subpastas
                            delegate: Text {
                                text: "▸ " + modelData
                                color: "white"
                                width: parent.width
                                wrapMode: Text.Wrap
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: tela.entrar(modelData)
                                }
                            }
                        }
                    }
                    Row {
                        spacing: 8
                        Button {
                            text: "Verificar ambiente"
                            onClicked: { if (aoAmbiente) aoAmbiente(); }
                        }
                        Button {
                            text: "Configurações"
                            onClicked: { if (aoAjustes) aoAjustes(); }
                        }
                    }
                    Button {
                        text: "Voltar ao Designer"
                        onClicked: tela.fechar()
                    }
                }
            }
        }
    }
}
