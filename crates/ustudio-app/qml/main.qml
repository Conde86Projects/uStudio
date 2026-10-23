import QtQuick 2.15
import QtQuick.Window 2.15
import com.ustudio.app 1.0

// Casca do Designer (T27): janela com o `Host.qml` instrumentado num
// `Loader`. Painéis e seleção chegam nas próximas tarefas.
Window {
    id: janela
    visible: true
    title: "uStudio"
    width: 800
    height: 1200

    Ponte {
        id: ponte
    }

    // A URL muda a cada versão (v1, v2, …): recarrega do disco sem
    // depender de limpar o cache do motor (ausente no cxx-qt 0.10).
    property string fonte: ""
    Component.onCompleted: {
        fonte = ponte.pagina;
    }

    Connections {
        target: ponte
        // Passa por "" para o Loader largar a versão velha (sem quebrar o
        // `source: fonte`: nunca atribuir ao `source` direto, senão o
        // vínculo morre e o canvas fica preto).
        function onPaginaChanged() {
            fonte = "";
            Qt.callLater(function() { fonte = ponte.pagina; });
        }
    }

    Text {
        anchors.centerIn: parent
        visible: ponte.erro_inicial !== ""
        text: ponte.erro_inicial
        color: "red"
        wrapMode: Text.Wrap
        width: parent.width - 40
    }

    Row {
        anchors.fill: parent
        visible: ponte.erro_inicial === ""

        Column {
            id: esquerda
            width: 220
            height: parent.height

            Paginas {
                id: lista
                width: parent.width
                ponte: ponte
            }

            Arvore {
                width: parent.width
                height: parent.height - lista.height
                ponte: ponte
                camada: camada
            }
        }

        Column {
            width: parent.width - lista.width
            height: parent.height

            Item {
                id: area
                width: parent.width
                height: parent.height - faixa.height

                Loader {
                    id: carregador
                    anchors.fill: parent
                    source: fonte
                    onLoaded: {
                        camada.alvo = carregador.item;
                    }
                }

                SelectionLayer {
                    id: camada
                    anchors.fill: parent
                    ponte: ponte
                }
            }

            Text {
                id: faixa
                width: parent.width
                text: camada.mensagem
                elide: Text.ElideRight
                color: "white"
            }
        }
    }
}
