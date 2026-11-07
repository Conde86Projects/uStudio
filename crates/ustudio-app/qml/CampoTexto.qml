import QtQuick 2.15

// Campo de texto do uStudio: borda visível (laranja com o foco) e texto de
// exemplo enquanto vazio. `text`, `accepted` e `readOnly` como no TextInput;
// `parou` sai 0,8 s depois da última tecla (para gravar sem exigir Enter).
Rectangle {
    id: campo
    // Tema Global: a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

    property alias text: entrada.text
    property alias readOnly: entrada.readOnly
    property alias echoMode: entrada.echoMode
    property string exemplo: ""
    // Em foco (o painel de Propriedades não se remonta enquanto se digita).
    readonly property alias focado: entrada.activeFocus
    // Texto à direita, dentro do campo (unidade: `gu`).
    property string sufixo: ""
    signal accepted()
    signal parou()
    // Sai a cada tecla (prévia ao vivo); `accepted`/`parou` continuam
    // sendo os únicos que gravam.
    signal previa(string texto)

    width: 200
    height: 30
    radius: 4
    color: estilo.campo
    border.color: entrada.activeFocus ? estilo.acento : estilo.bordaCampo

    function forceActiveFocus() {
        entrada.forceActiveFocus();
    }

    TextInput {
        id: entrada
        // Teclado (M38): o Tab alcança (o anel acento já existe).
        activeFocusOnTab: true
        anchors {
            fill: parent
            leftMargin: 8
            rightMargin: campo.sufixo !== "" ? unidade.width + 12 : 8
        }
        verticalAlignment: TextInput.AlignVCenter
        color: readOnly ? estilo.textoSecundario : estilo.texto
        selectionColor: estilo.acento
        clip: true
        selectByMouse: true
        onAccepted: {
            espera.stop();
            campo.accepted();
        }
        onTextEdited: { espera.restart(); campo.previa(text); }
    }

    Timer {
        id: espera
        interval: 800
        onTriggered: campo.parou()
    }

    Text {
        anchors {
            left: parent.left
            leftMargin: 8
            right: parent.right
            // O exemplo para antes da unidade (não passa por cima do "gu").
            rightMargin: campo.sufixo !== "" ? unidade.width + 12 : 8
            verticalCenter: parent.verticalCenter
        }
        visible: entrada.text === ""
        text: campo.exemplo
        color: estilo.textoApagado
        elide: Text.ElideRight
    }

    Text {
        id: unidade
        visible: campo.sufixo !== ""
        anchors {
            right: parent.right
            rightMargin: 8
            verticalCenter: parent.verticalCenter
        }
        text: campo.sufixo
        color: estilo.textoApagado
    }
}
