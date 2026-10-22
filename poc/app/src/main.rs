//! Binário da T7/T8: abre a janela QML com a ponte Rust registrada.
//!
//! Na T8 o `main` faz o staging antes de subir o motor: copia o app para
//! `/tmp/ustudio-canvas`, instrumenta os `.qml` (`objectName`) e gera o
//! `Host.qml`. Modo por ambiente: `USTUDIO_MODO` (`sample`|`udecibel`),
//! `USTUDIO_LOADER` (`on`|`off`), `USTUDIO_TEST_CLICK` (`id`, `*` ou vazio),
//! `USTUDIO_TEST_COR` (`<valor>[,desfaz]`, vazio = sem teste de cor),
//! `USTUDIO_TEST_SOLTAR` (`<id-pai>,<indice>`, vazio = sem teste)
//! e `USTUDIO_TEMA` (`SuruDark`|`Ambiance`).

pub mod bridge;
mod stage;
mod watch;

use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QQmlEngine, QUrl};
use std::pin::Pin;

fn main() {
    let modo = std::env::var("USTUDIO_MODO").unwrap_or_else(|_| "sample".to_string());
    let loader = std::env::var("USTUDIO_LOADER").unwrap_or_else(|_| "on".to_string());
    let teste = std::env::var("USTUDIO_TEST_CLICK").unwrap_or_default();
    let tema = std::env::var("USTUDIO_TEMA").unwrap_or_else(|_| "SuruDark".to_string());
    let teste_cor_env = std::env::var("USTUDIO_TEST_COR").unwrap_or_default();
    let (teste_cor, teste_desfaz) = match teste_cor_env.split_once(',') {
        Some((cor, resto)) => (cor.to_string(), resto.trim() == "desfaz"),
        None => (teste_cor_env, false),
    };
    let teste_soltar = std::env::var("USTUDIO_TEST_SOLTAR").unwrap_or_default();
    if let Err(e) = stage::preparar(
        &modo,
        &loader,
        &teste,
        &tema,
        &teste_cor,
        teste_desfaz,
        &teste_soltar,
    ) {
        eprintln!("staging falhou: {e}");
        std::process::exit(1);
    }

    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();

    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/com/ustudio/ponte/qml/main.qml"));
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
