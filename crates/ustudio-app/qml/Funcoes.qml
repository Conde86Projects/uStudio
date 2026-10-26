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
