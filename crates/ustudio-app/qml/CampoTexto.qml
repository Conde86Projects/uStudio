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
    signal accepted()
    signal parou()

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
        anchors {
            fill: parent
            leftMargin: 8
            rightMargin: 8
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
        onTextEdited: espera.restart()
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
            rightMargin: 8
            verticalCenter: parent.verticalCenter
        }
        visible: entrada.text === ""
        text: campo.exemplo
        color: estilo.textoApagado
        elide: Text.ElideRight
    }
}
