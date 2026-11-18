import QtQuick 2.15
import QtQuick.Controls 2.15 as QQC
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Device Manager (T4): tela inteira ao lado da barra lateral. Lista os
// virtuais (ligar, parar, ver e o menu ⋮: recursos, fotos, restaurar,
// apagar) e as imagens baixadas (Gerir); criar é o diálogo T4.1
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
        return mapa[estado] ? Idioma.tr(mapa[estado]) : estado;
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
        lerImagens();
    }

    // ── Imagens baixadas (Gerir) ─────────────────────────────────────
    property var imagens: []
    property string confirmarApagar: ""
    function lerImagens() {
        var r = ponte.imagens ? ponte.imagens("listar", "") : "ok|";
        imagens = r.indexOf("ok|") !== 0 || r === "ok|" ? []
            : r.slice(3).split("\n").map(function (l) { var p = l.split("|"); return { canal: p[0], bytes: Number(p[1]), usada: p[2] !== "0" }; });
    }
    function nomeCanal(c) { return c === "noble" ? "24.04 noble" : (c === "focal" ? "20.04 focal" : c); }
    function tamanho(b) {
        return b >= 1073741824 ? (b / 1073741824).toFixed(1) + " GB" : Math.round(b / 1048576) + " MB";
    }
    function imagem(acao, canal) {
        var r = ponte.imagens(acao, canal);
        print("IMAGENS: " + r);
        confirmarApagar = "";
        if (r.indexOf("ok|") !== 0) {
            erroGerir = r;
            return;
        }
        erroGerir = "";
        camada.mensagem = acao === "apagar" ? Idioma.tr("Imagem %1 apagada.").arg(nomeCanal(canal))
                        : Idioma.tr("Baixando de novo %1 (acompanhe em Criar dispositivo).").arg(nomeCanal(canal));
        lerImagens();
    }
    property string erroGerir: ""

    // ── Menu ⋮ (T4): pede o que falta num diálogo e confirma ──────────
    property string pedido: ""
    property string pedidoNome: ""
    property var fotos: []
    property string fotoEscolhida: ""
    property string erroPedido: ""
    function pedir(qual, nome) {
        pedido = qual;
        pedidoNome = nome;
        erroPedido = "";
        fotoEscolhida = "";
        if (qual === "recursos") {
            var v = ponte.menu("ver", nome, "");
            var p = v.indexOf("ok|") === 0 ? v.slice(3).split("|") : ["", ""];
            campoRam.text = p[0];
            campoCpus.text = p[1];
        } else if (qual === "foto") {
            campoFoto.text = "";
        } else if (qual === "voltar") {
            var f = ponte.menu("fotos", nome, "");
            fotos = f.indexOf("ok|") === 0 && f !== "ok|" ? f.slice(3).split("\n") : [];
            if (f.indexOf("erro: ") === 0) erroPedido = f;
        }
        pedindo.visible = true;
    }
    function confirmarPedido() {
        var r;
        if (pedido === "foto" || pedido === "voltar") {
            // Foto e voltar demoram (o `savevm` grava a RAM inteira): vão para o fundo.
            var rotulo = pedido === "foto" ? campoFoto.text.trim() : fotoEscolhida;
            r = ponte.operar(pedido, pedidoNome, rotulo);
            if (r === "ocupado") {
                erroPedido = Idioma.tr("já há uma operação em andamento: espere terminar");
                return;
            }
            if (r !== "ok") {
                erroPedido = r;
                return;
            }
            pedindo.visible = false;
            camada.mensagem = pedido === "foto" ? Idioma.tr("salvando a foto…") : Idioma.tr("voltando à foto…");
            operacoes[pedido] = { nome: pedidoNome, rotulo: rotulo };
            receberOperacoes();
            return;
        }
        if (pedido === "apagar") canalApagado = canalDe(pedidoNome);
        if (pedido === "restaurar" || pedido === "apagar") r = ponte[pedido](pedidoNome);
        else r = ponte.menu("recursos", pedidoNome, campoRam.text + "|" + campoCpus.text);
        print("DISPOSITIVO: " + pedido + " " + r);
        if (r.indexOf("erro: ") === 0 || r.indexOf("erro ") === 0) {
            erroPedido = r;
            return;
        }
        pedindo.visible = false;
        camada.mensagem = ({ recursos: Idioma.tr("Recursos de %1 trocados (valem no próximo ligar).").arg(pedidoNome),
                             restaurar: Idioma.tr("%1 restaurado de fábrica.").arg(pedidoNome),
                             apagar: Idioma.tr("%1 apagado.").arg(pedidoNome) })[pedido];
        atualizar();
        lerImagens();
        // Apagou o último dispositivo que usava uma imagem: oferece liberar o espaço dela.
        // Só a imagem do dispositivo que acabou de sair (não qualquer outra parada no disco).
        if (pedido === "apagar") {
            for (var i = 0; i < imagens.length; i++) {
                if (imagens[i].canal === canalApagado && !imagens[i].usada) {
                    sobra = imagens[i];
                    liberando.visible = true;
                    break;
                }
            }
        }
    }
    property string canalApagado: ""
    // A imagem (canal) que um dispositivo da lista usa: o 4º campo de "nome|aparelho|estado|canal|detalhe".
    function canalDe(nome) {
        for (var i = 0; i < linhas.length; i++) {
            var p = linhas[i].split("|");
            if (p[0] === nome) return p[3] || "";
        }
        return "";
    }
    // A imagem que ficou sem dispositivo (a pergunta "Apagar a imagem também?").
    property var sobra: ({ canal: "", bytes: 0 })

    // Ligar e parar demoram (QEMU, desligar o convidado): rodam no fundo e a
    // janela segue viva. `operacoes` guarda o que espera resposta.
    property var operacoes: ({})

    function operar(qual, nome) {
        var r = ponte.operar(qual, nome, "");
        if (r === "ocupado") {
            erro = Idioma.tr("já há uma operação em andamento: espere terminar");
            return;
        }
        if (r !== "ok") {
            erro = r;
            return;
        }
        erro = "";
        camada.mensagem = qual === "ligar" ? Idioma.tr("ligando…") : Idioma.tr("desligando…");
        operacoes[qual] = { nome: nome, rotulo: "" };
        receberOperacoes();
    }

    function receberOperacoes() {
        for (var qual in operacoes) {
            var r = ponte.operar_resultado(qual);
            if (r === "") {
                continue;
            }
            var contexto = operacoes[qual];
            delete operacoes[qual];
            print("DISPOSITIVO: " + r);
            if (r.indexOf("erro: ") === 0) {
                erro = r;
            } else {
                erro = "";
                camada.mensagem = qual === "foto" ? Idioma.tr("Foto salva em %1.").arg(contexto.nome)
                    : qual === "voltar" ? Idioma.tr("%1 volta à foto %2 no próximo ligar.").arg(contexto.nome).arg(contexto.rotulo)
                    : r;
            }
            atualizar();
        }
        sondaOperacao.running = Object.keys(operacoes).length > 0;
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
            estadoImagem.text = Idioma.tr("ainda não baixada");
            return;
        }
        if (r.indexOf("ok|") === 0) {
            estadoImagem.text = r.slice(3);
            return;
        }
        if (r.indexOf("erro: ") === 0) {
            erro = r;
            estadoImagem.text = Idioma.tr("falhou (tente de novo)");
            return;
        }
        var p = r.split("|");
        if (p.length > 1 && p[1].indexOf("descomprimindo") === 0) {
            estadoImagem.text = Idioma.tr("descomprimindo %1%").arg(p[0]);
            return;
        }
        estadoImagem.text = Idioma.tr("baixando %1%").arg(p[0]) + (p.length > 1 ? " (" + p[1] + ")" : "");
    }

    function criar() {
        if (nome.text.trim() === "") {
            erro = Idioma.tr("Dê um nome ao dispositivo.");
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
        camada.mensagem = Idioma.tr("Dispositivo criado.");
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
                    text: Idioma.tr("Dispositivos")
                    color: estilo.texto
                    font.pixelSize: estilo.tamanhoTitulo
                    font.bold: true
                }
                Row {
                    anchors {
                        right: parent.right
                        verticalCenter: parent.verticalCenter
                    }
                    spacing: 8
                    BotaoPlano {
                        objectName: "prepararTudo"
                        text: Idioma.tr("Preparar tudo")
                        primario: linhas.length === 0
                        onClicked: preparo.abrir()
                    }
                    BotaoPlano {
                        text: Idioma.tr("+ Criar dispositivo")
                        primario: linhas.length > 0
                        onClicked: { erro = ""; criando.visible = true; }
                    }
                }
            }

            Text {
                visible: linhas.length === 0
                width: parent.width
                text: Idioma.tr("Nenhum dispositivo ainda. Use \"Preparar tudo\": ele confere o computador, baixa a imagem e liga o primeiro Ubuntu Touch virtual, mostrando cada passo.")
                color: estilo.textoSecundario
                wrapMode: Text.Wrap
            }

            // Lista: uma linha por dispositivo.
            Rectangle {
                visible: linhas.length > 0
                width: parent.width
                height: listaDisp.height
                radius: 8
                color: estilo.cartao
                border.color: estilo.linha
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
                                color: estilo.linha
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
                                    text: Idioma.tr("▶ Ligar")
                                    primario: true
                                    onClicked: operar("ligar", partes[0])
                                }
                                BotaoPlano {
                                    visible: ligado
                                    text: Idioma.tr("■ Parar")
                                    onClicked: operar("parar", partes[0])
                                }
                                BotaoPlano {
                                    visible: ligado
                                    text: Idioma.tr("⤢ Ver")
                                    onClicked: { if (disp.aoVer) disp.aoVer(partes[0]); }
                                }
                                BotaoPlano {
                                    id: botaoMenu
                                    objectName: "menu:" + partes[0]
                                    text: "⋮"
                                    corTexto: estilo.textoSecundario
                                    dica: Idioma.tr("Mais ações")
                                    onClicked: menuDisp.open()
                                    QQC.Menu {
                                        id: menuDisp
                                        y: botaoMenu.height + 4
                                        background: Rectangle {
                                            implicitWidth: 240
                                            color: estilo.cartao
                                            border.color: estilo.linha
                                        }
                                        ItemMenu {
                                            text: Idioma.tr("Editar recursos…")
                                            enabled: !ligado
                                            onTriggered: disp.pedir("recursos", partes[0])
                                        }
                                        ItemMenu {
                                            text: Idioma.tr("Salvar foto…")
                                            enabled: ligado
                                            onTriggered: disp.pedir("foto", partes[0])
                                        }
                                        ItemMenu {
                                            text: Idioma.tr("Voltar a uma foto…")
                                            enabled: !ligado
                                            onTriggered: disp.pedir("voltar", partes[0])
                                        }
                                        ItemMenu {
                                            text: Idioma.tr("Restaurar de fábrica…")
                                            perigo: true
                                            enabled: !ligado
                                            onTriggered: disp.pedir("restaurar", partes[0])
                                        }
                                        ItemMenu {
                                            text: Idioma.tr("Apagar dispositivo…")
                                            perigo: true
                                            enabled: !ligado
                                            onTriggered: disp.pedir("apagar", partes[0])
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Imagens baixadas (T4): uma linha e o Gerir.
            Row {
                spacing: 12
                Text {
                    objectName: "linhaImagens"
                    anchors.verticalCenter: parent.verticalCenter
                    text: Idioma.tr("Imagens baixadas: ") + (disp.imagens.length === 0 ? Idioma.tr("nenhuma")
                          : disp.imagens.map(function (i) { return disp.nomeCanal(i.canal) + " " + disp.tamanho(i.bytes); }).join(" · "))
                    color: estilo.textoSecundario
                }
                BotaoPlano {
                    objectName: "gerirImagens"
                    visible: disp.imagens.length > 0
                    text: Idioma.tr("Gerir")
                    onClicked: { disp.confirmarApagar = ""; gerindo.visible = true; }
                }
            }

            Text {
                visible: erro !== "" && !criando.visible
                width: parent.width
                text: Idioma.msg(erro)
                color: estilo.estadoCritico
                wrapMode: Text.Wrap
            }
        }
    }

    // T4.1: criar dispositivo (aparelho → sistema e imagem → recursos).
    Dialogo {
        id: criando
        anchors.fill: parent
        titulo: Idioma.tr("Criar dispositivo")
        largura: 520
        onPedeFechar: visible = false

        Text { text: Idioma.tr("1. Aparelho"); color: estilo.texto; font.bold: true }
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

        Text { text: Idioma.tr("2. Sistema"); color: estilo.texto; font.bold: true }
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
                text: Idioma.tr("Imagem:")
                color: estilo.textoSecundario
            }
            Text {
                id: estadoImagem
                objectName: "estadoImagem"
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 220
                color: estilo.texto
                elide: Text.ElideRight
                text: Idioma.tr("ainda não baixada")
            }
            BotaoPlano {
                anchors.verticalCenter: parent.verticalCenter
                text: Idioma.tr("Baixar imagem")
                onClicked: disp.baixar()
            }
        }
        Timer {
            interval: 1000
            repeat: true
            running: disp.visible
            onTriggered: disp.progresso()
        }
        Timer {
            id: sondaOperacao
            interval: 100
            repeat: true
            onTriggered: disp.receberOperacoes()
        }

        Text { text: Idioma.tr("3. Recursos"); color: estilo.texto; font.bold: true }
        Text { text: Idioma.tr("Nome"); color: estilo.textoSecundario }
        CampoTexto {
            id: nome
            width: parent.width
            exemplo: Idioma.tr("fp5")
        }
        Row {
            spacing: 16
            Column {
                spacing: 4
                Text { text: Idioma.tr("RAM (MB)"); color: estilo.textoSecundario }
                CampoTexto {
                    id: ram
                    objectName: "campoRam"
                    width: 110
                    text: "3072"
                }
            }
            Column {
                spacing: 4
                Text { text: Idioma.tr("CPUs"); color: estilo.textoSecundario }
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
            text: Idioma.msg(erro)
            color: estilo.estadoCritico
            wrapMode: Text.Wrap
        }

        acoes: [
            BotaoPlano {
                text: Idioma.tr("Cancelar")
                onClicked: criando.visible = false
            },
            BotaoPlano {
                text: Idioma.tr("Criar")
                primario: true
                onClicked: disp.criar()
            }
        ]
    }

    // Menu ⋮: recursos, fotos e as confirmações de restaurar/apagar.
    Dialogo {
        id: pedindo
        objectName: "pedindo"
        anchors.fill: parent
        // Sem pedido aberto o diálogo nem aparece; "%1" só evita o .arg vazio.
        titulo: (({ recursos: Idioma.tr("Recursos de %1"), foto: Idioma.tr("Salvar foto de %1"), voltar: Idioma.tr("Voltar a uma foto de %1"),
                   restaurar: Idioma.tr("Restaurar de fábrica: %1"), apagar: Idioma.tr("Apagar %1") })[disp.pedido] || "%1").arg(disp.pedidoNome)
        onPedeFechar: visible = false

        Row {
            visible: disp.pedido === "recursos"
            spacing: 16
            Column {
                spacing: 4
                Text { text: Idioma.tr("RAM (MB)"); color: estilo.textoSecundario }
                CampoTexto { id: campoRam; objectName: "campoRecursosRam"; width: 110; exemplo: "3072" }
            }
            Column {
                spacing: 4
                Text { text: Idioma.tr("CPUs"); color: estilo.textoSecundario }
                CampoTexto { id: campoCpus; objectName: "campoRecursosCpus"; width: 80; exemplo: "4" }
            }
        }
        Text {
            visible: disp.pedido === "recursos"
            width: parent.width
            text: Idioma.tr("Valem no próximo ligar.")
            color: estilo.textoSecundario
            wrapMode: Text.Wrap
        }
        Column {
            visible: disp.pedido === "foto"
            width: parent.width
            spacing: 4
            Text { text: Idioma.tr("Nome da foto (letras, números, - e _)"); color: estilo.textoSecundario }
            CampoTexto { id: campoFoto; objectName: "campoFoto"; width: parent.width; exemplo: Idioma.tr("antes-do-teste") }
        }
        Text {
            visible: disp.pedido === "voltar" && disp.fotos.length === 0 && disp.erroPedido === ""
            width: parent.width
            text: Idioma.tr("Nenhuma foto ainda. Ligue o dispositivo e use Salvar foto.")
            color: estilo.textoSecundario
            wrapMode: Text.Wrap
        }
        Repeater {
            model: disp.pedido === "voltar" ? disp.fotos : []
            delegate: BotaoPlano {
                objectName: "foto:" + modelData
                width: parent ? parent.width : 200
                aEsquerda: true
                text: (disp.fotoEscolhida === modelData ? "● " : "○ ") + modelData
                onClicked: disp.fotoEscolhida = modelData
            }
        }
        Text {
            visible: disp.pedido === "voltar" || disp.pedido === "restaurar" || disp.pedido === "apagar"
            width: parent.width
            text: disp.pedido === "voltar" ? Idioma.tr("O disco volta a como estava na foto; o que mudou depois dela se perde.")
                : disp.pedido === "restaurar" ? Idioma.tr("O disco volta ao da imagem: apps instalados, fotos e dados somem.")
                : Idioma.tr("O dispositivo, o disco e as fotos dele saem de vez.")
            color: estilo.texto
            wrapMode: Text.Wrap
        }
        Text {
            visible: disp.erroPedido !== ""
            width: parent.width
            text: Idioma.msg(disp.erroPedido)
            color: estilo.estadoCritico
            wrapMode: Text.Wrap
        }

        acoes: [
            BotaoPlano {
                text: Idioma.tr("Cancelar")
                onClicked: pedindo.visible = false
            },
            BotaoPlano {
                objectName: "confirmarPedido"
                text: ({ recursos: Idioma.tr("Salvar"), foto: Idioma.tr("Salvar foto"), voltar: Idioma.tr("Voltar à foto"),
                         restaurar: Idioma.tr("Restaurar"), apagar: Idioma.tr("Apagar") })[disp.pedido] || "OK"
                primario: true
                enabled: disp.pedido !== "voltar" || disp.fotoEscolhida !== ""
                onClicked: disp.confirmarPedido()
            }
        ]
    }

    // Gerir imagens (T4): atualizar (baixa de novo) ou apagar cada uma.
    // Para os testes de interface alcançarem o assistente.
    property alias preparoItem: preparo

    // Depois de apagar o último dispositivo de uma imagem: o espaço (de 6 a 30 GB) só volta se ela sair.
    Dialogo {
        id: liberando
        objectName: "liberando"
        anchors.fill: parent
        titulo: Idioma.tr("Liberar espaço no disco?")
        largura: 480
        onPedeFechar: visible = false

        Text {
            width: parent.width
            text: Idioma.tr("O dispositivo foi apagado do disco. A imagem do Ubuntu Touch %1 continua guardada e ocupa %2, mas nenhum dispositivo a usa.").arg(disp.nomeCanal(disp.sobra.canal)).arg(disp.tamanho(disp.sobra.bytes))
            color: estilo.texto
            wrapMode: Text.Wrap
        }
        Text {
            width: parent.width
            text: Idioma.tr("Apagar a imagem também libera esse espaço. Se precisar de um emulador de novo, o uStudio baixa a imagem outra vez.")
            color: estilo.textoSecundario
            wrapMode: Text.Wrap
        }
        acoes: [
            BotaoPlano {
                objectName: "manterImagem"
                text: Idioma.tr("Manter a imagem")
                onClicked: liberando.visible = false
            },
            BotaoPlano {
                objectName: "apagarImagemSobra"
                primario: true
                text: Idioma.tr("Apagar a imagem também")
                onClicked: { liberando.visible = false; disp.imagem("apagar", disp.sobra.canal); }
            }
        ]
    }

    Preparo {
        id: preparo
        anchors.fill: parent
        ponte: disp.ponte
        camada: disp.camada
        onTerminou: disp.atualizar()
    }

    Dialogo {
        id: gerindo
        objectName: "gerindo"
        anchors.fill: parent
        titulo: Idioma.tr("Imagens baixadas")
        onPedeFechar: visible = false

        Repeater {
            model: disp.imagens
            delegate: Row {
                spacing: 8
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 200
                    text: disp.nomeCanal(modelData.canal) + " · " + disp.tamanho(modelData.bytes)
                    color: estilo.texto
                }
                BotaoPlano {
                    objectName: "atualizar:" + modelData.canal
                    text: Idioma.tr("Atualizar")
                    onClicked: disp.imagem("atualizar", modelData.canal)
                }
                BotaoPlano {
                    objectName: "apagarImagem:" + modelData.canal
                    text: disp.confirmarApagar === modelData.canal ? Idioma.tr("Confirmar apagar") : Idioma.tr("Apagar")
                    corTexto: estilo.estadoCritico
                    onClicked: {
                        if (disp.confirmarApagar === modelData.canal) disp.imagem("apagar", modelData.canal);
                        else disp.confirmarApagar = modelData.canal;
                    }
                }
            }
        }
        Text {
            width: parent.width
            text: Idioma.tr("A imagem que um dispositivo usa não sai nem atualiza: o disco dele depende dela.")
            color: estilo.textoSecundario
            wrapMode: Text.Wrap
        }
        Text {
            visible: disp.erroGerir !== ""
            width: parent.width
            text: Idioma.msg(disp.erroGerir)
            color: estilo.estadoCritico
            wrapMode: Text.Wrap
        }
        acoes: [
            BotaoPlano {
                text: Idioma.tr("Fechar")
                onClicked: gerindo.visible = false
            }
        ]
    }
}
