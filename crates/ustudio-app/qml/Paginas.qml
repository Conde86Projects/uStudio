import QtQuick 2.15
import Lomiri.Components 1.3
import com.ustudio.app 1.0

// Lista de páginas (T3.1): abre no canvas, ⌂ marca a inicial.
Column {
    id: paginas
    // Tema Global: a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    width: 220
    spacing: 4

    // Dentro de uma Secao o cabeçalho dela faz as vezes do título.
    property bool comTitulo: true
    property var ponte
    property string atual: ""
    property string erro: ""
    // Página em edição de nome (`""` = nenhuma); Enter confirma, ✎ cancela.
    property string editando: ""
    // Página aberta por outra que espera o segundo × (`""` = nenhuma).
    property string confirmando: ""
    // Aba Componentes (`qml/components/*.qml`) no lugar da lista de páginas.
    property bool emComponentes: false
    property var listaComp: []

    function renomearComp(nome, novo) {
        if (novo === "" || novo + ".qml" === nome) {
            editando = "";
            return;
        }
        var r = ponte.renomear_componente(nome, novo);
        if (r.indexOf("ok|") !== 0) {
            erro = r;
            return;
        }
        erro = "";
        editando = "";
        if (atual === nome) atual = r.split("|")[1];
        atualizarComp();
    }
    function atualizarComp() {
        listaComp = ponte.componentes_projeto().split("\n").filter(function(n) { return n !== ""; });
    }

    Text {
        visible: comTitulo
        text: Idioma.tr("Páginas")
        font.bold: true
        color: estilo.textoForte
    }

    // Abas: Páginas | Componentes.
    Row {
        spacing: 2
        BotaoPlano {
            objectName: "abaPaginas"
            text: Idioma.tr("Páginas")
            corTexto: paginas.emComponentes ? estilo.textoSecundario : estilo.acento
            font.bold: !paginas.emComponentes
            onClicked: { paginas.emComponentes = false; paginas.erro = ""; }
        }
        BotaoPlano {
            objectName: "abaComponentes"
            text: Idioma.tr("Componentes")
            corTexto: paginas.emComponentes ? estilo.acento : estilo.textoSecundario
            font.bold: paginas.emComponentes
            onClicked: { paginas.emComponentes = true; paginas.erro = ""; paginas.atualizarComp(); }
        }
    }

    // Para que serve a aba (quem chega nela pela primeira vez).
    Text {
        objectName: "ajudaComponentes"
        visible: paginas.emComponentes
        width: parent.width
        text: Idioma.tr("Peça sua, montada uma vez e usada em várias páginas. Clique no nome para montar o conteúdo; para usar, arraste da Paleta › Meus componentes.")
        color: estilo.textoSecundario
        font.pixelSize: estilo.tamanhoMiudo
        wrapMode: Text.WordWrap
    }

    // Nova página (ou componente): campo visível (com exemplo) e o `+`.
    Row {
        width: parent.width
        spacing: 4
        Rectangle {
            width: parent.width - 34
            height: 26
            radius: 4
            color: estilo.campo
            border.color: novaNome.activeFocus ? estilo.acento : estilo.bordaCampo
            TextInput {
                id: novaNome
                objectName: "novaNome"
                anchors {
                    fill: parent
                    leftMargin: 8
                    rightMargin: 8
                }
                verticalAlignment: TextInput.AlignVCenter
                color: estilo.texto
                clip: true
                selectByMouse: true
                onAccepted: criar()
            }
            Text {
                anchors {
                    left: parent.left
                    leftMargin: 8
                    verticalCenter: parent.verticalCenter
                }
                visible: novaNome.text === "" && !novaNome.activeFocus
                text: paginas.emComponentes ? Idioma.tr("novo componente") : Idioma.tr("nova página")
                color: estilo.textoApagado
            }
        }
        BotaoPlano {
            width: 30
            height: 26
            text: "+"
            font.bold: true
            onClicked: criar()
        }
    }

    function criar() {
        if (novaNome.text === "") {
            paginas.erro = Idioma.tr("Dê um nome (só letras e números).");
            return;
        }
        var r = emComponentes ? ponte.componente("criar", novaNome.text) : ponte.criar_pagina(novaNome.text);
        print("PÁGINA: " + r);
        if (r.indexOf("ok|") !== 0) {
            paginas.erro = r;
            return;
        }
        paginas.erro = "";
        novaNome.text = "";
        paginas.atual = r.split("|")[1];
        if (emComponentes) atualizarComp();
    }

    Text {
        visible: erro !== ""
        text: Idioma.msg(erro)
        color: "red"
        wrapMode: Text.Wrap
        width: parent.width
    }

    function renomear(nome, novo) {
        if (novo === "") {
            paginas.editando = "";
            return;
        }
        var r = ponte.renomear_pagina(nome, novo);
        print("PÁGINA renomear: " + r);
        if (r.indexOf("ok|") !== 0) {
            paginas.erro = r;
            return;
        }
        paginas.erro = "";
        paginas.editando = "";
        var para = r.split("|")[1];
        if (paginas.atual === nome) {
            paginas.atual = para;
        }
    }

    Repeater {
        model: paginas.emComponentes ? [] : ponte.paginas.split("\n").filter(function(nome) { return nome !== ""; })
        // Linha da página: o nome (a aberta em laranja) e as ações ✎, ⧉, ⌂ e ×.
        delegate: Row {
            spacing: 2
            property string nome: modelData
            BotaoPlano {
                visible: paginas.editando !== nome
                width: paginas.width - 118
                height: 26
                text: nome.replace(/\.qml$/, "")
                aEsquerda: true
                corTexto: nome === paginas.atual ? estilo.acento : estilo.texto
                font.bold: nome === paginas.atual
                onClicked: {
                    var r = ponte.abrir_pagina(nome);
                    if (r === "ok") {
                        paginas.atual = nome;
                        paginas.erro = "";
                    } else {
                        paginas.erro = r;
                    }
                }
            }
            Rectangle {
                visible: paginas.editando === nome
                width: paginas.width - 118
                height: 26
                radius: 4
                color: estilo.campo
                border.color: estilo.acento
                TextInput {
                    anchors {
                        fill: parent
                        leftMargin: 8
                        rightMargin: 8
                    }
                    verticalAlignment: TextInput.AlignVCenter
                    color: estilo.texto
                    clip: true
                    selectByMouse: true
                    text: nome.replace(/\.qml$/, "")
                    Component.onCompleted: selectAll()
                    onAccepted: paginas.renomear(nome, text)
                }
            }
            BotaoPlano {
                width: 28
                height: 26
                text: "✎"
                corTexto: paginas.editando === nome ? estilo.acento : estilo.textoSecundario
                onClicked: {
                    paginas.editando = (paginas.editando === nome) ? "" : nome;
                }
            }
            BotaoPlano {
                width: 28
                height: 26
                text: "⧉"
                dica: Idioma.tr("Duplicar página")
                dicaEsquerda: true
                corTexto: estilo.textoSecundario
                onClicked: {
                    var r = ponte.duplicar_pagina(nome);
                    if (r.indexOf("ok|") !== 0) {
                        paginas.erro = r;
                        return;
                    }
                    paginas.erro = "";
                    paginas.atual = r.split("|")[1];
                }
            }
            BotaoPlano {
                width: 28
                height: 26
                text: "⌂"
                objectName: "inicial:" + nome
                // A inicial fica laranja; nas outras, o ⌂ marca.
                corTexto: nome === ponte.pagina_inicial ? estilo.acento : estilo.textoSecundario
                dica: nome === ponte.pagina_inicial ? Idioma.tr("Página inicial") : Idioma.tr("Marcar como inicial")
                dicaEsquerda: true
                onClicked: {
                    var r = ponte.marcar_inicial(nome);
                    paginas.erro = (r === "ok") ? "" : r;
                }
            }
            BotaoPlano {
                width: 28
                height: 26
                text: "×"
                corTexto: paginas.confirmando === nome ? estilo.acento : estilo.textoSecundario
                onClicked: {
                    // Página aberta por outra: o primeiro × só avisa.
                    if (paginas.confirmando !== nome) {
                        var quem = ponte.quem_abre(nome);
                        if (quem !== "" && quem.indexOf("erro") !== 0) {
                            paginas.confirmando = nome;
                            paginas.erro = Idioma.tr("%1 é aberta por %2. Clique × de novo para apagar.")
                                .arg(nome.replace(/\.qml$/, "")).arg(quem);
                            return;
                        }
                    }
                    paginas.confirmando = "";
                    var r = ponte.apagar_pagina(nome);
                    print("PÁGINA: " + r);
                    if (r.indexOf("ok|") !== 0) {
                        paginas.erro = r;
                        return;
                    }
                    paginas.erro = "";
                    paginas.atual = r.split("|")[1];
                }
            }
        }
    }

    // Linha do componente: o nome (o aberto em laranja) abre no canvas; ✎
    // renomeia (e cada uso), ⧉ duplica, × apaga (usado: o primeiro × só avisa).
    Repeater {
        model: paginas.emComponentes ? paginas.listaComp : []
        delegate: Row {
            spacing: 2
            property string nome: modelData
            BotaoPlano {
                visible: paginas.editando !== nome
                width: paginas.width - 90
                height: 26
                text: nome.replace(/\.qml$/, "")
                aEsquerda: true
                corTexto: nome === paginas.atual ? estilo.acento : estilo.texto
                font.bold: nome === paginas.atual
                onClicked: {
                    var r = ponte.componente("abrir", nome);
                    paginas.erro = r.indexOf("ok|") === 0 ? "" : r;
                    if (r.indexOf("ok|") === 0) paginas.atual = nome;
                }
            }
            Rectangle {
                visible: paginas.editando === nome
                width: paginas.width - 90
                height: 26
                radius: 4
                color: estilo.campo
                border.color: estilo.acento
                TextInput {
                    anchors {
                        fill: parent
                        leftMargin: 8
                        rightMargin: 8
                    }
                    verticalAlignment: TextInput.AlignVCenter
                    color: estilo.texto
                    clip: true
                    selectByMouse: true
                    text: nome.replace(/\.qml$/, "")
                    Component.onCompleted: selectAll()
                    onAccepted: paginas.renomearComp(nome, text)
                }
            }
            BotaoPlano {
                width: 28
                height: 26
                text: "✎"
                dica: Idioma.tr("Renomear componente")
                dicaEsquerda: true
                corTexto: paginas.editando === nome ? estilo.acento : estilo.textoSecundario
                onClicked: paginas.editando = (paginas.editando === nome) ? "" : nome
            }
            BotaoPlano {
                width: 28
                height: 26
                text: "⧉"
                dica: Idioma.tr("Duplicar componente")
                dicaEsquerda: true
                corTexto: estilo.textoSecundario
                onClicked: {
                    var r = ponte.componente("duplicar", nome);
                    if (r.indexOf("ok|") !== 0) {
                        paginas.erro = r;
                        return;
                    }
                    paginas.erro = "";
                    paginas.atual = r.split("|")[1];
                    paginas.atualizarComp();
                }
            }
            BotaoPlano {
                width: 28
                height: 26
                text: "×"
                corTexto: paginas.confirmando === nome ? estilo.acento : estilo.textoSecundario
                onClicked: {
                    if (paginas.confirmando !== nome) {
                        var quem = ponte.componente("quem_usa", nome);
                        if (quem !== "" && quem.indexOf("erro") !== 0) {
                            paginas.confirmando = nome;
                            paginas.erro = Idioma.tr("%1 é usado em %2. Clique × de novo para apagar.")
                                .arg(nome.replace(/\.qml$/, "")).arg(quem);
                            return;
                        }
                    }
                    paginas.confirmando = "";
                    var r = ponte.componente("apagar", nome);
                    if (r.indexOf("ok|") !== 0) {
                        paginas.erro = r;
                        return;
                    }
                    paginas.erro = "";
                    paginas.atual = r.split("|")[1];
                    paginas.atualizarComp();
                }
            }
        }
    }

    Component.onCompleted: {
        atual = ponte.pagina_atual;
    }
}
