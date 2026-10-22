//! Binário da T7/T8: abre a janela QML com a ponte Rust registrada.
//!
//! Na T8 o `main` faz o staging antes de subir o motor: copia o app para
//! `/tmp/ustudio-canvas`, instrumenta os `.qml` (`objectName`) e gera o
//! `Host.qml`. Modo por ambiente: `USTUDIO_MODO` (`sample`|`udecibel`),
//! `USTUDIO_LOADER` (`on`|`off`), `USTUDIO_TEST_CLICK` (`id`, `*` ou vazio)
//! e `USTUDIO_TEMA` (`SuruDark`|`Ambiance`).

pub mod bridge;
mod stage;

use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QQmlEngine, QUrl};
use std::pin::Pin;

use crate::stage::PRONTO;

fn main() {
    let modo = std::env::var("USTUDIO_MODO").unwrap_or_else(|_| "sample".to_string());
    let loader = std::env::var("USTUDIO_LOADER").unwrap_or_else(|_| "on".to_string());
    let teste = std::env::var("USTUDIO_TEST_CLICK").unwrap_or_default();
    let tema = std::env::var("USTUDIO_TEMA").unwrap_or_else(|_| "SuruDark".to_string());
    match stage::preparar(&modo, &loader, &teste, &tema) {
        Ok(pronto) => {
            if let Some(extra) = &pronto.import_extra {
                // Caminho de import do stub AudioBridge (só udecibel + on).
                std::env::set_var("QML2_IMPORT_PATH", extra);
            }
            if PRONTO.set(pronto).is_err() {
                eprintln!("staging duplicado (ignorado)");
            }
        }
        Err(e) => {
            eprintln!("staging falhou: {e}");
            std::process::exit(1);
        }
    }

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
