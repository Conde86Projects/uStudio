//! Ponte do ambiente (T0, #37): roda o `doctor` e devolve as linhas.
//!
//! Sem estado: lê o disco a cada chamada. Os caminhos que o usuário pode
//! trocar (binário do clickable, pasta dos projetos) vêm do `config.toml`
//! (regras da T7); sem config legível, valem os padrões.

use core::pin::Pin;

use cxx_qt_lib::QString;

/// Ponte do ambiente (T0).
#[cxx_qt::bridge]
pub mod ponte_amb {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        /// Texto das respostas.
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        /// QObject criado em Rust, visível no QML como `PonteAmbiente`.
        #[qobject]
        #[qml_element]
        type PonteAmbiente = super::PonteAmbienteRust;

        /// Pede o doctor em segundo plano (`"ok"`, `"ocupado"` ou `"erro: …"`).
        #[qinvokable]
        fn verificar_pedir(self: Pin<&mut Self>) -> QString;

        /// Resposta do doctor (`"id|rotulo|estado|detalhe|comando"`, um por
        /// linha; uma vez só); `""` enquanto roda. Pode vir `"erro: …"`.
        #[qinvokable]
        fn verificar_resultado(self: Pin<&mut Self>) -> QString;

        /// Telemetria por projeto (`"id|rotulo|estado|detalhe|comando"`, uma
        /// linha por raiz; a T0 consome por polling).
        #[qinvokable]
        fn telemetria_projetos(self: Pin<&mut Self>) -> QString;
    }
}

/// Implementação Rust do `PonteAmbiente` (sem estado: lê o disco a cada chamada).
#[derive(Default)]
pub struct PonteAmbienteRust;

impl crate::ponte_amb::ponte_amb::PonteAmbiente {
    /// Pede o doctor numa thread: `docker info` e `clickable --version` podem
    /// demorar e a janela não espera.
    pub fn verificar_pedir(self: Pin<&mut Self>) -> QString {
        QString::from(crate::fundo::pedir("ambiente", || {
            // Sem config legível, os padrões valem (a T0 mostra o que falta
            // mesmo com o `config.toml` quebrado).
            let cfg = crate::configuracao::carregar().unwrap_or_default();
            let fatos = crate::ambiente::coletar(&cfg.clickable, &cfg.pasta_projetos);
            crate::ambiente::para_linhas(&crate::ambiente::verificar(&fatos))
        }))
    }

    /// Resposta do doctor (uma vez); `""` enquanto roda.
    pub fn verificar_resultado(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::fundo::resultado("ambiente"))
    }

    /// Telemetria por projeto (`"id|rotulo|estado|detalhe|comando"`, uma
    /// linha por raiz; só leitura, sem mutar as instâncias).
    pub fn telemetria_projetos(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::stage::telemetria_projetos())
    }
}
