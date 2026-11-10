import QtQuick 2.15
import com.ustudio.app 1.0
import QtQuick.Controls 2.15 as QQC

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
        text: (aberto ? "▾ " : "▸ ") + Idioma.tr("Paleta")
        font.bold: true
        onClicked: paleta.aberto = !paleta.aberto
    }

    // ── Ficha do componente (T3.3) ──────────────────────────────────
    // Abre 0,5 s depois de parar o mouse numa peça, ao lado da paleta; fica
    // aberta enquanto o mouse está na peça ou na ficha (para clicar no link).
    property var fichaPeca: null
    function pairar(peca, dentro) {
        if (dentro) {
            fichaPeca = peca;
            fecharFicha.stop();
            if (ficha.opened) ficha.mostrar(); else abrirFicha.restart();
        } else {
            abrirFicha.stop();
            fecharFicha.restart();
        }
    }
    Timer { id: abrirFicha; interval: 500; onTriggered: ficha.mostrar() }
    Timer { id: fecharFicha; interval: 300; onTriggered: if (!sobreFicha.containsMouse) ficha.close() }
    QQC.Popup {
        id: ficha
        objectName: "ficha"
        property var dados: ["", "", ""]
        property string rotulo: ""
        function mostrar() {
            if (!paleta.ponte || !paleta.fichaPeca) return;
            var f = paleta.ponte.ficha(paleta.fichaPeca.tipo);
            if (f === "") return;
            dados = f.split("|");
            rotulo = paleta.fichaPeca.rotulo + " · " + paleta.fichaPeca.tipo;
            x = paleta.width + 8;
            y = paleta.fichaPeca.mapToItem(paleta, 0, 0).y;
            open();
        }
        padding: 10
        closePolicy: QQC.Popup.CloseOnEscape | QQC.Popup.CloseOnPressOutside
        background: Rectangle {
            color: estilo.cartao
            border.color: estilo.linha
            radius: estilo.raioPequeno
        }
        contentItem: MouseArea {
            id: sobreFicha
            hoverEnabled: true
            acceptedButtons: Qt.NoButton
            implicitWidth: 260
            implicitHeight: conteudoFicha.implicitHeight
            onContainsMouseChanged: if (!containsMouse) fecharFicha.restart()
            Column {
                id: conteudoFicha
                width: parent.width
                spacing: 6
                Text {
                    width: parent.width
                    text: ficha.rotulo
                    font.bold: true
                    color: estilo.textoForte
                    elide: Text.ElideRight
                }
                Text {
                    width: parent.width
                    text: ficha.dados[0]
                    color: estilo.texto
                    wrapMode: Text.WordWrap
                }
                Text {
                    width: parent.width
                    visible: ficha.dados[2] !== ""
                    text: Idioma.tr("Propriedades: ") + ficha.dados[2]
                    color: estilo.textoSecundario
                    font.pixelSize: estilo.tamanhoMiudo
                    wrapMode: Text.WordWrap
                }
                Text {
                    objectName: "fichaDoc"
                    visible: ficha.dados[1] !== ""
                    text: Idioma.tr("Documentação oficial ↗")
                    color: estilo.acento
                    font.underline: linkDoc.containsMouse
                    MouseArea {
                        id: linkDoc
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Qt.openUrlExternally(ficha.dados[1])
                    }
                }
            }
        }
    }

    // Peças do catálogo: `{tipo, rotulo, grupo}` na ordem do catálogo (lido
    // uma vez), mais os componentes do projeto no fim ("Meus componentes").
    property var catalogo: []
    onPonteChanged: carregarCatalogo()
    Component.onCompleted: carregarCatalogo()
    function carregarCatalogo() {
        if (!ponte) return;
        catalogo = ponte.componentes().split("\n").filter(function(l) {
            return l !== "" && l.indexOf("erro: ") !== 0;
        }).map(function(l) {
            var p = l.split("|");
            // Rótulo no idioma da interface; a busca acha também pelo português.
            return { tipo: p[0], rotulo: Idioma.tr(p[1]), grupo: p.length > 2 ? p[2] : "Outros",
                     busca: (p.length > 3 && p[3] !== "" ? p[3].split(",") : []).concat([p[1].toLowerCase()]) };
        });
    }
    function pecas() {
        if (!ponte) return [];
        // `versao` muda a cada edição: criar ou apagar componente reaparece aqui.
        var v = ponte.versao;
        var meus = (ponte.componentes_projeto ? ponte.componentes_projeto() : "").split("\n")
            .filter(function(n) { return n !== ""; })
            .map(function(n) {
                var t = n.replace(/\.qml$/, "");
                return { tipo: t, rotulo: t, grupo: "Meus componentes", busca: [] };
            });
        return catalogo.concat(meus);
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
        // Também pelos outros nomes do catálogo ("dropdown" acha a Lista suspensa).
        return peca.rotulo.toLowerCase().indexOf(f) >= 0 || peca.tipo.toLowerCase().indexOf(f) >= 0
            || (peca.busca || []).some(function (b) { return b.indexOf(f) >= 0; });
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
                objectName: "buscaPaleta"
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
                text: Idioma.tr("buscar peça…")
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
                        text: (paleta.grupoAberto(grupo, paleta.gruposAbertos) ? "▾ " : "▸ ") + Idioma.tr(grupo)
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
                        property string rotulo: modelData.rotulo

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
                            onContainsMouseChanged: paleta.pairar(parent, containsMouse)
                            onPressed: {
                                abrirFicha.stop();
                                ficha.close();
                                x0 = mouse.x;
                                y0 = mouse.y;
                                var p = mapToItem(janela.contentItem, mouse.x, mouse.y);
                                janela.iniciarArrasto(parent.tipo, p.x, p.y);
                            }
                            onPositionChanged: {
                                if (!pressed) return;   // só pairando: a ficha cuida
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
