import QtQuick 2.15

// Tema do projeto (T39): base (Ambiance/SuruDark grava `theme.name` no
// `MainView`) e cores do `qml/Theme.qml` (cria, renomeia com os usos,
// "usos" abre a busca filtrada).
Column {
    id: tema
    spacing: 4

    property var ponte: null
    property var busca: null
    property string erro: ""

    Text {
        text: "Tema"
        font.bold: true
        color: "white"
    }

    Row {
        width: parent.width
        spacing: 6
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: "Base:"
            color: "white"
            opacity: 0.7
        }
        Repeater {
            model: ["Ambiance", "SuruDark"]
            delegate: Text {
                anchors.verticalCenter: parent.verticalCenter
                text: modelData
                color: "white"
                font.bold: tema.baseAtual(ponte.versao) === modelData
                opacity: tema.baseAtual(ponte.versao) === modelData ? 1.0 : 0.5
                MouseArea {
                    anchors.fill: parent
                    onClicked: tema.escolherBase(modelData)
                }
            }
        }
    }

    function baseAtual(v) {
        if (!ponte) return "";
        return ponte.tema_base();
    }

    function escolherBase(nome) {
        if (!ponte) return;
        var r = ponte.definir_base(nome);
        print("TEMA: base " + r);
        erro = (r === "ok") ? "" : r;
    }

    Text {
        text: "Cores do projeto"
        font.bold: true
        color: "white"
    }

    Text {
        width: parent.width
        visible: tema.cores(ponte ? ponte.versao : 0).length === 0
        text: "Sem cores próprias. Crie a primeira (vira qml/Theme.qml)."
        wrapMode: Text.WordWrap
        color: "white"
        opacity: 0.7
    }

    Flickable {
        width: parent.width
        height: 110
        clip: true
        contentHeight: colunaCores.height
        flickableDirection: Flickable.VerticalFlick
        Column {
            id: colunaCores
            width: parent.width
            spacing: 4
            Repeater {
                model: tema.cores(ponte ? ponte.versao : 0)
                delegate: Row {
                    width: tema.width
                    spacing: 6
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 22
                        height: 22
                        color: tema.amostra(modelData.valor)
                        border.color: "white"
                    }
                    TextInput {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 96
                        text: modelData.nome
                        color: "white"
                        selectByMouse: true
                        onAccepted: tema.renomear(modelData.nome, text)
                    }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: "usos"
                        color: "white"
                        opacity: 0.6
                        MouseArea {
                            anchors.fill: parent
                            onClicked: {
                                if (busca) busca.buscarPor("Theme." + modelData.nome);
                            }
                        }
                    }
                }
            }
        }
    }

    Row {
        width: parent.width
        spacing: 6
        TextInput {
            id: novoNome
            anchors.verticalCenter: parent.verticalCenter
            width: 96
            color: "white"
            selectByMouse: true
        }
        TextInput {
            id: novoHex
            anchors.verticalCenter: parent.verticalCenter
            width: 70
            color: "white"
            selectByMouse: true
            onAccepted: tema.criar()
        }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: "＋"
            color: "white"
            font.bold: true
            MouseArea {
                anchors.fill: parent
                onClicked: tema.criar()
            }
        }
    }

    Text {
        width: parent.width
        visible: erro !== ""
        text: erro
        wrapMode: Text.WordWrap
        color: "red"
    }

    function cores(v) {
        if (!ponte) return [];
        var linhas = ponte.tema_cores().split("\n");
        var saida = [];
        for (var i = 0; i < linhas.length; i++) {
            if (linhas[i] === "" || linhas[i].indexOf("erro: ") === 0) continue;
            var p = linhas[i].split("|");
            if (p.length < 2) continue;
            saida.push({ nome: p[0], valor: p.slice(1).join("|") });
        }
        return saida;
    }

    function amostra(valor) {
        if (valor.length >= 2 && valor[0] === '"' && valor[valor.length - 1] === '"') {
            var dentro = valor.slice(1, -1);
            if (dentro[0] === "#") return dentro;
        }
        return "#888888";
    }

    function criar() {
        if (!ponte || novoNome.text === "" || novoHex.text === "") {
            erro = "Dê um nome e um #RRGGBB.";
            return;
        }
        var r = ponte.tema_criar(novoNome.text, novoHex.text);
        print("TEMA: criar " + r);
        if (r.indexOf("ok|") !== 0) {
            erro = r;
            return;
        }
        erro = "";
        novoNome.text = "";
        novoHex.text = "";
    }

    function renomear(antigo, novo) {
        if (!ponte || novo === "" || novo === antigo) return;
        var r = ponte.tema_renomear(antigo, novo);
        print("TEMA: renomear " + r);
        erro = (r.indexOf("ok|") === 0) ? "" : r;
    }
}
