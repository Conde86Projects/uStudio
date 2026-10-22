import Lomiri.Components 1.3

Page {
    Column {
        id: coluna
        TextField {
            id: emailField
            placeholderText: i18n.tr("E-mail")
        }

        Button {
            id: button1
            text: i18n.tr("Botão")
        }

        // Entrar no app
        Button {
            id: entrar
            text: i18n.tr("Entrar")
        }
    }
}
