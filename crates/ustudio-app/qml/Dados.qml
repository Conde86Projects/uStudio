import QtQuick 2.15

// Seção "Dados" do painel Propriedades: liga a peça selecionada a dados.
// Numa ListView, os itens vêm de um arquivo de `assets/` (.json ou .xml);
// num campo, caixa, interruptor ou controle deslizante, o valor fica
// guardado no celular e volta quando o app reabre.
Secao {
    id: dados
    titulo: "Dados"
    property var ponte: null
    // Peça selecionada: chave, tipo (`ListView`, `TextField`…) e id.
    property string chave: ""
    property string tipo: ""
    property string idObj: ""
    signal aviso(string texto)
    // Depois de ligar a lista, a chave da peça muda (o modelo entra antes).
    signal selecionar(string chave)

    Estilo {
        id: estilo
    }

    readonly property bool ehLista: tipo === "ListView"
    // Propriedade lembrada, o tipo dela no banco, o padrão e como dizer.
    function lembravelDe(t) {
        return ({
            "TextField": ["text", "texto", "", "o texto"],
            "TextArea": ["text", "texto", "", "o texto"],
            "CheckBox": ["checked", "bool", "false", "se está marcado"],
            "Switch": ["checked", "bool", "false", "se está ligado"],
            "Slider": ["value", "numero", "0", "o valor"]
        })[t] || null;
    }
    readonly property var lembravel: lembravelDe(tipo)
    visible: ehLista || lembravel !== null

    // Arquivos de dados do projeto (`nome|caminho|formato|…`, um por linha).
    property var arquivos: []
    function lerArquivos() {
        if (!ponte || tipo !== "ListView") {
            arquivos = [];
            return;
        }
        var r = String(ponte.dados());
        arquivos = r.indexOf("erro") === 0 ? [] : r.split("\n").filter(function (l) { return l !== ""; })
            .map(function (l) { return l.split("|")[0]; });
    }
    // Lê `tipo` e `idObj` direto: num handler, a propriedade calculada a
    // partir deles ainda pode estar com o valor antigo.
    function atualizar() {
        lerArquivos();
        nomeChave.text = sugestao();
    }
    onChaveChanged: atualizar()
    onTipoChanged: atualizar()
    onIdObjChanged: atualizar()

    function ligarLista(arquivo) {
        var r = String(ponte.vincular_modelo(chave, arquivo));
        if (r.indexOf("ok|") !== 0) {
            aviso(r);
            return false;
        }
        aviso("Lista ligada a " + arquivo + ": um item por registro.");
        selecionar(r.split("|")[1]);
        return true;
    }

    // `emailField_text`: nome sugerido para a chave guardada.
    function sugestao() {
        var l = lembravelDe(tipo);
        return l ? (idObj !== "" ? idObj : tipo.toLowerCase()) + "_" + l[0] : "";
    }

    function lembrar(nome) {
        var lembravel = lembravelDe(tipo);
        if (!lembravel) return false;
        var r = String(ponte.vincular_chave(chave, nome));
        if (r.indexOf("ok|") !== 0) {
            aviso(r);
            return false;
        }
        var p = String(ponte.vincular_persistencia(chave, nome, lembravel[0], lembravel[1]));
        // A propriedade precisa estar escrita: grava o padrão e tenta de novo.
        if (p.indexOf("ausente") >= 0) {
            var d = String(ponte.definir(chave, lembravel[0], lembravel[2]));
            if (d.indexOf("ok|") !== 0) {
                aviso(d);
                return false;
            }
            p = String(ponte.vincular_persistencia(chave, nome, lembravel[0], lembravel[1]));
        }
        if (p.indexOf("ok|") !== 0) {
            aviso(p);
            return false;
        }
        aviso("O app guarda " + lembravel[3] + " em \"" + nome + "\" e restaura ao abrir.");
        return true;
    }

    Column {
        width: dados.width - 16
        x: 8
        spacing: 6
        bottomPadding: 8

        // ── ListView: de onde vêm os itens ───────────────────────────
        Text {
            visible: dados.ehLista
            text: "Itens da lista vêm de"
            color: estilo.textoSecundario
            font.pixelSize: estilo.tamanhoMiudo
        }
        Seletor {
            objectName: "dadosArquivo"
            visible: dados.ehLista && dados.arquivos.length > 0
            width: parent.width
            valor: ""
            vazio: "escolha um arquivo"
            opcoes: dados.arquivos.map(function (a) { return { valor: a, nome: a, amostra: "" }; })
            onEscolhido: dados.ligarLista(valor)
        }
        Text {
            visible: dados.ehLista && dados.arquivos.length === 0
            width: parent.width
            text: "Ponha um arquivo .json ou .xml na pasta assets do projeto para listar aqui."
            color: estilo.textoApagado
            font.pixelSize: estilo.tamanhoMiudo
            wrapMode: Text.WordWrap
        }

        // ── Lembrar o valor ao reabrir o app ─────────────────────────
        Text {
            visible: dados.lembravel !== null
            width: parent.width
            text: "Lembrar " + (dados.lembravel ? dados.lembravel[3] : "") + " ao reabrir o app"
            color: estilo.textoSecundario
            font.pixelSize: estilo.tamanhoMiudo
            wrapMode: Text.WordWrap
        }
        Row {
            visible: dados.lembravel !== null
            width: parent.width
            spacing: 6
            CampoTexto {
                id: nomeChave
                objectName: "dadosChave"
                width: parent.width - botaoLembrar.width - 6
                exemplo: "nome da chave"
                onAccepted: dados.lembrar(text)
            }
            BotaoPlano {
                id: botaoLembrar
                objectName: "dadosLembrar"
                text: "Lembrar"
                height: nomeChave.height
                onClicked: dados.lembrar(nomeChave.text)
            }
        }
    }
}
