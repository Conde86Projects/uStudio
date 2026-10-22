//! Ponte Rust↔QML da T7 (protótipo cxx-qt, modo Qt 5).
//!
//! `Ponte`: propriedade `texto`, sinal `tocada` e método `atualizar()` (T7),
//! mais `pagina`/`rotulo`/`chave`/`esperado` e `descrever()` (T8: seleção).

use core::pin::Pin;

use crate::stage::PRONTO;

#[cxx_qt::bridge]
pub mod ponte {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        /// Texto das propriedades e do retorno de `descrever`.
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        /// QObject criado em Rust, visível no QML como `Ponte`.
        #[qobject]
        #[qml_element]
        #[qproperty(QString, texto)]
        #[qproperty(i32, contador)]
        /// URL `file://` do `Host.qml` instrumentado (o `Loader` carrega).
        #[qproperty(QString, pagina)]
        /// Rótulo da seleção (`id · Tipo · arquivo:linha`).
        #[qproperty(QString, rotulo)]
        /// Chave do auto-clique (`""` = sem teste).
        #[qproperty(QString, chave)]
        /// Rótulo esperado do auto-clique.
        #[qproperty(QString, esperado)]
        type Ponte = super::PonteRust;

        /// Emitido a cada clique tratado no Rust.
        #[qsignal]
        fn tocada(self: Pin<&mut Ponte>);

        /// Troca `texto` e emite `tocada`.
        #[qinvokable]
        fn atualizar(self: Pin<&mut Self>);

        /// Resolve a chave `us:Arq.qml#n` no mapa do staging.
        #[qinvokable]
        fn descrever(self: Pin<&mut Self>, chave: QString) -> QString;
    }
}

use cxx_qt_lib::QString;

/// Implementação Rust do `Ponte` (estado extra em tipos Rust, se precisar).
pub struct PonteRust {
    contador: i32,
    texto: QString,
    pagina: QString,
    rotulo: QString,
    chave: QString,
    esperado: QString,
}

impl Default for PonteRust {
    fn default() -> Self {
        let (pagina, rotulo, chave, esperado) = match PRONTO.get() {
            Some(pronto) => (
                QString::from(&format!("file://{}/Host.qml", crate::stage::DESTINO)),
                QString::from(""),
                QString::from(&pronto.chave),
                QString::from(&pronto.esperado),
            ),
            None => (
                QString::from(""),
                QString::from(""),
                QString::from(""),
                QString::from(""),
            ),
        };
        PonteRust {
            contador: 0,
            texto: QString::from(""),
            pagina,
            rotulo,
            chave,
            esperado,
        }
    }
}

impl ponte::Ponte {
    /// Rótulo da chave no mapa do staging (`"? · ? · ?:?"` se falhar).
    pub fn descrever(self: Pin<&mut Self>, chave: QString) -> QString {
        let achado = PRONTO
            .get()
            .and_then(|pronto| pronto.mapa.get(&String::from(&chave)));
        match achado {
            Some(rotulo) => QString::from(rotulo),
            None => QString::from("? · ? · ?:?"),
        }
    }

    /// Conta o clique, atualiza `texto` e avisa o QML.
    pub fn atualizar(mut self: Pin<&mut Self>) {
        let proximo = self.contador() + 1;
        self.as_mut().set_contador(proximo);
        self.as_mut()
            .set_texto(QString::from(&format!("Clique {proximo} tratado no Rust!")));
        self.as_mut().tocada();
    }
}
