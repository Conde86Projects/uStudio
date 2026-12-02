import QtQuick 2.15
import com.ustudio.app 1.0

// Camada de seleção do canvas (T29): cobre a página, clica para selecionar
// e arrasta o item para reordenar dentro do contêiner, com tolerância:
//
// - o clique resolve o marcado mais interno (`objectName` "us:");
// - o arrasto mostra a linha laranja na fronteira de soltura;
// - até TOL px fora do contêiner ainda conta como dentro (grampo);
// - além disso, soltar recusa e explica (fora, sem contêiner).
// A paleta (arrasto de fora) chega na T31.
MouseArea {
    id: selecao
    // Tema Global: a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    property var alvo: null
    property var ponte: null
    property string mensagem: Idioma.tr("Clique num item para selecionar; arraste para mover.")
    // Componente cujo id é usado e que espera o segundo Excluir ("" = nenhum).
    property string confirmandoExcluir: ""
    // Tolerância de soltura (px): o critério da T29.
    property real tol: 12

    property var escolhido: null
    // Chave selecionada (a árvore e os painéis acompanham).
    property string chaveSel: ""
    // Chave a selecionar após recarregar (o inserir usa).
    property string pendente: ""
    property var arrastado: null
    property bool movendo: false
    property real apertouX: 0
    property real apertouY: 0
    // Botão direito: seleciona e pede o menu do componente (x, y na camada).
    acceptedButtons: Qt.LeftButton | Qt.RightButton
    signal menuPedido(real x, real y)

    // ── Etiquetas `id · Tipo` (T3.6) ────────────────────────────────
    // Ao passar o mouse, a do componente embaixo; com "Mostrar etiquetas
    // id · Tipo" (T7), a de todos.
    hoverEnabled: true
    property bool etiquetasSempre: false
    property var sobMouse: null
    onExited: sobMouse = null
    function rotuloDe(item) {
        var p = ponte.descrever(item.objectName).split(" · ");
        return p[0].indexOf("(sem id)") >= 0 || p.length < 2 ? Idioma.msg(p[0]) : p[0] + " · " + p[1];
    }
    function etiquetaDe(item) {
        var q = item.mapToItem(selecao, 0, 0);
        return { x: q.x, y: q.y, texto: rotuloDe(item) };
    }
    function todasEtiquetas(item, lista) {
        for (var i = 0; i < item.children.length; i++) {
            var f = item.children[i];
            if (!f || !f.visible) continue;
            if (temMarca(f) && f.width > 0 && f.height > 0) {
                // Pai e primeiro filho no mesmo canto: uma etiqueta só,
                // do pai para o filho (senão a do filho cobre a do pai).
                var e = etiquetaDe(f);
                var mesma = lista.filter(function (o) {
                    return Math.abs(o.x - e.x) < 2 && Math.abs(o.y - e.y) < 2;
                })[0];
                if (mesma) mesma.texto += " › " + e.texto;
                else lista.push(e);
                // A instância de componente é uma peça só: sem etiquetas de dentro.
                if (ehComponente(tipoDe(f))) continue;
            }
            todasEtiquetas(f, lista);
        }
        return lista;
    }
    property var etiquetas: []
    // shortcut: relê as posições a cada 0,4 s com a opção ligada (layout
    // assíncrono do canvas); páginas com centenas de itens pedem um sinal.
    Timer {
        interval: 400
        repeat: true
        triggeredOnStart: true
        running: selecao.etiquetasSempre && selecao.visible && selecao.alvo !== null
        onTriggered: selecao.etiquetas = selecao.todasEtiquetas(selecao.alvo, [])
        onRunningChanged: if (!running) selecao.etiquetas = []
    }
    component Etiqueta: Rectangle {
        property string texto: ""
        z: 150
        width: rotulo.implicitWidth + 8
        height: rotulo.implicitHeight + 2
        radius: estilo.raioPequeno
        color: estilo.acento
        Text {
            id: rotulo
            anchors.centerIn: parent
            text: parent.texto
            color: estilo.textoForte
            font.pixelSize: estilo.tamanhoMiudo
        }
    }
    Repeater {
        model: selecao.etiquetas
        delegate: Etiqueta {
            objectName: "etiqueta:" + modelData.texto
            x: modelData.x
            y: Math.max(0, modelData.y - height)
            texto: modelData.texto
        }
    }
    Etiqueta {
        objectName: "etiquetaMouse"
        readonly property var dados: selecao.sobMouse && !selecao.movendo && !selecao.etiquetasSempre
                                     ? selecao.etiquetaDe(selecao.sobMouse) : null
        visible: dados !== null
        x: dados ? dados.x : 0
        y: dados ? Math.max(0, dados.y - height) : 0
        texto: dados ? dados.texto : ""
    }

    Rectangle {
        id: moldura
        objectName: "moldura"
        visible: false
        color: "transparent"
        border.color: estilo.acento
        border.width: 2
        z: 100
    }

    Rectangle {
        id: linhaIns
        visible: false
        height: 4
        color: estilo.acento
        z: 200
    }

    function temMarca(item) {
        return item && item.objectName && item.objectName.indexOf("us:") === 0;
    }

    // Item instrumentado mais interno que contém o ponto (pré-ordem reversa:
    // último filho = topo). Limite anotado: itens sobrepostos resolvem pelo
    // primeiro filho que contém o ponto, sem garantia de `z`.
    // Instância de componente (tipo de `qml/components`) não abre: clicar
    // em qualquer peça de dentro seleciona a instância (§2.6). A raiz da
    // página nunca trava (é nela que se edita o componente em si).
    // A lista vem da pasta só quando a versão muda (criar ou apagar
    // componente reestagia): o `escolher` roda a cada movimento do mouse.
    readonly property var meusComponentes: ponte && ponte.versao !== undefined
        ? String(ponte.componentes_projeto()).split("\n") : []
    function ehComponente(tipo) {
        return tipo !== "" && meusComponentes.indexOf(tipo + ".qml") >= 0;
    }
    // O ponto (já nas coordenadas de `f`) acerta `f`: no retângulo dele ou, se
    // ele não corta o que passa da borda, no que os filhos desenham para fora
    // (componente com altura implícita 0, `anchors` para fora…).
    function acerta(f, p) {
        if (p.x >= 0 && p.y >= 0 && p.x <= f.width && p.y <= f.height) return true;
        // Só instância de componente e peça de tamanho 0 valem pelo que desenham
        // fora: uma lista sem `clip` tem itens rolados que não podem roubar o clique.
        if (f.clip || !(f.width === 0 || f.height === 0 || (temMarca(f) && ehComponente(tipoDe(f))))) return false;
        var c = f.childrenRect;
        return c.width > 0 && c.height > 0 && p.x >= c.x && p.y >= c.y && p.x <= c.x + c.width && p.y <= c.y + c.height;
    }
    // Filhos do topo para baixo: `z` maior primeiro, empate pelo último filho.
    function doTopo(item) {
        var l = [];
        for (var i = item.children.length - 1; i >= 0; i--) l.push(item.children[i]);
        for (var a = 1; a < l.length; a++) {   // inserção estável por z
            var f = l[a], j = a - 1;
            while (j >= 0 && (l[j] ? l[j].z : 0) < (f ? f.z : 0)) { l[j + 1] = l[j]; j--; }
            l[j + 1] = f;
        }
        return l;
    }
    function escolher(item, x, y) {
        if (item !== alvo && temMarca(item) && ehComponente(tipoDe(item))) return item;
        var filhos = doTopo(item);
        for (var i = 0; i < filhos.length; i++) {
            var f = filhos[i];
            if (!f || !f.visible) continue;
            var p = item.mapToItem(f, x, y);
            if (acerta(f, p)) {
                var r = escolher(f, p.x, p.y);
                if (r) return r;
            }
        }
        return temMarca(item) ? item : null;
    }

    // Todos os contêineres marcados sob a raiz (Column/Row instrumentados).
    function conteineresEm(item, lista) {
        for (var i = 0; i < item.children.length; i++) {
            var f = item.children[i];
            if (!f || !f.visible) continue;
            if (temMarca(f) && ehContem(tipoDe(f))) lista.push(f);
            conteineresEm(f, lista);
        }
    }

    function tipoDe(item) {
        if (!temMarca(item)) return "";
        var rot = ponte.descrever(item.objectName);
        var partes = rot.split(" · ");
        return partes.length > 1 ? partes[1] : "";
    }

    function ehContem(tipo) {
        // Dialog: na prévia do Canvas ele é uma coluna (peças soltas entram nele).
        return tipo === "Column" || tipo === "ColumnLayout"
            || tipo === "Row" || tipo === "RowLayout" || tipo === "Dialog";
    }

    function horizontalDe(pai) {
        return tipoDe(pai).indexOf("Row") === 0;
    }

    // Marcados visíveis com tamanho (os que o `mover` conta).
    function marcadosDe(pai) {
        var lista = [];
        for (var i = 0; i < pai.children.length; i++) {
            var f = pai.children[i];
            if (f.visible && temMarca(f) && f.width > 0 && f.height > 0) lista.push(f);
        }
        return lista;
    }

    // Caixas `"topo,base;…"` no eixo do contêiner, para o `indice_soltar`.
    function caixasDe(pai) {
        var horizontal = horizontalDe(pai);
        var partes = [];
        var marcados = marcadosDe(pai);
        for (var i = 0; i < marcados.length; i++) {
            var f = marcados[i];
            partes.push(horizontal ? (f.x + "," + (f.x + f.width))
                                   : (f.y + "," + (f.y + f.height)));
        }
        return partes.join(";");
    }

    // Contêiner sob o ponto: o marcado mais interno do tipo certo; senão o
    // vizinho mais próximo dentro da tolerância (ponto grampeado na borda).
    function posicaoSoltar(x, y) {
        var obj = escolher(alvo, x, y);
        var p = obj;
        while (p) {
            if (temMarca(p) && ehContem(tipoDe(p))) {
                return { pai: p };
            }
            p = p.parent;
        }
        var conts = [];
        conteineresEm(alvo, conts);
        var melhor = null;
        var melhorD = tol + 1;
        for (var i = 0; i < conts.length; i++) {
            var c = conts[i];
            var q = c.mapFromItem(selecao, x, y);
            var dx = q.x < 0 ? -q.x : (q.x > c.width ? q.x - c.width : 0);
            var dy = q.y < 0 ? -q.y : (q.y > c.height ? q.y - c.height : 0);
            var d = Math.max(dx, dy);
            if (d <= tol && d < melhorD) {
                melhorD = d;
                melhor = c;
            }
        }
        if (melhor) return { pai: melhor };
        return null;
    }

    function indicePara(pai, q) {
        // Vazio aceita no início (o núcleo recusa sem caixas: sem caixas, fora).
        if (marcadosDe(pai).length === 0) return 0;
        var horizontal = horizontalDe(pai);
        var ponto = horizontal ? Math.min(Math.max(q.x, 0), pai.width)
                               : Math.min(Math.max(q.y, 0), pai.height);
        return ponte.indice_soltar(caixasDe(pai), ponto, tol);
    }

    // Ponto da fronteira do índice, em coordenadas da seleção.
    function pontoPara(pai, indice) {
        var marcados = marcadosDe(pai);
        var horizontal = horizontalDe(pai);
        var lx, ly;
        if (marcados.length === 0) {
            lx = pai.width / 2;
            ly = 4;
        } else if (indice <= 0) {
            var p0 = marcados[0];
            lx = horizontal ? p0.x - 2 : p0.x + p0.width / 2;
            ly = horizontal ? p0.y + p0.height / 2 : p0.y - 2;
        } else if (indice >= marcados.length) {
            var u = marcados[marcados.length - 1];
            lx = horizontal ? u.x + u.width + 2 : u.x + u.width / 2;
            ly = horizontal ? u.y + u.height / 2 : u.y + u.height + 2;
        } else {
            var a = marcados[indice - 1];
            var b = marcados[indice];
            lx = horizontal ? (a.x + a.width + b.x) / 2 : (a.x + a.width / 2 + b.x + b.width / 2) / 2;
            ly = horizontal ? (a.y + a.height / 2 + b.y + b.height / 2) / 2 : (a.y + a.height + b.y) / 2;
        }
        return selecao.mapFromItem(pai, lx, ly);
    }

    function atualizarLinha(x, y) {
        var pos = posicaoSoltar(x, y);
        if (!pos) {
            linhaIns.visible = false;
            return null;
        }
        var q = pos.pai.mapFromItem(selecao, x, y);
        var indice = indicePara(pos.pai, q);
        if (indice < 0) {
            linhaIns.visible = false;
            return null;
        }
        pos.indice = indice;
        var horizontal = horizontalDe(pos.pai);
        var gp = pontoPara(pos.pai, indice);
        var top = selecao.mapFromItem(pos.pai, 0, 0);
        if (horizontal) {
            linhaIns.width = 4;
            linhaIns.height = pos.pai.height;
            linhaIns.x = gp.x;
            linhaIns.y = top.y;
        } else {
            linhaIns.width = pos.pai.width;
            linhaIns.height = 4;
            linhaIns.x = top.x;
            linhaIns.y = gp.y;
        }
        linhaIns.visible = true;
        return pos;
    }

    function esconderLinha() {
        linhaIns.visible = false;
    }

    function mostrarEscolhido(item) {
        escolhido = item;
        if (!item) {
            moldura.visible = false;
            return;
        }
        // Repetidor: não tem tamanho nem filhos; a moldura cerca os itens que ele gerou.
        if (tipoDe(item) === "Repeater") {
            var l = Infinity, t0 = Infinity, r = -Infinity, b = -Infinity;
            for (var i = 0; i < item.count; i++) {
                var f = item.itemAt(i);
                if (!f) continue;
                var a0 = f.mapToItem(selecao, 0, 0);
                var a1 = f.mapToItem(selecao, f.width, f.height);
                l = Math.min(l, a0.x); t0 = Math.min(t0, a0.y);
                r = Math.max(r, a1.x); b = Math.max(b, a1.y);
            }
            moldura.visible = l !== Infinity;
            if (moldura.visible) {
                moldura.x = l;
                moldura.y = t0;
                moldura.width = r - l;
                moldura.height = b - t0;
            }
            return;
        }
        // Componente: a moldura cerca também o que ele desenha para fora.
        var c = item.childrenRect;
        var x0 = ehComponente(tipoDe(item)) ? Math.min(0, c.x) : 0;
        var y0 = ehComponente(tipoDe(item)) ? Math.min(0, c.y) : 0;
        var x1 = ehComponente(tipoDe(item)) ? Math.max(item.width, c.x + c.width) : item.width;
        var y1 = ehComponente(tipoDe(item)) ? Math.max(item.height, c.y + c.height) : item.height;
        var t = item.mapToItem(selecao, x0, y0);
        moldura.x = t.x;
        moldura.y = t.y;
        moldura.width = x1 - x0;
        moldura.height = y1 - y0;
        moldura.visible = true;
    }

    function cliqueEm(x, y) {
        if (!alvo || !ponte) return;
        var obj = escolher(alvo, x, y);
        if (obj) {
            selecionar(obj.objectName);
            print("CLIQUE: " + mensagem);
        } else {
            mostrarEscolhido(null);
            chaveSel = "";
            mensagem = Idioma.tr("Nada marcado aqui.");
            print("CLIQUE: (vazio)");
        }
    }

    // Duplo clique na instância abre o componente no canvas (T3.1, §2.6);
    // peça da paleta não tem arquivo para abrir e é ignorada em silêncio.
    function duploCliqueEm(x, y) {
        if (!alvo || !ponte) return false;
        var obj = escolher(alvo, x, y);
        if (!obj) return false;
        var tipo = tipoDe(obj);
        if (!ehComponente(tipo)) return false;
        var r = ponte.componente("abrir", tipo);
        print("ABRIR: " + r);
        if (r.indexOf("ok|") !== 0) {
            mensagem = r;
            return false;
        }
        return true;
    }

    // Acha o item pela chave (`objectName`) sob o alvo.
    function porChave(item, chave) {
        if (temMarca(item) && item.objectName === chave) return item;
        for (var i = 0; i < item.children.length; i++) {
            var r = porChave(item.children[i], chave);
            if (r) return r;
        }
        return null;
    }

    // Seleciona pela chave (a árvore chama; `false` = fora da página).
    function selecionar(chave) {
        if (!alvo || !ponte) return false;
        var obj = porChave(alvo, chave);
        if (!obj) {
            mensagem = Idioma.tr("Fora da página atual.");
            return false;
        }
        var rot = ponte.descrever(chave);
        mostrarEscolhido(obj);
        chaveSel = chave;
        mensagem = rot;
        return true;
    }

    // Insere o componente da paleta no ponto (mesma mira do mover).
    function inserirEm(tipo, x, y) {
        if (!alvo || !ponte) return false;
        var pos = posicaoSoltar(x, y);
        if (!pos) {
            mensagem = Idioma.tr("Solte dentro de uma Column ou Row.");
            print("PALETA: fora — " + mensagem);
            return false;
        }
        var q = pos.pai.mapFromItem(selecao, x, y);
        var indice = indicePara(pos.pai, q);
        if (indice < 0) {
            mensagem = Idioma.tr("Solte dentro de uma Column ou Row.");
            print("PALETA: fora — " + mensagem);
            return false;
        }
        var r = ponte.inserir(pos.pai.objectName, indice, tipo);
        print("PALETA: " + r);
        if (r.indexOf("ok|") !== 0) {
            mensagem = r;
            return false;
        }
        var partes = r.split("|");
        pendente = partes[1];
        mensagem = Idioma.tr("%1 (inserido)").arg(partes[2]);
        return true;
    }

    // Exclui o selecionado (o menu e a tecla Delete chamam).
    function excluirSelecionado() {
        if (!ponte || chaveSel === "") return false;
        var nome = ponte.descrever(chaveSel).split(" · ").slice(0, 2).join(" · ");
        // Id usado em outra linha: o primeiro Excluir só avisa.
        if (confirmandoExcluir !== chaveSel) {
            var usos = ponte.usos_do_id(chaveSel);
            if (usos !== "" && usos.indexOf("erro") !== 0) {
                confirmandoExcluir = chaveSel;
                mensagem = Idioma.tr("%1 é usado em %2. Exclua de novo para confirmar.").arg(nome).arg(usos);
                return false;
            }
        }
        confirmandoExcluir = "";
        var r = ponte.excluir(chaveSel);
        print("EXCLUIR: " + r);
        if (r !== "ok") {
            mensagem = r;
            return false;
        }
        mostrarEscolhido(null);
        chaveSel = "";
        mensagem = Idioma.tr("%1 excluído (Desfazer volta).").arg(nome);
        return true;
    }

    // Pais marcados do selecionado, do mais próximo à raiz da página.
    function pais() {
        var lista = [];
        for (var p = escolhido ? escolhido.parent : null; p && p !== alvo.parent; p = p.parent) {
            if (temMarca(p))  // "form" (o id; sem id, o tipo)
                lista.push({ chave: p.objectName, nome: ponte.descrever(p.objectName).split(" · ")[0].replace(" (sem id)", "") });
        }
        return lista;
    }

    function visualAtualDe(obj) {
        var marcados = marcadosDe(obj.parent);
        for (var i = 0; i < marcados.length; i++) {
            if (marcados[i] === obj) return i;
        }
        return -1;
    }

    function soltarMover(x, y) {
        var pos = atualizarLinha(x, y);
        linhaIns.visible = false;
        if (!pos) {
            var sob = escolher(alvo, x, y);
            var nome = sob ? ponte.descrever(sob.objectName) : "nada marcado";
            mensagem = Idioma.tr("Solte dentro de uma Column ou Row (sob o mouse: %1).").arg(nome);
            print("SOLTAR: fora — " + mensagem);
            return false;
        }
        var obj = arrastado;
        if (pos.pai === obj.parent) {
            var agora = visualAtualDe(obj);
            if (pos.indice === agora || pos.indice === agora + 1) {
                mensagem = Idioma.tr("Sem mudança: já está aí.");
                print("SOLTAR: sem mudança");
                return true;
            }
        }
        var r = ponte.mover(obj.objectName, pos.pai.objectName, pos.indice);
        print("SOLTAR: " + r);
        if (r.indexOf("ok|") !== 0) {
            mensagem = r;
            return false;
        }
        var partes = r.split("|");
        mostrarEscolhido(null);
        chaveSel = "";
        mensagem = Idioma.tr("%1 (movido)").arg(partes[2]);
        return true;
    }

    onPressed: {
        if (mouse.button === Qt.RightButton) {
            arrastado = null;
            return;
        }
        apertouX = mouse.x;
        apertouY = mouse.y;
        arrastado = (alvo && ponte) ? escolher(alvo, mouse.x, mouse.y) : null;
        movendo = false;
    }

    onPositionChanged: {
        if (!pressed) {
            sobMouse = (alvo && ponte) ? escolher(alvo, mouse.x, mouse.y) : null;
            return;
        }
        if (!arrastado) return;
        if (!movendo) {
            var dx = mouse.x - apertouX;
            var dy = mouse.y - apertouY;
            if (Math.sqrt(dx * dx + dy * dy) < 8) return;
            movendo = true;
        }
        atualizarLinha(mouse.x, mouse.y);
    }

    onReleased: {
        if (mouse.button === Qt.RightButton) {
            cliqueEm(mouse.x, mouse.y);
            if (chaveSel !== "") menuPedido(mouse.x, mouse.y);
            return;
        }
        if (movendo) {
            soltarMover(mouse.x, mouse.y);
        } else {
            cliqueEm(mouse.x, mouse.y);
        }
        arrastado = null;
        movendo = false;
        esconderLinha();
    }

    onDoubleClicked: duploCliqueEm(mouse.x, mouse.y)
}
