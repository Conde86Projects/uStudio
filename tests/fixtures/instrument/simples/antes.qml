import QtQuick 2.15
import Lomiri.Components 1.3

Page {
    id: loginPage

    header: PageHeader {
        title: "Entrar"
    }

    Column {
        id: form
        spacing: units.gu(2)

        TextField {
            id: emailField
            placeholderText: "E-mail"
        }

        Button {
            id: enterButton
            text: "Entrar"
            onClicked: print("entrar")
        }
    }
}
