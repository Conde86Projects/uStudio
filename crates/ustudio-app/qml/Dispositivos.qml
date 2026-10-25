import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Device Manager (T4): lista, cria, liga, para, restaura e apaga virtuais.
// O Emulador visual (T5) chega na #20; aqui vai o ciclo de vida do fluxo 10.
Item {
    id: disp
    visible: false
    z: 600

    property var ponte
    property var camada
    property var conf

    property var linhas: []
    property string erro: ""
    property string perfil: "fp5"
    property string canal: "noble"

    function estadoPt(estado) {
        var mapa = {
            "SemImagem": "sem imagem", "Criado": "criado", "Ligando": "ligando",
            "Pronto": "ligado", "Ocupado": "ocupado", "Desligando": "desligando",
            "Desligado": "parado", "Erro": "erro"
        };
        return mapa[estado] || estado;
    }

    function abrir() {
        erro = "";
        padroes();
        atualizar();
        visible = true;
        progresso();
    }

    // Padrões pela ponte (M6.3): um campo por chamada, sem interpretar
    // protocolo interno no QML. Tudo-ou-nada no erro (como o `ler` antigo):
    // busca os dois antes de aplicar qualquer um.
    function padroes() {
        if (conf === undefined || conf === null) return;
        var r = conf.valor("ram_padrao");
        var c = conf.valor("cpus_padrao");
        if (r.indexOf("erro: ") === 0 || c.indexOf("erro: ") === 0) return;
        if (r !== "") ram.text = r;
        if (c !== "") cpus.text = c;
    }

    function fechar() {
        visible = false;
    }

    function atualizar() {
        var r = ponte.listar();
        print("DISPOSITIVOS: " + r);
        if (r.indexOf("erro: ") === 0) {
            erro = r;
            linhas = [];
            return;
        }
        erro = "";
        linhas = r === "" ? [] : r.split("\n");
    }

    function operar(qual, nome) {
        var r = ponte[qual](nome);
        print("DISPOSITIVO: " + r);
        if (r.indexOf("erro: ") === 0 && r.indexOf("ok|") !== 0 && r !== "ok") {
            erro = r;
            return;
        }
        erro = "";
        camada.mensagem = r;
        atualizar();
    }

    // Baixa a imagem do canal com progresso (M7.5); chamar de novo é
    // a nova tentativa. O estado sai do fundo a cada segundo.
    function baixar() {
        var r = ponte.baixar_imagem(canal);
        print("IMAGEM: " + r);
        if (r.indexOf("ok|") !== 0) {
            erro = r;
            return;
        }
        erro = "";
        progresso();
    }

    function progresso() {
        if (!visible) return;
        var r = ponte.baixar_estado(canal);
        if (r === "") {
            estadoImagem.text = "ainda não baixada";
            return;
        }
        if (r.indexOf("ok|") === 0) {
            estadoImagem.text = r.slice(3);
            return;
        }
        if (r.indexOf("erro: ") === 0) {
            erro = r;
            estadoImagem.text = "falhou (tente de novo)";
            return;
        }
        var p = r.split("|");
        if (p.length > 1 && p[1].indexOf("descomprimindo") === 0) {
            estadoImagem.text = "descomprimindo " + p[0] + "%";
            return;
        }
        estadoImagem.text = "baixando " + p[0] + "%" + (p.length > 1 ? " (" + p[1] + ")" : "");
    }

    function criar() {
        if (nome.text.trim() === "") {
            erro = "Dê um nome ao dispositivo.";
            return;
        }
        var r = ponte.criar(nome.text, perfil, canal, ram.text, cpus.text);
        print("DISPOSITIVO: " + r);
        if (r.indexOf("ok|") !== 0) {
            erro = r;
            return;
        }
        erro = "";
        nome.text = "";
        camada.mensagem = "Dispositivo criado.";
        atualizar();
    }

    Rectangle {
        anchors.fill: parent
        color: "black"
        opacity: 0.5
        MouseArea {
            anchors.fill: parent
            onClicked: disp.fechar()
        }
    }

    Column {
        anchors.centerIn: parent
        width: 400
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
                    text: "Dispositivos"
                    font.bold: true
                    color: "white"
                }

                Repeater {
                    model: linhas
                    Row {
                        spacing: 6
                        property var partes: modelData.split("|")
                        Text {
                            width: 190
                            color: "white"
                            elide: Text.ElideRight
                            text: partes[0] + " · " + partes[1] + " · " + estadoPt(partes[2])
                        }
                        Button {
                            width: 34
                            text: "▶"
                            onClicked: operar("ligar", partes[0])
                        }
                        Button {
                            width: 34
                            text: "■"
                            onClicked: operar("parar", partes[0])
                        }
                        Button {
                            width: 34
                            text: "⌂"
                            onClicked: operar("restaurar", partes[0])
                        }
                        Button {
                            width: 34
                            text: "×"
                            onClicked: operar("apagar", partes[0])
                        }
                    }
                }

                Text {
                    visible: linhas.length === 0
                    text: "Nenhum dispositivo. Crie o primeiro abaixo."
                    color: "white"
                }

                Text {
                    text: "+ Criar dispositivo"
                    font.bold: true
                    color: "white"
                }

                Text { text: "Nome"; color: "white" }
                TextInput {
                    id: nome
                    width: parent.width
                    color: "white"
                }

                Text { text: "Aparelho"; color: "white" }
                Column {
                    spacing: 2
                    Repeater {
                        model: ["fp5|Fairphone 5", "fp4|Fairphone 4", "billie2|OnePlus Nord N100",
                                "mimameid|Volla Phone 22", "algiz|Volla Quintus", "mimir|Volla Tablet"]
                        Button {
                            property string pid: modelData.split("|")[0]
                            text: (perfil === pid ? "• " : "○ ") + modelData.split("|")[1]
                            onClicked: perfil = pid
                        }
                    }
                }

                Text { text: "Sistema"; color: "white" }
                Row {
                    spacing: 6
                    Button {
                        text: (canal === "noble" ? "• " : "○ ") + "24.04 noble"
                        onClicked: canal = "noble"
                    }
                    Button {
                        text: (canal === "focal" ? "• " : "○ ") + "20.04 focal"
                        onClicked: canal = "focal"
                    }
                }

                Text { text: "Imagem"; color: "white" }
                Text {
                    id: estadoImagem
                    objectName: "estadoImagem"
                    color: "white"
                    wrapMode: Text.Wrap
                    width: parent.width
                    text: "ainda não baixada"
                }
                Button {
                    text: "Baixar imagem"
                    onClicked: disp.baixar()
                }
                Timer {
                    interval: 1000
                    repeat: true
                    running: disp.visible
                    onTriggered: disp.progresso()
                }

                Row {
                    spacing: 6
                    Text { text: "RAM (MB)"; color: "white" }
                    TextInput {
                        id: ram
                        objectName: "campoRam"
                        width: 60
                        color: "white"
                        text: "3072"
                    }
                    Text { text: "CPUs"; color: "white" }
                    TextInput {
                        id: cpus
                        objectName: "campoCpus"
                        width: 40
                        color: "white"
                        text: "4"
                    }
                    Button {
                        text: "Criar"
                        font.bold: true
                        onClicked: disp.criar()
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
                    onClicked: disp.fechar()
                }
            }
        }
    }
}
