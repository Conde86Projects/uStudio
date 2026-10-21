import QtQuick 2.15
import Lomiri.Components 1.3

Page {
    id: loginPage

    header: PageHeader {
        title: i18n.tr("Entrar")
    }

    Column {
        spacing: units.gu(2)

        TextField {
            id: emailField
            placeholderText: i18n.tr("E-mail")
        }

        Button {
            id: enterButton
            text: i18n.tr("Entrar")
            color: theme.palette.normal.positive
            enabled: true
            onClicked: pageStack.push(Qt.resolvedUrl("HomePage.qml"))
        }
    }
}
