import Lomiri.Components 1.3

Page {
    Column {
        id: coluna
        Button {
            id: entrar
            text: i18n.tr("Entrar")
            onClicked: print(entrar.text)
            function ajuda(entrar) {
                return entrar + "!"
            }
        }
    }
}
