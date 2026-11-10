// Central de Alertas (M25.2): banners temporários e gaveta de histórico.
// Fala com a ponte por `signal` (`onAviso_chegou`) e `avisos()` — sem
// polling: o que o Rust publica sem signal aparece no próximo `atualizar`
// (a cada gravação, ao fechar a T0 e ao abrir a gaveta). Só tokens do
// Estilo.qml: sem hex, sem px, sem duração crua (Timer.interval é prazo
// funcional, não animação).
import QtQuick 2.15
import com.ustudio.app 1.0
import QtQuick.Controls 2.15 as QQC
import Lomiri.Components 1.3

Item {
    id: raiz
    // Ponte com `avisos` e `dispensar_aviso`.
    property var ponte
    // Altura da barra superior: banners e gaveta ficam abaixo dela.
    property real margemTopo: 0
    // Banners visíveis (faixa) e histórico da gaveta.
    property var faixa: []
    property var historico: []
    property bool gaveta: false
    // Ids já vistos: o mesmo aviso não vira banner duas vezes.
    property var vistos: ({})

    readonly property real larguraGaveta: 340

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    function simbolo(nivel) {
        if (nivel === "critico") return "✖";
        if (nivel === "aviso") return "⚠";
        return "✔";
    }

    function cor(nivel) {
        if (nivel === "critico") return estilo.estadoCritico;
        if (nivel === "aviso") return estilo.estadoAviso;
        return estilo.estadoOk;
    }

    function prazo(nivel) {
        if (nivel === "aviso") return 6000;
        return 4000;
    }

    // `"id|nivel|origem|texto"`, um por linha.
    function linhasDe(r) {
        var itens = [];
        var partes = r.split("\n");
        for (var i = 0; i < partes.length; i++) {
            if (partes[i] === "") continue;
            var c = partes[i].split("|");
            if (c.length < 4) continue;
            itens.push({ id: c[0], nivel: c[1], origem: c[2], texto: c.slice(3).join("|") });
        }
        return itens;
    }

    // Relê o histórico; o que é novo (publicado no Rust, sem signal) vira
    // banner. Na primeira leitura só marca: o passado não pula na tela.
    function atualizar() {
        if (!ponte) return;
        var itens = linhasDe(ponte.avisos());
        var novos = [];
        for (var i = 0; i < itens.length; i++) {
            if (vistos[itens[i].id]) continue;
            vistos[itens[i].id] = true;
            if (lido) novos.push(itens[i]);
        }
        lido = true;
        historico = itens;
        // Muitos de uma vez não enchem a tela: a gaveta guarda todos.
        if (novos.length > 0 && !gaveta) faixa = faixa.concat(novos.slice(-3));
    }
    property bool lido: false

    // Chegada via `signal`: mostra o banner e atualiza a gaveta.
    function mostrar(linha) {
        var itens = linhasDe(linha);
        if (itens.length === 0) return;
        vistos[itens[0].id] = true;
        lido = true;
        faixa = faixa.concat([itens[0]]);
        atualizar();
    }

    function sumir(id) {
        faixa = faixa.filter(function (a) { return a.id !== id; });
    }

    // Dispensar na gaveta tira dos dois lugares.
    function dispensar(id) {
        if (!ponte) return;
        ponte.dispensar_aviso(id);
        sumir(id);
        atualizar();
    }

    function limpar() {
        if (!ponte) return;
        var lista = historico;
        for (var i = 0; i < lista.length; i++) ponte.dispensar_aviso(lista[i].id);
        faixa = [];
        atualizar();
    }

    onGavetaChanged: if (gaveta) atualizar()
    Component.onCompleted: atualizar()

    // Banners no canto direito, abaixo da barra (não cobrem os botões).
    Column {
        id: listaFaixa
        anchors {
            right: parent.right
            rightMargin: raiz.gaveta ? raiz.larguraGaveta + 12 : 16
            top: parent.top
            topMargin: raiz.margemTopo + 12
        }
        width: Math.min(420, raiz.width - 32)
        spacing: 8

        Repeater {
            model: raiz.faixa
            delegate: Rectangle {
                id: banner
                objectName: "banner"
                width: listaFaixa.width
                height: conteudoBanner.height + 20
                radius: estilo.raioMedio
                color: estilo.cartao
                border.color: estilo.linha

                NumberAnimation on opacity {
                    from: 0
                    to: 1
                    duration: estilo.duracaoRapida
                    easing: LomiriAnimation.StandardEasing
                }

                // Crítico fica até dispensar.
                Timer {
                    interval: raiz.prazo(modelData.nivel)
                    running: modelData.nivel !== "critico"
                    onTriggered: raiz.sumir(modelData.id)
                }

                // Segura o clique: atrás do banner está o canvas.
                MouseArea {
                    anchors.fill: parent
                }

                // Faixa do nível, como os cartões do painel Padrões.
                Rectangle {
                    x: 1
                    y: 1
                    width: 3
                    height: parent.height - 2
                    radius: 1
                    color: raiz.cor(modelData.nivel)
                }

                Item {
                    id: conteudoBanner
                    x: 14
                    y: 10
                    width: parent.width - 22
                    height: Math.max(colunaBanner.height, fecharBanner.height)

                    Text {
                        id: simboloBanner
                        text: raiz.simbolo(modelData.nivel)
                        color: raiz.cor(modelData.nivel)
                        font.pixelSize: estilo.tamanhoGrande
                    }
                    Column {
                        id: colunaBanner
                        x: simboloBanner.width + 10
                        width: parent.width - x - fecharBanner.width - 6
                        spacing: 2
                        Text {
                            width: parent.width
                            text: modelData.origem
                            color: estilo.textoSecundario
                            font.pixelSize: estilo.tamanhoMiudo
                            elide: Text.ElideMiddle
                        }
                        Text {
                            width: parent.width
                            text: Idioma.msg(modelData.texto)
                            color: estilo.texto
                            wrapMode: Text.Wrap
                        }
                    }
                    BotaoPlano {
                        id: fecharBanner
                        anchors.right: parent.right
                        text: "×"
                        corTexto: estilo.textoSecundario
                        onClicked: raiz.sumir(modelData.id)
                    }
                }
            }
        }
    }

    // Gaveta lateral de histórico.
    Rectangle {
        id: painelGaveta
        visible: raiz.gaveta
        anchors {
            right: parent.right
            top: parent.top
            topMargin: raiz.margemTopo
            bottom: parent.bottom
        }
        width: raiz.larguraGaveta
        color: estilo.fundoBarra

        // Segura clique e rolagem: atrás da gaveta está o canvas.
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onWheel: wheel.accepted = true
        }

        Rectangle {
            width: 1
            height: parent.height
            color: estilo.linha
        }

        Item {
            id: cabecalhoGaveta
            anchors {
                left: parent.left
                leftMargin: 14
                right: parent.right
                rightMargin: 8
                top: parent.top
            }
            height: 44

            Row {
                anchors.verticalCenter: parent.verticalCenter
                spacing: 8
                Text {
                    text: Idioma.tr("Avisos")
                    font.bold: true
                    color: estilo.textoForte
                    font.pixelSize: estilo.tamanhoGrande
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: raiz.historico.length > 0
                    text: String(raiz.historico.length)
                    color: estilo.acento
                    font.bold: true
                }
            }
            Row {
                anchors {
                    right: parent.right
                    verticalCenter: parent.verticalCenter
                }
                spacing: 2
                BotaoPlano {
                    visible: raiz.historico.length > 0
                    text: Idioma.tr("Limpar tudo")
                    corTexto: estilo.textoSecundario
                    onClicked: raiz.limpar()
                }
                BotaoPlano {
                    text: "×"
                    corTexto: estilo.textoSecundario
                    onClicked: raiz.gaveta = false
                }
            }
            Rectangle {
                anchors.bottom: parent.bottom
                anchors.left: parent.left
                anchors.leftMargin: -14
                anchors.right: parent.right
                anchors.rightMargin: -8
                height: 1
                color: estilo.linha
            }
        }

        // Sem avisos: ✓ e a frase, como o painel Padrões.
        Row {
            visible: raiz.historico.length === 0
            anchors {
                left: parent.left
                leftMargin: 14
                top: cabecalhoGaveta.bottom
                topMargin: 14
            }
            spacing: 6
            Text {
                text: "✓"
                color: estilo.estadoOk
                font.bold: true
            }
            Text {
                text: Idioma.tr("Nenhum aviso.")
                color: estilo.textoSecundario
            }
        }

        Flickable {
            objectName: "rolagemAvisos"
            visible: raiz.historico.length > 0
            anchors {
                left: parent.left
                right: parent.right
                top: cabecalhoGaveta.bottom
                bottom: parent.bottom
            }
            clip: true
            contentWidth: width
            contentHeight: listaGaveta.height + 24
            boundsBehavior: Flickable.StopAtBounds
            QQC.ScrollBar.vertical: QQC.ScrollBar {}

            Column {
                id: listaGaveta
                x: 12
                y: 12
                width: parent.width - 24
                spacing: 8

                Repeater {
                    model: raiz.historico
                    delegate: Rectangle {
                        objectName: "cartaoAviso"
                        width: listaGaveta.width
                        height: Math.max(colunaCartao.height, fecharCartao.height) + 16
                        radius: estilo.raioPequeno
                        color: estilo.cartao
                        border.color: estilo.linha

                        Rectangle {
                            x: 1
                            y: 1
                            width: 3
                            height: parent.height - 2
                            radius: 1
                            color: raiz.cor(modelData.nivel)
                        }
                        Column {
                            id: colunaCartao
                            x: 12
                            y: 8
                            width: parent.width - 12 - fecharCartao.width - 8
                            spacing: 2
                            Text {
                                width: parent.width
                                text: raiz.simbolo(modelData.nivel) + "  " + modelData.origem
                                color: raiz.cor(modelData.nivel)
                                font.pixelSize: estilo.tamanhoMiudo
                                elide: Text.ElideMiddle
                            }
                            Text {
                                width: parent.width
                                text: Idioma.msg(modelData.texto)
                                color: estilo.texto
                                wrapMode: Text.Wrap
                            }
                        }
                        BotaoPlano {
                            id: fecharCartao
                            anchors.right: parent.right
                            anchors.rightMargin: 4
                            y: 4
                            text: "×"
                            corTexto: estilo.textoSecundario
                            dica: ""
                            onClicked: raiz.dispensar(modelData.id)
                        }
                    }
                }
            }
        }
    }
}
