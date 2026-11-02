import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Configurações (T7): edita e persiste `~/.config/ustudio/config.toml`.
// Escolhas planas (Escolha), opções liga/desliga (Marcador) e campos que
// gravam ao parar de digitar ou no Enter.
Dialogo {
    id: ajustes
    titulo: "Configurações"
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
    property string tamanhoFonte: ""
    property bool salvamentoAutomatico: true
    property string limiteTelemetria: ""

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
                      ponte.valor("arch"), ponte.valor("tamanho_fonte"),
                      ponte.valor("salvamento_automatico"),
                      ponte.valor("limite_telemetria")];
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
        tamanhoFonte = campos[13];
        salvamentoAutomatico = campos[14] === "true";
        limiteTelemetria = campos[15];
        visible = true;
    }

    function fechar() {
        visible = false;
    }

    function definir(chave, valor) {
        var r = ponte.definir(chave, valor);
        print("CONFIG: " + chave + "=" + valor + " -> " + r);
        if (r !== "ok") {
            erro = r;
            abrir();
            return;
        }
        erro = "";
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

    Grupo { text: "Geral" }
    Text { text: "Pasta dos projetos"; color: estilo.textoSecundario }
    CampoTexto {
        width: parent.width
        text: pastaProjetos
        exemplo: "~/uStudio"
        onAccepted: definir("pasta_projetos", text)
        onParou: definir("pasta_projetos", text)
    }
    Text { text: "Idioma"; color: estilo.textoSecundario }
    Escolha {
        width: parent.width
        valor: idioma
        opcoes: [{ valor: "pt-BR", nome: "Português" }, { valor: "en", nome: "English" }]
        // M26.2: só assume a seleção se a troca reestagiou (`erro === ""`);
        // em falha o `definir` já recarregou o idioma do disco.
        onEscolhido: { definir("idioma", valor); if (erro === "") idioma = valor; }
    }
    Text { text: "Tema do uStudio"; color: estilo.textoSecundario }
    Escolha {
        width: parent.width
        valor: tema
        opcoes: [{ valor: "escuro", nome: "Escuro" }, { valor: "claro", nome: "Claro" }]
        onEscolhido: { definir("tema", valor); tema = valor; }
    }
    Text {
        visible: tema === "claro"
        width: parent.width
        text: "A interface clara chega numa próxima etapa; por enquanto o uStudio segue escuro."
        color: estilo.textoSecundario
        wrapMode: Text.Wrap
    }

    Grupo { text: "Designer" }
    Text { text: "Unidade"; color: estilo.textoSecundario }
    Escolha {
        width: parent.width
        valor: unidade
        opcoes: [{ valor: "gu", nome: "Grade (gu)" }, { valor: "px", nome: "Pixel (px)" }]
        onEscolhido: { definir("unidade", valor); unidade = valor; }
    }
    Marcador {
        text: "Mostrar etiquetas id · Tipo"
        marcado: etiquetas
        onAlternado: { definir("etiquetas", marcado ? "true" : "false"); etiquetas = marcado; }
    }
    Marcador {
        text: "Salvar automático"
        marcado: salvarAuto
        onAlternado: { definir("salvar_auto", marcado ? "true" : "false"); salvarAuto = marcado; }
    }
    Marcador {
        text: "Salvamento automático global"
        marcado: salvamentoAutomatico
        onAlternado: { definir("salvamento_automatico", marcado ? "true" : "false"); salvamentoAutomatico = marcado; }
    }
    Text { text: "Tamanho da fonte (px)"; color: estilo.textoSecundario }
    CampoTexto {
        width: 80
        text: tamanhoFonte
        exemplo: "14"
        onAccepted: definir("tamanho_fonte", text)
        onParou: definir("tamanho_fonte", text)
    }

    Grupo { text: "Emulador" }
    Text { text: "Pasta das imagens"; color: estilo.textoSecundario }
    CampoTexto {
        width: parent.width
        text: pastaImagens
        exemplo: "vazio = pasta padrão"
        onAccepted: definir("pasta_imagens", text)
        onParou: definir("pasta_imagens", text)
    }
    Row {
        spacing: 16
        Column {
            spacing: 4
            Text { text: "RAM (MB)"; color: estilo.textoSecundario }
            CampoTexto {
                width: 110
                text: ramPadrao
                exemplo: "3072"
                onAccepted: definir("ram_padrao", text)
                onParou: definir("ram_padrao", text)
            }
        }
        Column {
            spacing: 4
            Text { text: "CPUs"; color: estilo.textoSecundario }
            CampoTexto {
                width: 80
                text: cpusPadrao
                exemplo: "4"
                onAccepted: definir("cpus_padrao", text)
                onParou: definir("cpus_padrao", text)
            }
        }
    }
    Text { text: "GPU"; color: estilo.textoSecundario }
    Escolha {
        width: parent.width
        valor: gpu
        opcoes: [{ valor: "virgl", nome: "VirGL" }, { valor: "software", nome: "Software" }]
        onEscolhido: { definir("gpu", valor); gpu = valor; }
    }
    Marcador {
        text: "Desligar VMs ao sair"
        marcado: desligarVms
        onAlternado: { definir("desligar_vms", marcado ? "true" : "false"); desligarVms = marcado; }
    }

    Grupo { text: "Build" }
    Text { text: "Clickable"; color: estilo.textoSecundario }
    CampoTexto {
        width: parent.width
        text: clickable
        exemplo: "clickable"
        onAccepted: definir("clickable", text)
        onParou: definir("clickable", text)
    }
    Text { text: "Arquitetura"; color: estilo.textoSecundario }
    Escolha {
        width: parent.width
        valor: arch
        opcoes: [{ valor: "all", nome: "Todas (all)" }, { valor: "amd64", nome: "amd64" }]
        onEscolhido: { definir("arch", valor); arch = valor; }
    }

    Grupo { text: "Telemetria" }
    Text { text: "Teto de eventos guardados (0 = nada guarda)"; color: estilo.textoSecundario }
    CampoTexto {
        width: 110
        text: limiteTelemetria
        exemplo: "1000"
        onAccepted: definir("limite_telemetria", text)
        onParou: definir("limite_telemetria", text)
    }

    Grupo { text: "Ambiente" }
    BotaoPlano {
        text: "Verificar ambiente"
        onClicked: {
            if (ambiente) {
                ajustes.fechar();
                ambiente.abrir();
            }
        }
    }

    Text {
        visible: erro !== ""
        text: erro
        color: estilo.estadoCritico
        wrapMode: Text.Wrap
        width: parent.width
    }

    acoes: [
        BotaoPlano {
            text: "Fechar"
            primario: true
            onClicked: ajustes.fechar()
        }
    ]
}
