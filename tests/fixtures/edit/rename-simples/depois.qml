import Lomiri.Components 1.3

Page {
    id: pagina
    Column {
        id: coluna
        TextField {
            id: campoEmail
            placeholderText: i18n.tr("E-mail")
            width: pagina.width
        }
        Button {
            id: entrar
            text: i18n.tr("Entrar")
            onClicked: print(campoEmail.text)
        }
    }
}
