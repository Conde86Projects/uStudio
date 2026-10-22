import Lomiri.Components 1.3

Page {
    Column {
        id: coluna
        Button {
            id: button1
            text: i18n.tr("Botão")
        }

        TextField {
            id: emailField
            placeholderText: i18n.tr("E-mail")
        }
        Button {
            id: entrar
            text: i18n.tr("Entrar")
        }
    }
}
