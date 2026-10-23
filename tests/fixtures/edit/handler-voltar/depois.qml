import Lomiri.Components 1.3

Page {
    Column {
        id: coluna
        Button {
            id: voltar
            text: i18n.tr("Voltar")
            onClicked: {
                pageStack.pop()
            }
        }
    }
}
