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
                          && ponte.teste_cor === "" && ponte.teste_soltar === "");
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

        Rectangle {
            id: faixaAviso
            width: parent.width
            height: ponte.aviso !== "" ? units.gu(6) : 0
            visible: ponte.aviso !== ""
            color: "#7a1f1f"

            Text {
                anchors {
                    left: parent.left
                    right: parent.right
                    verticalCenter: parent.verticalCenter
                    margins: units.gu(1)
                }
                text: ponte.aviso
                color: "white"
                elide: Text.ElideRight
            }
        }

        Row {
            width: parent.width
            height: parent.height - faixa.height - faixaAviso.height

            Column {
                id: colunaEsq
                width: units.gu(20)
                height: parent.height
                spacing: units.gu(1)

                Palette {
                    id: paleta
                    width: parent.width
                    casca: janela
                }

                ColorPanel {
                    id: painelCor
                    width: parent.width
                    height: parent.height - paleta.height - parent.spacing
                    ponte: ponte
                    onEditou: janela.editouAgora = true
                }
            }

            Item {
                id: area
                width: parent.width - colunaEsq.width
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
                    onTriggered: passoEspera()
                }

                // O observador da pasta (fluxo §5): 250 ms, sempre ligado.
                Timer {
                    id: vigia
                    interval: 250
                    running: true
                    repeat: true
                    onTriggered: {
                        var r = ponte.conferir();
                        if (r !== "igual") print("OBSERVAR: " + r);
                    }
                }

                SelectionLayer {
                    id: selecao
                    anchors.fill: parent
                    z: 100
                    alvo: carregador.item
                    ponte: ponte
                    onEditou: janela.editouAgora = true
                }

                Rectangle {
                    id: fantasma
                    visible: false
                    width: units.gu(16)
                    height: units.gu(6)
                    color: "#E95420"
                    opacity: 0.7
                    z: 500

                    Label {
                        anchors.centerIn: parent
                        text: "Botão"
                        color: "white"
                    }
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
    // A recarga em curso veio de uma edição do canvas (cor ou soltar): se a
    // página não montar com ela, desfaz sozinho.
    property bool editouAgora: false
    // Mensagem para a faixa depois do desfazer automático.
    property string recusa: ""
    // T10: soltar da paleta em fases.
    property int faseSoltar: -1

    function passoEspera() {
        if (ponte.teste_soltar !== "") passoSoltar();
        else if (ponte.teste_cor !== "") passoCor();
        else rodarTeste();
    }

    function aoCarregar() {
        // A página não montou (ex.: propriedade que o tipo não tem).
        if (carregador.item && carregador.item.paginaOk === false) {
            if (editouAgora) {
                editouAgora = false;
                var d = ponte.desfazer();
                recusa = "Desfeito: com essa edição a página não monta (veja o terminal)";
                print("RECUSADA: a página não montou; desfazer: " + d);
            } else {
                ponte.rotulo = "A página não montou (veja o terminal)";
                print("PAGINA: não montou");
            }
            return;
        }
        editouAgora = false;
        if (ponte.teste_soltar !== "") {
            if (faseSoltar === -1) {
                faseSoltar = 0;
                esperaLayout.start();
            } else {
                passoSoltar();
            }
            return;
        }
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
        if (recusa !== "") {
            ponte.rotulo = recusa;
            recusa = "";
            return;
        }
        // Interativo: restaura o rótulo da seleção após recarregar.
        if (ponte.chave !== "") ponte.rotulo = ponte.descrever(ponte.chave);
    }

    // ---- T10: arrasto real e auto-soltar ---------------------------------
    function iniciarArrasto(origem, x, y) {
        selecao.arrastando = true;
        moverArrasto(origem, x, y);
        fantasma.visible = true;
    }

    function moverArrasto(origem, x, y) {
        var p = area.mapFromItem(origem, x, y);
        fantasma.x = p.x - fantasma.width / 2;
        fantasma.y = p.y - fantasma.height / 2;
        selecao.atualizarLinha(p.x, p.y);
    }

    function terminarArrasto(origem, x, y) {
        fantasma.visible = false;
        selecao.arrastando = false;
        var p = area.mapFromItem(origem, x, y);
        print("ARRASTO: ponto na página " + Math.round(p.x) + "," + Math.round(p.y)
              + " (página " + Math.round(area.width) + "x" + Math.round(area.height) + ")");
        if (p.x < 0 || p.y < 0 || p.x > area.width || p.y > area.height) {
            cancelarArrasto("Soltou fora da página: arraste até uma Column ou Row");
            return false;
        }
        return selecao.soltarEm(p.x, p.y);
    }

    function cancelarArrasto(motivo) {
        fantasma.visible = false;
        selecao.arrastando = false;
        selecao.esconderLinha();
        ponte.rotulo = motivo;
        print("ARRASTO: cancelado — " + motivo);
    }

    // Acha o item marcado cujo rótulo começa com "<id> ·".
    function acharPorRotuloId(item, id) {
        if (!item) return null;
        if (item.objectName && item.objectName.indexOf("us:") === 0) {
            var rot = ponte.descrever(item.objectName);
            if (rot.indexOf(id + " · ") === 0) return item;
        }
        for (var i = 0; i < item.children.length; i++) {
            var r = acharPorRotuloId(item.children[i], id);
            if (r) return r;
        }
        return null;
    }

    function passoSoltar() {
        if (faseSoltar === 0) {
            var partes = ponte.teste_soltar.split(",");
            var pai = acharPorRotuloId(carregador.item, partes[0]);
            if (!pai) {
                print("TEST-SOLTAR: FAIL pai fora da árvore " + partes[0]);
                Qt.quit();
                return;
            }
            var gp = selecao.pontoPara(pai, parseInt(partes[1], 10));
            // `<pai>,<índice>,mouse`: o mesmo caminho do arrasto real, com
            // as coordenadas na peça da paleta (como o MouseArea entrega).
            var solto;
            if (partes[2] === "mouse") {
                var peca = paleta.peca;
                var q = peca.mapFromItem(selecao, gp.x, gp.y);
                iniciarArrasto(peca, peca.width / 2, peca.height / 2);
                moverArrasto(peca, q.x, q.y);
                solto = terminarArrasto(peca, q.x, q.y);
            } else {
                solto = selecao.soltarEm(gp.x, gp.y);
            }
            if (!solto) {
                print("TEST-SOLTAR: FAIL soltar");
                Qt.quit();
                return;
            }
            if (ponte.rotulo.indexOf("button1 · Button · ") !== 0) {
                print("TEST-SOLTAR: FAIL seleção " + ponte.rotulo);
                Qt.quit();
                return;
            }
            print("TEST-SOLTAR: PASS " + ponte.rotulo);
            faseSoltar = 1;
            // O inserir recarregou; a fase 1 chega no onLoaded.
        } else if (faseSoltar === 1) {
            var ok = ponte.rotulo.indexOf("button1 · Button · ") === 0;
            print("TEST-SOLTAR: RECARREGOU " + (ok ? "PASS " : "FAIL ") + ponte.rotulo);
            Qt.quit();
        }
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
            editouAgora = true;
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
