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

    titulo: Idioma.tr("Novo projeto")
    largura: 460
    onPedeFechar: fechar()

    property var ponte
    property var lista
    property var camada

    property string ut: "24.04"
    property string tema: "SuruDark"
    property string aparelho: "fp5"
    // Página de partida (vazio, login, lista, abas): o Início escolhe.
    property string modelo: "vazio"
    property string erro: ""
    property bool appIdManual: false
    // A pasta acompanha o nome até a pessoa mexer nela.
    property bool pastaManual: false
    property bool gerando: false
    // O projeto foi criado e já está no canvas (o Início sai da frente).
    signal criado()

    function abrir(qual) {
        modelo = qual || "vazio";
        erro = "";
        appIdManual = false;
        pastaManual = false;
        gerarAppId();
        visible = true;
    }

    function fechar() {
        visible = false;
    }

    function gerarAppId() {
        var base = nome.text.toLowerCase().replace(/[^a-z0-9]/g, "");
        if (base === "") base = "meuapp";
        gerando = true;
        if (!appIdManual) appId.text = base + ".seunome";
        if (!pastaManual) pasta.text = "~/uStudio/" + base;
        gerando = false;
    }

    function criar() {
        if (nome.text.trim() === "") {
            erro = Idioma.tr("Dê um nome ao app.");
            return;
        }
        var r = ponte.criar_projeto(nome.text, appId.text, ut, tema, aparelho, pasta.text, modelo);
        print("NOVO: " + r);
        if (r.indexOf("ok|") !== 0) {
            erro = r;
            return;
        }
        var partes = r.split("|");
        lista.atual = partes[1];
        camada.mensagem = partes.length > 2 && partes[2] !== ""
            ? partes[2] + "."
            : Idioma.tr("Projeto criado e aberto no canvas.");
        erro = "";
        fechar();
        criado();
    }

    Text { text: Idioma.tr("Nome do app"); color: estilo.textoSecundario }
    CampoTexto {
        id: nome
        width: parent.width
        exemplo: Idioma.tr("MeuApp")
        onTextChanged: novo.gerarAppId()
    }

    Text { text: Idioma.tr("App ID"); color: estilo.textoSecundario }
    CampoTexto {
        id: appId
        width: parent.width
        exemplo: Idioma.tr("meuapp.seunome")
        onTextChanged: if (!gerando) appIdManual = true
    }

    Text { text: Idioma.tr("Começar com"); color: estilo.textoSecundario }
    Escolha {
        width: parent.width
        valor: novo.modelo
        opcoes: [
            { valor: "vazio", nome: "App vazio" },
            { valor: "login", nome: "Login" },
            { valor: "lista", nome: "Lista" },
            { valor: "abas", nome: "Abas" }
        ]
        onEscolhido: novo.modelo = valor
    }

    Text { text: Idioma.tr("Versão do Ubuntu Touch"); color: estilo.textoSecundario }
    Escolha {
        width: parent.width
        valor: novo.ut
        opcoes: [
            { valor: "24.04", nome: "24.04 noble" },
            { valor: "20.04", nome: "20.04 focal" }
        ]
        onEscolhido: novo.ut = valor
    }

    Text { text: Idioma.tr("Tema"); color: estilo.textoSecundario }
    Escolha {
        width: parent.width
        valor: novo.tema
        opcoes: [
            { valor: "Ambiance", nome: "Ambiance (claro)" },
            { valor: "SuruDark", nome: "SuruDark (escuro)" }
        ]
        onEscolhido: novo.tema = valor
    }

    // Prévia do tema com os componentes Lomiri de verdade (como o canvas
    // aplica o tema do projeto) e a dica de que dá para trocar depois.
    Row {
        width: parent.width
        spacing: 12
        StyledItem {
            id: previa
            width: 176
            height: 132
            theme: ThemeSettings {
                name: "Lomiri.Components.Themes." + novo.tema
            }
            Rectangle {
                anchors.fill: parent
                radius: estilo.raioMedio
                color: previa.theme.palette.normal.background
                border.color: estilo.linha
                clip: true
                Column {
                    x: units.gu(1.5)
                    y: units.gu(1.5)
                    width: parent.width - units.gu(3)
                    spacing: units.gu(1)
                    Label {
                        width: parent.width
                        text: nome.text !== "" ? nome.text : Idioma.tr("MeuApp")
                        textSize: Label.Large
                        elide: Text.ElideRight
                    }
                    TextField {
                        width: parent.width
                        placeholderText: "E-mail"
                    }
                    Button {
                        width: parent.width
                        text: Idioma.tr("Entrar")
                        color: previa.theme.palette.normal.positive
                    }
                }
                // Só para ver: o clique não chega nos componentes.
                MouseArea {
                    anchors.fill: parent
                }
            }
        }
        Text {
            width: parent.width - previa.width - 12
            anchors.verticalCenter: parent.verticalCenter
            text: novo.tema === "Ambiance"
                  ? Idioma.tr("Ambiance: fundo claro, o tema padrão dos componentes Lomiri.")
                    + "\n\n" + Idioma.tr("Dá para trocar depois no menu ☀/☾ ao lado do aparelho, na barra do canvas.")
                  : Idioma.tr("SuruDark: fundo escuro, mais confortável à noite e em telas OLED.")
                    + "\n\n" + Idioma.tr("Dá para trocar depois no menu ☀/☾ ao lado do aparelho, na barra do canvas.")
            wrapMode: Text.WordWrap
            color: estilo.textoSecundario
            font.pixelSize: estilo.tamanhoMiudo
        }
    }

    Text { text: Idioma.tr("Visualizar em"); color: estilo.textoSecundario }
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

    Text { text: Idioma.tr("Pasta"); color: estilo.textoSecundario }
    CampoTexto {
        id: pasta
        width: parent.width
        exemplo: Idioma.tr("~/uStudio/meuapp")
        onTextChanged: if (!gerando) pastaManual = true
    }

    Text {
        visible: erro !== ""
        text: Idioma.msg(erro)
        color: estilo.estadoCritico
        wrapMode: Text.Wrap
        width: parent.width
    }

    acoes: [
        BotaoPlano {
            text: Idioma.tr("Cancelar")
            onClicked: novo.fechar()
        },
        BotaoPlano {
            text: Idioma.tr("Criar")
            primario: true
            onClicked: novo.criar()
        }
    ]
}
