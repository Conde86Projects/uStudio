import QtQuick 2.15
import QtQuick.Window 2.15
import Lomiri.Components 1.3
import com.ustudio.ponte 1.0

// Casca do canvas (T8+T9): faixa com o rótulo, painel de cor ao lado da
// página instrumentada num Loader + SelectionLayer por cima. A janela
// envolve tudo (o motor não exibe raiz Item sozinho — lição da T7).
Window {
    id: janela
    visible: true
    title: "uStudio Canvas"
    width: units.gu(67)
    height: units.gu(104)
    Component.onCompleted: {
        print("QML CARREGOU gu1px=" + units.gu(1));
        modoTesteClick = (ponte.chave !== "" && ponte.esperado !== ""
                          && ponte.teste_cor === "");
        fonte = ponte.pagina;
    }

    // Ctrl+Z desfaz no disco (mesmo invokable do auto-teste).
    Item {
        focus: true
        Keys.onPressed: {
            if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_Z) {
                print("DESFAZER: " + ponte.desfazer());
                event.accepted = true;
            }
        }
    }

    Ponte {
        id: ponte
    }

    // A URL muda a cada versão (v0, v1, …): recarrega do disco sem
    // depender de limpar o cache do motor (ausente no cxx-qt 0.10).
    property string fonte: ""
    onFonteChanged: {
        if (fonte !== "") carregador.source = fonte;
    }

    Connections {
        target: ponte
        onPaginaChanged: {
            carregador.source = "";
            Qt.callLater(function() { fonte = ponte.pagina; });
        }
    }

    Column {
        anchors.fill: parent

        Rectangle {
            id: faixa
            width: parent.width
            height: units.gu(8)
            color: "#2c2c2c"

            Text {
                anchors {
                    left: parent.left
                    right: parent.right
                    verticalCenter: parent.verticalCenter
                    margins: units.gu(1)
                }
                text: ponte.rotulo !== "" ? ponte.rotulo : "clique num objeto…"
                color: "white"
                elide: Text.ElideRight
            }
        }

        Row {
            width: parent.width
            height: parent.height - faixa.height

            ColorPanel {
                id: painelCor
                width: units.gu(20)
                height: parent.height
                ponte: ponte
            }

            Item {
                id: area
                width: parent.width - painelCor.width
                height: parent.height

                Loader {
                    id: carregador
                    anchors.fill: parent
                    onLoaded: {
                        print("PAGINA: " + fonte);
                        aoCarregar();
                    }
                }

                Timer {
                    id: esperaLayout
                    interval: 500
                    onTriggered: {
                        if (ponte.teste_cor !== "") passoCor();
                        else rodarTeste();
                    }
                }

                SelectionLayer {
                    id: selecao
                    anchors.fill: parent
                    z: 100
                    alvo: carregador.item
                    ponte: ponte
                }
            }
        }
    }

    // Auto-clique da T8: acha a chave, clica no centro pelo MESMO caminho
    // do clique real e confere o rótulo. Sem coordenadas mágicas.
    function acharPorNome(item, nome) {
        if (!item) return null;
        if (item.objectName === nome) return item;
        for (var i = 0; i < item.children.length; i++) {
            var r = acharPorNome(item.children[i], nome);
            if (r) return r;
        }
        return null;
    }

    function clicarNaChave() {
        var item = acharPorNome(carregador.item, ponte.chave);
        if (!item) {
            print("TEST-CLICK: FAIL (chave fora da árvore) " + ponte.chave);
            return false;
        }
        var centro = selecao.mapFromItem(item, item.width / 2, item.height / 2);
        selecao.cliqueEm(centro.x, centro.y);
        return true;
    }

    function rodarTeste() {
        if (!clicarNaChave()) {
            Qt.quit();
            return;
        }
        var ok = ponte.rotulo === ponte.esperado;
        print("TEST-CLICK: " + (ok ? "PASS " : "FAIL ") + ponte.rotulo);
        Qt.quit();
    }

    // T8 mantido: sem teste de cor, só o clique.
    // T9: teste de cor em fases (o recarregar cruza o onLoaded).
    property int faseCor: -1
    property double t0cor: 0
    property bool modoTesteClick: false

    function aoCarregar() {
        if (ponte.teste_cor !== "") {
            if (faseCor === -1) {
                faseCor = 0;
                esperaLayout.start();
            } else {
                passoCor();
            }
            return;
        }
        if (modoTesteClick) {
            modoTesteClick = false;
            esperaLayout.start();
            return;
        }
        // Interativo: restaura o rótulo da seleção após recarregar.
        if (ponte.chave !== "") ponte.rotulo = ponte.descrever(ponte.chave);
    }

    function passoCor() {
        if (faseCor === 0) {
            // Fase 0: seleciona e aplica.
            if (!clicarNaChave()) {
                Qt.quit();
                return;
            }
            if (ponte.rotulo !== ponte.esperado) {
                print("TEST-COR: FAIL seleção " + ponte.rotulo);
                Qt.quit();
                return;
            }
            t0cor = Date.now();
            var r = ponte.aplicar_cor(ponte.chave, ponte.teste_cor);
            print("TEST-COR: APLICADA " + r);
            if (r.indexOf("ok ") !== 0) {
                Qt.quit();
                return;
            }
            faseCor = 1;
            // O onPaginaChanged recarrega; a fase 1 chega no onLoaded.
        } else if (faseCor === 1) {
            // Fase 1: seleção mantida + tempo + (opcional) desfazer.
            var dt = Date.now() - t0cor;
            ponte.rotulo = ponte.descrever(ponte.chave);
            var mantida = ponte.rotulo === ponte.esperado;
            print("TEST-COR: SELECAO-MANTIDA " + (mantida ? "PASS " : "FAIL ")
                  + ponte.rotulo + " em " + dt + "ms");
            if (!mantida) {
                Qt.quit();
                return;
            }
            if (ponte.teste_desfaz) {
                var d = ponte.desfazer();
                print("TEST-COR: DESFEITA " + d);
                if (d.indexOf("ok") !== 0) {
                    Qt.quit();
                    return;
                }
                faseCor = 2;
            } else {
                Qt.quit();
            }
        } else if (faseCor === 2) {
            print("TEST-COR: FIM " + ponte.descrever(ponte.chave));
            Qt.quit();
        }
    }
}
