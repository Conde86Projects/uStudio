import QtQuick 2.15
import QtQuick.Window 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Casca do Designer (T27): janela com o `Host.qml` instrumentado num
// `Loader`. Painéis e seleção chegam nas próximas tarefas.
Window {
    id: janela
    visible: true
    title: "uStudio"
    width: 1120
    height: 1200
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
            if (!codigo.lerPagina(pag)) return;
            lista.atual = pag;
            codigo.gotoLinha(parseInt(lin, 10));
            camada.mensagem = msg;
            return;
        }
        camada.mensagem = r;
    }

    Component.onCompleted: {
        fonte = ponte.pagina;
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

    Row {
        anchors.fill: parent
        visible: ponte.erro_inicial === ""

        Column {
            id: esquerda
            width: 220
            height: parent.height

            Paginas {
                id: lista
                width: parent.width
                ponte: ponte
            }

            Tema {
                id: tema
                width: parent.width
                ponte: ponte
                busca: busca
            }

            Padroes {
                id: padroes
                width: parent.width
                ponte: ponte
                camada: camada
            }

            Arvore {
                width: parent.width
                height: parent.height - lista.height - tema.height - padroes.height
                ponte: ponte
                camada: camada
            }
        }

        Column {
            id: meio
            width: parent.width - esquerda.width - direita.width - codigoCol.width
            height: parent.height

            Item {
                width: parent.width
                height: 28
                Rectangle {
                    anchors.fill: parent
                    color: "#2C001E"
                }
                Row {
                    id: barra
                    anchors.fill: parent
                    spacing: 8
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
                Button {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "🔍 Buscar (Ctrl+K)"
                    onClicked: busca.abrir()
                }
                Button {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "▶ Rodar"
                    font.bold: true
                    onClicked: rodarAgora()
                }
                Button {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "+ Novo"
                    onClicked: novo.abrir()
                }
                Button {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Dispositivos"
                    onClicked: dispositivos.abrir()
                }
                Button {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Emulador"
                    onClicked: emulador.abrir("")
                }
                Button {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Console"
                    onClicked: consola.visivel = !consola.visivel
                }
                Button {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Configurações"
                    onClicked: ajustes.abrir()
                }
                }
            }

            Item {
                id: area
                width: parent.width
                height: parent.height - faixa.height - barra.height - consola.height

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

            Item {
                width: parent.width
                height: faixa.height
                Rectangle {
                    anchors.fill: parent
                    color: "#2C001E"
                }
                Text {
                    id: faixa
                    width: parent.width
                    text: camada.mensagem
                    elide: Text.ElideRight
                    color: "white"
                }
            }

            Console {
                id: consola
                width: parent.width
                ponte: ponte
                cons: consolas
                lista: lista
                codigo: codigo
                camada: camada
            }
        }

        Column {
            id: direita
            width: 220
            height: parent.height

            Paleta {
                width: parent.width
                ponte: ponte
                janela: janela
            }

            Propriedades {
                id: propriedades
                width: parent.width
                ponte: ponte
                camada: camada
                codigo: codigo
            }

            Funcoes {
                width: parent.width
                ponte: ponte
                camada: camada
                propriedades: propriedades
            }
        }

        Column {
            id: codigoCol
            width: 240
            height: parent.height

            Codigo {
                id: codigo
                width: parent.width
                height: parent.height
                ponte: ponte
                camada: camada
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
