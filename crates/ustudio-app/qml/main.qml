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
        function onPaginaChanged() {
            carregador.source = "";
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

        Paginas {
            id: lista
            height: parent.height
            ponte: ponte
        }

        Loader {
            id: carregador
            width: parent.width - lista.width
            height: parent.height
            source: fonte
        }
    }
}
