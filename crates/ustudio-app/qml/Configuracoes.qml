import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Configurações (T7): edita e persiste `~/.config/ustudio/config.toml`.
// Sem ComboBox: as escolhas usam os botões de rádio do projeto (•/○).
Item {
    id: ajustes
    visible: false
    z: 600

    property var ponte
    property var camada

    property string erro: ""
    property string pastaProjetos: ""
    property string idioma: ""
    property string tema: ""
    property string unidade: ""
    property bool etiquetas: true
    property bool salvarAuto: true
    property string pastaImagens: ""
    property string ramPadrao: ""
    property string cpusPadrao: ""
    property string gpu: ""
    property bool desligarVms: true
    property string clickable: ""
    property string arch: ""

    function abrir() {
        erro = "";
        var r = ponte.ler();
        print("CONFIG: " + r.split("\n").length + " campos");
        if (r.indexOf("erro: ") === 0) {
            erro = r;
            visible = true;
            return;
        }
        var mapa = {};
        var linhas = r.split("\n");
        for (var i = 0; i < linhas.length; i++) {
            var p = linhas[i].split("|");
            mapa[p[0]] = p.slice(1).join("|");
        }
        pastaProjetos = mapa["pasta_projetos"] || "";
        idioma = mapa["idioma"] || "";
        tema = mapa["tema"] || "";
        unidade = mapa["unidade"] || "";
        etiquetas = mapa["etiquetas"] === "true";
        salvarAuto = mapa["salvar_auto"] === "true";
        pastaImagens = mapa["pasta_imagens"] || "";
        ramPadrao = mapa["ram_padrao"] || "";
        cpusPadrao = mapa["cpus_padrao"] || "";
        gpu = mapa["gpu"] || "";
        desligarVms = mapa["desligar_vms"] === "true";
        clickable = mapa["clickable"] || "";
        arch = mapa["arch"] || "";
        visible = true;
    }

    function fechar() {
        visible = false;
    }

    function definir(chave, valor) {
        var r = ponte.definir(chave, valor);
        print("CONFIG: " + chave + "=" + valor + " -> " + r);
        if (r !== "ok") {
            erro = r;
            abrir();
            return;
        }
        erro = "";
    }

    Rectangle {
        anchors.fill: parent
        color: "black"
        opacity: 0.5
        MouseArea {
            anchors.fill: parent
            onClicked: ajustes.fechar()
        }
    }

    Column {
        anchors.centerIn: parent
        width: 420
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
                height: Math.min(coluna.height, 640)
                contentWidth: width
                contentHeight: coluna.height
                clip: true

                Column {
                    id: coluna
                    width: parent.width
                    spacing: 6

                    Text {
                        text: "Configurações"
                        font.bold: true
                        color: "white"
                    }

                    Text { text: "Geral"; font.bold: true; color: "white" }
                    Text { text: "Pasta dos projetos"; color: "white" }
                    TextInput {
                        width: parent.width
                        color: "white"
                        text: pastaProjetos
                        onAccepted: definir("pasta_projetos", text)
                    }
                    Text { text: "Idioma"; color: "white" }
                    Row {
                        spacing: 6
                        Button {
                            text: (idioma === "pt-BR" ? "• " : "○ ") + "Português"
                            onClicked: { definir("idioma", "pt-BR"); idioma = "pt-BR"; }
                        }
                        Button {
                            text: (idioma === "en" ? "• " : "○ ") + "English"
                            onClicked: { definir("idioma", "en"); idioma = "en"; }
                        }
                    }
                    Text { text: "Tema"; color: "white" }
                    Row {
                        spacing: 6
                        Button {
                            text: (tema === "claro" ? "• " : "○ ") + "Claro"
                            onClicked: { definir("tema", "claro"); tema = "claro"; }
                        }
                        Button {
                            text: (tema === "escuro" ? "• " : "○ ") + "Escuro"
                            onClicked: { definir("tema", "escuro"); tema = "escuro"; }
                        }
                    }

                    Text { text: "Designer"; font.bold: true; color: "white" }
                    Text { text: "Unidade"; color: "white" }
                    Row {
                        spacing: 6
                        Button {
                            text: (unidade === "gu" ? "• " : "○ ") + "Grade (gu)"
                            onClicked: { definir("unidade", "gu"); unidade = "gu"; }
                        }
                        Button {
                            text: (unidade === "px" ? "• " : "○ ") + "Pixel (px)"
                            onClicked: { definir("unidade", "px"); unidade = "px"; }
                        }
                    }
                    Button {
                        text: (etiquetas ? "• " : "○ ") + "Mostrar etiquetas id · Tipo"
                        onClicked: { definir("etiquetas", etiquetas ? "false" : "true"); etiquetas = !etiquetas; }
                    }
                    Button {
                        text: (salvarAuto ? "• " : "○ ") + "Salvar automático"
                        onClicked: { definir("salvar_auto", salvarAuto ? "false" : "true"); salvarAuto = !salvarAuto; }
                    }

                    Text { text: "Emulador"; font.bold: true; color: "white" }
                    Text { text: "Pasta das imagens (vazio = padrão)"; color: "white" }
                    TextInput {
                        width: parent.width
                        color: "white"
                        text: pastaImagens
                        onAccepted: definir("pasta_imagens", text)
                    }
                    Row {
                        spacing: 6
                        Text { text: "RAM (MB)"; color: "white" }
                        TextInput {
                            width: 70
                            color: "white"
                            text: ramPadrao
                            onAccepted: definir("ram_padrao", text)
                        }
                        Text { text: "CPUs"; color: "white" }
                        TextInput {
                            width: 50
                            color: "white"
                            text: cpusPadrao
                            onAccepted: definir("cpus_padrao", text)
                        }
                    }
                    Text { text: "GPU"; color: "white" }
                    Row {
                        spacing: 6
                        Button {
                            text: (gpu === "virgl" ? "• " : "○ ") + "VirGL"
                            onClicked: { definir("gpu", "virgl"); gpu = "virgl"; }
                        }
                        Button {
                            text: (gpu === "software" ? "• " : "○ ") + "Software"
                            onClicked: { definir("gpu", "software"); gpu = "software"; }
                        }
                    }
                    Button {
                        text: (desligarVms ? "• " : "○ ") + "Desligar VMs ao sair"
                        onClicked: { definir("desligar_vms", desligarVms ? "false" : "true"); desligarVms = !desligarVms; }
                    }

                    Text { text: "Build"; font.bold: true; color: "white" }
                    Text { text: "Clickable"; color: "white" }
                    TextInput {
                        width: parent.width
                        color: "white"
                        text: clickable
                        onAccepted: definir("clickable", text)
                    }
                    Text { text: "Arquitetura"; color: "white" }
                    Row {
                        spacing: 6
                        Button {
                            text: (arch === "all" ? "• " : "○ ") + "Todas (all)"
                            onClicked: { definir("arch", "all"); arch = "all"; }
                        }
                        Button {
                            text: (arch === "amd64" ? "• " : "○ ") + "amd64"
                            onClicked: { definir("arch", "amd64"); arch = "amd64"; }
                        }
                    }

                    Text {
                        visible: erro !== ""
                        text: erro
                        color: "red"
                        wrapMode: Text.Wrap
                        width: parent.width
                    }

                    Button {
                        text: "Fechar"
                        onClicked: ajustes.fechar()
                    }
                }
            }
        }
    }
}
