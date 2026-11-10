import QtQuick 2.15
import com.ustudio.app 1.0

// Seção "Estados" do painel Propriedades: cria um estado da peça (um nome
// e uma propriedade com outro valor, como "aberto: altura 40 gu") e anima a
// troca. Quem troca o estado é a Função (Funções › Ações: Estado).
Secao {
    id: estados
    titulo: Idioma.tr("Estados")
    property var ponte: null
    property string chave: ""
    property string idObj: ""
    property bool visual: true
    signal aviso(string texto)
    signal selecionar(string chave)

    Estilo {
        id: estilo
    }

    visible: visual
    // Propriedades que um estado pode mudar em qualquer peça, e se animam.
    readonly property var props: [
        { valor: "opacity", nome: "Opacidade", anima: true },
        { valor: "visible", nome: "Visível (true/false)", anima: false },
        { valor: "enabled", nome: "Ativo (true/false)", anima: false },
        { valor: "scale", nome: "Escala", anima: true },
        { valor: "rotation", nome: "Rotação", anima: true },
        { valor: "x", nome: "Posição X", anima: true },
        { valor: "y", nome: "Posição Y", anima: true },
        { valor: "width", nome: "Largura", anima: true },
        { valor: "height", nome: "Altura", anima: true }
    ]
    // Durações do Lomiri (o app não tem o `estilo` da ferramenta).
    readonly property var duracoes: [
        { valor: "LomiriAnimation.FastDuration", nome: "Rápida" },
        { valor: "LomiriAnimation.BriskDuration", nome: "Média" },
        { valor: "LomiriAnimation.SlowDuration", nome: "Lenta" }
    ]
    property string prop: "opacity"
    property string duracao: "LomiriAnimation.BriskDuration"
    readonly property bool animavel: props.filter(function (p) { return p.valor === prop; })
        .map(function (p) { return p.anima; })[0] === true

    function criar(nome, valor) {
        if (idObj === "") {
            aviso(Idioma.tr("Dê um id à peça para criar estados."));
            return false;
        }
        if (nome === "" || valor === "") {
            aviso(Idioma.tr("Preencha o nome do estado e o valor."));
            return false;
        }
        var r = String(ponte.vincular_estado(chave, nome, idObj, prop + "=" + valor));
        if (r.indexOf("ok|") !== 0) {
            aviso(r);
            return false;
        }
        aviso(Idioma.tr("Estado \"%1\" criado. Troque para ele numa Função (Ações: Estado).").arg(nome));
        selecionar(r.split("|")[1]);
        return true;
    }

    function animar() {
        var r = String(ponte.vincular_transicao(chave, "*", "*",
            ["tipo=NumberAnimation", "propriedades=" + prop, "duracao=" + duracao,
             "curva=LomiriAnimation.StandardEasing"].join("\u001e")));
        if (r.indexOf("ok|") !== 0) {
            aviso(r);
            return false;
        }
        aviso(Idioma.tr("A troca de estado agora anima %1.").arg(prop));
        selecionar(r.split("|")[1]);
        return true;
    }

    Column {
        width: estados.width - 16
        x: 8
        spacing: 6
        bottomPadding: 8

        Text {
            visible: estados.idObj === ""
            width: parent.width
            text: Idioma.tr("Dê um id à peça para criar estados.")
            color: estilo.textoApagado
            font.pixelSize: estilo.tamanhoMiudo
            wrapMode: Text.WordWrap
        }
        Column {
            visible: estados.idObj !== ""
            width: parent.width
            spacing: 6
            CampoTexto {
                id: nomeEstado
                objectName: "estadoNome"
                width: parent.width
                exemplo: Idioma.tr("nome do estado (ex.: aberto)")
            }
            Row {
                width: parent.width
                spacing: 6
                Seletor {
                    objectName: "estadoProp"
                    width: (parent.width - 6) / 2
                    valor: estados.prop
                    opcoes: estados.props.map(function (p) { return { valor: p.valor, nome: p.nome, amostra: "" }; })
                    nomear: function (v) {
                        var p = estados.props.filter(function (x) { return x.valor === v; })[0];
                        return p ? p.nome : v;
                    }
                    onEscolhido: estados.prop = valor
                }
                CampoTexto {
                    id: valorEstado
                    objectName: "estadoValor"
                    width: (parent.width - 6) / 2
                    exemplo: Idioma.tr("valor")
                }
            }
            BotaoPlano {
                objectName: "estadoCriar"
                text: Idioma.tr("Criar estado")
                onClicked: estados.criar(nomeEstado.text, valorEstado.text)
            }
            Text {
                text: Idioma.tr("Animar a troca")
                color: estilo.textoSecundario
                font.pixelSize: estilo.tamanhoMiudo
            }
            Row {
                width: parent.width
                spacing: 6
                Seletor {
                    objectName: "estadoDuracao"
                    width: parent.width - botaoAnimar.width - 6
                    valor: estados.duracao
                    opcoes: estados.duracoes.map(function (d) { return { valor: d.valor, nome: d.nome, amostra: "" }; })
                    nomear: function (v) {
                        var d = estados.duracoes.filter(function (x) { return x.valor === v; })[0];
                        return d ? d.nome : v;
                    }
                    onEscolhido: estados.duracao = valor
                }
                BotaoPlano {
                    id: botaoAnimar
                    objectName: "estadoAnimar"
                    text: Idioma.tr("Animar")
                    enabled: estados.animavel
                    onClicked: estados.animar()
                }
            }
            Text {
                visible: !estados.animavel
                width: parent.width
                text: Idioma.tr("Visível e Ativo trocam na hora, sem animação.")
                color: estilo.textoApagado
                font.pixelSize: estilo.tamanhoMiudo
                wrapMode: Text.WordWrap
            }
        }
    }
}
