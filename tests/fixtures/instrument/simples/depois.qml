import QtQuick 2.15
import Lomiri.Components 1.3

Page {
    objectName: "us:simples.qml#0";
    id: loginPage

    header: PageHeader {
        objectName: "us:simples.qml#1";
        title: "Entrar"
    }

    Column {
        objectName: "us:simples.qml#2";
        id: form
        spacing: units.gu(2)

        TextField {
            objectName: "us:simples.qml#3";
            id: emailField
            placeholderText: "E-mail"
        }

        Button {
            objectName: "us:simples.qml#4";
            id: enterButton
            text: "Entrar"
            onClicked: print("entrar")
        }
    }
}
