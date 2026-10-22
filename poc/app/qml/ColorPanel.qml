import QtQuick 2.15
import Lomiri.Components 1.3

// Painel de cor da T9: 4 opções (papéis positive, negative, focus e um hex).
// Clicar aplica SetProperty(color) no objeto selecionado (ponte.chave),
// grava o arquivo real, reestagia e recarrega mantendo a seleção.
Column {
    id: painel
    property var ponte: null
    // Gravou no disco (a casca vigia a recarga).
    signal editou()
    spacing: units.gu(1)
    // Só tipos com `color` (Button, Label, …); Page e Column apagam o painel.
    // `rotulo` entra na expressão para reavaliar a cada seleção.
    readonly property bool ativo: ponte !== null && ponte.rotulo !== ""
                                  && ponte.chave !== "" && ponte.aceita_cor(ponte.chave)

    Label {
        text: "Cor"
        font.bold: true
    }

    Label {
        width: painel.width
        visible: !painel.ativo
        text: "Selecione um objeto com cor (Button, Label, TextField…)"
        wrapMode: Text.WordWrap
        fontSize: "small"
    }

    Repeater {
        // `valor` é o código QML gravado no arquivo (hex vai entre aspas);
        // `amostra` é a cor pintada no quadradinho.
        model: [
            { nome: "Positiva", valor: "theme.palette.normal.positive",
              amostra: theme.palette.normal.positive },
            { nome: "Negativa", valor: "theme.palette.normal.negative",
              amostra: theme.palette.normal.negative },
            { nome: "Foco", valor: "theme.palette.normal.focus",
              amostra: theme.palette.normal.focus },
            { nome: "Laranja", valor: "\"#E95420\"", amostra: "#E95420" }
        ]

        delegate: Rectangle {
            width: painel.width
            height: units.gu(6)
            color: "#3a3a3a"
            border.color: "#555555"
            opacity: painel.ativo ? 1 : 0.35

            Row {
                anchors {
                    left: parent.left
                    right: parent.right
                    verticalCenter: parent.verticalCenter
                    margins: units.gu(1)
                }
                spacing: units.gu(1)

                Rectangle {
                    width: units.gu(4)
                    height: units.gu(4)
                    anchors.verticalCenter: parent.verticalCenter
                    color: modelData.amostra
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData.nome
                    color: "white"
                }
            }

            MouseArea {
                anchors.fill: parent
                enabled: painel.ativo
                onClicked: {
                    if (!ponte || ponte.chave === "") {
                        print("COR: sem seleção (clique num objeto antes)");
                        return;
                    }
                    var r = ponte.aplicar_cor(ponte.chave, modelData.valor);
                    print("COR: " + r);
                    if (r.indexOf("ok ") === 0) painel.editou();
                }
            }
        }
    }
}
