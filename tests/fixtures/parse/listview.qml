import QtQuick 2.15
import Lomiri.Components 1.3

Page {
    id: listPage

    ListView {
        id: lista
        anchors.fill: parent
        model: ["Um", "Dois"]
        delegate: ListItem {
            ListItemLayout {
                title.text: modelData
            }
        }
    }
}
