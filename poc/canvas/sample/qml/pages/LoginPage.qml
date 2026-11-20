import QtQuick 2.12
import Lomiri.Components 1.3
import Lomiri.Components.Themes 1.3

Page {
    id: loginPage

    header: PageHeader {
        title: i18n.tr("Inicio")
    }

    Column {
        id: form
        anchors {
            left: parent.left
            right: parent.right
            top: loginPage.header.bottom
            margins: units.gu(2)
        }
        spacing: units.gu(2)

        TextField {
            id: emailField
            width: parent.width
            placeholderText: i18n.tr("E-mail")
            color: "#000000"
            horizontalAlignment: TextInput.AlignLeft
            theme: ThemeSettings {
                name: parentTheme.name
                palette: Palette {
                    normal.baseText: "#000000"
                }
            }
            StyleHints {
                backgroundColor: "#ffffff"
            }
        }

        Button {
            id: enterButton
            width: parent.width
            text: i18n.tr("Entrar")
            color: theme.palette.normal.positive
            opacity: 1
            iconPosition: "right"
            onClicked: print("entrar:", emailField.text)
        }

    }
}
