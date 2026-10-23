//! Binário do Designer (M2): abre a janela QML com a ponte Rust registrada.
//!
//! T27: abre a amostra no canvas. Abrir projeto chega na T28; os modos de
//! teste por ambiente (`USTUDIO_TEST_*`) ficam no POC.

pub mod bridge;
mod stage;

use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QQmlEngine, QUrl};
use std::pin::Pin;

/// Amostra aberta na T27 (`poc/canvas/sample/qml`).
const AMOSTRA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../poc/canvas/sample/qml");
/// Página inicial da amostra, relativa à versão do staging.
const PAGINA: &str = "qml/pages/LoginPage.qml";

fn main() {
    if let Err(e) = stage::preparar(std::path::Path::new(AMOSTRA), PAGINA) {
        eprintln!("staging falhou: {e}");
        std::process::exit(1);
    }
    println!(
        "canvas {} (v{})",
        stage::pagina_url(),
        stage::versao_atual()
    );

    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();

    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/com/ustudio/app/qml/main.qml"));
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
