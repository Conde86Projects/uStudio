import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Configurações (T7): edita e persiste `~/.config/ustudio/config.toml`.
// Escolhas planas (Escolha), opções liga/desliga (Marcador) e campos que
// gravam ao parar de digitar ou no Enter.
Dialogo {
    id: ajustes
    titulo: Idioma.tr("Configurações")
    largura: 520
    onPedeFechar: fechar()

    property var ponte
    property var camada
    property var ambiente

    property string erro: ""
    property string pastaProjetos: ""
    property string idioma: ""
    property string tema: ""
    property string unidade: ""
    property bool etiquetas: true
    property bool salvarAuto: true
    property string pastaImagens: ""
    property string ramPadrao: ""
    property string cpusPadrao: ""
    property string gpu: ""
    property bool desligarVms: true
    property string clickable: ""
    property string arch: ""

    // Tema Global (M9.1): a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    // Campos pela ponte (M6.3): um por chamada, sem interpretar protocolo
    // interno no QML (a contagem de campos saiu com o parser).
    function abrir() {
        erro = "";
        var campos = [ponte.valor("pasta_projetos"), ponte.valor("idioma"),
                      ponte.valor("tema"), ponte.valor("unidade"),
                      ponte.valor("etiquetas"), ponte.valor("salvar_auto"),
                      ponte.valor("pasta_imagens"), ponte.valor("ram_padrao"),
                      ponte.valor("cpus_padrao"), ponte.valor("gpu"),
                      ponte.valor("desligar_vms"), ponte.valor("clickable"),
                      ponte.valor("arch")];
        for (var i = 0; i < campos.length; i++) {
            if (campos[i].indexOf("erro: ") === 0) {
                erro = campos[i];
                visible = true;
                return;
            }
        }
        pastaProjetos = campos[0];
        idioma = campos[1];
        tema = campos[2];
        unidade = campos[3];
        etiquetas = campos[4] === "true";
        salvarAuto = campos[5] === "true";
        pastaImagens = campos[6];
        ramPadrao = campos[7];
        cpusPadrao = campos[8];
        gpu = campos[9];
        desligarVms = campos[10] === "true";
        clickable = campos[11];
        arch = campos[12];
        visible = true;
    }

    function fechar() {
        visible = false;
    }

    function definir(chave, valor) {
        var r = ponte.definir(chave, valor);
        print("CONFIG: " + chave + "=" + valor + " -> " + r);
        // Inválido: mostra o erro e deixa o texto para a pessoa corrigir
        // (o valor gravado continua o anterior).
        erro = r === "ok" ? "" : r;
    }

    // Título de grupo com linha fina.
    component Grupo: Column {
        property alias text: tituloGrupo.text
        width: parent ? parent.width : 0
        topPadding: 6
        spacing: 4
        Text {
            id: tituloGrupo
            color: estilo.texto
            font.bold: true
        }
        Rectangle {
            width: parent.width
            height: 1
            color: estilo.linha
        }
    }

    Grupo { text: Idioma.tr("Geral") }
    Text { text: Idioma.tr("Pasta dos projetos"); color: estilo.textoSecundario }
    CampoTexto {
        width: parent.width
        text: pastaProjetos
        exemplo: Idioma.tr("~/uStudio")
        onAccepted: definir("pasta_projetos", text)
        onParou: definir("pasta_projetos", text)
    }
    Text { text: Idioma.tr("Idioma"); color: estilo.textoSecundario }
    Escolha {
        objectName: "escolhaIdioma"
        width: parent.width
        valor: idioma
        opcoes: [{ valor: "auto", nome: Idioma.tr("Automático (do sistema)") },
                 { valor: "pt-BR", nome: "Português" }, { valor: "en", nome: "English" }]
        // M26.2: só assume a seleção se a troca reestagiou (`erro === ""`);
        // em falha o `definir` já recarregou o idioma do disco.
        onEscolhido: {
            definir("idioma", valor);
            if (erro === "") {
                idioma = valor;
                ajustes.idiomaMexido = true;
            }
        }
    }
    // O idioma vale ao reabrir: com a troca, o botão reabre na hora (no
    // mesmo projeto; cada edição já está gravada no arquivo).
    property bool idiomaMexido: false
    // Pede a quem abriu a tela (main) para fechar este uStudio: o novo já
    // foi aberto pela ponte.
    signal reabrirPedido()
    Text {
        width: parent.width
        text: Idioma.tr("O idioma muda ao reabrir o uStudio.")
        color: estilo.textoApagado
        font.pixelSize: estilo.tamanhoMiudo
        wrapMode: Text.WordWrap
    }
    Text { text: Idioma.tr("Tema do uStudio"); color: estilo.textoSecundario }
    Escolha {
        width: parent.width
        valor: tema
        opcoes: [{ valor: "escuro", nome: "Escuro" }, { valor: "claro", nome: "Claro" }]
        onEscolhido: { definir("tema", valor); tema = valor; }
    }
    Text {
        visible: tema === "claro"
        width: parent.width
        text: Idioma.tr("A interface clara chega numa próxima etapa; por enquanto o uStudio segue escuro.")
        color: estilo.textoSecundario
        wrapMode: Text.Wrap
    }

    Grupo { text: Idioma.tr("Designer") }
    Text { text: Idioma.tr("Unidade"); color: estilo.textoSecundario }
    Escolha {
        width: parent.width
        valor: unidade
        opcoes: [{ valor: "gu", nome: "Grade (gu)" }, { valor: "px", nome: "Pixel (px)" }]
        onEscolhido: { definir("unidade", valor); unidade = valor; }
    }
    Marcador {
        text: Idioma.tr("Mostrar etiquetas id · Tipo")
        marcado: etiquetas
        onAlternado: { definir("etiquetas", marcado ? "true" : "false"); etiquetas = marcado; }
    }
    Marcador {
        text: Idioma.tr("Salvar automático")
        marcado: salvarAuto
        onAlternado: { definir("salvar_auto", marcado ? "true" : "false"); salvarAuto = marcado; }
    }

    Grupo { text: Idioma.tr("Emulador") }
    Text { text: Idioma.tr("Pasta das imagens"); color: estilo.textoSecundario }
    CampoTexto {
        width: parent.width
        text: pastaImagens
        exemplo: Idioma.tr("vazio = pasta padrão")
        onAccepted: definir("pasta_imagens", text)
        onParou: definir("pasta_imagens", text)
    }
    Row {
        spacing: 16
        Column {
            spacing: 4
            Text { text: Idioma.tr("RAM (MB)"); color: estilo.textoSecundario }
            CampoTexto {
                objectName: "ajusteRam"
                width: 110
                text: ramPadrao
                exemplo: "3072"
                onAccepted: definir("ram_padrao", text)
                onParou: definir("ram_padrao", text)
            }
        }
        Column {
            spacing: 4
            Text { text: Idioma.tr("CPUs"); color: estilo.textoSecundario }
            CampoTexto {
                width: 80
                text: cpusPadrao
                exemplo: "4"
                onAccepted: definir("cpus_padrao", text)
                onParou: definir("cpus_padrao", text)
            }
        }
    }
    Text { text: Idioma.tr("GPU"); color: estilo.textoSecundario }
    Escolha {
        width: parent.width
        valor: gpu
        opcoes: [{ valor: "virgl", nome: "VirGL" }, { valor: "software", nome: "Software" }]
        onEscolhido: { definir("gpu", valor); gpu = valor; }
    }
    Marcador {
        text: Idioma.tr("Desligar VMs ao sair")
        marcado: desligarVms
        onAlternado: { definir("desligar_vms", marcado ? "true" : "false"); desligarVms = marcado; }
    }

    Grupo { text: Idioma.tr("Build") }
    Text { text: Idioma.tr("Clickable"); color: estilo.textoSecundario }
    CampoTexto {
        width: parent.width
        text: clickable
        exemplo: Idioma.tr("clickable")
        onAccepted: definir("clickable", text)
        onParou: definir("clickable", text)
    }
    Text { text: Idioma.tr("Arquitetura"); color: estilo.textoSecundario }
    Escolha {
        width: parent.width
        valor: arch
        opcoes: [{ valor: "all", nome: "Todas (all)" }, { valor: "amd64", nome: "amd64" }]
        onEscolhido: { definir("arch", valor); arch = valor; }
    }

    Grupo { text: Idioma.tr("Ambiente") }
    BotaoPlano {
        text: Idioma.tr("Verificar ambiente")
        onClicked: {
            if (ambiente) {
                ajustes.fechar();
                ambiente.abrir();
            }
        }
    }

    Text {
        visible: erro !== ""
        text: Idioma.msg(erro)
        color: estilo.estadoCritico
        wrapMode: Text.Wrap
        width: parent.width
    }

    // "Reabrir agora" à esquerda do Fechar, só depois de trocar o idioma.
    acoes: [
        BotaoPlano {
            objectName: "reabrirIdioma"
            visible: ajustes.idiomaMexido
            primario: true
            text: Idioma.tr("Reabrir agora")
            onClicked: {
                var r = ponte.reabrir();
                if (r === "ok") ajustes.reabrirPedido(); else erro = r;
            }
        },
        BotaoPlano {
            text: Idioma.tr("Fechar")
            primario: !ajustes.idiomaMexido
            onClicked: ajustes.fechar()
        }
    ]
}
