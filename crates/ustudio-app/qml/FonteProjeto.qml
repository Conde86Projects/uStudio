import QtQuick 2.15
import com.ustudio.app 1.0

// Seção "Fonte do projeto" do painel Propriedades: numa peça de texto,
// escolhe uma fonte .ttf/.otf da pasta assets/. O uStudio carrega a fonte
// na página e grava `font.family` na peça.
Secao {
    id: fonte
    titulo: Idioma.tr("Fonte do projeto")
    property var ponte: null
    property string chave: ""
    property string tipo: ""
    signal aviso(string texto)
    // A chave da peça muda (o carregador da fonte entra antes dela).
    signal selecionar(string chave)

    Estilo {
        id: estilo
    }

    readonly property bool deTexto: ["Label", "Button", "TextField", "TextArea", "Text"].indexOf(tipo) >= 0
    visible: deTexto

    property var arquivos: []
    function lerArquivos() {
        if (!ponte || ["Label", "Button", "TextField", "TextArea", "Text"].indexOf(tipo) < 0) {
            arquivos = [];
            return;
        }
        var r = String(ponte.fontes());
        arquivos = r.indexOf("erro") === 0 ? [] : r.split("\n").filter(function (l) { return l !== ""; })
            .map(function (l) { return l.split("|")[0]; });
    }
    onChaveChanged: lerArquivos()
    onTipoChanged: lerArquivos()

    function usar(arquivo) {
        var r = String(ponte.usar_fonte(chave, arquivo));
        if (r.indexOf("ok|") !== 0) {
            aviso(r);
            return false;
        }
        aviso(Idioma.tr("Fonte %1 carregada na página e usada nesta peça.").arg(arquivo));
        selecionar(r.split("|")[1]);
        return true;
    }

    Column {
        width: fonte.width - 16
        x: 8
        spacing: 6
        bottomPadding: 8
        Seletor {
            objectName: "fonteArquivo"
            visible: fonte.arquivos.length > 0
            width: parent.width
            valor: ""
            vazio: Idioma.tr("escolha uma fonte")
            opcoes: fonte.arquivos.map(function (a) { return { valor: a, nome: a, amostra: "" }; })
            onEscolhido: fonte.usar(valor)
        }
        Text {
            visible: fonte.arquivos.length === 0
            width: parent.width
            text: Idioma.tr("Ponha um arquivo .ttf ou .otf na pasta assets do projeto para usar aqui.")
            color: estilo.textoApagado
            font.pixelSize: estilo.tamanhoMiudo
            wrapMode: Text.WordWrap
        }
    }
}
