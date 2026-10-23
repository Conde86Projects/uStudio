//! Ponte Rust↔QML da consulta (#10 prototipou, #11 oficializou).
//!
//! Expõe `PonteConsulta` com `consultar(numero)`: `"ok|nome|original|
//! julgamento|yin,yang,…"` (linhas da base ao topo) ou `"erro: …"`.
//! O formato em pipe é detalhe interno da ponte, não vocabulário.

#[cxx_qt::bridge]
pub mod ponte_consulta {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        /// Texto do protocolo.
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        /// QObject criado em Rust, visível no QML como `PonteConsulta`.
        #[qobject]
        #[qml_element]
        type PonteConsulta = super::PonteConsultaRust;

        /// Hexagrama pelo número (`"ok|…"` ou `"erro: …"`).
        #[qinvokable]
        fn consultar(self: Pin<&mut Self>, numero: i32) -> QString;
    }
}

/// Caminho do dataset no checkout (lê do disco a cada chamada).
pub const ARQUIVO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../consulta/hexagramas.toml"
);

/// Implementação Rust do `PonteConsulta` (sem estado: só lê o dataset).
#[derive(Default)]
pub struct PonteConsultaRust;

use core::pin::Pin;

impl ponte_consulta::PonteConsulta {
    /// Consulta o hexagrama (`"ok|nome|original|julgamento|linhas"`).
    pub fn consultar(mut self: Pin<&mut Self>, numero: i32) -> cxx_qt_lib::QString {
        let _ = &mut self;
        match crate::carregar(std::path::Path::new(ARQUIVO)) {
            Err(e) => cxx_qt_lib::QString::from(&format!("erro: {e}")),
            Ok(lista) => match crate::consultar(&lista, numero) {
                None => cxx_qt_lib::QString::from(&format!(
                    "erro: sem hexagrama {numero} (1–64)"
                )),
                Some(h) => cxx_qt_lib::QString::from(&crate::protocolo(h)),
            },
        }
    }
}
