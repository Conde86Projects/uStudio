import QtQuick 2.15

Item {
    id: cartao
    property string titulo: "Olá"
    property color fundo: "#336699"
    property bool ativo: true
    property int vezes: 2
    property real peso: 1.5
    property var livre: 1
    property alias texto: etiqueta.text
    property string semPadrao

    Text {
        id: etiqueta
        property string interna: "x"
    }
}
