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

        /// Abre outro uStudio no mesmo projeto (para o idioma novo valer);
        /// quem chama fecha este: `"ok"` ou `"erro: …"`.
        #[qinvokable]
        fn reabrir(self: Pin<&mut Self>) -> QString;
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
            let idioma =
                crate::localidade::idioma_efetivo(&valor, crate::localidade::idioma_do_ambiente());
            if let Err(e) = crate::stage::trocar_idioma(idioma) {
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

    pub fn reabrir(self: Pin<&mut Self>) -> QString {
        let projeto = crate::stage::PRONTO
            .get()
            .and_then(|m| m.lock().ok())
            .and_then(|estado| crate::projeto::raiz_de(&estado.origem).map(|r| r.display().to_string()));
        let atuais: Vec<String> = std::env::args().skip(1).collect();
        let args = crate::configuracao::argumentos_ao_reabrir(&atuais, projeto.as_deref());
        let exe = match std::env::current_exe() {
            Ok(exe) => exe,
            Err(e) => return QString::from(&format!("erro: {e}")),
        };
        match std::process::Command::new(exe).args(&args).spawn() {
            Ok(_) => QString::from("ok"),
            Err(e) => QString::from(&format!("erro: {e}")),
        }
    }
}
