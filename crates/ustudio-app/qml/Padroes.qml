import QtQuick 2.15

// Verificador de padrões (T40): avisos da página aberta. Clicar na
// mensagem seleciona o objeto; Corrigir aplica edição desfazível;
// Por quê? mostra a seção do padrão; Ignorar grava em designer.json.
Column {
    id: padroes
    spacing: 4

    property var ponte: null
    property var camada: null
    property int giro: 0


    Text {
        text: "Padrões"
        font.bold: true
        color: "white"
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
        color: "white"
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
                    spacing: 2
                    Text {
                        width: parent.width
                        text: modelData.mensagem
                        wrapMode: Text.WordWrap
                        color: "white"
                        MouseArea {
                            anchors.fill: parent
                            onClicked: {
                                print("PADRÕES: ver " + modelData.chave);
                                if (camada) camada.selecionar(modelData.chave);
                            }
                        }
                    }
                    Row {
                        width: parent.width
                        spacing: 8
                        Text {
                            visible: modelData.fix === "1"
                            text: "Corrigir"
                            color: "white"
                            font.bold: true
                            MouseArea {
                                anchors.fill: parent
                                onClicked: padroes.corrigir(modelData.chave, modelData.regra)
                            }
                        }
                        Text {
                            text: "Por quê?"
                            color: "white"
                            opacity: 0.7
                            MouseArea {
                                anchors.fill: parent
                                onClicked: { if (camada) camada.mensagem = modelData.mais; }
                            }
                        }
                        Text {
                            text: "Ignorar aqui"
                            color: "white"
                            opacity: 0.7
                            MouseArea {
                                anchors.fill: parent
                                onClicked: padroes.ignorar(modelData.chave, modelData.regra)
                            }
                        }
                    }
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
