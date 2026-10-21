import QtQuick 2.15
import Lomiri.Components 1.3

// Página de login do app.
Page {
    /* Cabeçalho com o título. */
    header: PageHeader {
        title: i18n.tr("Entrar") // texto do header
    }

    Column {
        Button {
            id: enterButton
            text: i18n.tr("Entrar")
            color: "#E95420" // laranja da marca
            onClicked: {
                pageStack.push(Qt.resolvedUrl("HomePage.qml"))
            }
        }
    }
}
