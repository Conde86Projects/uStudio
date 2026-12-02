import QtQuick 2.15
// Miniatura fiel de mentira: prova que o Loader do nó monta de verdade.
Rectangle {
    color: "#123456"
    Text {
        anchors.centerIn: parent
        text: "fiel"
        color: "white"
    }
    // Peça clicável marcada (como a cópia instrumentada): ganha a alça no mapa.
    Item {
        objectName: "us:A.qml#2"
        x: 20
        y: 40
        width: 60
        height: 20
    }
    // Cabeçalho com Actions: "Sobre" (a 0) e outra de mesmo texto (a 1) casam pela identidade da Action; a "Sair" não
    // tem botão (vai no menu …). A da leading (sem `leadingActionBar` na cena) vem com outro texto e casa pelo ícone.
    Item {
        objectName: "us:A.qml#9"
        x: 0
        y: 0
        width: 168
        height: 40
        property var trailingActionBar: ({ actions: [ac0, ac1, ac2] })
        property var ac0: ({ text: "Sobre", iconName: "info" })
        property var ac1: ({ text: "Sobre", iconName: "info" })
        property var ac2: ({ text: "Sair", iconName: "back" })
        property var ac3: ({ text: "Traduzido", iconName: "star" })
        Item { x: 110; width: 40; height: 40; property var action: parent.ac0 }
        Item { x: 70; width: 40; height: 40; property var action: parent.ac1 }
        Item { x: 10; width: 40; height: 40; property var action: parent.ac3 }
    }
}
