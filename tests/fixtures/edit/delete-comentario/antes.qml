import Lomiri.Components 1.3

Page {
    Column {
        id: coluna
        // Botão principal.
        // Abre a próxima página.
        Button {
            id: entrar
            text: i18n.tr("Entrar")
        }
        Button {
            id: outro
        }
    }
}
