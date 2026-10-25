//! Ponte do início (T1, #38): lista e poda os projetos recentes.

use core::pin::Pin;

use cxx_qt_lib::QString;

/// Ponte do início (T1).
#[cxx_qt::bridge]
pub mod ponte_inicio {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        /// Texto das respostas.
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        /// QObject criado em Rust, visível no QML como `PonteInicio`.
        #[qobject]
        #[qml_element]
        type PonteInicio = super::PonteInicioRust;

        /// Recentes (`"caminho|nome|existe(0/1)"`, um por linha).
        #[qinvokable]
        fn recentes(self: Pin<&mut Self>) -> QString;

        /// Poda os inválidos (`"ok|N removidos"`).
        #[qinvokable]
        fn podar(self: Pin<&mut Self>) -> QString;
    }
}

/// Implementação Rust do `PonteInicio` (sem estado: lê o disco a cada chamada).
#[derive(Default)]
pub struct PonteInicioRust;

impl crate::ponte_inicio::ponte_inicio::PonteInicio {
    /// Recentes (`"caminho|nome|existe(0/1)"`, um por linha).
    pub fn recentes(self: Pin<&mut Self>) -> QString {
        let linhas: Vec<String> = crate::recentes::carregar()
            .iter()
            .map(|c| {
                format!(
                    "{}|{}|{}",
                    c.replace('|', "/"),
                    crate::recentes::nome_de(c),
                    if crate::recentes::existe(c) { "1" } else { "0" }
                )
            })
            .collect();
        QString::from(&linhas.join("\n"))
    }

    /// Poda os inválidos (`"ok|N removidos"`).
    pub fn podar(self: Pin<&mut Self>) -> QString {
        let saidos = crate::recentes::podar();
        QString::from(&format!("ok|{saidos} removidos"))
    }
}
