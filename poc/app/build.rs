use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(
        QmlModule::new("com.ustudio.ponte")
            .qml_file("qml/main.qml")
            .qml_file("qml/SelectionLayer.qml")
            .qml_file("qml/ColorPanel.qml")
            .qml_file("qml/Palette.qml"),
    )
    .files(["src/bridge.rs"])
    .build();
}
