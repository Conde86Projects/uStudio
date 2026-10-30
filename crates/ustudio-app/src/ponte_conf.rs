//! Ponte das Configurações (T7): lê e grava `config.toml`.

use core::pin::Pin;

use cxx_qt_lib::QString;

/// Ponte das Configurações (T7).
#[cxx_qt::bridge]
pub mod ponte_conf {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        /// Texto das respostas.
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        /// QObject criado em Rust, visível no QML como `PonteConfig`.
        #[qobject]
        #[qml_element]
        type PonteConfig = super::PonteConfigRust;

        /// Tudo (`"chave|valor"`, um por linha).
        #[qinvokable]
        fn ler(self: Pin<&mut Self>) -> QString;

        /// Troca e grava (`"ok"` ou `"erro: …"`).
        #[qinvokable]
        fn definir(self: Pin<&mut Self>, chave: QString, valor: QString) -> QString;

        /// Um campo (`valor`, `""` quando ausente, `"erro: …"` se falhar).
        #[qinvokable]
        fn valor(self: Pin<&mut Self>, chave: QString) -> QString;
    }
}

/// Implementação Rust do `PonteConfig` (sem estado: lê o disco a cada chamada).
#[derive(Default)]
pub struct PonteConfigRust;

impl crate::ponte_conf::ponte_conf::PonteConfig {
    /// Tudo (`"chave|valor"`, um por linha).
    pub fn ler(self: Pin<&mut Self>) -> QString {
        match crate::configuracao::carregar() {
            Ok(cfg) => {
                let linhas: Vec<String> = crate::configuracao::CHAVES
                    .iter()
                    .map(|c| {
                        format!(
                            "{c}|{}",
                            crate::configuracao::valor_da(&cfg, c).unwrap_or_default()
                        )
                    })
                    .collect();
                QString::from(&linhas.join("\n"))
            }
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Um campo (`valor`, `""` quando ausente, `"erro: …"` se falhar).
    pub fn valor(self: Pin<&mut Self>, chave: QString) -> QString {
        let caminho = match crate::configuracao::caminho() {
            Ok(c) => c,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        match crate::configuracao::valor_em(&caminho, &String::from(&chave)) {
            Ok(v) => QString::from(&v),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }

    /// Troca e grava (`"ok"` ou `"erro: …"`). `idioma` ainda reestagia
    /// a sessão (M26.2): inválido não grava nem reestagia; já ativo
    /// grava sem reestagiar.
    pub fn definir(self: Pin<&mut Self>, chave: QString, valor: QString) -> QString {
        let chave = String::from(&chave);
        let valor = String::from(&valor);
        if chave == "idioma" {
            if let Err(e) = crate::stage::trocar_idioma(&valor) {
                return QString::from(&format!("erro: {e}"));
            }
        }
        let mut cfg = match crate::configuracao::carregar() {
            Ok(cfg) => cfg,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        if let Err(e) = crate::configuracao::definir(&mut cfg, &chave, &valor) {
            return QString::from(&format!("erro: {e}"));
        }
        match crate::configuracao::salvar(&cfg) {
            Ok(()) => QString::from("ok"),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }
}
