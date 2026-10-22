import Lomiri.Components 1.3

Page {
    Column {
        id: coluna
        TextField {
            id: emailField
            placeholderText: i18n.tr("E-mail")
            onClicked: {
                pageStack.push(Qt.resolvedUrl("HomePage.qml"))
            }
        }
    }
}
