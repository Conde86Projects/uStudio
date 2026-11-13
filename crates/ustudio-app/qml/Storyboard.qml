import QtQuick 2.15
import com.ustudio.app 1.0
import Lomiri.Components 1.3

// Storyboard (T43+M8.2): miniaturas fiéis das páginas (Loader do
// estagiado, caixa quando não monta), nós que se arrastam pelo título
// (posição só na sessão) e setas calculadas dos `push` reais.
// Clicar na miniatura abre a página; o botão da seta seleciona no canvas.
Item {
    id: mapa

    property var ponte: null
    // Tema base do projeto (Ambiance/SuruDark) para as miniaturas.
    readonly property string temaBase: (ponte && ponte.versao >= 0
                                        && typeof ponte.tema_base === "function")
                                       ? ponte.tema_base() : ""
    property var camada: null
    property var lista: null
    property var janela: null
    property var nos: []
    property var setas: []
    property var alertas: []
    property string erro: ""

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    // Posições da sessão: nome → {x, y}. Sem entrada, vale a fila.
    property var pos: ({})

    // Geometria do nó.
    property int largNo: 176
    property int altTitulo: 28
    property int altMini: 200
    property int altPe: 22

    function altNo() { return altTitulo + altMini + altPe; }

    // Fila padrão: 176 de largura, passo 200, y 10.
    function caixaX(i) { return 10 + i * 200; }

    function noX(nome, i) {
        return (nome in pos) ? pos[nome].x : caixaX(i);
    }

    function noY(nome, i) {
        return (nome in pos) ? pos[nome].y : 10;
    }

    function noPorNome(nome) {
        for (var i = 0; i < nos.length; i++) {
            if (nos[i].nome === nome) return { x: noX(nome, i), y: noY(nome, i) };
        }
        return null;
    }

    function moverPara(nome, x, y) {
        var p = pos;
        p[nome] = { x: Math.max(0, Math.round(x)), y: Math.max(0, Math.round(y)) };
        pos = p;
        if (ponte && typeof ponte.guardar_posicao === "function")
            ponte.guardar_posicao(nome, p[nome].x, p[nome].y);
        tela.requestPaint();
    }

    function larguraConteudo() {
        var m = mapa.width;
        for (var i = 0; i < nos.length; i++) {
            m = Math.max(m, noX(nos[i].nome, i) + largNo + 10);
        }
        return m;
    }

    function alturaConteudo() {
        var m = mapa.height;
        for (var j = 0; j < nos.length; j++) {
            m = Math.max(m, noY(nos[j].nome, j) + altNo() + 10);
        }
        return Math.max(m, 120 + setas.length * 4 + alertas.length * 24);
    }

    function recarregar() {
        if (!ponte) return;
        // Semeia as posições salvas (M21.1); sem salvo, vale a fila.
        // Valida como o `moverPara`: objeto com números finitos, inteiros ≥ 0.
        if (typeof ponte.posicoes === "function") {
            try {
                var salvas = JSON.parse(ponte.posicoes());
                if (salvas && typeof salvas === "object") {
                    var limpas = {};
                    for (var nome in salvas) {
                        var p = salvas[nome];
                        if (p && typeof p === "object" && isFinite(p.x) && isFinite(p.y))
                            limpas[nome] = { x: Math.max(0, Math.round(p.x)), y: Math.max(0, Math.round(p.y)) };
                    }
                    pos = limpas;
                }
            } catch (e) {
            }
        }
        var bruto = ponte.storyboard();
        if (bruto.indexOf("erro: ") === 0) {
            erro = bruto;
            nos = [];
            setas = [];
            alertas = [];
            return;
        }
        erro = "";
        var ns = [];
        var ss = [];
        var als = [];
        var linhas = bruto.split("\n");
        for (var i = 0; i < linhas.length; i++) {
            if (linhas[i] === "") continue;
            var p = linhas[i].split("|");
            if (p[0] === "pag") {
                var mini = "";
                try {
                    mini = ponte.miniatura(p[1]);
                } catch (e) {
                    mini = "";
                }
                ns.push({ nome: p[1], inicial: p[2] === "1", itens: p[3], voltar: p[4] === "1", mini: mini });
            } else if (p[0] === "seta") {
                ss.push({ de: p[1], para: p[2], texto: p[3], chave: p[4] });
            } else if (p[0] === "alerta") {
                als.push({ tipo: p[1], texto: p[2] });
            }
        }
        // Só desenha seta entre caixas existentes (quebrada fica no alerta).
        var idx = {};
        for (var a = 0; a < ns.length; a++) idx[ns[a].nome] = a;
        var desenhadas = [];
        for (var b = 0; b < ss.length; b++) {
            if (ss[b].de in idx && ss[b].para in idx) desenhadas.push(ss[b]);
        }
        nos = ns;
        setas = desenhadas;
        alertas = als;
        tela.requestPaint();
    }

    // O Mapa só lê o projeto enquanto está à vista: escondido, uma caixa por
    // página (100 páginas = ~1 GB, 300 = ~7 GB de memória) ficava de graça.
    // `onVisibleChanged` não dispara para o valor inicial: o `onCompleted` cobre.
    Component.onCompleted: if (visible) recarregar()
    onVisibleChanged: if (visible) recarregar()

    Connections {
        target: ponte
        function onPaginaChanged() { if (mapa.visible) mapa.recarregar(); }
    }

    onNosChanged: tela.requestPaint()
    onSetasChanged: tela.requestPaint()
    onPosChanged: tela.requestPaint()
    onWidthChanged: tela.requestPaint()
    onHeightChanged: tela.requestPaint()

    Rectangle {
        anchors.fill: parent
        color: estilo.fundoCanvas
    }

    Flickable {
        anchors.fill: parent
        clip: true
        contentWidth: larguraConteudo()
        contentHeight: alturaConteudo()

        Item {
            id: conteudo
            width: larguraConteudo()
            height: alturaConteudo()

            // Setas diretas entre os nós (por baixo das caixas).
            Canvas {
                id: tela
                anchors.fill: parent
                onPaint: {
                    var ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    ctx.strokeStyle = estilo.acento;
                    ctx.fillStyle = estilo.acento;
                    ctx.lineWidth = 2;
                    for (var i = 0; i < setas.length; i++) {
                        var de = noPorNome(setas[i].de);
                        var para = noPorNome(setas[i].para);
                        if (de === null || para === null) continue;
                        var x1 = de.x + largNo / 2;
                        var y1 = de.y + altNo();
                        var x2 = para.x + largNo / 2;
                        var y2 = para.y;
                        if (setas[i].de === setas[i].para) {
                            // Laço próprio: arco embaixo do nó.
                            ctx.beginPath();
                            ctx.arc(x1, y1 + 12, 12, 0.3, Math.PI - 0.3);
                            ctx.stroke();
                            ponta(ctx, x1 - 11, y1 + 8, -Math.PI / 2);
                            continue;
                        }
                        ctx.beginPath();
                        ctx.moveTo(x1, y1);
                        ctx.lineTo(x2, y2);
                        ctx.stroke();
                        ponta(ctx, x2, y2, Math.atan2(y2 - y1, x2 - x1));
                    }
                }
            }

            // Caixas das páginas.
            Repeater {
                model: mapa.nos
                delegate: Item {
                    id: no
                    property string nomeNo: modelData.nome
                    property int indiceNo: index
                    property bool quebrou: false
                    x: noX(nomeNo, indiceNo)
                    y: noY(nomeNo, indiceNo)
                    width: largNo
                    height: altNo()
                    onXChanged: tela.requestPaint()
                    onYChanged: tela.requestPaint()

                    // Cartão da página (a inicial com borda laranja).
                    Rectangle {
                        anchors.fill: parent
                        radius: 6
                        color: estilo.cartao
                        border.color: modelData.inicial ? estilo.elo : estilo.linha
                    }
                    Rectangle {
                        id: titulo
                        width: parent.width
                        height: altTitulo
                        color: "transparent"
                        Text {
                            anchors.fill: parent
                            anchors.leftMargin: 6
                            verticalAlignment: Text.AlignVCenter
                            text: (modelData.inicial ? "⌂ " : "") + nomeNo
                            color: modelData.inicial ? estilo.elo : estilo.texto
                            font.bold: true
                            elide: Text.ElideRight
                        }
                        MouseArea {
                            anchors.fill: parent
                            drag.target: no
                            drag.axis: Drag.XAndYAxis
                            onReleased: mapa.moverPara(nomeNo, no.x, no.y)
                        }
                    }
                    // Miniatura no tema do projeto (como o canvas): sem isso a
                    // página pegaria o tema padrão (Ambiance) da ferramenta.
                    StyledItem {
                        id: miniatura
                        y: altTitulo
                        width: parent.width
                        height: altMini
                        clip: true
                        theme: ThemeSettings {
                            name: "Lomiri.Components.Themes."
                                  + (mapa.temaBase !== "" ? mapa.temaBase : "Ambiance")
                        }
                        Rectangle {
                            anchors.fill: parent
                            color: miniatura.theme.palette.normal.background
                        }
                        Loader {
                            anchors.fill: parent
                            active: modelData.mini !== "" && modelData.mini.indexOf("erro: ") !== 0
                            asynchronous: true
                            source: active ? modelData.mini : ""
                            onStatusChanged: {
                                if (status === Loader.Error) no.quebrou = true;
                            }
                        }
                        Rectangle {
                            anchors.fill: parent
                            color: estilo.cartao
                            visible: modelData.mini === "" || modelData.mini.indexOf("erro: ") === 0 || no.quebrou
                            Text {
                                anchors.centerIn: parent
                                text: nomeNo + "\n" + Idioma.tr("(sem prévia)")
                                color: estilo.textoSecundario
                                horizontalAlignment: Text.AlignHCenter
                            }
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: mapa.abrirPagina(nomeNo)
                        }
                    }
                    Text {
                        y: altTitulo + altMini
                        width: parent.width
                        height: altPe
                        verticalAlignment: Text.AlignVCenter
                        anchors.leftMargin: 6
                        text: Idioma.tr("%1 itens").arg(modelData.itens) + (modelData.voltar ? " · ↩" : "")
                        color: estilo.textoSecundario
                        font.pointSize: estilo.tamanhoMiudo
                    }
                }
            }

            // Rótulos das setas no ponto médio (clicar seleciona no canvas).
            Repeater {
                model: mapa.setas
                delegate: Button {
                    property var de: noPorNome(modelData.de)
                    property var para: noPorNome(modelData.para)
                    visible: de !== null && para !== null && modelData.de !== modelData.para
                    x: (de.x + para.x) / 2 + largNo / 2 - 80
                    y: (de.y + para.y + altNo()) / 2 - 12
                    width: 160
                    height: 24
                    text: modelData.texto
                    opacity: 0.85
                    onClicked: {
                        print("MAPA: seleciona " + modelData.chave);
                        if (janela) janela.modo = "canvas";
                        camada.selecionar(modelData.chave);
                    }
                }
            }

            // Alertas.
            Repeater {
                model: mapa.alertas
                delegate: Text {
                    x: 10
                    y: alturaBaseAlertas() + index * 24
                    width: parent.width - 20
                    text: mapa.textoAlerta(modelData)
                    color: modelData.tipo === "destino-quebrado" ? estilo.estadoCritico : estilo.acento
                    wrapMode: Text.WordWrap
                }
            }

            Text {
                visible: mapa.erro !== ""
                x: 10
                y: 100
                width: parent.width - 20
                text: Idioma.msg(mapa.erro)
                color: estilo.estadoCritico
                wrapMode: Text.WordWrap
            }
        }
    }

    function alturaBaseAlertas() {
        var m = 40;
        for (var j = 0; j < nos.length; j++) {
            m = Math.max(m, noY(nos[j].nome, j) + altNo() + 10);
        }
        return m;
    }

    function ponta(ctx, x, y, ang) {
        var t = 10;
        ctx.beginPath();
        ctx.moveTo(x, y);
        ctx.lineTo(x - t * Math.cos(ang - 0.4), y - t * Math.sin(ang - 0.4));
        ctx.moveTo(x, y);
        ctx.lineTo(x - t * Math.cos(ang + 0.4), y - t * Math.sin(ang + 0.4));
        ctx.stroke();
    }

    function abrirPagina(nome) {
        var r = ponte.abrir_pagina(nome);
        print("MAPA: " + r);
        if (r !== "ok") {
            camada.mensagem = r;
            return;
        }
        if (lista) lista.atual = nome;
        if (janela) janela.modo = "canvas";
    }

    function indiceDe(nome) {
        for (var i = 0; i < nos.length; i++) {
            if (nos[i].nome === nome) return i;
        }
        return 0;
    }

    function textoAlerta(a) {
        if (a.tipo === "destino-quebrado") return Idioma.tr("⚠ destino quebrado: %1").arg(a.texto);
        if (a.tipo === "inalcancavel") return Idioma.tr("⚠ inalcançável da inicial: %1").arg(a.texto);
        return Idioma.tr("⚠ sem saída: %1").arg(a.texto);
    }
}
