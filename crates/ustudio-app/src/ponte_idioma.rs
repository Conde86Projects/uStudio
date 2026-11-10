//! Ponte do idioma da interface: `Idioma.tr("Páginas")` no QML traduz pelo
//! idioma ativo (`localidade`). Objeto único (singleton): sem estado próprio.

use cxx_qt_lib::QString;

#[cxx_qt::bridge]
pub mod ponte_idioma {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        type Idioma = super::IdiomaRust;

        /// O texto no idioma ativo (sem tradução, como está).
        #[qinvokable]
        fn tr(self: &Idioma, texto: &QString) -> QString;

        /// Mensagem do núcleo (erro, aviso, estado) no idioma ativo, por
        /// molde: só para mostrar; o QML compara sempre o texto original.
        #[qinvokable]
        fn msg(self: &Idioma, texto: &QString) -> QString;

        /// Idioma ativo (`pt-BR` ou `en`).
        #[qinvokable]
        fn atual(self: &Idioma) -> QString;
    }
}

#[derive(Default)]
pub struct IdiomaRust;

impl crate::ponte_idioma::ponte_idioma::Idioma {
    pub fn tr(&self, texto: &QString) -> QString {
        QString::from(&crate::localidade::tr(&String::from(texto)))
    }

    pub fn msg(&self, texto: &QString) -> QString {
        QString::from(&crate::localidade::msg(&String::from(texto)))
    }

    pub fn atual(&self) -> QString {
        QString::from(crate::localidade::idioma_ativo())
    }
}
