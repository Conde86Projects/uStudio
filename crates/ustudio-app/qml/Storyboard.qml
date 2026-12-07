import QtQuick 2.15
import com.ustudio.app 1.0
import Lomiri.Components 1.3
import QtQuick.Controls 2.15 as QQC

// Storyboard (T43+M8.2): miniaturas fiéis das páginas (Loader do
// estagiado, caixa quando não monta), nós que se arrastam pelo título
// (posição só na sessão) e setas calculadas dos `push` reais.
// Clicar na miniatura abre a página; o botão da seta seleciona no canvas.
// Editável (0.3.0): puxar a alça ● de um botão até uma página liga os dois
// (escreve o `push` no código); soltar no vazio oferece "Nova página aqui";
// o × da seta tira a navegação. Cada página mostra suas variáveis (as
// `property bool/int/real/string` da raiz) como chips: soltar a alça de um
// botão num chip escreve a ação no código (alternar, somar…); um Interruptor
// ou Caixa de opção amarra o `checked` à variável; o + cria uma variável.
// Tudo é patch de QML e passo do Desfazer.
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
    // Variáveis do app (AppVars.qml): `{ nome, tipo, inicial }`, fora de qualquer página.
    property var varsApp: []
    property var alertas: []
    property string erro: ""

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    // Posições da sessão: nome → {x, y}. Sem entrada, vale a fila.
    property var pos: ({})

    // Zoom do mapa (Ctrl + roda, pinça ou os botões − +), de 25% a 200%.
    property real zoom: 1.0
    function zoomar(fator, px, py) {
        var novo = Math.max(0.25, Math.min(2.0, zoom * fator));
        if (novo === zoom) return;
        // Mantém sob o cursor (ou no centro) o ponto que estava ali.
        if (px === undefined) { px = flick.width / 2; py = flick.height / 2; }
        var cx = (flick.contentX + px) / zoom;
        var cy = (flick.contentY + py) / zoom;
        zoom = novo;
        flick.contentX = Math.max(0, cx * zoom - px);
        flick.contentY = Math.max(0, cy * zoom - py);
    }

    // Geometria do nó.
    property int largNo: 176
    property int altTitulo: 28
    property int altMini: 310
    property int altPe: 22
    // Faixa dos chips de variável, embaixo de cada nó.
    property int altVars: 70

    function altNo() { return altTitulo + altMini + altPe + altVars; }

    // Fila padrão: 176 de largura, passo 200, e quebra em linhas pela largura da janela
    // (a fila só para a direita deixava as últimas páginas fora da vista, sem como chegar).
    function colunas() { return Math.max(1, Math.floor((mapa.width - 10) / 200)); }
    function caixaX(i) { return 10 + (i % colunas()) * 200; }
    function caixaY(i) { return 10 + Math.floor(i / colunas()) * (altNo() + 40); }

    function noX(nome, i) {
        return (nome in pos) ? pos[nome].x : caixaX(i);
    }

    function noY(nome, i) {
        return (nome in pos) ? pos[nome].y : caixaY(i);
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

    // Peças em que se puxa a alça: as que o usuário clica.
    readonly property var clicaveis: ["Button", "ListItem", "ComboButton", "Switch", "CheckBox", "MouseArea"]

    // Arrasto da alça: `{ chave, x0, y0, x, y }` em coordenadas do conteúdo.
    property var arrasto: null
    // Menu ao soltar no vazio.
    property string chaveNova: ""

    function temSeta(chave) {
        for (var i = 0; i < setas.length; i++) if (setas[i].chave === chave) return true;
        return false;
    }

    function iniciarArrasto(chave, p, tipo) {
        chaveNova = "";
        menuVar.visible = false;
        arrasto = { chave: chave, x0: p.x, y0: p.y, x: p.x, y: p.y, tipo: tipo || "Button" };
        previa.requestPaint();
    }

    function moverArrasto(p) {
        if (!arrasto) return;
        arrasto = { chave: arrasto.chave, x0: arrasto.x0, y0: arrasto.y0, x: p.x, y: p.y, tipo: arrasto.tipo };
        previa.requestPaint();
    }

    // A página sob o ponto (`""` = vazio).
    function paginaEm(x, y) {
        for (var i = 0; i < nos.length; i++) {
            var nx = noX(nos[i].nome, i);
            var ny = noY(nos[i].nome, i);
            if (x >= nx && x <= nx + largNo && y >= ny && y <= ny + altNo()) return nos[i].nome;
        }
        return "";
    }

    function avisar(texto) {
        if (camada) camada.mensagem = texto;
    }

    // Solta a alça: sobre uma página liga; no vazio abre o menu da página nova.
    function soltarArrasto(p) {
        if (!arrasto) return;
        var chave = arrasto.chave;
        var tipo = arrasto.tipo;
        var x0 = arrasto.x0, y0 = arrasto.y0;
        arrasto = null;
        previa.requestPaint();
        if (Math.abs(p.x - x0) + Math.abs(p.y - y0) < 6) return;   // foi só um clique
        var chip = chipSob(conteudo, p) || chipSob(faixaApp, p);
        if (chip) {
            oferecerAcoes(chave, tipo, chip, p);
            return;
        }
        var alvo = paginaEm(p.x, p.y);
        if (alvo !== "") {
            ligar(chave, alvo);
            return;
        }
        menuNovo.px = Math.min(p.x, Math.max(0, conteudo.width - menuNovo.width));
        menuNovo.py = p.y;
        chaveNova = chave;
    }

    // O chip de variável sob o ponto (percorre a árvore; `null` = nenhum).
    function chipSob(item, p) {
        if (item.objectName && item.objectName.indexOf("chip:") === 0 && item.visible) {
            var o = item.mapToItem(conteudo, 0, 0);
            if (p.x >= o.x && p.x <= o.x + item.width && p.y >= o.y && p.y <= o.y + item.height) return item;
        }
        for (var i = 0; i < item.children.length; i++) {
            var r = chipSob(item.children[i], p);
            if (r) return r;
        }
        return null;
    }

    // Página do objeto (`us:LoginPage.qml#4` → `LoginPage.qml`).
    function paginaDaChave(chave) {
        var arq = chave.slice(3).split("#")[0].split("/");
        return arq[arq.length - 1];
    }

    // Nome do tipo para quem não programa (o valor gravado no código continua bool/int/real/string).
    function nomeTipo(t) {
        return t === "bool" ? Idioma.tr("Sim/Não") : t === "int" ? Idioma.tr("Número inteiro")
             : t === "real" ? Idioma.tr("Número com vírgula") : t === "string" ? Idioma.tr("Texto") : t;
    }

    // Clique no chip: lista os botões da página; escolher um mostra as ações da variável.
    function abrirBotoes(chip, p) {
        var lista = [];
        for (var i = 0; i < nos.length; i++) {
            if (nos[i].nome !== chip.pagina && chip.pagina !== "@app") continue;
            var a = no_alcas(nos[i].nome);
            for (var k = 0; k < a.length; k++) lista.push({ chave: a[k].chave, tipo: a[k].tipo });
            for (var o = 0; o < nos[i].ovls.length; o++)
                for (var b = 0; b < nos[i].ovls[o].botoes.length; b++)
                    lista.push({ chave: nos[i].ovls[o].botoes[b].chave, tipo: nos[i].ovls[o].botoes[b].tipo });
        }
        if (lista.length === 0) {
            avisar(Idioma.tr("A página %1 não tem botão para ligar a %2.").arg(chip.pagina).arg(chip.nomeVar));
            return;
        }
        var itens = [];
        for (var j = 0; j < lista.length; j++) {
            var nomeBtn = ponte.descrever(lista[j].chave).split(" · ")[0];
            itens.push({ texto: Idioma.tr("Ao tocar em %1…").arg(nomeBtn), acao: "btn:" + j });
        }
        menuVar.botoes = lista;
        menuVar.chip = chip;
        abrirMenu(itens, p);
    }

    // Alças (botões) já medidas da miniatura de uma página.
    function no_alcas(nome) { return alcasPorNo[nome] || []; }
    property var alcasPorNo: ({})

    // Menu pequeno genérico (lista de `{ texto, acao }`) no ponto `p`.
    function abrirMenu(itens, p) {
        menuVar.acoes = itens;
        menuVar.px = Math.min(p.x, Math.max(0, conteudo.width - menuVar.width));
        menuVar.py = p.y;
        menuVar.visible = true;
    }

    // Botão direito: só Remover.
    function menuRemover(p, texto, fazer) {
        menuVar.botoes = [];
        menuVar.aoRemover = fazer;
        abrirMenu([{ texto: texto, acao: "remover" }], p);
    }

    // Botão direito na seta: trocar o jeito de navegar (empilhar, trocar a atual, voltar) ou tirar.
    function menuSeta(p, seta) {
        var itens = [];
        if (seta.modo !== "push") itens.push({ texto: Idioma.tr("Empilhar a página (push)"), acao: "nav:push" });
        if (seta.modo !== "trocar") itens.push({ texto: Idioma.tr("Trocar a página atual (pop e push)"), acao: "nav:trocar" });
        itens.push({ texto: Idioma.tr("Só voltar (pop)"), acao: "nav:voltar" });
        itens.push({ texto: seta.chave.indexOf("@") >= 0 ? Idioma.tr("Fazer a ação voltar") : Idioma.tr("Tirar a navegação para %1").arg(seta.para), acao: "remover" });
        menuVar.botoes = [];
        menuVar.aoRemover = function () { mapa.desligar(seta); };
        menuVar.seta = seta;
        abrirMenu(itens, p);
    }

    // ---- Painel da condição (clique na seta): Quando, For, Se ir para, Senão ir para ----
    property string painelChave: ""
    property string painelSinal: "clicked"
    readonly property var painelEstado: estadoDaNavegacao(painelChave, nos, setas)

    // O que o código diz sobre a navegação daquela chave (botão ou Action): página, condição e os dois destinos
    // (`X.qml`, `trocar:X.qml` ou `voltar`).
    function estadoDaNavegacao(chave, nosAtuais, setasAtuais) {
        var r = { achou: false, pagina: "", cond: "", se: "", senao: "" };
        if (chave === "") return r;
        for (var i = 0; i < setasAtuais.length; i++) {
            var s = setasAtuais[i];
            if (s.chave !== chave) continue;
            r.achou = true;
            r.pagina = s.de;
            if (s.cond !== "") r.cond = s.cond;
            var tok = (s.modo === "trocar" ? "trocar:" : "") + s.para;
            if (s.ramo === "senao") r.senao = tok; else r.se = tok;
        }
        for (var n = 0; n < nosAtuais.length; n++) {
            for (var v = 0; v < nosAtuais[n].voltas.length; v++) {
                var volta = nosAtuais[n].voltas[v];
                if (volta.chave !== chave) continue;
                r.achou = true;
                r.pagina = nosAtuais[n].nome;
                if (volta.cond !== "") r.cond = volta.cond;
                if (volta.ramo === "senao") r.senao = "voltar"; else r.se = "voltar";
            }
        }
        return r;
    }

    // Variáveis Sim/Não (bool) da página.
    function variaveisBool(pagina) {
        var saida = [];
        for (var i = 0; i < nos.length; i++) {
            if (nos[i].nome !== pagina) continue;
            for (var k = 0; k < nos[i].vars.length; k++)
                if (nos[i].vars[k].tipo === "bool") saida.push(nos[i].vars[k].nome);
        }
        return saida;
    }

    // As Sim/Não do app, com o prefixo que o código usa (`AppVars.logado`).
    function variaveisBoolApp() {
        var saida = [];
        for (var i = 0; i < varsApp.length; i++)
            if (varsApp[i].tipo === "bool") saida.push("AppVars." + varsApp[i].nome);
        return saida;
    }

    function abrirPainelSeta(seta, p) {
        menuVar.visible = false;
        chaveNova = "";
        painelChave = seta.chave;
        painelSinal = sinalDe(seta);
        painelSeta.px = Math.min(p.x, Math.max(0, conteudo.width - painelSeta.width));
        painelSeta.py = p.y;
    }

    function fecharPainelSeta() { painelChave = ""; }

    // Um gesto do painel (`se`, `inverter`, `variavel`, `destino`, `senao`, `tirar-senao`, `remover`).
    function gestoDoPainel(gesto, arg) {
        var r = ponte.condicao_da_navegacao(painelChave, painelSinal, gesto, arg);
        if (r.indexOf("ok|") !== 0) {
            avisar(Idioma.msg(r));
            return;
        }
        avisar(Idioma.tr("Escrevi no código a condição da navegação."));
        if (visible) recarregar();
    }

    function escolherQuando(variavel) {
        var e = painelEstado;
        if (variavel === "") { if (e.cond !== "") gestoDoPainel("remover", ""); return; }
        gestoDoPainel(e.cond === "" ? "se" : "variavel", variavel);
    }

    function escolherValor(verdadeiro) {
        if ((painelEstado.cond.charAt(0) !== "!") !== verdadeiro) gestoDoPainel("inverter", "");
    }

    // As opções (chips) de cada linha do painel; `secao` + `arg` dizem o que o clique faz (`aplicarChip`).
    function opcoesQuando(e, vars) {
        var r = [];
        if (vars.length > 0) r.push({ id: "quando:sempre", secao: "quando", arg: "", rotulo: Idioma.tr("sempre"), marcado: e.cond === "" });
        for (var i = 0; i < vars.length; i++)
            r.push({ id: "quando:" + vars[i], secao: "quando", arg: vars[i], rotulo: vars[i].indexOf("AppVars.") === 0 ? Idioma.tr("app · %1").arg(vars[i].slice(8)) : vars[i], marcado: e.cond.replace("!", "") === vars[i] });
        return r;
    }

    function opcoesValor(e) {
        var verdadeiro = e.cond.charAt(0) !== "!";
        return [{ id: "for:verdadeiro", secao: "for", arg: "1", rotulo: Idioma.tr("verdadeiro"), marcado: verdadeiro },
                { id: "for:falso", secao: "for", arg: "0", rotulo: Idioma.tr("falso"), marcado: !verdadeiro }];
    }

    function opcoesDestino(secao, e) {
        var atual = secao === "se" ? e.se : e.senao;
        var r = [];
        if (secao === "senao") r.push({ id: "senao:nada", secao: secao, arg: "", rotulo: Idioma.tr("nada"), marcado: atual === "" });
        for (var i = 0; i < nos.length; i++) {
            var nome = nos[i].nome;
            r.push({ id: secao + ":" + nome, secao: secao, arg: nome, rotulo: nome.replace(".qml", ""), marcado: atual === nome || atual === "trocar:" + nome });
        }
        r.push({ id: secao + ":voltar", secao: secao, arg: "voltar", rotulo: Idioma.tr("↩ voltar"), marcado: atual === "voltar" });
        return r;
    }

    function aplicarChip(o) {
        if (o.secao === "quando") escolherQuando(o.arg);
        else if (o.secao === "for") escolherValor(o.arg === "1");
        else if (o.secao === "se") escolherSe(o.arg);
        else escolherSenao(o.arg);
    }

    function escolherSe(destino) { gestoDoPainel("destino", destino); }

    function escolherSenao(destino) {
        if (destino === "") { if (painelEstado.senao !== "") gestoDoPainel("tirar-senao", ""); return; }
        gestoDoPainel("senao", destino);
    }

    // Os itens do menu aberto (só para o teste).
    function menuAcoes() { return menuVar.acoes; }

    // Muda o modo da seta: push, trocar (`trocar:X.qml`) ou voltar (pop). Com condição, muda o destino do ramo.
    function mudarModo(seta, modo) {
        var destino = modo === "voltar" ? "voltar" : modo === "trocar" ? "trocar:" + seta.para : seta.para;
        var r = seta.cond !== ""
            ? ponte.condicao_da_navegacao(seta.chave, sinalDe(seta), seta.ramo === "senao" ? "senao" : "destino", destino)
            : ponte.ligar_pagina(seta.chave, "clicked", destino);
        if (r.indexOf("ok|") !== 0) {
            avisar(Idioma.msg(r));
            return;
        }
        avisar(modo === "voltar" ? Idioma.tr("Escrevi no código: voltar (pageStack.pop).")
             : modo === "trocar" ? Idioma.tr("Escrevi no código: trocar a página atual por %1 (pageStack.pop e push).").arg(seta.para)
                                 : Idioma.tr("Escrevi no código: navegar para %1 (pageStack.push).").arg(seta.para));
        if (visible) recarregar();
    }

    // Soltou no vazio e escolheu "Voltar": o botão passa a só voltar (pageStack.pop).
    function voltarAqui() {
        var chave = chaveNova;
        chaveNova = "";
        var r = ponte.ligar_pagina(chave, "clicked", "voltar");
        if (r.indexOf("ok|") !== 0) {
            avisar(Idioma.msg(r));
            return;
        }
        avisar(Idioma.tr("Escrevi no código: voltar (pageStack.pop)."));
        if (visible) recarregar();
    }

    // Tira o "voltar" (pop) do botão.
    function tirarVolta(volta) {
        var r = ponte.desligar_pagina(volta.chave, "clicked", "voltar");
        if (r.indexOf("ok|") !== 0) {
            avisar(Idioma.msg(r));
            return;
        }
        avisar(Idioma.tr("Tirei o voltar (pageStack.pop) do código."));
        if (visible) recarregar();
    }

    // As ações que cabem naquela peça e naquele tipo de variável.
    function acoesDa(tipoPeca, tipoVar) {
        var checavel = tipoPeca === "Switch" || tipoPeca === "CheckBox";
        if (checavel) return tipoVar === "bool" ? [{ texto: Idioma.tr("Ligar o valor à variável"), acao: "valor" }] : [];
        if (tipoVar === "bool") return [{ texto: Idioma.tr("Alternar"), acao: "alternar" },
                                        { texto: Idioma.tr("Definir como verdadeiro"), acao: "verdadeiro" },
                                        { texto: Idioma.tr("Definir como falso"), acao: "falso" }];
        if (tipoVar === "int" || tipoVar === "real") return [{ texto: Idioma.tr("Somar 1"), acao: "somar" },
                                                             { texto: Idioma.tr("Subtrair 1"), acao: "subtrair" },
                                                             { texto: Idioma.tr("Zerar"), acao: "zerar" }];
        return [{ texto: Idioma.tr("Limpar"), acao: "limpar" }];
    }

    function oferecerAcoes(chave, tipoPeca, chip, p) {
        if (chip.pagina !== "@app" && paginaDaChave(chave) !== chip.pagina) {
            avisar(Idioma.tr("A variável %1 é da página %2: a peça tem que ser da mesma página.").arg(chip.nomeVar).arg(chip.pagina));
            return;
        }
        var acoes = acoesDa(tipoPeca, chip.tipoVar);
        if (acoes.length === 0) {
            avisar(Idioma.tr("Interruptor e Caixa de opção só ligam a variáveis bool (%1 é %2).").arg(chip.nomeVar).arg(chip.tipoVar));
            return;
        }
        menuVar.chave = chave;
        menuVar.variavel = chip.pagina === "@app" ? "AppVars." + chip.nomeVar : chip.nomeVar;
        menuVar.acoes = acoes;
        menuVar.px = Math.min(p.x, Math.max(0, conteudo.width - menuVar.width));
        menuVar.py = p.y;
        menuVar.visible = true;
    }

    function aplicarAcao(acao) {
        menuVar.visible = false;
        if (acao === "remover") { if (menuVar.aoRemover) menuVar.aoRemover(); return; }
        if (acao.indexOf("nav:") === 0) { mudarModo(menuVar.seta, acao.slice(4)); return; }
        if (acao.indexOf("btn:") === 0) {
            var b = menuVar.botoes[parseInt(acao.slice(4))];
            var c = menuVar.chip;
            oferecerAcoes(b.chave, b.tipo, c, c.mapToItem(conteudo, 0, c.height + 2));
            return;
        }
        var chave = menuVar.chave, variavel = menuVar.variavel;
        var r = ponte.ligar_variavel(chave, "clicked", variavel, acao);
        if (r.indexOf("ok|") !== 0) {
            avisar(Idioma.msg(r));
            return;
        }
        avisar(Idioma.tr("Escrevi no código a ação sobre %1.").arg(variavel));
        if (visible) recarregar();
    }

    // Formulário do + : nome e tipo da variável nova.
    property string paginaForm: ""
    property string tipoForm: "bool"

    function abrirForm(pagina, p) {
        menuVar.visible = false;
        chaveNova = "";
        tipoForm = "bool";
        seletorTipo.aberto = false;
        campoNomeVar.text = "";
        formVar.px = Math.min(p.x, Math.max(0, conteudo.width - formVar.width));
        formVar.py = p.y;
        paginaForm = pagina;
        campoNomeVar.forceActiveFocus();
    }

    function criarVariavel() {
        var r = ponte.criar_variavel(paginaForm, campoNomeVar.text.trim(), tipoForm);
        if (r.indexOf("ok|") !== 0) {
            avisar(Idioma.msg(r));
            return;
        }
        avisar(paginaForm === "@app" ? Idioma.tr("Variável %1 criada no app.").arg(r.slice(3))
                                     : Idioma.tr("Variável %1 criada na página %2.").arg(r.slice(3)).arg(paginaForm));
        paginaForm = "";
        if (visible) recarregar();
    }

    // Tira a variável da página (o uStudio recusa se o código ainda a usa).
    function removerVar(pagina, nome) {
        var r = ponte.remover_variavel(pagina, nome);
        if (r.indexOf("ok|") !== 0) {
            avisar(Idioma.msg(r));
            return;
        }
        avisar(pagina === "@app" ? Idioma.tr("Variável %1 tirada do app (Desfazer volta).").arg(nome)
                                 : Idioma.tr("Variável %1 tirada da página %2 (Desfazer volta).").arg(nome).arg(pagina));
        if (visible) recarregar();
    }

    // Os botões Desfazer/Refazer da barra de cima, aqui ao alcance do Mapa.
    signal pedirDesfazer()
    signal pedirRefazer()

    function ligar(chave, pagina) {
        var r = ponte.ligar_pagina(chave, "clicked", pagina);
        if (r.indexOf("ok|") !== 0) {
            avisar(Idioma.msg(r));
            return;
        }
        avisar(Idioma.tr("Escrevi no código: navegar para %1 (pageStack.push).").arg(pagina));
        if (visible) recarregar();
    }

    function novaPagina() {
        var chave = chaveNova;
        chaveNova = "";
        var r = ponte.nova_pagina_ligada(chave, "clicked");
        if (r.indexOf("ok|") !== 0) {
            avisar(Idioma.msg(r));
            return;
        }
        avisar(Idioma.tr("Página %1 criada e ligada ao botão.").arg(r.slice(3)));
        if (visible) recarregar();
    }

    // Soltou no vazio e escolheu Diálogo ou Folha inferior: cria na página do
    // botão e liga o botão a ele.
    function novoOverlay(tipo) {
        var chave = chaveNova;
        chaveNova = "";
        var r = ponte.novo_overlay_ligado(chave, "clicked", tipo);
        if (r.indexOf("ok|") !== 0) {
            avisar(Idioma.msg(r));
            return;
        }
        var id = r.slice(3);
        avisar(tipo === "Dialog" ? Idioma.tr("Diálogo %1 criado; o botão o abre.").arg(id)
             : tipo === "Alert" ? Idioma.tr("Alerta %1 criado; o botão o abre e o OK o fecha.").arg(id)
                                : Idioma.tr("Folha inferior %1 criada; o botão a abre.").arg(id));
        if (visible) recarregar();
    }

    // Onde fica o rótulo da seta `i` (entre as duas páginas; laço próprio logo abaixo do arco). Rótulos que cairiam
    // um sobre o outro (mesmas páginas, ou páginas vizinhas) descem um degrau cada.
    function posRotulo(i, de, para) {
        function base(d, p, laco) {
            return { x: (d.x + p.x) / 2 + largNo / 2 - 80, y: laco ? d.y + altNo() + 28 : (d.y + p.y + altNo()) / 2 - 12 };
        }
        var eu = base(de, para, setas[i].de === setas[i].para);
        var degrau = 0;
        for (var k = 0; k < i; k++) {
            var d2 = noPorNome(setas[k].de), p2 = noPorNome(setas[k].para);
            if (d2 === null || p2 === null) continue;
            var outro = base(d2, p2, setas[k].de === setas[k].para);
            if (Math.abs(outro.x - eu.x) < 190 && Math.abs(outro.y - eu.y) < 10) degrau++;
        }
        return { x: eu.x, y: eu.y + degrau * 28 };
    }

    // Desenvolvimento (`--painel-seta=id`): abre o painel da seta do botão com esse id.
    function abrirPainelPorBotao(id) {
        for (var i = 0; i < setas.length; i++) {
            if (setas[i].texto.indexOf(id + " · ") !== 0) continue;
            var de = noPorNome(setas[i].de), para = noPorNome(setas[i].para);
            if (de === null || para === null) continue;
            var pos = posRotulo(i, de, para);
            abrirPainelSeta(setas[i], { x: pos.x + 80, y: pos.y + 30 });
            return;
        }
    }

    // O sinal do rótulo `id · onSinal`: a ponte pede `clicked`, não o handler `onClicked`.
    function sinalDe(seta) {
        var partes = seta.texto.split(" · ");
        var nomeSinal = partes.length > 1 ? partes[partes.length - 1] : "onClicked";
        return nomeSinal.indexOf("on") === 0 && nomeSinal.length > 2
            ? nomeSinal.charAt(2).toLowerCase() + nomeSinal.slice(3) : nomeSinal;
    }

    // `logado` vira "se logado" e `!logado` "se não logado".
    function textoCondicao(cond) {
        var negado = cond.charAt(0) === "!";
        var nome = negado ? cond.slice(1) : cond;
        if (nome.indexOf("AppVars.") === 0)
            return (negado ? Idioma.tr("se não %1 (app)") : Idioma.tr("se %1 (app)")).arg(nome.slice(8));
        return negado ? Idioma.tr("se não %1").arg(nome) : Idioma.tr("se %1").arg(nome);
    }

    // Rótulo da seta: "se logado · entrar", "senão · entrar" ou o de sempre; ⇄ quando troca a página.
    function rotuloDaSeta(seta) {
        var nome = seta.texto.split(" · ")[0];
        var pref = seta.ramo === "senao" ? Idioma.tr("senão") : (seta.cond !== "" ? textoCondicao(seta.cond) : "");
        return (seta.modo === "trocar" ? "⇄ " : "") + (pref !== "" ? pref + " · " + nome : seta.texto);
    }

    // Tira a navegação da seta (o rótulo é `id · onSinal`).
    function desligar(seta) {
        var sinal = sinalDe(seta);
        var r = ponte.desligar_pagina(seta.chave, sinal, seta.para);
        if (r.indexOf("ok|") !== 0) {
            avisar(Idioma.msg(r));
            return;
        }
        avisar(seta.chave.indexOf("@") >= 0 ? Idioma.tr("A ação agora volta (pageStack.pop).")
                                           : Idioma.tr("Tirei a navegação para %1 do código.").arg(seta.para));
        if (visible) recarregar();
    }

    // Peças clicáveis da miniatura carregada, com a alça no meio da borda direita.
    function coletarAlcas(item, relativoA, saida, acoes) {
        if (!item) return;
        var nome = item.objectName;
        if (nome && nome.indexOf("us:") === 0 && item.width > 0 && item.height > 0) {
            var d = ponte.descrever(nome).split(" · ");
            if (clicaveis.indexOf(d[1]) >= 0) {
                var p = item.mapToItem(relativoA, item.width, item.height / 2);
                saida.push({ chave: nome, x: p.x, y: p.y, tipo: d[1] });
            } else if (d[1] === "PageHeader" && acoes) {
                alcasDasAcoes(item, nome, relativoA, saida, acoes);
            }
        }
        var filhos = item.children;
        for (var i = 0; i < filhos.length; i++) coletarAlcas(filhos[i], relativoA, saida, acoes);
    }

    // Botões que o cabeçalho desenha (itens com `action`), na ordem em que aparecem.
    function botoesDeAcao(item, saida) {
        if (item.action && item.visible && item.width > 0 && item.height > 0) saida.push(item);
        var filhos = item.children;
        for (var i = 0; i < filhos.length; i++) botoesDeAcao(filhos[i], saida);
        return saida;
    }

    // O botão da i-ésima Action de uma barra. Primeiro pela identidade (`barra.actions[i]` é a própria Action
    // que o cabeçalho desenha, e vale com texto repetido); sem isso, pelo texto (a n-ésima repetida), depois
    // pelo ícone, e por último pela ordem (a primeira Action fica na ponta direita da barra).
    function botaoDaAcao(cabecalho, barra, i, acao, anteriores) {
        var botoes = botoesDeAcao(barra && barra.children ? barra : cabecalho, []);
        if (botoes.length === 0) botoes = botoesDeAcao(cabecalho, []);
        var lista = barra ? barra.actions : null;
        if (lista && lista[i] !== undefined)
            for (var a = 0; a < botoes.length; a++) if (botoes[a].action === lista[i]) return botoes[a];
        var porTexto = botoes.filter(function (b) { return b.action.text === acao.texto; });
        var repetidas = anteriores.filter(function (x) { return x.texto === acao.texto; }).length;
        if (porTexto.length > repetidas) return porTexto[repetidas];
        var porIcone = botoes.filter(function (b) { return b.action.iconName === acao.icone; });
        if (porIcone.length > 0) return porIcone[0];
        // Pela ordem só quando a barra desenha todas as ações (senão a que foi para o menu "…" pegaria o botão de outra).
        if (!(barra && barra.children && lista && botoes.length === lista.length)) return null;
        botoes.sort(function (x, y) { return y.x - x.x; });
        return botoes[i] || null;
    }

    // Uma alça por Action do cabeçalho (embaixo do botão dela); a chave é `us:Arq#N@barra.i`.
    function alcasDasAcoes(cabecalho, nome, relativoA, saida, acoes) {
        var vistas = { leading: [], trailing: [] };
        for (var i = 0; i < acoes.length; i++) {
            if (acoes[i].chave.indexOf(nome + "@") !== 0) continue;
            var resto = acoes[i].chave.split("@")[1].split(".");
            var barra = cabecalho[resto[0] + "ActionBar"];
            var indice = parseInt(resto[1]);
            var botao = botaoDaAcao(cabecalho, barra, indice, acoes[i], vistas[resto[0]]);
            vistas[resto[0]].push(acoes[i]);
            if (!botao) continue;
            var p = botao.mapToItem(relativoA, botao.width / 2, botao.height);
            saida.push({ chave: acoes[i].chave, x: p.x, y: p.y, tipo: "Action" });
        }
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
        var vs = {};
        var vapp = [];
        var ovs = {};
        var acs = {};
        var vts = {};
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
                ns.push({ nome: p[1], inicial: p[2] === "1", itens: p[3], voltar: p[4] === "1", mini: mini, vars: [], ovls: [], acoes: [], voltas: [] });
            } else if (p[0] === "seta") {
                ss.push({ de: p[1], para: p[2], texto: p[3], chave: p[4], modo: p[5] === "trocar" ? "trocar" : "push", cond: p[6] || "", ramo: p[7] || "" });
            } else if (p[0] === "alerta") {
                als.push({ tipo: p[1], texto: p[2] });
            } else if (p[0] === "ovl") {
                if (!(p[1] in ovs)) ovs[p[1]] = [];
                ovs[p[1]].push({ id: p[2], tipo: p[3], quem: p[4], chave: p[5], botoes: [] });
            } else if (p[0] === "ovlbtn") {
                if (p[1] in ovs) {
                    for (var o = 0; o < ovs[p[1]].length; o++)
                        if (ovs[p[1]][o].id === p[2]) ovs[p[1]][o].botoes.push({ chave: p[3], tipo: p[4] });
                }
            } else if (p[0] === "volta") {
                if (!(p[1] in vts)) vts[p[1]] = [];
                vts[p[1]].push({ texto: p[2], chave: p[3], cond: p[4] || "", ramo: p[5] || "" });
            } else if (p[0] === "acao") {
                if (!(p[1] in acs)) acs[p[1]] = [];
                acs[p[1]].push({ chave: p[2], icone: p[3], texto: p[4], destino: p[5] });
            } else if (p[0] === "varapp") {
                vapp.push({ nome: p[1], tipo: p[2], inicial: p[3] });
            } else if (p[0] === "var") {
                if (!(p[1] in vs)) vs[p[1]] = [];
                vs[p[1]].push({ nome: p[2], tipo: p[3], inicial: p[4] });
            }
        }
        for (var v = 0; v < ns.length; v++) {
            ns[v].vars = ns[v].nome in vs ? vs[ns[v].nome] : [];
            ns[v].ovls = ns[v].nome in ovs ? ovs[ns[v].nome] : [];
            ns[v].acoes = ns[v].nome in acs ? acs[ns[v].nome] : [];
            ns[v].voltas = ns[v].nome in vts ? vts[ns[v].nome] : [];
        }
        // Só desenha seta entre caixas existentes (quebrada fica no alerta).
        var idx = {};
        for (var a = 0; a < ns.length; a++) idx[ns[a].nome] = a;
        var desenhadas = [];
        for (var b = 0; b < ss.length; b++) {
            if (ss[b].de in idx && ss[b].para in idx) desenhadas.push(ss[b]);
        }
        nos = ns;
        varsApp = vapp;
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

    // Faixa dos botões: o mapa começa embaixo dela, então nunca cobre o nome de uma página.
    Rectangle {
        id: faixaBotoes
        z: 49
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        height: 40
        color: estilo.fundoBarra
    }
    // Variáveis do app: uma faixa fixa fora das páginas (vale para todas). Soltar a alça de uma peça
    // num chip liga os dois, como no chip da página; o código leva o prefixo `AppVars.`.
    Rectangle {
        id: faixaApp
        objectName: "faixaApp"
        z: 48
        anchors.top: faixaBotoes.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        height: 28
        color: estilo.cartao
        Text {
            id: tituloApp
            x: 8
            anchors.verticalCenter: parent.verticalCenter
            text: Idioma.tr("Variáveis do app")
            color: estilo.textoSecundario
            font.pixelSize: estilo.tamanhoMiudo
        }
        Flow {
            x: tituloApp.width + 16
            width: parent.width - x - 8
            height: parent.height
            anchors.verticalCenter: parent.verticalCenter
            spacing: 4
            clip: true
            Rectangle {
                objectName: "novaVariavel:@app"
                width: 22
                height: 20
                radius: 10
                color: estilo.cartao
                border.color: estilo.acento
                Text { anchors.centerIn: parent; text: "+"; color: estilo.acento; font.bold: true }
                MouseArea {
                    anchors.fill: parent
                    onClicked: mapa.abrirForm("@app", Qt.point(Math.max(0, mapToItem(conteudo, mouse.x, 0).x), 8))
                }
            }
            Repeater {
                model: mapa.varsApp
                delegate: Rectangle {
                    objectName: "chip:@app:" + modelData.nome
                    property string pagina: "@app"
                    property string nomeVar: modelData.nome
                    property string tipoVar: modelData.tipo
                    width: Math.min(rotuloChipApp.implicitWidth + 12, 160) + 14
                    height: 20
                    radius: 4
                    color: estilo.cartao
                    border.color: estilo.linha
                    MouseArea {
                        anchors.fill: parent
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        onClicked: {
                            var p = Qt.point(Math.max(0, mapToItem(conteudo, mouse.x, 0).x), 8);
                            if (mouse.button === Qt.RightButton)
                                mapa.menuRemover(p, Idioma.tr("Remover a variável %1").arg(nomeVar), function () { mapa.removerVar("@app", nomeVar); });
                            else
                                mapa.abrirBotoes(parent, p);
                        }
                    }
                    Text {
                        id: rotuloChipApp
                        x: 6
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - 24
                        elide: Text.ElideRight
                        text: modelData.nome + " · " + mapa.nomeTipo(modelData.tipo)
                        color: estilo.texto
                        font.pixelSize: estilo.tamanhoMiudo
                    }
                    Text {
                        objectName: "tirarVar:@app:" + modelData.nome
                        x: parent.width - 14
                        anchors.verticalCenter: parent.verticalCenter
                        text: "×"
                        color: estilo.textoSecundario
                        font.pixelSize: estilo.tamanhoMiudo + 3
                        MouseArea {
                            anchors.fill: parent
                            anchors.margins: -4
                            onClicked: mapa.removerVar("@app", modelData.nome)
                        }
                    }
                }
            }
        }
    }
    Row {
        z: 50
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.margins: 8
        spacing: 6
        Row {
            objectName: "mapaZoom"
            spacing: 2
            Rectangle {
                objectName: "zoomMenos"
                width: 24; height: 24; radius: 4
                color: estilo.cartao; border.color: estilo.linha
                Text { anchors.centerIn: parent; text: "−"; color: estilo.texto }
                MouseArea { anchors.fill: parent; onClicked: mapa.zoomar(1 / 1.25) }
            }
            Rectangle {
                objectName: "zoomPorcento"
                width: 48; height: 24; radius: 4
                color: estilo.cartao; border.color: estilo.linha
                Text { anchors.centerIn: parent; text: Math.round(mapa.zoom * 100) + "%"; color: estilo.texto; font.pixelSize: estilo.tamanhoMiudo + 1 }
                // Clicar volta a 100%.
                MouseArea { anchors.fill: parent; onClicked: mapa.zoomar(1 / mapa.zoom) }
            }
            Rectangle {
                objectName: "zoomMais"
                width: 24; height: 24; radius: 4
                color: estilo.cartao; border.color: estilo.linha
                Text { anchors.centerIn: parent; text: "+"; color: estilo.texto }
                MouseArea { anchors.fill: parent; onClicked: mapa.zoomar(1.25) }
            }
        }
        Rectangle {
            objectName: "mapaDesfazer"
            width: 84; height: 24; radius: 4
            color: estilo.cartao; border.color: estilo.linha
            Text { anchors.centerIn: parent; text: Idioma.tr("↶ Desfazer"); color: estilo.texto; font.pixelSize: estilo.tamanhoMiudo + 1 }
            MouseArea { anchors.fill: parent; onClicked: mapa.pedirDesfazer() }
        }
        Rectangle {
            objectName: "mapaRefazer"
            width: 76; height: 24; radius: 4
            color: estilo.cartao; border.color: estilo.linha
            Text { anchors.centerIn: parent; text: Idioma.tr("↷ Refazer"); color: estilo.texto; font.pixelSize: estilo.tamanhoMiudo + 1 }
            MouseArea { anchors.fill: parent; onClicked: mapa.pedirRefazer() }
        }
    }

    // Ctrl + roda dá zoom em volta do cursor; sem Ctrl a roda rola o mapa.
    MouseArea {
        z: 40
        anchors.fill: flick
        acceptedButtons: Qt.NoButton
        onWheel: {
            if (wheel.modifiers & Qt.ControlModifier) {
                mapa.zoomar(wheel.angleDelta.y > 0 ? 1.1 : 1 / 1.1, wheel.x, wheel.y);
                wheel.accepted = true;
            } else if ((wheel.modifiers & Qt.ShiftModifier) || flick.contentHeight <= flick.height + 1) {
                // Só dá para rolar de lado (fila de páginas numa linha, ou Shift): a roda anda na horizontal.
                var passo = wheel.angleDelta.y !== 0 ? wheel.angleDelta.y : wheel.angleDelta.x;
                flick.contentX = Math.max(0, Math.min(flick.contentWidth - flick.width, flick.contentX - passo));
                wheel.accepted = true;
            } else {
                wheel.accepted = false;
            }
        }
    }

    Flickable {
        id: flick
        anchors.top: faixaApp.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        clip: true
        QQC.ScrollBar.vertical: QQC.ScrollBar {}
        QQC.ScrollBar.horizontal: QQC.ScrollBar {}
        contentWidth: larguraConteudo() * zoom
        contentHeight: alturaConteudo() * zoom

        PinchArea {
            anchors.fill: parent
            property real zoom0: 1
            onPinchStarted: zoom0 = mapa.zoom
            onPinchUpdated: mapa.zoomar(zoom0 * pinch.scale / mapa.zoom, pinch.center.x - flick.contentX, pinch.center.y - flick.contentY)
        }

        Item {
            id: conteudo
            objectName: "conteudo"
            width: larguraConteudo()
            height: alturaConteudo()
            scale: mapa.zoom
            transformOrigin: Item.TopLeft

            // Clicar no vazio do mapa fecha a caixa "Nova variável" e a lista de tipos.
            MouseArea {
                z: -1
                anchors.fill: parent
                onClicked: {
                    mapa.paginaForm = "";
                    seletorTipo.aberto = false;
                    mapa.fecharPainelSeta();
                }
            }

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
                            ctx.strokeStyle = setas[i].ramo === "senao" ? estilo.estadoAviso : estilo.acento;
                            ctx.setLineDash(setas[i].ramo === "senao" ? [2, 4] : (setas[i].modo === "trocar" ? [4, 3] : []));
                            ctx.beginPath();
                            ctx.arc(x1, y1 + 12, 12, 0.3, Math.PI - 0.3);
                            ctx.stroke();
                            ctx.setLineDash([]);
                            ponta(ctx, x1 - 11, y1 + 8, -Math.PI / 2);
                            continue;
                        }
                        // Troca a página atual (pop + push): tracejada; empilhar (push): contínua.
                        // "Senão": pontilhada e âmbar; trocar: tracejada; empilhar: contínua.
                        var senao = setas[i].ramo === "senao";
                        ctx.strokeStyle = senao ? estilo.estadoAviso : estilo.acento;
                        ctx.fillStyle = ctx.strokeStyle;
                        ctx.setLineDash(senao ? [2, 5] : (setas[i].modo === "trocar" ? [8, 5] : []));
                        ctx.beginPath();
                        ctx.moveTo(x1, y1);
                        ctx.lineTo(x2, y2);
                        ctx.stroke();
                        ctx.setLineDash([]);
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
                    property var alcas: []
                    x: noX(nomeNo, indiceNo)
                    y: noY(nomeNo, indiceNo)
                    width: largNo
                    height: altNo()
                    onXChanged: tela.requestPaint()
                    onYChanged: tela.requestPaint()

                    // Moldura do aparelho só em volta da prévia (como o Figma): o nome
                    // fica solto em cima e o rodapé fora dela. A inicial, borda laranja.
                    Rectangle {
                        y: altTitulo
                        width: parent.width
                        height: altMini
                        radius: 14
                        color: estilo.moldura
                        border.width: 4
                        border.color: modelData.inicial ? estilo.elo : estilo.molduraBorda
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
                        x: 4   // dentro da borda do aparelho
                        y: altTitulo + 4
                        width: parent.width - 8
                        height: altMini - 8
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
                            id: carrega
                            anchors.fill: parent
                            active: modelData.mini !== "" && modelData.mini.indexOf("erro: ") !== 0
                            asynchronous: true
                            source: active ? modelData.mini : ""
                            onStatusChanged: {
                                if (status === Loader.Error) no.quebrou = true;
                                if (status === Loader.Ready) achaAlcas.restart();
                            }
                        }
                        // As posições só assentam depois do primeiro layout.
                        Timer {
                            id: achaAlcas
                            interval: 350
                            onTriggered: {
                                var saida = [];
                                mapa.coletarAlcas(carrega.item, miniatura, saida, modelData.acoes);
                                no.alcas = saida;
                                var cp = mapa.alcasPorNo; cp[nomeNo] = saida; mapa.alcasPorNo = cp;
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
                        // Alça de cada peça clicável: puxar até uma página liga os dois.
                        Repeater {
                            model: no.alcas
                            delegate: Rectangle {
                                objectName: "alca:" + modelData.chave
                                readonly property bool ligada: mapa.temSeta(modelData.chave)
                                x: modelData.x - width / 2
                                y: modelData.y - height / 2
                                width: 14
                                height: 14
                                radius: 7
                                color: ligada ? estilo.acento : estilo.cartao
                                border.color: estilo.acento
                                border.width: 2
                                MouseArea {
                                    anchors.fill: parent
                                    anchors.margins: -5
                                    preventStealing: true
                                    cursorShape: Qt.CrossCursor
                                    onPressed: mapa.iniciarArrasto(modelData.chave, mapToItem(conteudo, mouse.x, mouse.y), modelData.tipo)
                                    onPositionChanged: if (pressed) mapa.moverArrasto(mapToItem(conteudo, mouse.x, mouse.y))
                                    onReleased: mapa.soltarArrasto(mapToItem(conteudo, mouse.x, mouse.y))
                                }
                            }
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
                        font.pixelSize: estilo.tamanhoMiudo
                    }
                    // Variáveis da página: soltar a alça de uma peça aqui liga os dois.
                    Flow {
                        y: altTitulo + altMini + altPe
                        x: 6
                        width: parent.width - 12
                        height: altVars
                        spacing: 4
                        clip: true
                        Rectangle {
                            objectName: "novaVariavel:" + nomeNo
                            width: 22
                            height: 20
                            radius: 10
                            color: estilo.cartao
                            border.color: estilo.acento
                            Text {
                                anchors.centerIn: parent
                                text: "+"
                                color: estilo.acento
                                font.bold: true
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: mapa.abrirForm(nomeNo, mapToItem(conteudo, mouse.x, mouse.y))
                            }
                        }
                        Repeater {
                            model: modelData.vars
                            delegate: Rectangle {
                                objectName: "chip:" + nomeNo + ":" + modelData.nome
                                property string pagina: nomeNo
                                property string nomeVar: modelData.nome
                                property string tipoVar: modelData.tipo
                                MouseArea {
                                    anchors.fill: parent
                                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                                    onClicked: {
                                        var p = mapToItem(conteudo, mouse.x, mouse.y);
                                        if (mouse.button === Qt.RightButton)
                                            mapa.menuRemover(p, Idioma.tr("Remover a variável %1").arg(nomeVar), function () { mapa.removerVar(nomeNo, nomeVar); });
                                        else
                                            mapa.abrirBotoes(parent, p);
                                    }
                                }
                                width: Math.min(rotuloChip.implicitWidth + 12, 160) + 14
                                height: 20
                                radius: 4
                                color: estilo.cartao
                                border.color: estilo.linha
                                Text {
                                    id: rotuloChip
                                    x: 6
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - 24
                                    elide: Text.ElideRight
                                    text: modelData.nome + " · " + mapa.nomeTipo(modelData.tipo)
                                    color: estilo.texto
                                    font.pixelSize: estilo.tamanhoMiudo
                                }
                                Text {
                                    objectName: "tirarVar:" + nomeNo + ":" + modelData.nome
                                    x: parent.width - 14
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: "×"
                                    color: estilo.textoSecundario
                                    font.pixelSize: estilo.tamanhoMiudo + 3
                                    MouseArea {
                                        anchors.fill: parent
                                        anchors.margins: -4
                                        onClicked: mapa.removerVar(nomeNo, modelData.nome)
                                    }
                                }
                            }
                        }
                        // Quem só volta (pageStack.pop): não tem página de destino, então não é seta; vira
                        // um chip "↩" (em cinza, sem a cor das navegações) com o × que tira o voltar.
                        Repeater {
                            model: modelData.voltas
                            delegate: Rectangle {
                                objectName: "volta:" + modelData.chave
                                width: Math.min(rotuloVolta.implicitWidth + 34, 230)
                                height: 20
                                radius: 10
                                color: "transparent"
                                border.color: estilo.textoSecundario
                                Text {
                                    id: rotuloVolta
                                    x: 8
                                    width: parent.width - 30
                                    anchors.verticalCenter: parent.verticalCenter
                                    elide: Text.ElideRight
                                    text: "↩ " + (modelData.ramo === "senao" ? Idioma.tr("senão") + " · "
                                                  : modelData.cond !== "" ? mapa.textoCondicao(modelData.cond) + " · " : "")
                                          + modelData.texto.split(" · ")[0]
                                    color: estilo.textoSecundario
                                    font.pixelSize: estilo.tamanhoMiudo
                                }
                                // Abre o painel da condição (o mesmo das setas).
                                MouseArea {
                                    objectName: "voltaPainel:" + modelData.chave
                                    anchors.fill: parent
                                    anchors.rightMargin: 20
                                    onClicked: mapa.abrirPainelSeta(modelData, mapToItem(conteudo, 0, height + 4))
                                }
                                Text {
                                    objectName: "tirarVolta:" + modelData.chave
                                    x: parent.width - 16
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: "×"
                                    color: estilo.textoSecundario
                                    font.pixelSize: estilo.tamanhoMiudo + 3
                                    MouseArea {
                                        anchors.fill: parent
                                        anchors.margins: -4
                                        onClicked: mapa.tirarVolta(modelData)
                                    }
                                }
                            }
                        }
                        // Diálogos e folhas da página: tracejado, com quem os abre.
                        Repeater {
                            model: modelData.ovls
                            delegate: Row {
                                id: linhaOvl
                                property var ovl: modelData
                                spacing: 4
                                Rectangle {
                                    objectName: "overlay:" + nomeNo + ":" + modelData.id
                                    width: Math.min(rotuloOvl.implicitWidth + 12, 164)
                                    height: 20
                                    radius: 4
                                    color: "transparent"
                                    border.color: estilo.acento
                                    Text {
                                        id: rotuloOvl
                                        anchors.centerIn: parent
                                        width: parent.width - 8
                                        elide: Text.ElideRight
                                        text: (modelData.tipo === "BottomEdge" ? "⌄ " : "▭ ") + modelData.id
                                              + (modelData.quem !== "" ? " ← " + modelData.quem.split(" · ")[0] : "")
                                        color: estilo.texto
                                        font.pixelSize: estilo.tamanhoMiudo
                                    }
                                    // Seleciona o diálogo/folha no canvas (título, texto e botões no painel).
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: {
                                            // O Dialog aparece aberto no Canvas (só na cópia de staging).
                                            if (modelData.tipo === "Dialog" && ponte) ponte.abrir_dialogo(modelData.chave);
                                            // O diálogo mora na página do nó: abre essa página e seleciona ele depois que ela carregar.
                                            mapa.abrirPagina(nomeNo);
                                            camada.pendente = modelData.chave;
                                        }
                                    }
                                }

                                // Botões de dentro do diálogo/folha: o popup está escondido (fora da
                                // miniatura), então cada um tem a própria alça aqui.
                                Repeater {
                                    model: linhaOvl.ovl.botoes
                                    delegate: Rectangle {
                                        objectName: "ovlbtn:" + modelData.chave
                                        readonly property bool ligada: mapa.temSeta(modelData.chave)
                                        readonly property string nomeBotao: ponte ? ponte.descrever(modelData.chave).split(" · ")[0] : ""
                                        width: rotuloBtn.implicitWidth + 30
                                        height: 20
                                        radius: 4
                                        color: "transparent"
                                        border.color: estilo.linha
                                        Text {
                                            id: rotuloBtn
                                            x: 6
                                            anchors.verticalCenter: parent.verticalCenter
                                            text: parent.nomeBotao
                                            color: estilo.textoSecundario
                                            font.pixelSize: estilo.tamanhoMiudo
                                        }
                                        Rectangle {
                                            objectName: "alca:" + modelData.chave
                                            anchors.verticalCenter: parent.verticalCenter
                                            x: parent.width - width - 4
                                            width: 12
                                            height: 12
                                            radius: 6
                                            color: parent.ligada ? estilo.acento : estilo.cartao
                                            border.color: estilo.acento
                                            border.width: 2
                                            MouseArea {
                                                anchors.fill: parent
                                                anchors.margins: -5
                                                preventStealing: true
                                                cursorShape: Qt.CrossCursor
                                                onPressed: mapa.iniciarArrasto(modelData.chave, mapToItem(conteudo, mouse.x, mouse.y), modelData.tipo)
                                                onPositionChanged: if (pressed) mapa.moverArrasto(mapToItem(conteudo, mouse.x, mouse.y))
                                                onReleased: mapa.soltarArrasto(mapToItem(conteudo, mouse.x, mouse.y))
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Rótulos das setas no ponto médio (clicar seleciona no canvas).
            Repeater {
                model: mapa.setas
                delegate: Button {
                    property var de: noPorNome(modelData.de)
                    property var para: noPorNome(modelData.para)
                    readonly property bool laco: modelData.de === modelData.para
                    visible: de !== null && para !== null
                    x: de !== null && para !== null ? mapa.posRotulo(index, de, para).x : 0
                    y: de !== null && para !== null ? mapa.posRotulo(index, de, para).y : 0
                    width: 160
                    height: 24
                    objectName: "seta:" + modelData.chave + ":" + modelData.ramo + ":" + modelData.para
                    text: mapa.rotuloDaSeta(modelData)
                    opacity: 0.85
                    // O clique abre o painel da condição (Quando, For, Se ir para, Senão ir para).
                    onClicked: mapa.abrirPainelSeta(modelData, mapToItem(conteudo, width / 2, height + 4))
                    MouseArea {
                        anchors.fill: parent
                        acceptedButtons: Qt.RightButton
                        onClicked: {
                            var p = mapToItem(conteudo, mouse.x, mouse.y);
                            mapa.menuSeta(p, modelData);
                        }
                    }
                    // Tira a navegação do código.
                    Rectangle {
                        objectName: "tirarSeta:" + modelData.chave + ":" + modelData.para
                        x: parent.width + 2
                        width: 24
                        height: 24
                        radius: 12
                        color: estilo.cartao
                        border.color: estilo.estadoCritico
                        Text {
                            anchors.centerIn: parent
                            text: "×"
                            color: estilo.estadoCritico
                            font.bold: true
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: mapa.desligar(modelData)
                        }
                    }
                }
            }

            // Linha que acompanha o mouse enquanto se puxa a alça.
            Canvas {
                id: previa
                anchors.fill: parent
                enabled: false
                onPaint: {
                    var ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    if (!mapa.arrasto) return;
                    ctx.strokeStyle = estilo.acento;
                    ctx.lineWidth = 2;
                    ctx.setLineDash([6, 4]);
                    ctx.beginPath();
                    ctx.moveTo(mapa.arrasto.x0, mapa.arrasto.y0);
                    ctx.lineTo(mapa.arrasto.x, mapa.arrasto.y);
                    ctx.stroke();
                }
            }

            // Painel da condição: abre ao clicar numa seta (ou no chip de voltar).
            Component {
                id: chipEscolha
                Rectangle {
                    objectName: "pq:" + modelData.id
                    width: rotuloEscolha.implicitWidth + 16
                    height: 22
                    radius: 11
                    color: modelData.marcado ? estilo.selecao : "transparent"
                    border.color: modelData.marcado ? estilo.acento : estilo.linha
                    Text {
                        id: rotuloEscolha
                        anchors.centerIn: parent
                        text: modelData.rotulo
                        color: estilo.texto
                        font.pixelSize: estilo.tamanhoMiudo
                    }
                    MouseArea {
                        anchors.fill: parent
                        onClicked: mapa.aplicarChip(modelData)
                    }
                }
            }
            Rectangle {
                id: painelSeta
                z: 100
                objectName: "painelSeta"
                property real px: 0
                property real py: 0
                readonly property var e: mapa.painelEstado
                readonly property var variaveis: mapa.variaveisBool(e.pagina).concat(mapa.variaveisBoolApp())
                visible: mapa.painelChave !== "" && e.achou
                x: px
                y: py
                width: 330
                height: colunaPainel.implicitHeight + 20
                radius: 6
                color: estilo.cartao
                border.color: estilo.acento
                // O painel não deixa o clique cair no fundo (que o fecharia).
                MouseArea { anchors.fill: parent }
                Column {
                    id: colunaPainel
                    x: 10
                    y: 10
                    width: parent.width - 20
                    spacing: 5
                    Text {
                        objectName: "painelTitulo"
                        width: parent.width
                        elide: Text.ElideRight
                        text: Idioma.tr("Condição da navegação") + (ponte && mapa.painelChave !== "" ? " · " + ponte.descrever(mapa.painelChave).split(" · ")[0] : "")
                        color: estilo.textoForte
                        font.bold: true
                    }
                    Text { text: Idioma.tr("Quando"); color: estilo.textoSecundario; font.pixelSize: estilo.tamanhoMiudo }
                    Flow {
                        width: parent.width
                        spacing: 4
                        Repeater { model: mapa.opcoesQuando(painelSeta.e, painelSeta.variaveis); delegate: chipEscolha }
                    }
                    Text {
                        objectName: "painelSemVariavel"
                        visible: painelSeta.variaveis.length === 0
                        width: parent.width
                        wrapMode: Text.WordWrap
                        text: Idioma.tr("Crie uma variável Sim/Não no + da página para usar uma condição.")
                        color: estilo.estadoAviso
                        font.pixelSize: estilo.tamanhoMiudo
                    }
                    Text { visible: painelSeta.e.cond !== ""; text: Idioma.tr("For"); color: estilo.textoSecundario; font.pixelSize: estilo.tamanhoMiudo }
                    Flow {
                        visible: painelSeta.e.cond !== ""
                        width: parent.width
                        spacing: 4
                        Repeater { model: mapa.opcoesValor(painelSeta.e); delegate: chipEscolha }
                    }
                    Text { text: Idioma.tr("Ir para"); color: estilo.textoSecundario; font.pixelSize: estilo.tamanhoMiudo }
                    Flow {
                        width: parent.width
                        spacing: 4
                        Repeater { model: mapa.opcoesDestino("se", painelSeta.e); delegate: chipEscolha }
                    }
                    Text { visible: painelSeta.e.cond !== ""; text: Idioma.tr("Senão ir para"); color: estilo.textoSecundario; font.pixelSize: estilo.tamanhoMiudo }
                    Flow {
                        visible: painelSeta.e.cond !== ""
                        width: parent.width
                        spacing: 4
                        Repeater { model: mapa.opcoesDestino("senao", painelSeta.e); delegate: chipEscolha }
                    }
                    Row {
                        spacing: 14
                        Text {
                            objectName: "painelVerNoCanvas"
                            text: Idioma.tr("Ver no canvas")
                            color: estilo.elo
                            font.pixelSize: estilo.tamanhoMiudo
                            MouseArea {
                                anchors.fill: parent
                                anchors.margins: -4
                                onClicked: {
                                    var chave = mapa.painelChave;
                                    mapa.fecharPainelSeta();
                                    if (janela) janela.modo = "canvas";
                                    camada.selecionar(chave.split("@")[0]);
                                }
                            }
                        }
                        Text {
                            objectName: "painelFechar"
                            text: Idioma.tr("Fechar")
                            color: estilo.textoSecundario
                            font.pixelSize: estilo.tamanhoMiudo
                            MouseArea {
                                anchors.fill: parent
                                anchors.margins: -4
                                onClicked: mapa.fecharPainelSeta()
                            }
                        }
                    }
                }
            }

            // Soltou no vazio: oferece criar a página.
            Rectangle {
                id: menuNovo
                z: 100   // na frente dos alertas e das setas (que vêm depois no código)
                objectName: "menuNovaPagina"
                property real px: 0
                property real py: 0
                visible: mapa.chaveNova !== ""
                x: px
                y: py
                width: 190
                height: 186
                radius: 6
                color: estilo.cartao
                border.color: estilo.acento
                Column {
                    anchors.fill: parent
                    Item {
                        width: parent.width
                        height: 31
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            x: 10
                            text: Idioma.tr("Nova página aqui")
                            color: estilo.texto
                        }
                        MouseArea {
                            objectName: "novaPaginaAqui"
                            anchors.fill: parent
                            onClicked: mapa.novaPagina()
                        }
                    }
                    Item {
                        width: parent.width
                        height: 31
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            x: 10
                            text: Idioma.tr("Diálogo aqui")
                            color: estilo.texto
                        }
                        MouseArea {
                            objectName: "dialogoAqui"
                            anchors.fill: parent
                            onClicked: mapa.novoOverlay("Dialog")
                        }
                    }
                    Item {
                        width: parent.width
                        height: 31
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            x: 10
                            text: Idioma.tr("Alerta aqui")
                            color: estilo.texto
                        }
                        MouseArea {
                            objectName: "alertaAqui"
                            anchors.fill: parent
                            onClicked: mapa.novoOverlay("Alert")
                        }
                    }
                    Item {
                        width: parent.width
                        height: 31
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            x: 10
                            text: Idioma.tr("Folha inferior aqui")
                            color: estilo.texto
                        }
                        MouseArea {
                            objectName: "folhaAqui"
                            anchors.fill: parent
                            onClicked: mapa.novoOverlay("BottomEdge")
                        }
                    }
                    Item {
                        width: parent.width
                        height: 31
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            x: 10
                            text: Idioma.tr("Voltar aqui (pop)")
                            color: estilo.texto
                        }
                        MouseArea {
                            objectName: "voltarAqui"
                            anchors.fill: parent
                            onClicked: mapa.voltarAqui()
                        }
                    }
                    Item {
                        width: parent.width
                        height: 31
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            x: 10
                            text: Idioma.tr("Cancelar")
                            color: estilo.textoSecundario
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: mapa.chaveNova = ""
                        }
                    }
                }
            }

            // Soltou a alça num chip: as ações possíveis.
            Rectangle {
                id: menuVar
                z: 100   // na frente dos alertas e das setas (que vêm depois no código)
                objectName: "menuAcoesVariavel"
                property string chave: ""
                property string variavel: ""
                property var acoes: []
                property var botoes: []
                property var chip: null
                property var aoRemover: null
                property var seta: null
                property real px: 0
                property real py: 0
                visible: false
                x: px
                y: py
                width: 210
                height: acoes.length * 31
                radius: 6
                color: estilo.cartao
                border.color: estilo.acento
                Column {
                    anchors.fill: parent
                    Repeater {
                        model: menuVar.acoes
                        delegate: Item {
                            width: parent.width
                            height: 31
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                x: 10
                                text: modelData.texto
                                color: estilo.texto
                            }
                            MouseArea {
                                objectName: "acaoVariavel:" + modelData.acao
                                anchors.fill: parent
                                onClicked: mapa.aplicarAcao(modelData.acao)
                            }
                        }
                    }
                }
            }

            // Criar variável (o + do nó).
            Rectangle {
                id: formVar
                z: 100   // na frente dos alertas e das setas (que vêm depois no código)
                objectName: "formVariavel"
                property real px: 0
                property real py: 0
                visible: mapa.paginaForm !== ""
                x: px
                y: py
                width: 230
                height: 112
                radius: 6
                color: estilo.fundoTrilho   // mais escura que o cartão da página: não some no fundo e o subtítulo lê bem
                border.color: estilo.acento
                border.width: 2
                Rectangle {   // sombra: separa a caixa das páginas atrás
                    z: -1
                    x: 2
                    y: 3
                    width: parent.width
                    height: parent.height
                    radius: 6
                    color: estilo.sombra
                    opacity: 0.5
                }
                Column {
                    anchors.fill: parent
                    anchors.margins: 8
                    spacing: 6
                    Text {
                        text: Idioma.tr("Nova variável")
                        color: estilo.texto
                        font.bold: true
                    }
                    Text {
                        width: parent.width
                        elide: Text.ElideMiddle   // nome de página comprido não sai da caixa
                        text: mapa.paginaForm
                        color: estilo.textoSecundario
                        font.pixelSize: estilo.tamanhoMiudo
                    }
                    Rectangle {
                        width: parent.width
                        height: 24
                        color: estilo.fundo
                        border.color: estilo.bordaCampo
                        TextInput {
                            id: campoNomeVar
                            objectName: "campoNomeVariavel"
                            anchors.fill: parent
                            anchors.margins: 4
                            color: estilo.texto
                            onAccepted: mapa.criarVariavel()
                        }
                    }
                    Row {
                        spacing: 4
                        // Tipo: lista que abre ao clicar (mostra o escolhido).
                        Rectangle {
                            id: seletorTipo
                            objectName: "seletorTipoVariavel"
                            property bool aberto: false
                            width: 148   // cabe "Número com vírgula" (caixa de 230 - 8*2 - 2 botões de 24 - espaços)
                            height: 20
                            radius: 4
                            color: estilo.fundo
                            border.color: aberto ? estilo.acento : estilo.bordaCampo
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                x: 8
                                width: parent.width - 28
                                elide: Text.ElideRight
                                text: mapa.nomeTipo(mapa.tipoForm)
                                color: estilo.texto
                                font.pixelSize: estilo.tamanhoMiudo
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.right: parent.right
                                anchors.rightMargin: 8
                                text: seletorTipo.aberto ? "▴" : "▾"
                                color: estilo.textoSecundario
                                font.pixelSize: estilo.tamanhoMiudo
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: seletorTipo.aberto = !seletorTipo.aberto
                            }
                            Column {
                                visible: seletorTipo.aberto
                                y: parent.height + 2
                                z: 10
                                Repeater {
                                    model: ["bool", "int", "real", "string"]
                                    delegate: Rectangle {
                                        objectName: "tipoVariavel:" + modelData
                                        width: seletorTipo.width
                                        height: 22
                                        color: mapa.tipoForm === modelData ? estilo.selecao : estilo.superficie
                                        border.color: estilo.linha
                                        Text {
                                            anchors.verticalCenter: parent.verticalCenter
                                            x: 8
                                            width: parent.width - 16
                                            elide: Text.ElideRight
                                            text: mapa.nomeTipo(modelData)
                                            color: estilo.texto
                                            font.pixelSize: estilo.tamanhoMiudo
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            onClicked: {
                                                mapa.tipoForm = modelData;
                                                seletorTipo.aberto = false;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        Rectangle {
                            objectName: "criarVariavel"
                            width: 24
                            height: 20
                            radius: 4
                            color: estilo.acento
                            Text {
                                anchors.centerIn: parent
                                text: "✓"
                                color: estilo.textoForte
                                font.bold: true
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: mapa.criarVariavel()
                            }
                        }
                        Rectangle {
                            width: 24
                            height: 20
                            radius: 4
                            color: estilo.cartao
                            border.color: estilo.linha
                            Text {
                                anchors.centerIn: parent
                                text: "×"
                                color: estilo.textoSecundario
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: mapa.paginaForm = ""
                            }
                        }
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
