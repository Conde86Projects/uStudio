import QtQuick 2.15
import QtQuick.Window 2.15
import Lomiri.Components 1.3
import com.ustudio.ponte 1.0

Window {
    id: janela
    visible: true
    title: "uStudio Ponte"
    width: units.gu(47)
    height: units.gu(80)
    Component.onCompleted: print("QML CARREGOU gu1px=" + units.gu(1))

    MainView {
        id: root
        anchors.fill: parent
        applicationName: "ustudio.ponte"

    Page {
        id: pagina

        header: PageHeader {
            title: i18n.tr("Ponte Rust")
        }

        Column {
            id: coluna
            anchors {
                left: parent.left
                right: parent.right
                top: parent.top
                margins: units.gu(2)
            }
            spacing: units.gu(2)

            Label {
                id: saida
                width: parent.width
                wrapMode: Text.Wrap
                text: ponte.texto
            }

            Button {
                id: botao
                width: parent.width
                text: i18n.tr("Chamar Rust")
                onClicked: ponte.atualizar()
            }
        }
    }

    Ponte {
        id: ponte
        texto: i18n.tr("Toque no botão.")
        onTocada: print("sinal tocada do Rust")
    }
    }
}
