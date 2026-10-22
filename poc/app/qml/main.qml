import QtQuick 2.15
import QtQuick.Window 2.15
import Lomiri.Components 1.3
import com.ustudio.ponte 1.0

// Casca do canvas (T8): faixa com o rótulo da seleção + página instrumentada
// num Loader + SelectionLayer por cima. A janela envolve tudo (o motor não
// exibe raiz Item sozinho — lição da T7).
Window {
    id: janela
    visible: true
    title: "uStudio Canvas"
    width: units.gu(47)
    height: units.gu(104)
    Component.onCompleted: print("QML CARREGOU gu1px=" + units.gu(1))

    Ponte {
        id: ponte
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

        Item {
            id: area
            width: parent.width
            height: parent.height - faixa.height

            Loader {
                id: carregador
                anchors.fill: parent
                source: ponte.pagina
                onLoaded: {
                    print("PAGINA: " + ponte.pagina);
                    // O layout resolve depois do onLoaded: espera um quadro.
                    if (ponte.chave !== "") testeTimer.start();
                }
            }

            Timer {
                id: testeTimer
                interval: 500
                onTriggered: rodarTeste()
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

    // Auto-clique de prova: acha a chave, clica no centro pelo MESMO caminho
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

    function rodarTeste() {
        var item = acharPorNome(carregador.item, ponte.chave);
        if (!item) {
            print("TEST-CLICK: FAIL (chave fora da árvore) " + ponte.chave);
            Qt.quit();
            return;
        }
        var centro = selecao.mapFromItem(item, item.width / 2, item.height / 2);
        selecao.cliqueEm(centro.x, centro.y);
        var ok = ponte.rotulo === ponte.esperado;
        print("TEST-CLICK: " + (ok ? "PASS " : "FAIL ") + ponte.rotulo);
        Qt.quit();
    }
}
