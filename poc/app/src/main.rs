//! Binário da T7: abre a janela QML com a ponte Rust registrada.

pub mod bridge;

use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QQmlEngine, QUrl};
use std::pin::Pin;

fn main() {
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();

    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from(
            "qrc:/qt/qml/com/ustudio/ponte/qml/main.qml",
        ));
    }
    if let Some(engine) = engine.as_mut() {
        let engine: Pin<&mut QQmlEngine> = engine.upcast_pin();
        engine
            .on_quit(|_| {
                println!("QML saiu; fechando.");
            })
            .release();
    }
    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
