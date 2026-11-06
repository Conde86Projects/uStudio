import QtQuick 2.15
import Lomiri.Components 1.3

// Painel de funções (T33): lista os sinais do tipo (catálogo) e cria o handler
// vazio no arquivo via `SetHandler` — o código o usuário escreve depois
// (editor de código chega no M3). Repetir é ok sem gravar (idempotente).
Column {
    id: funcoes
    // Tema Global: a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    spacing: 4

    // Dentro de uma Secao o cabeçalho dela faz as vezes do título.
    property bool comTitulo: true
    // Com a barra de cima tendo Desfazer, o botão daqui some.
    property bool comDesfazer: true
    property var ponte: null
    property var camada: null
    // Painel Propriedades: o Desfazer grava o que estiver digitado antes.
    property var propriedades: null

    Text {
        visible: comTitulo
        text: "Funções"
        font.bold: true
        color: estilo.textoForte
    }

    BotaoPlano {
        visible: comDesfazer
        width: funcoes.width
        height: 30
        color: estilo.linha
        text: "Desfazer"
        onClicked: funcoes.desfazer()
    }

    // Desfaz a última edição (o botão daqui e o da barra de cima).
    function desfazer() {
        // O que está digitado e não gravou entra antes de desfazer.
        if (propriedades) propriedades.gravarPendentes();
        var r = ponte.desfazer();
        print("DESFAZER: " + r);
        if (r.indexOf("ok|") !== 0) {
            camada.mensagem = r;
            return;
        }
        // Reseleciona após recarregar (o objeto pode ter sumido).
        camada.pendente = camada.chaveSel;
        camada.mensagem = "Desfeito em " + r.split("|")[1] + ".";
    }

    // Refaz a última edição desfeita (o Botão da barra de cima).
    function refazer() {
        // O que está digitado e não gravou entra antes de refazer.
        if (propriedades) propriedades.gravarPendentes();
        var r = ponte.refazer();
        print("REFAZER: " + r);
        if (r.indexOf("ok|") !== 0) {
            camada.mensagem = r;
            return;
        }
        // Reseleciona após recarregar (o objeto pode ter sumido).
        camada.pendente = camada.chaveSel;
        camada.mensagem = "Refeito em " + r.split("|")[1] + ".";
    }

    Text {
        width: funcoes.width
        visible: !camada || camada.chaveSel === ""
        text: "Selecione um objeto no canvas ou na árvore."
        wrapMode: Text.WordWrap
        color: estilo.textoForte
        opacity: 0.7
    }

    function linhas() {
        if (!ponte || !camada || camada.chaveSel === "") return [];
        var bruto = ponte.sinais(camada.chaveSel).split("\n");
        var saida = [];
        for (var i = 0; i < bruto.length; i++) {
            if (bruto[i] === "" || bruto[i].indexOf("erro: ") === 0) continue;
            saida.push(bruto[i]);
        }
        return saida;
    }

    Text {
        width: funcoes.width
        visible: camada && camada.chaveSel !== "" && funcoes.linhas().length === 0
        text: "Este tipo não tem sinais no catálogo."
        wrapMode: Text.WordWrap
        color: estilo.textoForte
        opacity: 0.7
    }

    Repeater {
        model: funcoes.linhas()
        delegate: BotaoPlano {
            width: funcoes.width
            height: 30
            color: estilo.linha
            text: "Ao " + modelData + "…"
            onClicked: {
                var r = ponte.adicionar_funcao(camada.chaveSel, modelData);
                print("FUNÇÃO: " + r);
                if (r.indexOf("ok|") !== 0) {
                    camada.mensagem = r;
                    return;
                }
                camada.pendente = r.split("|")[1];
                camada.mensagem = "Função " + modelData + " criada (complete o código).";
            }
        }
    }

    Text {
        visible: funcoes.temSinal()
        text: "Navegar"
        font.bold: true
        color: estilo.textoForte
    }

    // Destinos: páginas do projeto + voltar (usa o primeiro sinal).
    Repeater {
        model: funcoes.destinos()
        delegate: BotaoPlano {
            width: funcoes.width
            height: 30
            color: estilo.linha
            text: modelData === "voltar" ? "↩ Voltar" : "→ " + modelData
            onClicked: {
                var r = ponte.adicionar_navegar(camada.chaveSel, funcoes.linhas()[0], modelData);
                print("NAVEGAR: " + r);
                if (r.indexOf("ok|") !== 0) {
                    camada.mensagem = r;
                    return;
                }
                camada.pendente = r.split("|")[1];
                camada.mensagem = modelData === "voltar"
                    ? "Volta criada no " + funcoes.linhas()[0] + "."
                    : "Navega para " + modelData + ".";
            }
        }
    }

    // ── Outras ações (T3.5), no mesmo sinal do Navegar ────────────────
    Text {
        visible: funcoes.temSinal()
        text: "Ações"
        font.bold: true
        color: estilo.textoForte
    }

    // Diálogos e balões da página com id (o `open()` precisa do id).
    function dialogos() {
        if (!funcoes.temSinal() || !ponte) return [];
        var v = ponte.versao;   // relê a cada gravação
        return ponte.arvore().split("\n").map(function (l) { return l.split("|").slice(2).join("|"); })
            .filter(function (t) { return /^\w+ · (Dialog|Popover)$/.test(t); })
            .map(function (t) { return t.split(" · ")[0]; });
    }
    Repeater {
        model: funcoes.dialogos()
        delegate: BotaoPlano {
            width: funcoes.width
            height: 30
            color: estilo.linha
            text: "▢ Abrir " + modelData
            onClicked: funcoes.resultado(ponte.dialogo_acao(camada.chaveSel, funcoes.linhas()[0], modelData, "open"),
                                         "Abre " + modelData + ".")
        }
    }

    // URL, estado ou JavaScript: escolhe o tipo, escreve e Enter (ou +).
    property string tipoAcao: "url"
    readonly property var tiposAcao: [
        { q: "url", nome: "URL", exemplo: "https://…", feito: "Abre o endereço." },
        { q: "estado", nome: "Estado", exemplo: "nome do estado", feito: "Troca o estado da página." },
        { q: "js", nome: "JavaScript", exemplo: "console.log(\"oi\")", feito: "Código acrescentado." }
    ]
    function tipoDe(q) { return tiposAcao.filter(function (t) { return t.q === q; })[0]; }
    Row {
        visible: funcoes.temSinal()
        spacing: 4
        Repeater {
            model: funcoes.tiposAcao
            delegate: BotaoPlano {
                objectName: "tipoAcao:" + modelData.q
                height: 26
                text: modelData.nome
                font.bold: funcoes.tipoAcao === modelData.q
                corTexto: funcoes.tipoAcao === modelData.q ? estilo.acento : estilo.textoSecundario
                onClicked: funcoes.tipoAcao = modelData.q
            }
        }
    }
    Row {
        visible: funcoes.temSinal()
        spacing: 4
        CampoTexto {
            id: valorAcao
            objectName: "valorAcao"
            width: funcoes.width - 34
            exemplo: funcoes.tipoDe(funcoes.tipoAcao).exemplo
            onAccepted: funcoes.adicionarAcao()
        }
        BotaoPlano {
            width: 30
            height: 26
            text: "+"
            onClicked: funcoes.adicionarAcao()
        }
    }
    function adicionarAcao() {
        if (valorAcao.text.trim() === "") return;
        if (resultado(ponte.acao(camada.chaveSel, linhas()[0], tipoAcao, valorAcao.text),
                      tipoDe(tipoAcao).feito))
            valorAcao.text = "";
    }
    // Mensagem e reseleção depois de gravar; devolve se deu certo.
    function resultado(r, feito) {
        print("AÇÃO: " + r);
        if (r.indexOf("ok|") !== 0) {
            camada.mensagem = r;
            return false;
        }
        camada.pendente = r.split("|")[1];
        camada.mensagem = feito;
        return true;
    }

    function temSinal() {
        return camada && camada.chaveSel !== "" && funcoes.linhas().length > 0;
    }

    function destinos() {
        if (!funcoes.temSinal() || !ponte) return [];
        var pags = ponte.paginas.split("\n").filter(function(nome) { return nome !== ""; });
        pags.push("voltar");
        return pags;
    }
}
