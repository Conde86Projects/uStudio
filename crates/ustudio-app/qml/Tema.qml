import QtQuick 2.15
import Lomiri.Components 1.3

// Cores do projeto (T3.7, T39): as cores do `qml/Theme.qml` (cria, renomeia
// com os usos, "usos" abre a busca filtrada). A base (Ambiance/SuruDark)
// fica no menu de tema ao lado do aparelho, na barra do canvas.
Column {
    id: tema
    // Tema Global: a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    spacing: 8

    // Mantido por compatibilidade (o título vem do diálogo).
    property bool comTitulo: true
    property var ponte: null
    property var busca: null
    property string erro: ""
    // "Onde usa" abriu a busca (quem mostra o painel se fecha para ela).
    signal buscou()

    Text {
        width: parent.width
        visible: tema.cores(ponte ? ponte.versao : 0).length === 0
        text: "Sem cores próprias ainda. Crie a primeira: ela vai para qml/Theme.qml e aparece na lista de cores do painel."
        wrapMode: Text.WordWrap
        color: estilo.textoSecundario
    }

    Repeater {
        model: tema.cores(ponte ? ponte.versao : 0)
        delegate: Row {
            width: tema.width
            spacing: 8
            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: 24
                height: 24
                radius: estilo.raioPequeno
                color: tema.amostra(modelData.valor)
                border.color: estilo.linha
            }
            CampoTexto {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 24 - 90 - 110 - 24
                text: modelData.nome
                onAccepted: tema.renomear(modelData.nome, text)
            }
            CampoTexto {
                anchors.verticalCenter: parent.verticalCenter
                width: 110
                text: tema.nucleo(modelData.valor)
                onAccepted: tema.definirValor(modelData.nome, text)
            }
            BotaoPlano {
                anchors.verticalCenter: parent.verticalCenter
                width: 90
                text: "Onde usa"
                corTexto: estilo.textoSecundario
                onClicked: {
                    if (busca) {
                        tema.buscou();
                        busca.buscarPor("Theme." + modelData.nome);
                    }
                }
            }
        }
    }

    Rectangle {
        width: parent.width
        height: 1
        color: estilo.linha
    }

    Text {
        text: "Nova cor"
        color: estilo.textoSecundario
    }
    Row {
        width: parent.width
        spacing: 8
        CampoTexto {
            id: novoNome
            width: (parent.width - 110 - 16) * 0.55
            exemplo: "destaque"
        }
        CampoTexto {
            id: novoHex
            width: (parent.width - 110 - 16) * 0.45
            exemplo: "#rrggbb"
            onAccepted: tema.criar()
        }
        BotaoPlano {
            width: 110
            text: "+ Criar cor"
            corTexto: estilo.elo
            onClicked: tema.criar()
        }
    }

    Rectangle {
        width: parent.width
        height: 1
        color: estilo.linha
    }

    // Paleta: vários valores de uma vez (cores e raios) com um nome.
    Text {
        text: "Nova paleta"
        color: estilo.textoSecundario
    }
    Text {
        width: parent.width
        text: "Um conjunto de valores com nome, gravado de uma vez no Theme.qml. Escreva nome=valor separados por ponto e vírgula."
        color: estilo.textoApagado
        font.pixelSize: estilo.tamanhoMiudo
        wrapMode: Text.WordWrap
    }
    CampoTexto {
        id: novaPaleta
        width: parent.width * 0.5
        exemplo: "nome da paleta (outono)"
    }
    Row {
        width: parent.width
        spacing: 8
        CampoTexto {
            id: novoEsquema
            width: parent.width - 120 - 8
            exemplo: "primaria=#rrggbb; raioPequeno=4"
            onAccepted: tema.criarPaleta()
        }
        BotaoPlano {
            width: 120
            text: "+ Criar paleta"
            corTexto: estilo.elo
            onClicked: tema.criarPaleta()
        }
    }

    Text {
        width: parent.width
        visible: erro !== ""
        text: erro
        wrapMode: Text.WordWrap
        color: estilo.estadoCritico
    }

    function cores(v) {
        if (!ponte) return [];
        var linhas = ponte.tema_cores().split("\n");
        var saida = [];
        for (var i = 0; i < linhas.length; i++) {
            if (linhas[i] === "" || linhas[i].indexOf("erro: ") === 0) continue;
            var p = linhas[i].split("|");
            if (p.length < 2) continue;
            saida.push({ nome: p[0], valor: p.slice(1).join("|") });
        }
        return saida;
    }

    function amostra(valor) {
        if (valor.length >= 2 && valor[0] === '"' && valor[valor.length - 1] === '"') {
            var dentro = valor.slice(1, -1);
            if (dentro[0] === "#") return dentro;
        }
        return estilo.textoApagado;
    }

    function criar() {
        if (!ponte || novoNome.text === "" || novoHex.text === "") {
            erro = "Dê um nome e um #RRGGBB.";
            return;
        }
        var r = ponte.tema_criar(novoNome.text, novoHex.text);
        print("TEMA: criar " + r);
        if (r.indexOf("ok|") !== 0) {
            erro = r;
            return;
        }
        erro = "";
        novoNome.text = "";
        novoHex.text = "";
    }

    function renomear(antigo, novo) {
        if (!ponte || novo === "" || novo === antigo) return;
        var r = ponte.tema_renomear(antigo, novo);
        print("TEMA: renomear " + r);
        erro = (r.indexOf("ok|") === 0) ? "" : r;
    }

    function nucleo(valor) {
        if (valor.length >= 2 && valor[0] === '"' && valor[valor.length - 1] === '"')
            return valor.slice(1, -1);
        return valor;
    }

    function definirValor(nome, valor) {
        if (!ponte || valor === "") return;
        var r = ponte.tema_paleta_definir(nome, valor);
        print("TEMA: definir " + r);
        erro = (r.indexOf("ok|") === 0) ? "" : r;
    }

    function criarPaleta() {
        if (!ponte || novaPaleta.text === "" || novoEsquema.text === "") {
            erro = "Dê um nome e um esquema nome=valor.";
            return;
        }
        var r = ponte.tema_paleta_aplicar(novaPaleta.text, novoEsquema.text);
        print("TEMA: paleta " + r);
        if (r.indexOf("ok|") !== 0) {
            erro = r;
            return;
        }
        erro = "";
        novaPaleta.text = "";
        novoEsquema.text = "";
    }
}
