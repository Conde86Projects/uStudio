import Lomiri.Components 1.3

Page {
    Column {
        id: coluna
        Button {
            id: entrar
            text: i18n.tr("Entrar")
            onClicked: {
                pageStack.push(Qt.resolvedUrl("HomePage.qml"))
                print("fui")
            }
        }
    }
}
