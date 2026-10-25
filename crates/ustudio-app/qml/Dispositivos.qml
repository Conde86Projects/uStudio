import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Device Manager (T4): tela inteira ao lado da barra lateral. Lista os
// virtuais (ligar, parar, ver, restaurar, apagar); criar é o diálogo T4.1
// (aparelho → sistema e imagem → recursos).
Rectangle {
    id: disp
    visible: false
    z: 500
    color: estilo.fundo

    property var ponte
    property var camada
    property var conf
    // Abre o Emulador (T5) num dispositivo (⤢ Ver).
    property var aoVer: null

    property var linhas: []
    property string erro: ""
    property string perfil: "fp5"
    property string canal: "noble"

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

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
        criando.visible = false;
        camada.mensagem = "Dispositivo criado.";
        atualizar();
    }

    // Cor da bolinha de estado.
    function corEstado(estado) {
        if (estado === "Pronto") return estilo.estadoOk;
        if (estado === "Ligando" || estado === "Desligando" || estado === "Ocupado") return estilo.estadoAviso;
        if (estado === "Erro") return estilo.estadoCritico;
        return estilo.textoSecundario;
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

            Item {
                width: parent.width
                height: 40
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Dispositivos"
                    color: estilo.texto
                    font.pixelSize: estilo.tamanhoTitulo
                    font.bold: true
                }
                BotaoPlano {
                    anchors {
                        right: parent.right
                        verticalCenter: parent.verticalCenter
                    }
                    text: "+ Criar dispositivo"
                    primario: true
                    onClicked: { erro = ""; criando.visible = true; }
                }
            }

            Text {
                visible: linhas.length === 0
                width: parent.width
                text: "Nenhum dispositivo ainda. Crie o primeiro para rodar o app num Ubuntu Touch virtual."
                color: estilo.textoSecundario
                wrapMode: Text.Wrap
            }

            // Lista: uma linha por dispositivo.
            Rectangle {
                visible: linhas.length > 0
                width: parent.width
                height: listaDisp.height
                radius: 8
                color: estilo.fundo
                border.color: estilo.superficie
                clip: true

                Column {
                    id: listaDisp
                    width: parent.width

                    Repeater {
                        model: linhas
                        delegate: Item {
                            property var partes: modelData.split("|")
                            property bool ligado: partes[2] === "Pronto" || partes[2] === "Ligando"
                            width: listaDisp.width
                            height: 52

                            Rectangle {
                                visible: index > 0
                                width: parent.width
                                height: 1
                                color: estilo.superficie
                            }
                            Row {
                                anchors {
                                    left: parent.left
                                    leftMargin: 16
                                    verticalCenter: parent.verticalCenter
                                }
                                spacing: 12
                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 10
                                    height: 10
                                    radius: 5
                                    color: disp.corEstado(partes[2])
                                }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 140
                                    text: partes[0]
                                    color: estilo.texto
                                    font.bold: true
                                    elide: Text.ElideRight
                                }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 180
                                    text: partes[1]
                                    color: estilo.textoSecundario
                                    elide: Text.ElideRight
                                }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: estadoPt(partes[2])
                                    color: estilo.textoSecundario
                                }
                            }
                            Row {
                                anchors {
                                    right: parent.right
                                    rightMargin: 10
                                    verticalCenter: parent.verticalCenter
                                }
                                spacing: 4
                                BotaoPlano {
                                    visible: !ligado
                                    text: "▶ Ligar"
                                    primario: true
                                    onClicked: operar("ligar", partes[0])
                                }
                                BotaoPlano {
                                    visible: ligado
                                    text: "■ Parar"
                                    onClicked: operar("parar", partes[0])
                                }
                                BotaoPlano {
                                    visible: ligado
                                    text: "⤢ Ver"
                                    onClicked: { if (disp.aoVer) disp.aoVer(partes[0]); }
                                }
                                BotaoPlano {
                                    text: "⟲"
                                    corTexto: estilo.textoSecundario
                                    dica: "Restaurar de fábrica"
                                    onClicked: operar("restaurar", partes[0])
                                }
                                BotaoPlano {
                                    text: "×"
                                    corTexto: estilo.textoSecundario
                                    dica: "Apagar"
                                    onClicked: operar("apagar", partes[0])
                                }
                            }
                        }
                    }
                }
            }

            Text {
                visible: erro !== "" && !criando.visible
                width: parent.width
                text: erro
                color: estilo.estadoCritico
                wrapMode: Text.Wrap
            }
        }
    }

    // T4.1: criar dispositivo (aparelho → sistema e imagem → recursos).
    Dialogo {
        id: criando
        anchors.fill: parent
        titulo: "Criar dispositivo"
        largura: 520
        onPedeFechar: visible = false

        Text { text: "1. Aparelho"; color: estilo.texto; font.bold: true }
        Escolha {
            width: parent.width
            valor: disp.perfil
            opcoes: [
                { valor: "fp5", nome: "Fairphone 5" },
                { valor: "fp4", nome: "Fairphone 4" },
                { valor: "billie2", nome: "OnePlus Nord N100" },
                { valor: "mimameid", nome: "Volla Phone 22" },
                { valor: "algiz", nome: "Volla Quintus" },
                { valor: "mimir", nome: "Volla Tablet" }
            ]
            onEscolhido: disp.perfil = valor
        }

        Text { text: "2. Sistema"; color: estilo.texto; font.bold: true }
        Escolha {
            width: parent.width
            valor: disp.canal
            opcoes: [
                { valor: "noble", nome: "24.04 noble" },
                { valor: "focal", nome: "20.04 focal" }
            ]
            onEscolhido: disp.canal = valor
        }
        Row {
            width: parent.width
            spacing: 10
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: "Imagem:"
                color: estilo.textoSecundario
            }
            Text {
                id: estadoImagem
                objectName: "estadoImagem"
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 220
                color: estilo.texto
                elide: Text.ElideRight
                text: "ainda não baixada"
            }
            BotaoPlano {
                anchors.verticalCenter: parent.verticalCenter
                text: "Baixar imagem"
                onClicked: disp.baixar()
            }
        }
        Timer {
            interval: 1000
            repeat: true
            running: disp.visible
            onTriggered: disp.progresso()
        }

        Text { text: "3. Recursos"; color: estilo.texto; font.bold: true }
        Text { text: "Nome"; color: estilo.textoSecundario }
        CampoTexto {
            id: nome
            width: parent.width
            exemplo: "fp5"
        }
        Row {
            spacing: 16
            Column {
                spacing: 4
                Text { text: "RAM (MB)"; color: estilo.textoSecundario }
                CampoTexto {
                    id: ram
                    objectName: "campoRam"
                    width: 110
                    text: "3072"
                }
            }
            Column {
                spacing: 4
                Text { text: "CPUs"; color: estilo.textoSecundario }
                CampoTexto {
                    id: cpus
                    objectName: "campoCpus"
                    width: 80
                    text: "4"
                }
            }
        }

        Text {
            visible: erro !== ""
            width: parent.width
            text: erro
            color: estilo.estadoCritico
            wrapMode: Text.Wrap
        }

        acoes: [
            BotaoPlano {
                text: "Cancelar"
                onClicked: criando.visible = false
            },
            BotaoPlano {
                text: "Criar"
                primario: true
                onClicked: disp.criar()
            }
        ]
    }
}
