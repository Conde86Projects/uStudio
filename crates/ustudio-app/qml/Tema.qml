import QtQuick 2.15
import Lomiri.Components 1.3

// Tema do projeto (T39): base (Ambiance/SuruDark grava `theme.name` no
// `MainView`) e cores do `qml/Theme.qml` (cria, renomeia com os usos,
// "usos" abre a busca filtrada).
Column {
    id: tema
    // Tema Global: a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    spacing: 4

    // Dentro de uma Secao o cabeçalho dela faz as vezes do título.
    property bool comTitulo: true
    property var ponte: null
    property var busca: null
    property string erro: ""

    Text {
        visible: comTitulo
        text: "Tema"
        font.bold: true
        color: estilo.textoForte
    }

    Row {
        width: parent.width
        spacing: 6
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: "Base:"
            color: estilo.textoForte
            opacity: 0.7
        }
        Repeater {
            model: ["Ambiance", "SuruDark"]
            delegate: BotaoPlano {
                anchors.verticalCenter: parent.verticalCenter
                width: 100
                height: 26
                text: modelData
                font.bold: tema.baseAtual(ponte.versao) === modelData
                opacity: tema.baseAtual(ponte.versao) === modelData ? 1.0 : 0.5
                onClicked: tema.escolherBase(modelData)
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
        color: estilo.textoForte
    }

    Text {
        width: parent.width
        visible: tema.cores(ponte ? ponte.versao : 0).length === 0
        text: "Sem cores próprias. Crie a primeira (vira qml/Theme.qml)."
        wrapMode: Text.WordWrap
        color: estilo.textoForte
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
                        border.color: estilo.textoForte
                    }
                    TextInput {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 96
                        text: modelData.nome
                        color: estilo.textoForte
                        selectByMouse: true
                        onAccepted: tema.renomear(modelData.nome, text)
                    }
                    BotaoPlano {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 64
                        height: 24
                        text: "usos"
                        opacity: 0.6
                        onClicked: {
                            if (busca) busca.buscarPor("Theme." + modelData.nome);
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
            color: estilo.textoForte
            selectByMouse: true
        }
        TextInput {
            id: novoHex
            anchors.verticalCenter: parent.verticalCenter
            width: 70
            color: estilo.textoForte
            selectByMouse: true
            onAccepted: tema.criar()
        }
        BotaoPlano {
            anchors.verticalCenter: parent.verticalCenter
            width: 40
            height: 26
            text: "＋"
            font.bold: true
            onClicked: tema.criar()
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
        return estilo.textoApagado;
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
