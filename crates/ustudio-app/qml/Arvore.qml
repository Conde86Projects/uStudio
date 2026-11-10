import QtQuick 2.15
import com.ustudio.app 1.0
import Lomiri.Components 1.3

// Árvore da página (T30): pré-ordem com recuo; clicar seleciona no canvas.
// Atualiza a cada versão (a expressão cita `ponte.versao` de propósito).
Column {
    id: arvore
    width: 220
    spacing: 2

    // Dentro de uma Secao o cabeçalho dela faz as vezes do título.
    property bool comTitulo: true
    property var ponte: null
    property var camada: null
    // Botão direito num item: seleciona e pede o menu do componente
    // (o mesmo do canvas), no ponto (x, y) de `item`.
    signal menuPedido(var item, real x, real y)

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    Text {
        visible: comTitulo
        text: Idioma.tr("Árvore")
        font.bold: true
        color: estilo.texto
    }

    function nos(v) {
        if (!ponte) return [];
        var linhas = ponte.arvore().split("\n");
        var saida = [];
        for (var i = 0; i < linhas.length; i++) {
            if (linhas[i] === "" || linhas[i].indexOf("erro: ") === 0) continue;
            var p = linhas[i].split("|");
            saida.push({ prof: parseInt(p[0], 10), chave: p[1],
                         texto: p.slice(2).join("|") });
        }
        return saida;
    }

    // ── Recolher e expandir ─────────────────────────────────────────
    // A seta à direita de quem tem filhos esconde ou mostra o que está
    // dentro. Guardado pelo id (sem id, pela chave), que não muda quando
    // outro componente sai ou entra. A página aberta guarda os seus no
    // `.ustudio/designer.json`: fechar e reabrir o app mantém.
    property var fechados: ({})
    // Página cujos recolhidos estão à vista (`paginaAtual` vindo da ponte).
    property string paginaArvore: ""
    // Sem id, a marca é a posição no arquivo: quando a estrutura muda
    // (mover, excluir, inserir), essas marcas já apontam para outro.
    property string estrutura: ""
    onListaChanged: {
        var agora = lista.map(function (n) { return n.prof + n.texto; }).join("/");
        var mesmaPagina = paginaAtual() === paginaArvore;
        if (estrutura !== "" && agora !== estrutura) {
            var f = {};
            var tirou = false;
            for (var k in fechados) {
                if (k.indexOf("us:") !== 0) f[k] = true;
                else tirou = true;
            }
            fechados = f;
            // Sem gravar, a marca velha voltaria do disco ao reabrir.
            if (tirou && mesmaPagina) salvarFechados();
        }
        estrutura = agora;
        if (!mesmaPagina) carregarFechados();
    }
    // Nome do arquivo da página à vista (`LoginPage.qml`).
    function paginaAtual() {
        if (!ponte || !ponte.pagina_atual) return "";
        return String(ponte.pagina_atual).split("/").pop();
    }
    // Recolhidos da página vindos do disco (troca de página ou reabrir).
    function carregarFechados() {
        paginaArvore = paginaAtual();
        var f = {};
        if (ponte && paginaArvore !== "") {
            var r = ponte.arvore_fechados();
            if (String(r).indexOf("ok|") === 0) {
                var marcas = String(r).slice(3).split("\n");
                for (var i = 0; i < marcas.length; i++)
                    if (marcas[i] !== "") f[marcas[i]] = true;
            }
        }
        fechados = f;
    }
    // Grava os recolhidos da página no disco (cada troca de seta e cada
    // abertura automática pelo selecionado).
    function salvarFechados() {
        if (!ponte || paginaArvore === "") return;
        var r = ponte.arvore_gravar(Object.keys(fechados).join("\n"));
        if (r !== "ok" && camada) camada.mensagem = r;
    }
    function marca(i) {
        var p = lista[i].texto.split(" · ")[0];
        return p.indexOf("(sem id)") >= 0 ? lista[i].chave : p;
    }
    function temFilhos(i) { return i + 1 < lista.length && lista[i + 1].prof > lista[i].prof; }
    function alternar(i) {
        var f = Object.assign({}, fechados);
        if (f[marca(i)]) delete f[marca(i)];
        else f[marca(i)] = true;
        fechados = f;
        salvarFechados();
    }
    // Linhas escondidas por um pai recolhido (uma passada na lista).
    readonly property var ocultas: {
        var saida = [];
        var ate = -1;   // profundidade do recolhido em vigor
        for (var i = 0; i < lista.length; i++) {
            var dentro = ate >= 0 && lista[i].prof > ate;
            if (!dentro) ate = -1;
            saida.push(dentro);
            if (!dentro && fechados[marca(i)] && temFilhos(i)) ate = lista[i].prof;
        }
        return saida;
    }
    // O selecionado no canvas sempre aparece: os pais recolhidos abrem.
    Connections {
        target: camada
        function onChaveSelChanged() {
            var i = -1;
            for (var k = 0; k < arvore.lista.length; k++)
                if (arvore.lista[k].chave === camada.chaveSel) i = k;
            if (i < 0 || !arvore.ocultas[i]) return;
            var f = Object.assign({}, arvore.fechados);
            for (var j = i - 1, prof = arvore.lista[i].prof; j >= 0; j--) {
                if (arvore.lista[j].prof < prof) {
                    delete f[arvore.marca(j)];
                    prof = arvore.lista[j].prof;
                }
            }
            arvore.fechados = f;
            arvore.salvarFechados();
        }
    }

    Component.onCompleted: carregarFechados()

    // ── Arrastar para mudar de lugar ────────────────────────────────
    // Soltar na metade de cima de uma linha põe antes dela; na de baixo,
    // depois; no meio de um contêiner, dentro, no fim. Contêiner é o mesmo
    // do canvas (`camada.ehContem`: Column, Row e os Layouts).
    readonly property var lista: camada ? nos(ponte.versao) : []
    property int arrastado: -1
    property int alvo: -1
    property string zona: ""   // "antes", "depois" ou "dentro"

    // Linha do pai na lista: -1 é a raiz; -2, pai sem marca (não dá).
    function paiDe(i) {
        for (var j = i - 1; j >= 0; j--) {
            if (lista[j].prof < lista[i].prof)
                return lista[i].prof - lista[j].prof === 1 ? j : -2;
        }
        return -1;
    }
    // Posição entre os irmãos (o índice que o `mover` espera).
    function posicaoDe(i) {
        var n = 0;
        for (var j = paiDe(i) + 1; j < i; j++) if (lista[j].prof === lista[i].prof) n++;
        return n;
    }
    function filhosDe(c) {
        var n = 0;
        for (var j = c + 1; j < lista.length && lista[j].prof > lista[c].prof; j++)
            if (lista[j].prof === lista[c].prof + 1) n++;
        return n;
    }
    // A linha está no arrastado ou dentro dele (soltar ali não faz sentido).
    function noArrastado(t) {
        if (t < arrastado) return false;
        for (var j = arrastado + 1; j <= t; j++) if (lista[j].prof <= lista[arrastado].prof) return false;
        return true;
    }
    function tipoDe(i) {
        var p = lista[i].texto.split(" · ");
        return p[0].indexOf("(sem id)") >= 0 ? p[0].replace(" (sem id)", "") : (p[1] || "");
    }

    // Onde cairia o arrastado com o ponteiro em (x, y) da Árvore.
    function mirar(x, y) {
        alvo = -1;
        zona = "";
        var linha = arvore.childAt(x, y);
        if (!linha || linha.linha === undefined || arrastado < 0) return;
        var t = linha.linha;
        if (noArrastado(t)) return;
        var f = (y - linha.y) / linha.height;
        var podeDentro = camada.ehContem(tipoDe(t));
        var z = podeDentro && f > 0.3 && f < 0.7 ? "dentro" : (f < 0.5 ? "antes" : "depois");
        // Antes/depois só entre irmãos de um contêiner (não na Page, não na raiz).
        var pai = paiDe(t);
        if (z !== "dentro" && (pai < 0 || !camada.ehContem(tipoDe(pai)))) {
            if (!podeDentro) return;
            z = "dentro";
        }
        alvo = t;
        zona = z;
    }

    function soltar() {
        if (arrastado < 0 || alvo < 0) return false;
        var pai = zona === "dentro" ? alvo : paiDe(alvo);
        var indice = zona === "dentro" ? filhosDe(alvo)
                   : posicaoDe(alvo) + (zona === "depois" ? 1 : 0);
        var r = ponte.mover(lista[arrastado].chave, lista[pai].chave, indice);
        print("ÁRVORE mover: " + r);
        if (r.indexOf("ok|") !== 0) {
            camada.mensagem = r;
            return false;
        }
        var partes = r.split("|");
        camada.pendente = partes[1];
        camada.mensagem = Idioma.tr("%1 (movido)").arg(partes[2]);
        return true;
    }

    Repeater {
        model: arvore.lista
        // Linha `id · Tipo` (sem id: `Tipo (sem id)`), recuada pelo nível.
        delegate: Rectangle {
            readonly property int linha: index
            // Column não reserva espaço para quem está invisível.
            visible: !arvore.ocultas[index]
            property bool escolhido: camada && camada.chaveSel === modelData.chave
            property var partes: modelData.texto.split(" · ")
            width: arvore.width
            height: 24
            radius: estilo.raioPequeno
            color: escolhido ? estilo.selecao : (toque.containsMouse ? estilo.superficie : "transparent")
            opacity: arvore.arrastado === index ? 0.5 : 1
            border.color: arvore.alvo === index && arvore.zona === "dentro" ? estilo.acento : "transparent"

            // Linha laranja de onde vai cair (antes/depois desta linha).
            Rectangle {
                visible: arvore.alvo === index && arvore.zona !== "dentro"
                y: arvore.zona === "antes" ? -1 : parent.height - 1
                x: 6 + modelData.prof * 14
                width: parent.width - x
                height: 2
                color: estilo.acento
            }

            Text {
                anchors {
                    left: parent.left
                    leftMargin: 6 + modelData.prof * 14
                    right: seta.left
                    verticalCenter: parent.verticalCenter
                }
                text: partes[0].indexOf("(sem id)") >= 0 || partes.length < 2
                      ? Idioma.msg(partes[0]) : partes[0] + " · " + partes[1]
                color: estilo.texto
                elide: Text.ElideRight
            }

            MouseArea {
                id: toque
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                // A rolagem do painel não rouba o arrasto.
                preventStealing: true
                property real apertouY: 0
                // O Qt ainda manda o clique depois de soltar: esse não seleciona.
                property bool arrastou: false
                onPressed: { apertouY = mouse.y; arrastou = false; }
                onPositionChanged: {
                    if (!(mouse.buttons & Qt.LeftButton)) return;
                    if (arvore.arrastado < 0 && Math.abs(mouse.y - apertouY) < 6) return;
                    arvore.arrastado = index;
                    var p = toque.mapToItem(arvore, mouse.x, mouse.y);
                    arvore.mirar(p.x, p.y);
                }
                onReleased: {
                    if (arvore.arrastado < 0) return;
                    arrastou = true;
                    arvore.soltar();
                    arvore.arrastado = -1;
                    arvore.alvo = -1;
                    arvore.zona = "";
                }
                onClicked: {
                    if (arrastou) return;
                    if (camada && camada.selecionar(modelData.chave)) {
                        print("ÁRVORE: " + modelData.chave);
                        if (mouse.button === Qt.RightButton) arvore.menuPedido(toque, mouse.x, mouse.y);
                    }
                }
            }

            // ▾ aberto / ▸ recolhido (só em quem tem filhos). Fica por cima
            // da área da linha: o clique aqui não seleciona.
            Text {
                id: seta
                objectName: "seta:" + modelData.chave
                anchors.right: parent.right
                anchors.rightMargin: 6
                anchors.verticalCenter: parent.verticalCenter
                width: 16
                horizontalAlignment: Text.AlignHCenter
                text: arvore.temFilhos(index) ? (arvore.fechados[arvore.marca(index)] ? "▸" : "▾") : ""
                color: estilo.textoSecundario
                MouseArea {
                    anchors.fill: parent
                    anchors.margins: -4
                    enabled: arvore.temFilhos(index)
                    cursorShape: Qt.PointingHandCursor
                    onClicked: arvore.alternar(index)
                }
            }
        }
    }
}
