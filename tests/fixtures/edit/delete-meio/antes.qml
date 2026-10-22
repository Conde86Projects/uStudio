import Lomiri.Components 1.3

Page {
    Column {
        id: coluna
        TextField {
            id: emailField
        }

        Button {
            id: meio
            text: i18n.tr("Meio")
        }

        Button {
            id: fim
        }
    }
}
