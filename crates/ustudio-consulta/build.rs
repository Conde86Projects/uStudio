use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("com.ustudio.consulta").qml_file(
        "qml/Consulta.qml",
    ))
    .files(["src/bridge.rs"])
    .build();
}
