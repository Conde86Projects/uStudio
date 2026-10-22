import Lomiri.Components 1.3

Page {
    Column {
        id: coluna
        Button {
            id: confirmar
            text: i18n.tr("Entrar")
            onClicked: print(confirmar.text)
            function ajuda(entrar) {
                return entrar + "!"
            }
        }
    }
}
