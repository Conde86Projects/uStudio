import Lomiri.Components 1.3

Page {
    Column {
        id: coluna
        Button {
            id: entrar
            text: i18n.tr("Entrar")
        }

        // Nome do usuário
        TextField {
            id: emailField
            placeholderText: i18n.tr("E-mail")
        }
    }
}
