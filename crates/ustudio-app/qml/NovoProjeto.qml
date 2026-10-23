import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Assistente de Novo projeto (T2): coleta os dados e chama
// `ponte.criar_projeto`, que escreve o clicável e abre no canvas.
Item {
    id: novo
    visible: false
    z: 600

    property var ponte
    property var lista
    property var camada

    property string ut: "24.04"
    property string tema: "SuruDark"
    property string aparelho: "fp5"
    property string erro: ""
    property bool appIdManual: false
    property bool gerando: false

    function abrir() {
        erro = "";
        appIdManual = false;
        if (pasta.text === "") pasta.text = "~/uStudio/" + (nome.text === "" ? "MeuApp" : nome.text);
        visible = true;
    }

    function fechar() {
        visible = false;
    }

    function gerarAppId() {
        if (appIdManual) return;
        var base = nome.text.toLowerCase().replace(/[^a-z0-9]/g, "");
        gerando = true;
        appId.text = (base === "" ? "meuapp" : base) + ".seunome";
        gerando = false;
    }

    function criar() {
        if (nome.text.trim() === "") {
            erro = "Dê um nome ao app.";
            return;
        }
        var r = ponte.criar_projeto(nome.text, appId.text, ut, tema, aparelho, pasta.text);
        print("NOVO: " + r);
        if (r.indexOf("ok|") !== 0) {
            erro = r;
            return;
        }
        var partes = r.split("|");
        lista.atual = partes[1];
        camada.mensagem = partes.length > 2 && partes[2] !== ""
            ? partes[2] + "."
            : "Projeto criado e aberto no canvas.";
        erro = "";
        fechar();
    }

    Rectangle {
        anchors.fill: parent
        color: "black"
        opacity: 0.5
        MouseArea {
            anchors.fill: parent
            onClicked: novo.fechar()
        }
    }

    Column {
        anchors.centerIn: parent
        width: 340
        spacing: 8

        Rectangle {
            width: parent.width
            height: coluna.height + 24
            color: "#2c2c2c"
            border.color: "#E95420"
            border.width: 1

            Column {
                id: coluna
                x: 12
                y: 12
                width: parent.width - 24
                spacing: 6

                Text {
                    text: "Novo projeto"
                    font.bold: true
                    color: "white"
                }

                Text { text: "Nome do app"; color: "white" }
                TextInput {
                    id: nome
                    width: parent.width
                    color: "white"
                    onTextChanged: novo.gerarAppId()
                }

                Text { text: "App ID (nome.autor)"; color: "white" }
                TextInput {
                    id: appId
                    width: parent.width
                    color: "white"
                    onTextChanged: if (!gerando) appIdManual = true
                }

                Text { text: "Versão do UT"; color: "white" }
                Row {
                    spacing: 6
                    Button {
                        text: (ut === "24.04" ? "• " : "○ ") + "24.04 noble"
                        onClicked: ut = "24.04"
                    }
                    Button {
                        text: (ut === "20.04" ? "• " : "○ ") + "20.04 focal"
                        onClicked: ut = "20.04"
                    }
                }

                Text { text: "Tema"; color: "white" }
                Row {
                    spacing: 6
                    Button {
                        text: (tema === "Ambiance" ? "• " : "○ ") + "Ambiance"
                        onClicked: tema = "Ambiance"
                    }
                    Button {
                        text: (tema === "SuruDark" ? "• " : "○ ") + "SuruDark"
                        onClicked: tema = "SuruDark"
                    }
                }

                Text { text: "Visualizar em"; color: "white" }
                Column {
                    spacing: 2
                    Button {
                        text: (aparelho === "fp5" ? "• " : "○ ") + "Fairphone 5 (24.04)"
                        onClicked: aparelho = "fp5"
                    }
                    Button {
                        text: (aparelho === "fp4" ? "• " : "○ ") + "Fairphone 4 (24.04)"
                        onClicked: aparelho = "fp4"
                    }
                    Button {
                        text: (aparelho === "mimameid" ? "• " : "○ ") + "Volla Phone 22 (20.04)"
                        onClicked: aparelho = "mimameid"
                    }
                    Button {
                        text: (aparelho === "algiz" ? "• " : "○ ") + "Volla Quintus (20.04)"
                        onClicked: aparelho = "algiz"
                    }
                    Button {
                        text: (aparelho === "mimir" ? "• " : "○ ") + "Volla Tablet"
                        onClicked: aparelho = "mimir"
                    }
                }

                Text { text: "Pasta"; color: "white" }
                TextInput {
                    id: pasta
                    width: parent.width
                    color: "white"
                }

                Text {
                    visible: erro !== ""
                    text: erro
                    color: "red"
                    wrapMode: Text.Wrap
                    width: parent.width
                }

                Row {
                    spacing: 6
                    Button {
                        text: "Cancelar"
                        onClicked: novo.fechar()
                    }
                    Button {
                        text: "Criar"
                        font.bold: true
                        onClicked: novo.criar()
                    }
                }
            }
        }
    }
}
