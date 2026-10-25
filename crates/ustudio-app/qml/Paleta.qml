import QtQuick 2.15

// Paleta (T31): peças do catálogo; arrastar solta um fantasma que segue o
// mouse e insere no canvas (a casca roteia as coordenadas até a camada).
// Busca por nome ou tipo; peças agrupadas pelo `group` do catálogo, cada
// grupo dobra. Com busca, mostra as que combinam, de todos os grupos.
Column {
    id: paleta
    spacing: 4

    property var ponte: null
    property var janela: null
    property bool aberto: true
    // Dentro de uma Secao, ela dobra; o botão próprio some.
    property bool comTitulo: true
    // Grupos abertos, separados por "|" (string para as ligações reagirem).
    property string gruposAbertos: "Básicos"

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    BotaoPlano {
        visible: comTitulo
        width: paleta.width
        text: (aberto ? "▾ " : "▸ ") + "Paleta"
        font.bold: true
        onClicked: paleta.aberto = !paleta.aberto
    }

    // Peças do catálogo: `{tipo, rotulo, grupo}` na ordem do catálogo.
    function pecas() {
        if (!ponte) return [];
        return ponte.componentes().split("\n").filter(function(l) {
            return l !== "" && l.indexOf("erro: ") !== 0;
        }).map(function(l) {
            var p = l.split("|");
            return { tipo: p[0], rotulo: p[1], grupo: p.length > 2 ? p[2] : "Outros" };
        });
    }

    function grupos() {
        var vistos = [];
        var lista = pecas();
        for (var i = 0; i < lista.length; i++) {
            if (vistos.indexOf(lista[i].grupo) < 0) vistos.push(lista[i].grupo);
        }
        return vistos;
    }

    function combina(peca, filtro) {
        var f = filtro.toLowerCase();
        return peca.rotulo.toLowerCase().indexOf(f) >= 0 || peca.tipo.toLowerCase().indexOf(f) >= 0;
    }

    function grupoAberto(grupo, abertos) {
        return abertos.split("|").indexOf(grupo) >= 0;
    }

    function alternar(grupo) {
        var lista = gruposAbertos === "" ? [] : gruposAbertos.split("|");
        var i = lista.indexOf(grupo);
        if (i >= 0) lista.splice(i, 1); else lista.push(grupo);
        gruposAbertos = lista.join("|");
    }

    Column {
        visible: aberto
        width: paleta.width
        spacing: 2

        // Campo de busca.
        Rectangle {
            width: paleta.width
            height: 28
            radius: estilo.raioPequeno
            color: estilo.campo
            border.color: busca.activeFocus ? estilo.elo : estilo.bordaCampo

            TextInput {
                id: busca
                anchors {
                    fill: parent
                    leftMargin: 8
                    rightMargin: 8
                }
                verticalAlignment: TextInput.AlignVCenter
                color: estilo.texto
                clip: true
                selectByMouse: true
            }
            Text {
                anchors {
                    left: parent.left
                    leftMargin: 8
                    verticalCenter: parent.verticalCenter
                }
                visible: busca.text === "" && !busca.activeFocus
                text: "buscar peça…"
                color: estilo.textoSecundario
            }
        }

        Repeater {
            model: busca.text === "" ? paleta.grupos() : [""]
            delegate: Column {
                property string grupo: modelData
                width: paleta.width
                spacing: 2

                // Cabeçalho do grupo (some durante a busca).
                Rectangle {
                    visible: grupo !== ""
                    width: paleta.width
                    height: 24
                    radius: estilo.raioPequeno
                    color: toqueGrupo.containsMouse ? estilo.superficie : "transparent"
                    Text {
                        anchors {
                            left: parent.left
                            leftMargin: 4
                            verticalCenter: parent.verticalCenter
                        }
                        text: (paleta.grupoAberto(grupo, paleta.gruposAbertos) ? "▾ " : "▸ ") + grupo
                        color: estilo.textoSecundario
                    }
                    MouseArea {
                        id: toqueGrupo
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: paleta.alternar(grupo)
                    }
                }

                Repeater {
                    model: {
                        var todas = paleta.pecas();
                        if (grupo === "") return todas.filter(function(p) { return paleta.combina(p, busca.text); });
                        if (!paleta.grupoAberto(grupo, paleta.gruposAbertos)) return [];
                        return todas.filter(function(p) { return p.grupo === grupo; });
                    }
                    delegate: Rectangle {
                        width: paleta.width
                        height: 28
                        radius: estilo.raioPequeno
                        color: toque.containsMouse ? estilo.superficie : "transparent"

                        property string tipo: modelData.tipo

                        Text {
                            anchors {
                                left: parent.left
                                leftMargin: 18
                                right: parent.right
                                verticalCenter: parent.verticalCenter
                            }
                            text: modelData.rotulo
                            color: estilo.texto
                            elide: Text.ElideRight
                        }

                        MouseArea {
                            id: toque
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.OpenHandCursor
                            // A coluna rola; sem isto, arrastar a peça viraria rolagem.
                            preventStealing: true
                            property real x0: 0
                            property real y0: 0
                            onPressed: {
                                x0 = mouse.x;
                                y0 = mouse.y;
                                var p = mapToItem(janela.contentItem, mouse.x, mouse.y);
                                janela.iniciarArrasto(parent.tipo, p.x, p.y);
                            }
                            onPositionChanged: {
                                var p = mapToItem(janela.contentItem, mouse.x, mouse.y);
                                janela.moverArrasto(p.x, p.y);
                            }
                            onReleased: {
                                var andou = Math.abs(mouse.x - x0) + Math.abs(mouse.y - y0);
                                var p = mapToItem(janela.contentItem, mouse.x, mouse.y);
                                janela.terminarArrasto(parent.tipo, p.x, p.y, andou);
                            }
                        }
                    }
                }
            }
        }
    }
}
