import QtQuick 2.15
import com.ustudio.app 1.0

// Escolha entre opções (versão do UT, tema, aparelho…): botões planos lado
// a lado que quebram linha; a escolhida fica com borda e texto em laranja.
// `opcoes`: lista de `{ valor, nome }`; `valor`: o escolhido.
Flow {
    id: escolha
    // Tema Global: a única fonte de tokens da ferramenta.
    Estilo {
        id: estilo
    }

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
            color: ativa ? estilo.selecao : (toque.containsMouse ? estilo.superficie : "transparent")
            border.color: ativa ? estilo.acento : estilo.bordaCampo

            Text {
                id: nomeOpcao
                anchors.centerIn: parent
                text: Idioma.tr(modelData.nome)
                color: parent.ativa ? estilo.textoForte : estilo.texto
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
