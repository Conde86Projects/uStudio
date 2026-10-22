//! Ponte Rust↔QML da T7 (protótipo cxx-qt, modo Qt 5).
//!
//! `Ponte`: propriedade `texto`, sinal `tocada` e método `atualizar()`.

use core::pin::Pin;

#[cxx_qt::bridge]
pub mod ponte {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        /// Texto da propriedade `texto`.
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        /// QObject criado em Rust, visível no QML como `Ponte`.
        #[qobject]
        #[qml_element]
        #[qproperty(QString, texto)]
        #[qproperty(i32, contador)]
        type Ponte = super::PonteRust;

        /// Emitido a cada clique tratado no Rust.
        #[qsignal]
        fn tocada(self: Pin<&mut Ponte>);

        /// Troca `texto` e emite `tocada`.
        #[qinvokable]
        fn atualizar(self: Pin<&mut Self>);
    }
}

use cxx_qt_lib::QString;

/// Implementação Rust do `Ponte` (estado extra em tipos Rust, se precisar).
#[derive(Default)]
pub struct PonteRust {
    contador: i32,
    texto: QString,
}

impl ponte::Ponte {
    /// Conta o clique, atualiza `texto` e avisa o QML.
    pub fn atualizar(mut self: Pin<&mut Self>) {
        let proximo = self.contador() + 1;
        self.as_mut().set_contador(proximo);
        self.as_mut()
            .set_texto(QString::from(&format!("Clique {proximo} tratado no Rust!")));
        self.as_mut().tocada();
    }
}
