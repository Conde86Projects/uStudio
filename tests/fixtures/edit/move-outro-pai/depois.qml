import Lomiri.Components 1.3

Page {
    Column {
        id: origem
    }
    Column {
        id: destino
        Button {
            id: b1
            text: i18n.tr("Um")
        }

        Button {
            id: b2
            text: i18n.tr("Dois")
        }
    }
}
