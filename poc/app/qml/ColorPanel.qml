import QtQuick 2.15
import Lomiri.Components 1.3

// Painel de cor da T9: 4 opções (papéis positive, negative, focus e um hex).
// Clicar aplica SetProperty(color) no objeto selecionado (ponte.chave),
// grava o arquivo real, reestagia e recarrega mantendo a seleção.
Column {
    id: painel
    property var ponte: null
    spacing: units.gu(1)

    Label {
        text: "Cor"
        font.bold: true
    }

    Repeater {
        model: [
            { nome: "Positiva", valor: "theme.palette.normal.positive" },
            { nome: "Negativa", valor: "theme.palette.normal.negative" },
            { nome: "Foco", valor: "theme.palette.normal.focus" },
            { nome: "Laranja", valor: "#E95420" }
        ]

        delegate: Rectangle {
            width: painel.width
            height: units.gu(6)
            color: "#3a3a3a"
            border.color: "#555555"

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
                    color: modelData.valor
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData.nome
                    color: "white"
                }
            }

            MouseArea {
                anchors.fill: parent
                onClicked: {
                    if (!ponte || ponte.chave === "") {
                        print("COR: sem seleção (clique num objeto antes)");
                        return;
                    }
                    print("COR: " + ponte.aplicar_cor(ponte.chave, modelData.valor));
                }
            }
        }
    }
}
