import QtQuick 2.15
import QtQuick.Controls 2.15 as QQC
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Assistente "Preparar dispositivo": a lista de etapas (conferir o computador,
// baixar a imagem, autorizar o acesso, criar e ligar a VM, conferir a
// instalação de apps), cada uma com situação, barra de progresso, o motivo
// quando falha e a correção que se aplica. Embaixo, o "terminal minimizado":
// uma linha com a última mensagem que abre para o log inteiro, com copiar.
// O trabalho roda no núcleo (o mesmo da CLI `ustudio device setup`); aqui só
// se pergunta o estado a cada 400 ms.
Dialogo {
    id: preparo
    objectName: "preparo"
    titulo: Idioma.tr("Preparar dispositivo")
    largura: 640

    property var ponte
    property var camada
    // Pedido: o que se vai preparar (vem da tela de Dispositivos).
    property string nome: "emulador"
    property string perfil: "fp5"
    property string canal: "noble"
    property string ram: ""
    property string cpus: ""
    // Resultado lido do núcleo.
    property var etapas: []
    property var log: []
    property string fim: ""
    property bool rodando: false
    property string erro: ""
    property bool terminalAberto: false
    signal terminou()

    Estilo {
        id: estilo
    }

    onPedeFechar: { if (!rodando) visible = false; }

    function abrir() {
        etapas = [];
        log = [];
        fim = "";
        erro = "";
        terminalAberto = false;
        visible = true;
    }

    function comecar() {
        erro = "";
        var r = ponte.preparar_iniciar(nome, perfil, canal, ram, cpus, "software");
        if (r !== "ok") {
            erro = Idioma.msg(r);
            return;
        }
        rodando = true;
        ler();
        sondagem.restart();
    }

    // Lê `etapa|id|titulo|situacao|progresso|detalhe|correcao`, `log|…` e `fim|…`.
    function ler() {
        var bruto = ponte.preparar_estado();
        if (bruto === "") return;
        var es = [];
        var lg = [];
        var f = "";
        var linhas = bruto.split("\n");
        for (var i = 0; i < linhas.length; i++) {
            var p = linhas[i].split("|");
            if (p[0] === "etapa") {
                es.push({ id: p[1], titulo: p[2], situacao: p[3], progresso: p[4] === "" ? -1 : parseInt(p[4], 10), detalhe: p[5], correcao: p[6] });
            } else if (p[0] === "log") {
                lg.push(linhas[i].slice(4));
            } else if (p[0] === "fim") {
                f = p[1];
            }
        }
        etapas = es;
        log = lg;
        if (f !== "") {
            fim = f;
            rodando = false;
            sondagem.stop();
            terminou();
        }
    }

    function marca(situacao) {
        return situacao === "ok" ? "✔" : (situacao === "erro" ? "✖" : (situacao === "rodando" ? "…" : "·"));
    }

    function corDe(situacao) {
        return situacao === "ok" ? estilo.estadoOk : (situacao === "erro" ? estilo.estadoCritico : (situacao === "rodando" ? estilo.acento : estilo.textoApagado));
    }

    function ultimaLinha() {
        return log.length > 0 ? log[log.length - 1] : "";
    }

    function copiar(texto) {
        copiador.text = texto;
        copiador.selectAll();
        copiador.copy();
        if (camada) camada.mensagem = Idioma.tr("Copiado.");
    }

    Timer {
        id: sondagem
        interval: 400
        repeat: true
        onTriggered: preparo.ler()
    }

    // Só serve para copiar para a área de transferência.
    TextEdit {
        id: copiador
        visible: false
    }

    Text {
        width: parent.width
        text: Idioma.tr("Faz tudo o que o emulador precisa, passo a passo: confere o computador, baixa a imagem (3,4 GB), autoriza o acesso, cria e liga a VM. Se algo falhar, mostra o que fazer.")
        color: estilo.textoSecundario
        wrapMode: Text.Wrap
    }

    Repeater {
        model: preparo.etapas
        delegate: Column {
            width: parent.width
            spacing: 3
            Row {
                spacing: 8
                Text {
                    width: 18
                    text: preparo.marca(modelData.situacao)
                    color: preparo.corDe(modelData.situacao)
                    font.bold: true
                }
                Text {
                    objectName: "etapa:" + modelData.id
                    text: Idioma.tr(modelData.titulo)
                    color: modelData.situacao === "pendente" ? estilo.textoApagado : estilo.texto
                    font.bold: modelData.situacao === "rodando"
                }
            }
            Text {
                visible: modelData.detalhe !== ""
                x: 26
                width: parent.width - 26
                text: Idioma.msg(modelData.detalhe)
                color: modelData.situacao === "erro" ? estilo.estadoCritico : estilo.textoSecundario
                wrapMode: Text.Wrap
                font.pointSize: estilo.tamanhoMiudo
            }
            // Barra com as cores do uStudio (a do Qt sai com o preenchimento apagado).
            Rectangle {
                objectName: "barra:" + modelData.id
                property int value: Math.max(modelData.progresso, 0)
                visible: modelData.progresso >= 0 && modelData.situacao === "rodando"
                x: 26
                width: parent.width - 26
                height: 6
                radius: 3
                color: estilo.linha
                Rectangle {
                    width: parent.width * Math.min(parent.value, 100) / 100
                    height: parent.height
                    radius: 3
                    color: estilo.acento
                }
            }
            Row {
                visible: modelData.correcao !== ""
                x: 26
                spacing: 8
                width: parent.width - 26
                Text {
                    width: parent.width - 110
                    text: Idioma.tr("Para consertar: %1").arg(Idioma.msg(modelData.correcao))
                    color: estilo.acento
                    wrapMode: Text.Wrap
                    font.pointSize: estilo.tamanhoMiudo
                }
                BotaoPlano {
                    objectName: "copiarCorrecao:" + modelData.id
                    text: Idioma.tr("Copiar")
                    onClicked: preparo.copiar(modelData.correcao)
                }
            }
        }
    }

    // Terminal minimizado: a última linha do log; abre para o log inteiro.
    Rectangle {
        width: parent.width
        height: terminalCorpo.height + 8
        radius: 6
        color: estilo.fundo
        border.color: estilo.linha
        Column {
            id: terminalCorpo
            x: 8
            y: 4
            width: parent.width - 16
            spacing: 4
            Row {
                spacing: 8
                width: parent.width
                Text {
                    objectName: "terminalTitulo"
                    width: parent.width - 110
                    elide: Text.ElideRight
                    text: (preparo.terminalAberto ? "▾ " : "▸ ") + Idioma.tr("Terminal") + (preparo.terminalAberto ? "" : "   " + preparo.ultimaLinha())
                    color: estilo.textoSecundario
                    font.family: "monospace"
                    font.pointSize: estilo.tamanhoMiudo
                    MouseArea {
                        anchors.fill: parent
                        onClicked: preparo.terminalAberto = !preparo.terminalAberto
                    }
                }
                BotaoPlano {
                    objectName: "copiarLog"
                    visible: preparo.log.length > 0
                    text: Idioma.tr("Copiar log")
                    onClicked: preparo.copiar(preparo.log.join("\n"))
                }
            }
            Text {
                objectName: "terminalLog"
                visible: preparo.terminalAberto
                width: parent.width
                text: preparo.log.join("\n")
                color: estilo.texto
                wrapMode: Text.Wrap
                font.family: "monospace"
                font.pointSize: estilo.tamanhoMiudo
            }
        }
    }

    Text {
        visible: preparo.fim === "ok"
        width: parent.width
        text: Idioma.tr("Pronto: o dispositivo está ligado e preparado.")
        color: estilo.estadoOk
        wrapMode: Text.Wrap
        font.bold: true
    }
    Text {
        visible: preparo.erro !== ""
        width: parent.width
        text: preparo.erro
        color: estilo.estadoCritico
        wrapMode: Text.Wrap
    }

    acoes: [
        BotaoPlano {
            objectName: "preparoComecar"
            visible: !preparo.rodando && preparo.fim !== "ok"
            primario: true
            text: preparo.fim === "erro" ? Idioma.tr("Tentar de novo") : Idioma.tr("Começar")
            onClicked: preparo.comecar()
        },
        BotaoPlano {
            objectName: "preparoFechar"
            visible: !preparo.rodando
            text: Idioma.tr("Fechar")
            onClicked: preparo.visible = false
        }
    ]
}
