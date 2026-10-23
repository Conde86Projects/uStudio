//! Ponte Rust↔QML do Designer (M2): `Ponte` com a página e a versão.
//!
//! T27: só o necessário para abrir a amostra (seleção chega na T29).

#[cxx_qt::bridge]
pub mod ponte {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        /// Texto das propriedades.
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        /// QObject criado em Rust, visível no QML como `Ponte`.
        #[qobject]
        #[qml_element]
        /// URL `file://` do `Host.qml` instrumentado (o `Loader` carrega).
        #[qproperty(QString, pagina)]
        /// Versão do staging (`v<N>`); a casca recarrega quando muda.
        #[qproperty(i32, versao)]
        type Ponte = super::PonteRust;
    }
}

use cxx_qt_lib::QString;

/// Implementação Rust do `Ponte`.
pub struct PonteRust {
    pagina: QString,
    versao: i32,
}

impl Default for PonteRust {
    fn default() -> Self {
        let (pagina, versao) = match crate::stage::PRONTO.get().and_then(|m| m.lock().ok()) {
            // Sem pagina_url() aqui: o guarda já está preso (Mutex não
            // é reentrante; travar de novo no mesmo fio = deadlock).
            Some(estado) => (
                QString::from(&format!(
                    "file://{}/v{}/Host.qml",
                    crate::stage::DESTINO,
                    estado.versao
                )),
                estado.versao as i32,
            ),
            None => (QString::from(""), 0),
        };
        PonteRust { pagina, versao }
    }
}

impl ponte::Ponte {}
