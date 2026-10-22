import Lomiri.Components 1.3

Page {
    Button {
        id: entrar
        text: i18n.tr("Entrar")
        color: theme.palette.normal.positive // laranja da marca
        onClicked: pageStack.push(Qt.resolvedUrl("HomePage.qml"))
    }
}
