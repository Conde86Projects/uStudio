import QtQuick 2.15
import Lomiri.Components 1.3

// Página de exemplo da T6: MainView, Page, PageHeader, Column,
// TextField e Button com os componentes Lomiri reais.
// Janela 47 x 104 gu (proporção do Fairphone 5 em largura de N5).
MainView {
    id: root
    objectName: "mainView"
    applicationName: "ustudio.sample"
    width: units.gu(47)
    height: units.gu(104)
    theme.name: "Lomiri.Components.Themes.SuruDark"

    PageStack {
        id: pageStack
        anchors.fill: parent
        Component.onCompleted: pageStack.push(Qt.resolvedUrl("pages/LoginPage.qml"))
    }
}
