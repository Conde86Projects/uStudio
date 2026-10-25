import QtQuick 2.15

// Escolha entre opções (versão do UT, tema, aparelho…): botões planos lado
// a lado que quebram linha; a escolhida fica com borda e texto azuis.
// `opcoes`: lista de `{ valor, nome }`; `valor`: o escolhido.
Flow {
    id: escolha
    property var opcoes: []
    property string valor: ""
    signal escolhido(string valor)

    spacing: 6

    Repeater {
        model: escolha.opcoes
        delegate: Rectangle {
            property bool ativa: modelData.valor === escolha.valor
            width: nomeOpcao.implicitWidth + 20
            height: 28
            radius: 4
            color: ativa ? "#26394f" : (toque.containsMouse ? "#333333" : "transparent")
            border.color: ativa ? "#6cb2ff" : "#444444"

            Text {
                id: nomeOpcao
                anchors.centerIn: parent
                text: modelData.nome
                color: parent.ativa ? "#6cb2ff" : "#e6e6e6"
            }
            MouseArea {
                id: toque
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    escolha.valor = modelData.valor;
                    escolha.escolhido(modelData.valor);
                }
            }
        }
    }
}
