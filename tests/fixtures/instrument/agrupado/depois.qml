import QtQuick 2.15

Column {
    id: form
    objectName: "ja-tem"
    anchors {
        left: parent.left
        margins: units.gu(2)
    }
    spacing: units.gu(2)

    Button {
        objectName: "us:agrupado.qml#2";
        text: "Ok"
    }
}
