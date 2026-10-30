// Central de Alertas (M25.2): banners temporários e gaveta de histórico.
// Fala com a ponte por `signal` (`onAvisoChegou`) e `avisos()` — sem
// polling. Só tokens do Estilo.qml: sem hex, sem px, sem duração crua
// (Timer.interval é prazo funcional, não animação).
import QtQuick 2.15

Item {
    id: raiz
    // Ponte com `notificar`, `avisos` e `dispensar_aviso`.
    property var ponte
    // Banners visíveis (faixa) e histórico da gaveta.
    property var faixa: []
    property var historico: []
    property bool gaveta: false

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

    function atualizar() {
        if (!ponte) return;
        historico = linhasDe(ponte.avisos());
    }

    // Chegada via `signal`: mostra o banner e atualiza a gaveta.
    function mostrar(linha) {
        var itens = linhasDe(linha);
        if (itens.length === 0) return;
        faixa.push(itens[0]);
        faixaChanged();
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

    Component.onCompleted: atualizar()

    // Faixa de banners no topo.
    Column {
        id: listaFaixa
        anchors {
            left: parent.left
            right: parent.right
            top: parent.top
            topMargin: 8
        }
        spacing: 8

        Repeater {
            model: raiz.faixa
            delegate: Rectangle {
                width: listaFaixa.width
                color: estilo.cartao
                border.color: estilo.linha
                radius: estilo.raioMedio

                Timer {
                    interval: raiz.prazo(modelData.nivel)
                    running: modelData.nivel !== "critico"
                    onTriggered: raiz.sumir(modelData.id)
                }

                Row {
                    anchors {
                        left: parent.left
                        right: parent.right
                        top: parent.top
                        bottom: parent.bottom
                        margins: 10
                    }
                    spacing: 10

                    Text {
                        width: 18
                        text: raiz.simbolo(modelData.nivel)
                        color: raiz.cor(modelData.nivel)
                        font.pixelSize: estilo.tamanhoGrande
                    }
                    Text {
                        width: parent.width - 70
                        text: modelData.texto
                        color: estilo.texto
                        wrapMode: Text.Wrap
                    }
                    Text {
                        width: 18
                        text: "×"
                        color: estilo.textoSecundario
                        font.pixelSize: estilo.tamanhoGrande

                        MouseArea {
                            anchors.fill: parent
                            onClicked: raiz.sumir(modelData.id)
                        }
                    }
                }
            }
        }
    }

    // Gaveta lateral de histórico.
    Rectangle {
        visible: raiz.gaveta
        anchors {
            right: parent.right
            top: parent.top
            bottom: parent.bottom
        }
        width: 320
        color: estilo.fundoTrilho
        border.color: estilo.linha

        Column {
            id: listaGaveta
            anchors {
                left: parent.left
                right: parent.right
                top: parent.top
                bottom: parent.bottom
                margins: 12
            }
            spacing: 8

            Row {
                width: parent.width
                spacing: 10

                Text {
                    text: "Avisos"
                    font.bold: true
                    color: estilo.texto
                    font.pixelSize: estilo.tamanhoGrande
                }
                Text {
                    text: "(" + raiz.historico.length + ")"
                    color: estilo.textoSecundario
                    font.pixelSize: estilo.tamanhoGrande
                }
                Text {
                    text: "×"
                    color: estilo.textoSecundario
                    font.pixelSize: estilo.tamanhoGrande

                    MouseArea {
                        anchors.fill: parent
                        onClicked: raiz.gaveta = false
                    }
                }
            }

            Text {
                visible: raiz.historico.length === 0
                text: "Sem avisos."
                color: estilo.textoApagado
                font.pixelSize: estilo.tamanhoMedio
            }

            Repeater {
                model: raiz.historico
                delegate: Rectangle {
                    width: listaGaveta.width
                    color: estilo.cartao
                    border.color: estilo.linha
                    radius: estilo.raioPequeno

                    Row {
                        anchors {
                            left: parent.left
                            right: parent.right
                            top: parent.top
                            bottom: parent.bottom
                            margins: 8
                        }
                        spacing: 8

                        Text {
                            width: 18
                            text: raiz.simbolo(modelData.nivel)
                            color: raiz.cor(modelData.nivel)
                            font.pixelSize: estilo.tamanhoMedio
                        }
                        Column {
                            width: parent.width - 60
                            spacing: 2

                            Text {
                                text: modelData.origem
                                font.bold: true
                                color: estilo.texto
                                font.pixelSize: estilo.tamanhoMedio
                                wrapMode: Text.Wrap
                                width: parent.width
                            }
                            Text {
                                text: modelData.texto
                                color: estilo.textoSecundario
                                font.pixelSize: estilo.tamanhoMedio
                                wrapMode: Text.Wrap
                                width: parent.width
                            }
                        }
                        Text {
                            width: 18
                            text: "×"
                            color: estilo.textoSecundario
                            font.pixelSize: estilo.tamanhoMedio

                            MouseArea {
                                anchors.fill: parent
                                onClicked: raiz.dispensar(modelData.id)
                            }
                        }
                    }
                }
            }
        }
    }
}
