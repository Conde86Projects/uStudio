import QtQuick 2.15
import "../../qml" as Designer

// Cena do menu do componente: SelectionLayer real sobre uma página falsa
// marcada (Column com um Rectangle dentro) e ponte falsa que registra.
Item {
    id: raiz
    width: 400
    height: 300

    QtObject {
        id: ponteFalsa
        property var chamadas: []
        property int versao: 0
        property string arvoreTexto: "0|us:A.qml#1|form · Column\n1|us:A.qml#2|caixa · Rectangle\n1|us:A.qml#3|entrar · Button"
        function arvore() { return arvoreTexto; }
        function mover(obj, pai, indice) {
            chamadas = chamadas.concat(["mover " + obj + " " + pai + " " + indice]);
            return "ok|" + obj + "|entrar · Button";
        }
        function descrever(c) {
            if (c === "us:A.qml#1") return "form · Column · A.qml:10";
            if (c === "us:A.qml#4") return "cartao · Cartao · A.qml:30";
            if (c === "us:A.qml#7") return "solto · Cartao · A.qml:34";
            if (c === "us:A.qml#6") return "etiqueta · Label · A.qml:32";
            if (c === "us:A.qml#10") return "rep · Repeater · A.qml:40";
            return "caixa · Rectangle · A.qml:12";
        }
        // Contador mutado (não reatribuído): lê-lo não vira dependência do
        // binding que chama componentes_projeto.
        property var leituras: ({ n: 0 })
        function componentes_projeto() { leituras.n++; return "Cartao.qml"; }
        function componente(acao, nome) {
            chamadas = chamadas.concat(["componente " + acao + " " + nome]);
            return "ok|" + nome + ".qml";
        }
        function usos_do_id(c) {
            return c === "us:A.qml#1" ? "A.qml:40" : "";
        }
        function excluir(c) {
            chamadas = chamadas.concat(["excluir " + c]);
            return "ok";
        }
    }

    Item {
        id: pagina
        anchors.fill: parent
        Column {
            objectName: "us:A.qml#1"
            x: 20
            y: 20
            width: 200
            height: 200
            Rectangle {
                objectName: "us:A.qml#2"
                width: 120
                height: 60
                color: "gray"
            }
        }
        Item {
            objectName: "us:A.qml#4"
            x: 20
            y: 230
            width: 100
            height: 40
            Rectangle {
                objectName: "us:A.qml#6"
                x: 10
                y: 10
                width: 60
                height: 30
                color: "gray"
            }
        }
        // Lista sem `clip` com um item rolado para fora que cobre a peça de baixo.
        Item {
            objectName: "us:A.qml#8"
            x: 20
            y: 275
            width: 80
            height: 20
            Rectangle {
                objectName: "us:A.qml#9"
                y: -40
                width: 60
                height: 30
                color: "gray"
            }
        }
        // Repetidor de 3 itens: ele não tem tamanho, os itens ficam na Row.
        Row {
            x: 130
            y: 275
            spacing: 4
            Repeater {
                objectName: "us:A.qml#10"
                model: 3
                Rectangle {
                    width: 18
                    height: 18
                    color: "gray"
                }
            }
        }
        // Instância de componente de altura 0 que desenha para fora do retângulo.
        Item {
            objectName: "us:A.qml#7"
            x: 150
            y: 230
            width: 100
            height: 0
            Rectangle {
                width: 60
                height: 30
                color: "gray"
            }
        }
    }

    // Árvore ao lado da página (x 240): o botão direito pede o mesmo menu.
    Designer.Arvore {
        id: arv
        objectName: "arvore"
        comTitulo: false
        x: 240
        y: 20
        width: 150
        ponte: ponteFalsa
        camada: camada
        onMenuPedido: raiz.menu = "arvore:" + camada.pais().map(function (p) { return p.nome; }).join(",")
    }

    Designer.SelectionLayer {
        id: camada
        width: 230
        height: parent.height
        alvo: pagina
        ponte: ponteFalsa
        etiquetasSempre: raiz.sempre
        onMenuPedido: raiz.menu = camada.pais().map(function (p) { return p.nome; }).join(",")
    }

    // Tecla Delete da cena: espelha o guardião do main.qml (a tecla só
    // exclui com o designer à vista, seleção e sem diálogo/campo de texto;
    // aqui `pausa` resume os diálogos e o campo). Via real: QTest keyClick.
    QtObject {
        id: janelaFalsa
        property string modo: "canvas"
        property string vista: "designer"
        property bool pausa: false
    }
    Shortcut {
        sequences: [StandardKey.Delete]
        enabled: janelaFalsa.modo === "canvas" && janelaFalsa.vista === "designer"
                 && camada.chaveSel !== "" && !janelaFalsa.pausa
        onActivated: camada.excluirSelecionado()
    }
    function pausar() {
        janelaFalsa.pausa = !janelaFalsa.pausa;
        return janelaFalsa.pausa ? "pausado" : "livre";
    }

    // Clicar no que o componente desenha fora do próprio retângulo marca o componente.
    function cliqueNoQueSobra() {
        camada.chaveSel = "";
        camada.cliqueEm(170, 245);
        var r = camada.chaveSel;
        camada.chaveSel = "";   // não deixa seleção para os próximos testes
        return r;
    }
    // O item rolado da lista (fora do retângulo dela) não rouba o clique da peça de baixo.
    function cliqueNaListaRolada() {
        camada.chaveSel = "";
        camada.cliqueEm(40, 245);
        var r = camada.chaveSel;
        camada.chaveSel = "";
        return r;
    }
    // A moldura do Repetidor cerca os 3 itens: x 130..202 (3 × 18 + 2 × 4), y 275..293.
    function molduraDoRepetidor() {
        camada.selecionar("us:A.qml#10");
        var m = null;
        for (var i = 0; i < camada.children.length; i++) {
            if (camada.children[i].objectName === "moldura") m = camada.children[i];
        }
        var r = m.visible + ":" + m.x + "," + m.y + " " + m.width + "x" + m.height;
        camada.chaveSel = "";
        return r;
    }
    property string menu: ""
    property bool sempre: false
    function etiquetas() { return camada.etiquetas.map(function (e) { return e.texto; }).join(","); }
    function estado() { return camada.chaveSel + "|" + raiz.menu; }
    function visiveis() { return arv.ocultas.filter(function (o) { return !o; }).length; }
    function selecionarCaixa() { camada.chaveSel = ""; camada.selecionar("us:A.qml#2"); return visiveis(); }
    // Página de verdade: Page > PageHeader + Column > TextField. Soltar
    // antes do cabeçalho (filho da Page) é recusado; na borda da Column,
    // vira "dentro". Mudar a estrutura esquece os recolhidos sem id.
    // (Em dois passos: a Column só reposiciona as linhas no quadro seguinte.)
    function regrasPreparar() {
        arv.fechados = ({});
        ponteFalsa.arvoreTexto = "0|us:B#0|pagina · Page\n1|us:B#1|PageHeader (sem id)\n1|us:B#2|form · Column\n2|us:B#3|campo · TextField";
        ponteFalsa.versao++;
    }
    function regrasMedir() {
        arv.arrastado = 3;
        arv.mirar(10, 26 * 1 + 3);
        var cab = arv.alvo + ":" + arv.zona;
        arv.mirar(10, 26 * 2 + 3);
        var form = arv.alvo + ":" + arv.zona;
        arv.arrastado = -1;
        arv.alvo = -1;
        arv.alternar(1);
        var antes = Object.keys(arv.fechados).join(",");
        ponteFalsa.arvoreTexto = "0|us:B#0|pagina · Page\n1|us:B#1|form · Column\n2|us:B#2|campo · TextField\n1|us:B#3|PageHeader (sem id)";
        ponteFalsa.versao++;
        return cab + "|" + form + "|" + antes + "|" + Object.keys(arv.fechados).join(",");
    }
    function chamadasJ() { return ponteFalsa.chamadas.join(","); }
    function nChamadas() { return ponteFalsa.chamadas.length; }
    function sel() { return camada.chaveSel; }
    function zerarLeituras() { ponteFalsa.leituras.n = 0; return "ok"; }
    function leituras() { return ponteFalsa.leituras.n; }
    function excluir() {
        var ok = camada.excluirSelecionado();
        return ok + "|" + camada.chaveSel + "|" + ponteFalsa.chamadas.join(",") + "|" + camada.mensagem;
    }
    // Id usado: o primeiro Excluir só avisa; o segundo exclui.
    function excluirUsado() {
        camada.chaveSel = "us:A.qml#1";
        var um = camada.excluirSelecionado() + ":" + camada.mensagem;
        camada.chaveSel = "us:A.qml#1";
        var dois = camada.excluirSelecionado() + ":" + ponteFalsa.chamadas.slice(-1)[0];
        return um + "|" + dois;
    }
}
