//! Binário do Designer (M2): abre a janela QML com a ponte Rust registrada.
//!
//! T27: abre a amostra no canvas. Abrir projeto chega na T28; os modos de
//! teste por ambiente (`USTUDIO_TEST_*`) ficam no POC.

pub mod ambiente;
pub mod bridge;
pub mod notificacoes;
pub mod configuracao;
pub mod console;
pub mod dispositivos;
mod observar;
pub mod estilo;
pub mod localidade;
pub mod recentes;
mod ponte_amb;
mod ponte_inicio;
mod ponte_conf;
mod ponte_cons;
mod ponte_disp;
pub mod processos;
pub mod projeto;
mod rodar;
mod empacotar;
mod sessao;
mod stage;

use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QQmlEngine, QUrl};
use std::pin::Pin;

/// Destino do boot: pasta explícita cai no canvas; sem pasta, na T1.
#[derive(Debug, PartialEq)]
enum DestinoBoot {
    Pasta(std::path::PathBuf),
    Inicio,
}

/// Primeira não-flag (`--x`) é a pasta; só flags ou nada cai na T1.
fn decidir_boot(args: &[String]) -> DestinoBoot {
    match args.iter().skip(1).find(|a| !a.starts_with("--")) {
        Some(pasta) => DestinoBoot::Pasta(std::path::PathBuf::from(pasta)),
        None => DestinoBoot::Inicio,
    }
}

fn main() {
    let pasta = match decidir_boot(&std::env::args().collect::<Vec<_>>()) {
        DestinoBoot::Pasta(pasta) => pasta,
        DestinoBoot::Inicio => return ligar(),
    };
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

#[cfg(test)]
mod testes {
    /// M8.4: sem pasta cai na T1; pasta explícita vai ao canvas.
    #[test]
    fn boot_sem_pasta_cai_na_t1() {
        let prog = |resto: &[&str]| {
            std::iter::once("ustudio-app")
                .chain(resto.iter().copied())
                .map(String::from)
                .collect::<Vec<_>>()
        };
        assert_eq!(super::decidir_boot(&prog(&[])), super::DestinoBoot::Inicio);
        assert_eq!(
            super::decidir_boot(&prog(&["/casa/MeuApp"])),
            super::DestinoBoot::Pasta(std::path::PathBuf::from("/casa/MeuApp"))
        );
    }

    /// M8.4: flags (`--captura`, `--tamanho`) não são pasta; pasta vale em
    /// qualquer posição.
    #[test]
    fn boot_flags_nao_sao_pasta() {
        let prog = |resto: &[&str]| {
            std::iter::once("ustudio-app")
                .chain(resto.iter().copied())
                .map(String::from)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            super::decidir_boot(&prog(&["--tamanho=1280x800", "--captura=/tmp/b.png"])),
            super::DestinoBoot::Inicio
        );
        assert_eq!(
            super::decidir_boot(&prog(&["--captura=/tmp/b.png", "/casa/MeuApp"])),
            super::DestinoBoot::Pasta(std::path::PathBuf::from("/casa/MeuApp"))
        );
    }
}
