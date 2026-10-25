//! Binário do Designer (M2): abre a janela QML com a ponte Rust registrada.
//!
//! T27: abre a amostra no canvas. Abrir projeto chega na T28; os modos de
//! teste por ambiente (`USTUDIO_TEST_*`) ficam no POC.

pub mod ambiente;
pub mod bridge;
pub mod configuracao;
pub mod console;
pub mod dispositivos;
mod observar;
pub mod recentes;
mod ponte_amb;
mod ponte_inicio;
mod ponte_conf;
mod ponte_cons;
mod ponte_disp;
pub mod projeto;
mod rodar;
mod sessao;
mod stage;

use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QQmlEngine, QUrl};
use std::pin::Pin;

/// Amostra aberta sem argumento (`poc/canvas/sample`, raiz do projeto).
const AMOSTRA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../poc/canvas/sample");

fn main() {
    let pasta = std::env::args()
        .nth(1)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(AMOSTRA));
    match crate::projeto::abrir(&pasta) {
        Err(e) => {
            eprintln!("{e}");
            crate::bridge::definir_erro_inicial(&e);
        }
        Ok(projeto) => {
            let Some(pagina) = projeto.home.or_else(|| projeto.paginas.first().cloned()) else {
                let e = "sem páginas em qml/pages".to_string();
                eprintln!("{e}");
                crate::bridge::definir_erro_inicial(&e);
                return ligar();
            };
            let pagina = format!("qml/pages/{pagina}");
            if let Err(e) = stage::preparar(&pasta.join("qml"), &pagina) {
                eprintln!("staging falhou: {e}");
                std::process::exit(1);
            }
        }
    }
    ligar();
}

/// Sobe o motor com a casca (`main.qml` registra `Ponte`).
fn ligar() {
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
