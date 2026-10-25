import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Assistente de Novo projeto (T2): coleta os dados e chama
// `ponte.criar_projeto`, que escreve o clicável e abre no canvas.
Dialogo {
    id: novo
    // Tema Global: a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    titulo: "Novo projeto"
    largura: 460
    onPedeFechar: fechar()

    property var ponte
    property var lista
    property var camada

    property string ut: "24.04"
    property string tema: "SuruDark"
    property string aparelho: "fp5"
    property string erro: ""
    property bool appIdManual: false
    property bool gerando: false

    function abrir() {
        erro = "";
        appIdManual = false;
        if (pasta.text === "") pasta.text = "~/uStudio/" + (nome.text === "" ? "MeuApp" : nome.text);
        visible = true;
    }

    function fechar() {
        visible = false;
    }

    function gerarAppId() {
        if (appIdManual) return;
        var base = nome.text.toLowerCase().replace(/[^a-z0-9]/g, "");
        gerando = true;
        appId.text = (base === "" ? "meuapp" : base) + ".seunome";
        gerando = false;
    }

    function criar() {
        if (nome.text.trim() === "") {
            erro = "Dê um nome ao app.";
            return;
        }
        var r = ponte.criar_projeto(nome.text, appId.text, ut, tema, aparelho, pasta.text);
        print("NOVO: " + r);
        if (r.indexOf("ok|") !== 0) {
            erro = r;
            return;
        }
        var partes = r.split("|");
        lista.atual = partes[1];
        camada.mensagem = partes.length > 2 && partes[2] !== ""
            ? partes[2] + "."
            : "Projeto criado e aberto no canvas.";
        erro = "";
        fechar();
    }

    Text { text: "Nome do app"; color: estilo.textoSecundario }
    CampoTexto {
        id: nome
        width: parent.width
        exemplo: "MeuApp"
        onTextChanged: novo.gerarAppId()
    }

    Text { text: "App ID"; color: estilo.textoSecundario }
    CampoTexto {
        id: appId
        width: parent.width
        exemplo: "meuapp.seunome"
        onTextChanged: if (!gerando) appIdManual = true
    }

    Text { text: "Versão do Ubuntu Touch"; color: estilo.textoSecundario }
    Escolha {
        width: parent.width
        valor: novo.ut
        opcoes: [
            { valor: "24.04", nome: "24.04 noble" },
            { valor: "20.04", nome: "20.04 focal" }
        ]
        onEscolhido: novo.ut = valor
    }

    Text { text: "Tema"; color: estilo.textoSecundario }
    Escolha {
        width: parent.width
        valor: novo.tema
        opcoes: [
            { valor: "Ambiance", nome: "Ambiance (claro)" },
            { valor: "SuruDark", nome: "SuruDark (escuro)" }
        ]
        onEscolhido: novo.tema = valor
    }

    Text { text: "Visualizar em"; color: estilo.textoSecundario }
    Escolha {
        width: parent.width
        valor: novo.aparelho
        opcoes: [
            { valor: "fp5", nome: "Fairphone 5" },
            { valor: "fp4", nome: "Fairphone 4" },
            { valor: "billie2", nome: "OnePlus Nord N100" },
            { valor: "mimameid", nome: "Volla Phone 22 (20.04)" },
            { valor: "algiz", nome: "Volla Quintus (20.04)" },
            { valor: "mimir", nome: "Volla Tablet" }
        ]
        onEscolhido: novo.aparelho = valor
    }

    Text { text: "Pasta"; color: estilo.textoSecundario }
    CampoTexto {
        id: pasta
        width: parent.width
        exemplo: "~/uStudio/MeuApp"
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
            text: "Cancelar"
            onClicked: novo.fechar()
        },
        BotaoPlano {
            text: "Criar"
            primario: true
            onClicked: novo.criar()
        }
    ]
}
