import QtQuick 2.15
import "../../qml" as Designer

// Cena da M8.2: Storyboard de verdade, pontes falsas. Prova a fila
// padrão (golden antes), o arrasto (golden depois, setas sobrevivem),
// a miniatura fiel contra a caixa e o clique que abre a página.
Item {
    id: raiz
    width: 640
    height: 480

    QtObject {
        id: ponteFalsa
        signal paginaChanged
        function storyboard() {
            return "pag|A.qml|1|3|0\npag|B.qml|0|1|1\nseta|A.qml|B.qml|ir · onClicked|us:A.qml#1\nseta|B.qml|Fantasma.qml|x|us:B.qml#2\nseta|A.qml|B.qml|troca · onClicked|us:A.qml#5|trocar\nseta|A.qml|B.qml|entra · onClicked|us:A.qml#7|push|logado|se\nseta|A.qml|B.qml|entra · onClicked|us:A.qml#7|push|logado|senao\nseta|B.qml|A.qml|go · onClicked|us:B.qml#1|push||\nvolta|A.qml|sai · onClicked|us:A.qml#8|!logado|se\nvolta|A.qml|voltaBtn · onClicked|us:A.qml#6\nvolta|A.qml|Sair · onTriggered|us:A.qml#9@trailing.2\nalerta|destino-quebrado|B.qml → Fantasma.qml\novl|A.qml|dialog1|Dialog|ir · onClicked\novl|A.qml|bottomedge1|BottomEdge|\nvar|A.qml|logado|bool|false\nvar|A.qml|n|int|0\nvar|A.qml|termos|bool|false\nvar|B.qml|outra|string|\nvarapp|sessao|bool|false\nvarapp|total|int|0\nacao|A.qml|us:A.qml#9@trailing.0|info|Sobre|B.qml\nacao|A.qml|us:A.qml#9@trailing.1|info|Sobre|B.qml\nacao|A.qml|us:A.qml#9@trailing.2|back|Sair|voltar\nacao|A.qml|us:A.qml#9@leading.0|star|Original|B.qml";
        }
        function miniatura(n) {
            return n === "A.qml" ? Qt.resolvedUrl("MiniFiel.qml") : "";
        }
        function abrir_pagina(p) { return "ok"; }
        property var chamadas: []
        function descrever(chave) {
            if (chave === "us:A.qml#9") return "topo · PageHeader · A.qml:5";
            if (chave === "us:A.qml#7") return "entra · Button · A.qml:7";
            if (chave === "us:A.qml#8") return "sai · Button · A.qml:8";
            return chave === "us:A.qml#2" ? "ir · Button · A.qml:3" : "x · Rectangle · A.qml:1";
        }
        function condicao_da_navegacao(c, s, g, a) { chamadas = chamadas.concat(["condicao|" + c + "|" + s + "|" + g + "|" + a]); return "ok|" + c + "|r"; }
        function ligar_pagina(c, s, p) { chamadas = chamadas.concat(["ligar|" + c + "|" + s + "|" + p]); return "ok|" + c + "|r"; }
        function desligar_pagina(c, s, p) { chamadas = chamadas.concat(["desligar|" + c + "|" + s + "|" + p]); return "ok|" + c + "|r"; }
        function criar_variavel(p, n, t) { chamadas = chamadas.concat(["criar|" + p + "|" + n + "|" + t]); return "ok|" + n; }
        function abrir_dialogo(c) { chamadas = chamadas.concat(["abrirdialogo|" + c]); return "ok|dialog1"; }
        function fechar_dialogo() { return "ok|"; }
        function remover_variavel(p, n) { chamadas = chamadas.concat(["removervar|" + p + "|" + n]); return "ok|" + n; }
        function ligar_variavel(c, s, v, a) { chamadas = chamadas.concat(["variavel|" + c + "|" + s + "|" + v + "|" + a]); return "ok|" + c + "|r"; }
        function novo_overlay_ligado(c, s, t) { chamadas = chamadas.concat(["overlay|" + c + "|" + s + "|" + t]); return "ok|" + (t === "Dialog" ? "dialog1" : "bottomedge1"); }
        function nova_pagina_ligada(c, s) { chamadas = chamadas.concat(["nova|" + c + "|" + s]); return "ok|NovaPagina.qml"; }
    }
    QtObject {
        id: camadaFalsa
        property string mensagem: ""
        property string sel: ""
        function selecionar(c) { sel = c; }
    }
    QtObject {
        id: listaFalsa
        property string atual: ""
    }
    QtObject {
        id: janelaFalsa
        property string modo: "mapa"
    }
    Designer.Storyboard {
        id: roteiro
        anchors.fill: parent
        ponte: ponteFalsa
        camada: camadaFalsa
        lista: listaFalsa
        janela: janelaFalsa
    }
    function contar() {
        return roteiro.nos.length + "|" + roteiro.setas.length + "|" + roteiro.alertas.length;
    }
    function posAntes() {
        return roteiro.noX("A.qml", 0) + "," + roteiro.noY("A.qml", 0);
    }
    function moverDepois() {
        roteiro.moverPara("A.qml", 120, 80);
        return roteiro.noX("A.qml", 0) + "," + roteiro.noY("A.qml", 0) + "|" + roteiro.setas.length;
    }
    function abrir() {
        roteiro.abrirPagina("A.qml");
        return listaFalsa.atual + "|" + janelaFalsa.modo;
    }
    function miniaturas() {
        return (roteiro.nos[0].mini !== "") + "|" + (roteiro.nos[1].mini === "");
    }
    // Mapa editável: alça, soltar sobre página, no vazio, sem arrastar, e tirar a seta.
    function achar(item, nome) {
        if (item.objectName === nome) return item;
        for (var i = 0; i < item.children.length; i++) {
            var r = achar(item.children[i], nome);
            if (r) return r;
        }
        return null;
    }
    // Action do cabeçalho: a "Sobre" tem botão e ganha alça; a "Sair" (sem botão) não; puxar liga pela chave da ação.
    function alcasDeAcao() {
        var r = [];
        var chaves = ["trailing.0", "trailing.1", "trailing.2", "leading.0"];
        for (var i = 0; i < chaves.length; i++) {
            var item = achar(roteiro, "alca:us:A.qml#9@" + chaves[i]);
            r.push(item !== null);
        }
        return r.join("|");
    }
    function ligarAcao() {
        ponteFalsa.chamadas = [];
        roteiro.ligar("us:A.qml#9@trailing.0", "B.qml");
        return ponteFalsa.chamadas.join(",");
    }
    // Pop e troca: a seta de troca é a terceira (⇄ no rótulo); a que só volta vira chip, não seta; o menu da seta
    // oferece os outros modos; soltar no vazio oferece "Voltar"; o × do chip tira o pop.
    function popETroca() {
        var troca = roteiro.setas[roteiro.setas.length - 1];
        var rotulos = [];
        for (var i = 0; i < roteiro.setas.length; i++) rotulos.push(roteiro.setas[i].modo);
        return rotulos.join(",") + "|" + (achar(roteiro, "volta:us:A.qml#6") !== null) + "|" + (achar(roteiro, "volta:us:A.qml#9@trailing.2") !== null)
               + "|" + (achar(roteiro, "volta:us:B.qml#6") !== null);
    }
    function menuDaSeta() {
        roteiro.menuSeta({ x: 10, y: 10 }, roteiro.setas[1]);
        var textos = [];
        for (var i = 0; i < roteiro.menuAcoes().length; i++) textos.push(roteiro.menuAcoes()[i].acao);
        return textos.join(",");
    }
    function trocarModo(modo) {
        ponteFalsa.chamadas = [];
        roteiro.mudarModo(roteiro.setas[0], modo);
        return ponteFalsa.chamadas.join(",");
    }
    function trocarModoTroca() { return trocarModo("trocar"); }
    function trocarModoVoltar() { return trocarModo("voltar"); }
    function voltarAqui() {
        ponteFalsa.chamadas = [];
        roteiro.iniciarArrasto("us:A.qml#2", { x: 20, y: 60 });
        roteiro.soltarArrasto({ x: 500, y: 400 });
        roteiro.voltarAqui();
        return ponteFalsa.chamadas.join(",") + "|" + roteiro.chaveNova;
    }
    // Painel da condição: rótulos "se logado", "senão", chip de voltar condicional; o clique na seta abre o painel.
    function rotulosCondicionais() {
        var se = achar(roteiro, "seta:us:A.qml#7:se:B.qml");
        var senao = achar(roteiro, "seta:us:A.qml#7:senao:B.qml");
        var chip = achar(roteiro, "volta:us:A.qml#8");
        var textoDoChip = "";
        for (var i = 0; i < chip.children.length; i++) if (chip.children[i].text !== undefined && chip.children[i].text !== "×") textoDoChip = chip.children[i].text;
        return se.text + "|" + senao.text + "|" + textoDoChip;
    }
    function opcoesDoPainel() {
        roteiro.abrirPainelSeta(roteiro.setas[2], { x: 100, y: 100 });
        var e = roteiro.painelEstado;
        var q = roteiro.opcoesQuando(e, roteiro.variaveisBool("A.qml"));
        var marcadas = [];
        var todas = q.concat(roteiro.opcoesValor(e), roteiro.opcoesDestino("se", e), roteiro.opcoesDestino("senao", e));
        for (var i = 0; i < todas.length; i++) if (todas[i].marcado) marcadas.push(todas[i].id);
        return e.cond + "," + e.se + "," + e.senao + "|" + marcadas.join(",") + "|" + (achar(roteiro, "painelSeta").visible)
               + "|" + (achar(roteiro, "painelSemVariavel").visible);
    }
    function painelDaSetaSemVariavel() {
        roteiro.abrirPainelSeta(roteiro.setas[roteiro.setas.length - 1], { x: 100, y: 100 });
        return achar(roteiro, "painelSemVariavel").visible + "|" + achar(roteiro, "painelSemVariavel").text;
    }
    function gestosDoPainel() {
        roteiro.abrirPainelSeta(roteiro.setas[2], { x: 100, y: 100 });
        ponteFalsa.chamadas = [];
        roteiro.escolherQuando("termos");
        roteiro.escolherQuando("");
        roteiro.escolherValor(true);
        roteiro.escolherValor(false);
        roteiro.escolherSe("voltar");
        roteiro.escolherSenao("");
        roteiro.escolherSenao("voltar");
        roteiro.mudarModo(roteiro.setas[2], "trocar");
        roteiro.mudarModo(roteiro.setas[3], "voltar");
        roteiro.abrirPainelSeta(roteiro.setas[0], { x: 100, y: 100 });
        roteiro.escolherQuando("logado");
        return ponteFalsa.chamadas.join(",");
    }
    function fecharPainel() { roteiro.fecharPainelSeta(); return achar(roteiro, "painelSeta").visible; }
    // Posição (na janela) de um item do mapa, para o clique de verdade.
    function centroDe(nome) {
        var item = achar(roteiro, nome);
        if (item === null) return "";
        var p = item.mapToItem(null, item.width / 2, item.height / 2);
        return Math.round(p.x) + "," + Math.round(p.y);
    }
    function abrirPainelDaSeta() { roteiro.abrirPainelSeta(roteiro.setas[2], { x: 100, y: 100 }); ponteFalsa.chamadas = []; return achar(roteiro, "painelSeta").visible; }
    function chamadasDoPainel() { return ponteFalsa.chamadas.join(","); }
    function tirarVolta() {
        ponteFalsa.chamadas = [];
        roteiro.tirarVolta({ chave: "us:A.qml#6" });
        return ponteFalsa.chamadas.join(",");
    }
    function temAlca() { return achar(roteiro, "alca:us:A.qml#2") !== null; }
    function ligarPorSoltar() {
        ponteFalsa.chamadas = [];
        roteiro.iniciarArrasto("us:A.qml#2", { x: 20, y: 60 });
        roteiro.soltarArrasto({ x: 350, y: 30 });
        return ponteFalsa.chamadas.join(",");
    }
    function soltarNoVazio() {
        ponteFalsa.chamadas = [];
        roteiro.iniciarArrasto("us:A.qml#2", { x: 20, y: 60 });
        roteiro.soltarArrasto({ x: 500, y: 400 });
        return roteiro.chaveNova + "|" + ponteFalsa.chamadas.length;
    }
    function criarNova() {
        roteiro.novaPagina();
        return ponteFalsa.chamadas.join(",") + "|" + roteiro.chaveNova + "|" + camadaFalsa.mensagem;
    }
    function soltarSemMover() {
        ponteFalsa.chamadas = [];
        roteiro.iniciarArrasto("us:A.qml#2", { x: 20, y: 60 });
        roteiro.soltarArrasto({ x: 21, y: 61 });
        return ponteFalsa.chamadas.length + "|" + roteiro.chaveNova;
    }
    function tirarSeta() {
        ponteFalsa.chamadas = [];
        roteiro.desligar(roteiro.setas[0]);
        return ponteFalsa.chamadas.join(",");
    }
    function temOverlay() {
        var d = achar(roteiro, "overlay:A.qml:dialog1");
        var f = achar(roteiro, "overlay:A.qml:bottomedge1");
        return (d !== null) + "|" + (f !== null) + "|" + (achar(roteiro, "overlay:B.qml:dialog1") !== null);
    }
    // Variáveis: chips, soltar a alça num chip, tipos que não combinam, criar.
    function temChip() {
        return (achar(roteiro, "chip:A.qml:logado") !== null) + "|" + (achar(roteiro, "chip:B.qml:outra") !== null);
    }
    function soltarNoChip(peca, tipo, chip) {
        ponteFalsa.chamadas = [];
        camadaFalsa.mensagem = "";
        var c = achar(roteiro, chip);
        var p = c.mapToItem(achar(roteiro, "conteudo"), 5, 5);
        roteiro.iniciarArrasto(peca, { x: 0, y: 0 }, tipo);
        roteiro.soltarArrasto(p);
        var menu = achar(roteiro, "menuAcoesVariavel");
        return menu.visible + "|" + (menu.visible ? menu.acoes.length : 0);
    }
    // Variáveis do app: faixa fixa com chips, criar e tirar com "@app", soltar a alça, painel e rótulo.
    function faixaDoApp() {
        return (achar(roteiro, "faixaApp") !== null) + "|" + (achar(roteiro, "chip:@app:sessao") !== null) + "|" + (achar(roteiro, "chip:@app:total") !== null)
            + "|" + (achar(roteiro, "novaVariavel:@app") !== null);
    }
    function criarVariavelDoApp() {
        ponteFalsa.chamadas = [];
        roteiro.abrirForm("@app", { x: 10, y: 8 });
        achar(roteiro, "campoNomeVariavel").text = "token";
        roteiro.criarVariavel();
        return ponteFalsa.chamadas.join(",") + "|" + camadaFalsa.mensagem;
    }
    function tirarVariavelDoApp() {
        ponteFalsa.chamadas = [];
        roteiro.removerVar("@app", "sessao");
        return ponteFalsa.chamadas.join(",") + "|" + camadaFalsa.mensagem.slice(0, 9);
    }
    function botaoNoChipDoApp() { return soltarNoChip("us:B.qml#1", "Button", "chip:@app:sessao"); }
    function chaveNoChipDoAppInt() { return soltarNoChip("us:B.qml#1", "Switch", "chip:@app:total") + "|" + camadaFalsa.mensagem.slice(0, 11); }
    function ligarAoApp() {
        ponteFalsa.chamadas = [];
        roteiro.aplicarAcao("alternar");
        return ponteFalsa.chamadas.join(",");
    }
    function painelComApp() {
        var q = roteiro.opcoesQuando({ cond: "!AppVars.sessao" }, roteiro.variaveisBool("A.qml").concat(roteiro.variaveisBoolApp()));
        var marcada = q.filter(function (o) { return o.marcado; })[0];
        return q.map(function (o) { return o.rotulo; }).join(",") + "|" + marcada.id + "|" + roteiro.textoCondicao("!AppVars.sessao") + "|" + roteiro.textoCondicao("AppVars.sessao") + "|" + roteiro.textoCondicao("logado");
    }
    function botaoNoChipBool() { return soltarNoChip("us:A.qml#2", "Button", "chip:A.qml:logado"); }
    function chaveNoChipBool() { return soltarNoChip("us:A.qml#2", "Switch", "chip:A.qml:logado"); }
    function chaveNoChipInt() { return soltarNoChip("us:A.qml#2", "Switch", "chip:A.qml:n") + "|" + camadaFalsa.mensagem.slice(0, 11); }
    function botaoNoChipDeOutraPagina() { return soltarNoChip("us:A.qml#2", "Button", "chip:B.qml:outra") + "|" + camadaFalsa.mensagem.slice(0, 11); }
    function escolherAcao() {
        ponteFalsa.chamadas = [];
        roteiro.aplicarAcao("alternar");
        return ponteFalsa.chamadas.join(",");
    }
    function criarVariavelPeloForm() {
        ponteFalsa.chamadas = [];
        roteiro.abrirForm("A.qml", { x: 10, y: 10 });
        achar(roteiro, "campoNomeVariavel").text = "ativo";
        roteiro.tipoForm = "real";
        roteiro.criarVariavel();
        return ponteFalsa.chamadas.join(",") + "|" + roteiro.paginaForm.length;
    }
    // Soltar no vazio e escolher Diálogo ou Folha inferior.
    function criarOverlay(tipo) {
        ponteFalsa.chamadas = [];
        roteiro.iniciarArrasto("us:A.qml#2", { x: 20, y: 60 }, "Button");
        roteiro.soltarArrasto({ x: 500, y: 400 });
        roteiro.novoOverlay(tipo);
        return ponteFalsa.chamadas.join(",") + "|" + roteiro.chaveNova + "|" + camadaFalsa.mensagem.slice(0, 8);
    }
    function criarDialogo() { return criarOverlay("Dialog"); }
    function criarFolha() { return criarOverlay("BottomEdge"); }
    // Zoom: 125%, trava em 200% e em 25%, o conteúdo escala junto.
    function zoomTeste() {
        roteiro.zoomar(1.25);
        var a = roteiro.zoom + "|" + achar(roteiro, "conteudo").scale;
        roteiro.zoomar(100);
        var b = roteiro.zoom;
        roteiro.zoomar(0.0001);
        var c = roteiro.zoom;
        roteiro.zoomar(1 / roteiro.zoom);
        return a + "|" + b + "|" + c + "|" + roteiro.zoom;
    }
    // Fila de páginas: quebra em linhas pela largura (640 → 3 colunas); a 4ª vai para a 2ª linha.
    function fila() {
        return roteiro.caixaX(2) + "," + roteiro.caixaY(2) + "|" + roteiro.caixaX(3) + "," + (roteiro.caixaY(3) > 10);
    }
    function abrirFormTeste() {
        roteiro.abrirForm("A.qml", Qt.point(20, 60));
        return roteiro.paginaForm;
    }
    function formAberto() { return roteiro.paginaForm; }
}
