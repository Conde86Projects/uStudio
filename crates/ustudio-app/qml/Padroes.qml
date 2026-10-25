import QtQuick 2.15
import Lomiri.Components 1.3

// Verificador de padrões (T40): avisos da página aberta. "Ver no
// canvas" seleciona o objeto; Corrigir aplica edição desfazível;
// Por quê? mostra a seção do padrão; Ignorar grava em designer.json.
Column {
    id: padroes
    spacing: 4

    // Dentro de uma Secao o cabeçalho dela faz as vezes do título.
    property bool comTitulo: true
    property var ponte: null
    property var camada: null
    property int giro: 0

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }


    Text {
        visible: comTitulo
        text: "Padrões"
        font.bold: true
        color: estilo.texto
    }

    function avisos(v) {
        if (!ponte) return [];
        var linhas = ponte.padroes().split("\n");
        var saida = [];
        for (var i = 0; i < linhas.length; i++) {
            if (linhas[i] === "" || linhas[i].indexOf("erro: ") === 0) continue;
            var p = linhas[i].split("|");
            if (p.length < 5) continue;
            saida.push({ chave: p[0], regra: p[1],
                         mensagem: p.slice(2, p.length - 2).join("|"),
                         fix: p[p.length - 2], mais: p[p.length - 1] });
        }
        return saida;
    }

    function erro(v) {
        if (!ponte) return "";
        var linhas = ponte.padroes().split("\n");
        for (var i = 0; i < linhas.length; i++) {
            if (linhas[i].indexOf("erro: ") === 0) return linhas[i];
        }
        return "";
    }

    Text {
        width: parent.width
        visible: padroes.erro(0) !== ""
        text: padroes.erro(0)
        wrapMode: Text.WordWrap
        color: "red"
    }

    Text {
        width: parent.width
        visible: padroes.erro(0) === "" && padroes.avisos(chaveAtual()).length === 0
        text: "Sem avisos nesta página."
        wrapMode: Text.WordWrap
        color: estilo.texto
        opacity: 0.7
    }

    Flickable {
        width: parent.width
        height: 140
        clip: true
        contentHeight: listaPadroes.height
        flickableDirection: Flickable.VerticalFlick
        Column {
            id: listaPadroes
            width: parent.width
            spacing: 6
            Repeater {
                model: padroes.avisos(chaveAtual())
                delegate: Column {
                    width: padroes.width
                    spacing: 4
                    Text {
                        width: parent.width
                        text: modelData.mensagem
                        wrapMode: Text.WordWrap
                        color: estilo.texto
                    }
                    BotaoPlano {
                        width: parent.width
                        height: 26
                        text: "Ver no canvas"
                        onClicked: {
                            print("PADRÕES: ver " + modelData.chave);
                            if (camada) camada.selecionar(modelData.chave);
                        }
                    }
                    BotaoPlano {
                        width: parent.width
                        height: 26
                        visible: modelData.fix === "1"
                        text: "Corrigir"
                        font.bold: true
                        onClicked: padroes.corrigir(modelData.chave, modelData.regra)
                    }
                    BotaoPlano {
                        width: parent.width
                        height: 26
                        text: "Por quê?"
                        opacity: 0.7
                        onClicked: { if (camada) camada.mensagem = modelData.mais; }
                    }
                    BotaoPlano {
                        width: parent.width
                        height: 26
                        text: "Ignorar aqui"
                        opacity: 0.7
                        onClicked: padroes.ignorar(modelData.chave, modelData.regra)
                    }
                }
            }
        }
    }

    Text {
        width: parent.width
        text: "Loja"
        font.bold: true
        color: estilo.texto
    }

    // Avisos da loja (M8.5): `arquivo:linha` aponta o ponto exato, como
    // os avisos da página. Sem correção automática: o conserto é no
    // manifesto, no apparmor ou no ícone, arquivo por arquivo.
    function avisosLoja() {
        if (!ponte || !ponte.loja) return [];
        var linhas = ponte.loja().split("\n");
        var saida = [];
        for (var i = 0; i < linhas.length; i++) {
            if (linhas[i] === "" || linhas[i].indexOf("erro: ") === 0) continue;
            var p = linhas[i].split("|");
            if (p.length < 3) continue;
            saida.push({ onde: p[0], regra: p[1],
                         mensagem: p.slice(2, p.length - 1).join("|"),
                         mais: p[p.length - 1] });
        }
        return saida;
    }

    Text {
        width: parent.width
        visible: padroes.avisosLoja().length === 0
        text: "Sem avisos da loja."
        wrapMode: Text.WordWrap
        color: estilo.texto
        opacity: 0.7
    }

    Column {
        width: parent.width
        spacing: 6
        Repeater {
            model: padroes.avisosLoja()
            delegate: Column {
                width: padroes.width
                spacing: 4
                Text {
                    width: parent.width
                    text: modelData.onde + " — " + modelData.mensagem
                    wrapMode: Text.WordWrap
                    color: estilo.texto
                }
                BotaoPlano {
                    width: parent.width
                    height: 26
                    text: "Por quê?"
                    opacity: 0.7
                    onClicked: { if (camada) camada.mensagem = modelData.mais; }
                }
            }
        }
    }

    // Versão + giro: recarrega a cada edição e a cada ignorar.
    function chaveAtual() {
        var v = ponte ? ponte.versao : 0;
        return v + padroes.giro;
    }

    function corrigir(chave, regra) {
        if (!ponte) return;
        var r = ponte.corrigir_padrao(chave, regra);
        print("PADRÕES: corrigir " + r);
        if (r.indexOf("ok|") !== 0 && camada) camada.mensagem = r;
    }

    function ignorar(chave, regra) {
        if (!ponte) return;
        var r = ponte.ignorar_padrao(chave, regra);
        print("PADRÕES: ignorar " + r);
        if (r === "ok") giro++;
        else if (camada) camada.mensagem = r;
    }
}
