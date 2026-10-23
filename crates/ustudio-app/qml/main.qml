import QtQuick 2.15
import QtQuick.Window 2.15
import QtQuick.Controls 2.15 as QQC
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Casca do Designer (T27): janela com o `Host.qml` instrumentado num
// `Loader`. Layout do doc/telas.md T3: barra de cima com as ações globais,
// três colunas com divisórias que se arrastam (montar · canvas · ajustar),
// seções que dobram, Código opcional ao lado do canvas e barra de baixo.
Window {
    id: janela
    visible: true
    title: "uStudio"
    // Abre ocupando a maior parte da tela; as colunas acompanham.
    width: Math.max(minimumWidth, Math.round(Screen.desktopAvailableWidth * 0.85))
    height: Math.max(minimumHeight, Math.round(Screen.desktopAvailableHeight * 0.85))
    minimumWidth: 960
    minimumHeight: 600
    // Fundo explícito: o padrão do Window é branco no Wayland e preto no
    // Xvfb, e os painéis escrevem em branco.
    color: "#2c2c2c"

    Ponte {
        id: ponte
    }

    // Fantasma do arrasto da paleta (T31): segue o mouse, some ao soltar.
    property string arrastoTipo: ""
    Rectangle {
        id: fantasma
        visible: false
        width: 120
        height: 30
        color: "#E95420"
        opacity: 0.7
        z: 500
        Text {
            anchors.centerIn: parent
            text: janela.arrastoTipo
            color: "white"
        }
    }

    function iniciarArrasto(tipo, x, y) {
        if (modo !== "canvas") {
            camada.mensagem = "Modo Teste: só usa.";
            print("TESTE: arrasto travado");
            return;
        }
        arrastoTipo = tipo;
        fantasma.x = x - 60;
        fantasma.y = y - 15;
        fantasma.visible = true;
    }

    function moverArrasto(x, y) {
        fantasma.x = x - 60;
        fantasma.y = y - 15;
    }

    function terminarArrasto(tipo, x, y, andou) {
        fantasma.visible = false;
        if (modo !== "canvas") {
            return;
        }
        if (andou < 12) {
            camada.mensagem = "Segure a peça e arraste até a página (só clicar não insere).";
            print("PALETA: clique curto, sem inserir");
            return;
        }
        var p = camada.mapFromItem(janela.contentItem, x, y);
        camada.inserirEm(tipo, p.x, p.y);
    }

    // A URL muda a cada versão (v1, v2, …): recarrega do disco sem
    // depender de limpar o cache do motor (ausente no cxx-qt 0.10).
    property string fonte: ""

    // Modo do centro: `canvas` edita, `teste` só usa (T41).
    property string modo: "canvas"

    function entrarTeste() {
        var r = teste.entrar();
        if (r === "ok") {
            modo = "teste";
        } else {
            camada.mensagem = r;
        }
    }

    // ▶ Rodar (T42): grava o pendente, checa tudo, roda `clickable desktop`.
    function rodarAgora() {
        if (!codigo.salvar()) return;
        var r = ponte.rodar();
        print("RODAR: " + r);
        if (r.indexOf("ok|") === 0) {
            camada.mensagem = "Rodando no desktop (log em " + r.slice(3) + ").";
            return;
        }
        if (r.indexOf("erro-sintaxe|") === 0) {
            var resto = r.slice("erro-sintaxe|".length);
            var i1 = resto.indexOf("|");
            var i2 = resto.indexOf("|", i1 + 1);
            var pag = resto.slice(0, i1);
            var lin = resto.slice(i1 + 1, i2);
            var msg = resto.slice(i2 + 1);
            codigo.aberto = true;
            if (!codigo.lerPagina(pag)) return;
            lista.atual = pag;
            codigo.gotoLinha(parseInt(lin, 10));
            camada.mensagem = msg;
            return;
        }
        camada.mensagem = r;
    }

    // Desenvolvimento: `--tamanho=LxA` fixa a janela, `--codigo` abre o
    // painel Código e `--captura=arq.png` salva uma imagem da janela
    // depois que a página carrega, e fecha.
    function argumento(nome) {
        var args = Qt.application.arguments;
        for (var i = 0; i < args.length; i++) {
            if (args[i].indexOf(nome + "=") === 0) return args[i].slice(nome.length + 1);
        }
        return "";
    }
    property string captura: argumento("--captura")

    Timer {
        id: capturar
        interval: 1500
        onTriggered: janela.contentItem.grabToImage(function(r) {
            print("CAPTURA: " + (r.saveToFile(janela.captura) ? "ok " : "falhou ") + janela.captura);
            Qt.quit();
        })
    }

    Component.onCompleted: {
        var tamanho = argumento("--tamanho").split("x");
        if (tamanho.length === 2) {
            width = parseInt(tamanho[0], 10);
            height = parseInt(tamanho[1], 10);
        }
        fonte = ponte.pagina;
        if (Qt.application.arguments.indexOf("--codigo") >= 0) codigo.aberto = true;
        if (captura !== "") capturar.start();
    }

    Connections {
        target: ponte
        // Passa por "" para o Loader largar a versão velha (sem quebrar o
        // `source: fonte`: nunca atribuir ao `source` direto, senão o
        // vínculo morre e o canvas fica preto).
        function onPaginaChanged() {
            fonte = "";
            Qt.callLater(function() { fonte = ponte.pagina; });
        }
    }

    // Observador (T34): cada 1 s confere edição fora do Designer.
    Timer {
        interval: 1000
        running: true
        repeat: true
        onTriggered: {
            if (!ponte) return;
            var r = ponte.conferir();
            if (r === "igual" || r === "") return;
            if (r.indexOf("mudou ") === 0) {
                camada.pendente = camada.chaveSel;
                camada.mensagem = "Arquivo atualizado de fora: " + r.slice(6) + ".";
            } else {
                camada.mensagem = r;
            }
            print("OLHAR: " + r);
        }
    }

    Text {
        anchors.centerIn: parent
        visible: ponte.erro_inicial !== ""
        text: ponte.erro_inicial
        color: "red"
        wrapMode: Text.Wrap
        width: parent.width - 40
    }

    // Fundo de verdade (o `color` do Window não entra na captura).
    Rectangle {
        anchors.fill: parent
        color: "#2c2c2c"
        z: -1
    }

    Item {
        id: designer
        anchors.fill: parent
        visible: ponte.erro_inicial === ""

        // Barra de cima: página aberta e ações globais.
        Rectangle {
            id: topo
            anchors {
                left: parent.left
                right: parent.right
                top: parent.top
            }
            height: 36
            color: "#2C001E"

            Row {
                anchors {
                    fill: parent
                    leftMargin: 10
                    rightMargin: 10
                }
                spacing: 6

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: lista.atual !== "" ? lista.atual : "uStudio"
                    color: "white"
                    font.bold: true
                }
                Item { width: 12; height: 1 }
                Button {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "🔍 Buscar (Ctrl+K)"
                    onClicked: busca.abrir()
                }
                Button {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "↶ Desfazer"
                    onClicked: funcoes.desfazer()
                }
                Button {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "</> Código"
                    font.bold: codigo.aberto
                    opacity: codigo.aberto ? 1.0 : 0.6
                    onClicked: codigo.aberto = !codigo.aberto
                }
                Button {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "▶ Rodar"
                    font.bold: true
                    onClicked: rodarAgora()
                }
                Item { width: 12; height: 1 }
                // Janela larga: os secundários ficam à vista; estreita: no "Mais".
                Row {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 6
                    visible: janela.width >= 1300
                    Button { text: "+ Novo"; onClicked: novo.abrir() }
                    Button { text: "Dispositivos"; onClicked: dispositivos.abrir() }
                    Button { text: "Emulador"; onClicked: emulador.abrir("") }
                    Button { text: "Console"; onClicked: consola.visivel = !consola.visivel }
                    Button { text: "Configurações"; onClicked: ajustes.abrir() }
                }
                Button {
                    id: botaoMais
                    anchors.verticalCenter: parent.verticalCenter
                    visible: janela.width < 1300
                    text: "Mais ▾"
                    onClicked: menuMais.open()

                    QQC.Menu {
                        id: menuMais
                        y: botaoMais.height
                        QQC.MenuItem { text: "+ Novo projeto"; onTriggered: novo.abrir() }
                        QQC.MenuItem { text: "Dispositivos"; onTriggered: dispositivos.abrir() }
                        QQC.MenuItem { text: "Emulador"; onTriggered: emulador.abrir("") }
                        QQC.MenuItem { text: "Console"; onTriggered: consola.visivel = !consola.visivel }
                        QQC.MenuItem { text: "Configurações"; onTriggered: ajustes.abrir() }
                    }
                }
            }
        }

        // Barra de baixo: seleção e mensagens.
        Rectangle {
            id: rodape
            anchors {
                left: parent.left
                right: parent.right
                bottom: parent.bottom
            }
            height: 26
            color: "#2C001E"
            Text {
                id: faixa
                anchors {
                    fill: parent
                    leftMargin: 10
                    rightMargin: 10
                }
                verticalAlignment: Text.AlignVCenter
                text: camada.mensagem
                elide: Text.ElideRight
                color: "white"
            }
        }

        Console {
            id: consola
            anchors {
                left: parent.left
                right: parent.right
                bottom: rodape.top
            }
            ponte: ponte
            cons: consolas
            lista: lista
            codigo: codigo
            camada: camada
        }

        QQC.SplitView {
            id: colunas
            anchors {
                left: parent.left
                right: parent.right
                top: topo.bottom
                bottom: consola.top
            }
            orientation: Qt.Horizontal
            handle: Rectangle {
                implicitWidth: 6
                color: QQC.SplitHandle.pressed ? "#E95420"
                     : (QQC.SplitHandle.hovered ? "#666666" : "#3a3a3a")
            }

            // Esquerda: montar (Páginas, Árvore, Paleta).
            QQC.ScrollView {
                id: esquerda
                QQC.SplitView.preferredWidth: Math.round(colunas.width * 0.2)
                QQC.SplitView.minimumWidth: 200
                clip: true
                contentWidth: availableWidth

                Column {
                    width: esquerda.availableWidth

                    Secao {
                        width: parent.width
                        titulo: "Páginas"
                        Paginas {
                            id: lista
                            width: parent.width
                            comTitulo: false
                            ponte: ponte
                        }
                    }
                    Secao {
                        width: parent.width
                        titulo: "Árvore"
                        Arvore {
                            width: parent.width
                            comTitulo: false
                            ponte: ponte
                            camada: camada
                        }
                    }
                    Secao {
                        width: parent.width
                        titulo: "Paleta"
                        Paleta {
                            width: parent.width
                            comTitulo: false
                            ponte: ponte
                            janela: janela
                        }
                    }
                }
            }

            // Centro: Canvas, Teste ou Mapa, com o Código ao lado.
            Item {
                QQC.SplitView.fillWidth: true
                QQC.SplitView.minimumWidth: 320

                Rectangle {
                    id: abas
                    anchors {
                        left: parent.left
                        right: parent.right
                        top: parent.top
                    }
                    height: 32
                    color: "#333333"

                    Row {
                        anchors {
                            fill: parent
                            leftMargin: 8
                        }
                        spacing: 6
                        Button {
                            anchors.verticalCenter: parent.verticalCenter
                            text: "Canvas"
                            font.bold: modo === "canvas"
                            opacity: modo === "canvas" ? 1.0 : 0.5
                            onClicked: modo = "canvas"
                        }
                        Button {
                            anchors.verticalCenter: parent.verticalCenter
                            text: "Teste"
                            font.bold: modo === "teste"
                            opacity: modo === "teste" ? 1.0 : 0.5
                            onClicked: entrarTeste()
                        }
                        Button {
                            anchors.verticalCenter: parent.verticalCenter
                            text: "Mapa"
                            font.bold: modo === "mapa"
                            opacity: modo === "mapa" ? 1.0 : 0.5
                            onClicked: { modo = "mapa"; roteiro.recarregar(); }
                        }
                    }
                }

                QQC.SplitView {
                    id: centro
                    anchors {
                        left: parent.left
                        right: parent.right
                        top: abas.bottom
                        bottom: parent.bottom
                    }
                    orientation: Qt.Horizontal
                    handle: Rectangle {
                        implicitWidth: 6
                        color: QQC.SplitHandle.pressed ? "#E95420"
                             : (QQC.SplitHandle.hovered ? "#666666" : "#3a3a3a")
                    }

                    Item {
                        id: area
                        QQC.SplitView.fillWidth: true
                        QQC.SplitView.minimumWidth: 240
                        clip: true

                        Loader {
                            id: carregador
                            anchors.fill: parent
                            visible: modo === "canvas"
                            source: fonte
                            onLoaded: {
                                camada.alvo = carregador.item;
                                if (camada.pendente !== "") {
                                    camada.selecionar(camada.pendente);
                                    camada.pendente = "";
                                }
                            }
                        }

                        SelectionLayer {
                            id: camada
                            anchors.fill: parent
                            visible: modo === "canvas"
                            ponte: ponte
                        }

                        ModoTeste {
                            id: teste
                            anchors.fill: parent
                            visible: modo === "teste"
                            ponte: ponte
                        }

                        Storyboard {
                            id: roteiro
                            anchors.fill: parent
                            visible: modo === "mapa"
                            ponte: ponte
                            camada: camada
                            lista: lista
                            janela: janela
                        }
                    }

                    // O SplitView dimensiona este Item; o Código (uma Column)
                    // só o preenche, sem disputar o tamanho com o divisor.
                    Item {
                        visible: codigo.aberto
                        QQC.SplitView.preferredWidth: Math.round(centro.width * 0.4)
                        QQC.SplitView.minimumWidth: 240

                        Codigo {
                            id: codigo
                            anchors.fill: parent
                            aberto: false
                            ponte: ponte
                            camada: camada
                        }
                    }
                }
            }

            // Direita: ajustar o selecionado (Propriedades, Funções, Tema, Padrões).
            QQC.ScrollView {
                id: direita
                QQC.SplitView.preferredWidth: Math.round(colunas.width * 0.24)
                QQC.SplitView.minimumWidth: 240
                clip: true
                contentWidth: availableWidth

                Column {
                    width: direita.availableWidth

                    Secao {
                        width: parent.width
                        titulo: "Propriedades"
                        Propriedades {
                            id: propriedades
                            width: parent.width
                            comTitulo: false
                            ponte: ponte
                            camada: camada
                            codigo: codigo
                        }
                    }
                    Secao {
                        width: parent.width
                        titulo: "Funções"
                        Funcoes {
                            id: funcoes
                            width: parent.width
                            comTitulo: false
                            comDesfazer: false
                            ponte: ponte
                            camada: camada
                            propriedades: propriedades
                        }
                    }
                    Secao {
                        width: parent.width
                        titulo: "Tema"
                        aberto: false
                        Tema {
                            id: tema
                            width: parent.width
                            comTitulo: false
                            ponte: ponte
                            busca: busca
                        }
                    }
                    Secao {
                        width: parent.width
                        titulo: "Padrões"
                        aberto: false
                        selo: {
                            var n = padroes.avisos(padroes.chaveAtual()).length;
                            return n > 0 ? String(n) : "";
                        }
                        Padroes {
                            id: padroes
                            width: parent.width
                            comTitulo: false
                            ponte: ponte
                            camada: camada
                        }
                    }
                }
            }
        }
    }

    Shortcut {
        sequence: "Ctrl+K"
        onActivated: busca.abrir()
    }

    Shortcut {
        sequence: "Ctrl+J"
        onActivated: consola.visivel = !consola.visivel
    }

    Shortcut {
        sequence: "Escape"
        enabled: busca.visible
        onActivated: busca.fechar()
    }

    Shortcut {
        sequence: "Escape"
        enabled: modo === "teste" && !busca.visible
        onActivated: modo = "canvas"
    }

    Shortcut {
        sequence: "Escape"
        enabled: modo === "mapa" && !busca.visible
        onActivated: modo = "canvas"
    }

    Busca {
        id: busca
        ponte: ponte
        camada: camada
        lista: lista
    }

    NovoProjeto {
        id: novo
        anchors.fill: parent
        ponte: ponte
        lista: lista
        camada: camada
    }

    PonteDispositivos {
        id: disp
    }

    PonteConsole {
        id: consolas
    }

    PonteConfig {
        id: conf
    }

    Configuracoes {
        id: ajustes
        anchors.fill: parent
        ponte: conf
        camada: camada
    }

    Dispositivos {
        id: dispositivos
        anchors.fill: parent
        ponte: disp
        camada: camada
    }

    Emulador {
        id: emulador
        anchors.fill: parent
        ponte: disp
        camada: camada
    }
}
