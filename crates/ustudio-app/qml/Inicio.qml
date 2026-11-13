import QtQuick 2.15
import QtQuick.Controls 2.15 as QQC
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Tela de Início (T1, #38): tela inteira ao lado da barra lateral, com os
// projetos recentes em cartões e as ações. Abrir um recente cai no canvas.
Rectangle {
    id: tela
    visible: false
    z: 500
    color: estilo.fundo

    property var ponte
    property var inicio
    property var camada

    property var aoNovo
    // Novo projeto já com o modelo escolhido (vazio, login, lista, abas).
    property var aoModelo
    property var aoAmbiente

    property var linhas: []
    property string erro: ""

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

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

    // Abrir… usa o seletor de pasta do sistema (Nautilus, Dolphin…); sem
    // ele, o seletor do uStudio.
    function abrirNativo() {
        erro = "";
        var r = inicio ? inicio.escolher_pasta() : "sem-nativo";
        if (r === "ok") esperaNativo.start();
        else if (r !== "ocupado") abrirSeletor();   // ocupado: o seletor já está na tela
    }
    Timer {
        id: esperaNativo
        interval: 200
        repeat: true
        onTriggered: {
            var r = inicio.pasta_escolhida();
            if (r === "") return;
            stop();
            if (r.indexOf("ok|") !== 0) return;
            pastaAtual = r.slice(3);
            confirmarPasta();
        }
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
        aoAbrir(r, pastaAtual);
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
            itens.push({ caminho: c[0], nome: c[1], existe: c[2] === "1",
                         pagina: c.length > 3 ? c[3] : "",
                         quando: c.length > 4 ? parseInt(c[4], 10) : 0,
                         miniatura: c.length > 5 ? c[5] : "" });
        }
        linhas = itens;
        erro = "";
    }

    function abrirRecente(caminho, existe) {
        if (!existe) {
            erro = Idioma.tr("pasta não encontrada: %1 (apagada ou movida)").arg(caminho);
            return;
        }
        var r = ponte.abrir_projeto(caminho);
        print("INICIO abrir: " + r);
        aoAbrir(r, caminho);
    }

    // "hoje 14:05", "ontem" ou a data.
    function quandoTexto(seg) {
        if (!seg) return "";
        var d = new Date(seg * 1000);
        var hoje = new Date();
        var ontem = new Date(hoje.getFullYear(), hoje.getMonth(), hoje.getDate() - 1);
        if (d.toDateString() === hoje.toDateString())
            return Idioma.tr("hoje %1").arg(Qt.formatTime(d, "hh:mm"));
        if (d.toDateString() === ontem.toDateString()) return "ontem";
        return Qt.formatDate(d, "dd/MM/yyyy");
    }

    // Resposta do abrir: `importar|N` é projeto com as páginas soltas em
    // `qml/`; o Importar leva para `qml/pages`, com confirmação (mexe nos
    // arquivos da pessoa).
    property string paraImportar: ""
    property int soltas: 0
    function aoAbrir(r, caminho) {
        if (r.indexOf("ok|") === 0) {
            fechar();
        } else if (r.indexOf("importar|") === 0) {
            soltas = parseInt(r.split("|")[1], 10);
            paraImportar = caminho;
        } else {
            erro = r;
        }
    }
    function confirmarImportar() {
        var caminho = paraImportar;
        paraImportar = "";
        var r = ponte.importar_projeto(caminho);
        print("INICIO importar: " + r);
        aoAbrir(r, caminho);
    }

    // Lixeira com confirmação: o projeto some da pasta (dá para restaurar
    // pela lixeira do sistema).
    property string paraLixeira: ""
    function confirmarLixeira() {
        var r = inicio.lixeira(paraLixeira);
        print("INICIO lixeira: " + r);
        paraLixeira = "";
        atualizar();
        if (r !== "ok") erro = r;
    }

    // Link de arquivo: cada pedaço codificado (`#`, `%`, `?` no nome da
    // pasta não viram parte do endereço).
    function urlDe(caminho) {
        return "file://" + caminho.split("/").map(encodeURIComponent).join("/");
    }

    function esquecer(caminho) {
        if (inicio && inicio.esquecer) inicio.esquecer(caminho);
        atualizar();
    }

    // Busca nos recentes (nome ou caminho).
    property string filtro: ""
    readonly property var visiveis: linhas.filter(function (l) {
        var q = filtro.toLowerCase();
        return q === "" || l.nome.toLowerCase().indexOf(q) >= 0
            || l.caminho.toLowerCase().indexOf(q) >= 0;
    })

    readonly property var modelos: [
        { id: "vazio", nome: "App vazio" },
        { id: "login", nome: "Login" },
        { id: "lista", nome: "Lista" },
        { id: "abas", nome: "Abas" }
    ]

    // Clique no fundo não passa para o Designer embaixo.
    MouseArea {
        anchors.fill: parent
    }

    // Coluna das ações, como a tela inicial dos editores de imagem.
    Rectangle {
        id: coluna
        width: 200
        height: parent.height
        color: estilo.fundoBarra
        Rectangle {
            anchors.right: parent.right
            width: 1
            height: parent.height
            color: estilo.linha
        }

        Column {
            x: 14
            y: 18
            width: parent.width - 28
            spacing: 6
            Text {
                text: Idioma.tr("uStudio")
                color: estilo.textoForte
                font.bold: true
                font.pixelSize: estilo.tamanhoGrande
            }
            Item { width: 1; height: 10 }
            BotaoPlano {
                objectName: "novo"
                width: parent.width
                aEsquerda: true
                primario: true
                text: Idioma.tr("+ Novo projeto")
                onClicked: { if (aoNovo) aoNovo(); }
            }
            BotaoPlano {
                objectName: "abrir"
                width: parent.width
                aEsquerda: true
                text: Idioma.tr("▤ Abrir…")
                onClicked: tela.abrirNativo()
            }
            Item { width: 1; height: 14 }
            // Início, Dispositivos e Configurações ficam na barra fina, que
            // aparece em todas as telas; aqui só o que é desta tela.
            BotaoPlano {
                objectName: "ambiente"
                width: parent.width
                aEsquerda: true
                corTexto: estilo.textoSecundario
                text: Idioma.tr("✔ Verificar ambiente")
                onClicked: { if (aoAmbiente) aoAmbiente(); }
            }
        }
    }

    Flickable {
        anchors {
            left: coluna.right
            right: parent.right
            top: parent.top
            bottom: parent.bottom
        }
        contentWidth: width
        contentHeight: conteudo.height + 48
        clip: true

        Column {
            id: conteudo
            x: 28
            y: 22
            width: Math.min(parent.width - 56, 1100)
            spacing: 10

            Text {
                text: linhas.length > 0 ? Idioma.tr("Bem-vindo de volta") : Idioma.tr("Bem-vindo ao uStudio")
                color: estilo.textoForte
                font.bold: true
                font.pixelSize: estilo.tamanhoGrande
            }
            Text {
                text: linhas.length > 0 ? Idioma.tr("Comece um app ou continue de onde parou.")
                                        : Idioma.tr("Crie apps para Ubuntu Touch vendo a tela de verdade.")
                color: estilo.textoSecundario
            }
            Item { width: 1; height: 6 }

            // Seletor de pasta do uStudio (quando o sistema não tem um).
            Rectangle {
                visible: escolhendo
                width: parent.width
                height: seletor.height + 24
                radius: estilo.raioMedio
                color: estilo.cartao
                border.color: estilo.linha

                Column {
                    id: seletor
                    x: 12
                    y: 12
                    width: parent.width - 24
                    spacing: 6
                    Text {
                        width: parent.width
                        text: Idioma.tr("Abrir pasta: ") + pastaAtual
                        color: estilo.texto
                        elide: Text.ElideMiddle
                    }
                    Row {
                        spacing: 8
                        BotaoPlano {
                            text: Idioma.tr("↑ Subir")
                            onClicked: tela.subir()
                        }
                        BotaoPlano {
                            text: Idioma.tr("Abrir esta pasta")
                            primario: true
                            onClicked: tela.confirmarPasta()
                        }
                        BotaoPlano {
                            text: Idioma.tr("Cancelar")
                            onClicked: { escolhendo = false; }
                        }
                    }
                    Repeater {
                        model: subpastas
                        delegate: BotaoPlano {
                            width: seletor.width
                            aEsquerda: true
                            text: "▸ " + modelData
                            onClicked: tela.entrar(modelData)
                        }
                    }
                }
            }

            Text {
                text: Idioma.tr("Começar com um modelo")
                color: estilo.textoSecundario
                font.pixelSize: estilo.tamanhoMiudo
            }
            Row {
                id: fileiraModelos
                width: parent.width
                spacing: 12
                Repeater {
                    model: tela.modelos
                    delegate: Rectangle {
                        objectName: "modelo:" + modelData.id
                        width: Math.min(170, (fileiraModelos.width - 36) / 4)
                        height: 104
                        radius: estilo.raioMedio
                        color: toqueModelo.containsMouse ? estilo.superficie : estilo.cartao
                        border.color: toqueModelo.activeFocus ? estilo.acento
                                                              : (toqueModelo.containsMouse ? estilo.elo : estilo.linha)
                        border.width: toqueModelo.activeFocus ? 2 : 1
                        // Teclado (M38): o Tab alcança e o Enter/Espaço ativam.
                        function ativar() { if (aoModelo) aoModelo(modelData.id); }

                        // Desenho do modelo: cabeçalho e o que vem na página.
                        Rectangle {
                            id: desenho
                            x: 10
                            y: 10
                            width: parent.width - 20
                            height: 58
                            radius: estilo.raioPequeno
                            color: estilo.fundoCanvas
                            border.color: modelData.id === "vazio" ? estilo.bordaCampo : "transparent"
                            Column {
                                visible: modelData.id === "login"
                                x: 10; y: 10
                                width: parent.width - 20
                                spacing: 6
                                Rectangle { width: parent.width; height: 8; radius: 2; color: estilo.bordaCampo }
                                Rectangle { width: parent.width * 0.6; height: 10; radius: 2; color: estilo.acento }
                            }
                            Column {
                                visible: modelData.id === "lista"
                                x: 10; y: 10
                                width: parent.width - 20
                                spacing: 6
                                Repeater {
                                    model: 3
                                    Rectangle { width: desenho.width - 20; height: 7; radius: 2; color: estilo.bordaCampo }
                                }
                            }
                            Row {
                                visible: modelData.id === "abas"
                                x: 8
                                anchors.bottom: parent.bottom
                                anchors.bottomMargin: 8
                                spacing: 4
                                Repeater {
                                    model: 3
                                    Rectangle {
                                        width: (desenho.width - 24) / 3
                                        height: 8
                                        radius: 2
                                        color: index === 0 ? estilo.acento : estilo.bordaCampo
                                    }
                                }
                            }
                        }
                        Text {
                            x: 10
                            anchors.top: desenho.bottom
                            anchors.topMargin: 10
                            text: Idioma.tr(modelData.nome)
                            color: estilo.texto
                        }
                        MouseArea {
                            id: toqueModelo
                            objectName: "modelo:" + modelData.id
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            activeFocusOnTab: true
                            Keys.onReturnPressed: ativar()
                            Keys.onSpacePressed: ativar()
                            onClicked: ativar()
                        }
                    }
                }
            }

            Item { width: 1; height: 8 }

            // Alinhado à borda direita dos modelos (não solto no fim da tela).
            Item {
                width: fileiraModelos.childrenRect.width
                height: buscaRecentes.height
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: Idioma.tr("Recentes")
                    color: estilo.textoSecundario
                    font.pixelSize: estilo.tamanhoMiudo
                }
                CampoTexto {
                    id: buscaRecentes
                    objectName: "busca"
                    anchors.right: parent.right
                    width: 220
                    visible: linhas.length > 0
                    exemplo: Idioma.tr("buscar nos recentes…")
                    onTextChanged: tela.filtro = text
                }
            }

            Text {
                visible: linhas.length === 0
                width: parent.width
                text: Idioma.tr("Nenhum projeto recente. Crie um projeto novo ou abra a pasta de um que já existe.")
                color: estilo.textoSecundario
                wrapMode: Text.Wrap
            }

            // Recentes em cartões com a miniatura da página.
            Flow {
                id: lista
                objectName: "linhasInicio"
                width: parent.width
                spacing: 12

                Repeater {
                    model: tela.visiveis
                    delegate: Rectangle {
                        width: 210
                        height: 236
                        radius: estilo.raioMedio
                        color: toqueCartao.containsMouse && modelData.existe ? estilo.superficie : estilo.cartao
                        border.color: toqueCartao.activeFocus ? estilo.acento
                                                              : (toqueCartao.containsMouse && modelData.existe ? estilo.elo : estilo.linha)
                        border.width: toqueCartao.activeFocus ? 2 : 1
                        // Teclado (M38): o Tab alcança e o Enter/Espaço ativam.
                        function ativar() { tela.abrirRecente(modelData.caminho, modelData.existe); }

                        Rectangle {
                            id: quadro
                            x: 10
                            y: 10
                            width: parent.width - 20
                            height: 150
                            radius: estilo.raioPequeno
                            color: estilo.fundoCanvas
                            clip: true
                            Image {
                                id: mini
                                anchors.fill: parent
                                anchors.margins: 8
                                visible: modelData.existe && modelData.miniatura !== ""
                                source: visible ? tela.urlDe(modelData.miniatura) + "?v=" + modelData.quando : ""
                                fillMode: Image.PreserveAspectFit
                                cache: false
                                asynchronous: true
                            }
                            // Sem miniatura ainda: o contorno do aparelho.
                            Rectangle {
                                visible: modelData.existe && !mini.visible
                                anchors.centerIn: parent
                                width: 60
                                height: 120
                                radius: estilo.raioMedio
                                color: "transparent"
                                border.color: estilo.bordaCampo
                            }
                            Text {
                                visible: !modelData.existe
                                anchors.centerIn: parent
                                text: Idioma.tr("pasta não encontrada")
                                color: estilo.textoApagado
                                font.pixelSize: estilo.tamanhoMiudo
                            }
                        }
                        Column {
                            x: 12
                            anchors.top: quadro.bottom
                            anchors.topMargin: 10
                            width: parent.width - 24
                            spacing: 3
                            Text {
                                width: parent.width
                                text: Idioma.tr(modelData.nome)
                                color: modelData.existe ? estilo.texto : estilo.textoSecundario
                                font.bold: true
                                elide: Text.ElideRight
                            }
                            Text {
                                visible: modelData.existe
                                width: parent.width
                                text: [modelData.pagina, tela.quandoTexto(modelData.quando)]
                                      .filter(function (t) { return t !== ""; }).join(" · ")
                                color: estilo.textoApagado
                                font.pixelSize: estilo.tamanhoMiudo
                                elide: Text.ElideRight
                            }
                            Text {
                                width: parent.width
                                text: modelData.caminho
                                color: estilo.textoApagado
                                font.pixelSize: estilo.tamanhoMiudo
                                elide: Text.ElideMiddle
                            }
                        }
                        MouseArea {
                            id: toqueCartao
                            objectName: "cartao:" + modelData.nome
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: modelData.existe ? Qt.PointingHandCursor : Qt.ArrowCursor
                            activeFocusOnTab: true
                            Keys.onReturnPressed: ativar()
                            Keys.onSpacePressed: ativar()
                            onClicked: ativar()
                        }
                        // ⋯ com as ações do projeto.
                        BotaoPlano {
                            id: botaoMais
                            objectName: "maisCartao"
                            visible: modelData.existe
                            anchors.right: parent.right
                            anchors.rightMargin: 4
                            anchors.top: quadro.bottom
                            anchors.topMargin: 4
                            text: "⋯"
                            corTexto: estilo.textoSecundario
                            dica: Idioma.tr("Ações do projeto")
                            onClicked: menuCartao.open()
                            QQC.Menu {
                                id: menuCartao
                                y: botaoMais.height + 4
                                background: Rectangle {
                                    implicitWidth: 220
                                    color: estilo.cartao
                                    border.color: estilo.linha
                                }
                                ItemMenu {
                                    text: Idioma.tr("Abrir")
                                    onTriggered: tela.abrirRecente(modelData.caminho, true)
                                }
                                ItemMenu {
                                    text: Idioma.tr("Mostrar na pasta")
                                    onTriggered: Qt.openUrlExternally(tela.urlDe(modelData.caminho))
                                }
                                ItemMenu {
                                    text: Idioma.tr("Remover da lista")
                                    onTriggered: tela.esquecer(modelData.caminho)
                                }
                                QQC.MenuSeparator {
                                    contentItem: Rectangle {
                                        implicitHeight: 1
                                        color: estilo.linha
                                    }
                                }
                                ItemMenu {
                                    objectName: "itemLixeira"
                                    text: Idioma.tr("Mover para a lixeira…")
                                    perigo: true
                                    onTriggered: tela.paraLixeira = modelData.caminho
                                }
                            }
                        }
                        BotaoPlano {
                            objectName: "remover:" + modelData.nome
                            visible: !modelData.existe
                            anchors.right: parent.right
                            anchors.rightMargin: 6
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: 6
                            text: Idioma.tr("remover da lista")
                            corTexto: estilo.elo
                            onClicked: tela.esquecer(modelData.caminho)
                        }
                    }
                }
            }

            Text {
                objectName: "erroInicio"
                visible: erro !== ""
                width: parent.width
                text: Idioma.msg(erro)
                color: estilo.estadoCritico
                wrapMode: Text.Wrap
            }
        }
    }

    Dialogo {
        anchors.fill: parent
        visible: tela.paraImportar !== ""
        titulo: Idioma.tr("Importar as páginas?")
        largura: 460
        onPedeFechar: tela.paraImportar = ""
        Text {
            width: parent.width
            text: Idioma.tr("O uStudio procura as páginas em qml/pages, e este projeto tem %1 página(s) em outro lugar dentro de qml/. Importar move esses arquivos para qml/pages e acerta os caminhos (import, Qt.resolvedUrl, source, .qrc) no projeto. O Main.qml fica onde está.").arg(tela.soltas)
                  + "\n\n" + Idioma.tr("Isso altera os arquivos do projeto. Antes de mexer, o uStudio guarda uma cópia do que vai mudar numa pasta ao lado do projeto (nome.antes-do-importar-NÚMERO); se algo falhar no meio, tudo volta ao que era.")
            color: estilo.texto
            wrapMode: Text.Wrap
        }
        acoes: [
            BotaoPlano {
                text: Idioma.tr("Cancelar")
                onClicked: tela.paraImportar = ""
            },
            BotaoPlano {
                objectName: "confirmaImportar"
                text: Idioma.tr("Importar")
                primario: true
                onClicked: tela.confirmarImportar()
            }
        ]
    }

    Dialogo {
        anchors.fill: parent
        visible: tela.paraLixeira !== ""
        titulo: Idioma.tr("Mover para a lixeira?")
        largura: 460
        onPedeFechar: tela.paraLixeira = ""
        Text {
            width: parent.width
            text: Idioma.tr("A pasta ") + tela.paraLixeira + Idioma.tr(" vai para a lixeira do sistema, com todos os arquivos do projeto. Dá para restaurar pela lixeira.")
            color: estilo.texto
            wrapMode: Text.Wrap
        }
        acoes: [
            BotaoPlano {
                text: Idioma.tr("Cancelar")
                onClicked: tela.paraLixeira = ""
            },
            BotaoPlano {
                objectName: "confirmaLixeira"
                text: Idioma.tr("Mover para a lixeira")
                primario: true
                onClicked: tela.confirmarLixeira()
            }
        ]
    }
}
